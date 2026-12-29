//! What a quick panel is made of, such as the one of `tidy-tray`: a strip
//! for what it is about, tiles to press, sliders with a small button at each end, and pages behind them.

use egui::{Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use tidy_theme::{Theme, regular, size};

use crate::{Glyph, Icon, faded, focus_ring, glow, hand, icon, paint_line, plate, width_of};

/// Tiles next to each other.
const COLUMNS: usize = 3;
/// Rows on one page of [`tiles`].
const ROWS: usize = 2;
const GAP: f32 = 10.0;
/// Height of a tile, without its name.
const TILE: f32 = 46.0;
/// Height of the name below.
const NAME: f32 = 24.0;
/// Width of the part of a tile with the arrow.
const MORE: f32 = 30.0;
/// The line with a dot for each page.
const DOTS: f32 = 14.0;
/// Tiles on one page.
const PAGE: usize = COLUMNS * ROWS;

/// What the arrow of a [`Tile`] is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum More {
    /// There is none: the tile switches something, or does something.
    #[default]
    None,
    /// A second button in the tile: the first one switches, this one opens the
    /// choices.
    Beside,
    /// The whole tile opens something.
    Whole,
}

/// Something to press, with its name below.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tile<'a> {
    /// Below it. For a choice, what is chosen.
    pub name: &'a str,
    /// What it is, for screen readers, if the name does not say it.
    pub label: &'a str,
    /// In it.
    pub icon: Option<Icon>,
    /// It is switched on.
    pub on: bool,
    /// Whether it has an arrow.
    pub more: More,
    /// It cannot be pressed now.
    pub disabled: bool,
}

/// What was pressed, by the number of the tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// The tile, to switch it.
    Tile(usize),
    /// Its arrow, or a tile that only opens something.
    More(usize),
}

/// Tiles in rows of three; a row that is not full is in the middle. More than two rows are on several pages next to each
/// other: the mouse wheel, pulling them sideways or the dots below go there.
pub fn tiles(ui: &mut Ui, id: &str, tiles: &[Tile]) -> Option<Pressed> {
    let key = ui.scope_id().with(("tidy-tiles", id));
    let (all, whole, pages) = place(ui, tiles.len());
    let at = turn(ui, key, all, &whole, pages, true);
    let mut pressed = None;
    for (i, tile) in tiles.iter().enumerate() {
        let rect = slot(all, i, tiles.len()).translate(vec2(-at * (all.width() + GAP), 0.0));
        if let Some(mut ui) = inside(ui, all, rect, i) {
            if tile.disabled {
                ui.disable();
            }
            pressed = one(&mut ui, rect, *tile, i, whole.id.with(i)).or(pressed);
        }
    }
    pressed
}

/// What was done to tiles in [`edit_tiles`], by their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// The first one goes to the place of the second one, and those between
    /// them make room.
    Move(usize, usize),
    /// It is taken away.
    Remove(usize),
}

