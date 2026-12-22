//! The page for one of the author's apps, as if an older version was running.
//! `cargo run --example updates [owner/name] [version]`. "Update now" would
//! replace this example itself, so it does not find a file for it.

use eframe::egui::{self, Ui};
use tidy_update_ui::{Options, Updates, update::App};

struct Example(Updates, Options);

impl eframe::App for Example {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.0.poll(ui.ctx(), &self.1);
        let asked = tidy_ui::page(ui, |ui| {
            tidy_ui::heading(ui, "Updates", "");
            self.0.page(ui, &mut self.1)
        });
        if asked.inner.is_some() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    let repo = args.next().unwrap_or("clawntl/can-bench".into());
    let version = args.next().unwrap_or("0.3.0".into());
    let app = App::new(&repo, "no-such-program", &version);
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "tidy-update example",
        options,
        Box::new(move |cc| {
            tidy_ui::theme::install(&cc.egui_ctx);
            Ok(Box::new(Example(Updates::new(&repo, app), Options::default())))
        }),
    )
}
