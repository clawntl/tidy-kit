# CLAUDE.md: working on tidy-kit

The kit behind the author's desktop apps: how they look, start, keep their settings, update themselves, and are released. Apps take it from git, so **what is pushed to `main` is what they get** with their next `cargo update`.

| Crate | What it is | Depends on |
|---|---|---|
| `tidy-theme` | colours (light, dark), sizes, fonts | egui |
| `tidy-icons` | the icons that all apps share, as drawings | nothing |
| `tidy-ui` | controls and the parts of a settings page | egui, `tidy-theme`, `tidy-icons` |
| `tidy-update` | updates an app from its GitHub releases (Windows, Linux, macOS) | no UI, works in any app |
| `tidy-update-ui` | the page, the dialog and the button for that, release notes, and a line for the tray panel (`notice`) | `tidy-ui`, `tidy-update` |
| `tidy-app` | starts an app: window, icon, one at a time, without its window, with Windows (`startup.rs`), `--screenshot` | eframe |
| `tidy-tray` | an icon next to the clock (Windows only) and its panel, with a painter of its own for egui (`paint.rs`) | egui, `tidy-theme` |
| `tidy-store` | folders for settings and data, and the settings file | no UI, Rust 1.85, works in any app |
| `tidy-pack` | makes release files from `tidy.toml`; `tidy-pack` program for `app.yml` | no UI |
| `tidy-setup` | the Windows installer; `tidy-pack` puts an app into it | all of the above but the updater |

`sample` is the smallest app with a `tidy.toml`, for testing releases. It is not in the workspace, as no app is. A crate for USB and HID devices (listing, plugging in, permissions on Linux) is planned as `tidy-usb`.

Apps that use it: Tidy3DMouse (`bins/ui`; `bins/rmservice` for `tidy-store` and the tray panel), TidyPeripherals (window and tray panel), TidyCAN and TidyLogic. They were called RustMouse, OpenPeriph, CAN Bench and Open Logic before (`formerly` in their `tidy.toml`); they need egui 0.38 for the UI crates, but not for `tidy-update`.

## Mockups first

The owner's rule (2026-12-31), for the kit and for every app that uses it: **before you create or change a user interface, make mockups and let the owner choose.** Build it only after that.

- Show several options that really differ, not one idea in four colours, with letters or numbers to choose by, and say which one you recommend. If none is right, ask what is off and make others.
- Draw them with the kit's real controls and realistic texts, in both themes: a scratch example that calls `tidy_tray::picture` gives a picture without a window. Do not commit it.
- Show the pictures to the owner, not only a description.
- No need for it if the owner has said exactly what they want, or to repair something so that it looks as it was meant to. Show a picture of the result then, too.

Each app's own `CLAUDE.md` has this rule as well, because work on an app does not read this file. Add it to a new app.

## The look: "floating plates"

Keep to these rules; the owner chose them:

- **Sunk** (`Theme::groove`) holds a value or a choice: lists, tabs, fields, tracks. The chosen one is a raised plate in it. Lists are one groove without a box around each line. Icons are shared: look in `docs/icons-dark.png` before you draw one, add new ones to `tidy-icons` (or `Glyph`) and not to an app, draw them ourselves, never change a name, and draw the pictures in `docs` again. There are two kinds of tabs with icons: normal (`icon_tabs`), above the names, to divide a page, and compact (`compact_tabs`), beside the names in one line, for a choice in a card or where there is little room. Values of a setting, such as Off 1 2 3, need no icons (`segments`). Never two such grooves side by side: it is not clear which one belongs to what. The second one goes into the card it is about, for example as a dropdown.
- **Raised** (`Theme::control`) is there to press. A button or a field never has the colour of what is behind it.
- **Blue** is for what is chosen (`accent`) and for the one main action (`primary`). Nothing else, apart from release notes (below).
- **What floats** (open lists, dialogs, the card of a `stage`) lets the page show through (`see_through`). The window itself is solid.
- A picture with settings goes at the left and its options in one column at the right (`beside`), so that nothing covers the picture. The middle of the card is next to the middle of the picture.
- Many settings of the same kind are one calm line each (`picture_row` with `level`): no box around each value, and rare choices as an `icon_toggle`.
- The panel of an icon next to the clock is laid out like the quick settings of Windows 11 (`quick.rs`): `tiles` in rows of three with their names below (a row that is not full is in the middle; pages go sideways; `edit_tiles` arranges them, opened with `Glyph::Pen` in the footer), then `slider_line`s, then the `footer` of `tidy-tray` with how things are at the left and Settings and Quit at the right. A tile that is on is filled with `primary`. What the panel is about, if there are several, is chosen on one line above (`strip`), not with tiles. The choices of a tile are a page of their own in the panel (`back`), never something that opens over it.
- What is connected or running goes into the `status_bar` along the bottom of the window. Green (`good`) is only for its dots, and in release notes.
- Handles of sliders and switches are round. The dark theme is dark grey, not black.
- Movement is short and quiet (`motion.rs`, 0.16 s at most) and never has to be waited for: new content fades in (`appear`), a card glides to its new height, highlights fade. What did not change stays still. All of it stops when `animation_time` is zero, which `tidy-app` sets when animations are off in Windows, and for `--screenshot`.
- Release notes (`notes.rs` of `tidy-update-ui`) are like a document, which the owner chose from many: the version large with its date, then the groups New (`good`), Improved (`accent`) and Fixed (`warning`), and in them a bold title for each change with one short sentence below it. No boxes, no tables, much room. On the page they are in one card with the state and the update button, above the options. Write the `CHANGELOG.md` of every app that way (README, "Release an app").
- Texts are short, plain and professional: "Other applications", "System"; not "Everything else", "Like Windows".