/// The same tiles, to be arranged: they are dragged to another place, also on
/// the next page, and each has a button that removes it. With the keyboard, the
/// arrows and Delete do the same. What it gives has to be done at once. The
/// tiles are told apart by `label`, or else `name`.
pub fn edit_tiles(ui: &mut Ui, id: &str, tiles: &[Tile]) -> Option<Edit> {
    /// Waiting at the edge this long turns the page.
    const WAIT: f64 = 0.45;
    const SLIDE: f32 = 0.12;
    let key = ui.scope_id().with(("tidy-edit-tiles", id));
    let (held_key, len_key, turned_key) = (key.with("held"), key.with("len"), key.with("turned"));
    let (all, whole, pages) = place(ui, tiles.len());
    // A new one is at the end.
    let before = ui.data_mut(|d| d.get_temp::<usize>(len_key).replace(tiles.len()));
    ui.data_mut(|d| d.insert_temp(len_key, tiles.len()));
    if before.is_some_and(|n| n < tiles.len()) {
        ui.data_mut(|d| d.insert_temp(key, pages - 1));
    }
    let at = turn(ui, key, all, &whole, pages, false);
    let shift = vec2(-at * (all.width() + GAP), 0.0);
    let mut edit = None;

    let mut held = ui.data(|d| d.get_temp::<(usize, egui::Vec2)>(held_key));
    if whole.drag_started() {
        let from = ui.input(|i| i.pointer.press_origin());
        held = from.and_then(|p| {
            let at = |i| slot(all, i, tiles.len()).translate(shift);
            let i = (0..tiles.len()).find(|i| at(*i).contains(p))?;
            (!badge(at(i)).contains(p)).then(|| (i, at(i).min - p))
        });
    }
    // Also where it is let go, which may be further than it was a moment ago.
    let pointer = ui.input(|i| i.pointer.interact_pos()).filter(|_| whole.dragged() || whole.drag_stopped());
    match (&mut held, pointer) {
        (Some((i, _)), Some(p)) if *i < tiles.len() => {
            let mut page = ui.data(|d| d.get_temp::<usize>(key)).unwrap_or(0).min(pages - 1);
            let now = ui.input(|i| i.time);
            let way = if p.x > all.right() - 12.0 {
                1
            } else if p.x < all.left() + 12.0 {
                -1
            } else {
                0
            };
            let since = ui.data(|d| d.get_temp::<f64>(turned_key)).filter(|_| way != 0).unwrap_or(now);
            ui.data_mut(|d| d.insert_temp(turned_key, since));
            if way == 0 {
                ui.data_mut(|d| d.remove::<f64>(turned_key));
            } else if now - since > WAIT {
                page = page.saturating_add_signed(way).min(pages - 1);
                ui.data_mut(|d| {
                    d.insert_temp(key, page);
                    d.insert_temp(turned_key, now);
                });
            }
            // The nearest place on this page.
            let shift = vec2(page as f32 * (all.width() + GAP), 0.0);
            let far = |i: &usize| slot(all, *i, tiles.len()).translate(-shift).center().distance_sq(p);
            let on_page = page * PAGE..((page + 1) * PAGE).min(tiles.len());
            let to = on_page.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(*i);
            if to != *i {
                edit = Some(Edit::Move(*i, to));
            }
            ui.ctx().request_repaint();
        }
        _ => held = None,
    }

    let lifted = held.map(|h| h.0);
    let order = (0..tiles.len()).filter(|i| Some(*i) != lifted).chain(lifted);
    for i in order {
        let tile = &tiles[i];
        let name = if tile.label.is_empty() { tile.name } else { tile.label };
        let id = key.with(("tile", name));
        let rest = slot(all, i, tiles.len());
        let mut rect = match (held, pointer) {
            (Some((h, grip)), Some(p)) if h == i => Rect::from_min_size(p + grip, rest.size()),
            _ => {
                let x = ui.ctx().animate_value_with_time(id.with("x"), rest.left() - all.left(), SLIDE);
                let y = ui.ctx().animate_value_with_time(id.with("y"), rest.top() - all.top(), SLIDE);
                Rect::from_min_size(all.min + vec2(x, y) + shift, rest.size())
            }
        };
        if lifted == Some(i) {
            rect = rect.translate(vec2(0.0, -2.0));
        }
        let Some(mut ui) = inside(ui, all, rect, name) else { continue };
        let response = ui.interact(rect, id, Sense::focusable_noninteractive());
        response.widget_info(|| WidgetInfo::labeled(Role::ListItem, true, name));
        let t = Theme::of(ui.ctx());
        plate(&ui, rect, size::GROOVE_RADIUS, if lifted == Some(i) { t.hover } else { t.control });
        inner(&ui, rect.center(), tile, t.text);
        below(&ui, rect, tile.name);
        focus_ring(&ui, &response, rect, f32::from(size::GROOVE_RADIUS));
        if response.has_focus() {
            let keys =
                egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(id, keys));
            let pressed = |key| ui.input(|i| i.key_pressed(key));
            let last = tiles.len() - 1;
            let to = if pressed(egui::Key::ArrowRight) {
                i + 1
            } else if pressed(egui::Key::ArrowLeft) {
                i.saturating_sub(1)
            } else if pressed(egui::Key::ArrowDown) {
                i + COLUMNS
            } else if pressed(egui::Key::ArrowUp) {
                i.checked_sub(COLUMNS).unwrap_or(i)
            } else {
                i
            };
            if pressed(egui::Key::Delete) {
                edit = Some(Edit::Remove(i));
            } else if to != i && to <= last {
                edit = Some(Edit::Move(i, to));
                ui.data_mut(|d| d.insert_temp(key, to / PAGE));
            }
        }
        if lifted.is_none() {
            if whole.contains_pointer()
                && rect.contains(ui.input(|i| i.pointer.hover_pos()).unwrap_or_default())
            {
                ui.set_cursor_icon(egui::CursorIcon::Grab);
            }
            if remove(&mut ui, rect, id, name) {
                edit = Some(Edit::Remove(i));
            }
        }
    }
    if let (Some(Edit::Move(_, to)), Some((i, _))) = (edit, &mut held) {
        *i = to;
    }
    let held = held.filter(|_| !whole.drag_stopped());
    ui.data_mut(|d| match held {
        Some(h) => {
            d.insert_temp(held_key, h);
        }
        None => d.remove::<(usize, egui::Vec2)>(held_key),
    });
    edit
}

