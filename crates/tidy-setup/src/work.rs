//! What to do, from the options, with a window or without.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use tidy_app::Shot;
use tidy_pack::setup::{APP, App, FILES};

use crate::install::{self, Conflicts, Found, Places, Plan};
use crate::traces::Registry;
use crate::ui;
use crate::windows::{self, Folder};

/// Why it did not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// The user did not let Windows make it an administrator.
    Refused,
    /// The app is running.
    Running,
    Failed(String),
}

impl From<String> for Stop {
    fn from(text: String) -> Self {
        Self::Failed(text)
    }
}

impl Stop {
    fn code(&self) -> u8 {
        match self {
            Self::Failed(_) => 1,
            Self::Refused => 2,
            Self::Running => 5,
        }
    }

    pub fn text(&self, app: &str) -> String {
        match self {
            Self::Refused => "Windows needs an administrator's permission for this.".into(),
            Self::Running => format!("{app} is still running. Close it and try again."),
            Self::Failed(text) => text.clone(),
        }
    }
}

/// The options, see `main.rs`.
#[derive(Debug, Default, Clone, PartialEq)]
struct Options {
    silent: bool,
    all_users: Option<bool>,
    folder: Option<PathBuf>,
    log: Option<PathBuf>,
    no_start: bool,
    desktop: Option<bool>,
    conflicts: Conflicts,
    /// Started again as administrator by the process with this number.
    parent: Option<u32>,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut o = Self::default();
        for arg in args {
            let (name, value) = match arg.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (arg.as_str(), None),
            };
            match (name, value) {
                ("--silent", None) => o.silent = true,
                ("--me", None) => o.all_users = Some(false),
                ("--everyone", None) => o.all_users = Some(true),
                ("--folder", Some(f)) if Path::new(f).is_absolute() => o.folder = Some(f.into()),
                ("--log", Some(f)) => o.log = Some(f.into()),
                ("--no-start", None) => o.no_start = true,
                ("--desktop", None) => o.desktop = Some(true),
                ("--no-desktop", None) => o.desktop = Some(false),
                ("--replace", None) => o.conflicts = Conflicts::Remove { settings: false },
                ("--replace-settings", None) => o.conflicts = Conflicts::Remove { settings: true },
                // Inno Setup's: the updater of a version that was installed
                // with that calls its successor this way too.
                ("/VERYSILENT" | "/SILENT", None) => o.silent = true,
                ("/SUPPRESSMSGBOXES" | "/NORESTART", None) => {}
                ("/CURRENTUSER", None) => o.all_users = Some(false),
                ("/ALLUSERS", None) => o.all_users = Some(true),
                ("/LOG", Some(f)) => o.log = Some(f.into()),
                ("--parent", Some(id)) if id.parse::<u32>().is_ok() => o.parent = id.parse().ok(),
                _ => return Err(format!("This is not an option of the installer: {arg}")),
            }
        }
        Ok(o)
    }
}

/// What this program is about to do.
#[derive(Debug, Clone)]
pub enum Task {
    Install {
        /// What is there already.
        found: Option<Found>,
        files: &'static [u8],
    },
    Remove,
}

/// The app and what to do with it.
#[derive(Debug, Clone)]
pub struct Job {
    pub app: App,
    pub task: Task,
    /// This program.
    pub setup: PathBuf,
}

/// Where the app goes if nobody says otherwise.
pub fn default_folder(app: &App, all_users: bool) -> Result<PathBuf, String> {
    Ok(windows::folder(Folder::Programs { all_users })?.join(&app.name))
}

/// What the user has to do first.
pub fn blocked(there: &str) -> String {
    format!("{there} is installed. Remove it in Windows' settings, under Apps, first.")
}

/// The exit code for an installer that has started this one as administrator:
/// it worked, and the computer has to be restarted.
const RESTART: u32 = 3;

