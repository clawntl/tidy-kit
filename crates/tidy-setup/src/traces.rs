//! What an app has in Windows besides its folder and its shortcuts: its place
//! in `PATH`, settings, registry keys, and entries that start it. All of it
//! goes when the app is removed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tidy_pack::Value;
use tidy_pack::setup::App;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type, USERS};

use crate::windows::{self, Folder};

const VERSION: &str = r"Software\Microsoft\Windows\CurrentVersion";
const PROFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";

/// The registry of the user, or of the computer and all users.
#[derive(Debug, Clone, Copy)]
pub struct Registry {
    pub all_users: bool,
}

impl Registry {
    /// For what is there once: the installation's own entries.
    pub fn main(self) -> &'static Key {
        if self.all_users { LOCAL_MACHINE } else { CURRENT_USER }
    }

    /// Calls `f` with every place where the app can have entries. Only users
    /// who are signed in have theirs loaded.
    fn each(self, f: &dyn Fn(&Key)) {
        f(CURRENT_USER);
        if self.all_users {
            f(LOCAL_MACHINE);
            for user in USERS.keys().into_iter().flatten().filter(|k| is_person(k)) {
                if let Ok(key) = open(USERS, &user) {
                    f(&key);
                }
            }
        }
    }

    fn environment(self) -> windows_registry::Result<Key> {
        open(
            self.main(),
            match self.all_users {
                true => r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
                false => "Environment",
            },
        )
    }

    /// Puts the folder into `PATH`, or takes it out.
    pub fn set_path(self, folder: &Path, there: bool) -> windows_registry::Result<()> {
        let key = self.environment()?;
        // Not one that cannot be read: it would be lost.
        let (old, kind) = match key.get_type("Path") {
            Ok(kind) => (key.get_string("Path")?, kind),
            Err(_) => (String::new(), Type::ExpandString),
        };
        let folder = folder.display().to_string();
        let new = if there { with(&old, &folder) } else { without(&old, &folder) };
        if new == old {
            return Ok(());
        }
        match kind {
            Type::String => key.set_string("Path", new)?,
            _ => key.set_expand_string("Path", new)?,
        }
        windows::environment_changed();
        Ok(())
    }

    /// Puts a text there for other programs.
    pub fn put(self, value: &Value) -> windows_registry::Result<()> {
        self.main().create(&value.key)?.set_string(&value.name, &value.text)
    }

    /// Takes it out again if it still is what it was, and the keys above it
    /// that are empty then.
    pub fn take(self, value: &Value) {
        let root = self.main();
        let Ok(key) = open(root, &value.key) else { return };
        if key.get_string(&value.name).is_ok_and(|text| text == value.text) {
            let _ = key.remove_value(&value.name);
        }
        let mut path = value.key.as_str();
        while is_apps(path) && open(root, path).is_ok_and(|k| is_empty(&k)) {
            let _ = root.remove_tree(path);
            path = path.rsplit_once('\\').map_or("", |(above, _)| above);
        }
    }

    /// The name of a program in Windows' list that starts with one of these. If
    /// there are several, the one for the first of these.
    pub fn conflict(names: &[String]) -> Option<String> {
        let lists = [
            (LOCAL_MACHINE, format!(r"{VERSION}\Uninstall")),
            (LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall".into()),
            (CURRENT_USER, format!(r"{VERSION}\Uninstall")),
        ];
        let mut there = Vec::new();
        for (root, list) in lists {
            let Ok(list) = root.open(list) else { continue };
            let keys = list.keys().into_iter().flatten();
            there.extend(keys.filter_map(|k| list.open(k).ok()?.get_string("DisplayName").ok()));
        }
        first_named(names, &there).cloned()
    }

    /// Deletes the app's own keys, and what starts a program in `folder`.
    pub fn remove(self, app: &App, folder: &Path) {
        let inside = |text: &str| is_in(text, folder);
        self.each(&|root| {
            for name in &app.registry {
                let _ = root.remove_tree(name);
                // The vendor's, if this was its last app.
                if let Some((above, _)) = name.rsplit_once('\\').filter(|(a, _)| a.contains('\\')) {
                    let empty = open(root, above).is_ok_and(|k| is_empty(&k));
                    if empty && !above.to_ascii_lowercase().ends_with(r"\classes") {
                        let _ = root.remove_tree(above);
                    }
                }
            }
            for list in ["Run", "RunOnce"] {
                let Ok(key) = open(root, &format!(r"{VERSION}\{list}")) else { continue };
                let names: Vec<String> = key.values().into_iter().flatten().map(|v| v.0).collect();
                for name in names {
                    if key.get_string(&name).is_ok_and(|command| inside(&command)) {
                        let _ = key.remove_value(&name);
                        // Whether the user has switched it off.
                        let state = format!(r"{VERSION}\Explorer\StartupApproved\Run");
                        let _ = open(root, &state).and_then(|k| k.remove_value(&name));
                    }
                }
            }
            let path = format!(r"{VERSION}\App Paths\{}", app.exe());
            if open(root, &path).and_then(|k| k.get_string("")).is_ok_and(|p| inside(&p)) {
                let _ = root.remove_tree(path);
            }
        });
    }
}

