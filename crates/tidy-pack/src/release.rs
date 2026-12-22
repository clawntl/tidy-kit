//! Raising the version, the notes of a release and its checksums.

use std::fmt::Write as _;
use std::ops::Range;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::{Config, Error, Result};

/// Where the package's or the workspace's version is in a Cargo.toml.
pub(crate) fn version_in(text: &str) -> Option<Range<usize>> {
    let mut at = 0;
    let mut package = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            package = matches!(trimmed, "[package]" | "[workspace.package]");
        } else if package && let Some((key, value)) = line.split_once('=') {
            let quoted = value.split('"').nth(1).filter(|_| key.trim() == "version");
            if let Some(version) = quoted {
                let start = at + key.len() + 1 + value.find('"')? + 1;
                return Some(start..start + version.len());
            }
        }
        at += line.len();
    }
    None
}

/// Sets the version of the packages in Cargo.lock that have the old one and
/// come from this repository.
fn relock(text: &str, old: &str, new: &str) -> String {
    let own = |block: &str| !block.contains("\nsource = ") && block.starts_with("[[package]]");
    let (from, to) = (format!("\nversion = \"{old}\""), format!("\nversion = \"{new}\""));
    let blocks = text.split("\n\n").map(|b| if own(b) { b.replacen(&from, &to, 1) } else { b.into() });
    blocks.collect::<Vec<_>>().join("\n\n")
}

/// Raises the version (`patch`, `minor`, `major`, or `none` to keep it) in
/// Cargo.toml and Cargo.lock, and gives the `Unreleased` part of CHANGELOG.md
/// its heading. Returns the version.
pub fn bump(config: &Config, part: &str, today: &str) -> Result<String> {
    let read = |f: &Path| std::fs::read_to_string(f).map_err(|e| Error::file(f, e));
    let write = |f: &Path, text: &str| std::fs::write(f, text).map_err(|e| Error::file(f, e));
    let old = config.version()?;
    let mut new = semver::Version::new(old.major, old.minor, old.patch);
    match part {
        "major" => new = semver::Version::new(old.major + 1, 0, 0),
        "minor" => new = semver::Version::new(old.major, old.minor + 1, 0),
        // 1.2.0-beta becomes 1.2.0.
        "patch" if old.pre.is_empty() => new.patch += 1,
        "patch" => {}
        "none" => new = old.clone(),
        _ => return Err(Error(format!("{part}: use patch, minor, major or none"))),
    }
    let (old, new) = (old.to_string(), new.to_string());
    if old != new {
        let file = config.versioned()?;
        let mut text = read(&file)?;
        let at = version_in(&text).ok_or_else(|| Error::file(&file, "no version"))?;
        text.replace_range(at, &new);
        write(&file, &text)?;
        let lock = file.with_file_name("Cargo.lock");
        if lock.exists() {
            write(&lock, &relock(&read(&lock)?, &old, &new))?;
        }
    }
    let log = config.path("CHANGELOG.md".as_ref());
    if let Ok(text) = std::fs::read_to_string(&log)
        && section(&text, &new).is_none()
    {
        let heading = format!("## Unreleased\n\n## v{new} ({today})");
        write(&log, &text.replacen("## Unreleased", &heading, 1))?;
    }
    Ok(new)
}

/// The part of the change log about a version: from `## v1.2.3 (date)` to the
/// next heading.
fn section<'a>(log: &'a str, version: &str) -> Option<&'a str> {
    let mut start = None;
    let mut at = 0;
    for line in log.split_inclusive('\n') {
        if let Some(heading) = line.strip_prefix("## ") {
            if let Some(start) = start {
                return Some(log[start..at].trim());
            }
            let named = heading.split_whitespace().next().unwrap_or_default();
            if named.trim_start_matches('v') == version {
                start = Some(at + line.len());
            }
        }
        at += line.len();
    }
    start.map(|s| log[s..].trim())
}

/// Who a release file is for.
fn purpose(name: &str) -> Option<&'static str> {
    Some(match name {
        n if n.ends_with("-setup.exe") => "Windows: the installer",
        n if n.contains("-windows-") => "Windows, portable: unpack and run",
        n if n.ends_with(".pkg.tar.zst") => "Arch Linux, CachyOS: `sudo pacman -U <file>`",
        n if n.ends_with(".deb") => "Debian, Ubuntu: `sudo apt install ./<file>`",
        n if n.contains("-linux-") => "Other Linux: unpack and run",
        n if n.contains("-macos-arm64") => "macOS on Apple silicon: move the app to Applications",
        n if n.contains("-macos-x64") => "macOS on Intel: move the app to Applications",
        _ => return None,
    })
}

/// Writes `SHA256SUMS` for the files of a release, which `tidy-update` checks,
/// and returns the release's notes.
pub fn finish(config: &Config, files: &Path) -> Result<String> {
    let version = config.version()?.to_string();
    let entries = std::fs::read_dir(files).map_err(|e| Error::file(files, e))?;
    let mut names: Vec<String> =
        entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.retain(|n| n != "SHA256SUMS");
    names.sort();
    if names.is_empty() {
        return Err(Error::file(files, "no files"));
    }
    let mut sums = String::new();
    let log = std::fs::read_to_string(config.path("CHANGELOG.md".as_ref())).unwrap_or_default();
    let changes = section(&log, &version).filter(|s| !s.is_empty());
    let mut notes = changes.unwrap_or("See the commits since the last release.").to_owned();
    notes.push_str("\n\n### Downloads\n\n| File | For |\n|---|---|\n");
    for name in &names {
        let file = files.join(name);
        let data = std::fs::read(&file).map_err(|e| Error::file(&file, e))?;
        let hex = Sha256::digest(&data).iter().fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        });
        let _ = writeln!(sums, "{hex}  {name}");
        if let Some(purpose) = purpose(name) {
            let _ = writeln!(notes, "| `{name}` | {purpose} |");
        }
    }
    let file = files.join("SHA256SUMS");
    std::fs::write(&file, sums).map_err(|e| Error::file(&file, e))?;
    let _ = write!(notes, "\n{} can also update itself.\n", config.name);
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_found() {
        let text = "[workspace]\nversion = \"9\"\n[package]\nname = \"a\"\nrust-version = \"1.95\"\nversion = \"1.2.3\"\n";
        assert_eq!(&text[version_in(text).unwrap()], "1.2.3");
        assert_eq!(version_in("[package]\nversion.workspace = true\n"), None);
        assert_eq!(version_in("[dependencies]\nversion = \"1\"\n"), None);
    }

    #[test]
    fn only_own_packages_are_relocked() {
        let lock = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"b\"\nversion = \"1.0.0\"\nsource = \"registry\"\n";
        let new = relock(lock, "1.0.0", "1.0.1");
        assert_eq!(new, lock.replacen("1.0.0", "1.0.1", 1));
    }

    #[test]
    fn sections_of_the_log() {
        let log = "# Log\n\n## Unreleased\n\n## v1.2.0 (2026-01-01)\n\n- New\n\n## v1.1.0\n- Old\n";
        assert_eq!(section(log, "1.2.0"), Some("- New"));
        assert_eq!(section(log, "1.1.0"), Some("- Old"));
        assert_eq!(section(log, "1.1"), None);
    }
}
