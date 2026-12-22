//! Paints egui's triangles into a picture, without a graphics card.

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, ImageData, ImageDelta, Mesh, Primitive, Vertex, WHITE_UV};
use egui::{Color32, ColorImage, Rect, TextureId};

/// Corners are placed to this part of a pixel.
const PART: i64 = 256;

/// Holds the textures: the letters, and an app's own pictures.
#[derive(Default)]
pub struct Painter {
    textures: HashMap<TextureId, ColorImage>,
}

impl Painter {
    /// Takes new and changed textures.
    pub fn update<L: IntoIterator<Item = ImageDelta>>(
        &mut self,
        set: impl IntoIterator<Item = (TextureId, L)>,
    ) {
        for (id, deltas) in set {
            for delta in deltas {
                let ImageData::Color(new) = delta.image;
                let Some([left, top]) = delta.pos else {
                    self.textures.insert(id, (*new).clone());
                    continue;
                };
                let Some(all) = self.textures.get_mut(&id) else { continue };
                let (width, [w, h]) = (all.resolution()[0], new.resolution());
                for y in 0..h {
                    let at = (top + y) * width + left;
                    all.pixels_mut()[at..at + w].copy_from_slice(&new.pixels()[y * w..(y + 1) * w]);
                }
            }
        }
    }

    /// Forgets textures.
    pub fn free(&mut self, ids: impl IntoIterator<Item = TextureId>) {
        for id in ids {
            self.textures.remove(&id);
        }
    }

    /// Paints over what is in `image`.
    pub fn paint(&self, image: &mut ColorImage, shapes: &[ClippedPrimitive], scale: f32) {
        for shape in shapes {
            // Callbacks are for graphics cards; the kit has none.
            let Primitive::Mesh(mesh) = &shape.primitive else { continue };
            let Some(texture) = self.textures.get(&mesh.texture_id) else { continue };
            self.mesh(image, clip(shape.clip_rect, image.resolution(), scale), mesh, texture, scale);
        }
    }

    fn mesh(&self, image: &mut ColorImage, clip: [i64; 4], mesh: &Mesh, texture: &ColorImage, scale: f32) {
        for corner in mesh.indices.as_chunks::<3>().0 {
            let corners = corner.map(|i| mesh.vertices[i as usize]);
            triangle(image, clip, corners, texture, scale);
        }
    }
}

/// Left, top, right, bottom in pixels, without the last ones.
fn clip(rect: Rect, size: [usize; 2], scale: f32) -> [i64; 4] {
    let pixel = |v: f32, most: usize| ((v * scale).round() as i64).clamp(0, most as i64);
    [
        pixel(rect.min.x, size[0]),
        pixel(rect.min.y, size[1]),
        pixel(rect.max.x, size[0]),
        pixel(rect.max.y, size[1]),
    ]
}

/// Paints every pixel whose middle is inside. One on the line between two
/// triangles belongs to exactly one of them, or see-through shapes would show
/// their seams.
fn triangle(
    image: &mut ColorImage,
    [left, top, right, bottom]: [i64; 4],
    mut corners: [Vertex; 3],
    texture: &ColorImage,
    scale: f32,
) {
    let place = |v: &Vertex| [v.pos.x, v.pos.y].map(|c| (c * scale * PART as f32).round() as i64);
    let mut at = corners.each_ref().map(place);
    let area = |p: [[i64; 2]; 3]| {
        (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0])
    };
    let mut whole = area(at);
    if whole == 0 {
        return;
    }
    if whole < 0 {
        corners.swap(1, 2);
        at.swap(1, 2);
        whole = -whole;
    }
    let flat = corners.iter().all(|c| c.uv == WHITE_UV && c.color == corners[0].color);
    if flat && corners[0].color == Color32::TRANSPARENT {
        return;
    }
    let ys = at.map(|p| p[1]);
    let (low, high) = (ys.into_iter().min().unwrap_or(0), ys.into_iter().max().unwrap_or(0));
    let width = image.resolution()[0];
    for y in top.max(low.div_euclid(PART))..bottom.min(high.div_euclid(PART) + 1) {
        let middle = y * PART + PART / 2;
        let (mut from, mut to) = (left, right);
        // For the edge opposite of each corner: how much of that corner there
        // is at x = 0, and how much more with each pixel.
        let mut parts = [(0, 0); 3];
        for (i, part) in parts.iter_mut().enumerate() {
            let (a, b) = (at[(i + 1) % 3], at[(i + 2) % 3]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let start = dx * (middle - a[1]) - dy * (PART / 2 - a[0]);
            let step = -dy * PART;
            *part = (start, step);
            // Top and left edges have their pixels, the others do not.
            let least = i64::from(!(dy < 0 || dy == 0 && dx > 0));
            match step {
                0 if start < least => to = from,
                0 => {}
                1.. => from = from.max(-(start - least).div_euclid(step)),
                _ => to = to.min((start - least).div_euclid(-step) + 1),
            }
        }
        if from >= to {
            continue;
        }
        let row = y as usize * width;
        let line = &mut image.pixels_mut()[row + from as usize..row + to as usize];
        if flat {
            for pixel in line {
                *pixel = over(corners[0].color, *pixel);
            }
            continue;
        }
        for (x, pixel) in (from..to).zip(line) {
            let share = parts.map(|(start, step)| (start + x * step) as f32 / whole as f32);
            let mix = |value: fn(&Vertex) -> f32| -> f32 {
                corners.iter().zip(share).map(|(c, share)| value(c) * share).sum()
            };
            let ink = [
                mix(|c| f32::from(c.color.r())),
                mix(|c| f32::from(c.color.g())),
                mix(|c| f32::from(c.color.b())),
                mix(|c| f32::from(c.color.a())),
            ];
            let texel = texel(texture, mix(|c| c.uv.x), mix(|c| c.uv.y));
            let [r, g, b, a] = std::array::from_fn(|i| (ink[i] * texel[i] / 255.0).round() as u8);
            *pixel = over(Color32::from_rgba_premultiplied(r, g, b, a), *pixel);
        }
    }
}

