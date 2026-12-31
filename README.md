# tidy-kit

What the author's desktop apps share: their look, for [egui](https://github.com/emilk/egui) 0.38, how they start, keep their settings and update themselves, and how their releases and installers are made.

- **`tidy-theme`**: colours (light and dark), sizes and fonts.
- **`tidy-ui`**: buttons, switches, segments, tabs (normal, with an icon above each name, and compact, with the icon beside it), sliders, dropdowns, search fields, lists, icons, the parts of a settings page (sidebar, heading, card, row, stage, beside, columns, dialog, footer, status bar), and those of a quick panel (a strip for what it is about, tiles, sliders with a small button at each end).
- **`tidy-icons`**: the icons that all apps share, as drawings: files, media, arrows, sketching, solids, views ([all of them](#icons)). No egui, no user interface.
- **`tidy-update`**: finds, checks and installs new versions from GitHub releases, on Windows, Linux and macOS. No user interface, no egui.
- **`tidy-update-ui`**: tells the user about a new version, with a dialog, a button in the list of pages and a line in the tray panel, and has the page for it: update button, progress, release notes, stable or preview, and a list of all versions.
- **`tidy-app`**: starts an app: its window and icon, one window at a time, start with Windows, and `--screenshot page.png` for tests.
- **`tidy-tray`**: an icon next to the clock (Windows). A click opens a panel with the kit's controls instead of a menu; it needs no graphics card.
- **`tidy-store`**: the folders for settings, data and logs on each system, and a settings file that is saved safely. No user interface, no egui.
- **`tidy-setup`**: the Windows installer and uninstaller, in the kit's look.
- **`tidy-pack`**: makes an app's release files from one `tidy.toml`: installer, ZIP archive, packages for Arch and Debian, macOS app.

## The look

"Floating plates", dark and light. One rule runs through it:

- What is **sunk** (`Theme::groove`) holds a value or a choice: lists, tabs, fields, the tracks of sliders and switches. The chosen one is a raised plate in it.
- What is **raised** (`Theme::control`) is there to press.
- **Blue** marks what is chosen (`Theme::accent`) and the main action (`Theme::primary`).
- What **floats** lets the page show through: open lists, and the card of a `stage` over a picture. `Theme::see_through` says how much; 0 makes it solid.

## Icons

Every control that takes an icon takes a `Glyph` (simple, for the parts of an app) or a drawing from `tidy-icons` (for what an app does):

```rust
tidy_ui::icon_button(ui, Glyph::Download, "Update", Button::Primary);
tidy_ui::icon_button(ui, tidy_ui::icons::named("fillet").unwrap(), "Fillet", Button::Normal);
```

![All icons with their names](docs/icons-dark.png)

A new icon is added here, not in an app, so that every app has it: a drawing in `crates/tidy-icons/src/drawings.rs`, a glyph in `crates/tidy-ui/src/icon.rs`. Then draw the pictures again: `cargo run -p tidy-tray --example icons -- docs`.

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

## Start an app and keep its settings

```toml
tidy-app = { git = "https://github.com/clawntl/tidy-kit" }
tidy-store = { git = "https://github.com/clawntl/tidy-kit" }
```

```rust
let mut args: Vec<String> = std::env::args().skip(1).collect();
let shot = Shot::from_args(&mut args); // --screenshot <file.png> [--click <x>,<y>]... [--after <seconds>]
Start::new("TidyCAN", "tidycan")
    .size([1280.0, 800.0], [900.0, 560.0])
    .running("TidyCAN.Running") // the installer waits for it
    .one_window()                // Windows only
    .shot(shot)
    .run(|cc| Box::new(MyApp::new(cc)))
```

```rust
let path = Folders::new("TidyCAN").settings().map(|f| f.join("settings.json"));
let mut store = Store::<Settings>::open(path); // `value` is the default if there is no file
store.value.dark = true;
store.save_changes();                          // once per frame: writes only what changed
```

A settings file that cannot be read is kept as `settings.json.old` when the app writes a new one.

## An icon next to the clock

```toml
[target.'cfg(windows)'.dependencies]
tidy-tray = { git = "https://github.com/clawntl/tidy-kit" }
```

```rust
let tray = tidy_tray::Tray::start("My app", 340.0, move |ui, panel| {
    let tiles = [
        Tile { name: "Reverse", icon: Some(Glyph::Swap.into()), on, more: More::Beside, ..Tile::default() },
        Tile { name: "Crosshair", icon: Some(Glyph::Crosshair.into()), on: aim, ..Tile::default() },
    ];
    match tidy_ui::tiles(ui, "tiles", &tiles) {
        Some(Pressed::Tile(i)) => { /* switch it */ }
        Some(Pressed::More(i)) => { /* show its choices, with `tidy_ui::back` above them */ }
        None => {}
    }
    tidy_ui::slider_line(ui, Glyph::Speaker, Some("Mute"), None, |ui| {
        tidy_ui::amount(ui, "Volume", &mut volume, 0.0..=100.0, 1.0)
    });
    tidy_tray::footer(ui, |ui| {
        if tidy_ui::tool(ui, Glyph::Power, "Quit").clicked() {
            panel.close();
        }
    });
})?;
```

More than six tiles are on several pages, which go sideways. `tidy_ui::edit_tiles` shows the same tiles to be moved and removed. If the panel is for one of several things, such as devices, `tidy_ui::strip` above the tiles chooses it on one line. `cargo run -p tidy-tray --example tray` shows it, and with a folder after `--` it draws it into pictures there.

An app with a window starts without it with `Start::hidden`, and puts it away and brings it back with `tidy_app::hide` and `tidy_app::show`. `tidy_app::startup` has it start with Windows; the uninstaller takes that entry out.

## Release an app

1. Copy [`sample/tidy.toml`](sample/tidy.toml) into the app's repository and fill it in. It names the app, its icons and the files that go with it.
2. Add the workflow that is shown at the top of [`app.yml`](.github/workflows/app.yml). Every push then tests the app and makes all its files.
3. Write what is new under `## Unreleased` in `CHANGELOG.md`, for people who use the app: a short title and at most one short sentence for each change. The app's update dialog shows it like that.

   ```markdown
   ## Unreleased

   ### New
   - **Dark theme**: Follows the system, or choose it in the settings.

   ### Improved
   - **Faster start**: The window opens at once.

   ### Fixed
   - **Lost settings**: They stay when the computer loses power.
   ```

4. On GitHub: Actions, Build, "Run workflow", and choose which part of the version to raise. That publishes the release with these notes, a table of the files and `SHA256SUMS`.

| File | For |
|---|---|
| `app-1.2.3-windows-x64-setup.exe` | Windows, the installer |
| `app-1.2.3-windows-x64.zip` | Windows, portable |
| `app-1.2.3-1-x86_64.pkg.tar.zst` | Arch Linux, CachyOS |
| `app_1.2.3_amd64.deb` | Debian, Ubuntu |
| `app-1.2.3-linux-x64.tar.gz` | other Linux |
| `app-1.2.3-macos-arm64.zip`, `-macos-x64.zip` | macOS, only with `macos: true` in the workflow |

By hand, for the system you are on: `cargo run --release -p tidy-pack -- pack <target> <folder with the program> dist [tidy-setup.exe] --app <the app's folder>`.

### The Windows installer

It installs for the user without administrator rights, or for all users if they choose that. It adds the Start menu entry, a desktop shortcut if wanted, and the entry in Windows' list of apps. An update keeps all of that as it was, replaces all files or none, and deletes files that the new version does not have.

The uninstaller leaves nothing: it deletes the app's folder with everything in it, the shortcuts, the app's place in `PATH`, entries that start it with Windows, and what `tidy.toml` names: its settings (`folders`) and its registry keys (`registry`). If the app was installed for all users, that is so for each of them. Only if the folder had other files in it before the app was installed are those kept.

| Option | What it does |
|---|---|
| `--silent` | no window; the app is started afterwards |
| `--me`, `--everyone` | who it is for |
| `--folder=<folder>` | where to |
| `--desktop`, `--no-desktop` | with a shortcut on the desktop or without |
| `--replace`, `--replace-settings` | removes programs that cannot stay (`conflicts`), or those with their settings; without them such a program is an error |
| `--no-start` | does not start the app |
| `--log=<file>` | writes down what happened |

The exit code is 0 if it worked, 1 if not, 2 if the user said no, and 5 if the app did not close.

Some apps are more than a program in a folder. In `[windows]` of `tidy.toml`, explained in [config.rs](crates/tidy-pack/src/config.rs):

| Key | For |
|---|---|
| `all_users` | an app that is always for all users, which the first three below need |
| `system32`, `syswow64` | libraries that other programs look for in Windows' folders; a file of another program is never replaced |
| `register` | COM libraries, registered with `regsvr32` |
| `remover` | a program that removes the `conflicts`, if the user agrees; the window says so before anything happens |
| `conflicts` | programs that cannot be there at the same time |
| `values` | registry values that other programs look for |
| `quit` | programs without a window, called with `--quit` before their files are replaced |
| `cleanup` | programs called with `--remove` as the user before the app is removed |

The uninstaller takes all of that out again. A library that is in use is replaced at once, and the old one is deleted when Windows starts the next time.

An app that had an Inno Setup installer can change over: put its `AppId` into `tidy.toml` as `inno`. The new installer then updates that installation in its folder and takes the old entry out of Windows' list. It knows the options that the app's older versions call it with (`/VERYSILENT` and so on), so those can update themselves.

Not signed: Windows warns before it runs a downloaded installer, until the author has a certificate.

### Rename an app

Put its old name into `tidy.toml`, and leave `id` in `[windows]` as it is:

```toml
name = "TidyCAN"
program = "tidycan"

[formerly]
name = "CAN Bench"
program = "can-bench"
```

Then versions with the old name can update to the new one:

- **Windows installer**: takes over the installation in its folder, and the shortcuts and the entry in Windows' list get the new name. Name both in `running`, and both settings folders in `folders`.
- **Debian, Ubuntu**: the package replaces the old one. The old command still works.
- **Arch, CachyOS**: the same, but pacman asks first, and the updater of the old version cannot answer. It says that the package was not installed; users run `sudo pacman -U <file>` once. Say so in the release notes.
- **Archives**: have the program under its old name too, in `for-older-versions`, because the old updater looks for that. It keeps its file name.

In the app, `Folders::new("TidyCAN").formerly("CanBench")` moves the settings, and `startup::renamed` the entry that starts it with Windows. Rename the repository on GitHub as well, which sends the old address on to the new one; never make a new repository with the old name.

## Update your apps

```toml
tidy-update-ui = { git = "https://github.com/clawntl/tidy-kit" } # or tidy-update alone
```

```rust
let app = App::new("clawntl/TidyCAN", "tidycan", env!("CARGO_PKG_VERSION"));
let mut updates = Updates::new("TidyCAN", app); // when the app starts
updates.poll(ctx, &options);                      // once per frame
updates.reminder(ui, &options);                   // in the list of pages: "Update to 1.3.0"
let asked = updates.page(ui, &mut options);       // in its page
let asked = updates.prompt(ui, &options);         // on every page, last: asks once for each version
```

`poll` looks for updates when the app starts, every six hours, and when its window comes to the front again, unless the user switches that off. `reminds` says whether `reminder` needs room.

In the panel of an icon next to the clock, `tidy_update_ui::notice(ui, version)` is a line with an Update button; the app then opens its window. If the window is in the same program, `updates.newer(&options)` is the version. If not, the program with the icon looks by itself:

```rust
let wanted = Wanted { automatic: true, preview: false };
let watch = Watch::start(app, wanted, move |release| { /* note its `name()` for the panel */ });
tray.notify("TidyCAN 1.3.0 is available", "Click here to update."); // once for each version
```

If `page` or `prompt` returns `Asked::Restart`, close the window and call `updates.restart()` after `eframe::run_native`; if it returns `Asked::Close`, only close it.

How an update is installed depends on how the app was installed, which is found out by itself:

| Installed with | File in the release | What happens |
|---|---|---|
| `tidy-setup` (`uninstall.exe` next to the program) | `*setup*.exe` | runs silently, and starts the app again |
| Inno Setup (`unins000.exe` next to the program) | `*setup*.exe` | the same; the setup needs a `[Run]` entry without `skipifsilent` |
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
- File names that say the system and the processor, such as `tidycan-0.3.9-windows-x64.zip`. The words of Rust's target names work as well.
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

GPL-3.0 (`LICENSE`): an app that uses these crates has to be under the GPL-3.0 or a licence that goes with it, such as the AGPL-3.0. The font IBM Plex Sans in `crates/tidy-theme/fonts` is under the SIL Open Font License 1.1 (`OFL.txt` next to it).
