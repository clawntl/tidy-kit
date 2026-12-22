//! The window.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use eframe::egui::{self, Ui};
use tidy_app::{Shot, Start};
use tidy_pack::setup::ICON;
use tidy_ui::Button;

use crate::install::{self, Conflicts, Plan};
use crate::windows;
use crate::work::{Job, Stop, Task, blocked, default_folder};

/// Whether the work was done when the window closed.
#[derive(Debug, Clone, Default)]
pub struct Outcome(Arc<AtomicBool>);

impl Outcome {
    pub fn done(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Which page is shown.
#[derive(Debug)]
enum Step {
    /// This program has to go first, and the user has to do it.
    Blocked(String),
    Ask,
    /// It goes on when the app has closed.
    Waiting,
    Working,
    Done,
    Failed(String),
}

enum Event {
    Progress(f32),
    /// Whether the computer has to be restarted.
    End(Result<bool, Stop>),
}

struct Window {
    job: Job,
    plan: Plan,
    /// The user has chosen the folder.
    chosen: bool,
    license: bool,
    /// Windows has to start again until all is as it should be.
    restart: bool,
    /// This program goes when the app is installed.
    replaces: Option<String>,
    step: Step,
    progress: f32,
    events: Option<Receiver<Event>>,
    start: bool,
    outcome: Outcome,
}

pub fn run(title: &str, job: Job, plan: Plan, shot: Option<Shot>, outcome: Outcome) -> eframe::Result {
    let icon = windows::resource(ICON).unwrap_or_default();
    Start::new(title, "tidy-setup").icon(icon).fixed_size([560.0, 420.0]).one_window().shot(shot).run(
        move |cc| {
            tidy_ui::theme::install(&cc.egui_ctx);
            Box::new(Window::new(job, plan, outcome))
        },
    )
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.frame(ui);
    }
}

impl Window {
    fn new(job: Job, plan: Plan, outcome: Outcome) -> Self {
        let there = job.conflict();
        let (step, replaces) = match (there, &job.app.remover) {
            (None, _) => (Step::Ask, None),
            (Some(there), None) => (Step::Blocked(there), None),
            (Some(there), Some(_)) => (Step::Ask, Some(there)),
        };
        Self {
            job,
            plan,
            replaces,
            restart: false,
            chosen: false,
            license: false,
            step,
            progress: 0.0,
            events: None,
            start: true,
            outcome,
        }
    }

