//! Shows an icon next to the clock until Quit is chosen in its panel. With a
//! folder (`tray <folder>`), it draws the panel into pictures there instead.

use tidy_tray::Panel;
use tidy_ui::egui::{Align, Layout, Ui};
use tidy_ui::{Glyph, More, Pressed, Row, Status, Tile};

struct Content {
    on: [bool; 8],
    level: usize,
    choosing: bool,
    light: f32,
    speed: f32,
}

impl Content {
    fn new() -> Self {
        let on = [true, false, true, false, false, false, true, false];
        Self { on, level: 1, choosing: false, light: 70.0, speed: 1.0 }
    }

    /// True if Quit was chosen.
    fn show(&mut self, ui: &mut Ui, panel: &mut Panel) -> bool {
        const LEVELS: [&str; 4] = ["Off", "Low", "Medium", "High"];
        if panel.opened() {
            self.choosing = false;
        }
        if self.choosing {
            self.choosing = !tidy_ui::back(ui, "Tile 1");
            ui.add_space(4.0);
            for (i, name) in LEVELS.into_iter().enumerate() {
                let row = Row { name, selected: self.level == i, ..Row::default() };
                if tidy_ui::list_row(ui, row).clicked() {
                    self.level = i;
                }
            }
        } else {
            let tile = |name, icon: Glyph, on, more| Tile {
                name,
                icon: Some(icon.into()),
                on,
                more,
                ..Tile::default()
            };
            let tiles = [
                tile("Tile 1", Glyph::Eye, self.level > 0, More::Beside),
                tile("Tile 2", Glyph::Crosshair, self.on[1], More::None),
                tile("Tile 3", Glyph::Picture, false, More::Whole),
                tile("Tile 4", Glyph::Contrast, self.on[3], More::None),
                tile("Tile 5", Glyph::Fast, self.on[4], More::None),
                tile("A name that is too long", Glyph::Lamp, self.on[5], More::Beside),
                tile("Tile 7", Glyph::Turn, self.on[6], More::None),
                tile("Tile 8", Glyph::Meter, self.on[7], More::None),
            ];
            match tidy_ui::tiles(ui, "tiles", &tiles) {
                Some(Pressed::Tile(0)) => self.level = usize::from(self.level == 0),
                Some(Pressed::Tile(i)) => self.on[i] = !self.on[i],
                Some(Pressed::More(_)) => self.choosing = true,
                None => {}
            }
            ui.add_space(2.0);
            let mute = Some("A button");
            let icon = if self.on[0] { Glyph::Speaker } else { Glyph::Muted };
            let (ends, _) = tidy_ui::slider_line(ui, icon, mute, Some("Choices"), |ui| {
                tidy_ui::amount(ui, "A slider", &mut self.light, 0.0..=100.0, 1.0)
            });
            self.on[0] ^= ends.icon;
            self.choosing |= ends.more;
            tidy_ui::slider_line(ui, Glyph::Meter, None, None, |ui| {
                tidy_ui::level(ui, "A factor", &mut self.speed, None, 0.1..=10.0)
            });
        }
        tidy_tray::footer(ui, |ui| {
            tidy_ui::status(ui, Status::Good, "It works");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let quit = tidy_ui::tool(ui, Glyph::Power, "Quit").clicked();
                if quit || tidy_ui::tool(ui, Glyph::Gear, "Settings").clicked() {
                    panel.close();
                }
                quit
            })
            .inner
        })
    }
}

const WIDTH: f32 = 340.0;

fn save(picture: &tidy_ui::egui::ColorImage, file: &std::path::Path) -> std::io::Result<()> {
    let [w, h] = picture.resolution().map(|s| s as u32);
    let mut png = png::Encoder::new(std::fs::File::create(file)?, w, h);
    png.set_color(png::ColorType::Rgba);
    let straight: Vec<u8> = picture.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    png.write_header()?.write_image_data(&straight)?;
    Ok(())
}

fn pictures(folder: &std::path::Path) -> std::io::Result<()> {
    for (dark, look) in [(true, "dark"), (false, "light")] {
        for (choosing, page) in [(false, "tiles"), (true, "choice")] {
            let mut content = Content::new();
            let picture = tidy_tray::picture(WIDTH, 2.0, dark, |ui, panel| {
                content.show(ui, panel);
                content.choosing = choosing;
            });
            save(&picture, &folder.join(format!("tray-{page}-{look}.png")))?;
        }
    }
    Ok(())
}

fn main() -> std::io::Result<()> {
    if let Some(folder) = std::env::args().nth(1) {
        return pictures(folder.as_ref());
    }
    #[cfg(windows)]
    {
        let (tell, quit) = std::sync::mpsc::channel();
        let mut content = Content::new();
        let _tray = tidy_tray::Tray::start("tidy-tray", WIDTH, move |ui, panel| {
            if content.show(ui, panel) {
                let _ = tell.send(());
            }
        })?;
        let _ = quit.recv();
    }
    Ok(())
}
