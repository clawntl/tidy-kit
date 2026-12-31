//! The packages for each system.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Config, Error, Linux, Macos, Result, setup};

/// What every egui app loads when it starts, by Arch's names.
const ARCH: [&str; 11] = [
    "gcc-libs",
    "glibc",
    "libxkbcommon",
    "libxkbcommon-x11",
    "wayland",
    "libglvnd",
    "libx11",
    "libxcursor",
    "libxrandr",
    "libxi",
    "hicolor-icon-theme",
];
/// By Debian's. The C library is that of Ubuntu 22.04, where `app.yml` builds.
const DEBIAN: [&str; 10] = [
    "libc6 (>= 2.35)",
    "libgcc-s1",
    "libxkbcommon0",
    "libxkbcommon-x11-0",
    "libwayland-client0",
    "libgl1",
    "libx11-6",
    "libxcursor1",
    "libxrandr2",
    "libxi6",
];

/// The folder in the archives with the program under its old name, for the
/// updater of versions from before the app was renamed. That replaces the file
/// it runs from, whatever that is called.
const FORMER: &str = "for-older-versions";

/// A processor by the names that packages give it.
struct Machine {
    short: &'static str,
    arch: &'static str,
    debian: &'static str,
}

fn machine(target: &str) -> Result<Machine> {
    match target.split('-').next() {
        Some("x86_64") => Ok(Machine { short: "x64", arch: "x86_64", debian: "amd64" }),
        Some("aarch64") => Ok(Machine { short: "arm64", arch: "aarch64", debian: "arm64" }),
        _ => Err(Error(format!("{target}: only x86_64 and aarch64"))),
    }
}

/// Makes the release files for one target (`x86_64-pc-windows-msvc`) from the
/// program in `programs`, and returns their names. Windows gets an installer
/// if `stub` is `tidy-setup.exe`.
pub fn pack(
    config: &Config,
    target: &str,
    programs: &Path,
    out: &Path,
    stub: Option<&Path>,
) -> Result<Vec<String>> {
    let version = config.version()?.to_string();
    let m = machine(target)?;
    let windows = target.contains("windows");
    let exe = if windows { format!("{}.exe", config.program) } else { config.program.clone() };
    let program = programs.join(&exe);
    if !program.is_file() {
        return Err(Error::file(&program, "no program"));
    }
    fs::create_dir_all(out).map_err(|e| Error::file(out, e))?;
    let extra = extra(config)?;
    let start = format!("{}-{version}", config.program);
    let mut names = Vec::new();
    if windows {
        let mut files = vec![(exe, program)];
        files.extend(extra);
        let name = format!("{start}-windows-{}.zip", m.short);
        let folder = name.trim_end_matches(".zip");
        let mut inside: Vec<_> = files.iter().map(|(n, f)| (format!("{folder}/{n}"), f.clone())).collect();
        if let Some(former) = &config.formerly {
            inside.push((format!("{folder}/{FORMER}/{}.exe", former.program), files[0].1.clone()));
        }
        write(&out.join(&name), &setup::zip(&inside)?)?;
        names.push(name);
        if let Some(stub) = stub {
            let name = format!("{start}-windows-{}-setup.exe", m.short);
            setup::make(config, &version, &files, stub, &out.join(&name))?;
            names.push(name);
        }
    } else if target.contains("linux") {
        let linux = config.linux.as_ref().ok_or_else(|| Error("tidy.toml has no [linux]".into()))?;
        let system = installed(config, linux, &program, &extra)?;
        let name = format!("{start}-1-{}.pkg.tar.zst", m.arch);
        write(&out.join(&name), &pacman(config, linux, &version, m.arch, &system)?)?;
        names.push(name);
        let name = format!("{}_{version}_{}.deb", config.program, m.debian);
        write(&out.join(&name), &deb(config, linux, &version, m.debian, &system)?)?;
        names.push(name);
        let name = format!("{start}-linux-{}.tar.gz", m.short);
        let folder = name.trim_end_matches(".tar.gz");
        let mut tar = Tar::new();
        tar.file(&format!("{folder}/{}", config.program), 0o755, &read(&program)?)?;
        for (name, file) in &extra {
            tar.file(&format!("{folder}/{name}"), 0o644, &read(file)?)?;
        }
        if let Some(rules) = &linux.rules {
            tar.file(&format!("{folder}/{}", file_name(rules)?), 0o644, &read(&config.path(rules))?)?;
        }
        if let Some(former) = &config.formerly {
            tar.file(&format!("{folder}/{FORMER}/{}", former.program), 0o755, &read(&program)?)?;
        }
        write(&out.join(&name), &gzip(&tar.finish()?)?)?;
        names.push(name);
    } else if target.contains("apple") {
        let mac = config.macos.as_ref().ok_or_else(|| Error("tidy.toml has no [macos]".into()))?;
        let name = format!("{start}-macos-{}.zip", m.short);
        mac_app(config, mac, &version, &program, &extra, &out.join(&name))?;
        names.push(name);
    } else {
        return Err(Error(format!("{target}: only Windows, Linux and macOS")));
    }
    Ok(names)
}