impl Job {
    /// A program that cannot stay, by its name in Windows' list.
    pub fn conflict(&self) -> Option<String> {
        match self.task {
            Task::Install { .. } => Registry::conflict(&self.app.conflicts),
            Task::Remove => None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.app.running.iter().any(|name| windows::is_running(name))
    }

    /// Does it, as administrator if it has to be. `silent` shows no messages.
    /// Returns whether the computer has to be restarted.
    pub fn run(&self, plan: &Plan, silent: bool, tell: &dyn Fn(f32)) -> Result<bool, Stop> {
        let agreed = plan.conflicts != Conflicts::Keep && self.app.remover.is_some();
        if let Some(there) = self.conflict().filter(|_| !agreed) {
            return Err(Stop::Failed(blocked(&there)));
        }
        if self.is_running() {
            return Err(Stop::Running);
        }
        if matches!(self.task, Task::Remove) {
            // As this user, and not as an administrator.
            install::cleanup(&self.app, &plan.folder)?;
        }
        if plan.all_users && !windows::is_admin() {
            let restart = self.run_as_admin(plan, silent)?;
            if matches!(self.task, Task::Remove) {
                // This user's, whose folders can be in other places than the
                // administrator could find.
                install::remove_settings(&self.app, &Places::of(false)?)?;
            }
            return Ok(restart);
        }
        let places = Places::of(plan.all_users)?;
        match &self.task {
            Task::Install { files, .. } => {
                Ok(install::install(&self.app, files, &self.setup, plan, &places, tell)?)
            }
            Task::Remove => {
                install::remove(&self.app, plan, &places)?;
                Ok(false)
            }
        }
    }

    fn run_as_admin(&self, plan: &Plan, silent: bool) -> Result<bool, Stop> {
        let mut args: Vec<String> = ["--silent", "--everyone", "--no-start"].map(Into::into).into();
        args.push(format!("--folder={}", plan.folder.display()));
        args.push(if plan.desktop { "--desktop" } else { "--no-desktop" }.into());
        match plan.conflicts {
            Conflicts::Keep => {}
            Conflicts::Remove { settings: false } => args.push("--replace".into()),
            Conflicts::Remove { settings: true } => args.push("--replace-settings".into()),
        }
        if !silent {
            // It also shows what goes wrong.
            args.push(format!("--parent={}", std::process::id()));
        }
        match windows::run_as_admin(&self.setup, &args)? {
            Some(0) => Ok(false),
            Some(RESTART) => Ok(true),
            None => Err(Stop::Refused),
            Some(5) => Err(Stop::Running),
            Some(_) => Err(Stop::Failed("It did not work.".into())),
        }
    }

    /// The program, once it is installed.
    pub fn start(&self, plan: &Plan) {
        windows::start(&plan.folder.join(self.app.exe()));
    }

    /// Deletes the uninstaller after this program has ended.
    fn delete_itself(&self, plan: &Plan, parent: Option<u32>) -> Result<(), String> {
        let ids: Vec<u32> = [std::process::id()].into_iter().chain(parent).collect();
        windows::delete_after(&ids, &self.setup, &plan.folder, plan.own_folder)
    }
}

/// The plan to begin with.
fn plan(job: &Job, options: &Options) -> Result<Plan, String> {
    match &job.task {
        Task::Install { found, .. } => {
            let found = found.as_ref();
            let all_users = match options.all_users {
                Some(false) if job.app.all_users => {
                    return Err(format!("{} can only be installed for all users.", job.app.name));
                }
                choice => choice.or(found.map(|f| f.all_users)).unwrap_or(job.app.all_users),
            };
            let folder = match (&options.folder, found) {
                (Some(folder), _) => folder.clone(),
                (None, Some(found)) => found.folder.clone(),
                (None, None) => default_folder(&job.app, all_users)?,
            };
            // An update leaves it as it is.
            let there = || Places::of(all_users).is_ok_and(|p| p.has_desktop_link(&job.app));
            let desktop = options.desktop.unwrap_or_else(there);
            let own_folder = install::is_own(&folder, found.is_some());
            Ok(Plan { all_users, own_folder, folder, desktop, conflicts: options.conflicts })
        }
        Task::Remove => {
            let folder = job.setup.parent().unwrap_or(&job.setup).to_owned();
            Ok(install::installed(&folder))
        }
    }
}

fn silently(job: &Job, plan: &Plan, options: &Options) -> Result<bool, Stop> {
    // The app that updates itself has started this and is about to close.
    let started = Instant::now();
    while job.is_running() && started.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let restart = job.run(plan, options.parent.is_none(), &|_| ())?;
    if matches!(job.task, Task::Remove) {
        // With an administrator's rights, the one with those does it.
        if !plan.all_users || windows::is_admin() {
            job.delete_itself(plan, options.parent)?;
        }
    } else if !options.no_start {
        job.start(plan);
    }
    Ok(restart)
}

pub fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let shot = Shot::from_args(&mut args);
    let app = windows::resource(APP).and_then(|json| serde_json::from_slice::<App>(json).ok());
    let (Some(app), Ok(setup)) = (app, std::env::current_exe()) else {
        windows::message_error("Setup", "There is no app in this installer. tidy-pack puts one into it.");
        return ExitCode::from(1);
    };
    let silent = args.iter().any(|a| ["--silent", "/VERYSILENT", "/SILENT"].contains(&a.as_str()));
    let options = match Options::parse(args.into_iter()) {
        Ok(options) => options,
        Err(e) => {
            if !silent {
                windows::message_error(&format!("{} Setup", app.name), &e);
            }
            return ExitCode::from(1);
        }
    };
    let task = match windows::resource(FILES) {
        Some(files) => {
            let who = options.all_users.map_or(vec![false, true], |all| vec![all]);
            Task::Install { found: who.into_iter().find_map(|all| install::find(&app, all)), files }
        }
        None => Task::Remove,
    };
    let job = Job { app, task, setup };
    let title = format!("{} Setup", job.app.name);
    let plan = match plan(&job, &options) {
        Ok(plan) => plan,
        Err(e) => {
            if !options.silent {
                windows::message_error(&title, &e);
            }
            return ExitCode::from(1);
        }
    };
    if options.silent {
        let result = silently(&job, &plan, &options);
        if let Some(mut log) = options.log.and_then(|f| std::fs::File::create(f).ok()) {
            let what = if matches!(job.task, Task::Remove) { "Removed" } else { "Installed" };
            let _ = match &result {
                Ok(restart) => {
                    let (name, version) = (&job.app.name, &job.app.version);
                    writeln!(log, "{what} {name} {version}: {plan:?}, restart: {restart}")
                }
                Err(e) => writeln!(log, "{}: {plan:?}", e.text(&job.app.name)),
            };
        }
        return match result {
            // Whoever starts it without a window knows only 0.
            Ok(true) if options.parent.is_some() => ExitCode::from(RESTART as u8),
            Ok(_) => ExitCode::SUCCESS,
            Err(e) => {
                if options.parent.is_some() {
                    windows::message_error(&title, &e.text(&job.app.name));
                }
                ExitCode::from(e.code())
            }
        };
    }
    let removes = matches!(job.task, Task::Remove);
    let outcome = ui::Outcome::default();
    let result = ui::run(&title, job.clone(), plan.clone(), shot, outcome.clone());
    if result.is_err() {
        // No OpenGL, for example in a virtual machine.
        let question = match removes {
            true => format!("Remove {} with all its files and settings?", job.app.name),
            false => format!("Install {} {} in {}?", job.app.name, job.app.version, plan.folder.display()),
        };
        if !windows::message_question(&title, &question) {
            return ExitCode::from(2);
        }
        return match silently(&job, &plan, &options) {
            Ok(_) => ExitCode::SUCCESS,
            Err(e) => {
                windows::message_error(&title, &e.text(&job.app.name));
                ExitCode::from(e.code())
            }
        };
    }
    if !outcome.done() {
        return ExitCode::from(2);
    }
    // An administrator's process has done it already.
    if removes && (!plan.all_users || windows::is_admin()) {
        let _ = job.delete_itself(&plan, None);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options() {
        let parse = |text: &str| Options::parse(text.split(' ').map(Into::into));
        // As `tidy-update` calls it.
        let o = parse(r"--silent --me --log=C:\a.log").unwrap();
        let log = Some(r"C:\a.log".into());
        assert_eq!(o, Options { silent: true, all_users: Some(false), log, ..Options::default() });
        assert_eq!(parse(r"--folder=C:\x=y").unwrap().folder, Some(r"C:\x=y".into()));
        assert_eq!(parse("--everyone --no-desktop --parent=12").unwrap().parent, Some(12));
        // As the updaters of versions with an Inno Setup installer call it.
        let o = parse(r"/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /LOG=C:\a.log").unwrap();
        assert_eq!(o, parse(r"--silent --me --log=C:\a.log").unwrap());
        assert_eq!(parse("/ALLUSERS").unwrap().all_users, Some(true));
        let all = Conflicts::Remove { settings: true };
        assert_eq!(parse("--silent --replace-settings").unwrap().conflicts, all);
        for bad in ["--folder=here", "--folder", "--silent=1", "--parent=x", "/DIR=here", "x"] {
            assert!(parse(bad).unwrap_err().ends_with(bad), "{bad}");
        }
    }
}