/// With the right to change it.
fn open(root: &Key, path: &str) -> windows_registry::Result<Key> {
    root.options().read().write().open(path)
}

fn first_named<'a>(names: &[String], there: &'a [String]) -> Option<&'a String> {
    names.iter().find_map(|name| there.iter().find(|t| t.starts_with(name.as_str())))
}

/// Whether a key may go when it is empty: not those that Windows has made.
fn is_apps(path: &str) -> bool {
    let parts: Vec<String> = path.split('\\').map(str::to_ascii_lowercase).collect();
    let windows = ["classes", "clsid", "interface", "typelib", "appid", "wow6432node", "microsoft"];
    parts.len() > 1 && parts[0] == "software" && parts.last().is_some_and(|p| !windows.contains(&p.as_str()))
}

fn is_empty(key: &Key) -> bool {
    let none = |count: Option<usize>| count == Some(0);
    none(key.keys().ok().map(Iterator::count)) && none(key.values().ok().map(Iterator::count))
}

/// A user's key, not a service's.
fn is_person(sid: &str) -> bool {
    (sid.starts_with("S-1-5-21-") || sid.starts_with("S-1-12-1-")) && !sid.ends_with("_Classes")
}

/// Whether a command names a file in the folder.
fn is_in(command: &str, folder: &Path) -> bool {
    let folder = format!("{}\\", folder.display()).to_lowercase();
    command.to_lowercase().trim_start_matches('"').starts_with(&folder)
}

/// Two ways to write the same folder.
fn same(entry: &str, folder: &str) -> bool {
    let plain = |t: &str| t.trim().trim_matches('"').trim_end_matches('\\').to_lowercase();
    plain(entry) == plain(folder)
}

fn with(path: &str, folder: &str) -> String {
    if path.split(';').any(|e| same(e, folder)) {
        return path.into();
    }
    match path.trim_end_matches(';') {
        "" => folder.into(),
        path => format!("{path};{folder}"),
    }
}

/// The rest stays exactly as it was.
fn without(path: &str, folder: &str) -> String {
    let rest: Vec<&str> = path.split(';').filter(|e| !same(e, folder)).collect();
    rest.join(";")
}

/// The folders that hold those of apps: `%APPDATA%` and `%LOCALAPPDATA%`, of
/// the user or of all.
pub fn data_folders(all_users: bool) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> =
        [Folder::Roaming, Folder::Local].into_iter().filter_map(|f| windows::folder(f).ok()).collect();
    if all_users && let Ok(profiles) = LOCAL_MACHINE.open(PROFILES) {
        for sid in profiles.keys().into_iter().flatten().filter(|k| is_person(k)) {
            let path = profiles.open(&sid).and_then(|k| k.get_string("ProfileImagePath"));
            let Ok(home) = path.map(PathBuf::from) else { continue };
            if home.is_absolute() {
                all.extend([r"AppData\Roaming", r"AppData\Local"].map(|f| home.join(f)));
            }
        }
    }
    all
}

