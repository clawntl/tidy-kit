//! `tidy.toml`: what an app is called and what belongs to it.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{Error, Result};

/// The file, in the folder of the app's repository. Paths are relative to it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// For people: `CAN Bench`.
    pub name: String,
    /// The program's file name without `.exe`, also the name of its packages:
    /// `can-bench`.
    pub program: String,
    /// One line about it.
    pub description: String,
    /// Who publishes it, as Windows shows it.
    pub publisher: String,
    /// Its web page.
    pub homepage: String,
    /// The licence's SPDX name: `AGPL-3.0-or-later`.
    pub license: String,
    /// The Cargo.toml with the program and its version.
    #[serde(default = "manifest")]
    pub manifest: PathBuf,
    /// Files and folders that go with the program.
    #[serde(default)]
    pub files: Vec<PathBuf>,
    /// The text of the licence.
    #[serde(default)]
    pub license_file: Option<PathBuf>,
    /// For Windows.
    pub windows: Option<Windows>,
    /// For Linux.
    pub linux: Option<Linux>,
    /// For macOS.
    pub macos: Option<Macos>,
    /// Where the file is.
    #[serde(skip)]
    pub folder: PathBuf,
}

/// For the installer.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Windows {
    /// Names the app in Windows' list of apps. Never change it: the installer
    /// finds the installed version by it.
    pub id: String,
    /// An `.ico` file.
    pub icon: PathBuf,
    /// The names that running programs of the app hold (`Start::running` of
    /// `tidy-app`). The installer waits for them to close.
    #[serde(default)]
    pub running: Vec<String>,
    /// The `AppId` of the Inno Setup installer that came before, if there was
    /// one: `{8D3C2B9E-...}`. Its installations are taken over.
    #[serde(default)]
    pub inno: Option<String>,
}

/// For the packages and the menu entry.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Linux {
    /// An `.svg` file.
    pub icon: PathBuf,
    /// Who looks after the packages: `Name <address>`.
    #[serde(default)]
    pub maintainer: Option<String>,
    /// For the menu: `["Development", "Electronics"]`.
    #[serde(default)]
    pub categories: Vec<String>,
    /// To find it by.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// udev rules that let users open the app's devices: `60-can-bench.rules`.
    #[serde(default)]
    pub rules: Option<PathBuf>,
    /// Arch packages it needs besides those of every egui app.
    #[serde(default)]
    pub arch_depends: Vec<String>,
    /// The same for Debian and Ubuntu.
    #[serde(default)]
    pub deb_depends: Vec<String>,
}

/// For the `.app` folder.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Macos {
    /// The bundle identifier: `io.github.can-bench`. Never change it.
    pub bundle: String,
    /// An `.icns` file.
    pub icon: PathBuf,
}

fn manifest() -> PathBuf {
    "Cargo.toml".into()
}

/// Whether a name can be part of a file name, a package name and a script.
fn plain(name: &str) -> bool {
    let first = name.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    first && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Config {
    /// Reads `tidy.toml` in this folder.
    pub fn read(folder: &Path) -> Result<Self> {
        let file = folder.join("tidy.toml");
        let text = std::fs::read_to_string(&file).map_err(|e| Error::file(&file, e))?;
        let mut config: Self = toml::from_str(&text).map_err(|e| Error::file(&file, e))?;
        config.folder = folder.into();
        let one_line = [&config.name, &config.description, &config.publisher, &config.homepage];
        if one_line.iter().any(|t| t.trim().is_empty() || t.contains(['\n', '\r', '"'])) {
            return Err(Error::file(&file, "name, description, publisher and homepage are one line each"));
        }
        if !plain(&config.program) {
            return Err(Error::file(&file, "program has only a-z, 0-9 and -"));
        }
        // It becomes a folder and a registry key.
        let bad = |t: &str| {
            t.trim() != t || t.ends_with('.') || t.contains(['\\', '/', ':', '*', '?', '<', '>', '|'])
        };
        if bad(&config.name) || config.windows.as_ref().is_some_and(|w| w.id.is_empty() || bad(&w.id)) {
            return Err(Error::file(&file, "name and id cannot have any of \\ / : * ? < > |"));
        }
        Ok(config)
    }

    /// A path from the file.
    pub fn path(&self, path: &Path) -> PathBuf {
        self.folder.join(path)
    }

    /// The version in Cargo.toml, also if it is the workspace's.
    pub fn version(&self) -> Result<semver::Version> {
        let file = self.versioned()?;
        let text = std::fs::read_to_string(&file).map_err(|e| Error::file(&file, e))?;
        let version = crate::release::version_in(&text).ok_or_else(|| Error::file(&file, "no version"))?;
        text[version].parse().map_err(|e| Error::file(&file, e))
    }

    /// The Cargo.toml that has the version: the package's or the workspace's.
    pub(crate) fn versioned(&self) -> Result<PathBuf> {
        let file = self.path(&self.manifest);
        let mut folder = file.parent();
        while let Some(at) = folder {
            let candidate = at.join("Cargo.toml");
            let text = std::fs::read_to_string(&candidate).unwrap_or_default();
            if crate::release::version_in(&text).is_some() {
                return Ok(candidate);
            }
            // Not above the repository.
            folder = if at == self.folder { None } else { at.parent() };
        }
        Err(Error::file(&file, "no version = \"...\" in it or above it"))
    }
}
