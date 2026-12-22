//! Lists to choose one line from.

use egui::{Frame, InnerResponse, Margin, Rect, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use tidy_theme::{Theme, regular, semibold, size};

use crate::{Icon, faded, focus_ring, glow, hand, icon, paint_line, plate, width_of};

/// Where the second column starts.
const DETAIL: f32 = 66.0;

/// One line of a list.
#[derive(Debug, Clone, Copy, Default)]
pub struct Row<'a> {
    /// What it is.
    pub name: &'a str,
    /// Its picture.
    pub icon: Option<Icon>,
    /// What it is set to, in a second column.
    pub detail: &'a str,
    /// A word at the right end, less important.
    pub note: &'a str,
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
    let chosen = glow(ui, &response, "on", on);
    let hover = glow(ui, &response, "hover", response.hovered() || response.has_focus());
    if on {
        plate(ui, rect, size::RADIUS, t.plate.gamma_multiply(chosen.max(0.45 * hover)));
    } else {
        let fill = t.plate.gamma_multiply(chosen.max(0.45 * hover));
        ui.painter().rect_filled(rect, size::RADIUS, fill);
    }
    let ink = faded(ui, t.text.lerp_to_gamma(t.accent, chosen));
    let mut end = rect.right() - 10.0;
    if row.changed {
        ui.painter().circle_filled(pos2(end - 3.0, rect.center().y), 3.0, t.accent);
        end -= 12.0;
    }
    if !row.note.is_empty() {
        let font = regular(size::SMALL);
        let width = width_of(ui, row.note, font.clone());
        let place = Rect::from_x_y_ranges(end - width..=end + 1.0, rect.y_range());
        paint_line(ui, place, row.note, font, faded(ui, t.dim));
        end -= width + 8.0;
    }
    let mut left = rect.left() + 10.0;
    if let Some(icon) = row.icon {
        icon::paint(ui, Rect::from_x_y_ranges(left..=left + icon::SIDE, rect.y_range()), icon, ink);
        left += icon::SIDE + 9.0;
    }
    let font = regular(size::BODY);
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

/// A long list in a groove, which scrolls on its own.
pub fn list<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let t = Theme::of(ui.ctx());
    Frame::NONE
        .fill(t.groove)
        .corner_radius(size::GROOVE_RADIUS)
        .inner_margin(Margin::same(size::GROOVE_MARGIN))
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
    paint_line(ui, rect, name, semibold(size::SMALL), t.dim);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
}
