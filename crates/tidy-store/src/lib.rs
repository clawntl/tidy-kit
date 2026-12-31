//! Finds the folders an app may use, and keeps its settings in a JSON file.
//!
//! ```no_run
//! use tidy_store::{Folders, Store};
//!
//! #[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
//! #[serde(default)]
//! struct Settings {
//!     dark: bool,
//! }
//!
//! let path = Folders::new("TidyCAN").settings().map(|f| f.join("settings.json"));
//! let mut store = Store::<Settings>::open(path);
//! store.value.dark = true;
//! // For example once per frame. Writes only what changed.
//! store.save_changes();
//! if let Some(problem) = store.error() {
//!     eprintln!("{problem}");
//! }
//! ```
//!
//! - A file is replaced as a whole ([`write_bytes`]): neither a crash nor
//!   another program sees half of it.
//! - A file that cannot be read is left alone until something changes, and
//!   kept as `settings.json.old` then.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The folders of an app. None of them is made before something is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    app: String,
    /// Its folder's name before the app was renamed.
    former: Option<String>,
}

/// A folder from the environment. Others than absolute ones do not count, as
/// the XDG rules say.
fn variable(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    path.is_absolute().then_some(path)
}

/// Where a kind of file goes on each system.
fn base(windows: &str, mac: &str, xdg: &str, home: &str) -> Option<PathBuf> {
    if cfg!(windows) {
        variable(windows)
    } else if cfg!(target_os = "macos") {
        Some(variable("HOME")?.join(mac))
    } else {
        variable(xdg).or_else(|| Some(variable("HOME")?.join(home)))
    }
}

impl Folders {
    /// `app` is the name of its folder. Never change it, or users lose their
    /// settings.
    pub fn new(app: &str) -> Self {
        Self { app: app.into(), former: None }
    }

    /// For an app that was renamed: the name its folder had before. What is
    /// there moves to the new name when the folder is first asked for. While
    /// that is not possible, for example because another program has a file
    /// open, the old folder stays in use.
    pub fn formerly(mut self, app: &str) -> Self {
        self.former = Some(app.into());
        self
    }

    fn folder(&self, base: PathBuf) -> PathBuf {
        let new = base.join(&self.app);
        let Some(old) = self.former.as_ref().map(|f| base.join(f)) else { return new };
        if new.exists() || !old.is_dir() {
            return new;
        }
        // A name can have a folder above it: `Vendor/App`.
        let above = new.parent().map_or(Ok(()), fs::create_dir_all);
        match above.and_then(|()| fs::rename(&old, &new)) {
            Ok(()) => new,
            // Another of the app's programs was faster.
            Err(_) if new.exists() => new,
            Err(_) => old,
        }
    }

    /// For settings: `%APPDATA%`, `~/.config` or
    /// `~/Library/Application Support`.
    pub fn settings(&self) -> Option<PathBuf> {
        let base = base("APPDATA", "Library/Application Support", "XDG_CONFIG_HOME", ".config")?;
        Some(self.folder(base))
    }

    /// For the user's own files, such as imported ones: `%APPDATA%`,
    /// `~/.local/share` or `~/Library/Application Support`.
    pub fn data(&self) -> Option<PathBuf> {
        let base = base("APPDATA", "Library/Application Support", "XDG_DATA_HOME", ".local/share")?;
        Some(self.folder(base))
    }

    /// For what may be deleted, such as logs and downloads: `%LOCALAPPDATA%`,
    /// `~/.cache` or `~/Library/Caches`.
    pub fn cache(&self) -> Option<PathBuf> {
        let base = base("LOCALAPPDATA", "Library/Caches", "XDG_CACHE_HOME", ".cache")?;
        Some(self.folder(base))
    }
}