## Rules for the code

- Colours, fonts and sizes are only in `tidy-theme`. A control takes them from `Theme::of(ctx)`, and works in both themes. Text keeps a contrast of 4.5:1 (tests in `tidy-theme` check it).
- Apps restyle by updating the kit alone. So do not break the functions they call: add a new function or a field with a default (`..Row::default()`) instead of changing one. If it has to break, change Tidy3DMouse in the same go.
- Every control has a name for screen readers (`widget_info`), works with the keyboard, and shows the focus ring. Tests find controls by that name.
- `unsafe` is forbidden, except in the one Windows module of `tidy-app`, `tidy-tray` and `tidy-setup` (`windows.rs`) and `tidy-pack` (`resources.rs`). They offer safe functions, and every block says why it is sound. Everything public has a doc comment.
- No icon fonts: icons are `Glyph`s drawn in `icon.rs`, 16 × 16, in the colour of the text.
- `wndproc` of `tidy-tray` only notes down what happened, because Windows also calls it in the middle of other calls; the loop does the work. Screen readers cannot read its panel yet.
- egui is one version for the whole workspace (0.38 now). Raising it means that every app has to follow.

## The updater

- Nothing is installed without a matching SHA-256. Keep it that way.
- Nothing is installed without a click. An app looks for updates when it starts and every six hours (`tidy_update::EVERY`) while it is open, if the user leaves that on; a program without a window does it with a `Watch`, which only tells.
- An update is announced once for each version: with a dialog when the window learns of it, and at most one silent notification of Windows from the icon next to the clock (`Tray::notify`). After "Later", only the button in the list of pages and the line in the tray panel stay.
- File names of releases are recognised by their words (system, processor, extension), see `asset` in `install.rs`. When an app names its files in a new way, add them to the lists in `tests.rs` first.
- Tests use a server of their own on 127.0.0.1: never a real release, and never an installer.
- Linux code runs only in CI, unless you are on such a computer. No app is released for macOS, and `macos.yml` runs only by hand, because GitHub's Macs are often not to be had. Look at the CI result before you tell anyone it works. Package installation (`pkexec`) and real installers are not covered by tests at all.

## The installer and the releases

- The updater of every published app calls the installer with its options (`--silent`, `--me`, `--everyone`, `--log=`), and those versions stay in use. Never change what an option or an exit code means (`main.rs` of `tidy-setup`).
- `id` in `tidy.toml`, the name `uninstall.exe` and the format of `setup.json` are how the installer and the updater find an app. Keep them.
- The installer removes another program (`conflicts`, `remover`) only after its window has said so, or with `--replace`. That program's settings stay unless the user chooses otherwise.
- The installer replaces all files or none. An update never touches the user's settings.
- The uninstaller leaves nothing of the app (the owner's wish): its folder, settings, shortcuts, `PATH`, start entries, registry keys. It must never delete anything else: `config.rs` of `tidy-pack` refuses folders and keys that others share, and a folder that had other files in it before is kept with them. Whatever the installer adds to Windows, `traces.rs` has to take out again, and `test-setup.ps1` has to check it.
- Do not install anything on the owner's computer to test it. Tests of `install.rs` use a temporary folder and leave the registry alone; `sample/test-setup.ps1` does the real thing in CI only. Tests of the window never press Install or Remove. To see the window, make the sample's installer and run it with `--screenshot`.
- What is not tested: installing for all users from a normal account (the question for the administrator's permission), and the publishing job of `app.yml`, until an app uses it.
- `app.yml` runs in other repositories with the right to write to them. Give it inputs through `env`, never inside a script.
- File names of releases have to be ones that `tidy-update` recognises.

## Before a commit

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

After a change that can be seen, look at it in both themes: `cargo run --example gallery`, `cargo run --example updates`, `cargo run -p tidy-tray --example tray`, or an app's `--screenshot` option, which draws its window into a file. Then update the README if a control is new.

To try a change in an app before pushing, use the `[patch]` in the README, and take it out again before you commit the app.
