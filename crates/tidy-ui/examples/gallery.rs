//! Every control on one page. `cargo run --example gallery`

use eframe::egui::{self, Ui};
use tidy_ui::{Button, Choice, Glyph, More, Pressed, Row, Status, Tile};

struct Gallery {
    page: usize,
    dark: bool,
    on: bool,
    speed: f32,
    view: u8,
    text: String,
    search: String,
    unit: &'static str,
    asking: bool,
    reverse: bool,
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let theme = if self.dark { egui::Theme::Dark } else { egui::Theme::Light };
        ui.ctx().set_theme(theme);
        tidy_ui::status_bar(
            ui,
            |ui| {
                tidy_ui::status(ui, Status::Good, "Device connected");
                tidy_ui::status(ui, Status::Idle, "Nothing running");
            },
            |ui| {
                tidy_ui::status(ui, Status::Plain, "All changes saved");
            },
        );
        tidy_ui::sidebar(ui, |ui| {
            tidy_ui::groove(ui, |ui| {
                let pages = [("Controls", Glyph::Sliders), ("Stage", Glyph::Cube), ("About", Glyph::Window)];
                for (i, (name, glyph)) in pages.into_iter().enumerate() {
                    let row =
                        Row { name, icon: Some(glyph.into()), selected: self.page == i, ..Row::default() };
                    if tidy_ui::list_row(ui, row).clicked() {
                        self.page = i;
                    }
                }
            });
        });
        tidy_ui::page(ui, |ui| {
            tidy_ui::heading_with(ui, "Controls", "Everything in tidy-ui", |ui| {
                tidy_ui::button(ui, "Reset", Button::Normal)
            });
            if self.page == 1 {
                let dots = |ui: &mut Ui, free: egui::Rect| {
                    let t = tidy_ui::Theme::of(ui.ctx());
                    for i in 0..60 {
                        let at = free.min + egui::vec2((i * 71 % 640) as f32, (i * 113 % 560) as f32);
                        ui.painter().circle_filled(at, 18.0, if i % 3 == 0 { t.accent } else { t.control });
                    }
                };
                if self.on {
                    tidy_ui::beside(ui, 320.0, dots, |ui| {
                        tidy_ui::title(ui, "Card beside");
                        tidy_ui::switch(ui, "Beside", &mut self.on);
                    });
                    return;
                }
                tidy_ui::stage(ui, 600.0, dots, |ui| {
                    tidy_ui::title(ui, "Floating card");
                    tidy_ui::field(ui, "Name", |ui| {
                        tidy_ui::text_field(ui, &mut self.text, "Name", ui.available_width())
                    });
                });
                return;
            }
            let pages =
                [(0, Glyph::Picture, "Picture"), (1, Glyph::Drop, "Colour"), (2, Glyph::Gear, "Device")];
            tidy_ui::icon_tabs(ui, &mut self.view, &pages);
            let presses =
                [(0, Glyph::Short, "Short"), (1, Glyph::Long, "Long"), (2, Glyph::Double, "Double")];
            tidy_ui::compact_tabs(ui, &mut self.view, &presses);
            tidy_ui::card(ui, Some("Settings"), |ui| {
                tidy_ui::row(ui, "Dark theme", "", |ui| tidy_ui::switch(ui, "Dark theme", &mut self.dark));
                tidy_ui::rule(ui);
                tidy_ui::row(ui, "Switch", "With a hint under its name", |ui| {
                    tidy_ui::switch(ui, "Switch", &mut self.on)
                });
                tidy_ui::rule(ui);
                tidy_ui::row(ui, "Slider", "", |ui| {
                    tidy_ui::slider(ui, "Slider", &mut self.speed, 0.1..=5.0)
                });
                tidy_ui::picture_row(
                    ui,
                    |_, _| (),
                    "Level",
                    |ui| {
                        tidy_ui::icon_toggle(ui, Glyph::Swap, "Reverse", &mut self.reverse);
                        tidy_ui::level(ui, "Level", &mut self.speed, Some(&mut self.on), 0.1..=5.0);
                    },
                );
                tidy_ui::rule(ui);
                let views = [(0, "Part"), (1, "Assembly"), (2, "Drawing")];
                tidy_ui::row(ui, "Segments", "", |ui| tidy_ui::segments(ui, &mut self.view, &views));
                tidy_ui::rule(ui);
                let units = [("mm", "Millimetres"), ("in", "Inches")].map(|(value, name)| Choice {
                    icon: Some(Glyph::Cube.into()),
                    enabled: value == "mm",
                    ..Choice::new(value, name)
                });
                tidy_ui::row(ui, "Dropdown", "", |ui| {
                    tidy_ui::dropdown(ui, "Unit", &mut self.unit, &units, tidy_ui::size::FIELD)
                });
                tidy_ui::rule(ui);
                tidy_ui::row(ui, "Text", "", |ui| {
                    tidy_ui::text_field(ui, &mut self.text, "Name", tidy_ui::size::FIELD)
                });
                tidy_ui::rule(ui);
                tidy_ui::row(ui, "Search", "", |ui| {
                    tidy_ui::search(ui, &mut self.search, "Search", tidy_ui::size::FIELD)
                });
            });
            tidy_ui::card(ui, Some("List"), |ui| {
                for (i, (name, detail)) in
                    [("Menu", "Radial menu"), ("Fit", "Zoom to fit")].into_iter().enumerate()
                {
                    let row = Row { name, detail, selected: i == 0, changed: i == 1, ..Row::default() };
                    tidy_ui::list_row(ui, row);
                }
            });
            tidy_ui::card(ui, Some("Quick panel"), |ui| {
                ui.add_space(6.0);
                let tile = |name, icon: Glyph, on, more| Tile {
                    name,
                    icon: Some(icon.into()),
                    on,
                    more,
                    ..Tile::default()
                };
                let tiles = [
                    tile("Tile 1", Glyph::Eye, self.on, More::Beside),
                    tile("Tile 2", Glyph::Crosshair, self.reverse, More::None),
                    tile("Tile 3", Glyph::Picture, false, More::Whole),
                ];
                match tidy_ui::tiles(ui, "tiles", &tiles) {
                    Some(Pressed::Tile(0)) => self.on = !self.on,
                    Some(Pressed::Tile(_)) => self.reverse = !self.reverse,
                    _ => {}
                }
                tidy_ui::slider_line(ui, Glyph::Speaker, Some("Mute"), Some("Devices"), |ui| {
                    tidy_ui::amount(ui, "Volume", &mut self.speed, 0.1..=5.0, 0.1)
                });
            });
            ui.horizontal(|ui| {
                tidy_ui::button(ui, "Primary", Button::Primary);
                tidy_ui::button(ui, "Normal", Button::Normal);
                tidy_ui::button(ui, "Quiet", Button::Quiet);
                tidy_ui::button_enabled(ui, false, "Off", Button::Normal);
                tidy_ui::badge(ui, "Changed");
                if tidy_ui::icon_button(ui, Glyph::Plus, "Dialog", Button::Normal).clicked() {
                    self.asking = true;
                }
            });
            tidy_ui::progress(ui, "Progress", self.speed / 5.0);
            let done = tidy_ui::dialog(ui, "Add something", 360.0, &mut self.asking, |ui| {
                tidy_ui::note(ui, "It waits for an answer.");
                tidy_ui::button(ui, "Add", Button::Primary).clicked()
            });
            if done == Some(true) {
                self.asking = false;
            }
        });
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "tidy-ui gallery",
        eframe::NativeOptions::default(),
        Box::new(|cc| {
            tidy_ui::theme::install(&cc.egui_ctx);
            Ok(Box::new(Gallery {
                page: 0,
                dark: true,
                on: true,
                speed: 1.0,
                view: 0,
                text: String::new(),
                search: String::new(),
                unit: "mm",
                asking: false,
                reverse: false,
            }))
        }),
    )
}