/// Where the button on a tile is that takes it away.
fn badge(tile: Rect) -> Rect {
    Rect::from_center_size(tile.right_top() + vec2(-11.0, 11.0), vec2(22.0, 22.0))
}

/// That button.
fn remove(ui: &mut Ui, rect: Rect, id: egui::Id, name: &str) -> bool {
    let t = Theme::of(ui.ctx());
    let at = badge(rect).center();
    let response = ui.interact(badge(rect), id.with("remove"), Sense::click());
    let over = glow(ui, &response, "hover", response.hovered());
    ui.painter().circle_filled(at, 8.0, t.groove.lerp_to_gamma(t.plate, over));
    let ends = [at - vec2(3.5, 0.0), at + vec2(3.5, 0.0)];
    ui.painter().line_segment(ends, Stroke::new(1.6, t.text));
    focus_ring(ui, &response, Rect::from_center_size(at, vec2(16.0, 16.0)), 8.0);
    hand(ui, &response);
    let name = format!("Remove {name}");
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    response.clicked()
}

/// Makes room for so many tiles. Gives where they are, and how many pages.
fn place(ui: &mut Ui, count: usize) -> (Rect, Response, usize) {
    let pages = count.div_ceil(PAGE).max(1);
    let rows = if pages > 1 { ROWS } else { count.div_ceil(COLUMNS) };
    let height = rows as f32 * (TILE + NAME) + if pages > 1 { DOTS } else { 0.0 };
    // Not for the keyboard: there are the dots.
    let (all, whole) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::DRAG);
    (all, whole, pages)
}

/// Where a tile of so many is while the first page shows. A row that is not full
/// is in the middle.
fn slot(all: Rect, i: usize, count: usize) -> Rect {
    let width = (all.width() - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
    let (page, place) = (i / PAGE, i % PAGE);
    let free = COLUMNS - (count - (i - i % COLUMNS)).min(COLUMNS);
    let column = (place % COLUMNS) as f32 + free as f32 / 2.0;
    let x = page as f32 * (all.width() + GAP) + column * (width + GAP);
    let y = (place / COLUMNS) as f32 * (TILE + NAME);
    Rect::from_min_size(all.min + vec2(x, y), vec2(width, TILE))
}

/// For what is in `rect`, if that is to be seen: only what is in `all` is.
fn inside(ui: &mut Ui, all: Rect, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug) -> Option<Ui> {
    // Not less than the tiles' shadows, and not into the next page.
    let seen = all.expand2(vec2(GAP - 2.0, 6.0));
    if rect.right() <= all.left() + 1.0 || rect.left() >= all.right() - 1.0 {
        return None;
    }
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(("tile", id)));
    ui.set_clip_rect(seen.intersect(ui.clip_rect()));
    Some(ui)
}

