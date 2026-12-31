//! From SVG paths to points and triangles, for those who draw without a
//! library for SVG.

use std::f32::consts::{PI, TAU};

/// A line through points.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// The points, without the first one again at the end.
    pub points: Vec<[f32; 2]>,
    /// Whether it goes back to the first point.
    pub closed: bool,
}

/// The lines of an SVG path, with curves as short straight pieces. Knows the
/// commands M, L, H, V, C, S, A and Z, also relative ones, and ends at others.
pub fn outlines(path: &str) -> Vec<Outline> {
    let mut read = Read { rest: path.as_bytes() };
    let mut all: Vec<Outline> = Vec::new();
    let (mut at, mut start, mut handle) = ([0.0; 2], [0.0; 2], None);
    let mut command = b' ';
    loop {
        if let Some(next) = read.command() {
            command = next;
        } else if !read.number_follows() || command.eq_ignore_ascii_case(&b'z') {
            return all;
        }
        let from = if command.is_ascii_lowercase() { at } else { [0.0; 2] };
        let was = handle.take();
        let end = match command.to_ascii_lowercase() {
            b'm' => {
                let Some(p) = read.point(from) else { return all };
                (at, start) = (p, p);
                all.push(Outline { points: vec![p], closed: false });
                // More points after the first are lines.
                command = if command == b'm' { b'l' } else { b'L' };
                continue;
            }
            b'z' => {
                if let Some(last) = all.last_mut() {
                    last.closed = true;
                    if last.points.len() > 1 && near(last.points[0], at) {
                        last.points.pop();
                    }
                }
                at = start;
                continue;
            }
            _ if all.is_empty() => return all,
            b'l' => read.point(from),
            b'h' => read.number().map(|x| [from[0] + x, at[1]]),
            b'v' => read.number().map(|y| [at[0], from[1] + y]),
            kind @ (b'c' | b's') => {
                let first = match kind {
                    b'c' => read.point(from),
                    _ => Some(was.map_or(at, |h: [f32; 2]| [2.0 * at[0] - h[0], 2.0 * at[1] - h[1]])),
                };
                let (Some(a), Some(b), Some(end)) = (first, read.point(from), read.point(from)) else {
                    return all;
                };
                handle = Some(b);
                let points = &mut current(&mut all, at).points;
                for i in 1..12 {
                    let t = i as f32 / 12.0;
                    let u = 1.0 - t;
                    points.push([0, 1].map(|k| {
                        u * u * u * at[k]
                            + 3.0 * u * u * t * a[k]
                            + 3.0 * u * t * t * b[k]
                            + t * t * t * end[k]
                    }));
                }
                Some(end)
            }
            b'a' => {
                let numbers = [(); 5].map(|()| read.number());
                let ([Some(rx), Some(ry), Some(_), Some(large), Some(sweep)], Some(end)) =
                    (numbers, read.point(from))
                else {
                    return all;
                };
                let points = &mut current(&mut all, at).points;
                arc(points, at, end, [rx, ry], large != 0.0, sweep != 0.0);
                Some(end)
            }
            _ => None,
        };
        let Some(end) = end else { return all };
        current(&mut all, at).points.push(end);
        at = end;
    }
}

/// The line being drawn: a new one if the last one was closed.
fn current(all: &mut Vec<Outline>, at: [f32; 2]) -> &mut Outline {
    if all.last().is_none_or(|o| o.closed) {
        all.push(Outline { points: vec![at], closed: false });
    }
    all.last_mut().expect("one was added")
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-3
}

/// Points of an arc between two points, which are not among them. An ellipse
/// that is turned is not supported. See "Elliptical arc implementation notes"
/// in the SVG specification.
fn arc(points: &mut Vec<[f32; 2]>, a: [f32; 2], b: [f32; 2], radii: [f32; 2], large: bool, sweep: bool) {
    let [mut rx, mut ry] = radii.map(f32::abs);
    if rx < 1e-6 || ry < 1e-6 || near(a, b) {
        return;
    }
    let (x, y) = ((a[0] - b[0]) / 2.0, (a[1] - b[1]) / 2.0);
    let far = (x / rx).powi(2) + (y / ry).powi(2);
    if far > 1.0 {
        rx *= far.sqrt();
        ry *= far.sqrt();
    }
    let (px, py) = (x / rx, y / ry);
    let length = px * px + py * py;
    let side = ((1.0 - length).max(0.0) / length).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    // The middle, with the radii as units.
    let (cx, cy) = (side * py, -side * px);
    let middle = [(a[0] + b[0]) / 2.0 + cx * rx, (a[1] + b[1]) / 2.0 + cy * ry];
    let from = (py - cy).atan2(px - cx);
    let mut turn = (-py - cy).atan2(-px - cx) - from;
    if sweep && turn < 0.0 {
        turn += TAU;
    } else if !sweep && turn > 0.0 {
        turn -= TAU;
    }
    let steps = (turn.abs() / (PI / 12.0)).ceil().max(1.0) as usize;
    points.extend((1..steps).map(|i| {
        let t = from + turn * i as f32 / steps as f32;
        [middle[0] + rx * t.cos(), middle[1] + ry * t.sin()]
    }));
}

struct Read<'a> {
    rest: &'a [u8],
}

impl Read<'_> {
    fn space(&mut self) {
        while let [b' ' | b',' | b'\n', rest @ ..] = self.rest {
            self.rest = rest;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.space();
        let (&first, rest) = self.rest.split_first()?;
        first.is_ascii_alphabetic().then(|| {
            self.rest = rest;
            first
        })
    }

    fn number_follows(&mut self) -> bool {
        self.space();
        matches!(self.rest, [b'0'..=b'9' | b'-' | b'+' | b'.', ..])
    }

    fn number(&mut self) -> Option<f32> {
        self.space();
        let mut dot = false;
        let end = self.rest.iter().enumerate().position(|(i, c)| match c {
            b'-' | b'+' => i > 0,
            b'.' => std::mem::replace(&mut dot, true),
            c => !c.is_ascii_digit(),
        });
        let (number, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        self.rest = rest;
        std::str::from_utf8(number).ok()?.parse().ok()
    }

    fn point(&mut self, from: [f32; 2]) -> Option<[f32; 2]> {
        Some([from[0] + self.number()?, from[1] + self.number()?])
    }
}

/// Fills an outline that does not cross itself with triangles: three indices of
/// its points for each.
pub fn triangles(points: &[[f32; 2]]) -> Vec<[u32; 3]> {
    let cross =
        |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut left: Vec<usize> = (0..points.len()).collect();
    let area: f32 = (1..points.len().max(2) - 1).map(|i| cross(points[0], points[i], points[i + 1])).sum();
    if area < 0.0 {
        left.reverse();
    }
    let mut all = Vec::new();
    // Cuts off corners with nothing in them, until none is left.
    while left.len() > 2 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let [pa, pb, pc] = [a, b, c].map(|i| points[i]);
            let inside = |p| cross(pa, pb, p) >= 0.0 && cross(pb, pc, p) >= 0.0 && cross(pc, pa, p) >= 0.0;
            cross(pa, pb, pc) >= 0.0 && !left.iter().any(|&i| ![a, b, c].contains(&i) && inside(points[i]))
        });
        let Some(i) = ear else { break };
        all.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]].map(|i| i as u32));
        left.remove(i);
    }
    all
}