    fn begin(&mut self, ctx: &egui::Context) {
        if self.job.is_running() {
            self.step = Step::Waiting;
            return;
        }
        // The page says so, and the user has pressed Install.
        if self.replaces.is_some() && self.plan.conflicts == Conflicts::Keep {
            self.plan.conflicts = Conflicts::Remove { settings: false };
        }
        self.step = Step::Working;
        self.progress = 0.0;
        let (send, receive) = channel();
        self.events = Some(receive);
        let (job, plan, ctx) = (self.job.clone(), self.plan.clone(), ctx.clone());
        std::thread::spawn(move || {
            let tell = |event| {
                let _ = send.send(event);
                ctx.request_repaint();
            };
            let result = job.run(&plan, false, &|done| tell(Event::Progress(done)));
            tell(Event::End(result));
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Some(event) = self.events.as_ref().and_then(|e| e.try_recv().ok()) {
            match event {
                Event::Progress(done) => self.progress = done,
                Event::End(result) => {
                    self.events = None;
                    self.step = match result {
                        Ok(restart) => {
                            self.restart = restart;
                            self.outcome.0.store(true, Ordering::Relaxed);
                            Step::Done
                        }
                        Err(Stop::Running) => Step::Waiting,
                        // Asked again, and nothing has happened.
                        Err(Stop::Refused) => Step::Ask,
                        Err(e) => Step::Failed(e.text(&self.job.app.name)),
                    };
                }
            }
        }
        if matches!(self.step, Step::Waiting) {
            if !self.job.is_running() {
                self.begin(ctx);
            }
            ctx.request_repaint_after(Duration::from_millis(300));
        }
    }

    fn frame(&mut self, ui: &mut Ui) {
        let ctx = &ui.ctx().clone();
        self.poll(ctx);
        // Not in the middle of the work.
        if matches!(self.step, Step::Working) && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        tidy_ui::footer(ui, |ui| {
            let right = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right, |ui| self.buttons(ui));
        });
        tidy_ui::page(ui, |ui| match (&self.step, &self.job.task) {
            (Step::Blocked(why), _) => {
                tidy_ui::heading(
                    ui,
                    &format!("{} cannot be installed yet", self.job.app.name),
                    &blocked(why),
                );
            }
            (Step::Ask, Task::Install { .. }) => self.ask_install(ui),
            (Step::Ask, Task::Remove) => {
                let title = format!("Remove {}?", self.job.app.name);
                tidy_ui::heading(
                    ui,
                    &title,
                    "This deletes its files, its settings and its entries in Windows.",
                );
                tidy_ui::card(ui, None, |ui| {
                    let hint = match self.plan.own_folder {
                        true => "With everything in it",
                        false => "Other files in it are kept",
                    };
                    let folder = format!("{}\n{hint}", self.plan.folder.display());
                    tidy_ui::row(ui, "Folder", &folder, |_| ());
                    if !self.job.app.folders.is_empty() {
                        let who = if self.plan.all_users { "Of all users of this computer" } else { "Yours" };
                        tidy_ui::row(ui, "Settings", who, |_| ());
                    }
                });
            }
            (Step::Waiting, _) => {
                let title = format!("Close {}", self.job.app.name);
                tidy_ui::heading(ui, &title, "It is still running. Setup continues when it has closed.");
            }
            (Step::Working, task) => {
                let (title, installs) = match task {
                    Task::Install { .. } => (format!("Installing {}", self.job.app.name), true),
                    Task::Remove => (format!("Removing {}", self.job.app.name), false),
                };
                let hint = match &self.replaces {
                    Some(there) => format!("{there} is removed first. This can take several minutes."),
                    None => "This takes a moment.".into(),
                };
                tidy_ui::heading(ui, &title, &hint);
                if installs && !self.plan.all_users {
                    tidy_ui::progress(ui, "Progress", self.progress);
                }
            }
            (Step::Done, Task::Install { .. }) => {
                let title = format!("{} is installed", self.job.app.name);
                let hint = match self.restart {
                    true => "Restart the computer before you use it.",
                    false => "You find it in the Start menu.",
                };
                tidy_ui::heading(ui, &title, hint);
                tidy_ui::card(ui, None, |ui| {
                    let name = format!("Start {} now", self.job.app.name);
                    tidy_ui::row(ui, &name, "", |ui| tidy_ui::switch(ui, &name, &mut self.start));
                });
            }
            (Step::Done, Task::Remove) => {
                tidy_ui::heading(ui, &format!("{} was removed", self.job.app.name), "");
            }
            (Step::Failed(e), task) => {
                let what = if matches!(task, Task::Remove) { "removed" } else { "installed" };
                tidy_ui::heading(ui, &format!("{} was not {what}", self.job.app.name), "");
                tidy_ui::error(ui, e);
            }
        });
        self.show_license(ui);
    }

    /// The program that goes, and whether its settings do.
    fn ask_replace(&mut self, ui: &mut Ui) {
        let Some(there) = &self.replaces else { return };
        tidy_ui::card(ui, None, |ui| {
            tidy_ui::row(ui, there, "Will be removed first: both cannot be installed", |_| ());
            let mut settings = self.plan.conflicts == Conflicts::Remove { settings: true };
            tidy_ui::row(ui, "Delete its settings too", "For all users. This cannot be undone", |ui| {
                tidy_ui::switch(ui, "Delete its settings too", &mut settings)
            });
            self.plan.conflicts = Conflicts::Remove { settings };
        });
    }

    fn ask_install(&mut self, ui: &mut Ui) {
        self.ask_install_app(ui);
        self.ask_replace(ui);
    }

    fn ask_install_app(&mut self, ui: &mut Ui) {
        let Task::Install { found, .. } = &self.job.task else { return };
        let (app, new) = (&self.job.app.name, &self.job.app.version);
        let Some(found) = found else {
            tidy_ui::heading(ui, &format!("Install {app}"), &format!("Version {new}"));
            tidy_ui::card(ui, None, |ui| {
                let hint = "Needs an administrator's permission";
                let before = self.plan.all_users;
                if self.job.app.all_users {
                    tidy_ui::row(ui, "For all users of this computer", hint, |_| ());
                } else {
                    tidy_ui::row(ui, "For all users of this computer", hint, |ui| {
                        tidy_ui::switch(ui, "For all users of this computer", &mut self.plan.all_users)
                    });
                }
                if before != self.plan.all_users
                    && !self.chosen
                    && let Ok(folder) = default_folder(&self.job.app, self.plan.all_users)
                {
                    self.plan.own_folder = install::is_own(&folder, false);
                    self.plan.folder = folder;
                }
                tidy_ui::row(ui, "Folder", &self.plan.folder.display().to_string(), |ui| {
                    if tidy_ui::button(ui, "Change", Button::Normal).clicked()
                        && let Some(folder) = windows::choose_folder()
                    {
                        self.plan.folder = own_folder(folder, &self.job.app.name);
                        self.plan.own_folder = install::is_own(&self.plan.folder, false);
                        self.chosen = true;
                    }
                });
                tidy_ui::row(ui, "Desktop shortcut", "", |ui| {
                    tidy_ui::switch(ui, "Desktop shortcut", &mut self.plan.desktop)
                });
            });
            return;
        };
        let (title, hint) = match &found.version {
            old if old == new => (format!("Repair {app}"), format!("Version {new} is installed.")),
            old => (format!("Update {app}"), format!("From version {old} to {new}")),
        };
        tidy_ui::heading(ui, &title, &hint);
        tidy_ui::card(ui, None, |ui| {
            tidy_ui::row(ui, "Folder", &found.folder.display().to_string(), |_| ());
            let who = if found.all_users { "All users of this computer" } else { "Only you" };
            tidy_ui::row(ui, "Installed for", who, |_| ());
        });
    }

    fn buttons(&mut self, ui: &mut Ui) {
        let ctx = &ui.ctx().clone();
        let close = |ui: &mut Ui, text: &str, kind| {
            if tidy_ui::button(ui, text, kind).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                return true;
            }
            false
        };
        match &self.step {
            Step::Blocked(_) => {
                if tidy_ui::button(ui, "Check again", Button::Primary).clicked() {
                    self.step = self.job.conflict().map_or(Step::Ask, Step::Blocked);
                }
                close(ui, "Cancel", Button::Normal);
            }
            Step::Ask => {
                let name = match &self.job.task {
                    Task::Install { found: None, .. } => "Install",
                    Task::Install { found: Some(f), .. } if f.version == self.job.app.version => "Repair",
                    Task::Install { .. } => "Update",
                    Task::Remove => "Remove",
                };
                if tidy_ui::button(ui, name, Button::Primary).clicked() {
                    self.begin(ctx);
                }
                close(ui, "Cancel", Button::Normal);
                let installs = matches!(self.job.task, Task::Install { .. });
                if installs
                    && self.job.app.license.is_some()
                    && tidy_ui::button(ui, "Licence", Button::Quiet).clicked()
                {
                    self.license = true;
                }
            }
            Step::Waiting => {
                close(ui, "Cancel", Button::Normal);
            }
            Step::Working => {
                tidy_ui::button_enabled(ui, false, "Cancel", Button::Normal);
            }
            Step::Done => {
                let installed = matches!(self.job.task, Task::Install { .. });
                if close(ui, "Finish", Button::Primary) && installed && self.start {
                    self.job.start(&self.plan);
                }
            }
            Step::Failed(_) => {
                if tidy_ui::button(ui, "Try again", Button::Primary).clicked() {
                    self.begin(ctx);
                }
                close(ui, "Close", Button::Normal);
            }
        }
    }

