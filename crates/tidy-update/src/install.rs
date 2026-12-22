//! How the app was installed, and how a new version gets there.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{App, Asset, Error, Progress, Release, Result, files, net};

/// How the app was installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Windows, with `tidy-setup` (`uninstall.exe` is next to the program) or
    /// Inno Setup (`unins000.exe`). The new installer runs silently and has to
    /// start the app.
    Setup,
    /// Windows, with an MSI package: the program is in the Program Files.
    Msi,
    /// Arch Linux, CachyOS and others: `pkexec pacman -U`.
    Pacman,
    /// Debian, Ubuntu and others: `pkexec apt-get install`.
    Deb,
    /// Fedora, openSUSE and others: `pkexec dnf install`, `zypper` or `rpm`.
    Rpm,
    /// Linux, this AppImage file.
    AppImage(PathBuf),
    /// macOS, this `.app` folder.
    MacApp(PathBuf),
    /// A program file that the user can replace.
    Portable,
    /// Something else updates it, or it is where the user may not write:
    /// the release's page is all that can be offered.
    Managed(&'static str),
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Setup => "Windows installer",
            Self::Msi => "Windows Installer package",
            Self::Pacman => "pacman package",
            Self::Deb => "Debian package",
            Self::Rpm => "RPM package",
            Self::AppImage(_) => "AppImage",
            Self::MacApp(_) => "macOS app",
            Self::Portable => "portable",
            Self::Managed(by) => by,
        })
    }
}

fn below(path: &Path, variable: &str) -> bool {
    std::env::var_os(variable).is_some_and(|folder| !folder.is_empty() && path.starts_with(folder))
}

impl Kind {
    /// Of the program at this path, on this system.
    pub(crate) fn of(exe: &Path) -> Self {
        let folder = exe.parent().unwrap_or(exe);
        let has = |part: &str| exe.components().any(|c| c.as_os_str().eq_ignore_ascii_case(part));
        if cfg!(windows) {
            if has("scoop") {
                Self::Managed("Scoop")
            } else if ["uninstall.exe", "unins000.exe"].iter().any(|f| folder.join(f).exists()) {
                Self::Setup
            } else if below(exe, "ProgramFiles") || below(exe, "ProgramFiles(x86)") {
                Self::Msi
            } else {
                Self::Portable
            }
        } else if cfg!(target_os = "macos") {
            // Name.app/Contents/MacOS/name
            let app = folder.parent().and_then(Path::parent);
            match app.filter(|a| a.extension().is_some_and(|e| e == "app")) {
                // macOS runs an app that was not moved out of the downloads
                // from a read-only copy.
                Some(_) if has("AppTranslocation") => {
                    Self::Managed("not in the Applications folder; move it there first")
                }
                Some(app) => Self::MacApp(app.into()),
                None if has("Cellar") => Self::Managed("Homebrew"),
                None => Self::Portable,
            }
        } else {
            let image = std::env::var_os("APPIMAGE").filter(|_| below(exe, "APPDIR"));
            if let Some(image) = image {
                return Self::AppImage(image.into());
            }
            if Path::new("/.flatpak-info").exists() {
                Self::Managed("Flatpak")
            } else if below(exe, "SNAP") {
                Self::Managed("Snap")
            } else if exe.starts_with("/nix") {
                Self::Managed("Nix")
            } else if let Some(kind) = Self::package(exe) {
                kind
            } else if files::writable(folder) {
                Self::Portable
            } else {
                Self::Managed("in a system folder")
            }
        }
    }

    /// The package manager the file belongs to.
    fn package(exe: &Path) -> Option<Self> {
        if !exe.starts_with("/usr") && !exe.starts_with("/opt") {
            return None;
        }
        let owns = |program: &str, option: &str| {
            let answer = Command::new(program).arg(option).arg(exe).output();
            answer.is_ok_and(|o| o.status.success())
        };
        if owns("pacman", "-Qqo") {
            Some(Self::Pacman)
        } else if owns("dpkg-query", "-S") {
            Some(Self::Deb)
        } else if owns("rpm", "-qf") {
            Some(Self::Rpm)
        } else {
            None
        }
    }

    pub(crate) fn start(&self, exe: &Path) -> io::Result<()> {
        let mut command = match self {
            Self::MacApp(app) => {
                let mut c = Command::new("open");
                c.arg("-n").arg(app);
                c
            }
            Self::AppImage(image) => Command::new(image),
            _ => Command::new(exe),
        };
        command.spawn().map(drop)
    }
}

// ----- which file -----

/// What the name of a file says.
struct Words {
    /// `windows`, `linux`, `macos`, as in [`std::env::consts::OS`].
    systems: Vec<&'static str>,
    /// As in [`std::env::consts::ARCH`], or `universal`.
    machines: Vec<&'static str>,
}

