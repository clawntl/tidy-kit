# CLAUDE.md: working on tidy-kit

The kit behind the author's desktop apps: how they look, and how they update themselves. Apps take it from git, so **what is pushed to `main` is what they get** with their next `cargo update`.

| Crate | What it is | Depends on |
|---|---|---|
| `tidy-theme` | colours (light, dark), sizes, fonts | egui |
| `tidy-ui` | controls and the parts of a settings page | egui, `tidy-theme` |
| `tidy-update` | updates an app from its GitHub releases (Windows, Linux, macOS) | no UI, works in any app |
| `tidy-update-ui` | the page for that | `tidy-ui`, `tidy-update` |

Apps that use it: RustMouse (`bins/ui`). CAN Bench, OpenPeriph and Open Logic are to follow; they need egui 0.38 for the UI crates, but not for `tidy-update`.

## The look: "floating plates"

Keep to these rules; the owner chose them:

- **Sunk** (`Theme::groove`) holds a value or a choice: lists, tabs, fields, tracks. The chosen one is a raised plate in it. Lists are one groove without a box around each line.
- **Raised** (`Theme::control`) is there to press. A button or a field never has the colour of what is behind it.
- **Blue** is for what is chosen (`accent`) and for the one main action (`primary`). Nothing else.
- **What floats** (open lists, dialogs, the card of a `stage`) lets the page show through (`see_through`). The window itself is solid.
- A picture with settings goes at the left and its options in one column at the right (`beside`), so that nothing covers the picture. The middle of the card is next to the middle of the picture.
- Many settings of the same kind are one calm line each (`picture_row` with `level`): no box around each value, and rare choices as an `icon_toggle`.
- What is connected or running goes into the `status_bar` along the bottom of the window. Green (`good`) is only for its dots.
- Handles of sliders and switches are round. The dark theme is dark grey, not black.
- Texts are short, plain and professional: "Other applications", "System"; not "Everything else", "Like Windows".

## Rules for the code

- Colours, fonts and sizes are only in `tidy-theme`. A control takes them from `Theme::of(ctx)`, and works in both themes. Text keeps a contrast of 4.5:1 (tests in `tidy-theme` check it).
- Apps restyle by updating the kit alone. So do not break the functions they call: add a new function or a field with a default (`..Row::default()`) instead of changing one. If it has to break, change RustMouse in the same go.
- Every control has a name for screen readers (`widget_info`), works with the keyboard, and shows the focus ring. Tests find controls by that name.
- `unsafe` is forbidden, and everything public has a doc comment.
- No icon fonts: icons are `Glyph`s drawn in `icon.rs`, 16 × 16, in the colour of the text.
- egui is one version for the whole workspace (0.38 now). Raising it means that every app has to follow.

## The updater

- Nothing is installed without a matching SHA-256. Keep it that way.
- Nothing runs in the background, and nothing is installed without a click.
- File names of releases are recognised by their words (system, processor, extension), see `asset` in `install.rs`. When an app names its files in a new way, add them to the lists in `tests.rs` first.
- Tests use a server of their own on 127.0.0.1: never a real release, and never an installer.
- Linux and macOS code runs only in CI, unless you are on such a computer. Look at the CI result before you tell anyone it works. Package installation (`pkexec`) and real installers are not covered by tests at all.

## Before a commit

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

After a change that can be seen, look at it in both themes: `cargo run --example gallery`, `cargo run --example updates`, or RustMouse's `--picture` option, which draws a page into a file. Then update the README if a control is new.

To try a change in an app before pushing, use the `[patch]` in the README, and take it out again before you commit the app.