fn read(file: &Path) -> Result<Vec<u8>> {
    fs::read(file).map_err(|e| Error::file(file, e))
}

fn write(file: &Path, data: &[u8]) -> Result<()> {
    fs::write(file, data).map_err(|e| Error::file(file, e))
}

fn file_name(path: &Path) -> Result<String> {
    let name = path.file_name().ok_or_else(|| Error::file(path, "no file name"))?;
    Ok(name.to_string_lossy().into_owned())
}

/// The app's other files, by the names they get, with those in its folders.
fn extra(config: &Config) -> Result<Vec<(String, PathBuf)>> {
    fn add(name: String, path: PathBuf, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
        if !path.is_dir() {
            path.metadata().map_err(|e| Error::file(&path, e))?;
            out.push((name, path));
            return Ok(());
        }
        let entries = fs::read_dir(&path).map_err(|e| Error::file(&path, e))?;
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            add(format!("{name}/{}", file_name(&path)?), path, out)?;
        }
        Ok(())
    }
    let mut out = Vec::new();
    for file in &config.files {
        add(file_name(file)?, config.path(file), &mut out)?;
    }
    Ok(out)
}

// ----- Linux -----

/// A file of a package: its place without the first `/`, its mode, and what
/// is in it.
type Installed = (String, u32, Vec<u8>);

fn installed(
    config: &Config,
    linux: &Linux,
    program: &Path,
    extra: &[(String, PathBuf)],
) -> Result<Vec<Installed>> {
    let name = &config.program;
    let mut files = vec![
        (format!("usr/bin/{name}"), 0o755, read(program)?),
        (format!("usr/share/applications/{name}.desktop"), 0o644, desktop(config, linux).into_bytes()),
        (
            format!("usr/share/icons/hicolor/scalable/apps/{name}.svg"),
            0o644,
            read(&config.path(&linux.icon))?,
        ),
    ];
    if let Some(rules) = &linux.rules {
        let to = format!("usr/lib/udev/rules.d/{}", file_name(rules)?);
        files.push((to, 0o644, read(&config.path(rules))?));
    }
    for (file, path) in extra {
        files.push((format!("usr/share/doc/{name}/{file}"), 0o644, read(path)?));
    }
    if let Some(license) = &config.license_file {
        let text = read(&config.path(license))?;
        files.push((format!("usr/share/licenses/{name}/LICENSE"), 0o644, text));
    }
    files.sort();
    Ok(files)
}