fn words(name: &str) -> Words {
    let name = name.to_ascii_lowercase().replace("x86_64", "x64").replace("x86-64", "x64");
    let mut out = Words { systems: Vec::new(), machines: Vec::new() };
    for word in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        match word {
            "windows" | "win" => out.systems.push("windows"),
            "win64" => {
                out.systems.push("windows");
                out.machines.push("x86_64");
            }
            "win32" => {
                out.systems.push("windows");
                out.machines.push("x86");
            }
            "linux" => out.systems.push("linux"),
            "linux64" => {
                out.systems.push("linux");
                out.machines.push("x86_64");
            }
            "macos" | "mac" | "osx" | "darwin" => out.systems.push("macos"),
            "x64" | "amd64" => out.machines.push("x86_64"),
            "arm64" | "aarch64" => out.machines.push("aarch64"),
            "x86" | "i686" | "i386" => out.machines.push("x86"),
            "arm" | "armv7" | "armv7h" | "armhf" => out.machines.push("arm"),
            "universal" | "universal2" => out.machines.push("universal"),
            _ => {}
        }
    }
    out
}

/// What is after the last dot, unless that belongs to a version:
/// `app-1.2-linux`.
fn extension(name: &str) -> &str {
    let end = name.rsplit_once('.').map_or("", |(_, end)| end);
    let letters =
        end.bytes().all(|b| b.is_ascii_alphanumeric()) && end.bytes().any(|b| b.is_ascii_alphabetic());
    if letters { end } else { "" }
}

/// The file of a release for this kind of installation. Files beginning with
/// `app` go first, for releases that have others as well.
pub(crate) fn asset<'a>(
    kind: &Kind,
    system: &str,
    machine: &str,
    release: &'a Release,
    app: &str,
) -> Option<&'a Asset> {
    let score = |asset: &Asset| -> Option<u32> {
        let name = asset.name.to_ascii_lowercase();
        let end = extension(&name);
        let words = words(&name);
        let installer = name.contains("setup") || name.contains("install");
        let archive = name.ends_with(".tar.gz") || end == "tgz";
        // How well it fits, if it does.
        let form = match kind {
            Kind::Setup => (end == "exe" && installer).then_some(1),
            Kind::Msi => (end == "msi").then_some(1),
            Kind::Pacman => (name.ends_with(".pkg.tar.zst") || name.ends_with(".pkg.tar.xz")).then_some(1),
            Kind::Deb => (end == "deb").then_some(1),
            Kind::Rpm => (end == "rpm" && !name.ends_with(".src.rpm")).then_some(1),
            Kind::AppImage(_) => (end == "appimage").then_some(1),
            Kind::MacApp(_) => match end {
                "zip" if !words.systems.is_empty() => Some(1),
                "dmg" => Some(0),
                _ => None,
            },
            // An archive also has the other files. Its name has to say which
            // system it is for: it could be anything.
            Kind::Portable => match end {
                "exe" if system == "windows" && !installer => Some(0),
                "zip" if !words.systems.is_empty() => Some(1),
                _ if archive && !words.systems.is_empty() => Some(1),
                "" if system != "windows" && !words.systems.is_empty() => Some(0),
                _ => None,
            },
            Kind::Managed(_) => None,
        }?;
        if !words.systems.is_empty() && !words.systems.contains(&system) {
            return None;
        }
        let fits = |m: &str| words.machines.contains(&m);
        let exact = if fits(machine) {
            3
        } else if fits("universal") {
            2
        } else if words.machines.is_empty() {
            1
        } else if machine == "aarch64" && system != "linux" && fits("x86_64") {
            // Windows and macOS translate it.
            0
        } else {
            return None;
        };
        let named = u32::from(name.starts_with(&app.to_ascii_lowercase()));
        Some(named * 8 + exact * 2 + form)
    };
    let scored = release.assets.iter().filter_map(|a| Some((score(a)?, a)));
    // The first of equal ones.
    scored.reduce(|best, next| if next.0 > best.0 { next } else { best }).map(|(_, a)| a)
}

// ----- installing it -----

/// One update.
pub(crate) struct Job {
    pub app: App,
    pub exe: PathBuf,
    pub kind: Kind,
    /// It goes back to an older version, which package managers want to be
    /// told.
    pub older: bool,
}

impl Job {
    pub(crate) fn run(
        &self,
        asset: &Asset,
        sums: Option<&Asset>,
        tell: &dyn Fn(Progress),
    ) -> Result<Progress> {
        // Only a plain name: it becomes a path.
        if asset.name.contains(['/', '\\', ':']) || asset.name.starts_with(['.', '-']) {
            return Err(Error(format!("The release has a file with a strange name: {}", asset.name)));
        }
        let folder = files::private_folder(&self.app)
            .map_err(|e| Error(format!("There is no place for the download: {e}")))?;
        let file = folder.join(&asset.name);
        let downloading = |done| tell(Progress::Downloading(done, asset.size));
        let result = net::download(&self.app, asset, sums, &file, &downloading).and_then(|()| {
            tell(Progress::Installing);
            self.install(&file)
        });
        // The installer still needs it; the next start deletes it.
        if !matches!(result, Ok(Progress::Quit)) {
            let _ = std::fs::remove_dir_all(&folder);
        }
        result
    }

