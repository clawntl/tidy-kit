//! The installer and uninstaller of the author's apps. `tidy-pack` makes a
//! copy of this program with an app in its resources; that copy without the
//! app's files is the uninstaller.
//!
//! - `--silent`: no window. The app is started afterwards.
//! - `--me`, `--everyone`: who it is for. Without them, as before, or for the
//!   user alone.
//! - `--folder=<folder>`: where to.
//! - `--desktop`, `--no-desktop`: with a shortcut on the desktop or without.
//! - `--replace`: removes programs that cannot stay (`conflicts` in
//!   `tidy.toml`), `--replace-settings` with their settings. Without them such a
//!   program is an error.
//! - `--no-start`: does not start the app.
//! - `--log=<file>`: writes down what happened.
//! - `/VERYSILENT`, `/CURRENTUSER`, `/ALLUSERS`, `/LOG=<file>` and the others
//!   that the updater of an app with an Inno Setup installer uses: the same.
//!
//! The exit code is 0 if it worked, 1 if not, 2 if the user said no, and 5 if
//! the app did not close. An unknown option is an error, and nothing happens.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod install;
#[cfg(windows)]
mod traces;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod work;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows::safe_libraries();
    work::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("tidy-setup is the installer for Windows");
}
