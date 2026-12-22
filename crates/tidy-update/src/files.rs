//! Unpacking downloads and putting new files in the place of old ones.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::{App, Error, Kind, Result};

/// `path` with something after its file name.
fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// Whether the user may write into a folder.
pub(crate) fn writable(folder: &Path) -> bool {
    let probe = folder.join(format!(".write-test-{}", std::process::id()));
    let ok = fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    if ok {
        let _ = fs::remove_file(&probe);
    }
    ok
}

/// A new folder that no other user can write into: what is in it may be
/// installed with the rights of the administrator.
pub(crate) fn private_folder(app: &App) -> io::Result<PathBuf> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    let name = format!("{}{}-{}", folder_name(app), std::process::id(), now.as_nanos());
    let folder = std::env::temp_dir().join(name);
    // Fails if there is one: it would be somebody else's.
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700).create(&folder)?;
    // The user's own temporary folder.
    #[cfg(not(unix))]
    fs::create_dir(&folder)?;
    Ok(folder)
}

fn folder_name(app: &App) -> String {
    format!("tidy-update-{}-", app.program)
}

/// Deletes what an earlier update has left.
pub(crate) fn clean_up(app: &App, exe: &Path, kind: &Kind) {
    match kind {
        Kind::Portable => {
            let folder = exe.parent().unwrap_or(exe);
            let others = app.files.iter().map(|f| folder.join(f));
            for file in others.chain([exe.into()]) {
                let _ = fs::remove_file(beside(&file, ".old"));
            }
        }
        Kind::MacApp(bundle) => {
            let _ = fs::remove_dir_all(beside(bundle, ".old"));
        }
        _ => {}
    }
    let start = folder_name(app);
    for entry in fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(&start);
        // An installer may still be at work in a new one.
        let old = || {
            let changed = entry.metadata().ok()?.modified().ok()?;
            Some(changed.elapsed().ok()? > Duration::from_secs(3600))
        };
        if ours && old() == Some(true) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// The program and the app's other files in a download, and where they go. A
/// file that is no archive is the program itself.
pub(crate) fn unpack(app: &App, exe: &Path, file: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>> {
    let bad = |e: &dyn std::fmt::Display| Error(format!("The download cannot be unpacked: {e}"));
    let name = file.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    let program = format!("{}{}", app.program, std::env::consts::EXE_SUFFIX);
    let folder = exe.parent().unwrap_or(exe);
    let mut wanted: Vec<(&str, PathBuf)> = vec![(&program, exe.into())];
    wanted.extend(app.files.iter().map(|f| (f.as_str(), folder.join(f))));

    // The one nearest to the top, if a name is there more than once.
    let mut found: Vec<Option<(usize, Vec<u8>)>> = vec![None; wanted.len()];
    let mut take = |path: &Path, read: &mut dyn Read| -> io::Result<()> {
        let depth = path.components().count();
        for ((name, _), found) in wanted.iter().zip(&mut found) {
            let better = found.as_ref().is_none_or(|(d, _)| depth < *d);
            if better && path.file_name() == Some(OsStr::new(name)) {
                let mut data = Vec::new();
                read.read_to_end(&mut data)?;
                *found = Some((depth, data));
                break;
            }
        }
        Ok(())
    };
    let open = fs::File::open(file).map_err(|e| bad(&e))?;
    if name.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(open).map_err(|e| bad(&e))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| bad(&e))?;
            if let Some(path) = entry.enclosed_name().filter(|_| entry.is_file()) {
                take(&path, &mut entry).map_err(|e| bad(&e))?;
            }
        }
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(open));
        for entry in tar.entries().map_err(|e| bad(&e))? {
            let mut entry = entry.map_err(|e| bad(&e))?;
            if entry.header().entry_type().is_file() {
                let path = entry.path().map_err(|e| bad(&e))?.into_owned();
                take(&path, &mut entry).map_err(|e| bad(&e))?;
            }
        }
    } else {
        found[0] = Some((0, fs::read(file).map_err(|e| bad(&e))?));
    }
    if found[0].is_none() {
        return Err(bad(&format!("{program} is not in it")));
    }
    let both = wanted.into_iter().zip(found);
    Ok(both.filter_map(|((_, to), f)| Some((to, f?.1))).collect())
}

