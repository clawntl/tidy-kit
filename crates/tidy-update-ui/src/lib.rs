//! A page for updating an app, with the controls of [`tidy_ui`].
//!
//! ```no_run
//! use tidy_update_ui::{Asked, Options, Updates, update::App};
//!
//! # struct Settings { updates: Options }
//! # fn frame(ui: &mut tidy_ui::egui::Ui, updates: &mut Updates, settings: &mut Settings) {
//! // Once per frame, also when the page is not shown:
//! updates.poll(ui.ctx(), &settings.updates);
//! // In the page. The app keeps the options with its settings.
//! if let Some(asked) = updates.page(ui, &mut settings.updates) {
//!     // Save and close the window. Then, after `eframe::run_native`, call
//!     // `updates.restart()` if it is `Asked::Restart`.
//! }
//! # }
//! # let updates = Updates::new("CAN Bench", App::new("clawntl/can-bench", "can-bench", "0.3.9"));
//! ```

use std::time::SystemTime;

use tidy_ui::egui::{self, RichText, Ui};
use tidy_ui::{Button, Glyph, Row, Theme, theme};
pub use tidy_update as update;
use tidy_update::{App, Kind, Progress, Release, Updater};

/// What the user chose. The app keeps it with its other settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Offer pre-releases as well.
    pub preview: bool,
    /// Look for updates when the app starts.
    pub automatic: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { preview: false, automatic: true }
    }
}

/// What the page wants from the app.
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
    /// The first look is done, or not wanted.
    looked: bool,
    /// The list has been asked for in the page.
    by_hand: bool,
    /// The release in the version list, by its tag.
    chosen: Option<String>,
}

impl Updates {
    /// Make it when the app starts.
    pub fn new(name: &str, app: App) -> Self {
        Self::with(name, Updater::new(app))
    }

    /// With an [`Updater`] of the app's own making.
    pub fn with(name: &str, updater: Updater) -> Self {
        Self { name: name.into(), updater, looked: false, by_hand: false, chosen: None }
    }

    /// The updater itself.
    pub fn updater(&self) -> &Updater {
        &self.updater
    }

    /// Call it once per frame. Looks for updates the first time, if the user
    /// wants that.
    pub fn poll(&mut self, ctx: &egui::Context, options: &Options) {
        if !std::mem::replace(&mut self.looked, true) && options.automatic {
            self.check(ctx);
        }
        self.updater.poll();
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
        tidy_ui::card(ui, None, |ui| {
            ui.add_space(6.0);
            if self.status(ui, &progress, newer.as_ref()) {
                asked = Some(Asked::Restart);
            }
            ui.add_space(6.0);
        });
        tidy_ui::card(ui, Some("Options"), |ui| {
            let name = "Check for updates automatically";
            tidy_ui::row(ui, name, "Once, when the window opens", |ui| {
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
        // What is new in the chosen version, or else in the one on offer.
        let releases = self.updater.releases();
        let chosen = releases.iter().find(|r| Some(&r.tag) == self.chosen.as_ref());
        if let Some(release) = chosen.or(newer.as_ref()) {
            tidy_ui::title(ui, &format!("What's new in {}", release.name()));
            let height = (ui.available_height() - 8.0).max(120.0);
            egui::ScrollArea::vertical()
                .id_salt("notes")
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| notes(ui, &release.notes));
        }
        asked
    }

    /// The version, and the one thing to do about it. True to restart.
    fn status(&mut self, ui: &mut Ui, progress: &Progress, newer: Option<&Release>) -> bool {
        let managed = matches!(self.updater.kind(), Kind::Managed(_));
        let installed = format!("{} {}", self.name, self.updater.app().version);
        let (title, hint) = match (progress, newer) {
            (Progress::Checking, _) => (installed, "Checking for updates\u{2026}".into()),
            (Progress::Downloading(done, all), _) => {
                let text = format!("{} of {}", megabytes(*done), megabytes(*all));
                ("Downloading the update".into(), text)
            }
            (Progress::Installing, _) => {
                ("Installing the update".into(), "The system may ask for your permission.".into())
            }
            (Progress::Installed, _) => ("The update is installed".into(), "Restart to use it.".into()),
            (Progress::Quit, _) => ("Installing the update".into(), "The window closes now.".into()),
            // A look that nobody asked for fails quietly.
            (Progress::Failed(e), _) if self.by_hand => (installed, e.to_string()),
            (_, Some(r)) => {
                (format!("{} {} is available", self.name, r.name()), format!("Installed: {installed}"))
            }
            _ => match self.updater.checked() {
                Some(at) => (installed, format!("Up to date. Checked {}.", ago(at))),
                None => (installed, "Not checked for updates yet.".into()),
            },
        };
        let mut restart = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                tidy_ui::title(ui, &title);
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
                    let text = if managed { "Open release page" } else { "Update now" };
                    if tidy_ui::icon_button(ui, Glyph::Download, text, Button::Primary).clicked() {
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

/// Release notes: the parts of Markdown that are common in them.
fn notes(ui: &mut Ui, markdown: &str) {
    let t = Theme::of(ui.ctx());
    if markdown.trim().is_empty() {
        tidy_ui::note(ui, "This release has no notes.");
        return;
    }
    for line in markdown.lines() {
        let text = line.trim();
        if text.is_empty() {
            ui.add_space(4.0);
        } else if let Some(title) = text.strip_prefix('#') {
            let title = plain(title.trim_start_matches('#').trim());
            ui.label(RichText::new(title).font(theme::semibold(tidy_ui::size::BODY)).color(t.text));
        } else if let Some(item) = text.strip_prefix("- ").or_else(|| text.strip_prefix("* ")) {
            let deeper = (line.len() - line.trim_start().len()).min(8) as f32 * 6.0;
            ui.horizontal_top(|ui| {
                ui.add_space(6.0 + deeper);
                ui.label(RichText::new("\u{2022}").color(t.dim));
                ui.add(egui::Label::new(RichText::new(plain(item)).color(t.text)).wrap());
            });
        } else {
            ui.add(egui::Label::new(RichText::new(plain(text)).color(t.text)).wrap());
        }
    }
}

/// Without the signs for bold and code, and links as their text.
fn plain(text: &str) -> String {
    let mut rest = text.replace("**", "").replace('`', "");
    let mut out = String::new();
    while let Some(open) = rest.find('[') {
        let link = rest[open..].find("](").and_then(|middle| {
            let end = rest[open + middle..].find(')')?;
            Some((open + middle, open + middle + end))
        });
        let Some((middle, end)) = link else { break };
        out += &rest[..open];
        out += &rest[open + 1..middle];
        rest = rest[end + 1..].into();
    }
    out + &rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_without_signs() {
        assert_eq!(plain("**Fixed** `x` in [#12](https://a.b/12), and [this]"), "Fixed x in #12, and [this]");
        assert_eq!(plain("a [b](c"), "a [b](c");
    }
}
