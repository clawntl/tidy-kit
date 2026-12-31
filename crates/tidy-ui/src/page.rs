//! The parts of a settings page.

use egui::{
    Align, Frame, InnerResponse, Layout, Margin, Rect, Response, RichText, Role, Sense, Stroke, Ui,
    WidgetInfo, vec2,
};
use tidy_theme::{Theme, regular, semibold, size};

use crate::motion::{TIME, moves};
use crate::{faded, paint_line};

/// The panel with the list of pages, at the left edge.
pub fn sidebar<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = Theme::of(ui.ctx());
    let frame =
        Frame::NONE.fill(t.background).inner_margin(Margin { left: 12, right: 0, top: 12, bottom: 8 });
    egui::Panel::left("tidy-sidebar")
        .exact_size(size::SIDEBAR)
        .resizable(false)
        .show_separator_line(false)
        .frame(frame)
        .show(ui, add)
}

/// Something sunk, for a list of raised pieces. As wide as there is room.
pub fn groove<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = Theme::of(ui.ctx());
    Frame::NONE
        .fill(t.groove)
        .corner_radius(size::GROOVE_RADIUS)
        .inner_margin(Margin::same(size::GROOVE_MARGIN))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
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
        .inner_margin(Margin::symmetric(14, 6))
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
    let height = if hint.is_empty() { 40.0 } else { 48.0 };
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

/// A line for a setting that is easier to grasp from a picture, which the app
/// paints into the square it gets. `add` starts at the right end.
pub fn picture_row<R>(
    ui: &mut Ui,
    picture: impl FnOnce(&Ui, Rect),
    name: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    const SIDE: f32 = 40.0;
    let t = Theme::of(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let (square, _) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::hover());
        picture(ui, square);
        let (rect, response) = ui.allocate_exact_size(vec2(94.0, SIDE), Sense::hover());
        paint_line(ui, rect, name, regular(size::BODY), faded(ui, t.text));
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), name));
        ui.with_layout(Layout::right_to_left(Align::Center), add).inner
    })
    .inner
}

/// The name of a few rows, small.
pub fn caption(ui: &mut Ui, text: &str) {
    let t = Theme::of(ui.ctx());
    ui.label(RichText::new(text).font(semibold(size::SMALL)).color(faded(ui, t.dim)));
}

/// A name with its control right after it, filling the rest of the line. For
/// narrow places like the card of a [`stage`].
pub fn field<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Theme::of(ui.ctx());
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(vec2(72.0, size::CONTROL), Sense::hover());
        paint_line(ui, rect, name, regular(size::BODY), faded(ui, t.text));
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), name));
        add(ui)
    })
    .inner
}

/// A picture that fills the rest of the page, with a card floating over its
/// lower part, up to `width` wide. `picture` gets the part that the card leaves
/// free.
pub fn stage(ui: &mut Ui, width: f32, picture: impl FnOnce(&mut Ui, Rect), card: impl FnOnce(&mut Ui)) {
    const GAP: f32 = 10.0;
    let t = Theme::of(ui.ctx());
    let area = ui.available_rect_before_wrap();
    let id = ui.scope_id().with("tidy-stage");
    let height: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(150.0);
    let back = &mut ui.new_child(egui::UiBuilder::new().id_salt("picture").max_rect(area));
    back.shrink_clip_rect(area);
    let top = area.bottom() - GAP - height;
    picture(back, area.with_max_y(top - GAP));

    let width = (area.width() - 2.0 * GAP).min(width);
    let place = Rect::from_min_size(egui::pos2(area.center().x - width / 2.0, top), vec2(width, height));
    // What is behind the card is not there for the pointer.
    ui.interact(place, id, Sense::click_and_drag());
    let front = &mut ui.new_child(egui::UiBuilder::new().id_salt("card").max_rect(place));
    let shown = t.glass_frame().inner_margin(Margin::symmetric(16, 12)).show(front, |ui| {
        ui.set_width(ui.available_width());
        card(ui);
    });
    let now = shown.response.rect.height();
    if (now - height).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(id, now));
        ui.ctx().request_discard("the card of a stage has another height");
    }
    ui.advance_cursor_after_rect(area);
}

