# tidy-kit

Theme and controls for [egui](https://github.com/emilk/egui) apps, for egui 0.38, and an updater for any app with GitHub releases.

- **`tidy-theme`**: colours (light and dark), sizes and fonts.
- **`tidy-ui`**: buttons, switches, segments, tabs, sliders, dropdowns, search fields, lists, icons, and the parts of a settings page (sidebar, heading, card, row, stage, beside, columns, dialog, footer, status bar).
- **`tidy-update`**: finds, checks and installs new versions from GitHub releases, on Windows, Linux and macOS. No user interface, no egui.
- **`tidy-update-ui`**: the page for it: update button, progress, release notes, stable or preview, and a list of all versions.

## The look

"Floating plates", dark and light. One rule runs through it:

- What is **sunk** (`Theme::groove`) holds a value or a choice: lists, tabs, fields, the tracks of sliders and switches. The chosen one is a raised plate in it.
- What is **raised** (`Theme::control`) is there to press.
- **Blue** marks what is chosen (`Theme::accent`) and the main action (`Theme::primary`).
- What **floats** lets the page show through: open lists, and the card of a `stage` over a picture. `Theme::see_through` says how much; 0 makes it solid.

## Use it

```toml
[dependencies]
eframe = "0.38.1"
tidy-ui = { git = "https://github.com/clawntl/tidy-kit" }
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

## Update your apps

```toml
tidy-update-ui = { git = "https://github.com/clawntl/tidy-kit" } # or tidy-update alone
```

```rust
let app = App::new("clawntl/can-bench", "can-bench", env!("CARGO_PKG_VERSION"));
let mut updates = Updates::new("CAN Bench", app); // when the app starts
updates.poll(ctx, &options);                      // once per frame
let asked = updates.page(ui, &mut options);       // in its page
```

If `page` returns `Asked::Restart`, close the window and call `updates.restart()` after `eframe::run_native`; if it returns `Asked::Close`, only close it.

How an update is installed depends on how the app was installed, which is found out by itself:

| Installed with | File in the release | What happens |
|---|---|---|
| Inno Setup (`unins000.exe` next to the program) | `*setup*.exe` | runs silently; the setup has to start the app again (`[Run]` without `skipifsilent`) |
| MSI (in the Program Files) | `*.msi` | `msiexec /i … /passive`; does not start the app again by itself |
| Arch, CachyOS | `*.pkg.tar.zst` | `pkexec pacman -U` |
| Debian, Ubuntu | `*.deb` | `pkexec apt-get install` |
| Fedora, openSUSE | `*.rpm` | `pkexec dnf install`, `zypper` or `rpm` |
| AppImage | `*.AppImage` | the file is replaced |
| macOS app | `*.zip` or `*.dmg` | the `.app` is replaced |
| none of these | `.zip`, `.tar.gz`, or the program itself | the program, and `App::files` next to it, are replaced |
| Flatpak, Snap, Nix, Homebrew, Scoop | | only the release's page is opened |

What releases need:

- A tag that is a version: `v1.2.0`. For a preview, mark the release as a pre-release on GitHub, or use a tag like `v1.3.0-beta.1` or `v1.3.0-nightly.20261222`. Releases with other tags are never offered, but can be chosen from the list.
- File names that say the system and the processor, such as `can-bench-0.3.9-windows-x64.zip`. The words of Rust's target names work as well.
- A public repository. GitHub's checksum of each file is compared; a `SHA256SUMS` file is used for files that have none.

## Restyle your apps

An app that leaves colours, fonts and sizes to this kit needs no changes when the kit gets a new look:

1. Change the kit and push it. Colours are in `crates/tidy-theme/src/lib.rs` (`Theme::DARK`, `Theme::LIGHT`), sizes in its `size` module, shapes in `crates/tidy-ui/src`.
2. In the app, run `cargo update -p tidy-ui -p tidy-theme` and build.

`Cargo.lock` keeps each app on the version it was built with until then. To try a change in an app before pushing it, add this to the app's `Cargo.toml` for the time being:

```toml
[patch."https://github.com/clawntl/tidy-kit"]
tidy-ui = { path = "../tidy-kit/crates/tidy-ui" }
tidy-theme = { path = "../tidy-kit/crates/tidy-theme" }
```

For one app with its own colours, use `theme::install_with`:

```rust
let dark = Theme { accent: Color32::from_rgb(0xE0, 0x7A, 0x2A), ..Theme::DARK };
tidy_ui::theme::install_with(ctx, Theme::LIGHT, dark);
```

## Credits and licence

The first version followed the interface of [SolidCraft](https://github.com/tangency-labs/solidcraft) (MIT OR Apache-2.0), and some sizes still come from it. The look and the code are this kit's own.

MIT (`LICENSE-MIT`). The font IBM Plex Sans in `crates/tidy-theme/fonts` is under the SIL Open Font License 1.1 (`OFL.txt` next to it).