/// Deletes the app's settings in these folders, and what its updater has left.
pub fn remove_data(app: &App, folders: &[PathBuf]) -> Result<(), String> {
    for base in folders {
        for name in &app.folders {
            let folder = base.join(name);
            delete_all(&folder)?;
            // The vendor's folder, if this was its last app.
            for above in folder.ancestors().skip(1).take_while(|a| a != base) {
                if fs::remove_dir(above).is_err() {
                    break;
                }
            }
        }
        // `files.rs` of `tidy-update` names them.
        let programs = [Some(&app.program), app.formerly.as_ref().map(|f| &f.program)];
        let starts: Vec<_> = programs.into_iter().flatten().map(|p| format!("tidy-update-{p}-")).collect();
        for entry in fs::read_dir(base.join("Temp")).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if starts.iter().any(|s| name.starts_with(s)) {
                // The installer in it may be the one that runs.
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    Ok(())
}

/// Deletes a folder with everything in it. Links in it are deleted, not what
/// they point to.
pub fn delete_all(folder: &Path) -> Result<(), String> {
    let mut tries = 0;
    loop {
        let result = match fs::symlink_metadata(folder) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Ok(there) if there.is_file() => fs::remove_file(folder),
            Ok(there) if there.is_symlink() => fs::remove_dir(folder).or_else(|_| fs::remove_file(folder)),
            _ => fs::remove_dir_all(folder),
        };
        match result {
            Ok(()) => return Ok(()),
            // A virus scanner may be looking at it.
            Err(_) if tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(format!("{} cannot be deleted: {e}", folder.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path() {
        const OLD: &str = r"%SystemRoot%\system32;C:\Tools\;;D:\x";
        let new = with(OLD, r"C:\Programs\App");
        assert_eq!(new, format!(r"{OLD};C:\Programs\App"));
        assert_eq!(with(&new, r"c:\programs\app\"), new, "it is there already");
        assert_eq!(without(&new, r"C:\Programs\App"), OLD);
        assert_eq!(without(OLD, r"C:\Programs\App"), OLD);
        assert_eq!(without(r#"A;"C:\Programs\App\";B"#, r"C:\Programs\App"), "A;B");
        assert_eq!((with("", "C:\\a"), without("C:\\a", "C:\\a")), ("C:\\a".into(), String::new()));
        assert_eq!(with("C:\\b;", "C:\\a"), "C:\\b;C:\\a");
    }

    #[test]
    fn commands_of_the_app() {
        let folder = Path::new(r"C:\Programs\App");
        assert!(is_in(r#""c:\programs\app\app.exe" --tray"#, folder));
        assert!(is_in(r"C:\Programs\App\app.exe", folder));
        assert!(!is_in(r"C:\Programs\App 2\app.exe", folder));
        assert!(!is_in(r"other.exe C:\Programs\App\file", folder));
        assert!(is_person("S-1-5-21-1-2-3-1001") && !is_person("S-1-5-18"));
        assert!(!is_person("S-1-5-21-1-2-3-1001_Classes"));
    }

    #[test]
    fn the_main_program_is_named() {
        let texts = |t: &[&str]| -> Vec<String> { t.iter().map(|t| t.to_string()).collect() };
        let there = texts(&["Other Plug-in", "Some App", "Other 10"]);
        assert_eq!(first_named(&texts(&["Other 1", "Other"]), &there), Some(&there[2]));
        assert_eq!(first_named(&texts(&["App"]), &there), None);
    }

    #[test]
    fn keys_of_windows_stay() {
        for good in [r"Software\Vendor", r"Software\WOW6432Node\Vendor\x", r"SOFTWARE\Classes\CLSID\{1}"] {
            assert!(is_apps(good), "{good}");
        }
        for bad in ["", "Software", r"Software\WOW6432Node", r"Software\Classes\CLSID", r"System\x"] {
            assert!(!is_apps(bad), "{bad}");
        }
        assert_eq!(Registry::conflict(&["tidy-setup: nothing has this name".into()]), None);
    }

    #[test]
    fn everybody_has_folders() {
        let mine = data_folders(false);
        assert_eq!(mine.len(), 2);
        assert!(data_folders(true).len() >= 2 && mine.iter().all(|f| f.is_absolute()));
    }
}
