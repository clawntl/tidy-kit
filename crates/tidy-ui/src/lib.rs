//! Controls for egui apps, drawn with a [`Theme`]: buttons, switches,
//! segments, sliders, lists, and the parts of a settings page.
//!
//! ```no_run
//! # fn page(ui: &mut egui::Ui, on: &mut bool, speed: &mut f32) {
//! tidy_ui::heading(ui, "Motion", "How the model follows your hand");
//! tidy_ui::card(ui, Some("Speed"), |ui| {
//!     tidy_ui::row(ui, "Overall", "", |ui| tidy_ui::slider(ui, "Overall", speed, 0.1..=5.0));
//!     tidy_ui::row(ui, "Reverse", "Push to pull", |ui| tidy_ui::switch(ui, "Reverse", on));
//! });
//! # }
//! ```
//!
//! Call [`tidy_theme::install`] once at the start. Every control has a name
//! for screen readers and tests, and works with the keyboard.
//!
//! An app that wants to be restyled by updating this crate leaves every colour,
//! font and size to it, and takes `egui` from here ([`egui`]).
//!
//! The look is "floating plates": what is sunk holds a value or a choice, what
//! is raised is there to press, and what floats lets the page show through.

mod controls;
mod icon;
mod list;
mod motion;
mod page;
mod quick;

pub use controls::{
    Button, Choice, amount, button, button_enabled, compact_tabs, dropdown, icon_button, icon_tabs,
    icon_toggle, level, picker, search, segments, slider, switch, tabs, text_field, wide_button,
};
pub use icon::{Glyph, Icon, paint_icon};
pub use list::{Row, group, list, list_row};
pub use motion::appear;
pub use page::{
    Status, badge, beside, caption, card, columns, dialog, error, field, footer, groove, heading,
    heading_with, note, page, picture_row, progress, row, rule, sidebar, stage, status, status_bar, title,
    warning,
};
pub use quick::{Edit, Ends, More, Pressed, Tile, back, edit_tiles, slider_line, strip, tiles, tool};
pub use tidy_icons as icons;
pub use tidy_theme::{self as theme, Theme, size};

pub use egui;

use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, FontId, Rect, Response, Stroke, StrokeKind, Ui};

/// Paints one line, cut off with "…" at the right end of `rect`. Gives its
/// width.
fn paint_line(ui: &Ui, rect: Rect, text: &str, font: FontId, ink: Color32) -> f32 {
    let mut job = LayoutJob::simple_singleline(text.into(), font, ink);
    job.wrap = TextWrapping::truncate_at_width(rect.width().max(0.0));
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let size = galley.size();
    let at = egui::pos2(rect.left(), rect.center().y - size.y / 2.0);
    ui.painter().galley(at, galley, ink);
    size.x
}

fn width_of(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(text.into(), font, Color32::WHITE)).size().x
}

/// Paints a raised piece.
fn plate(ui: &Ui, rect: Rect, radius: u8, fill: Color32) {
    let shadow = Theme::of(ui.ctx()).plate_shadow();
    if ui.is_enabled() {
        ui.painter().add(shadow.as_shape(rect, radius));
    }
    ui.painter().rect_filled(rect, radius, faded(ui, fill));
}

/// The ring around what has the keyboard.
fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: f32) {
    if response.has_focus() {
        let stroke = Stroke::new(2.0, Theme::of(ui.ctx()).accent);
        ui.painter().rect_stroke(rect.expand(2.0), radius + 2.0, stroke, StrokeKind::Outside);
    }
}

/// Goes to 1 while `on`, and back to 0: for a highlight that does not jump.
fn glow(ui: &Ui, response: &Response, name: &str, on: bool) -> f32 {
    ui.ctx().animate_bool(response.id.with(name), on)
}

fn hand(ui: &Ui, response: &Response) {
    if response.hovered() && ui.is_enabled() {
        ui.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// Fades what belongs to a control that is off.
fn faded(ui: &Ui, colour: Color32) -> Color32 {
    if ui.is_enabled() { colour } else { colour.gamma_multiply(0.45) }
}
