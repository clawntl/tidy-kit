//! Updates a desktop app from its GitHub releases, on Windows, Linux and
//! macOS. Without a user interface; `tidy-update-ui` has a page for it.
//!
//! ```no_run
//! use tidy_update::{App, Progress, Updater};
//!
//! let app = App::new("clawntl/can-bench", "can-bench", env!("CARGO_PKG_VERSION"));
//! let mut updater = Updater::new(app);
//! updater.check(|| ());
//! // Later, for example once per frame:
//! updater.poll();
//! let newer = updater.available(false).map(|release| release.tag.clone());
//! if let Some(tag) = newer {
//!     updater.install(&tag, || ());
//! }
//! if *updater.progress() == Progress::Installed {
//!     // Close the window, then:
//!     updater.restart().unwrap();
//! }
//! ```
//!
//! How an update is installed depends on how the app was ([`Kind`]). Each
//! download is compared with the SHA-256 that GitHub reports for it (or that a
//! `SHA256SUMS` file in the release has), and is not used without one.
//!
//! Nothing happens unless the app asks: there is no background service. An app
//! that is open for long asks again when [`Updater::due`] says so, and one that
//! has a program without a window can have that keep a [`Watch`].
//!
//! The first version was written from the updaters of the author's CAN Bench
//! 0.3.9 (`app/src/update.rs`) and OpenPeriph 0.6.6 (`src/selfupdate.rs`).

mod files;
mod install;
mod net;
mod release;
mod watch;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

pub use install::Kind;
pub use release::{Asset, Release};
pub use watch::{Wanted, Watch};

/// How long after a look for updates the next one is due.
pub const EVERY: Duration = Duration::from_secs(6 * 3600);
/// The same after one that failed: the network may be back.
const SOON: Duration = Duration::from_secs(1800);

/// What went wrong, for the user to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

/// The app to update.
#[derive(Debug, Clone)]
pub struct App {
    /// On GitHub: `owner/name`.
    pub repo: String,
    /// The program's file name, without `.exe`.
    pub program: String,
    /// The version that is running: `env!("CARGO_PKG_VERSION")`.
    pub version: String,
    /// Other files next to the program that an archive replaces as well, such
    /// as its DLLs. Installers and packages know theirs.
    pub files: Vec<String>,
    /// Where GitHub is. Another address is for tests.
    pub api: String,
}

impl App {
    /// An app that is one program file.
    pub fn new(repo: &str, program: &str, version: &str) -> Self {
        Self {
            repo: repo.into(),
            program: program.into(),
            version: version.into(),
            files: Vec::new(),
            api: "https://api.github.com".into(),
        }
    }

    /// The name of the repository, with which its release files begin.
    fn name(&self) -> &str {
        self.repo.rsplit('/').next().unwrap_or(&self.repo)
    }
}

/// What the updater is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    /// Nothing, and there may be a list of releases.
    Idle,
    /// Asking GitHub.
    Checking,
    /// Bytes so far, and all of them.
    Downloading(u64, u64),
    /// Replacing files, or waiting for the system's installer.
    Installing,
    /// The new version is there: close the window and [`Updater::restart`].
    Installed,
    /// An installer is running that needs the app closed, and starts the new
    /// version: close the window.
    Quit,
    /// The last thing did not work.
    Failed(Error),
}

pub(crate) enum Event {
    Releases(Result<Vec<Release>>),
    Progress(Progress),
}

/// Looks for releases and installs them, on threads of its own.
pub struct Updater {
    app: App,
    /// The program file, as it was started: Linux tells another path once it
    /// is replaced.
    exe: PathBuf,
    kind: Kind,
    releases: Vec<Release>,
    checked: Option<SystemTime>,
    /// When it last asked, and whether that failed.
    asked: Option<Instant>,
    lost: bool,
    progress: Progress,
    events: Option<Receiver<Event>>,
}

impl Updater {
    /// Call it at the start of the program: it also deletes what the last
    /// update has left.
    pub fn new(app: App) -> Self {
        let updater = Self::looking(app);
        files::clean_up(&updater.app, &updater.exe, &updater.kind);
        updater
    }

    /// Without touching any files.
    fn looking(app: App) -> Self {
        let exe = std::env::current_exe().unwrap_or_default();
        let exe = match exe.canonicalize() {
            // Windows' answer is of the form \\?\C:\..., which not every
            // program understands.
            Ok(path) if !cfg!(windows) => path,
            _ => exe,
        };
        let kind = Kind::of(&exe);
        Self::at(app, exe, kind)
    }

    fn at(app: App, exe: PathBuf, kind: Kind) -> Self {
        Self {
            app,
            exe,
            kind,
            releases: Vec::new(),
            checked: None,
            asked: None,
            lost: false,
            progress: Progress::Idle,
            events: None,
        }
    }

    /// The app this is for.
    pub fn app(&self) -> &App {
        &self.app
    }

    /// How the app was installed.
    pub fn kind(&self) -> &Kind {
        &self.kind
    }

    /// The releases found, the newest first.
    pub fn releases(&self) -> &[Release] {
        &self.releases
    }

    /// When they were read.
    pub fn checked(&self) -> Option<SystemTime> {
        self.checked
    }

