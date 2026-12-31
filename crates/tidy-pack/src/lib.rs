//! Makes the release files of a desktop app from one `tidy.toml`:
//!
//! | File | For |
//! |---|---|
//! | `app-1.2.3-windows-x64-setup.exe` | Windows, the installer (`tidy-setup`) |
//! | `app-1.2.3-windows-x64.zip` | Windows, portable |
//! | `app-1.2.3-1-x86_64.pkg.tar.zst` | Arch Linux, CachyOS |
//! | `app_1.2.3_amd64.deb` | Debian, Ubuntu |
//! | `app-1.2.3-linux-x64.tar.gz` | other Linux |
//! | `app-1.2.3-macos-arm64.zip` | macOS, with `App.app` |
//!
//! `tidy-update` recognises all of these names. The `app.yml` workflow in this
//! repository runs this program for an app's releases.

mod config;
mod package;
mod release;
mod resources;
pub mod setup;

use std::fmt::Display;
use std::path::Path;

pub use config::{Config, Formerly, Linux, Macos, Value, Windows};
pub use package::pack;
pub use release::{bump, finish};
#[cfg(windows)]
pub use resources::{Resource, change as change_resources};

/// What went wrong, for the developer to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl Error {
    pub(crate) fn file(file: &Path, e: impl Display) -> Self {
        Self(format!("{}: {e}", file.display()))
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// With this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
