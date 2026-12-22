//! Lists to choose one line from.

use egui::{Frame, InnerResponse, Margin, Rect, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use tidy_theme::{Theme, regular, semibold, size};

use crate::{faded, focus_ring, hand, paint_line};

/// Where the second column starts.
const DETAIL: f32 = 66.0;

/// One line of a list.
#[derive(Debug, Clone, Copy, Default)]
pub struct Row<'a> {
    /// What it is.
    pub name: &'a str,
    /// What it is set to, in a second column.
    pub detail: &'a str,
    /// It is the chosen one.
    pub selected: bool,
    /// Marks it with a dot: the user changed it.
    pub changed: bool,
}

/// Shows a line; a click chooses it.
pub fn list_row(ui: &mut Ui, row: Row) -> Response {
    let t = Theme::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::click());
    let on = row.selected;
    if on || response.hovered() || response.has_focus() {
        let fill = if on { t.selected } else { t.hover };
        ui.painter().rect_filled(rect, size::RADIUS, fill);
    }
    let ink = faded(ui, if on { t.selected_text } else { t.text });
    let mut end = rect.right() - 10.0;
    if row.changed {
        ui.painter().circle_filled(pos2(end - 3.0, rect.center().y), 3.0, t.accent);
        end -= 12.0;
    }
    let left = rect.left() + 10.0;
    let font = if on { semibold(size::BODY) } else { regular(size::BODY) };
    let split = if row.detail.is_empty() { end } else { left + DETAIL };
    let part = |from: f32, to: f32| Rect::from_min_max(pos2(from, rect.top()), pos2(to, rect.bottom()));
    paint_line(ui, part(left, split - 6.0), row.name, font, ink);
    if !row.detail.is_empty() {
        let ink = if on || row.changed { ink } else { t.dim };
        paint_line(ui, part(split, end), row.detail, regular(size::BODY), ink);
    }
    focus_ring(ui, &response, rect.shrink(2.0), f32::from(size::RADIUS) - 2.0);
    hand(ui, &response);
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), on, row.name));
    response
}

/// A long list in an outline, which scrolls on its own.
pub fn list<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = Theme::of(ui.ctx());
    Frame::NONE
        .fill(t.card)
        .stroke(egui::Stroke::new(1.0, t.border))
        .corner_radius(size::CARD_RADIUS)
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let area = egui::ScrollArea::vertical().id_salt(id).max_height(8.5 * size::ROW);
            area.auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    add(ui)
                })
                .inner
        })
}

/// The name of a group of lines.
pub fn group(ui: &mut Ui, name: &str) {
    let t = Theme::of(ui.ctx());
    ui.add_space(6.0);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let rect = rect.shrink2(vec2(10.0, 0.0));
    paint_line(ui, rect, &name.to_uppercase(), semibold(size::SMALL), t.dim);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
}
