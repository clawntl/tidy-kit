//! What the user presses, moves and types into.

use std::ops::RangeInclusive;

use egui::{Popup, PopupCloseBehavior, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use tidy_theme::{Theme, regular, semibold, size};

use crate::{Icon, Row, faded, focus_ring, hand, icon, list_row, paint_line, plate, width_of};

/// How much a button stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Button {
    /// The one thing to do here.
    Primary,
    /// Raised.
    #[default]
    Normal,
    /// Text only, until the pointer is on it.
    Quiet,
}

/// A button as wide as its text.
pub fn button(ui: &mut Ui, text: &str, kind: Button) -> Response {
    let width = button_width(ui, None, text, kind);
    any_button(ui, None, text, kind, width)
}

/// A [`button`] with a picture before its text.
pub fn icon_button(ui: &mut Ui, icon: impl Into<Icon>, text: &str, kind: Button) -> Response {
    let icon = Some(icon.into());
    let width = button_width(ui, icon, text, kind);
    any_button(ui, icon, text, kind, width)
}

/// An [`icon_button`] as wide as there is room, such as below a list.
pub fn wide_button(ui: &mut Ui, icon: impl Into<Icon>, text: &str, kind: Button) -> Response {
    let width = ui.available_width();
    any_button(ui, Some(icon.into()), text, kind, width)
}

fn button_font(kind: Button) -> egui::FontId {
    if kind == Button::Primary { semibold(size::BODY) } else { regular(size::BODY) }
}

fn button_width(ui: &Ui, icon: Option<Icon>, text: &str, kind: Button) -> f32 {
    let icon = icon.map_or(0.0, |_| icon::SIDE + 8.0);
    width_of(ui, text, button_font(kind)) + icon + 28.0
}

fn any_button(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Button, width: f32) -> Response {
    let t = Theme::of(ui.ctx());
    let content = button_width(ui, icon, text, kind) - 28.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::CONTROL), Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let on = response.hovered() && ui.is_enabled();
    let (fill, ink) = match kind {
        Button::Primary if on => (t.primary_hover, t.on_primary),
        Button::Primary => (t.primary, t.on_primary),
        Button::Normal if on => (t.hover, t.text),
        Button::Normal => (t.control, t.text),
        Button::Quiet if on => (t.control.gamma_multiply(0.5), t.text),
        Button::Quiet => (egui::Color32::TRANSPARENT, t.dim),
    };
    // Pressed in, it has no shadow.
    if kind == Button::Quiet || pressed {
        ui.painter().rect_filled(rect, size::RADIUS, faded(ui, fill));
    } else {
        plate(ui, rect, size::RADIUS, fill);
    }
    let down = if pressed { 0.5 } else { 0.0 };
    let mut inner =
        Rect::from_center_size(rect.center() + vec2(0.0, down), vec2(content + 1.0, rect.height()));
    if let Some(icon) = icon {
        let place = inner.with_max_x(inner.left() + icon::SIDE);
        icon::paint(ui, place, icon, faded(ui, ink));
        inner.min.x = place.right() + 8.0;
    }
    paint_line(ui, inner, text, button_font(kind), faded(ui, ink));
    focus_ring(ui, &response, rect, f32::from(size::RADIUS));
    hand(ui, &response);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    response
}

/// A [`button`] that may be off.
pub fn button_enabled(ui: &mut Ui, enabled: bool, text: &str, kind: Button) -> Response {
    ui.add_enabled_ui(enabled, |ui| button(ui, text, kind)).inner
}

/// The round handle of a slider or a switch.
fn handle(ui: &Ui, at: egui::Pos2, radius: f32) {
    let t = Theme::of(ui.ctx());
    let around = Rect::from_center_size(at, vec2(2.0 * radius, 2.0 * radius));
    if ui.is_enabled() {
        ui.painter().add(t.plate_shadow().as_shape(around, radius));
    }
    // Solid also when off, or the track shows through.
    let fill = if ui.is_enabled() { t.handle } else { t.handle.lerp_to_gamma(t.background, 0.55) };
    ui.painter().circle_filled(at, radius, fill);
}

