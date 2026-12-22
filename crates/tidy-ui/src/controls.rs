//! What the user presses, moves and types into.

use std::ops::RangeInclusive;

use egui::{CornerRadius, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};
use tidy_theme::{Theme, regular, semibold, size};

use crate::{faded, focus_ring, hand, paint_line, width_of};

/// How much a button stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Button {
    /// The one thing to do here.
    Primary,
    /// Outlined.
    #[default]
    Normal,
    /// Text only, until the pointer is on it.
    Quiet,
}

/// A button as wide as its text.
pub fn button(ui: &mut Ui, text: &str, kind: Button) -> Response {
    let t = Theme::of(ui.ctx());
    let font = if kind == Button::Primary { semibold(size::BODY) } else { regular(size::BODY) };
    let text_width = width_of(ui, text, font.clone());
    let (rect, response) = ui.allocate_exact_size(vec2(text_width + 24.0, size::CONTROL), Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let on = response.hovered() && ui.is_enabled();
    let (fill, border, ink) = match kind {
        Button::Primary if pressed => (t.accent.gamma_multiply(0.8), Stroke::NONE, t.on_accent),
        Button::Primary if on => (t.accent.gamma_multiply(0.9), Stroke::NONE, t.on_accent),
        Button::Primary => (t.accent, Stroke::NONE, t.on_accent),
        Button::Normal if pressed => (t.selected, t.outline(), t.selected_text),
        Button::Normal if on => (t.hover, t.outline(), t.text),
        Button::Normal => (t.control, t.outline(), t.text),
        Button::Quiet if pressed => (t.selected, Stroke::NONE, t.selected_text),
        Button::Quiet if on => (t.hover, Stroke::NONE, t.text),
        Button::Quiet => (egui::Color32::TRANSPARENT, Stroke::NONE, t.dim),
    };
    let border = Stroke::new(border.width, faded(ui, border.color));
    ui.painter().rect(rect, size::RADIUS, faded(ui, fill), border, StrokeKind::Inside);
    let inner = Rect::from_center_size(rect.center(), vec2(text_width + 1.0, rect.height()));
    paint_line(ui, inner, text, font, faded(ui, ink));
    focus_ring(ui, &response, rect, f32::from(size::RADIUS));
    hand(ui, &response);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    response
}

/// A [`button`] that may be off.
pub fn button_enabled(ui: &mut Ui, enabled: bool, text: &str, kind: Button) -> Response {
    ui.add_enabled_ui(enabled, |ui| button(ui, text, kind)).inner
}

/// An on/off switch. `name` is for screen readers.
pub fn switch(ui: &mut Ui, name: &str, on: &mut bool) -> Response {
    let t = Theme::of(ui.ctx());
    let (rect, mut response) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let fill = match *on {
        true => t.accent,
        false if response.hovered() => t.dim,
        false => t.control_border,
    };
    let radius = rect.height() / 2.0;
    ui.painter().rect_filled(rect, radius, faded(ui, fill));
    let way = ui.animate_bool(response.id, *on);
    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, way);
    let knob = if *on { t.on_accent } else { t.text };
    ui.painter().circle_filled(pos2(x, rect.center().y), radius - 2.0, faded(ui, knob));
    focus_ring(ui, &response, rect, radius);
    hand(ui, &response);
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *on, name));
    response
}

/// A choice of a few, side by side in one outline. True if it changed.
pub fn segments<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let t = Theme::of(ui.ctx());
    // As wide as the semibold text, so that nothing moves when it changes.
    let widths: Vec<f32> = options.iter().map(|o| width_of(ui, o.1, semibold(size::BODY)) + 28.0).collect();
    let total = widths.iter().sum::<f32>();
    let shrink = (ui.available_width() / total).min(1.0);
    let (rect, whole) = ui.allocate_exact_size(vec2(total * shrink, size::CONTROL), Sense::hover());
    ui.painter().rect_filled(rect, size::RADIUS, faded(ui, t.control));
    let mut changed = false;
    let mut x = rect.left();
    for (i, ((option, text), width)) in options.iter().zip(widths).enumerate() {
        let part = Rect::from_min_size(pos2(x, rect.top()), vec2(width * shrink, rect.height()));
        x = part.right();
        let response = ui.interact(part, whole.id.with(i), Sense::click());
        if response.clicked() && *value != *option {
            *value = option.clone();
            changed = true;
        }
        let on = *value == *option;
        let (left, right) = (i == 0, i + 1 == options.len());
        let corner = |outer: bool| if outer { size::RADIUS } else { 0 };
        let corners =
            CornerRadius { nw: corner(left), sw: corner(left), ne: corner(right), se: corner(right) };
        if on {
            ui.painter().rect_filled(part, corners, faded(ui, t.selected));
        } else if response.hovered() && ui.is_enabled() {
            ui.painter().rect_filled(part, corners, t.hover);
        }
        if i > 0 {
            ui.painter().vline(part.left(), part.y_range(), t.outline());
        }
        let (font, ink) =
            if on { (semibold(size::BODY), t.selected_text) } else { (regular(size::BODY), t.text) };
        let room = part.width() - 8.0;
        let text_width = width_of(ui, text, font.clone()).min(room) + 1.0;
        let inner = Rect::from_center_size(part.center(), vec2(text_width, part.height()));
        paint_line(ui, inner, text, font, faded(ui, ink));
        focus_ring(ui, &response, part, f32::from(size::RADIUS));
        hand(ui, &response);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, *text));
    }
    ui.painter().rect_stroke(rect, size::RADIUS, t.outline(), StrokeKind::Inside);
    changed
}

