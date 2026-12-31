//! Tells about updates of an app and installs them, with the controls of
//! [`tidy_ui`]: a page, a dialog, and a button for the list of pages.
//!
//! ```no_run
//! use tidy_update_ui::{Asked, Options, Updates, update::App};
//!
//! # struct Settings { updates: Options }
//! # fn frame(ui: &mut tidy_ui::egui::Ui, updates: &mut Updates, settings: &mut Settings) {
//! // Once per frame, also when the page is not shown. Looks for updates when
//! // the app starts and every six hours:
//! updates.poll(ui.ctx(), &settings.updates);
//! // In the list of pages, for as long as there is an update:
//! updates.reminder(ui, &settings.updates);
//! // In the page. The app keeps the options with its settings.
//! let mut asked = updates.page(ui, &mut settings.updates);
//! // On every page, last. Opens by itself once for each new version:
//! asked = asked.or(updates.prompt(ui, &settings.updates));
//! if let Some(asked) = asked {
//!     // Save and close the window. Then, after `eframe::run_native`, call
//!     // `updates.restart()` if it is `Asked::Restart`.
//! }
//! # }
//! # let updates = Updates::new("CAN Bench", App::new("clawntl/can-bench", "can-bench", "0.3.9"));
//! ```

mod notes;

use std::time::{Duration, SystemTime};

use tidy_ui::egui::{self, Ui};
use tidy_ui::{Button, Glyph, Row};
pub use tidy_update as update;
use tidy_update::{App, Kind, Progress, Release, Updater};

/// What the user chose. The app keeps it with its other settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Offer pre-releases as well.
    pub preview: bool,
    /// Look for updates when the app starts, and every six hours.
    pub automatic: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { preview: false, automatic: true }
    }
}

/// A look this long ago is as good as a new one when the window comes to the
/// front.
const RECENT: Duration = Duration::from_secs(600);

/// What the page or the dialog wants from the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Close, then start again with [`Updates::restart`].
    Restart,
    /// Close: an installer waits for that, and starts the new version.
    Close,
}

/// The page and its state.
pub struct Updates {
    /// Of the app, for people.
    name: String,
    updater: Updater,
    /// The list has been asked for in the page.
    by_hand: bool,
    /// The release in the version list, by its tag.
    chosen: Option<String>,
    /// The newest release that the user has been told about, by its tag.
    told: Option<String>,
    /// The dialog is open.
    open: bool,
    /// The window was in front in the last frame.
    front: bool,
    /// Height of what is below the notes on the page.
    below: f32,
}

impl Updates {
    /// Make it when the app starts.
    pub fn new(name: &str, app: App) -> Self {
        Self::with(name, Updater::new(app))
    }

    /// With an [`Updater`] of the app's own making.
    pub fn with(name: &str, updater: Updater) -> Self {
        Self {
            name: name.into(),
            updater,
            by_hand: false,
            chosen: None,
            told: None,
            open: false,
            front: false,
            below: 240.0,
        }
    }

    /// The updater itself.
    pub fn updater(&self) -> &Updater {
        &self.updater
    }

    /// Call it once per frame. If the user wants that, it looks for updates
    /// the first time and then every six hours ([`update::EVERY`]), and when
    /// the window comes to the front: something else, such as an icon next to
    /// the clock, may have told the user about one that it does not know yet.
    pub fn poll(&mut self, ctx: &egui::Context, options: &Options) {
        self.updater.poll();
        let front = ctx.input(|i| i.focused);
        let came = !std::mem::replace(&mut self.front, front) && front;
        if !options.automatic {
            return;
        }
        // Not each time that the user changes between windows.
        let recent = |at: SystemTime| at.elapsed().is_ok_and(|ago| ago < RECENT);
        let old = came && !self.updater.checked().is_some_and(recent);
        match self.updater.due().map(|wait| if old { Duration::ZERO } else { wait }) {
            Some(wait) if wait.is_zero() => {
                self.by_hand = false;
                self.check(ctx);
            }
            // A window that nobody uses has no frames otherwise.
            Some(wait) => ctx.request_repaint_after(wait),
            None => {}
        }
    }

    /// Whether there is a newer version, for example for a dot in a list of
    /// pages.
    pub fn available(&self, options: &Options) -> bool {
        self.updater.available(options.preview).is_some()
    }

    /// Starts the new version. The old window has to be closed by then.
    pub fn restart(&self) -> std::io::Result<()> {
        self.updater.restart()
    }