/// An on/off switch. `name` is for screen readers.
pub fn switch(ui: &mut Ui, name: &str, on: &mut bool) -> Response {
    let t = Theme::of(ui.ctx());
    let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let radius = rect.height() / 2.0;
    let way = ui.animate_bool(response.id, *on);
    let fill = t.groove.lerp_to_gamma(t.primary, way);
    ui.painter().rect_filled(rect, radius, faded(ui, fill));
    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, way);
    handle(ui, pos2(x, rect.center().y), radius - 3.0);
    focus_ring(ui, &response, rect, radius);
    hand(ui, &response);
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *on, name));
    response
}

/// A choice of a few, side by side in one groove. True if it changed.
pub fn segments<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let t = Theme::of(ui.ctx());
    const EDGE: f32 = 3.0;
    let font = regular(size::BODY);
    let widths: Vec<f32> = options.iter().map(|o| width_of(ui, o.1, font.clone()) + 28.0).collect();
    let total = widths.iter().sum::<f32>();
    let shrink = ((ui.available_width() - 2.0 * EDGE) / total).min(1.0);
    let (rect, whole) =
        ui.allocate_exact_size(vec2(total * shrink + 2.0 * EDGE, size::CONTROL + 2.0), Sense::hover());
    ui.painter().rect_filled(rect, size::GROOVE_RADIUS, faded(ui, t.groove));
    let mut parts = Vec::new();
    let mut changed = false;
    let mut x = rect.left() + EDGE;
    for (i, ((option, text), width)) in options.iter().zip(widths).enumerate() {
        let part = Rect::from_x_y_ranges(x..=x + width * shrink, rect.top() + EDGE..=rect.bottom() - EDGE);
        x = part.right();
        let response = ui.interact(part, whole.id.with(i), Sense::click());
        if response.clicked() && *value != *option {
            *value = option.clone();
            changed = true;
        }
        parts.push((part, response, *text));
    }
    let chosen = options.iter().position(|o| o.0 == *value);
    if let Some(i) = chosen {
        // Slides to its place.
        let to = parts[i].0;
        let from = ui.ctx().animate_value_with_time(whole.id.with("left"), to.left() - rect.left(), 0.1);
        let width = ui.ctx().animate_value_with_time(whole.id.with("width"), to.width(), 0.1);
        let left = rect.left() + from;
        plate(ui, Rect::from_x_y_ranges(left..=left + width, to.y_range()), size::RADIUS, t.plate);
    }
    for (i, (part, response, text)) in parts.into_iter().enumerate() {
        let on = chosen == Some(i);
        let ink = match on {
            true => t.accent,
            false if response.hovered() => t.text,
            false => t.dim,
        };
        let room = part.width() - 8.0;
        let text_width = width_of(ui, text, font.clone()).min(room) + 1.0;
        let inner = Rect::from_center_size(part.center(), vec2(text_width, part.height()));
        paint_line(ui, inner, text, font.clone(), faded(ui, ink));
        focus_ring(ui, &response, part, f32::from(size::RADIUS));
        hand(ui, &response);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, text));
    }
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
            const KNOB: f32 = 8.5;
            let track = Rect::from_center_size(rect.center(), vec2(rect.width() - 2.0 * KNOB, 6.0));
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
            let long = track.expand2(vec2(KNOB, 0.0));
            let done = Rect::from_min_max(long.min, pos2(at.x, long.bottom()));
            ui.painter().rect_filled(long, 3.0, faded(ui, t.groove));
            ui.painter().rect_filled(done, 3.0, faded(ui, t.accent));
            handle(ui, at, if response.dragged() { KNOB + 1.0 } else { KNOB });
            if response.has_focus() {
                ui.painter().circle_stroke(at, KNOB + 3.0, Stroke::new(2.0, t.accent));
            }
            hand(ui, &response);
            response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(*value), name));
            let mut percent = *value * 100.0;
            let range = range.start() * 100.0..=range.end() * 100.0;
            // A value, so sunk like the other fields.
            let widgets = &mut ui.visuals_mut().widgets;
            for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
                state.weak_bg_fill = t.groove;
            }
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