    /// What it is doing. [`poll`](Self::poll) first.
    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// Whether it is doing something that has to end first.
    pub fn busy(&self) -> bool {
        self.events.is_some()
    }

    /// The newest release, if it is newer than this version and has a file for
    /// this installation. `preview` includes pre-releases. A release whose tag
    /// is no version is never offered; the user can still choose it.
    pub fn available(&self, preview: bool) -> Option<&Release> {
        let current = release::version(&self.app.version, self.app.name());
        self.releases
            .iter()
            .filter(|r| (preview || !r.preview) && r.version > current && self.installable(r))
            .max_by(|a, b| a.version.cmp(&b.version))
    }

    /// Whether this release is the running version.
    pub fn is_current(&self, release: &Release) -> bool {
        release.version.is_some() && release.version == release::version(&self.app.version, self.app.name())
    }

    /// Whether this release is older than the running version.
    pub fn is_older(&self, release: &Release) -> bool {
        let current = release::version(&self.app.version, self.app.name());
        release.version.is_some() && release.version < current
    }

    /// Whether a release has a file for this installation. Where something
    /// else updates the app, its page is all there is.
    pub fn installable(&self, release: &Release) -> bool {
        matches!(self.kind, Kind::Managed(_)) || self.asset(release).is_some()
    }

    /// The file of a release that would be installed.
    pub fn asset<'a>(&self, release: &'a Release) -> Option<&'a Asset> {
        install::asset(&self.kind, std::env::consts::OS, std::env::consts::ARCH, release, self.app.name())
    }

    /// In how long to look for updates again, for an app that does so by
    /// itself: at once if it has not yet, else [`EVERY`] few hours, or sooner
    /// after a look that failed. `None` while it does something, or has
    /// installed an update.
    pub fn due(&self) -> Option<Duration> {
        if self.busy() || matches!(self.progress, Progress::Installed | Progress::Quit) {
            return None;
        }
        let wait = if self.lost { SOON } else { EVERY };
        Some(self.asked.map_or(Duration::ZERO, |at| wait.saturating_sub(at.elapsed())))
    }

    /// Reads the list of releases. `wake` is called when there is something
    /// to [`poll`](Self::poll).
    pub fn check(&mut self, wake: impl Fn() + Send + 'static) {
        if self.busy() {
            return;
        }
        self.asked = Some(Instant::now());
        let app = self.app.clone();
        self.work(Progress::Checking, wake, move |tell| {
            tell(Event::Releases(release::list(&app)));
        });
    }

    /// Downloads and installs a release, also an older one.
    pub fn install(&mut self, tag: &str, wake: impl Fn() + Send + 'static) {
        let Some(release) = self.releases.iter().find(|r| r.tag == tag) else {
            return;
        };
        let older = self.is_older(release);
        let Some(asset) = self.asset(release).cloned() else {
            let text = format!("{} has no file for this installation ({}).", release.tag, self.kind);
            self.progress = Progress::Failed(Error(text));
            return;
        };
        let sums = release.assets.iter().find(|a| a.is_sums()).cloned();
        let job =
            install::Job { app: self.app.clone(), exe: self.exe.clone(), kind: self.kind.clone(), older };
        let start = Progress::Downloading(0, asset.size);
        self.work(start, wake, move |tell| {
            let report = |p| tell(Event::Progress(p));
            let end = job.run(&asset, sums.as_ref(), &report);
            report(end.unwrap_or_else(Progress::Failed));
        });
    }

    fn work(
        &mut self,
        start: Progress,
        wake: impl Fn() + Send + 'static,
        job: impl FnOnce(&dyn Fn(Event)) + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        let (send, events): (Sender<Event>, _) = channel();
        self.progress = start;
        self.events = Some(events);
        std::thread::spawn(move || {
            job(&|event| {
                let _ = send.send(event);
                wake();
            });
            // Dropped first, so that the last call finds the end.
            drop(send);
            wake();
        });
    }

    /// Takes over what the threads have to say.
    pub fn poll(&mut self) {
        use std::sync::mpsc::TryRecvError;
        while let Some(events) = &self.events {
            match events.try_recv() {
                Ok(Event::Releases(Ok(releases))) => {
                    self.releases = releases;
                    self.lost = false;
                    self.checked = Some(SystemTime::now());
                    self.progress = Progress::Idle;
                }
                Ok(Event::Releases(Err(e))) => {
                    self.lost = true;
                    self.progress = Progress::Failed(e);
                }
                Ok(Event::Progress(p)) => self.progress = p,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.events = None;
                    let unfinished = matches!(
                        self.progress,
                        Progress::Checking | Progress::Downloading(..) | Progress::Installing
                    );
                    if unfinished {
                        self.progress = Progress::Failed(Error::new("The update stopped unexpectedly."));
                    }
                }
            }
        }
    }

    /// Starts the installed version. An app that allows one window only has to
    /// close its own first, for example after `eframe::run_native`.
    pub fn restart(&self) -> std::io::Result<()> {
        self.kind.start(&self.exe)
    }
}

/// Opens a page in the browser, such as [`Release::page`]. Only `https`.
pub fn open_page(url: &str) -> std::io::Result<()> {
    use std::process::Command;
    if !url.starts_with("https://") {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut command = if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    command.arg(url).spawn().map(drop)
}

#[cfg(test)]
mod tests;