/// The menu entry.
fn desktop(config: &Config, linux: &Linux) -> String {
    let list = |all: &[String]| all.iter().fold(String::new(), |s, one| s + one + ";");
    let mut text = format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec={2}\nIcon={2}\nTerminal=false\n\
         StartupWMClass={2}\n",
        config.name, config.description, config.program
    );
    if !linux.categories.is_empty() {
        let _ = writeln!(text, "Categories={}", list(&linux.categories));
    }
    if !linux.keywords.is_empty() {
        let _ = writeln!(text, "Keywords={}", list(&linux.keywords));
    }
    text
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

struct Tar {
    tar: tar::Builder<Vec<u8>>,
    /// The folders that are in it.
    folders: Vec<String>,
}

impl Tar {
    fn new() -> Self {
        Self { tar: tar::Builder::new(Vec::new()), folders: Vec::new() }
    }

    fn entry(&mut self, name: &str, kind: tar::EntryType, mode: u32, data: &[u8]) -> Result<()> {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(kind);
        header.set_mode(mode);
        header.set_size(data.len() as u64);
        header.set_mtime(now());
        header.set_uid(0);
        header.set_gid(0);
        let names = header.set_username("root").and_then(|()| header.set_groupname("root"));
        names.and_then(|()| self.tar.append_data(&mut header, name, data)).map_err(|e| Error(e.to_string()))
    }

    fn file(&mut self, name: &str, mode: u32, data: &[u8]) -> Result<()> {
        self.entry(name, tar::EntryType::Regular, mode, data)
    }

    fn link(&mut self, name: &str, to: &str) -> Result<()> {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_mode(0o777);
        header.set_size(0);
        header.set_mtime(now());
        header.set_uid(0);
        header.set_gid(0);
        let names = header.set_username("root").and_then(|()| header.set_groupname("root"));
        names.and_then(|()| self.tar.append_link(&mut header, name, to)).map_err(|e| Error(e.to_string()))
    }

    /// The app's old command goes on working, also for the updater of the
    /// version that has it: it starts the new one by that name.
    fn former_command(&mut self, config: &Config) -> Result<()> {
        match &config.formerly {
            Some(former) => self.link(&format!("usr/bin/{}", former.program), &config.program),
            None => Ok(()),
        }
    }

    /// With the folders above it, which package managers want to be told.
    fn installed(&mut self, files: &[Installed]) -> Result<()> {
        for (name, mode, data) in files {
            for (at, _) in name.match_indices('/') {
                let folder = name[..=at].to_owned();
                if !self.folders.contains(&folder) {
                    self.entry(&folder, tar::EntryType::Directory, 0o755, &[])?;
                    self.folders.push(folder);
                }
            }
            self.file(name, *mode, data)?;
        }
        Ok(())
    }

    fn finish(self) -> Result<Vec<u8>> {
        self.tar.into_inner().map_err(|e| Error(e.to_string()))
    }
}

fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gz.write_all(data).and_then(|()| gz.finish()).map_err(|e| Error(e.to_string()))
}

/// Bytes the files take, at the most.
fn size(files: &[Installed]) -> usize {
    files.iter().map(|(_, _, data)| data.len()).sum()
}

/// `Name <address>`; the address is not needed.
fn maintainer<'a>(config: &'a Config, linux: &'a Linux) -> &'a str {
    linux.maintainer.as_ref().unwrap_or(&config.publisher)
}

/// A package for Arch Linux. Its layout: `man PKGBUILD`, `man makepkg`.
fn pacman(config: &Config, linux: &Linux, version: &str, arch: &str, files: &[Installed]) -> Result<Vec<u8>> {
    // pkgver cannot have a "-".
    let version = version.replace('-', "_");
    let mut info = format!(
        "pkgname = {0}\npkgbase = {0}\npkgver = {version}-1\npkgdesc = {1}\nurl = {2}\nbuilddate = {3}\n\
         packager = {4}\nsize = {5}\narch = {arch}\nlicense = {6}\n",
        config.program,
        config.description,
        config.homepage,
        now(),
        maintainer(config, linux),
        size(files),
        config.license,
    );
    for name in ARCH.into_iter().chain(linux.arch_depends.iter().map(String::as_str)) {
        let _ = writeln!(info, "depend = {name}");
    }
    if let Some(former) = &config.formerly {
        for key in ["conflict", "replaces", "provides"] {
            let _ = writeln!(info, "{key} = {}", former.program);
        }
    }
    let mut tar = Tar::new();
    tar.file(".PKGINFO", 0o644, info.as_bytes())?;
    tar.installed(files)?;
    tar.former_command(config)?;
    let level = ruzstd::encoding::CompressionLevel::Fastest;
    Ok(ruzstd::encoding::compress_to_vec(tar.finish()?.as_slice(), level))
}

