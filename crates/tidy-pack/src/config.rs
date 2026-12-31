//! `tidy.toml`: what an app is called and what belongs to it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// The file, in the folder of the app's repository. Paths are relative to it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// For people: `TidyCAN`.
    pub name: String,
    /// The program's file name without `.exe`, also the name of its packages:
    /// `tidycan`.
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
    /// What the app was called before, if it was renamed.
    #[serde(default)]
    pub formerly: Option<Formerly>,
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

/// An app's name before it was renamed. Versions with that name update to the
/// new one: the installer takes their installation over, the Linux packages
/// replace theirs, and the archives have the program under its old name as
/// well, because that is the one their updater looks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formerly {
    /// For people: `CAN Bench`. Its shortcuts have it.
    pub name: String,
    /// The program's file name without `.exe`: `can-bench`.
    pub program: String,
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
    /// Whether the app's folder goes into `PATH`, so that the program can be
    /// called from a command line. The uninstaller takes it out again.
    #[serde(default)]
    pub path: bool,
    /// The names of the app's own folders in `%APPDATA%` and `%LOCALAPPDATA%`:
    /// what it calls `Folders::new` of `tidy-store` with. The uninstaller
    /// deletes them with everything in them.
    #[serde(default)]
    pub folders: Vec<String>,
    /// Registry keys that the app makes, such as `Software\\Can Bench`, in
    /// `HKEY_CURRENT_USER` or `HKEY_LOCAL_MACHINE`. The uninstaller deletes
    /// them with everything in them.
    #[serde(default)]
    pub registry: Vec<String>,
    /// The `AppId` of the Inno Setup installer that came before, if there was
    /// one: `{8D3C2B9E-...}`. Its installations are taken over.
    #[serde(default)]
    pub inno: Option<String>,
    /// The app is for all users of the computer: there is no choice. The three
    /// lists after the next one need it.
    #[serde(default)]
    pub all_users: bool,
    /// Programs that cannot be there at the same time, by the start of their
    /// names in Windows' list of apps, the main one first: the installer names
    /// that. It asks the user to remove them first.
    #[serde(default)]
    pub conflicts: Vec<String>,
    /// A program of the package that removes the `conflicts`, if the user
    /// agrees. It is called with `--remove`, and with `--settings` too if the
    /// user's settings of those programs are to go. It shows nothing, and ends
    /// with 0 if it worked, or with 3 if that needs a restart to be complete.
    #[serde(default)]
    pub remover: Option<String>,
    /// Files of the package that Windows' `System32` gets a copy of, for other
    /// programs: `x64/some.dll`. The installer never replaces a file that it
    /// has not put there itself.
    #[serde(default)]
    pub system32: Vec<String>,
    /// The same for `SysWOW64`, where 32-bit programs look.
    #[serde(default)]
    pub syswow64: Vec<String>,
    /// COM libraries of the package that `regsvr32` registers, 64-bit or
    /// 32-bit.
    #[serde(default)]
    pub register: Vec<String>,
    /// Registry values that other programs look for.
    #[serde(default)]
    pub values: Vec<Value>,
    /// Programs of the package that may run without a window. Before their
    /// files are replaced or deleted they are called with `--quit`, and have
    /// to end those that run.
    #[serde(default)]
    pub quit: Vec<String>,
    /// Programs of the package that take out what the app has added for a
    /// user, when the app is removed. They are called with `--remove` as that
    /// user, before any file goes, and may ask.
    #[serde(default)]
    pub cleanup: Vec<String>,
}

/// A text in the registry, in `HKEY_LOCAL_MACHINE` if the app is for all users,
/// or in `HKEY_CURRENT_USER`. The uninstaller takes it out unless somebody has
/// changed it, and the keys above it if they are empty then.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Value {
    /// `Software\\Vendor\\Product`. That of 32-bit programs is
    /// `Software\\WOW6432Node\\...`.
    pub key: String,
    /// Empty for the key's own value.
    #[serde(default)]
    pub name: String,
    /// `{folder}` in it becomes the app's folder.
    pub text: String,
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
    /// udev rules that let users open the app's devices: `60-tidycan.rules`.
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
    /// The bundle identifier: `io.github.tidycan`. Never change it.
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