/// Turns the pages. Gives which one shows, with a part while it slides. With
/// `pull`, they can be pulled.
fn turn(ui: &mut Ui, key: egui::Id, all: Rect, whole: &Response, pages: usize, pull: bool) -> f32 {
    /// How far to pull for the next one, of its width.
    const FAR: f32 = 0.15;
    let shown_key = key.with("shown");
    let last = pages - 1;
    let mut page = ui.data(|d| d.get_temp::<usize>(key)).unwrap_or(0).min(last);
    let mut shown = ui.data(|d| d.get_temp::<f32>(shown_key)).unwrap_or(page as f32);
    if pages > 1 {
        if whole.contains_pointer() {
            let wheel = ui.input(|i| i.smooth_scroll_delta());
            let wheel = if wheel.x.abs() > wheel.y.abs() { wheel.x } else { wheel.y };
            // Once for each turn of the wheel, not for each step of its glide.
            let ready = ui.data(|d| d.get_temp::<bool>(key.with("ready"))).unwrap_or(true);
            if ready && wheel.abs() > 1.0 {
                page = if wheel < 0.0 { (page + 1).min(last) } else { page.saturating_sub(1) };
            }
            ui.data_mut(|d| d.insert_temp(key.with("ready"), wheel.abs() < 0.5));
        }
        page = dots(ui, all, pages, page, whole);
    }
    let from_key = key.with("from");
    if whole.drag_started() {
        let from = ui.input(|i| i.pointer.press_origin());
        ui.data_mut(|d| d.insert_temp(from_key, from.unwrap_or_default().x));
    }
    let pulled = (pull && pages > 1).then(|| {
        let from = ui.data(|d| d.get_temp::<f32>(from_key))?;
        Some((from - ui.input(|i| i.pointer.interact_pos())?.x) / (all.width() + GAP))
    });
    let pulled = pulled.flatten();
    if let Some(part) = pulled.filter(|_| whole.dragged()) {
        // A little further than the last one, to feel that it is the last.
        shown = (page as f32 + part).clamp(-FAR, last as f32 + FAR);
    } else {
        // Where it is let go counts, also if it was not there a moment ago.
        match pulled.filter(|_| whole.drag_stopped()) {
            Some(part) if part > FAR => page = (page + 1).min(last),
            Some(part) if part < -FAR => page = page.saturating_sub(1),
            _ => {}
        }
        let left = page as f32 - shown;
        let part = 1.0 - (-18.0 * ui.input(|i| i.stable_dt).min(0.1)).exp();
        if left.abs() < 0.03 || ui.style().animation_time == 0.0 {
            shown = page as f32;
        } else {
            shown += left * part;
            ui.ctx().request_repaint();
        }
    }
    ui.data_mut(|d| {
        d.insert_temp(key, page);
        d.insert_temp(shown_key, shown);
    });
    shown
}

/// The picture of a tile.
fn inner(ui: &Ui, middle: egui::Pos2, tile: &Tile, ink: egui::Color32) {
    if let Some(picture) = tile.icon {
        icon::paint(ui, Rect::from_center_size(middle, vec2(icon::SIDE, icon::SIDE)), picture, ink);
    }
}

/// The name of a tile.
fn below(ui: &Ui, rect: Rect, name: &str) {
    let t = Theme::of(ui.ctx());
    let font = regular(size::SMALL);
    let below =
        Rect::from_min_max(rect.left_bottom(), rect.right_bottom() + vec2(0.0, NAME)).expand2(vec2(3.0, 0.0));
    let width = (width_of(ui, name, font.clone()) + 1.0).min(below.width());
    let line = Rect::from_center_size(below.center() - vec2(0.0, 2.0), vec2(width, 16.0));
    paint_line(ui, line, name, font, faded(ui, t.text));
}

fn one(ui: &mut Ui, rect: Rect, tile: Tile, i: usize, id: egui::Id) -> Option<Pressed> {
    let t = Theme::of(ui.ctx());
    let split = tile.more == More::Beside;
    let left = if split { rect.with_max_x(rect.right() - MORE) } else { rect };
    let right = rect.with_min_x(rect.right() - MORE);
    let main = ui.interact(left, id, Sense::click());
    let more = split.then(|| ui.interact(right, id.with("more"), Sense::click()));
    let on = glow(ui, &main, "on", tile.on);
    let hover = glow(ui, &main, "hover", main.hovered());
    let fill = |hover: f32| {
        let off = t.control.lerp_to_gamma(t.hover, hover);
        off.lerp_to_gamma(t.primary.lerp_to_gamma(t.primary_hover, hover), on)
    };
    let ink = faded(ui, t.text.lerp_to_gamma(t.on_primary, on));
    plate(ui, rect, size::GROOVE_RADIUS, fill(if split { 0.0 } else { hover }));
    let radius = size::GROOVE_RADIUS;
    if let Some(more) = &more {
        let over = glow(ui, more, "hover", more.hovered());
        let (west, east) = (
            egui::CornerRadius { nw: radius, sw: radius, ne: 0, se: 0 },
            egui::CornerRadius { nw: 0, sw: 0, ne: radius, se: radius },
        );
        ui.painter().rect_filled(left, west, faded(ui, fill(hover)));
        ui.painter().rect_filled(right, east, faded(ui, fill(over)));
        let line = Stroke::new(1.0, ink.gamma_multiply(0.3));
        ui.painter().vline(right.left(), rect.y_range().shrink(9.0), line);
        arrow(ui, right.center(), ink);
    }
    // A pressed tile gives a little.
    let down = if main.is_pointer_button_down_on() { 0.5 } else { 0.0 };
    let mut middle = left.center() + vec2(0.0, down);
    if tile.more == More::Whole {
        let arrow_at = pos2(rect.right() - 16.0, middle.y);
        arrow(ui, arrow_at, ink);
        middle.x -= 6.0;
    }
    inner(ui, middle, &tile, ink);
    below(ui, rect, tile.name);
    focus_ring(ui, &main, left, f32::from(radius));
    hand(ui, &main);
    let label = if tile.label.is_empty() { tile.name } else { tile.label };
    main.widget_info(|| match tile.more {
        More::Whole => WidgetInfo::labeled(Role::Button, ui.is_enabled(), label),
        _ => WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), tile.on, label),
    });
    if let Some(more) = &more {
        focus_ring(ui, more, right, f32::from(radius));
        hand(ui, more);
        let name = format!("{label}: choices");
        more.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name));
    }
    if more.is_some_and(|m| m.clicked()) || (tile.more == More::Whole && main.clicked()) {
        Some(Pressed::More(i))
    } else {
        main.clicked().then_some(Pressed::Tile(i))
    }
}