/// A picture that fills the rest of the page, with a card of this width at its
/// right. The card is as high as what is in it, with its middle next to that of
/// the picture, glides to a new height, and scrolls if there is more than fits. `picture` gets the part
/// at the left.
pub fn beside(ui: &mut Ui, width: f32, picture: impl FnOnce(&mut Ui, Rect), card: impl FnOnce(&mut Ui)) {
    const GAP: f32 = 28.0;
    const PADDING: Margin = Margin::symmetric(20, 18);
    let t = Theme::of(ui.ctx());
    let area = ui.available_rect_before_wrap();
    let split = area.right() - width.min(area.width());
    // As far from the list of pages as from the card.
    let left = area.with_min_x(area.left() + GAP - 22.0).with_max_x(split - GAP);
    let back = &mut ui.new_child(egui::UiBuilder::new().id_salt("picture").max_rect(left));
    back.shrink_clip_rect(left);
    picture(back, left);

    let id = ui.scope_id().with("tidy-beside");
    let known: Option<f32> = ui.ctx().data(|d| d.get_temp(id));
    let height = match known {
        Some(height) if moves(ui) => ui.ctx().animate_value_with_time(id, height, TIME),
        _ => known.unwrap_or(area.height()),
    };
    let frame = t.glass_frame().inner_margin(PADDING);
    let around = frame.total_margin().sum();
    let corner = egui::pos2(split, area.center().y - height / 2.0);
    let place = Rect::from_min_size(corner, vec2(area.right() - split, height));
    let inside = place - frame.total_margin();
    ui.painter().add(frame.paint(inside));
    // Room for all of it also if it is higher now than it was.
    let room = Rect::from_min_size(inside.min, vec2(inside.width(), area.height() - around.y));
    let front = &mut ui.new_child(egui::UiBuilder::new().id_salt("card").max_rect(room));
    if known.is_some_and(|known| (known - height).abs() > 0.5) {
        front.shrink_clip_rect(place);
    }
    let shown = egui::ScrollArea::vertical().max_height(room.height()).show(front, |ui| {
        ui.set_width(ui.available_width());
        card(ui);
    });
    let now = shown.content_size.y.min(room.height()) + around.y;
    if known.is_none_or(|known| (now - known).abs() > 0.5) {
        ui.ctx().data_mut(|d| d.insert_temp(id, now));
        if known.is_some() && moves(ui) {
            ui.ctx().request_repaint();
        } else {
            ui.ctx().request_discard("the card beside a picture has another height");
        }
    }
    ui.advance_cursor_after_rect(area);
}

/// Something to finish first, in the middle of the window. The rest of the
/// window is dimmed and waits; Esc and a click outside close it.
pub fn dialog<R>(
    ui: &Ui,
    title: &str,
    width: f32,
    open: &mut bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    if !*open {
        return None;
    }
    let t = Theme::of(ui.ctx());
    // Text over text: less shows through than of a card.
    let frame = Theme { see_through: 0.15 * t.see_through, ..t }.glass_frame().inner_margin(Margin::same(18));
    let shown = egui::Modal::new(egui::Id::unique(("tidy-dialog", title)))
        .frame(frame)
        .backdrop_color(t.shadow.gamma_multiply(0.6))
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
            self::title(ui, title);
            ui.add_space(2.0);
            add(ui)
        });
    if shown.should_close() {
        *open = false;
    }
    Some(shown.inner)
}

/// How much of something is done, from 0 to 1. As wide as there is room.
pub fn progress(ui: &mut Ui, name: &str, done: f32) {
    let t = Theme::of(ui.ctx());
    let done = done.clamp(0.0, 1.0);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, t.groove);
    let filled = rect.with_max_x(rect.left() + (rect.width() * done).max(6.0));
    ui.painter().rect_filled(filled, 3.0, t.primary);
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ProgressIndicator, true, name);
        info.value = Some(f64::from(done));
        info
    });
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
    let frame = Frame::NONE.fill(t.background).inner_margin(Margin::symmetric(16, 6));
    egui::Panel::bottom("tidy-footer")
        .exact_size(44.0)
        .show_separator_line(false)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| ui.with_layout(Layout::left_to_right(Align::Center), add).inner)
}

/// The strip along the bottom of the whole window, for how things are: `left`
/// for the device or the connection, `right` (from the right end) for the
/// rest. Call it before the [`sidebar`].
pub fn status_bar(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    let t = Theme::of(ui.ctx());
    let frame = Frame::NONE.fill(t.groove).inner_margin(Margin::symmetric(16, 0));
    egui::Panel::bottom("tidy-status")
        .exact_size(30.0)
        .show_separator_line(false)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                left(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), right);
            });
        });
}

/// How something is, for the dot in front of a [`status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Only text, without a dot.
    Plain,
    /// It is there, or works.
    Good,
    /// It is not there.
    Idle,
    /// It needs attention.
    Warning,
    /// It went wrong.
    Error,
}

/// A short text with a dot that says how it is, for a [`status_bar`].
pub fn status(ui: &mut Ui, status: Status, text: &str) -> Response {
    let t = Theme::of(ui.ctx());
    let dot = if status == Status::Plain { 0.0 } else { 16.0 };
    let font = regular(size::SMALL + 0.5);
    let width = crate::width_of(ui, text, font.clone()) + 1.0 + dot;
    let room = vec2(width.min(ui.available_width()), 20.0);
    let (rect, response) = ui.allocate_exact_size(room, Sense::hover());
    let at = egui::pos2(rect.left() + 4.0, rect.center().y);
    match status {
        Status::Plain => {}
        Status::Idle => {
            ui.painter().circle_stroke(at, 3.3, Stroke::new(1.4, t.dim));
        }
        Status::Good => {
            ui.painter().circle_filled(at, 4.0, t.good);
        }
        Status::Warning => {
            ui.painter().circle_filled(at, 4.0, t.warning);
        }
        Status::Error => {
            ui.painter().circle_filled(at, 4.0, t.error);
        }
    }
    let ink = match status {
        Status::Error => t.error,
        Status::Warning => t.warning,
        Status::Good => t.text,
        Status::Plain | Status::Idle => t.dim,
    };
    paint_line(ui, rect.with_min_x(rect.left() + dot), text, font, ink);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    response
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
