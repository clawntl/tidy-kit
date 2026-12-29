//! An icon next to the clock, for programs without a window. A click opens a
//! panel above it, made of the same controls as the app's window, in place of
//! the menu of Windows.
//!
//! ```no_run
//! # #[cfg(windows)]
//! # fn start() -> std::io::Result<tidy_tray::Tray> {
//! let tray = tidy_tray::Tray::start("My app", 280.0, |ui, panel| {
//!     tidy_ui::title(ui, "My app");
//!     if tidy_ui::button(ui, "Quit", tidy_ui::Button::Normal).clicked() {
//!         panel.close();
//!     }
//! })?;
//! tray.tip("My app\nReady");
//! # Ok(tray)
//! # }
//! ```
//!
//! - Nothing of the panel is kept while it is closed, and it needs no graphics
//!   card: egui's shapes are painted by this crate, so it opens at once.
//! - It closes with Esc, or with a click anywhere else.
//! - It is a small window: what opens over the panel, such as a dropdown, is
//!   cut off at its edge.
//! - The icon is the program's own, the resource with the number 1.
//! - Only Windows has it so far. [`picture`] works everywhere.

mod paint;
#[cfg(windows)]
mod windows;

use std::time::Duration;

use egui::{
    Align, Color32, ColorImage, Context, CornerRadius, Frame, Layout, Margin, Rect, Stroke, Ui, ViewportId,
    ViewportInfo, pos2, vec2,
};
use tidy_theme::{Theme, size};

#[cfg(windows)]
pub use windows::Tray;

/// Room for the shadow around the panel.
const SHADOW: i8 = 18;
/// Between the panel's edge and what is in it.
const INSIDE: i8 = 12;

/// The open panel, for what is in it.
#[derive(Debug)]
pub struct Panel {
    opened: bool,
    close: bool,
}

impl Panel {
    /// Whether this is the first time since it opened, to read again what it
    /// shows.
    pub fn opened(&self) -> bool {
        self.opened
    }

    /// Closes it.
    pub fn close(&mut self) {
        self.close = true;
    }
}

/// The strip along the bottom of the panel, for how things are and for the
/// small buttons that are always there. Call it last: it reaches the edges.
pub fn footer<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Theme::of(ui.ctx());
    let corner = size::CARD_RADIUS - 1;
    let frame = Frame::NONE
        .fill(t.groove)
        .corner_radius(CornerRadius { nw: 0, ne: 0, sw: corner, se: corner })
        .outer_margin(Margin { left: -INSIDE, right: -INSIDE, top: 8, bottom: -INSIDE })
        .inner_margin(Margin::symmetric(INSIDE, 6));
    let shown = frame.show(ui, |ui| {
        let room = vec2(ui.available_width(), size::CONTROL);
        let row = |ui: &mut Ui| {
            ui.set_min_size(room);
            add(ui)
        };
        ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Center), row).inner
    });
    shown.inner
}

/// How the panel looks: `width` points wide, with `scale` pixels per point, on
/// a transparent background. For looking at it, and for tests.
pub fn picture(width: f32, scale: f32, dark: bool, mut ui: impl FnMut(&mut Ui, &mut Panel)) -> ColorImage {
    let mut screen = Screen::new(width, false);
    screen.settle(scale, dark, &mut ui);
    screen.frame(Vec::new(), scale, dark, 1.0, &mut ui).image
}

/// Runs egui and paints what it gives.
struct Screen {
    ctx: Context,
    painter: paint::Painter,
    width: f32,
    panel: Panel,
}

/// One picture of the panel.
struct Drawn {
    image: ColorImage,
    /// When the next one is due.
    #[cfg_attr(not(windows), allow(dead_code))]
    wait: Duration,
    /// Over something to click.
    #[cfg_attr(not(windows), allow(dead_code))]
    hand: bool,
}

impl Screen {
    fn new(width: f32, animations: bool) -> Self {
        let ctx = Context::default();
        tidy_theme::install(&ctx);
        if !animations {
            ctx.all_styles_mut(|s| s.animation_time = 0.0);
        }
        let panel = Panel { opened: true, close: false };
        Self { ctx, painter: paint::Painter::default(), width, panel }
    }

    /// Before it is seen: the first pass finds the sizes, and the content may
    /// choose the theme for the next.
    fn settle(&mut self, scale: f32, dark: bool, ui: &mut dyn FnMut(&mut Ui, &mut Panel)) {
        for i in 0..2 {
            self.frame(Vec::new(), scale, dark, f64::from(i) * 0.01, ui);
        }
    }

