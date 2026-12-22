//! Installing and removing, without a window.

use std::fs;
use std::io::{self, Cursor};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tidy_pack::setup::{App, FILES};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

use crate::windows::{self, Folder};

/// The uninstaller, next to the program. `tidy-update` knows the app by it.
pub const UNINSTALLER: &str = "uninstall.exe";
/// What was installed, next to the program.
const RECORD: &str = "setup.json";
/// Where Windows' list of apps is in the registry.
const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

type Result<T> = std::result::Result<T, String>;

/// What the user has chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub all_users: bool,
    pub folder: PathBuf,
    pub desktop: bool,
}

/// Where the rest goes, besides the app's folder.
#[derive(Debug)]
pub struct Places {
    start_menu: PathBuf,
    desktop: PathBuf,
    /// Tests leave the registry alone.
    list: Option<&'static Key>,
}

impl Places {
    pub fn of(all_users: bool) -> Result<Self> {
        Ok(Self {
            start_menu: windows::folder(Folder::StartMenu { all_users })?,
            desktop: windows::folder(Folder::Desktop { all_users })?,
            list: Some(list(all_users)),
        })
    }

    pub fn has_desktop_link(&self, app: &App) -> bool {
        link(&self.desktop, app).exists()
    }
}

fn list(all_users: bool) -> &'static Key {
    if all_users { LOCAL_MACHINE } else { CURRENT_USER }
}

fn link(folder: &Path, app: &App) -> PathBuf {
    folder.join(format!("{}.lnk", app.name))
}

/// An installation that is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub all_users: bool,
    pub folder: PathBuf,
    pub version: String,
}

fn list_key(id: &str) -> String {
    format!(r"{LIST}\{id}")
}

/// The app's key and that of its Inno Setup installer.
fn keys(app: &App) -> impl Iterator<Item = String> {
    let inno = app.inno.as_ref().map(|id| list_key(&format!("{id}_is1")));
    [list_key(&app.id)].into_iter().chain(inno)
}

/// Looks for the app, for the user or for all.
pub fn find(app: &App, all_users: bool) -> Option<Found> {
    keys(app).find_map(|key| {
        let key = list(all_users).open(key).ok()?;
        let folder = PathBuf::from(key.get_string("InstallLocation").ok()?.trim_end_matches('\\'));
        let there = folder.is_absolute() && folder.join(app.exe()).exists();
        there.then(|| Found {
            all_users,
            folder,
            version: key.get_string("DisplayVersion").unwrap_or_default(),
        })
    })
}

/// Written next to the program, for the next version and the uninstaller.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    version: String,
    all_users: bool,
    /// Relative to the folder.
    files: Vec<String>,
}

impl Record {
    fn of(folder: &Path) -> Self {
        // One that cannot be read says nothing about the files.
        let mut record: Self = tidy_store::read(&folder.join(RECORD)).unwrap_or_default();
        record.files.retain(|f| is_inside(Path::new(f)));
        record
    }
}

/// Whether a path stays in the folder it is relative to.
fn is_inside(path: &Path) -> bool {
    path.components().all(|c| matches!(c, Component::Normal(_))) && path.components().next().is_some()
}

/// Whether the uninstaller in this folder needs an administrator.
pub fn is_for_all(folder: &Path) -> bool {
    Record::of(folder).all_users
}

fn failed(what: &str, path: &Path) -> impl FnOnce(io::Error) -> String {
    let start = format!("{} {what}", path.display());
    move |e| format!("{start}: {e}")
}

/// `name`, or `name.2` and so on, whichever is free or can be made so.
fn free(path: &Path, end: &str) -> PathBuf {
    let mut number = 1;
    loop {
        let mut name = path.as_os_str().to_owned();
        name.push(end);
        if number > 1 {
            name.push(number.to_string());
        }
        let name = PathBuf::from(name);
        // What is still running cannot be deleted.
        if !name.exists() || fs::remove_file(&name).is_ok() {
            return name;
        }
        number += 1;
    }
}

/// Files that take the place of others, all of them or none.
#[derive(Default)]
struct Swap {
    /// Each new file, and where the old one is meanwhile.
    done: Vec<(PathBuf, Option<PathBuf>)>,
}