/// The arrow for "there is more".
fn arrow(ui: &Ui, at: egui::Pos2, ink: egui::Color32) {
    let points = [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)].map(|v| at + v);
    ui.painter().line(points.to_vec(), Stroke::new(1.4, ink));
}

/// One dot for each page, below them. Gives the page to show.
fn dots(ui: &mut Ui, all: Rect, pages: usize, mut page: usize, whole: &Response) -> usize {
    const STEP: f32 = 14.0;
    let t = Theme::of(ui.ctx());
    let left = all.center().x - STEP * pages as f32 / 2.0;
    let now = page;
    for i in 0..pages {
        let at = pos2(left + STEP * (i as f32 + 0.5), all.bottom() - DOTS / 2.0);
        let rect = Rect::from_center_size(at, vec2(STEP, DOTS));
        let response = ui.interact(rect, whole.id.with(("page", i)), Sense::click());
        if response.clicked() {
            page = i;
        }
        let ink = if response.hovered() || i == now { t.text } else { t.dim.gamma_multiply(0.7) };
        ui.painter().circle_filled(at, if i == now { 3.0 } else { 2.2 }, ink);
        focus_ring(ui, &response, rect.shrink(2.0), 5.0);
        hand(ui, &response);
        let name = format!("Page {}", i + 1);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, i == now, &name));
    }
    page
}

/// What the rest of the panel is about, one of several, on one line: a picture
/// for each, and the name next to the chosen one. If there is room, all have
/// their names. True if it changed.
pub fn strip(ui: &mut Ui, id: &str, chosen: &mut usize, options: &[(Icon, &str)]) -> bool {
    const EDGE: f32 = 3.0;
    /// Without a name.
    const SMALL: f32 = 38.0;
    /// Left of the picture, between it and the name, and right of that.
    const BESIDE: f32 = 9.0;
    if options.is_empty() {
        return false;
    }
    let t = Theme::of(ui.ctx());
    let font = regular(size::BODY);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL + 2.0), Sense::hover());
    ui.painter().rect_filled(rect, size::GROOVE_RADIUS, faded(ui, t.groove));
    let id = ui.scope_id().with(id);
    let room = rect.width() - 2.0 * EDGE;
    let named = |text| width_of(ui, text, font.clone()) + 3.0 * BESIDE + icon::SIDE + 1.0;
    let full: Vec<f32> = options.iter().map(|o| named(o.1)).collect();
    let all = full.iter().sum::<f32>() <= room;
    let count = options.len() as f32;
    // The chosen one keeps at least the room of two.
    let small = SMALL.min(room / (count + 1.0));
    let mut changed = false;
    let mut x = rect.left() + EDGE;
    let mut parts = Vec::new();
    for (i, full) in full.into_iter().enumerate() {
        let width = match i == *chosen {
            _ if all => full,
            true => full.min(room - small * (count - 1.0)),
            false => small,
        };
        let part = Rect::from_x_y_ranges(x..=x + width, rect.top() + EDGE..=rect.bottom() - EDGE);
        x = part.right();
        parts.push((part, ui.interact(part, id.with(i), Sense::click())));
    }
    let now = *chosen;
    if let Some((to, _)) = parts.get(now) {
        // Slides to its place.
        let from = ui.ctx().animate_value_with_time(id.with("left"), to.left() - rect.left(), 0.1);
        let width = ui.ctx().animate_value_with_time(id.with("width"), to.width(), 0.1);
        let left = rect.left() + from;
        plate(ui, Rect::from_x_y_ranges(left..=left + width, to.y_range()), size::RADIUS, t.plate);
    }
    for (i, ((part, response), (picture, name))) in parts.into_iter().zip(options).enumerate() {
        let on = i == now;
        let calm = t.dim.lerp_to_gamma(t.text, glow(ui, &response, "hover", response.hovered()));
        let ink = faded(ui, calm.lerp_to_gamma(t.accent, glow(ui, &response, "on", on)));
        let side = vec2(icon::SIDE, icon::SIDE);
        if all || on {
            let at = pos2(part.left() + BESIDE + icon::SIDE / 2.0, part.center().y);
            icon::paint(ui, Rect::from_center_size(at, side), *picture, ink);
            let left = part.left() + 2.0 * BESIDE + icon::SIDE;
            let text = Rect::from_x_y_ranges(left..=part.right() - BESIDE + 1.0, part.y_range());
            paint_line(ui, text, name, font.clone(), ink);
        } else {
            icon::paint(ui, Rect::from_center_size(part.center(), side), *picture, ink);
        }
        focus_ring(ui, &response, part, f32::from(size::RADIUS));
        hand(ui, &response);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, *name));
        if response.clicked() && !on {
            *chosen = i;
            changed = true;
        }
        if !(all || on) {
            response.on_hover_text(*name);
        }
    }
    changed
}