/// One line of a [`dropdown`].
#[derive(Debug, Clone, Copy)]
pub struct Choice<'a, T> {
    /// What it stands for.
    pub value: T,
    /// Its name.
    pub name: &'a str,
    /// Its picture.
    pub icon: Option<Icon>,
}

/// The closed field of a list that opens.
fn opener(ui: &mut Ui, name: &str, shown: &str, icon: Option<Icon>, width: f32) -> Response {
    let t = Theme::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::CONTROL), Sense::click());
    ui.painter().rect_filled(rect, size::RADIUS, faded(ui, t.groove));
    let mut left = rect.left() + 10.0;
    let ink = faded(ui, t.text);
    if let Some(icon) = icon {
        icon::paint(ui, Rect::from_x_y_ranges(left..=left + icon::SIDE, rect.y_range()), icon, ink);
        left += icon::SIDE + 8.0;
    }
    let text = Rect::from_x_y_ranges(left..=rect.right() - 26.0, rect.y_range());
    paint_line(ui, text, shown, regular(size::BODY), ink);
    let at = pos2(rect.right() - 14.0, rect.center().y);
    let line = Stroke::new(1.6, faded(ui, if response.hovered() { t.text } else { t.dim }));
    let arrow = vec![at + vec2(-4.0, -2.0), at + vec2(0.0, 2.0), at + vec2(4.0, -2.0)];
    ui.painter().line(arrow, line);
    focus_ring(ui, &response, rect, f32::from(size::RADIUS));
    hand(ui, &response);
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), name);
        info.current_text_value = Some(shown.into());
        info
    });
    response
}

fn opened<R>(
    ui: &Ui,
    field: &Response,
    close: PopupCloseBehavior,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let t = Theme::of(ui.ctx());
    // Text over text: less shows through than of a card.
    let frame = Theme { see_through: 0.4 * t.see_through, ..t }
        .glass_frame()
        .corner_radius(size::GROOVE_RADIUS)
        .inner_margin(egui::Margin::same(size::GROOVE_MARGIN));
    let inside = field.rect.width() - f32::from(size::GROOVE_MARGIN) * 2.0 - 2.0;
    let popup = Popup::menu(field).frame(frame).gap(4.0).close_behavior(close).width(inside);
    popup
        .show(|ui| {
            ui.set_width(inside);
            ui.spacing_mut().item_spacing.y = 1.0;
            add(ui)
        })
        .map(|r| r.inner)
}

/// A choice from a list that opens. `name` is for screen readers, and tells
/// it from others in the same place. True if it changed.
pub fn dropdown<T: PartialEq + Clone>(
    ui: &mut Ui,
    name: &str,
    value: &mut T,
    options: &[Choice<T>],
    width: f32,
) -> bool {
    let shown = options.iter().find(|o| o.value == *value);
    let field = opener(ui, name, shown.map_or("", |o| o.name), shown.and_then(|o| o.icon), width);
    let chosen = opened(ui, &field, PopupCloseBehavior::CloseOnClick, |ui| {
        let mut chosen = None;
        for o in options {
            let row = Row { name: o.name, icon: o.icon, selected: o.value == *value, ..Row::default() };
            if list_row(ui, row).clicked() {
                chosen = Some(o.value.clone());
            }
        }
        chosen
    });
    let chosen = chosen.flatten().filter(|c| c != value);
    if let Some(new) = &chosen {
        *value = new.clone();
    }
    chosen.is_some()
}

/// A field that opens anything, such as a long list with a search field.
/// `add` says when it is done; a click outside closes it too.
pub fn picker(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    icon: Option<Icon>,
    width: f32,
    add: impl FnOnce(&mut Ui) -> bool,
) -> Response {
    let field = opener(ui, name, shown, icon, width);
    if opened(ui, &field, PopupCloseBehavior::CloseOnClickOutside, add) == Some(true) {
        Popup::close_id(ui.ctx(), Popup::default_response_id(&field));
    }
    field
}