    fn install(&self, file: &Path) -> Result<Progress> {
        match &self.kind {
            Kind::Setup => {
                // For this user or for all, as before; then Windows asks.
                let own = self.exe.parent().is_some_and(files::writable);
                let log = file.with_extension("log");
                let mut command = Command::new(file);
                if self.exe.with_file_name("uninstall.exe").exists() {
                    command.args(["--silent", if own { "--me" } else { "--everyone" }]);
                    command.arg(format!("--log={}", log.display()));
                } else {
                    command.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
                    command.arg(if own { "/CURRENTUSER" } else { "/ALLUSERS" });
                    command.arg(format!("/LOG={}", log.display()));
                }
                run_installer(command)
            }
            Kind::Msi => {
                let mut command = Command::new("msiexec");
                command.arg("/i").arg(file).args(["/passive", "/norestart"]);
                run_installer(command)
            }
            Kind::Pacman | Kind::Deb | Kind::Rpm => self.package(file),
            Kind::AppImage(image) => {
                let new = std::fs::read(file).map_err(unreadable)?;
                files::swap(vec![(image.clone(), new)])?;
                Ok(Progress::Installed)
            }
            Kind::MacApp(app) => {
                files::replace_mac_app(app, file)?;
                Ok(Progress::Installed)
            }
            Kind::Portable => {
                files::swap(files::unpack(&self.app, &self.exe, file)?)?;
                Ok(Progress::Installed)
            }
            Kind::Managed(by) => Err(Error(format!("This app is {by}, which has to update it."))),
        }
    }

    fn package(&self, file: &Path) -> Result<Progress> {
        let there = |program: &str| Path::new("/usr/bin").join(program).exists();
        let words = package_command(&self.kind, self.older, there);
        // For a terminal, if there is no window that asks for the password.
        // The download is gone by then.
        let by_hand = || {
            format!("Download the package from the release's page and run: sudo {} <file>", words.join(" "))
        };
        let done = Command::new("pkexec")
            .args(words)
            .arg(file)
            .output()
            .map_err(|_| Error(format!("polkit (pkexec) is not installed. {}", by_hand())))?;
        match done.status.code() {
            Some(0) => Ok(Progress::Installed),
            Some(126) => Err(Error::new("The installation was not authorised.")),
            // Nothing there to ask for the password.
            Some(127) => Err(Error(format!("The system did not ask for the password. {}", by_hand()))),
            _ => {
                let text = String::from_utf8_lossy(&done.stderr);
                let last = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no reason given");
                Err(Error(format!("The package was not installed: {}", last.trim())))
            }
        }
    }
}

/// What installs a package file, which comes last.
pub(crate) fn package_command(
    kind: &Kind,
    older: bool,
    there: impl Fn(&str) -> bool,
) -> &'static [&'static str] {
    match kind {
        Kind::Pacman => &["pacman", "-U", "--noconfirm"],
        // apt also installs what the package needs.
        Kind::Deb => &["apt-get", "install", "-y", "--allow-downgrades"],
        // The packages are not signed; their checksum was compared.
        _ if older => &["rpm", "-U", "--oldpackage"],
        _ if there("dnf") => &["dnf", "install", "-y", "--nogpgcheck"],
        _ if there("zypper") => &["zypper", "--non-interactive", "install", "--allow-unsigned-rpm"],
        _ => &["rpm", "-U"],
    }
}

fn unreadable(e: io::Error) -> Error {
    Error(format!("The download cannot be read: {e}"))
}

/// Starts a Windows installer, which goes on after the app has closed.
fn run_installer(mut command: Command) -> Result<Progress> {
    const ELEVATION_REQUIRED: i32 = 740;
    match command.spawn() {
        Ok(_) => Ok(Progress::Quit),
        Err(e) if e.raw_os_error() == Some(ELEVATION_REQUIRED) => elevated(&command),
        Err(e) => Err(Error(format!("The installer does not start: {e}"))),
    }
}

/// The same after Windows has asked the user.
fn elevated(command: &Command) -> Result<Progress> {
    let quoted = |s: &std::ffi::OsStr| format!("'{}'", s.to_string_lossy().replace('\'', "''"));
    // Start-Process joins the arguments with spaces and quotes none.
    let args: Vec<_> = command
        .get_args()
        .map(|a| match a.to_string_lossy() {
            text if text.contains(' ') => quoted(format!("\"{text}\"").as_ref()),
            text => quoted(text.as_ref().as_ref()),
        })
        .collect();
    let script = format!(
        "$ErrorActionPreference = 'Stop'; Start-Process -Verb RunAs -FilePath {} -ArgumentList {}",
        quoted(command.get_program()),
        args.join(",")
    );
    let shell = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .status();
    match shell {
        Ok(s) if s.success() => Ok(Progress::Quit),
        _ => Err(Error::new("The installation was not authorised.")),
    }
}