/// [`segments`] that choose what the rest of the page shows, with room below.
pub fn tabs<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let changed = segments(ui, value, options);
    ui.add_space(6.0);
    changed
}

/// A slider for a factor, with its value in percent to read and to type.
/// Moves evenly in steps of how much it changes, so 100 % is in the middle
/// of 10 % to 1000 %. A double click goes back to 100 %.
pub fn slider(ui: &mut Ui, name: &str, value: &mut f32, range: RangeInclusive<f32>) -> Response {
    let t = Theme::of(ui.ctx());
    let (low, high) = (range.start().max(f32::MIN_POSITIVE).ln(), range.end().ln());
    let before = *value;
    ui.allocate_ui_with_layout(
        vec2(250.0, size::CONTROL),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (rect, mut response) =
                ui.allocate_exact_size(vec2(180.0, size::CONTROL), Sense::click_and_drag());
            const KNOB: f32 = 7.0;
            let track = Rect::from_center_size(rect.center(), vec2(rect.width() - 2.0 * KNOB, 4.0));
            if response.double_clicked() {
                *value = 1f32.clamp(*range.start(), *range.end());
            } else if let Some(p) =
                response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked())
            {
                let part = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
                let percent = (egui::lerp(low..=high, part).exp() * 100.0).round();
                // Easy to hit in passing.
                *value = if (percent - 100.0).abs() <= 3.0 { 1.0 } else { percent / 100.0 };
            }
            if response.has_focus() {
                let step = ui.input(|i| {
                    i.num_presses(egui::Key::ArrowRight) as f32 - i.num_presses(egui::Key::ArrowLeft) as f32
                });
                *value += step * 0.05;
            }
            *value = value.clamp(*range.start(), *range.end());
            let part = ((value.ln() - low) / (high - low)).clamp(0.0, 1.0);
            let at = pos2(egui::lerp(track.x_range(), part), track.center().y);
            let done = Rect::from_min_max(track.min, pos2(at.x, track.bottom()));
            ui.painter().rect_filled(track, 2.0, faded(ui, t.control_border));
            ui.painter().rect_filled(done, 2.0, faded(ui, t.accent));
            let knob = if response.hovered() || response.dragged() { t.hover } else { t.control };
            ui.painter().circle(at, KNOB, knob, Stroke::new(2.0, faded(ui, t.accent)));
            if response.has_focus() {
                ui.painter().circle_stroke(at, KNOB + 3.0, Stroke::new(2.0, t.accent));
            }
            hand(ui, &response);
            response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(*value), name));
            let mut percent = *value * 100.0;
            let range = range.start() * 100.0..=range.end() * 100.0;
            let number = egui::DragValue::new(&mut percent).range(range).max_decimals(0).suffix(" %");
            if ui.add_sized(vec2(60.0, size::CONTROL), number).changed() {
                *value = percent / 100.0;
            }
            if *value != before {
                response.mark_changed();
            }
            response
        },
    )
    .inner
}

/// A field for one line.
pub fn text_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let t = Theme::of(ui.ctx());
    let edit = egui::TextEdit::singleline(text)
        .hint_text(egui::RichText::new(hint).color(t.dim.gamma_multiply(0.7)))
        .margin(egui::Margin::symmetric(8, 5))
        .min_size(vec2(0.0, size::CONTROL))
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(width);
    ui.add(edit)
}

/// A field to look for something, with a magnifier and a button to empty it.
pub fn search(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let t = Theme::of(ui.ctx());
    let edit = egui::TextEdit::singleline(text)
        .hint_text(egui::RichText::new(hint).color(t.dim.gamma_multiply(0.7)))
        .margin(egui::Margin { left: 28, right: 24, top: 5, bottom: 5 })
        .min_size(vec2(0.0, size::CONTROL))
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(width);
    let mut response = ui.add(edit);
    let line = Stroke::new(1.5, t.dim);
    let at = pos2(response.rect.left() + 14.0, response.rect.center().y - 1.0);
    ui.painter().circle_stroke(at, 4.5, line);
    ui.painter().line_segment([at + vec2(3.3, 3.3), at + vec2(7.0, 7.0)], line);
    if !text.is_empty() {
        let at = pos2(response.rect.right() - 13.0, response.rect.center().y);
        let clear = ui.interact(
            Rect::from_center_size(at, vec2(18.0, 18.0)),
            response.id.with("clear"),
            Sense::click(),
        );
        let line = Stroke::new(1.5, if clear.hovered() { t.text } else { t.dim });
        for d in [vec2(3.5, 3.5), vec2(3.5, -3.5)] {
            ui.painter().line_segment([at - d, at + d], line);
        }
        clear.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear"));
        hand(ui, &clear);
        if clear.clicked() {
            text.clear();
            response.mark_changed();
        }
    }
    response
}

/// A choice from a list that opens. `name` is for screen readers, and tells
/// it from others in the same place. True if it changed.
pub fn dropdown<T: PartialEq + Clone>(
    ui: &mut Ui,
    name: &str,
    value: &mut T,
    options: &[(T, &str)],
    width: f32,
) -> bool {
    let shown = options.iter().find(|o| o.0 == *value).map_or("", |o| o.1);
    let before = value.clone();
    let list = egui::ComboBox::from_id_salt(name).width(width).selected_text(shown).show_ui(ui, |ui| {
        for (option, text) in options {
            ui.selectable_value(value, option.clone(), *text);
        }
    });
    list.response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), name);
        info.current_text_value = Some(shown.into());
        info
    });
    *value != before
}