    fn check(&mut self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        self.updater.check(move || ctx.request_repaint());
    }

    /// Shows the page.
    pub fn page(&mut self, ui: &mut Ui, options: &mut Options) -> Option<Asked> {
        let mut asked = None;
        let progress = self.updater.progress().clone();
        if progress == Progress::Quit {
            asked = Some(Asked::Close);
        }
        let newer = self.updater.available(options.preview).cloned();
        // The chosen version, or else the one on offer, or this one.
        let releases = self.updater.releases();
        let chosen = releases.iter().find(|r| Some(&r.tag) == self.chosen.as_ref());
        let this = || releases.iter().find(|r| self.updater.is_current(r));
        let shown = chosen.or(newer.as_ref()).or_else(this).cloned();
        let bottom = ui.available_rect_before_wrap().bottom();
        tidy_ui::card(ui, None, |ui| {
            ui.add_space(6.0);
            if self.status(ui, &progress, newer.as_ref(), shown.as_ref()) {
                asked = Some(Asked::Restart);
            }
            if let Some(release) = &shown {
                ui.add_space(4.0);
                tidy_ui::rule(ui);
                ui.add_space(8.0);
                // As high as leaves the options in sight.
                let room = bottom - ui.cursor().top() - self.below - 34.0;
                scroll(ui, room.max(120.0), release);
            }
            ui.add_space(6.0);
        });
        let top = ui.cursor().top();
        tidy_ui::card(ui, Some("Options"), |ui| {
            let name = "Check for updates automatically";
            tidy_ui::row(ui, name, "When it starts, and every 6 hours", |ui| {
                tidy_ui::switch(ui, name, &mut options.automatic)
            });
            tidy_ui::rule(ui);
            tidy_ui::row(
                ui,
                "Release channel",
                "Preview has new features earlier, and may be less stable",
                |ui| tidy_ui::segments(ui, &mut options.preview, &[(false, "Stable"), (true, "Preview")]),
            );
            tidy_ui::rule(ui);
            tidy_ui::row(ui, "Version", "Install a certain version, also an older one", |ui| {
                self.versions(ui, &progress);
            });
        });
        let below = ui.cursor().top() - top;
        if (below - self.below).abs() > 0.5 {
            self.below = below;
            ui.ctx().request_discard("the options have another height");
        }
        // It says so here: no need for the dialog.
        if let Some(r) = &newer {
            self.told = Some(r.tag.clone());
        }
        asked
    }

    /// The version that the user can update to, for a [`notice`].
    pub fn newer(&self, options: &Options) -> Option<String> {
        self.updater.available(options.preview).map(Release::name)
    }

    /// A button for the bottom of the list of pages, while there is a newer
    /// version. It opens the dialog of [`Updates::prompt`]. Takes no room if
    /// there is nothing to say.
    pub fn reminder(&mut self, ui: &mut Ui, options: &Options) {
        let name = self.updater.available(options.preview).map(Release::name);
        let (icon, text) = match self.updater.progress() {
            Progress::Installed => (Glyph::Reset, "Restart to update".into()),
            Progress::Downloading(..) | Progress::Installing | Progress::Quit => {
                (Glyph::Download, "Updating\u{2026}".into())
            }
            _ => match name {
                Some(name) => (Glyph::Download, format!("Update to {name}")),
                None => return,
            },
        };
        if tidy_ui::wide_button(ui, icon, &text, Button::Primary).clicked() {
            self.open = true;
        }
    }

    /// Whether [`Updates::reminder`] shows something, to leave room for it.
    pub fn reminds(&self, options: &Options) -> bool {
        use Progress::{Downloading, Installed, Installing, Quit};
        self.available(options)
            || matches!(self.updater.progress(), Downloading(..) | Installing | Installed | Quit)
    }

