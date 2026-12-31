//! Installing and removing, without a window.

use std::fs;
use std::io::{self, Cursor};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tidy_pack::Value;
use tidy_pack::setup::{App, FILES};
use windows_registry::Key;

use crate::traces::{self, Registry};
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
    /// Nothing but the app is in the folder: all of it goes with the app.
    pub own_folder: bool,
    pub desktop: bool,
    /// What to do with the programs that cannot stay.
    pub conflicts: Conflicts,
}

/// What to do with programs that cannot be there together with the app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Conflicts {
    /// The user has not agreed to anything.
    #[default]
    Keep,
    Remove {
        settings: bool,
    },
}

/// Where the rest goes, besides the app's folder.
#[derive(Debug)]
pub struct Places {
    start_menu: PathBuf,
    desktop: PathBuf,
    /// Where the folders with settings are.
    data: Vec<PathBuf>,
    system32: PathBuf,
    syswow64: PathBuf,
    /// Tests leave it alone.
    registry: Option<Registry>,
}

impl Places {
    pub fn of(all_users: bool) -> Result<Self> {
        Ok(Self {
            start_menu: windows::folder(Folder::StartMenu { all_users })?,
            desktop: windows::folder(Folder::Desktop { all_users })?,
            data: traces::data_folders(all_users),
            system32: windows::folder(Folder::System)?,
            syswow64: windows::folder(Folder::SystemX86)?,
            registry: Some(Registry { all_users }),
        })
    }

    pub fn has_desktop_link(&self, app: &App) -> bool {
        links(&self.desktop, app).iter().any(|l| l.exists())
    }

    /// The app's files for Windows' own folders: which, and where to.
    fn system<'a>(&'a self, app: &'a App) -> impl Iterator<Item = (&'a String, PathBuf)> {
        let to = |list: &'a [String], folder: &'a Path| {
            list.iter().filter_map(move |f| Some((f, folder.join(Path::new(f).file_name()?))))
        };
        to(&app.system32, &self.system32).chain(to(&app.syswow64, &self.syswow64))
    }

    /// Whether a file is right in one of Windows' own folders.
    fn is_system(&self, file: &Path) -> bool {
        file.parent().is_some_and(|f| f == self.system32 || f == self.syswow64) && file.file_name().is_some()
    }
}

fn link(folder: &Path, app: &App) -> PathBuf {
    folder.join(format!("{}.lnk", app.name))
}

/// The one with the app's name, and the one with the name it had before.
fn links(folder: &Path, app: &App) -> Vec<PathBuf> {
    let former = app.formerly.iter().map(|f| folder.join(format!("{}.lnk", f.name)));
    [link(folder, app)].into_iter().chain(former).collect()
}