/// A package for Debian and Ubuntu. Its layout: `man deb`, `man deb-control`.
fn deb(config: &Config, linux: &Linux, version: &str, arch: &str, files: &[Installed]) -> Result<Vec<u8>> {
    // Debian sorts "~" before nothing, as semver does with "-".
    let version = version.replacen('-', "~", 1);
    // Policy: the licence is with the documents.
    let licenses = format!("usr/share/licenses/{}/LICENSE", config.program);
    let copyright = format!("usr/share/doc/{}/copyright", config.program);
    let files: Vec<Installed> = files
        .iter()
        .map(|(n, m, d)| (if *n == licenses { copyright.clone() } else { n.clone() }, *m, d.clone()))
        .collect();
    let depends: Vec<&str> = DEBIAN.into_iter().chain(linux.deb_depends.iter().map(String::as_str)).collect();
    let former = config.formerly.as_ref().map_or(String::new(), |f| {
        ["Conflicts", "Replaces", "Provides"].map(|key| format!("{key}: {}\n", f.program)).concat()
    });
    let control = format!(
        "Package: {}\nVersion: {version}\nArchitecture: {arch}\nMaintainer: {}\nInstalled-Size: {}\n\
         Depends: {}\n{former}Section: utils\nPriority: optional\nHomepage: {}\nDescription: {}\n",
        config.program,
        maintainer(config, linux),
        size(&files).div_ceil(1024),
        depends.join(", "),
        config.homepage,
        config.description,
    );
    let mut tar = Tar::new();
    tar.file("control", 0o644, control.as_bytes())?;
    if linux.rules.is_some() {
        // Arch does this by itself.
        let script = "#!/bin/sh\nset -e\nif [ -d /run/udev ]; then\n    udevadm control --reload || true\n    \
                      udevadm trigger || true\nfi\n";
        tar.file("postinst", 0o755, script.as_bytes())?;
    }
    let control = gzip(&tar.finish()?)?;
    let mut tar = Tar::new();
    tar.installed(&files)?;
    tar.former_command(config)?;
    let data = gzip(&tar.finish()?)?;

    let mut out = b"!<arch>\n".to_vec();
    for (name, data) in
        [("debian-binary", &b"2.0\n"[..]), ("control.tar.gz", &control), ("data.tar.gz", &data)]
    {
        let _ = writeln!(out, "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`", now(), 0, 0, "100644", data.len());
        out.extend(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    Ok(out)
}

// ----- macOS -----

fn plist(config: &Config, mac: &Macos, version: &str) -> String {
    let xml = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n",
    );
    for (key, value) in [
        ("CFBundleName", config.name.as_str()),
        ("CFBundleDisplayName", &config.name),
        ("CFBundleIdentifier", &mac.bundle),
        ("CFBundleExecutable", &config.program),
        ("CFBundleIconFile", &config.program),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleShortVersionString", version),
        ("CFBundleVersion", version),
        ("LSMinimumSystemVersion", "11.0"),
    ] {
        let _ = writeln!(out, "    <key>{key}</key>\n    <string>{}</string>", xml(value));
    }
    out.push_str("    <key>NSHighResolutionCapable</key>\n    <true/>\n</dict>\n</plist>\n");
    out
}

/// The `.app` folder and the other files, in a ZIP archive. On macOS only: it
/// needs the system's tools.
fn mac_app(
    config: &Config,
    mac: &Macos,
    version: &str,
    program: &Path,
    extra: &[(String, PathBuf)],
    out: &Path,
) -> Result<()> {
    let root = out.with_extension("");
    let app = root.join(format!("{}.app", config.name));
    let contents = app.join("Contents");
    let copy = |from: &Path, to: &Path| -> Result<()> {
        let folder = to.parent().unwrap_or(to);
        fs::create_dir_all(folder).map_err(|e| Error::file(folder, e))?;
        // With its mode.
        fs::copy(from, to).map(drop).map_err(|e| Error::file(from, e))
    };
    copy(program, &contents.join("MacOS").join(&config.program))?;
    copy(&config.path(&mac.icon), &contents.join("Resources").join(format!("{}.icns", config.program)))?;
    write(&contents.join("Info.plist"), plist(config, mac, version).as_bytes())?;
    for (name, file) in extra {
        copy(file, &root.join(name))?;
    }
    let run = |command: &mut Command| {
        let name = command.get_program().to_string_lossy().into_owned();
        match command.status() {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(Error(format!("{name}: {s}"))),
            Err(e) => Err(Error(format!("{name}: {e}"))),
        }
    };
    // An ad-hoc signature: Apple silicon runs nothing without one.
    run(Command::new("codesign").args(["--force", "--deep", "--sign", "-"]).arg(&app))?;
    run(Command::new("ditto").args(["-c", "-k", "--keepParent"]).arg(&root).arg(out))?;
    fs::remove_dir_all(&root).map_err(|e| Error::file(&root, e))
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn app(name: &str) -> (Folder, Config) {
        let folder = std::env::temp_dir().join(format!("tidy-pack-{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join("app")).unwrap();
        fs::create_dir_all(folder.join("extra").join("deep")).unwrap();
        for (file, text) in [
            ("tidy.toml", TOML),
            ("app/Cargo.toml", "[package]\nname = \"some-app\"\nversion = \"1.2.3\"\n"),
            ("app/Cargo.lock", "version = 4\n\n[[package]]\nname = \"some-app\"\nversion = \"1.2.3\"\n"),
            ("CHANGELOG.md", "# Changes\n\n## Unreleased\n\n- Better\n"),
            ("LICENSE", "Be nice."),
            ("icon.svg", "<svg/>"),
            ("60-some-app.rules", "rule"),
            ("extra/deep/a.txt", "a"),
            ("some-app", "program"),
            ("some-app.exe", "program"),
        ] {
            fs::write(folder.join(file), text).unwrap();
        }
        let config = Config::read(&folder).unwrap();
        (Folder(folder), config)
    }

    const TOML: &str = r#"
name = "Some App"
program = "some-app"
description = "Does something"
publisher = "somebody"
homepage = "https://example.com"
license = "MIT"
license_file = "LICENSE"
manifest = "app/Cargo.toml"
files = ["CHANGELOG.md", "extra"]
[windows]
id = "SomeApp"
icon = "icon.ico"
[linux]
icon = "icon.svg"
rules = "60-some-app.rules"
categories = ["Utility"]
arch_depends = ["systemd-libs"]
deb_depends = ["libudev1"]
"#;

    fn entries(tar: &[u8]) -> Vec<(String, u32)> {
        let mut tar = tar::Archive::new(tar);
        let entry = |e: std::io::Result<tar::Entry<&[u8]>>| {
            let e = e.unwrap();
            (e.path_bytes().escape_ascii().to_string(), e.header().mode().unwrap())
        };
        tar.entries().unwrap().map(entry).collect()
    }

    fn unzip(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(data).read_to_end(&mut out).unwrap();
        out
    }

    #[test]
    fn linux_packages() {
        let (folder, config) = app("linux");
        let out = folder.0.join("dist");
        let names = pack(&config, "x86_64-unknown-linux-gnu", &folder.0, &out, None).unwrap();
        assert_eq!(
            names,
            [
                "some-app-1.2.3-1-x86_64.pkg.tar.zst",
                "some-app_1.2.3_amd64.deb",
                "some-app-1.2.3-linux-x64.tar.gz"
            ]
        );

        let mut arch = Vec::new();
        let packed = fs::read(out.join(&names[0])).unwrap();
        let mut zstd = ruzstd::decoding::StreamingDecoder::new(packed.as_slice()).unwrap();
        zstd.read_to_end(&mut arch).unwrap();
        let there = entries(&arch);
        assert_eq!(there[0].0, ".PKGINFO");
        assert_eq!(there[1], ("usr/".into(), 0o755));
        for file in [
            ("usr/bin/some-app", 0o755),
            ("usr/share/applications/some-app.desktop", 0o644),
            ("usr/lib/udev/rules.d/60-some-app.rules", 0o644),
            ("usr/share/doc/some-app/extra/deep/a.txt", 0o644),
            ("usr/share/licenses/some-app/LICENSE", 0o644),
        ] {
            assert!(there.contains(&(file.0.into(), file.1)), "{file:?} {there:?}");
        }
        let info = String::from_utf8_lossy(&arch);
        assert!(info.contains("pkgver = 1.2.3-1\n") && info.contains("depend = systemd-libs\n"));
        assert!(info.contains("Exec=some-app\n") && info.contains("Categories=Utility;\n"));

        let deb = fs::read(out.join(&names[1])).unwrap();
        assert!(deb.starts_with(b"!<arch>\ndebian-binary   "));
        assert_eq!(&deb[66..72], b"`\n2.0\n");
        // Two more files follow, each at an even place.
        let mut at = 72;
        let mut parts = Vec::new();
        while at < deb.len() {
            let header = std::str::from_utf8(&deb[at..at + 60]).unwrap();
            let len: usize = header[48..58].trim().parse().unwrap();
            parts.push(unzip(&deb[at + 60..at + 60 + len]));
            at += 60 + len.next_multiple_of(2);
        }
        let control = String::from_utf8_lossy(&parts[0]);
        assert!(control.contains("Version: 1.2.3\n") && control.contains(", libudev1\n"));
        assert!(entries(&parts[0]).contains(&("postinst".into(), 0o755)));
        let there = entries(&parts[1]);
        assert!(there.contains(&("usr/share/doc/some-app/copyright".into(), 0o644)), "{there:?}");

        let there = entries(&unzip(&fs::read(out.join(&names[2])).unwrap()));
        assert!(there.contains(&("some-app-1.2.3-linux-x64/some-app".into(), 0o755)), "{there:?}");
    }

    #[test]
    fn a_renamed_app() {
        let (folder, _) = app("renamed");
        let toml = format!("{TOML}[formerly]\nname = \"Old App\"\nprogram = \"old-app\"\n");
        fs::write(folder.0.join("tidy.toml"), toml).unwrap();
        let config = Config::read(&folder.0).unwrap();
        let out = folder.0.join("dist");
        let names = pack(&config, "x86_64-unknown-linux-gnu", &folder.0, &out, None).unwrap();

        let mut arch = Vec::new();
        let packed = fs::read(out.join(&names[0])).unwrap();
        ruzstd::decoding::StreamingDecoder::new(packed.as_slice()).unwrap().read_to_end(&mut arch).unwrap();
        let info = String::from_utf8_lossy(&arch);
        for line in ["conflict = old-app\n", "replaces = old-app\n", "provides = old-app\n"] {
            assert!(info.contains(line), "{line}");
        }
        assert!(entries(&arch).contains(&("usr/bin/old-app".into(), 0o777)));

        let deb = fs::read(out.join(&names[1])).unwrap();
        // The control file is the first of the two archives in it.
        let len: usize = std::str::from_utf8(&deb[72 + 48..72 + 58]).unwrap().trim().parse().unwrap();
        let control = unzip(&deb[132..132 + len]);
        let control = String::from_utf8_lossy(&control);
        assert!(control.contains("\nConflicts: old-app\nReplaces: old-app\nProvides: old-app\nSection:"));

        // Where the updater of the old version finds it: by its name, in any folder.
        let there = entries(&unzip(&fs::read(out.join(&names[2])).unwrap()));
        let old = "some-app-1.2.3-linux-x64/for-older-versions/old-app";
        assert!(there.contains(&(old.into(), 0o755)), "{there:?}");
        let names = pack(&config, "x86_64-pc-windows-msvc", &folder.0, &out, None).unwrap();
        let zip = zip::ZipArchive::new(fs::File::open(out.join(&names[0])).unwrap()).unwrap();
        let old = "some-app-1.2.3-windows-x64/for-older-versions/old-app.exe";
        assert!(zip.file_names().any(|n| n.unwrap() == old));
    }

    #[test]
    fn windows_archive() {
        let (folder, config) = app("windows");
        let names = pack(&config, "aarch64-pc-windows-msvc", &folder.0, &folder.0, None).unwrap();
        assert_eq!(names, ["some-app-1.2.3-windows-arm64.zip"]);
        let zip = fs::File::open(folder.0.join(&names[0])).unwrap();
        let zip = zip::ZipArchive::new(zip).unwrap();
        let mut there: Vec<_> =
            zip.file_names().map(|n| n.unwrap().split_once('/').unwrap().1.to_owned()).collect();
        there.sort();
        assert_eq!(there, ["CHANGELOG.md", "extra/deep/a.txt", "some-app.exe"]);
    }

    #[test]
    fn a_release() {
        let (folder, config) = app("release");
        assert_eq!(crate::bump(&config, "minor", "2026-12-22").unwrap(), "1.3.0");
        assert_eq!(config.version().unwrap().to_string(), "1.3.0");
        let read = |f: &str| fs::read_to_string(folder.0.join(f)).unwrap();
        assert!(read("app/Cargo.lock").contains("\nversion = \"1.3.0\""));
        assert!(read("CHANGELOG.md").contains("## Unreleased\n\n## v1.3.0 (2026-12-22)\n\n- Better"));
        // Again, after something went wrong: nothing changes.
        assert_eq!(crate::bump(&config, "none", "2026-12-23").unwrap(), "1.3.0");
        assert_eq!(read("CHANGELOG.md").matches("v1.3.0").count(), 1);
        assert!(crate::bump(&config, "huge", "").is_err());

        let out = folder.0.join("dist");
        pack(&config, "x86_64-unknown-linux-gnu", &folder.0, &out, None).unwrap();
        let notes = crate::finish(&config, &out).unwrap();
        assert!(notes.starts_with("- Better\n\n### Downloads"), "{notes}");
        assert_eq!(notes.matches("| `some-app").count(), 3);
        let sums = fs::read_to_string(out.join("SHA256SUMS")).unwrap();
        assert_eq!(sums.lines().count(), 3);
        assert!(sums.lines().all(|l| l.split_once("  ").is_some_and(|(sum, _)| sum.len() == 64)));
    }

    #[test]
    fn bad_names_are_refused() {
        let (folder, _) = app("names");
        for (from, to) in [
            ("program = \"some-app\"", "program = \"Some App\""),
            ("id = \"SomeApp\"", "id = \"a\\\\b\""),
            ("name = \"Some App\"", "name = \"a\\nb\""),
            ("[linux]", "[linux]\ntypo = 1"),
            ("[linux]", "[formerly]\nname = \"Old\"\nprogram = \"some-app\"\n[linux]"),
        ] {
            fs::write(folder.0.join("tidy.toml"), TOML.replacen(from, to, 1)).unwrap();
            assert!(Config::read(&folder.0).is_err(), "{to}");
        }
    }
}
