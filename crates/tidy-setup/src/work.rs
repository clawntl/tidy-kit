//! What to do, from the options, with a window or without.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use tidy_app::Shot;
use tidy_pack::setup::{APP, App, FILES};

use crate::install::{self, Found, Places, Plan};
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
    /// Started again as administrator by the process with this number.
    parent: Option<u32>,
}

impl Options {
    /// Unknown ones do nothing, as with Inno Setup.
    fn parse(args: impl Iterator<Item = String>) -> Self {
        let mut o = Self::default();
        for arg in args {
            let (name, value) = arg.split_once('=').unwrap_or((&arg, ""));
            match name.to_ascii_uppercase().as_str() {
                "/VERYSILENT" | "/SILENT" => o.silent = true,
                "/CURRENTUSER" => o.all_users = Some(false),
                "/ALLUSERS" => o.all_users = Some(true),
                "/DIR" => o.folder = Some(value.into()).filter(|f: &PathBuf| f.is_absolute()),
                "/LOG" => o.log = Some(value.into()),
                "/NOSTART" => o.no_start = true,
                "/DESKTOP" => o.desktop = Some(value != "0"),
                "/PARENT" => o.parent = value.parse().ok(),
                _ => {}
            }
        }
        o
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

impl Job {
    pub fn is_running(&self) -> bool {
        self.app.running.iter().any(|name| windows::is_running(name))
    }

    /// Does it, as administrator if it has to be. `silent` shows no messages.
    pub fn run(&self, plan: &Plan, silent: bool, tell: &dyn Fn(f32)) -> Result<(), Stop> {
        if self.is_running() {
            return Err(Stop::Running);
        }
        if plan.all_users && !windows::is_admin() {
            return self.run_as_admin(plan, silent);
        }
        let places = Places::of(plan.all_users)?;
        match &self.task {
            Task::Install { files, .. } => {
                install::install(&self.app, files, &self.setup, plan, &places, tell)?;
            }
            Task::Remove => install::remove(&self.app, &plan.folder, &places)?,
        }
        Ok(())
    }

    fn run_as_admin(&self, plan: &Plan, silent: bool) -> Result<(), Stop> {
        let mut args: Vec<String> = ["/VERYSILENT", "/ALLUSERS", "/NOSTART"].map(Into::into).into();
        args.push(format!("/DIR={}", plan.folder.display()));
        args.push(format!("/DESKTOP={}", u8::from(plan.desktop)));
        if !silent {
            // It also shows what goes wrong.
            args.push(format!("/PARENT={}", std::process::id()));
        }
        match windows::run_as_admin(&self.setup, &args)? {
            Some(0) => Ok(()),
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
    fn delete_itself(&self, folder: &Path, parent: Option<u32>) -> Result<(), String> {
        let ids: Vec<u32> = [std::process::id()].into_iter().chain(parent).collect();
        windows::delete_after(&ids, &self.setup, folder)
    }
}

/// The plan to begin with.
fn plan(job: &Job, options: &Options) -> Result<Plan, String> {
    match &job.task {
        Task::Install { found, .. } => {
            let found = found.as_ref();
            let all_users = options.all_users.or(found.map(|f| f.all_users)).unwrap_or(false);
            let folder = match (&options.folder, found) {
                (Some(folder), _) => folder.clone(),
                (None, Some(found)) => found.folder.clone(),
                (None, None) => default_folder(&job.app, all_users)?,
            };
            // An update leaves it as it is.
            let there = || Places::of(all_users).is_ok_and(|p| p.has_desktop_link(&job.app));
            let desktop = options.desktop.unwrap_or_else(there);
            Ok(Plan { all_users, folder, desktop })
        }
        Task::Remove => {
            let folder = job.setup.parent().unwrap_or(&job.setup).to_owned();
            Ok(Plan { all_users: install::is_for_all(&folder), folder, desktop: false })
        }
    }
}

fn silently(job: &Job, plan: &Plan, options: &Options) -> Result<(), Stop> {
    // The app that updates itself has started this and is about to close.
    let started = Instant::now();
    while job.is_running() && started.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(100));
    }
    job.run(plan, options.parent.is_none(), &|_| ())?;
    if matches!(job.task, Task::Remove) {
        // With an administrator's rights, the one with those does it.
        if !plan.all_users || windows::is_admin() {
            job.delete_itself(&plan.folder, options.parent)?;
        }
    } else if !options.no_start {
        job.start(plan);
    }
    Ok(())
}

pub fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let shot = Shot::from_args(&mut args);
    let options = Options::parse(args.into_iter());
    let app = windows::resource(APP).and_then(|json| serde_json::from_slice::<App>(json).ok());
    let (Some(app), Ok(setup)) = (app, std::env::current_exe()) else {
        windows::message_error("Setup", "There is no app in this installer. tidy-pack puts one into it.");
        return ExitCode::from(1);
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
                Ok(()) => writeln!(log, "{what} {} {}: {plan:?}", job.app.name, job.app.version),
                Err(e) => writeln!(log, "{}: {plan:?}", e.text(&job.app.name)),
            };
        }
        return match result {
            Ok(()) => ExitCode::SUCCESS,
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
            true => format!("Remove {}?", job.app.name),
            false => format!("Install {} {} in {}?", job.app.name, job.app.version, plan.folder.display()),
        };
        if !windows::message_question(&title, &question) {
            return ExitCode::from(2);
        }
        return match silently(&job, &plan, &options) {
            Ok(()) => ExitCode::SUCCESS,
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
        let _ = job.delete_itself(&plan.folder, None);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_of_the_updater() {
        let parse = |text: &str| Options::parse(text.split(' ').map(Into::into));
        // As `tidy-update` and the apps' older updaters call it.
        let o = parse(r"/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /LOG=C:\a.log");
        let log = Some(r"C:\a.log".into());
        assert_eq!(o, Options { silent: true, all_users: Some(false), log, ..Options::default() });
        assert_eq!(parse(r"/dir=C:\x=y").folder, Some(r"C:\x=y".into()));
        assert_eq!(parse("/DIR=here").folder, None);
        assert_eq!(parse("/ALLUSERS /DESKTOP=0 /PARENT=12").parent, Some(12));
    }
}