impl Swap {
    fn put(&mut self, new: &Path, to: &Path) -> Result<()> {
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder).map_err(failed("cannot be made", folder))?;
        }
        // Also works for a program that is running.
        let old = to.exists().then(|| free(to, ".old"));
        if let Some(old) = &old {
            fs::rename(to, old).map_err(failed("cannot be replaced", to))?;
        }
        self.done.push((to.into(), old));
        fs::rename(new, to).map_err(failed("cannot be written", to))
    }

    fn undo(self) {
        for (to, old) in self.done.into_iter().rev() {
            let _ = fs::remove_file(&to);
            if let Some(old) = old {
                let _ = fs::rename(old, to);
            }
        }
    }

    /// Deletes the old files. Returns those that are still in use.
    fn finish(self) -> Vec<PathBuf> {
        self.done.into_iter().filter_map(|(_, old)| old).filter(|old| fs::remove_file(old).is_err()).collect()
    }
}

/// Deletes files in the app's folder, and folders that are empty then.
fn delete(folder: &Path, files: &[String]) {
    for file in files {
        let path = folder.join(file);
        let _ = fs::remove_file(&path);
        for above in path.ancestors().skip(1).take_while(|a| *a != folder) {
            // Fails if there is anything in it.
            if fs::remove_dir(above).is_err() {
                break;
            }
        }
    }
}

/// Installs the app, or updates it. `setup` is the installer's own file, and
/// becomes the uninstaller. `tell` gets how much is done, from 0 to 1.
pub fn install(
    app: &App,
    files: &[u8],
    setup: &Path,
    plan: &Plan,
    places: &Places,
    tell: &dyn Fn(f32),
) -> Result<()> {
    let folder = &plan.folder;
    fs::create_dir_all(folder).map_err(failed("cannot be made", folder))?;
    // Everything is unpacked before the first old file goes.
    let new = folder.join(format!(".new-{}", std::process::id()));
    let result = replace(app, files, setup, plan, &new, tell);
    let _ = fs::remove_dir_all(&new);
    result?;

    let program = folder.join(app.exe());
    windows::shortcut(&link(&places.start_menu, app), &program)?;
    let desktop = link(&places.desktop, app);
    if plan.desktop {
        windows::shortcut(&desktop, &program)?;
    } else {
        let _ = fs::remove_file(desktop);
    }
    if let Some(list) = places.list {
        enter(app, list, folder).map_err(|e| format!("The registry cannot be changed: {}", e.message()))?;
    }
    if app.inno.is_some() {
        for file in ["unins000.exe", "unins000.dat", "unins000.msg"] {
            let _ = fs::remove_file(folder.join(file));
        }
    }
    tell(1.0);
    Ok(())
}

fn replace(app: &App, files: &[u8], setup: &Path, plan: &Plan, new: &Path, tell: &dyn Fn(f32)) -> Result<()> {
    let folder = &plan.folder;
    let damaged = |e: &dyn std::fmt::Display| format!("The installer is damaged. Download it again. ({e})");
    let mut zip = zip::ZipArchive::new(Cursor::new(files)).map_err(|e| damaged(&e))?;
    let mut names = Vec::new();
    let count = zip.len();
    for i in 0..count {
        let mut entry = zip.by_index(i).map_err(|e| damaged(&e))?;
        let name = entry.enclosed_name().filter(|n| is_inside(n)).ok_or_else(|| damaged(&"names"))?;
        let to = new.join(&name);
        let above = to.parent().unwrap_or(new);
        fs::create_dir_all(above).map_err(failed("cannot be made", above))?;
        let mut out = fs::File::create(&to).map_err(failed("cannot be written", &to))?;
        // This also compares the checksum.
        io::copy(&mut entry, &mut out).map_err(failed("cannot be written", &to))?;
        names.push(name.to_string_lossy().into_owned());
        tell(0.8 * (i + 1) as f32 / count as f32);
    }
    let uninstaller = new.join(UNINSTALLER);
    fs::copy(setup, &uninstaller).map_err(failed("cannot be written", &uninstaller))?;
    // Without the app in it.
    let nothing = tidy_pack::Resource::data(FILES, None);
    if windows::resource(FILES).is_some() {
        tidy_pack::change_resources(&uninstaller, &[nothing])
            .map_err(failed("cannot be written", &uninstaller))?;
    }
    names.push(UNINSTALLER.into());

    let before = Record::of(folder);
    let mut swap = Swap::default();
    for name in &names {
        if let Err(e) = swap.put(&new.join(name), &folder.join(name)) {
            swap.undo();
            return Err(e);
        }
    }
    tell(0.9);
    let in_use = swap.finish();
    let gone: Vec<String> = before.files.into_iter().filter(|f| !names.contains(f)).collect();
    delete(folder, &gone);
    // The next version deletes them.
    names.extend(
        in_use.iter().filter_map(|f| Some(f.strip_prefix(folder).ok()?.to_string_lossy().into_owned())),
    );
    let record = Record { version: app.version.clone(), all_users: plan.all_users, files: names };
    let file = folder.join(RECORD);
    tidy_store::write(&file, &record).map_err(failed("cannot be written", &file))
}