/// Takes out what only a version with the app's old name has.
fn forget_former_name(app: &App, folder: &Path, places: &Places) {
    // Inno Setup's installations have no list with it.
    if let Some(program) = app.former_exe() {
        let _ = fs::remove_file(folder.join(program));
    }
    for place in [&places.start_menu, &places.desktop] {
        for old in links(place, app).into_iter().skip(1) {
            let _ = fs::remove_file(old);
        }
    }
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
        let key = Registry { all_users }.main().open(key).ok()?;
        let folder = PathBuf::from(key.get_string("InstallLocation").ok()?.trim_end_matches('\\'));
        let there = folder.is_absolute()
            && [Some(app.exe()), app.former_exe()].into_iter().flatten().any(|p| folder.join(p).exists());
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
    /// The folder was made for the app.
    own_folder: bool,
    /// Relative to the folder.
    files: Vec<String>,
    /// In Windows' own folders.
    system: Vec<PathBuf>,
    values: Vec<Value>,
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

/// What was installed in this folder, for the uninstaller.
pub fn installed(folder: &Path) -> Plan {
    let record = Record::of(folder);
    Plan {
        all_users: record.all_users,
        folder: folder.into(),
        own_folder: record.own_folder,
        desktop: false,
        conflicts: Conflicts::Keep,
    }
}

/// Whether the app has this folder for itself: it is not there yet, or empty,
/// or the app has it already (`taken` if an older installer made it).
pub fn is_own(folder: &Path, taken: bool) -> bool {
    let empty = fs::read_dir(folder).map_or(true, |mut f| f.next().is_none());
    match folder.join(RECORD).exists() {
        true => Record::of(folder).own_folder,
        false => empty || taken,
    }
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

/// Asks the app's programs without a window to end.
fn quit(app: &App, folder: &Path) {
    for program in &app.quit {
        let program = folder.join(program);
        if program.exists() {
            // If it does not end, its files are in use, which is dealt with.
            windows::call(&program, &["--quit".as_ref()], Duration::from_secs(15));
        }
    }
}

/// Removes the programs that cannot stay, with the app's program for that.
/// Returns whether that needs a restart.
fn remove_conflicts(remover: &Path, settings: bool) -> Result<bool> {
    let mut args: Vec<&std::ffi::OsStr> = vec!["--remove".as_ref()];
    if settings {
        args.push("--settings".as_ref());
    }
    // Several uninstallers of others, one after the other.
    match windows::call(remover, &args, Duration::from_secs(30 * 60)) {
        Some(0) => Ok(false),
        Some(3) => Ok(true),
        _ => {
            Err("The other program could not be removed completely. Restart the computer and try again."
                .into())
        }
    }
}

/// Deletes files in Windows' own folders, those in use when it starts next.
fn delete_system(files: &[PathBuf], places: &Places) -> Result<()> {
    for file in files.iter().filter(|f| places.is_system(f) && f.exists()) {
        if fs::remove_file(file).is_err() {
            // The name is free at once.
            let old = free(file, ".old");
            fs::rename(file, &old).map_err(failed("cannot be deleted", file))?;
            windows::delete_on_restart(&old)?;
        }
    }
    Ok(())
}

/// Lets the app's programs take out what they have added for this user.
pub fn cleanup(app: &App, folder: &Path) -> Result<()> {
    for program in app.cleanup.iter().map(|p| folder.join(p)).filter(|p| p.exists()) {
        // Time to answer, if it asks.
        if windows::call(&program, &["--remove".as_ref()], Duration::from_secs(5 * 60)) != Some(0) {
            return Err(format!("{} could not take out what it has added to Windows.", program.display()));
        }
    }
    Ok(())
}

/// Installs the app, or updates it. Returns whether the computer has to be
/// restarted until all is as it should be. `setup` is the installer's own file, and
/// becomes the uninstaller. `tell` gets how much is done, from 0 to 1.
pub fn install(
    app: &App,
    files: &[u8],
    setup: &Path,
    plan: &Plan,
    places: &Places,
    tell: &dyn Fn(f32),
) -> Result<bool> {
    let folder = &plan.folder;
    fs::create_dir_all(folder).map_err(failed("cannot be made", folder))?;
    // Everything is unpacked before the first old file goes.
    let new = folder.join(format!(".new-{}", std::process::id()));
    let result = replace(app, files, setup, plan, places, &new, tell);
    let _ = fs::remove_dir_all(&new);
    let restart = result?;

    let program = folder.join(app.exe());
    windows::shortcut(&link(&places.start_menu, app), &program)?;
    let desktop = link(&places.desktop, app);
    if plan.desktop {
        windows::shortcut(&desktop, &program)?;
    } else {
        let _ = fs::remove_file(desktop);
    }
    forget_former_name(app, folder, places);
    if let Some(registry) = places.registry {
        let failed = |e: ::windows::core::Error| format!("The registry cannot be changed: {}", e.message());
        enter(app, registry.main(), folder).map_err(failed)?;
        if app.path {
            registry.set_path(folder, true).map_err(failed)?;
        }
        for value in Record::of(folder).values {
            registry.put(&value).map_err(failed)?;
        }
        for library in &app.register {
            windows::register(&folder.join(library), true)?;
        }
    }
    if app.inno.is_some() {
        for file in ["unins000.exe", "unins000.dat", "unins000.msg"] {
            let _ = fs::remove_file(folder.join(file));
        }
    }
    tell(1.0);
    Ok(restart)
}

fn replace(
    app: &App,
    files: &[u8],
    setup: &Path,
    plan: &Plan,
    places: &Places,
    new: &Path,
    tell: &dyn Fn(f32),
) -> Result<bool> {
    let folder = &plan.folder;
    let before = Record::of(folder);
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

    // Only now: a damaged installer has not removed anything.
    let mut restart = false;
    if let (Conflicts::Remove { settings }, Some(remover)) = (plan.conflicts, &app.remover) {
        restart = remove_conflicts(&new.join(remover), settings)?;
    }
    for (_, to) in places.system(app) {
        if to.exists() && !before.system.contains(&to) {
            return Err(format!("{} belongs to another program. Remove that program first.", to.display()));
        }
    }
    quit(app, folder);
    let mut swap = Swap::default();
    let mut put = || -> Result<()> {
        for (name, to) in places.system(app) {
            // Next to where it goes: a file cannot be renamed to another drive.
            let copy = free(&to, ".new");
            fs::copy(new.join(name), &copy).map_err(failed("cannot be written", &copy))?;
            swap.put(&copy, &to).inspect_err(|_| drop(fs::remove_file(&copy)))?;
        }
        names.iter().try_for_each(|name| swap.put(&new.join(name), &folder.join(name)))
    };
    if let Err(e) = put() {
        swap.undo();
        return Err(e);
    }
    tell(0.9);
    let in_use = swap.finish();
    for file in in_use.iter().filter(|f| places.is_system(f)) {
        // Other programs still have the old one.
        windows::delete_on_restart(file)?;
        restart = true;
    }
    let system: Vec<PathBuf> = places.system(app).map(|(_, to)| to).collect();
    let old: Vec<PathBuf> = before.system.into_iter().filter(|f| !system.contains(f)).collect();
    delete_system(&old, places)?;
    let place = folder.display().to_string();
    let values: Vec<Value> =
        app.values.iter().map(|v| Value { text: v.text.replace("{folder}", &place), ..v.clone() }).collect();
    if let Some(registry) = places.registry {
        before.values.iter().filter(|v| !values.contains(v)).for_each(|v| registry.take(v));
    }
    let gone: Vec<String> = before.files.into_iter().filter(|f| !names.contains(f)).collect();
    delete(folder, &gone);
    // The next version deletes them.
    names.extend(
        in_use.iter().filter_map(|f| Some(f.strip_prefix(folder).ok()?.to_string_lossy().into_owned())),
    );
    let record = Record {
        version: app.version.clone(),
        all_users: plan.all_users,
        own_folder: plan.own_folder,
        files: names,
        system,
        values,
    };
    let file = folder.join(RECORD);
    tidy_store::write(&file, &record).map_err(failed("cannot be written", &file))?;
    Ok(restart)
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
        ("QuietUninstallString", &format!("{uninstall} --silent")),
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

/// Removes the app and everything of it. The uninstaller stays, with the
/// folder, for [`windows::delete_after`]. If something cannot be deleted, the
/// app stays in Windows' list, and this can be done again.
pub fn remove(app: &App, plan: &Plan, places: &Places) -> Result<()> {
    let folder = &plan.folder;
    let mut record = Record::of(folder);
    if record.files.is_empty() {
        return Err(format!("{} has no list of what was installed.", folder.display()));
    }
    quit(app, folder);
    // The program first: if that does not work, nothing is gone yet.
    let program = folder.join(app.exe());
    match fs::remove_file(&program) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            return Err(failed("cannot be deleted", &program)(e));
        }
        _ => {}
    }
    if places.registry.is_some() {
        for library in app.register.iter().map(|l| folder.join(l)).filter(|l| l.exists()) {
            windows::register(&library, false)?;
        }
    }
    delete_system(&record.system, places)?;
    record.files.retain(|f| f != UNINSTALLER);
    delete(folder, &record.files);
    if record.own_folder {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if [UNINSTALLER, RECORD].iter().all(|f| entry.file_name() != *f) {
                traces::delete_all(&entry.path())?;
            }
        }
    }
    remove_settings(app, places)?;
    for place in [&places.start_menu, &places.start_menu.join("Startup"), &places.desktop] {
        for link in links(place, app) {
            let _ = fs::remove_file(link);
        }
    }
    if let Some(registry) = places.registry {
        // Also if this version of the app does not put itself there.
        registry.set_path(folder, false).map_err(|e| format!("PATH cannot be changed: {}", e.message()))?;
        record.values.iter().for_each(|v| registry.take(v));
        registry.remove(app, folder);
        let _ = registry.main().remove_tree(list_key(&app.id));
    }
    let _ = fs::remove_file(folder.join(RECORD));
    Ok(())
}