/// Puts new files in the place of old ones: all, or none.
pub(crate) fn swap(files: Vec<(PathBuf, Vec<u8>)>) -> Result<()> {
    let failed = |path: &Path, e: io::Error| match e.kind() {
        io::ErrorKind::PermissionDenied => Error(format!("You may not change {}.", path.display())),
        _ => Error(format!("{} cannot be replaced: {e}", path.display())),
    };
    let write = |path: &Path, data: &[u8]| -> io::Result<()> {
        fs::write(path, data)?;
        #[cfg(unix)]
        fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        Ok(())
    };
    let remove_new = || {
        for (path, _) in &files {
            let _ = fs::remove_file(beside(path, ".new"));
        }
    };
    for (path, data) in &files {
        if let Err(e) = write(&beside(path, ".new"), data) {
            remove_new();
            return Err(failed(path, e));
        }
    }
    // Windows does not let a running program be overwritten, but renamed.
    let mut moved: Vec<(&Path, bool)> = Vec::new();
    for (path, _) in &files {
        let old = beside(path, ".old");
        let _ = fs::remove_file(&old);
        let had = path.exists();
        let result = if had { fs::rename(path, &old) } else { Ok(()) };
        let result = result.and_then(|()| {
            fs::rename(beside(path, ".new"), path).inspect_err(|_| {
                if had {
                    let _ = fs::rename(&old, path);
                }
            })
        });
        if let Err(e) = result {
            for (path, had) in moved.into_iter().rev() {
                let _ = fs::remove_file(path);
                if had {
                    let _ = fs::rename(beside(path, ".old"), path);
                }
            }
            remove_new();
            return Err(failed(path, e));
        }
        moved.push((path, had));
    }
    for (path, _) in &files {
        // Not while it runs, on Windows: the next start does it.
        let _ = fs::remove_file(beside(path, ".old"));
    }
    Ok(())
}

/// Replaces a macOS app with the one in a `.zip` or `.dmg`. Apple's own tools
/// keep its signature intact.
pub(crate) fn replace_mac_app(app: &Path, file: &Path) -> Result<()> {
    let failed = |e: &dyn std::fmt::Display| Error(format!("{} cannot be replaced: {e}", app.display()));
    let parent = app.parent().ok_or_else(|| failed(&"it has no folder"))?;
    // On the same disk, so that it can be renamed into place.
    let work = parent.join(format!(".tidy-update-{}", std::process::id()));
    fs::create_dir(&work).map_err(|e| failed(&e))?;
    let result = unpack_mac_app(file, &work).and_then(|new| {
        let old = beside(app, ".old");
        let _ = fs::remove_dir_all(&old);
        fs::rename(app, &old).map_err(|e| failed(&e))?;
        if let Err(e) = fs::rename(new, app) {
            let _ = fs::rename(&old, app);
            return Err(failed(&e));
        }
        let _ = fs::remove_dir_all(&old);
        Ok(())
    });
    let _ = fs::remove_dir_all(&work);
    result
}

fn unpack_mac_app(file: &Path, work: &Path) -> Result<PathBuf> {
    let run = |program: &str, args: &[&OsStr]| -> Result<()> {
        let done = Command::new(program).args(args).output();
        match done {
            Ok(o) if o.status.success() => Ok(()),
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stderr);
                Err(Error(format!("The download cannot be unpacked: {}", text.trim())))
            }
            Err(e) => Err(Error(format!("{program} does not start: {e}"))),
        }
    };
    let missing = || Error::new("There is no app in the download.");
    let word = OsStr::new;
    if file.extension() == Some(word("dmg")) {
        let disk = work.join("disk");
        fs::create_dir(&disk).map_err(|e| Error(e.to_string()))?;
        let options = ["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"].map(word);
        let attach = [&options[..], &[disk.as_os_str(), file.as_os_str()]].concat();
        // Right after a file was written, macOS may still be busy with it:
        // "Resource temporarily unavailable".
        let mut tries = 0;
        while let Err(e) = run("hdiutil", &attach) {
            tries += 1;
            if tries == 5 {
                return Err(e);
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let new = work.join("new.app");
        let copied = find_app(&disk, 1)
            .ok_or_else(missing)
            .and_then(|app| run("ditto", &[app.as_os_str(), new.as_os_str()]));
        run("hdiutil", &[word("detach"), word("-force"), disk.as_os_str()])?;
        copied.map(|()| new)
    } else {
        run("ditto", &[word("-x"), word("-k"), file.as_os_str(), work.as_os_str()])?;
        find_app(work, 2).ok_or_else(missing)
    }
}

/// The first `.app` in a folder, or in the folders in it.
fn find_app(folder: &Path, depth: u32) -> Option<PathBuf> {
    let entries: Vec<_> = fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    let app = entries.iter().find(|p| p.extension() == Some(OsStr::new("app")));
    app.cloned().or_else(|| {
        let inside = entries.iter().filter(|p| depth > 1 && p.is_dir());
        inside.filter_map(|p| find_app(p, depth - 1)).next()
    })
}
