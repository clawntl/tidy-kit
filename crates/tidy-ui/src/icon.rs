//! Small pictures in front of names.

use egui::emath::TSTransform;
use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, TextureId, Ui, pos2, vec2};

use tidy_icons::{Drawing, Shade, outlines, triangles};
use tidy_theme::Theme;

use crate::faded;

/// Width and height of an icon in a line.
pub(crate) const SIDE: f32 = 16.0;

/// A picture in front of a name.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Icon {
    /// Drawn by this crate, in the colour of the text.
    Glyph(Glyph),
    /// One of the shared drawings, with lines in the colour of the text and
    /// filled in blue.
    Drawing(&'static Drawing),
    /// A picture of the app's own, which is square.
    Image(TextureId),
}

/// Makes [`Glyph`] and the list of all of them from one list.
macro_rules! glyphs {
    ($($(#[$doc:meta])* $name:ident,)*) => {
        /// The icons this crate draws, for the parts of an app. There are more
        /// in `tidy_icons`, for what an app does.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[allow(missing_docs)]
        pub enum Glyph {
            $($(#[$doc])* $name,)*
        }

        impl Glyph {
            /// All of them.
            pub const ALL: &[Self] = &[$(Self::$name,)*];
        }
    };
}

glyphs! {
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
    /// To where one came from.
    Back,
    /// Light, brightness.
    Sun,
    /// Easier on the eyes.
    Eye,
    /// Sound.
    Speaker,
    /// No sound.
    Muted,
    /// A screen.
    Monitor,
    Mouse,
    /// How something looks.
    Picture,
    /// Light and dark.
    Contrast,
    /// Faster.
    Fast,
    /// A mark in the middle, for aiming.
    Crosshair,
    /// How fast something runs.
    Meter,
    /// A lamp.
    Lamp,
    /// Round and round.
    Turn,
    /// Only one of several ways.
    Single,
    /// To change how something is arranged.
    Pen,
    /// Colour.
    Drop,
    /// Looks after something.
    Shield,
    /// Pressed for a moment.
    Short,
    /// Held down.
    Long,
    /// Pressed twice.
    Double,
    /// Several parts together.
    Parts,
    /// A drawing on paper.
    Sheet,
    /// An electronic part.
    Chip,
}

impl From<&'static Drawing> for Icon {
    fn from(d: &'static Drawing) -> Self {
        Self::Drawing(d)
    }
}

impl From<Glyph> for Icon {
    fn from(g: Glyph) -> Self {
        Self::Glyph(g)
    }
}

/// Paints shapes of an icon from (0, 0) to ([`SIDE`], [`SIDE`]) where they belong.
struct Pen<'a> {
    ui: &'a Ui,
    place: TSTransform,
}

impl Pen<'_> {
    fn add(&self, shape: impl Into<Shape>) {
        let mut shape = shape.into();
        shape.transform(self.place);
        self.ui.painter().add(shape);
    }

    fn line(&self, points: Vec<Pos2>, stroke: Stroke) {
        self.add(Shape::line(points, stroke));
    }

    fn line_segment(&self, ends: [Pos2; 2], stroke: Stroke) {
        self.add(Shape::line_segment(ends, stroke));
    }

    fn circle_stroke(&self, middle: Pos2, radius: f32, stroke: Stroke) {
        self.add(Shape::circle_stroke(middle, radius, stroke));
    }

    fn circle_filled(&self, middle: Pos2, radius: f32, ink: Color32) {
        self.add(Shape::circle_filled(middle, radius, ink));
    }

    fn rect_stroke(&self, rect: Rect, corners: CornerRadius, stroke: Stroke, kind: StrokeKind) {
        self.add(Shape::rect_stroke(rect, corners, stroke, kind));
    }
}

/// Paints an icon in the middle of `rect`.
pub(crate) fn paint(ui: &Ui, rect: Rect, icon: Icon, ink: Color32) {
    paint_icon(ui, rect, icon, ink, SIDE);
}

/// Paints an icon in the middle of `rect`, `side` wide and high, with lines in
/// the colour `ink`. For an app's own pictures; the controls take an [`Icon`].
pub fn paint_icon(ui: &Ui, rect: Rect, icon: Icon, ink: Color32, side: f32) {
    let glyph = match icon {
        Icon::Glyph(g) => g,
        Icon::Drawing(d) => {
            let place = Rect::from_center_size(rect.center(), vec2(side, side));
            return paint_drawing(ui, place, d, ink);
        }
        Icon::Image(id) => {
            let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            let place = Rect::from_center_size(rect.center(), vec2(side, side));
            ui.painter().image(id, place, all, faded(ui, Color32::WHITE));
            return;
        }
    };
    // Drawn at its usual size, then made larger. Its lines get thicker too, but less so.
    let scale = side / SIDE;
    let place = TSTransform::new(rect.center().to_vec2() - vec2(side, side) / 2.0, scale);
    let p = Pen { ui, place };
    let line = Stroke::new(1.4 / scale.sqrt(), ink);
    let at = |x: f32, y: f32| pos2(x, y);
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
        Glyph::Back => {
            lines(&[(13.5, 8.0), (2.8, 8.0)]);
            lines(&[(7.2, 3.4), (2.6, 8.0), (7.2, 12.6)]);
        }
        Glyph::Sun => {
            p.circle_stroke(at(8.0, 8.0), 3.0, line);
            for i in 0..8 {
                let way = egui::Vec2::angled(std::f32::consts::FRAC_PI_4 * i as f32);
                p.line_segment([at(8.0, 8.0) + way * 5.2, at(8.0, 8.0) + way * 7.0], line);
            }
        }
        Glyph::Eye => {
            // An arc above and one below, from corner to corner.
            let arc = |way: f32| {
                (0..=16).map(move |i| {
                    let part = i as f32 / 16.0;
                    (1.2 + 13.6 * part, 8.0 + way * 4.6 * (std::f32::consts::PI * part).sin())
                })
            };
            let mut edge: Vec<_> = arc(-1.0).chain(arc(1.0).rev()).collect();
            edge.push(edge[0]);
            lines(&edge);
            p.circle_stroke(at(8.0, 8.0), 2.0, line);
        }
        Glyph::Speaker | Glyph::Muted => {
            let edge =
                [(1.5, 6.0), (4.2, 6.0), (7.8, 3.0), (7.8, 13.0), (4.2, 10.0), (1.5, 10.0), (1.5, 6.0)];
            lines(&edge);
            if glyph == Glyph::Muted {
                lines(&[(10.6, 6.0), (14.6, 10.0)]);
                lines(&[(14.6, 6.0), (10.6, 10.0)]);
            } else {
                for r in [3.0, 6.0] {
                    let wave = (0..=10).map(|i| {
                        let turn = (-48.0 + 9.6 * i as f32).to_radians();
                        (7.9 + r * turn.cos(), 8.0 + r * turn.sin())
                    });
                    lines(&wave.collect::<Vec<_>>());
                }
            }
        }
        Glyph::Monitor => {
            frame(1.0, 2.0, 15.0, 11.0, 2);
            lines(&[(8.0, 11.0), (8.0, 14.0)]);
            lines(&[(5.0, 14.0), (11.0, 14.0)]);
        }
        Glyph::Mouse => {
            frame(3.8, 1.5, 12.2, 14.5, 4);
            lines(&[(8.0, 4.4), (8.0, 7.0)]);
        }
        Glyph::Picture => {
            frame(1.5, 2.5, 14.5, 13.5, 2);
            p.circle_stroke(at(5.4, 6.2), 1.3, line);
            lines(&[(2.0, 12.4), (6.2, 9.0), (8.2, 10.6), (11.0, 7.4), (14.2, 10.6)]);
        }
        Glyph::Contrast => {
            p.circle_stroke(at(8.0, 8.0), 6.4, line);
            let half = (0..=16).map(|i| {
                let turn = (-90.0 + 180.0 * i as f32 / 16.0).to_radians();
                at(8.0 + 6.4 * turn.cos(), 8.0 + 6.4 * turn.sin())
            });
            p.add(egui::Shape::convex_polygon(half.collect(), ink, Stroke::NONE));
        }
        Glyph::Fast => {
            lines(&[(2.6, 3.4), (7.4, 8.0), (2.6, 12.6)]);
            lines(&[(8.4, 3.4), (13.2, 8.0), (8.4, 12.6)]);
        }
        Glyph::Crosshair => {
            p.circle_stroke(at(8.0, 8.0), 4.8, line);
            for (from, to) in [
                ((8.0, 1.0), (8.0, 5.4)),
                ((8.0, 10.6), (8.0, 15.0)),
                ((1.0, 8.0), (5.4, 8.0)),
                ((10.6, 8.0), (15.0, 8.0)),
            ] {
                lines(&[from, to]);
            }
        }
        Glyph::Meter => {
            let around = (0..=24).map(|i| {
                let turn = (160.0 + 220.0 * i as f32 / 24.0).to_radians();
                (8.0 + 6.4 * turn.cos(), 9.4 + 6.4 * turn.sin())
            });
            lines(&around.collect::<Vec<_>>());
            lines(&[(8.0, 9.6), (11.0, 6.2)]);
            p.circle_filled(at(8.0, 9.6), 1.5, ink);
        }
        Glyph::Pen => {
            lines(&[(2.4, 13.6), (3.2, 10.2), (10.8, 2.6), (13.4, 5.2), (5.8, 12.8), (2.4, 13.6)]);
            lines(&[(8.9, 4.5), (11.5, 7.1)]);
        }
        Glyph::Drop => {
            let around = (0..=20).map(|i| {
                let turn = (-30.0 + 240.0 * i as f32 / 20.0).to_radians();
                (8.0 + 4.6 * turn.cos(), 9.6 + 4.6 * turn.sin())
            });
            let mut edge: Vec<_> = around.collect();
            edge.push((8.0, 1.8));
            edge.push(edge[0]);
            lines(&edge);
        }
        Glyph::Shield => {
            let side = [(8.0, 1.6), (13.2, 3.6), (13.2, 7.8), (12.2, 10.6), (10.4, 12.8), (8.0, 14.4)];
            lines(&side);
            lines(&side.map(|(x, y)| (16.0 - x, y)));
        }
        Glyph::Short => {
            p.circle_filled(at(8.0, 8.0), 2.6, ink);
        }
        Glyph::Long => {
            p.add(Shape::rect_filled(Rect::from_min_max(at(1.5, 5.6), at(14.5, 10.4)), 2.4, ink));
        }
        Glyph::Double => {
            p.circle_filled(at(4.4, 8.0), 2.6, ink);
            p.circle_filled(at(11.6, 8.0), 2.6, ink);
        }
        Glyph::Parts => {
            for (x, y) in [(8.0, 1.2), (4.4, 7.4), (11.6, 7.4)] {
                let q = |dx: f32, dy: f32| (x + dx, y + dy);
                lines(&[
                    q(0.0, 0.0),
                    q(3.3, 1.8),
                    q(3.3, 5.2),
                    q(0.0, 7.0),
                    q(-3.3, 5.2),
                    q(-3.3, 1.8),
                    q(0.0, 0.0),
                ]);
                lines(&[q(-3.3, 1.8), q(0.0, 3.5), q(3.3, 1.8)]);
                lines(&[q(0.0, 3.5), q(0.0, 7.0)]);
            }
        }
        Glyph::Sheet => {
            frame(1.5, 2.5, 14.5, 13.5, 1);
            lines(&[(8.5, 13.5), (8.5, 10.0), (14.5, 10.0)]);
            lines(&[(4.0, 5.5), (9.5, 5.5)]);
        }
        Glyph::Chip => {
            frame(4.0, 4.0, 12.0, 12.0, 1);
            for a in [6.4, 9.6] {
                lines(&[(a, 1.4), (a, 4.0)]);
                lines(&[(a, 12.0), (a, 14.6)]);
                lines(&[(1.4, a), (4.0, a)]);
                lines(&[(12.0, a), (14.6, a)]);
            }
        }
        Glyph::Lamp => {
            let around = (0..=24).map(|i| {
                let turn = (125.0 + 290.0 * i as f32 / 24.0).to_radians();
                (8.0 + 4.6 * turn.cos(), 6.2 + 4.6 * turn.sin())
            });
            let mut edge: Vec<_> = around.collect();
            edge.insert(0, (6.0, 11.6));
            edge.push((10.0, 11.6));
            edge.push((6.0, 11.6));
            lines(&edge);
            lines(&[(6.6, 14.2), (9.4, 14.2)]);
        }
        Glyph::Turn => {
            for half in [0.0, 180.0] {
                let arc = (0..=14).map(|i| {
                    let turn = (half + 20.0 + 130.0 * i as f32 / 14.0_f32).to_radians();
                    (8.0 + 5.8 * turn.cos(), 8.0 + 5.8 * turn.sin())
                });
                lines(&arc.collect::<Vec<_>>());
            }
            lines(&[(2.6, 14.2), (2.9, 10.8), (6.2, 11.4)]);
            lines(&[(13.4, 1.8), (13.1, 5.2), (9.8, 4.6)]);
        }
        Glyph::Single => {
            lines(&[(2.0, 8.0), (13.6, 8.0)]);
            lines(&[(9.4, 3.6), (13.8, 8.0), (9.4, 12.4)]);
            p.circle_filled(at(2.6, 8.0), 1.6, ink);
        }
    }
}