/// Deletes the app's settings and what it has downloaded.
pub fn remove_settings(app: &App, places: &Places) -> Result<()> {
    traces::remove_data(app, &places.data)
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
            for folder in ["menu/Startup", "desktop", "Roaming", "System32", "SysWOW64"] {
                fs::create_dir_all(root.join(folder)).unwrap();
            }
            fs::write(root.join("setup.exe"), "setup").unwrap();
            let app = App {
                name: "Some App".into(),
                program: "some-app".into(),
                version: "1".into(),
                folders: vec!["Vendor/Some App".into()],
                ..App::default()
            };
            let folder = root.join("Some App");
            let plan = Plan {
                all_users: false,
                folder,
                own_folder: true,
                desktop: true,
                conflicts: Conflicts::Keep,
            };
            let places = Places {
                start_menu: root.join("menu"),
                desktop: root.join("desktop"),
                data: vec![root.join("Roaming")],
                system32: root.join("System32"),
                syswow64: root.join("SysWOW64"),
                registry: None,
            };
            Self { root, app, plan, places }
        }

        fn install(&self, files: &[(&str, &str)]) -> Result<()> {
            self.install_as(&self.app, files)
        }

        fn install_as(&self, app: &App, files: &[(&str, &str)]) -> Result<()> {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for (name, text) in files {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            let zip = zip.finish().unwrap().into_inner();
            install(app, &zip, &self.root.join("setup.exe"), &self.plan, &self.places, &|_| ()).map(drop)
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

        // Settings survive an update, and nothing survives the removal.
        let data = t.root.join("Roaming");
        fs::create_dir_all(data.join("Vendor/Some App/deep")).unwrap();
        fs::write(data.join("Vendor/Some App/deep/settings.json"), "{}").unwrap();
        fs::create_dir_all(data.join("Temp/tidy-update-some-app-1-2")).unwrap();
        fs::create_dir_all(data.join("Temp/tidy-update-some-app2-1-2")).unwrap();
        fs::write(data.join("other.txt"), "").unwrap();
        fs::write(t.root.join("menu/Startup/Some App.lnk"), "").unwrap();
        t.install(&[("some-app.exe", "three")]).unwrap();
        assert!(data.join("Vendor/Some App/deep/settings.json").exists());
        remove(&t.app, &t.plan, &t.places).unwrap();
        assert_eq!(t.there(), texts(&[setup]));
        let left = |folder: &Path| fs::read_dir(folder).unwrap().count();
        assert_eq!((left(&t.root.join("menu/Startup")), left(&t.root.join("menu"))), (0, 1));
        assert!(!data.join("Vendor").exists() && data.join("other.txt").exists());
        assert_eq!(left(&data.join("Temp")), 1);
        assert!(remove(&t.app, &t.plan, &t.places).is_err(), "nothing known to be installed");
    }

    #[test]
    fn a_renamed_app_takes_the_old_one_over() {
        let t = Test::new("renamed");
        t.install(&[("some-app.exe", "one"), ("a.txt", "a")]).unwrap();
        fs::write(t.plan.folder.join("mine.txt"), "mine").unwrap();
        let new = App {
            name: "New App".into(),
            program: "new-app".into(),
            formerly: Some(tidy_pack::Formerly { name: "Some App".into(), program: "some-app".into() }),
            ..t.app.clone()
        };
        assert!(t.places.has_desktop_link(&new), "the old one counts");
        t.install_as(&new, &[("new-app.exe", "two"), ("a.txt", "a")]).unwrap();
        let setup = ("uninstall.exe", "setup");
        assert_eq!(t.there(), texts(&[("a.txt", "a"), ("mine.txt", "mine"), ("new-app.exe", "two"), setup]));
        for place in ["menu", "desktop"] {
            assert!(t.root.join(place).join("New App.lnk").exists());
            assert!(!t.root.join(place).join("Some App.lnk").exists());
        }
        // Without a list, as Inno Setup leaves it.
        fs::remove_file(t.plan.folder.join(RECORD)).unwrap();
        fs::write(t.plan.folder.join("some-app.exe"), "one").unwrap();
        t.install_as(&new, &[("new-app.exe", "three")]).unwrap();
        assert!(!t.plan.folder.join("some-app.exe").exists());
    }

    #[test]
    fn a_folder_with_other_things_keeps_them() {
        let mut t = Test::new("shared");
        let folder = t.plan.folder.clone();
        assert!(is_own(&folder, false));
        fs::create_dir_all(&folder).unwrap();
        assert!(is_own(&folder, false));
        fs::write(folder.join("mine.txt"), "mine").unwrap();
        assert!(!is_own(&folder, false) && is_own(&folder, true));
        t.plan.own_folder = false;
        t.install(&[("some-app.exe", "one"), ("data/a.txt", "a")]).unwrap();
        assert!(!is_own(&folder, true) && !installed(&folder).own_folder);
        remove(&t.app, &t.plan, &t.places).unwrap();
        assert_eq!(t.there(), texts(&[("mine.txt", "mine"), ("uninstall.exe", "setup")]));
    }

    #[test]
    fn a_failed_removal_can_be_repeated() {
        let t = Test::new("again");
        t.install(&[("some-app.exe", "one")]).unwrap();
        let settings = t.root.join("Roaming/Vendor/Some App");
        fs::create_dir_all(&settings).unwrap();
        fs::write(settings.join("log.txt"), "").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(settings.join("log.txt")).unwrap();
        let e = remove(&t.app, &t.plan, &t.places).unwrap_err();
        assert!(e.contains("cannot be deleted"), "{e}");
        drop(held);
        remove(&t.app, &t.plan, &t.places).unwrap();
        assert!(!settings.exists());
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
    fn files_for_windows_folders() {
        let mut t = Test::new("system");
        t.app.system32 = vec!["x64/a.dll".into(), "x64/b.dll".into()];
        t.app.syswow64 = vec!["x86/a.dll".into()];
        let all = [("some-app.exe", "1"), ("x64/a.dll", "64"), ("x64/b.dll", "b"), ("x86/a.dll", "32")];
        let there = |folder: &str| -> Vec<(String, String)> {
            let files = fs::read_dir(t.root.join(folder)).unwrap().flatten();
            let mut all: Vec<_> = files
                .map(|f| (f.file_name().into_string().unwrap(), fs::read_to_string(f.path()).unwrap()))
                .collect();
            all.sort();
            all
        };
        // Another program's file stays as it is, and nothing is installed.
        let theirs = t.root.join("System32/b.dll");
        fs::write(&theirs, "theirs").unwrap();
        let e = t.install(&all).unwrap_err();
        assert!(e.contains("belongs to another program"), "{e}");
        assert_eq!((there("System32"), there("SysWOW64")), (texts(&[("b.dll", "theirs")]), vec![]));
        assert_eq!(t.there(), vec![]);
        fs::remove_file(&theirs).unwrap();

        t.install(&all).unwrap();
        assert_eq!(there("System32"), texts(&[("a.dll", "64"), ("b.dll", "b")]));
        assert_eq!(there("SysWOW64"), texts(&[("a.dll", "32")]));
        // An update that fails leaves the old ones.
        let program = t.plan.folder.join("some-app.exe");
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&program).unwrap();
        let new = [("some-app.exe", "2"), ("x64/a.dll", "65"), ("x64/b.dll", "c"), ("x86/a.dll", "33")];
        t.install(&new).unwrap_err();
        assert_eq!(there("System32"), texts(&[("a.dll", "64"), ("b.dll", "b")]));
        drop(held);
        // One that works replaces them, and what it no longer has goes.
        let smaller = App { system32: vec!["x64/a.dll".into()], ..t.app.clone() };
        t.install_as(&smaller, &new).unwrap();
        assert_eq!(there("System32"), texts(&[("a.dll", "65")]));
        assert_eq!(there("SysWOW64"), texts(&[("a.dll", "33")]));
        fs::write(&theirs, "theirs").unwrap();
        remove(&smaller, &t.plan, &t.places).unwrap();
        assert_eq!((there("System32"), there("SysWOW64")), (texts(&[("b.dll", "theirs")]), vec![]));
    }

    #[test]
    fn a_remover_that_fails_stops_the_installation() {
        let mut t = Test::new("remover");
        t.app.remover = Some("remover.exe".into());
        let files = [("some-app.exe", "1"), ("remover.exe", "not a program")];
        // Not without the user's word.
        t.install(&files).unwrap();
        t.plan.conflicts = Conflicts::Remove { settings: false };
        let e = t.install(&[("some-app.exe", "2"), files[1]]).unwrap_err();
        assert!(e.contains("could not be removed"), "{e}");
        assert!(t.there().contains(&("some-app.exe".into(), "1".into())));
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
        let system = vec![precious.clone(), t.root.join("System32/../precious.txt")];
        let record = Record { files, system, ..Record::default() };
        tidy_store::write(&t.plan.folder.join(RECORD), &record).unwrap();
        remove(&t.app, &t.plan, &t.places).unwrap();
        assert!(precious.exists());
    }
}
