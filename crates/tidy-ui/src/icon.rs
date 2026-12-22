//! Small pictures in front of names.

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, TextureId, Ui, pos2, vec2};

use crate::faded;

/// Width and height of an icon in a line.
pub(crate) const SIDE: f32 = 16.0;

/// A picture in front of a name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Icon {
    /// Drawn by this crate, in the colour of the text.
    Glyph(Glyph),
    /// A picture of the app's own, which is square.
    Image(TextureId),
}

/// The icons this crate draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Glyph {
    /// Everything: four small squares.
    Grid,
    /// Some program.
    Window,
    /// Something in the browser.
    Globe,
    /// A radial menu.
    Radial,
    /// A command.
    Play,
    /// A cube.
    Cube,
    Keyboard,
    /// Settings.
    Sliders,
    /// Nothing.
    None,
    /// Back to how it was.
    Reset,
    /// The settings of the app itself.
    Gear,
    /// Another one.
    Plus,
    /// Files.
    Folder,
    /// Something to download.
    Download,
    /// The other way round.
    Swap,
    /// Ends the app.
    Power,
}

impl From<Glyph> for Icon {
    fn from(g: Glyph) -> Self {
        Self::Glyph(g)
    }
}

/// Paints an icon in the middle of `rect`.
pub(crate) fn paint(ui: &Ui, rect: Rect, icon: Icon, ink: Color32) {
    let rect = Rect::from_center_size(rect.center(), vec2(SIDE, SIDE));
    let glyph = match icon {
        Icon::Glyph(g) => g,
        Icon::Image(id) => {
            let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            ui.painter().image(id, rect, all, faded(ui, Color32::WHITE));
            return;
        }
    };
    let p = ui.painter();
    let line = Stroke::new(1.4, ink);
    let at = |x: f32, y: f32| rect.min + vec2(x, y);
    let lines = |points: &[(f32, f32)]| {
        p.line(points.iter().map(|q| at(q.0, q.1)).collect(), line);
    };
    let frame = |x0, y0, x1, y1, radius: u8| {
        let part = Rect::from_min_max(at(x0, y0), at(x1, y1));
        p.rect_stroke(part, CornerRadius::same(radius), line, StrokeKind::Middle);
    };
    match glyph {
        Glyph::Grid => {
            for (x, y) in [(2.0, 2.0), (9.0, 2.0), (2.0, 9.0), (9.0, 9.0)] {
                frame(x, y, x + 5.0, y + 5.0, 1);
            }
        }
        Glyph::Window => {
            frame(1.5, 2.5, 14.5, 13.5, 2);
            lines(&[(1.5, 6.0), (14.5, 6.0)]);
        }
        Glyph::Globe => {
            p.circle_stroke(at(8.0, 8.0), 6.4, line);
            p.add(egui::epaint::EllipseShape::stroke(at(8.0, 8.0), vec2(2.8, 6.4), line));
            lines(&[(1.8, 8.0), (14.2, 8.0)]);
        }
        Glyph::Radial => {
            p.circle_stroke(at(8.0, 8.0), 6.6, line);
            p.circle_stroke(at(8.0, 8.0), 2.4, line);
            for i in 0..4 {
                let way = egui::Vec2::angled(std::f32::consts::FRAC_PI_4 * (2 * i + 1) as f32);
                p.line_segment([at(8.0, 8.0) + way * 2.4, at(8.0, 8.0) + way * 6.6], line);
            }
        }
        Glyph::Play => {
            p.circle_stroke(at(8.0, 8.0), 6.6, line);
            let points = vec![at(6.4, 5.0), at(11.4, 8.0), at(6.4, 11.0)];
            p.add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
        }
        Glyph::Cube => {
            lines(&[(8.0, 1.5), (14.0, 4.7), (14.0, 11.3), (8.0, 14.5), (2.0, 11.3), (2.0, 4.7), (8.0, 1.5)]);
            lines(&[(2.0, 4.7), (8.0, 8.0), (14.0, 4.7)]);
            lines(&[(8.0, 8.0), (8.0, 14.5)]);
        }
        Glyph::Keyboard => {
            frame(1.0, 3.5, 15.0, 12.5, 2);
            for x in [4.0, 6.7, 9.3, 12.0] {
                p.circle_filled(at(x, 6.5), 0.9, ink);
            }
            lines(&[(4.5, 9.8), (11.5, 9.8)]);
        }
        Glyph::Sliders => {
            for (y, x) in [(3.5, 10.5), (8.0, 5.0), (12.5, 9.0)] {
                lines(&[(1.5, y), (x - 2.0, y)]);
                lines(&[(x + 2.0, y), (14.5, y)]);
                p.circle_stroke(at(x, y), 1.9, line);
            }
        }
        Glyph::None => {
            p.circle_stroke(at(8.0, 8.0), 6.4, line);
            lines(&[(3.5, 3.5), (12.5, 12.5)]);
        }
        Glyph::Reset => {
            let arc = (0..=20).map(|i| {
                let turn = -2.4 + 5.0 * i as f32 / 20.0;
                at(8.0, 8.5) + egui::Vec2::angled(turn) * 5.4
            });
            p.line(arc.collect(), line);
            lines(&[(3.6, 1.6), (3.8, 5.2), (7.4, 4.8)]);
        }
        Glyph::Gear => {
            // Eight teeth, each a quarter turn of 32 steps out and in.
            let edge = (0..=32).map(|i| {
                let turn = std::f32::consts::TAU * (i as f32 - 0.5) / 32.0;
                let radius = if i % 4 < 2 { 6.9 } else { 5.1 };
                at(8.0, 8.0) + egui::Vec2::angled(turn) * radius
            });
            p.line(edge.collect(), line);
            p.circle_stroke(at(8.0, 8.0), 2.2, line);
        }
        Glyph::Plus => {
            lines(&[(8.0, 2.8), (8.0, 13.2)]);
            lines(&[(2.8, 8.0), (13.2, 8.0)]);
        }
        Glyph::Folder => {
            let edge = [
                (1.5, 13.0),
                (1.5, 3.0),
                (6.2, 3.0),
                (7.8, 5.0),
                (14.5, 5.0),
                (14.5, 13.0),
                (1.5, 13.0),
                (1.5, 3.0),
            ];
            lines(&edge);
        }
        Glyph::Download => {
            lines(&[(8.0, 1.8), (8.0, 10.2)]);
            lines(&[(4.6, 7.0), (8.0, 10.4), (11.4, 7.0)]);
            lines(&[(2.0, 10.8), (2.0, 13.8), (14.0, 13.8), (14.0, 10.8)]);
        }
        Glyph::Swap => {
            lines(&[(2.0, 5.2), (13.6, 5.2)]);
            lines(&[(10.6, 2.2), (13.8, 5.2), (10.6, 8.2)]);
            lines(&[(14.0, 10.8), (2.4, 10.8)]);
            lines(&[(5.4, 7.8), (2.2, 10.8), (5.4, 13.8)]);
        }
        Glyph::Power => {
            lines(&[(8.0, 1.8), (8.0, 7.4)]);
            // A circle, open at the top.
            let around = (0..=20).map(|i| {
                let turn = (40.0 + 14.0 * i as f32).to_radians();
                (8.0 + 5.6 * turn.sin(), 8.8 - 5.6 * turn.cos())
            });
            lines(&around.collect::<Vec<_>>());
        }
    }
}
