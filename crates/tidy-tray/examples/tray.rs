//! Shows an icon next to the clock until Quit is chosen in its panel.

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use tidy_ui::{Glyph, Row, Status};

    let (tell, quit) = std::sync::mpsc::channel();
    let (mut on, mut speed) = (true, 1.0);
    let _tray = tidy_tray::Tray::start("tidy-tray", 280.0, move |ui, panel| {
        if panel.opened() {
            println!("opened");
        }
        tidy_ui::title(ui, "tidy-tray");
        tidy_ui::status(ui, Status::Good, "It works");
        tidy_ui::card(ui, None, |ui| {
            tidy_ui::row(ui, "A switch", "", |ui| tidy_ui::switch(ui, "A switch", &mut on));
            tidy_ui::level(ui, "A slider", &mut speed, None, 0.1..=10.0);
        });
        let row = Row { name: "Quit", icon: Some(Glyph::Power.into()), ..Row::default() };
        if tidy_ui::list_row(ui, row).clicked() {
            panel.close();
            let _ = tell.send(());
        }
    })?;
    let _ = quit.recv();
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