    fn frame(
        &mut self,
        events: Vec<egui::Event>,
        scale: f32,
        dark: bool,
        time: f64,
        add: &mut dyn FnMut(&mut Ui, &mut Panel),
    ) -> Drawn {
        let around = f32::from(SHADOW);
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(self.width + 2.0 * around, 2000.0))),
            time: Some(time),
            events,
            system_theme: Some(if dark { egui::Theme::Dark } else { egui::Theme::Light }),
            ..Default::default()
        };
        let viewport = ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() };
        input.viewports.insert(ViewportId::ROOT, viewport);
        let (panel, width) = (&mut self.panel, self.width);
        let mut place = Rect::ZERO;
        let mut output = self.ctx.run_ui(input, |ui| {
            let t = Theme::of(ui.ctx());
            // Not see-through like other things that float: behind it is
            // whatever is on the desktop.
            let frame = Frame::NONE
                .fill(t.background)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(size::CARD_RADIUS)
                .shadow(t.glass_frame().shadow)
                .outer_margin(SHADOW)
                .inner_margin(INSIDE);
            let shown = frame.show(ui, |ui| {
                ui.set_width(width - 2.0 * f32::from(INSIDE) - 2.0);
                add(ui, panel);
            });
            panel.opened = false;
            place = shown.response.rect;
        });
        // The response has the outer margin.
        let size = [place.max.x, place.max.y].map(|s| (s * scale).ceil() as usize);
        let mut deltas = std::mem::take(&mut output.textures_delta);
        self.painter.update(deltas.set.drain());
        let shapes = self.ctx.tessellate(std::mem::take(&mut output.shapes), scale);
        let mut image = ColorImage::filled(size, Color32::TRANSPARENT);
        self.painter.paint(&mut image, &shapes, scale);
        self.painter.free(deltas.free.drain());
        let wait = output.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
        let hand = output.platform_output.cursor_icon == egui::CursorIcon::PointingHand;
        Drawn { image, wait, hand }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_has_the_theme() {
        for (dark, theme) in [(true, Theme::DARK), (false, Theme::LIGHT)] {
            for scale in [1.0, 1.5, 2.0] {
                let mut opened = 0;
                let image = picture(200.0, scale, dark, |ui, panel| {
                    opened += usize::from(panel.opened());
                    ui.allocate_space(vec2(50.0, 40.0));
                });
                assert_eq!(opened, 1);
                assert_eq!(image.resolution()[0], ((200.0 + 2.0 * f32::from(SHADOW)) * scale) as usize);
                let [w, h] = image.resolution();
                assert_eq!(image[(w / 2, h / 2)], theme.background);
                assert_eq!(image[(0, 0)].a(), 0);
                // The shadow, under it.
                let below = h - (f32::from(SHADOW) * scale) as usize + 2;
                assert!((1..255).contains(&image[(w / 2, below)].a()));
            }
        }
    }

    #[test]
    fn a_footer_reaches_the_edges() {
        let image = picture(200.0, 1.0, true, |ui, _| {
            ui.allocate_space(vec2(50.0, 40.0));
            footer(ui, |ui| ui.allocate_space(vec2(10.0, 10.0)));
        });
        let [w, h] = image.resolution();
        assert_eq!(w, 200 + 2 * SHADOW as usize);
        let row = h - SHADOW as usize - 20;
        // Inside the border, which stays.
        let (left, right) = (SHADOW as usize, w - SHADOW as usize - 1);
        assert_eq!(
            (image[(left + 1, row)], image[(right - 1, row)]),
            (Theme::DARK.groove, Theme::DARK.groove)
        );
        assert_ne!(image[(left, row)], Theme::DARK.groove);
    }

    #[test]
    fn clicks_arrive() {
        let mut screen = Screen::new(200.0, false);
        let mut clicked = 0;
        let mut add = |ui: &mut Ui, panel: &mut Panel| {
            if tidy_ui::wide_button(ui, tidy_ui::Glyph::Gear, "Close", tidy_ui::Button::Normal).clicked() {
                clicked += 1;
                panel.close();
            }
        };
        screen.settle(1.0, true, &mut add);
        let pos = pos2(100.0, 45.0);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let drawn = screen.frame(vec![egui::Event::PointerMoved(pos)], 1.0, true, 0.1, &mut add);
        assert!(drawn.hand);
        screen.frame(vec![button(true)], 1.0, true, 0.2, &mut add);
        screen.frame(vec![button(false)], 1.0, true, 0.3, &mut add);
        assert!(screen.panel.close);
        assert_eq!(clicked, 1);
    }
}