/// Reads a JSON file. One that is not there is `T::default()`.
pub fn read<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read(path) {
        Ok(text) => Ok(serde_json::from_slice(&text)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

/// Writes a JSON file, for people to read as well. See [`write_bytes`].
pub fn write<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    write_bytes(path, &serde_json::to_vec_pretty(value)?)
}

/// `path` with something after its file name.
fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// Writes a file, and its folder if there is none. The old one is replaced
/// once the new one is complete.
pub fn write_bytes(path: &Path, data: &[u8]) -> io::Result<()> {
    // The file a link points to, or the link would be replaced.
    let path = &fs::read_link(path).ok().and_then(|_| path.canonicalize().ok()).unwrap_or(path.into());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = beside(path, &format!(".{}.new", std::process::id()));
    let written = (|| {
        let mut file = File::create(&new)?;
        file.write_all(data)?;
        // Or a power cut could leave an empty file under the right name.
        file.sync_data()?;
        drop(file);
        replace(&new, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&new);
    }
    written
}

fn replace(new: &Path, path: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(new, path) {
            // Windows, while another program reads it.
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && cfg!(windows) && tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            done => return done,
        }
    }
}

/// A value and the file it is kept in.
#[derive(Debug, Clone)]
pub struct Store<T> {
    /// Change it as you like, then [`save_changes`](Self::save_changes).
    pub value: T,
    /// What the file has.
    saved: T,
    path: Option<PathBuf>,
    /// The file is there, but nothing this app can read.
    unreadable: bool,
    error: Option<String>,
}

impl<T: Serialize + DeserializeOwned + Default + Clone + PartialEq> Store<T> {
    /// Reads the file. Without a path, or if it cannot be read, it starts with
    /// the default value, and [`error`](Self::error) says why.
    pub fn open(path: Option<PathBuf>) -> Self {
        let mut store =
            Self { value: T::default(), saved: T::default(), path, unreadable: false, error: None };
        store.reload();
        store
    }

    /// Reads the file again, for when another program may have changed it.
    /// What was not saved is lost. A file that cannot be read changes nothing.
    pub fn reload(&mut self) {
        let Some(path) = &self.path else {
            self.error = Some("There is no folder for the settings.".into());
            return;
        };
        let read = read::<T>(path);
        self.unreadable = read.is_err();
        match read {
            Ok(value) => {
                self.saved = value.clone();
                self.value = value;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("The settings file cannot be read: {e}")),
        }
    }

    /// Whether the value differs from the file.
    pub fn changed(&self) -> bool {
        self.value != self.saved
    }

    /// Writes the file if the value changed. After a failure it tries again
    /// with the next change, not each time.
    pub fn save_changes(&mut self) {
        if !self.changed() {
            return;
        }
        self.saved = self.value.clone();
        let Some(path) = &self.path else { return };
        let kept = match self.unreadable {
            true => fs::rename(path, beside(path, ".old")),
            false => Ok(()),
        };
        let written = kept.and_then(|()| write(path, &self.value));
        self.unreadable &= written.is_err();
        self.error = written.err().map(|e| format!("The settings cannot be saved: {e}"));
    }

    /// What went wrong last, for the user to read.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The file.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    struct Settings {
        dark: bool,
        name: String,
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("tidy-store-{name}-{}", std::process::id())))
        }

        fn files(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).unwrap();
            let mut names: Vec<_> =
                entries.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn saves_what_changed() {
        let folder = Folder::new("saves");
        let path = folder.0.join("deep").join("settings.json");
        let mut store = Store::<Settings>::open(Some(path.clone()));
        store.save_changes();
        assert!(!path.exists() && store.error().is_none(), "nothing to save");
        for name in ["one", "two"] {
            store.value.name = name.into();
            assert!(store.changed());
            store.save_changes();
            assert!(!store.changed());
            assert_eq!(Store::<Settings>::open(Some(path.clone())).value.name, name);
        }
        assert_eq!(folder.files(), ["deep"]);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "nothing left over");
        // Another program changes it.
        write(&path, &Settings { dark: true, ..Settings::default() }).unwrap();
        store.reload();
        assert!(store.value.dark && !store.changed());
    }

    #[test]
    fn an_unreadable_file_is_kept() {
        let folder = Folder::new("unreadable");
        let path = folder.0.join("settings.json");
        write_bytes(&path, b"mine").unwrap();
        let mut store = Store::<Settings>::open(Some(path.clone()));
        assert!(store.error().unwrap().contains("cannot be read"));
        store.save_changes();
        assert_eq!(fs::read(&path).unwrap(), b"mine");
        store.value.dark = true;
        store.save_changes();
        assert_eq!(store.error(), None);
        assert!(read::<Settings>(&path).unwrap().dark);
        assert_eq!(folder.files(), ["settings.json", "settings.json.old"]);
        assert_eq!(fs::read(folder.0.join("settings.json.old")).unwrap(), b"mine");
        // Once only: the next one is a good one.
        store.value.dark = false;
        store.save_changes();
        assert_eq!(fs::read(folder.0.join("settings.json.old")).unwrap(), b"mine");
    }

    #[test]
    fn says_what_went_wrong() {
        let folder = Folder::new("wrong");
        let mut store = Store::<Settings>::open(None);
        assert!(store.error().is_some());
        store.value.dark = true;
        store.save_changes();
        assert!(!store.changed(), "not again each time");
        // A file is where the folder should be.
        write_bytes(&folder.0.join("file"), b"").unwrap();
        let mut store = Store::<Settings>::open(Some(folder.0.join("other").join("s.json")));
        write_bytes(&folder.0.join("other"), b"").unwrap();
        store.value.dark = true;
        store.save_changes();
        assert!(store.error().unwrap().contains("cannot be saved"));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays() {
        let folder = Folder::new("link");
        let (real, link) = (folder.0.join("real.json"), folder.0.join("link.json"));
        write_bytes(&real, b"1").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_bytes(&link, b"2").unwrap();
        assert!(fs::read_link(&link).is_ok());
        assert_eq!(fs::read(&real).unwrap(), b"2");
    }

    #[test]
    fn folders_are_the_systems() {
        let folders = Folders::new("Some App");
        for folder in [folders.settings(), folders.data(), folders.cache()] {
            let folder = folder.unwrap();
            assert!(folder.is_absolute() && folder.ends_with("Some App"), "{folder:?}");
        }
        assert_ne!(folders.settings(), folders.cache());
    }

    #[test]
    fn a_renamed_app_keeps_its_folder() {
        let folder = Folder::new("renamed");
        let folders = Folders::new("New App").formerly("Old App");
        let at = |name: &str| folder.0.join(name);
        assert_eq!(folders.folder(folder.0.clone()), at("New App"));
        assert!(!at("New App").exists(), "nothing is made before something is written");

        write_bytes(&at("Old App").join("deep/settings.json"), b"mine").unwrap();
        assert_eq!(folders.folder(folder.0.clone()), at("New App"));
        assert_eq!(fs::read(at("New App").join("deep/settings.json")).unwrap(), b"mine");
        assert_eq!(folder.files(), ["New App"]);

        // Both are there, for example because the old version ran again: the
        // new one has what was changed last in the new version.
        write_bytes(&at("Old App").join("deep/settings.json"), b"old").unwrap();
        assert_eq!(folders.folder(folder.0.clone()), at("New App"));
        assert_eq!(fs::read(at("New App").join("deep/settings.json")).unwrap(), b"mine");
    }
}