    /// Call it on every page, after everything else. Asks the user to update,
    /// in a dialog that opens by itself once for each new version, unless the
    /// page has said so, and with the button of [`Updates::reminder`].
    pub fn prompt(&mut self, ui: &mut Ui, options: &Options) -> Option<Asked> {
        let progress = self.updater.progress().clone();
        let newer = self.updater.available(options.preview).cloned();
        if let Some(r) = newer.as_ref().filter(|r| Some(&r.tag) != self.told.as_ref()) {
            self.told = Some(r.tag.clone());
            self.open = true;
        }
        let mut asked = (progress == Progress::Quit).then_some(Asked::Close);
        let Some(r) = newer.filter(|_| self.open) else {
            return asked;
        };
        let mut open = true;
        let mut close = false;
        tidy_ui::dialog(ui, "Update available", 520.0, &mut open, |ui| {
            ui.add_space(4.0);
            notes::head(ui, &r.name(), Some(&r));
            ui.add_space(14.0);
            // Not higher than the window.
            let room = ui.ctx().content_rect().height() - 270.0;
            scroll(ui, room.clamp(120.0, 440.0), &r);
            ui.add_space(12.0);
            let managed = matches!(self.updater.kind(), Kind::Managed(_));
            let error = match &progress {
                Progress::Failed(e) if self.by_hand => Some(e.to_string()),
                _ => None,
            };
            if let Some(e) = &error {
                tidy_ui::error(ui, e);
                ui.add_space(4.0);
            }
            if let Progress::Downloading(done, all) = progress {
                tidy_ui::note(ui, &format!("Downloading: {} of {}", megabytes(done), megabytes(all)));
                tidy_ui::progress(ui, "Download", done as f32 / all.max(1) as f32);
                ui.add_space(6.0);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match progress {
                Progress::Installed => {
                    if tidy_ui::button(ui, "Restart now", Button::Primary).clicked() {
                        asked = Some(Asked::Restart);
                    }
                    close = tidy_ui::button(ui, "Later", Button::Normal).clicked();
                }
                Progress::Downloading(..) | Progress::Installing | Progress::Quit => {
                    close = tidy_ui::button(ui, "Hide", Button::Normal).clicked();
                    if progress == Progress::Installing {
                        tidy_ui::note(ui, "Installing. The system may ask for your permission.");
                    }
                }
                _ => {
                    let text = match (managed, &error) {
                        (true, _) => "Open release page",
                        (false, Some(_)) => "Try again",
                        (false, None) => "Update now",
                    };
                    // Not while it looks again.
                    let ready = !self.updater.busy();
                    if tidy_ui::button_enabled(ui, ready, text, Button::Primary).clicked() {
                        self.install(ui, &r.tag, &r.page);
                        close = managed;
                    }
                    close |= tidy_ui::button(ui, "Later", Button::Normal).clicked();
                }
            });
        });
        self.open = open && !close;
        asked
    }

