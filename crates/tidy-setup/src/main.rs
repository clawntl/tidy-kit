//! The installer and uninstaller of the author's apps. `tidy-pack` makes a
//! copy of this program with an app in its resources; that copy without the
//! app's files is the uninstaller.
//!
//! Its options are those of Inno Setup, which the apps used before, so that
//! their older versions can update to it:
//!
//! - `/VERYSILENT` (or `/SILENT`): no window. The app is started afterwards.
//! - `/CURRENTUSER`, `/ALLUSERS`: who it is for. Without them, as before, or
//!   for the user alone.
//! - `/DIR=<folder>`: where to.
//! - `/LOG=<file>`: writes down what happened.
//! - `/NOSTART`: does not start the app.
//!
//! The exit code is 0 if it worked, 1 if not, 2 if the user said no, and 5 if
//! the app did not close.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod install;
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