/// Paints a shared drawing into the square `place`.
fn paint_drawing(ui: &Ui, place: Rect, drawing: &Drawing, ink: Color32) {
    /// The units of a drawing.
    const UNITS: f32 = 24.0;
    let t = Theme::of(ui.ctx());
    let scale = place.width() / UNITS;
    let points =
        |of: &[[f32; 2]]| -> Vec<Pos2> { of.iter().map(|p| place.min + vec2(p[0], p[1]) * scale).collect() };
    for (path, shade) in drawing.filled() {
        let strong = match shade {
            Shade::Pale => 0.4,
            Shade::Light => 0.6,
            Shade::Middle => 0.8,
            Shade::Dark => 1.0,
        };
        let fill = faded(ui, t.accent).gamma_multiply(strong * f32::from(ink.a()) / 255.0);
        for shape in outlines(path) {
            let points = points(&shape.points);
            let mut mesh = egui::Mesh::default();
            for p in &points {
                mesh.colored_vertex(*p, fill);
            }
            for [a, b, c] in triangles(&shape.points) {
                mesh.add_triangle(a, b, c);
            }
            ui.painter().add(mesh);
            // Triangles have rough edges.
            ui.painter().add(Shape::closed_line(points, Stroke::new(0.8, fill)));
        }
    }
    let line = Stroke::new((1.5 * scale).max(1.1), ink);
    for shape in outlines(drawing.lines) {
        let points = points(&shape.points);
        let long: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
        if long < line.width / 2.0 {
            // So short that it is meant as a dot.
            ui.painter().circle_filled(points[0], line.width * 0.75, ink);
        } else if shape.closed {
            ui.painter().add(Shape::closed_line(points, line));
        } else {
            ui.painter().add(Shape::line(points, line));
        }
    }
}