    /// The version that the page shows, how things are, and the one thing to
    /// do about it. True to restart.
    fn status(
        &mut self,
        ui: &mut Ui,
        progress: &Progress,
        newer: Option<&Release>,
        shown: Option<&Release>,
    ) -> bool {
        let managed = matches!(self.updater.kind(), Kind::Managed(_));
        let installed = &self.updater.app().version;
        let title = shown.map_or(installed.clone(), Release::name);
        let current = shown.is_none_or(|r| self.updater.is_current(r));
        let on_offer = newer.filter(|n| shown.is_some_and(|s| s.tag == n.tag));
        let hint = match progress {
            Progress::Checking => "Checking for updates\u{2026}".into(),
            Progress::Downloading(done, all) => {
                format!("Downloading: {} of {}", megabytes(*done), megabytes(*all))
            }
            Progress::Installing => "Installing. The system may ask for your permission.".into(),
            Progress::Installed => "Installed. Restart to use it.".into(),
            Progress::Quit => "Installing. The window closes now.".into(),
            // A look that nobody asked for fails quietly.
            Progress::Failed(e) if self.by_hand => e.to_string(),
            _ if on_offer.is_some() => format!("Update available. You have {} {installed}.", self.name),
            _ if !current => format!("You have {} {installed}.", self.name),
            _ if newer.is_some() => "This is the version you have.".into(),
            _ => match self.updater.checked() {
                Some(at) => format!("Up to date. Checked {}.", ago(at)),
                None => "Not checked for updates yet.".into(),
            },
        };
        let mut restart = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                notes::head(ui, &title, shown);
                match progress {
                    Progress::Failed(_) if self.by_hand => tidy_ui::error(ui, &hint),
                    _ => tidy_ui::note(ui, &hint),
                }
            });
            let right = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right, |ui| {
                if *progress == Progress::Installed {
                    restart = tidy_ui::button(ui, "Restart now", Button::Primary).clicked();
                    return;
                }
                if self.updater.busy() || *progress == Progress::Quit {
                    return;
                }
                if let Some(r) = newer {
                    let text = match (managed, on_offer) {
                        (true, _) => "Open release page".into(),
                        (false, Some(_)) => "Update now".into(),
                        // Another one is shown.
                        (false, None) => format!("Update to {}", r.name()),
                    };
                    if tidy_ui::icon_button(ui, Glyph::Download, &text, Button::Primary).clicked() {
                        self.install(ui, &r.tag, &r.page);
                    }
                }
                if tidy_ui::button(ui, "Check now", Button::Normal).clicked() {
                    self.by_hand = true;
                    self.check(ui.ctx());
                }
            });
        });
        if let Progress::Downloading(done, all) = progress {
            ui.add_space(6.0);
            tidy_ui::progress(ui, "Download", *done as f32 / (*all).max(1) as f32);
        }
        if managed {
            let kind = self.updater.kind();
            tidy_ui::note(ui, &format!("Not updated from here: this copy is {kind}."));
        }
        restart
    }

    fn install(&mut self, ui: &Ui, tag: &str, page: &str) {
        self.by_hand = true;
        if matches!(self.updater.kind(), Kind::Managed(_)) {
            let _ = update::open_page(page);
            return;
        }
        let ctx = ui.ctx().clone();
        self.updater.install(tag, move || ctx.request_repaint());
    }

    /// The list of versions, and a button for the chosen one. From the right.
    fn versions(&mut self, ui: &mut Ui, progress: &Progress) {
        let u = &self.updater;
        let chosen = u.releases().iter().find(|r| Some(&r.tag) == self.chosen.as_ref()).cloned();
        let ready = !u.busy() && !matches!(progress, Progress::Installed | Progress::Quit);
        let good = chosen.as_ref().is_some_and(|r| u.installable(r) && !u.is_current(r));
        let install = tidy_ui::button_enabled(ui, ready && good, "Install", Button::Normal);
        if let Some(r) = chosen.as_ref().filter(|_| install.clicked()) {
            self.install(ui, &r.tag, &r.page);
        }
        let shown = match &chosen {
            Some(r) => r.name(),
            None if self.updater.releases().is_empty() => "No versions found".into(),
            None => "Choose a version".into(),
        };
        let some = !self.updater.releases().is_empty();
        ui.add_enabled_ui(some, |ui| {
            tidy_ui::picker(ui, "Versions", &shown, None, 240.0, |ui| self.list(ui));
        });
    }

    fn list(&mut self, ui: &mut Ui) -> bool {
        let u = &self.updater;
        let mut chosen = None;
        egui::ScrollArea::vertical().max_height(8.5 * tidy_ui::size::ROW).show(ui, |ui| {
            for r in u.releases() {
                let note = if u.is_current(r) {
                    "Installed"
                } else if !u.installable(r) {
                    "Not for this system"
                } else if r.preview {
                    "Preview"
                } else {
                    &r.date
                };
                let name = r.name();
                let selected = self.chosen.as_ref() == Some(&r.tag);
                let row = Row { name: &name, note, selected, ..Row::default() };
                if tidy_ui::list_row(ui, row).clicked() {
                    chosen = Some(r.tag.clone());
                }
            }
        });
        let done = chosen.is_some();
        self.chosen = chosen.or(self.chosen.take());
        done
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

fn ago(at: SystemTime) -> String {
    match at.elapsed().map_or(0, |d| d.as_secs() / 60) {
        0 => "just now".into(),
        1 => "a minute ago".into(),
        m @ 2..60 => format!("{m} minutes ago"),
        60..120 => "an hour ago".into(),
        m => format!("{} hours ago", m / 60),
    }
}

/// The notes of a release, up to this height.
fn scroll(ui: &mut Ui, height: f32, release: &Release) {
    egui::ScrollArea::vertical()
        .id_salt(("notes", &release.tag))
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Clear of the bar.
            ui.set_max_width(ui.available_width() - 8.0);
            notes::show(ui, release);
        });
}

/// Says that there is a newer version, with a button: for the panel of an icon
/// next to the clock (`tidy-tray`), which learns of it from an
/// [`update::Watch`]. True once the button is pressed; the app then opens its
/// window, where [`Updates::prompt`] does the rest.
pub fn notice(ui: &mut Ui, version: &str) -> bool {
    let pressed = tidy_ui::card(ui, None, |ui| {
        tidy_ui::row(ui, "Update available", &format!("Version {version}"), |ui| {
            tidy_ui::button(ui, "Update", Button::Primary).clicked()
        })
    });
    pressed.inner
}