/// Puts the app into Windows' list, and takes the Inno Setup installer out.
fn enter(app: &App, list: &Key, folder: &Path) -> windows_registry::Result<()> {
    let size: u64 =
        Record::of(folder).files.iter().filter_map(|f| Some(fs::metadata(folder.join(f)).ok()?.len())).sum();
    let uninstall = format!("\"{}\"", folder.join(UNINSTALLER).display());
    let key = list.create(list_key(&app.id))?;
    for (name, value) in [
        ("DisplayName", app.name.as_str()),
        ("DisplayVersion", &app.version),
        ("Publisher", &app.publisher),
        ("DisplayIcon", &folder.join(app.exe()).display().to_string()),
        ("InstallLocation", &folder.display().to_string()),
        ("URLInfoAbout", &app.homepage),
        ("UninstallString", &uninstall),
        ("QuietUninstallString", &format!("{uninstall} /VERYSILENT")),
    ] {
        key.set_string(name, value)?;
    }
    key.set_u32("EstimatedSize", (size / 1024) as u32)?;
    key.set_u32("NoModify", 1)?;
    key.set_u32("NoRepair", 1)?;
    for inno in keys(app).skip(1) {
        let _ = list.remove_tree(inno);
    }
    Ok(())
}

/// Removes the app from this folder: only what was installed. The uninstaller
/// itself stays, for [`windows::delete_after`].
pub fn remove(app: &App, folder: &Path, places: &Places) -> Result<()> {
    let mut record = Record::of(folder);
    if record.files.is_empty() {
        return Err(format!("{} has no list of what was installed.", folder.display()));
    }
    // The program first: if that does not work, nothing is gone yet.
    let program = folder.join(app.exe());
    match fs::remove_file(&program) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            return Err(failed("cannot be deleted", &program)(e));
        }
        _ => {}
    }
    record.files.retain(|f| f != UNINSTALLER);
    delete(folder, &record.files);
    let _ = fs::remove_file(folder.join(RECORD));
    for place in [&places.start_menu, &places.desktop] {
        let _ = fs::remove_file(link(place, app));
    }
    if let Some(list) = places.list {
        let _ = list.remove_tree(list_key(&app.id));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;

    struct Test {
        root: PathBuf,
        app: App,
        plan: Plan,
        places: Places,
    }

    impl Test {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("tidy-setup-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            for folder in ["menu", "desktop"] {
                fs::create_dir_all(root.join(folder)).unwrap();
            }
            fs::write(root.join("setup.exe"), "setup").unwrap();
            let app = App {
                name: "Some App".into(),
                program: "some-app".into(),
                version: "1".into(),
                ..App::default()
            };
            let plan = Plan { all_users: false, folder: root.join("Some App"), desktop: true };
            let places = Places { start_menu: root.join("menu"), desktop: root.join("desktop"), list: None };
            Self { root, app, plan, places }
        }

        fn install(&self, files: &[(&str, &str)]) -> Result<()> {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for (name, text) in files {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            let zip = zip.finish().unwrap().into_inner();
            install(&self.app, &zip, &self.root.join("setup.exe"), &self.plan, &self.places, &|_| ())
        }

        /// All files in the app's folder and their text.
        fn there(&self) -> Vec<(String, String)> {
            fn add(folder: &Path, root: &Path, out: &mut Vec<(String, String)>) {
                for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        add(&path, root, out);
                    } else {
                        let name = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                        out.push((name, fs::read_to_string(&path).unwrap_or_default()));
                    }
                }
            }
            let mut out = Vec::new();
            add(&self.plan.folder, &self.plan.folder, &mut out);
            out.retain(|(name, _)| name != RECORD);
            out.sort();
            out
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn texts(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter().map(|(n, t)| ((*n).into(), (*t).into())).collect()
    }

    #[test]
    fn install_update_remove() {
        let mut t = Test::new("cycle");
        t.install(&[("some-app.exe", "one"), ("data/a.txt", "a"), ("data/b.txt", "b")]).unwrap();
        let setup = ("uninstall.exe", "setup");
        assert_eq!(
            t.there(),
            texts(&[("data/a.txt", "a"), ("data/b.txt", "b"), ("some-app.exe", "one"), setup])
        );
        assert!(t.root.join("menu/Some App.lnk").exists() && t.root.join("desktop/Some App.lnk").exists());

        // The user's own file stays; what the new version does not have goes.
        fs::write(t.plan.folder.join("mine.txt"), "mine").unwrap();
        t.plan.desktop = false;
        t.install(&[("some-app.exe", "two"), ("c.txt", "c")]).unwrap();
        assert_eq!(t.there(), texts(&[("c.txt", "c"), ("mine.txt", "mine"), ("some-app.exe", "two"), setup]));
        assert!(!t.plan.folder.join("data").exists());
        assert!(!t.root.join("desktop/Some App.lnk").exists());

        remove(&t.app, &t.plan.folder, &t.places).unwrap();
        assert_eq!(t.there(), texts(&[("mine.txt", "mine"), setup]));
        assert_eq!(fs::read_dir(t.root.join("menu")).unwrap().count(), 0);
        assert!(remove(&t.app, &t.plan.folder, &t.places).is_err(), "nothing known to be installed");
    }

    #[test]
    fn all_or_nothing() {
        let t = Test::new("undo");
        t.install(&[("some-app.exe", "one"), ("z.txt", "z")]).unwrap();
        // Another program has it open, and allows nothing.
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(t.plan.folder.join("z.txt")).unwrap();
        let e = t.install(&[("some-app.exe", "two"), ("z.txt", "zz")]).unwrap_err();
        assert!(e.contains("z.txt cannot be replaced"), "{e}");
        drop(held);
        let setup = ("uninstall.exe", "setup");
        assert_eq!(t.there(), texts(&[("some-app.exe", "one"), setup, ("z.txt", "z")]));
    }

    #[test]
    fn a_running_program_is_replaced() {
        let t = Test::new("running");
        t.install(&[("some-app.exe", "one")]).unwrap();
        // As Windows holds a program that runs: it can be renamed only.
        const SHARE_READ_DELETE: u32 = 1 | 4;
        let program = t.plan.folder.join("some-app.exe");
        let open = fs::OpenOptions::new().read(true).share_mode(SHARE_READ_DELETE).open(&program).unwrap();
        t.install(&[("some-app.exe", "two")]).unwrap();
        assert_eq!(fs::read_to_string(&program).unwrap(), "two");
        drop(open);
        t.install(&[("some-app.exe", "three")]).unwrap();
        assert_eq!(t.there(), texts(&[("some-app.exe", "three"), ("uninstall.exe", "setup")]));
    }

    #[test]
    fn a_damaged_installer_changes_nothing() {
        let t = Test::new("damaged");
        t.install(&[("some-app.exe", "one")]).unwrap();
        let bad = install(&t.app, b"PK", &t.root.join("setup.exe"), &t.plan, &t.places, &|_| ());
        assert!(bad.unwrap_err().contains("damaged"));
        assert_eq!(t.there(), texts(&[("some-app.exe", "one"), ("uninstall.exe", "setup")]));
    }

    #[test]
    fn a_record_cannot_reach_out_of_the_folder() {
        let t = Test::new("outside");
        t.install(&[("some-app.exe", "one")]).unwrap();
        let precious = t.root.join("precious.txt");
        fs::write(&precious, "").unwrap();
        let files =
            vec!["../precious.txt".into(), precious.to_string_lossy().into_owned(), "some-app.exe".into()];
        tidy_store::write(&t.plan.folder.join(RECORD), &Record { files, ..Record::default() }).unwrap();
        remove(&t.app, &t.plan.folder, &t.places).unwrap();
        assert!(precious.exists());
    }
}
