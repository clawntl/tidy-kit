//! The parts of a settings page.

use egui::{
    Align, Frame, InnerResponse, Layout, Margin, RichText, Role, Sense, Stroke, Ui, WidgetInfo, vec2,
};
use tidy_theme::{Theme, regular, semibold, size};

use crate::{faded, paint_line};

/// The panel with the list of pages, at the left edge.
pub fn sidebar<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = Theme::of(ui.ctx());
    let frame = Frame::NONE.fill(t.sidebar).inner_margin(Margin::same(10));
    egui::Panel::left("tidy-sidebar").exact_size(size::SIDEBAR).resizable(false).frame(frame).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        add(ui)
    })
}

/// A page's title and what the page is for.
pub fn heading(ui: &mut Ui, title: &str, hint: &str) {
    heading_with(ui, title, hint, |_| ());
}

/// [`heading`], with controls at the right end.
pub fn heading_with<R>(ui: &mut Ui, title: &str, hint: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Theme::of(ui.ctx());
    let out = ui
        .horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.label(RichText::new(title).font(semibold(size::HEADING)).color(t.text));
            ui.with_layout(Layout::right_to_left(Align::Center), add).inner
        })
        .inner;
    if !hint.is_empty() {
        note(ui, hint);
    }
    ui.add_space(8.0);
    out
}

/// A paragraph of less important text.
pub fn note(ui: &mut Ui, text: &str) {
    let t = Theme::of(ui.ctx());
    ui.label(RichText::new(text).color(t.dim));
}

/// A group of settings in an outline, with a title above it.
pub fn card<R>(ui: &mut Ui, title: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = Theme::of(ui.ctx());
    if let Some(text) = title {
        self::title(ui, text);
    }
    let out = Frame::NONE
        .fill(t.card)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(size::CARD_RADIUS)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        });
    ui.add_space(8.0);
    out
}

/// One setting: its name, a hint under it, and its control at the right end.
pub fn row<R>(ui: &mut Ui, name: &str, hint: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Theme::of(ui.ctx());
    let height = if hint.is_empty() { 36.0 } else { 46.0 };
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.set_min_height(height);
            let out = add(ui);
            let room = vec2(ui.available_width(), height);
            let (rect, response) = ui.allocate_exact_size(room, Sense::hover());
            let ink = faded(ui, t.text);
            if hint.is_empty() {
                paint_line(ui, rect, name, regular(size::BODY), ink);
            } else {
                let (top, bottom) = rect.shrink2(vec2(0.0, 5.0)).split_top_bottom_at_fraction(0.54);
                paint_line(ui, top, name, regular(size::BODY), ink);
                paint_line(ui, bottom, hint, regular(size::SMALL), faded(ui, t.dim));
            }
            response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), name));
            out
        },
    )
    .inner
}

/// A thin line between rows.
pub fn rule(ui: &mut Ui) {
    let t = Theme::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, t.rule));
}

/// A small word in an outline, such as "Changed".
pub fn badge(ui: &mut Ui, text: &str) {
    let t = Theme::of(ui.ctx());
    Frame::NONE.fill(t.selected).corner_radius(4).inner_margin(Margin::symmetric(6, 1)).show(ui, |ui| {
        ui.label(RichText::new(text).font(semibold(size::SMALL)).color(t.selected_text));
    });
}

/// The strip along the bottom, for a message and the window's buttons.
/// Call it before the page itself.
pub fn footer<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = Theme::of(ui.ctx());
    let frame = Frame::NONE.fill(t.sidebar).inner_margin(Margin::symmetric(12, 6));
    egui::Panel::bottom("tidy-footer")
        .exact_size(40.0)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| ui.with_layout(Layout::left_to_right(Align::Center), add).inner)
}

/// The rest of the window: the page itself. Call it last.
pub fn page<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = Theme::of(ui.ctx());
    let frame = Frame::NONE.fill(t.background).inner_margin(Margin::symmetric(22, 16));
    egui::CentralPanel::default().frame(frame).show(ui, add)
}

/// A list at the left and what is chosen in it at the right. Each scrolls on
/// its own; the right one starts at the top again when `chosen` changes.
pub fn columns(
    ui: &mut Ui,
    chosen: impl std::hash::Hash + std::fmt::Debug,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui),
) {
    const GAP: f32 = 18.0;
    let area = ui.available_rect_before_wrap();
    let split = area.left() + (area.width() * 0.4).clamp(240.0, 330.0);
    let (list, mut detail) = (area.with_max_x(split), area);
    detail.min.x = split + GAP;
    let column = |ui: &mut Ui, rect, id: egui::IdSalt, add: Box<dyn FnOnce(&mut Ui) + '_>| {
        let ui = &mut ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect));
        egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
            // Clear of the bar.
            ui.set_max_width(ui.available_width() - 8.0);
            add(ui);
        });
    };
    column(ui, list, egui::IdSalt::new("left"), Box::new(left));
    column(ui, detail, egui::IdSalt::new(("right", chosen)), Box::new(right));
    ui.advance_cursor_after_rect(area);
}

/// A title inside a page or a card.
pub fn title(ui: &mut Ui, text: &str) {
    let t = Theme::of(ui.ctx());
    ui.label(RichText::new(text).font(semibold(size::TITLE)).color(t.text));
}

/// Says that something went wrong.
pub fn error(ui: &mut Ui, text: &str) {
    let t = Theme::of(ui.ctx());
    ui.label(RichText::new(text).color(t.error));
}

/// Says that something needs attention.
pub fn warning(ui: &mut Ui, text: &str) {
    let t = Theme::of(ui.ctx());
    ui.label(RichText::new(text).color(t.warning));
}
