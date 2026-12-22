//! Short, quiet movements: what changes is easier to follow than what jumps.
//!
//! They all stop when egui's `animation_time` is zero. `tidy-app` sets that
//! when the user has turned animations off in Windows.

use std::{fmt::Debug, hash::Hash};

use egui::{Id, Ui, Vec2, emath::TSTransform};

/// Seconds that new content takes to appear, and a card to change its size.
pub(crate) const TIME: f32 = 0.16;
/// How far new content rises.
const RISE: f32 = 6.0;

/// Whether anything may move.
pub(crate) fn moves(ui: &Ui) -> bool {
    ui.style().animation_time > 0.0
}

/// Fast at first, then slower.
fn ease(part: f32) -> f32 {
    1.0 - (1.0 - part).powi(3)
}

/// From 0 to 1, whenever `what` is another one than before. 1 at first.
fn since_change(ui: &Ui, id: Id, what: Id) -> f32 {
    let now = ui.input(|i| i.time);
    let start = ui.data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(id, || (what, f64::NEG_INFINITY));
        if state.0 != what {
            *state = (what, now);
        }
        state.1
    });
    let part = ((now - start) as f32 / TIME).clamp(0.0, 1.0);
    if part >= 1.0 || !moves(ui) {
        return 1.0;
    }
    ui.ctx().request_repaint();
    ease(part)
}

/// Shows something that fades in and rises a little whenever `what` changes,
/// such as the page that is open. It works from the first moment: nothing has
/// to be waited for. `name` tells it from others in the same place.
pub fn appear<R>(ui: &mut Ui, name: &str, what: impl Hash + Debug, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.scope_id().with(("tidy-appear", name));
    let part = since_change(ui, id, Id::unique(("tidy-appear", what)));
    let rise = TSTransform::from_translation(Vec2::new(0.0, RISE * (1.0 - part)));
    ui.with_visual_transform(rise, |ui| {
        ui.multiply_opacity(part);
        add(ui)
    })
    .inner
}