/// Whether the uninstaller may delete this folder of `%APPDATA%`: it is the
/// app's, not one that others use too.
fn own_folder(name: &str) -> bool {
    const SHARED: [&str; 5] = ["microsoft", "packages", "programs", "temp", "tidy-setup"];
    let mut parts = name.split(['/', '\\']);
    let named = |p: &str| {
        !p.is_empty()
            && p.trim() == p
            && !p.ends_with('.')
            && !p.contains([':', '*', '?', '<', '>', '|', '"', '%'])
    };
    let first = parts.next().unwrap_or_default();
    named(first) && !SHARED.contains(&first.to_ascii_lowercase().as_str()) && parts.all(named)
}

/// The same for a registry key.
fn own_key(name: &str) -> bool {
    let parts: Vec<String> = name.split('\\').map(str::to_ascii_lowercase).collect();
    let shared = ["microsoft", "policies", "wow6432node", "registeredapplications", "clients"];
    match parts.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["software", "classes", class] => {
            class.len() > 1 && !["*", "clsid", "interface", "typelib"].contains(&class)
        }
        ["software", "classes", "clsid" | "interface" | "typelib", id] => id.starts_with('{'),
        ["software", "classes", ..] => false,
        ["software", vendor, ref rest @ ..] => {
            !vendor.is_empty() && !shared.contains(&vendor) && rest.iter().all(|p| !p.is_empty())
        }
        _ => false,
    }
}

/// Whether an app may put values into this key: not into Windows' own.
fn open_key(name: &str) -> bool {
    let parts: Vec<String> = name.split('\\').map(str::to_ascii_lowercase).collect();
    let below = match parts.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["software", "wow6432node", ref rest @ ..] | ["software", ref rest @ ..] => rest.to_vec(),
        _ => return false,
    };
    below.len() > 1
        && !["microsoft", "policies", "wow6432node"].contains(&below[0])
        && parts.iter().all(|p| !p.is_empty() && p.trim() == p)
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
        if let Some(f) = &config.formerly
            && (!plain(&f.program) || f.program == config.program || f.name.is_empty() || bad(&f.name))
        {
            return Err(Error::file(&file, "formerly: the app's other name and program"));
        }
        if let Some(w) = &config.windows {
            if let Some(name) = w.folders.iter().find(|f| !own_folder(f)) {
                return Err(Error::file(&file, format!("folders: {name} is not a folder of the app alone")));
            }
            if let Some(name) = w.registry.iter().find(|k| !own_key(k)) {
                return Err(Error::file(&file, format!("registry: {name} is not a key of the app alone")));
            }
            if let Some(v) = w.values.iter().find(|v| !open_key(&v.key)) {
                return Err(Error::file(&file, format!("values: {} is not for apps", v.key)));
            }
            if !w.all_users && [&w.system32, &w.syswow64, &w.register].iter().any(|l| !l.is_empty()) {
                return Err(Error::file(&file, "system32, syswow64 and register need all_users = true"));
            }
            if w.remover.is_some() && !(w.all_users && !w.conflicts.is_empty()) {
                return Err(Error::file(&file, "remover needs conflicts and all_users = true"));
            }
            if w.conflicts.iter().any(|c| c.trim().is_empty() || config.name.starts_with(c.as_str())) {
                return Err(Error::file(&file, "conflicts: names of other programs only"));
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_own_things_are_deleted() {
        for good in ["CanBench", "clawntl/Can Bench", r"clawntl\Can Bench"] {
            assert!(own_folder(good), "{good}");
        }
        for bad in
            ["", ".", "..", "../x", "a/../b", "/x", r"C:\x", "Microsoft/Windows", "temp", "%TEMP%", "a/"]
        {
            assert!(!own_folder(bad), "{bad}");
        }
        for good in [r"Software\Can Bench", r"SOFTWARE\clawntl\x", r"Software\Classes\CanBench.File"] {
            assert!(own_key(good), "{good}");
        }
        for bad in
            ["", "Software", r"Software\", r"Software\Microsoft\Windows", r"Software\Classes", "System\\x"]
        {
            assert!(!own_key(bad), "{bad}");
        }
        for good in [r"Software\Vendor\x", r"SOFTWARE\WOW6432Node\Vendor\x", r"Software\Classes\x"] {
            assert!(open_key(good), "{good}");
        }
        for bad in [
            r"Software\x",
            r"Software\Microsoft\Windows",
            r"Software\WOW6432Node\x",
            r"System\a\b",
            r"Software\a\\b",
        ] {
            assert!(!open_key(bad), "{bad}");
        }
        assert!(own_key(r"Software\Classes\CLSID\{1}") && !own_key(r"Software\Classes\CLSID"));
    }
}