/// A small button with only a picture, quiet until the pointer is on it.
/// `name` is for screen readers.
pub fn tool(ui: &mut Ui, icon: impl Into<Icon>, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size::CONTROL, size::CONTROL), Sense::click());
    tool_in(ui, rect, &response, Some(icon.into()));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    response
}

/// Paints it. Without a picture, it has the arrow.
fn tool_in(ui: &Ui, rect: Rect, response: &Response, picture: Option<Icon>) {
    let t = Theme::of(ui.ctx());
    let over = glow(ui, response, "hover", response.hovered() && ui.is_enabled());
    let pressed = if response.is_pointer_button_down_on() { 0.4 } else { 0.55 };
    ui.painter().rect_filled(rect, size::RADIUS, t.control.gamma_multiply(pressed * over));
    let ink = faded(ui, t.text);
    match picture {
        Some(picture) => icon::paint(ui, rect, picture, ink),
        None => arrow(ui, rect.center(), ink),
    }
    focus_ring(ui, response, rect, f32::from(size::RADIUS));
    hand(ui, response);
}

/// What was pressed at the ends of a [`slider_line`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ends {
    /// The picture at the left.
    pub icon: bool,
    /// The arrow at the right.
    pub more: bool,
}

/// A slider with a picture before it, such as [`amount`](crate::amount) or
/// [`level`](crate::level), which `slider` adds. With `button`, the picture is
/// one with this name, for example to mute; with `more`, there is an arrow at
/// the right end that opens something of this name.
pub fn slider_line<R>(
    ui: &mut Ui,
    icon: impl Into<Icon>,
    button: Option<&str>,
    more: Option<&str>,
    slider: impl FnOnce(&mut Ui) -> R,
) -> (Ends, R) {
    let t = Theme::of(ui.ctx());
    let side = size::CONTROL;
    let (all, whole) = ui.allocate_exact_size(vec2(ui.available_width(), side + 6.0), Sense::hover());
    let all = all.shrink2(vec2(0.0, 3.0));
    let mut ends = Ends::default();
    let left = all.with_max_x(all.left() + side);
    match button {
        Some(name) => {
            let response = ui.interact(left, whole.id.with("icon"), Sense::click());
            tool_in(ui, left, &response, Some(icon.into()));
            response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
            ends.icon = response.clicked();
        }
        None => icon::paint(ui, left, icon.into(), faded(ui, t.text)),
    }
    let mut middle = all.with_min_x(left.right() + 4.0);
    if let Some(name) = more {
        let right = all.with_min_x(all.right() - side);
        let response = ui.interact(right, whole.id.with("more"), Sense::click());
        tool_in(ui, right, &response, None);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
        ends.more = response.clicked();
        middle.max.x = right.left() - 4.0;
    }
    let place = egui::UiBuilder::new().max_rect(middle).id_salt(whole.id.with("slider"));
    (ends, ui.scope_builder(place, slider).inner)
}

/// The first line of a page behind a tile or a slider: goes back when pressed,
/// and says what the page is.
pub fn back(ui: &mut Ui, title: &str) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let pressed = tool(ui, Glyph::Back, "Back").clicked();
        crate::title(ui, title);
        pressed
    })
    .inner
}