    fn show_license(&mut self, ui: &Ui) {
        let Some(text) = &self.job.app.license else { return };
        let mut close = false;
        tidy_ui::dialog(ui, "Licence", 460.0, &mut self.license, |ui| {
            egui::ScrollArea::vertical().max_height(230.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.label(text);
            });
            ui.add_space(6.0);
            close = tidy_ui::button(ui, "Close", Button::Primary).clicked();
        });
        self.license &= !close;
    }
}

/// The app gets a folder of its own, not one that has other things.
fn own_folder(chosen: PathBuf, name: &str) -> PathBuf {
    if chosen.file_name().is_some_and(|f| f.eq_ignore_ascii_case(name)) { chosen } else { chosen.join(name) }
}

#[cfg(test)]
mod tests {
    use eframe::egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use tidy_pack::setup::App;

    use super::*;
    use crate::install::Found;

    /// The window at one step. Nothing in here may press Install or Remove:
    /// that would do it.
    fn window(task: Task, step: Step) -> Harness<'static, Window> {
        let app = App {
            name: "Some App".into(),
            version: "2".into(),
            license: Some("Be nice.".into()),
            ..App::default()
        };
        let job = Job { app, task, setup: r"C:\nowhere\setup.exe".into() };
        let folder = r"C:\nowhere\Some App".into();
        let plan =
            Plan { all_users: false, folder, own_folder: true, desktop: false, conflicts: Conflicts::Keep };
        let window = Window { step, ..Window::new(job, plan, Outcome::default()) };
        let builder = Harness::builder().with_size([560.0, 420.0]);
        let mut harness = builder.build_ui_state(
            |ui, w: &mut Window| {
                tidy_ui::theme::install(ui.ctx());
                w.frame(ui);
            },
            window,
        );
        harness.run_steps(3);
        harness
    }

    fn install(version: Option<&str>) -> Task {
        let folder = r"C:\nowhere\Some App".into();
        let found = version.map(|v| Found { all_users: true, folder, version: v.into() });
        Task::Install { found, files: &[] }
    }

    #[test]
    fn every_page() {
        for (task, step, texts) in [
            (install(None), Step::Ask, ["Install Some App", "Install"]),
            (install(Some("1")), Step::Ask, ["Update Some App", "Update"]),
            (install(Some("2")), Step::Ask, ["Repair Some App", "Repair"]),
            (Task::Remove, Step::Ask, ["Remove Some App?", "Remove"]),
            (
                install(None),
                Step::Blocked("Other".into()),
                ["Some App cannot be installed yet", "Check again"],
            ),
            (install(None), Step::Working, ["Installing Some App", "Cancel"]),
            (install(None), Step::Done, ["Some App is installed", "Finish"]),
            (Task::Remove, Step::Done, ["Some App was removed", "Finish"]),
            (install(None), Step::Failed("No room.".into()), ["No room.", "Try again"]),
        ] {
            let window = window(task, step);
            for text in texts {
                assert!(window.query_all_by_label(text).next().is_some(), "{text}");
            }
        }
    }

    #[test]
    fn another_program_goes() {
        let mut w = window(install(None), Step::Ask);
        w.state_mut().replaces = Some("Other 10".into());
        w.run_steps(3);
        w.get_by_label("Other 10");
        assert_eq!(w.state().plan.conflicts, Conflicts::Remove { settings: false });
        w.get_by_role_and_label(Role::CheckBox, "Delete its settings too").click();
        w.run_steps(3);
        assert_eq!(w.state().plan.conflicts, Conflicts::Remove { settings: true });
    }

    #[test]
    fn a_restart_is_asked_for() {
        let mut w = window(install(None), Step::Done);
        w.state_mut().restart = true;
        w.run_steps(3);
        w.get_by_label("Restart the computer before you use it.");
    }

    #[test]
    fn for_all_users_only() {
        let mut w = window(install(None), Step::Ask);
        w.state_mut().job.app.all_users = true;
        w.run_steps(3);
        w.get_by_label("For all users of this computer");
        assert!(w.query_by_role_and_label(Role::CheckBox, "For all users of this computer").is_none());
    }

    #[test]
    fn the_choices() {
        let mut w = window(install(None), Step::Ask);
        w.get_by_role_and_label(Role::CheckBox, "For all users of this computer").click();
        w.run_steps(3);
        assert!(w.state().plan.all_users);
        assert_eq!(w.state().plan.folder, default_folder(&w.state().job.app, true).unwrap());
        w.get_by_label("Licence").click();
        w.run_steps(3);
        w.get_by_label("Be nice.");
        w.get_by_label("Close").click();
        w.run_steps(3);
        assert!(!w.state().license);
        assert_eq!(own_folder(r"D:\Apps".into(), "Some App"), PathBuf::from(r"D:\Apps\Some App"));
        assert_eq!(own_folder(r"D:\some app".into(), "Some App"), PathBuf::from(r"D:\some app"));
    }
}
