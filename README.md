# tidy-ui

Theme and controls for [egui](https://github.com/emilk/egui) apps, for egui 0.38.

- **`tidy-theme`**: colours (light and dark), sizes and fonts.
- **`tidy-ui`**: buttons, switches, segments, tabs, sliders, dropdowns, search fields, lists, and the parts of a settings page (sidebar, heading, card, row, columns, footer).

## Use it

```toml
[dependencies]
eframe = "0.38.1"
tidy-ui = { git = "https://github.com/clawntl/tidy-ui" }
```

```rust
// Once, when the app starts:
tidy_ui::theme::install(&cc.egui_ctx);

// In a page:
tidy_ui::card(ui, Some("Speed"), |ui| {
    tidy_ui::row(ui, "Reverse", "Push to pull", |ui| tidy_ui::switch(ui, "Reverse", &mut on));
});
```

`cargo run --example gallery` shows every control.

## Restyle your apps

An app that leaves colours, fonts and sizes to this kit needs no changes when the kit gets a new look:

1. Change the kit and push it. Colours are in `crates/tidy-theme/src/lib.rs` (`Theme::DARK`, `Theme::LIGHT`), sizes in its `size` module, shapes in `crates/tidy-ui/src`.
2. In the app, run `cargo update -p tidy-ui -p tidy-theme` and build.

`Cargo.lock` keeps each app on the version it was built with until then. To try a change in an app before pushing it, add this to the app's `Cargo.toml` for the time being:

```toml
[patch."https://github.com/clawntl/tidy-ui"]
tidy-ui = { path = "../tidy-ui/crates/tidy-ui" }
tidy-theme = { path = "../tidy-ui/crates/tidy-theme" }
```

For one app with its own colours, use `theme::install_with`:

```rust
let dark = Theme { accent: Color32::from_rgb(0xE0, 0x7A, 0x2A), ..Theme::DARK };
tidy_ui::theme::install_with(ctx, Theme::LIGHT, dark);
```

## Credits and licence

The look, and the colour and size values, follow the interface of [SolidCraft](https://github.com/tangency-labs/solidcraft) (MIT OR Apache-2.0). The code is written for this kit; none of SolidCraft's name, logo or icons are used.

MIT (`LICENSE-MIT`). The font IBM Plex Sans in `crates/tidy-theme/fonts` is under the SIL Open Font License 1.1 (`OFL.txt` next to it).