/// The colour of a texture between the middles of its four nearest pixels.
fn texel(texture: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let [w, h] = texture.resolution();
    let axis = |at: f32, size: usize| {
        let at = (at * size as f32 - 0.5).clamp(0.0, (size - 1) as f32);
        let first = at as usize;
        (first, (first + 1).min(size - 1), at - first as f32)
    };
    let ((x0, x1, fx), (y0, y1, fy)) = (axis(u, w), axis(v, h));
    let at = |x: usize, y: usize| texture.pixels()[y * w + x].to_array().map(f32::from);
    let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    std::array::from_fn(|i| {
        let upper = a[i] + (b[i] - a[i]) * fx;
        let lower = c[i] + (d[i] - c[i]) * fx;
        upper + (lower - upper) * fy
    })
}

/// `new` on `old`; both have their transparency multiplied in.
fn over(new: Color32, old: Color32) -> Color32 {
    let rest = 255 - u32::from(new.a());
    if rest == 0 {
        return new;
    }
    let (new, old) = (new.to_array(), old.to_array());
    let [r, g, b, a] =
        std::array::from_fn(|i| (u32::from(new[i]) + (u32::from(old[i]) * rest + 127) / 255).min(255) as u8);
    Color32::from_rgba_premultiplied(r, g, b, a)
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2};

    use super::*;

    fn painted(mesh: Mesh) -> ColorImage {
        let mut painter = Painter::default();
        painter.textures.insert(TextureId::default(), ColorImage::filled([2, 2], Color32::WHITE));
        let mut image = ColorImage::filled([20, 20], Color32::TRANSPARENT);
        let clip_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(20.0, 18.0));
        painter.paint(&mut image, &[ClippedPrimitive { clip_rect, primitive: Primitive::Mesh(mesh) }], 1.0);
        image
    }

    #[test]
    fn no_seams_and_no_gaps() {
        // A see-through fan around a middle: every pixel once.
        let ink = Color32::from_rgba_premultiplied(50, 0, 0, 100);
        let mut mesh = Mesh::default();
        mesh.colored_vertex(pos2(9.3, 10.0), ink);
        let around = [(2.0, 2.0), (10.5, 2.0), (18.0, 2.0), (18.0, 19.0), (6.5, 19.0), (2.0, 19.0)];
        for (x, y) in around {
            mesh.colored_vertex(pos2(x, y), ink);
        }
        for i in 1..=6 {
            mesh.add_triangle(0, i, i % 6 + 1);
        }
        let image = painted(mesh);
        for y in 0..20 {
            for x in 0..20 {
                let inside = (2..18).contains(&x) && (2..18).contains(&y);
                let expected = if inside { ink } else { Color32::TRANSPARENT };
                assert_eq!(image[(x, y)], expected, "{x} {y}");
            }
        }
    }

    #[test]
    fn colours_run() {
        let mut mesh = Mesh::default();
        for (x, y, ink) in [(0.0, 0.0, 0), (20.0, 0.0, 200), (20.0, 20.0, 200), (0.0, 20.0, 0)] {
            mesh.colored_vertex(pos2(x, y), Color32::from_gray(ink));
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        let image = painted(mesh);
        assert_eq!([0, 10, 19].map(|x| image[(x, 5)].r()), [5, 105, 195]);
    }

    #[test]
    fn one_on_another() {
        let half = Color32::from_rgba_premultiplied(0, 64, 0, 128);
        assert_eq!(over(half, Color32::from_rgb(200, 0, 0)), Color32::from_rgb(100, 64, 0));
        assert_eq!(over(Color32::WHITE, half), Color32::WHITE);
    }
}
