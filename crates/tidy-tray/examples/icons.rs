//! Draws all icons that apps can choose from into `icons-dark.png` and
//! `icons-light.png`: `cargo run -p tidy-tray --example icons -- docs`

use tidy_ui::egui::{Align2, Color32, Rect, Sense, Ui, vec2};
use tidy_ui::{Glyph, Icon, Theme, icons, size, theme};

const CELL: f32 = 92.0;
const COLUMNS: usize = 10;

fn sheet(ui: &mut Ui, title: &str, all: &[(String, Icon)]) {
    let t = Theme::of(ui.ctx());
    tidy_ui::title(ui, title);
    let rows = all.len().div_ceil(COLUMNS);
    let (rect, _) =
        ui.allocate_exact_size(vec2(CELL * COLUMNS as f32, 62.0 * rows as f32 + 8.0), Sense::hover());
    for (i, (name, icon)) in all.iter().enumerate() {
        let at = rect.min + vec2(CELL * (i % COLUMNS) as f32, 62.0 * (i / COLUMNS) as f32);
        let cell = Rect::from_min_size(at, vec2(CELL, 62.0));
        tidy_ui::paint_icon(ui, cell.with_max_y(cell.top() + 42.0), *icon, t.text, 26.0);
        let below = cell.center_top() + vec2(0.0, 50.0);
        let font = theme::regular(size::SMALL - 1.0);
        ui.painter().text(below, Align2::CENTER_CENTER, name, font, t.dim);
    }
}

fn main() {
    let folder = std::env::args().nth(1).expect("the folder for the pictures");
    let glyphs: Vec<_> = Glyph::ALL.iter().map(|&g| (format!("{g:?}"), g.into())).collect();
    let drawings: Vec<_> = icons::all().map(|d| (d.name.to_owned(), d.into())).collect();
    for (look, dark) in [("dark", true), ("light", false)] {
        let image = tidy_tray::picture(CELL * COLUMNS as f32 + 28.0, 1.5, dark, |ui, _| {
            sheet(ui, "Glyph, for the parts of an app", &glyphs);
            sheet(ui, "tidy_icons::named, for what an app does", &drawings);
        });
        let [w, h] = image.resolution().map(|s| s as u32);
        let file = std::fs::File::create(format!("{folder}/icons-{look}.png")).expect("the file");
        let mut png = png::Encoder::new(file, w, h);
        png.set_color(png::ColorType::Rgba);
        let data: Vec<u8> = image.pixels().iter().flat_map(Color32::to_srgba_unmultiplied).collect();
        png.write_header().and_then(|mut p| p.write_image_data(&data)).expect("the picture");
    }
}
