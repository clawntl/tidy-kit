use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::*;

/// Files as CAN Bench 0.3.9 and OpenPeriph 0.6.6 name them, and as others do.
const CAN_BENCH: &[&str] = &[
    "SHA256SUMS.txt",
    "can-bench-0.3.9-1-x86_64.pkg.tar.zst",
    "can-bench-0.3.9-linux-x64.tar.gz",
    "can-bench-0.3.9-macos-arm64.zip",
    "can-bench-0.3.9-macos-x64.zip",
    "can-bench-0.3.9-windows-x64-setup.exe",
    "can-bench-0.3.9-windows-x64.zip",
];
const OPENPERIPH: &[&str] = &[
    "openperiph-0.6.6-1-x86_64.pkg.tar.zst",
    "openperiph-linux-x64",
    "openperiph-setup-x64.exe",
    "openperiph.exe",
    "SHA256SUMS",
];
/// As `tidy-pack` names them.
const TIDY: &[&str] = &[
    "app-1.2.3-1-x86_64.pkg.tar.zst",
    "app-1.2.3-linux-x64.tar.gz",
    "app-1.2.3-macos-arm64.zip",
    "app-1.2.3-macos-x64.zip",
    "app-1.2.3-windows-x64-setup.exe",
    "app-1.2.3-windows-x64.zip",
    "app_1.2.3_amd64.deb",
    "SHA256SUMS",
];
const TOOL: &[&str] = &[
    "firmware-windows-x86_64.zip",
    "source.zip",
    "tool-1.0-aarch64.AppImage",
    "tool-1.0-x86_64.AppImage",
    "tool-1.0.src.rpm",
    "tool-1.0.x86_64.rpm",
    "tool-aarch64-unknown-linux-gnu.tar.gz",
    "tool-universal.dmg",
    "tool-x86_64-apple-darwin.tar.gz",
    "tool-x86_64-pc-windows-msvc.zip",
    "tool-x86_64-pc-windows-msvc.zip.sha256",
    "tool-x86_64-unknown-linux-gnu.tar.gz",
    "tool-x86_64.msi",
    "tool_1.0_amd64.deb",
    "tool_1.0_arm64.deb",
];

fn release(tag: &str, files: &[&str]) -> Release {
    let asset = |name: &&str| Asset {
        name: (*name).into(),
        url: String::new(),
        size: 1,
        sha256: Some(String::new()),
    };
    Release {
        tag: tag.into(),
        version: release::version(tag, "tool"),
        preview: false,
        date: String::new(),
        notes: String::new(),
        page: String::new(),
        assets: files.iter().map(asset).collect(),
    }
}

#[test]
fn the_file_for_each_installation() {
    let pick = |files: &[&str], app: &str, kind: Kind, system: &str, machine: &str| {
        let r = release("v1", files);
        install::asset(&kind, system, machine, &r, app).map(|a| a.name.clone()).unwrap_or_default()
    };
    let app = || Kind::MacApp("/Applications/X.app".into());
    let image = || Kind::AppImage("x".into());
    let (x64, arm) = ("x86_64", "aarch64");

    let can = |kind, system, machine| pick(CAN_BENCH, "can-bench", kind, system, machine);
    assert_eq!(can(Kind::Setup, "windows", x64), "can-bench-0.3.9-windows-x64-setup.exe");
    assert_eq!(can(Kind::Portable, "windows", x64), "can-bench-0.3.9-windows-x64.zip");
    assert_eq!(can(Kind::Portable, "windows", arm), "can-bench-0.3.9-windows-x64.zip");
    assert_eq!(can(Kind::Pacman, "linux", x64), "can-bench-0.3.9-1-x86_64.pkg.tar.zst");
    assert_eq!(can(Kind::Portable, "linux", x64), "can-bench-0.3.9-linux-x64.tar.gz");
    assert_eq!(can(Kind::Portable, "linux", arm), "");
    assert_eq!(can(app(), "macos", arm), "can-bench-0.3.9-macos-arm64.zip");
    assert_eq!(can(app(), "macos", x64), "can-bench-0.3.9-macos-x64.zip");
    assert_eq!(can(Kind::Deb, "linux", x64), "");

    let open = |kind, system| pick(OPENPERIPH, "openperiph", kind, system, x64);
    assert_eq!(open(Kind::Setup, "windows"), "openperiph-setup-x64.exe");
    assert_eq!(open(Kind::Portable, "windows"), "openperiph.exe");
    assert_eq!(open(Kind::Portable, "linux"), "openperiph-linux-x64");

    let tidy = |kind, system, machine| pick(TIDY, "app", kind, system, machine);
    assert_eq!(tidy(Kind::Setup, "windows", x64), "app-1.2.3-windows-x64-setup.exe");
    assert_eq!(tidy(Kind::Portable, "windows", x64), "app-1.2.3-windows-x64.zip");
    assert_eq!(tidy(Kind::Pacman, "linux", x64), "app-1.2.3-1-x86_64.pkg.tar.zst");
    assert_eq!(tidy(Kind::Deb, "linux", x64), "app_1.2.3_amd64.deb");
    assert_eq!(tidy(Kind::Portable, "linux", x64), "app-1.2.3-linux-x64.tar.gz");
    assert_eq!(tidy(app(), "macos", arm), "app-1.2.3-macos-arm64.zip");

    let tool = |kind, system, machine| pick(TOOL, "tool", kind, system, machine);
    assert_eq!(tool(Kind::Msi, "windows", x64), "tool-x86_64.msi");
    assert_eq!(tool(Kind::Portable, "windows", x64), "tool-x86_64-pc-windows-msvc.zip");
    assert_eq!(tool(Kind::Portable, "linux", arm), "tool-aarch64-unknown-linux-gnu.tar.gz");
    assert_eq!(tool(Kind::Portable, "macos", arm), "tool-x86_64-apple-darwin.tar.gz");
    assert_eq!(tool(Kind::Deb, "linux", x64), "tool_1.0_amd64.deb");
    assert_eq!(tool(Kind::Deb, "linux", arm), "tool_1.0_arm64.deb");
    assert_eq!(tool(Kind::Rpm, "linux", x64), "tool-1.0.x86_64.rpm");
    assert_eq!(tool(image(), "linux", arm), "tool-1.0-aarch64.AppImage");
    assert_eq!(tool(app(), "macos", arm), "tool-universal.dmg");
}

#[test]
fn versions_in_tags() {
    let v = |tag| release::version(tag, "my-app").map(|v| v.to_string()).unwrap_or_default();
    assert_eq!(v("v1.2.3"), "1.2.3");
    assert_eq!(v("1.2"), "1.2.0");
    assert_eq!(v("My-App-v1.2.0-beta.1"), "1.2.0-beta.1");
    assert_eq!(v("v2.0-rc.1"), "2.0.0-rc.1");
    assert_eq!(v("test-feature-settings-ui"), "");
    assert_eq!(v("nightly"), "");
    assert_eq!(v("1.2.3.4"), "");
}

#[test]
fn stable_and_preview() {
    let mut u = Updater::at(App::new("me/tool", "tool", "1.9.0"), "tool".into(), Kind::Msi);
    let mut add = |tag: &str, preview: bool, files: &[&str]| {
        let mut r = release(tag, files);
        r.preview = preview;
        u.releases.push(r);
    };
    let msi = &["tool-x64.msi"][..];
    add("test-something", true, msi);
    add("v1.8.0", false, msi);
    add("v1.10.0-beta.10", true, msi);
    add("v1.10.0-beta.9", true, msi);
    // Its files are still on their way.
    add("v2.0.0", false, &[]);
    let tag = |r: Option<&Release>| r.map(|r| r.tag.clone());
    assert_eq!(tag(u.available(false)), None);
    if std::env::consts::ARCH != "x86" {
        assert_eq!(tag(u.available(true)).as_deref(), Some("v1.10.0-beta.10"));
        u.releases.push(release("v1.9.1", msi));
        assert_eq!(tag(u.available(false)).as_deref(), Some("v1.9.1"));
    }
    assert!(u.is_older(&u.releases[1]) && !u.is_older(&u.releases[0]));
}

#[test]
fn commands_for_packages() {
    let words = |kind, older, there: &str| install::package_command(&kind, older, |p| p == there).join(" ");
    assert_eq!(words(Kind::Pacman, true, ""), "pacman -U --noconfirm");
    assert_eq!(words(Kind::Deb, false, ""), "apt-get install -y --allow-downgrades");
    assert_eq!(words(Kind::Rpm, false, "dnf"), "dnf install -y --nogpgcheck");
    assert!(words(Kind::Rpm, false, "zypper").starts_with("zypper"));
    assert_eq!(words(Kind::Rpm, true, "dnf"), "rpm -U --oldpackage");
}

#[test]
fn checksums_in_a_file() {
    let sum = "A".repeat(64);
    let text = format!("short  tool.zip\n{sum} *tool.zip\n{} x.zip\n", "b".repeat(64));
    assert_eq!(net::sum_of(&text, "tool.zip"), Some("a".repeat(64)));
    assert_eq!(net::sum_of(&text, "other.zip"), None);
}

// ----- the whole way, with a server of our own -----

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("tidy-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sha256(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Answers each request with the file at its path. Gives its address.
fn serve(files: impl FnOnce(&str) -> Vec<(String, Vec<u8>)>) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    let files = files(&address);
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
            let path = first.split(' ').nth(1).unwrap();
            let file = files.iter().find(|f| f.0 == path);
            let (status, body) = file.map_or(("404 Not Found", &[][..]), |f| ("200 OK", &f.1));
            let head =
                format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body));
        }
    });
    address
}

fn wait(u: &mut Updater) -> Progress {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while u.busy() {
        assert!(std::time::Instant::now() < end, "{:?}", u.progress());
        u.poll();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    u.progress().clone()
}

fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), Default::default()));
    for (path, data) in files {
        let mut head = tar::Header::new_gnu();
        head.set_size(data.len() as u64);
        head.set_mode(0o755);
        tar.append_data(&mut head, path, *data).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, data) in files {
        zip.start_file(*path, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A server with one release that has this file.
fn release_server(name: &str, data: Vec<u8>, digest: Option<String>, sums: Option<String>) -> String {
    let name = name.to_owned();
    serve(move |address| {
        let digest = digest.map_or("null".into(), |d| format!("\"sha256:{d}\""));
        let mut assets = format!(
            r#"{{"name":"{name}","browser_download_url":"{address}/file","size":{},"digest":{digest}}}"#,
            data.len()
        );
        if sums.is_some() {
            assets += &format!(
                r#",{{"name":"SHA256SUMS","browser_download_url":"{address}/sums","size":1,"digest":null}}"#
            );
        }
        let json = format!(
            r#"[{{"tag_name":"v3.0.0","draft":true,"html_url":"","assets":[]}},
                {{"tag_name":"v2.0.0","prerelease":false,"published_at":"2026-12-20T10:00:00Z",
                  "body":"New","html_url":"https://github.com/me/tool","assets":[{assets}]}}]"#
        );
        vec![
            ("/repos/me/tool/releases?per_page=100".into(), json.into_bytes()),
            ("/file".into(), data),
            ("/sums".into(), sums.unwrap_or_default().into_bytes()),
        ]
    })
}

fn portable(folder: &Path, api: String) -> Updater {
    let program = format!("tool{}", std::env::consts::EXE_SUFFIX);
    std::fs::write(folder.join(&program), "old").unwrap();
    std::fs::write(folder.join("part.dll"), "old part").unwrap();
    let mut app = App::new("me/tool", "tool", "1.0.0");
    app.files = vec!["part.dll".into(), "missing.dll".into()];
    app.api = api;
    Updater::at(app, folder.join(program), Kind::Portable)
}

/// An archive as this system gets it.
fn archive() -> (String, Vec<u8>) {
    let program = format!("tool-2.0.0/tool{}", std::env::consts::EXE_SUFFIX);
    let deeper = format!("tool-2.0.0/docs/tool{}", std::env::consts::EXE_SUFFIX);
    let files: &[(&str, &[u8])] =
        &[(&deeper, b"no"), (&program, b"new"), ("tool-2.0.0/part.dll", b"new part"), ("other", b"no")];
    let system = std::env::consts::OS;
    match system {
        "linux" => (format!("tool-{system}.tar.gz"), tar_gz(files)),
        _ => (format!("tool-{system}.zip"), zip_of(files)),
    }
}

#[test]
fn a_portable_app_is_replaced() {
    let folder = Folder::new("portable");
    let (name, data) = archive();
    let sum = sha256(&data);
    let mut u = portable(&folder.0, release_server(&name, data, Some(sum), None));
    u.check(|| ());
    assert_eq!(wait(&mut u), Progress::Idle);
    assert_eq!(u.releases().len(), 1, "no drafts");
    let r = u.available(false).unwrap().clone();
    assert_eq!((r.name(), r.date.as_str()), ("2.0.0".into(), "2026-12-20"));
    u.install(&r.tag, || ());
    assert_eq!(wait(&mut u), Progress::Installed);
    let read = |name: &str| std::fs::read_to_string(folder.0.join(name)).unwrap();
    assert_eq!(read(&format!("tool{}", std::env::consts::EXE_SUFFIX)), "new");
    assert_eq!(read("part.dll"), "new part");
    // Nothing else is left.
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 2);
}

#[test]
fn a_damaged_download_changes_nothing() {
    let (name, data) = archive();
    let wrong = format!("{}  {name}\n", sha256(b"something else"));
    for (case, digest, sums) in
        [("digest", Some(sha256(b"x")), None), ("sums", None, Some(wrong)), ("none", None, None)]
    {
        let folder = Folder::new(case);
        let mut u = portable(&folder.0, release_server(&name, data.clone(), digest, sums));
        u.check(|| ());
        wait(&mut u);
        u.install("v2.0.0", || ());
        let end = wait(&mut u);
        assert!(matches!(end, Progress::Failed(_)), "{case}: {end:?}");
        let program = folder.0.join(format!("tool{}", std::env::consts::EXE_SUFFIX));
        assert_eq!(std::fs::read_to_string(program).unwrap(), "old");
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 2);
    }
}

#[cfg(windows)]
#[test]
fn an_uninstaller_means_an_installer() {
    let folder = Folder::new("kind");
    let exe = folder.0.join("can-bench.exe");
    assert_eq!(Kind::of(&exe), Kind::Portable);
    for name in ["uninstall.exe", "unins000.exe"] {
        let file = folder.0.join(name);
        std::fs::write(&file, "").unwrap();
        assert_eq!(Kind::of(&exe), Kind::Setup, "{name}");
        std::fs::remove_file(file).unwrap();
    }
}

#[test]
fn a_repository_without_releases() {
    let folder = Folder::new("empty");
    let mut u = portable(&folder.0, serve(|_| Vec::new()));
    u.check(|| ());
    let Progress::Failed(e) = wait(&mut u) else { panic!() };
    assert_eq!(e.to_string(), "There are no published releases of me/tool.");
}

#[test]
fn all_files_or_none() {
    let folder = Folder::new("swap");
    let (a, b) = (folder.0.join("a"), folder.0.join("b"));
    std::fs::write(&a, "old").unwrap();
    // A folder with something in it is not replaced by a file: its old name
    // is taken by another one.
    std::fs::write(&b, "old").unwrap();
    std::fs::create_dir_all(folder.0.join("b.old/full")).unwrap();
    assert!(files::swap(vec![(a.clone(), b"new".into()), (b.clone(), b"new".into())]).is_err());
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "old");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "old");
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 3);
}

/// The systems the package managers are tested on, in CI.
#[cfg(target_os = "linux")]
#[test]
fn packages_are_recognised() {
    let kind = Kind::of(&Path::new("/usr/bin/tar").canonicalize().unwrap());
    let system = std::fs::read_to_string("/etc/os-release").unwrap();
    if system.contains("ID=arch") {
        assert_eq!(kind, Kind::Pacman);
    } else if system.contains("ID=debian") || system.contains("ID=ubuntu") {
        assert_eq!(kind, Kind::Deb);
    } else if system.contains("ID=fedora") {
        assert_eq!(kind, Kind::Rpm);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_mac_app_is_replaced() {
    use std::process::Command;
    let folder = Folder::new("mac");
    let app = folder.0.join("Tool.app");
    let fill = |app: &Path, text: &str| {
        let programs = app.join("Contents/MacOS");
        std::fs::create_dir_all(&programs).unwrap();
        std::fs::write(programs.join("tool"), text).unwrap();
        let link = app.join("Contents/link");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink("MacOS/tool", link).unwrap();
    };
    let source = folder.0.join("source");
    let run = |program: &str, args: &[&str]| {
        let done = Command::new(program).current_dir(&folder.0).args(args).status().unwrap();
        assert!(done.success(), "{program}");
    };
    fill(&source.join("Tool.app"), "zip");
    run("ditto", &["-c", "-k", "--keepParent", "source/Tool.app", "tool-macos.zip"]);
    fill(&source.join("Tool.app"), "dmg");
    run("hdiutil", &["create", "-srcfolder", "source", "-volname", "Tool", "tool.dmg"]);
    for (file, text) in [("tool-macos.zip", "zip"), ("tool.dmg", "dmg")] {
        fill(&app, "old");
        files::replace_mac_app(&app, &folder.0.join(file)).unwrap();
        assert_eq!(std::fs::read_to_string(app.join("Contents/link")).unwrap(), text);
        assert!(!folder.0.join("Tool.app.old").exists());
    }
    let kind = Kind::of(&app.join("Contents/MacOS/tool"));
    assert_eq!(kind, Kind::MacApp(app));
}

/// Reads the list only: `cargo test -p tidy-update -- --ignored`.
#[test]
#[ignore = "asks GitHub"]
fn a_real_repository() {
    let app = App::new("clawntl/can-bench", "can-bench", "0.3.0");
    let mut u = Updater::at(app, "can-bench".into(), Kind::Portable);
    u.check(|| ());
    assert_eq!(wait(&mut u), Progress::Idle);
    let r = u.available(false).unwrap();
    assert!(u.asset(r).unwrap().sha256.is_some());
}

#[test]
fn the_next_look() {
    let folder = Folder::new("due");
    let mut u = portable(&folder.0, release_server("x", Vec::new(), None, None));
    assert_eq!(u.due(), Some(Duration::ZERO));
    u.check(|| ());
    assert_eq!(u.due(), None);
    wait(&mut u);
    let next = u.due().unwrap();
    assert!(next <= EVERY && next > EVERY - Duration::from_secs(60), "{next:?}");
    // Sooner after one that failed.
    u.app.api = "http://127.0.0.1:1".into();
    u.check(|| ());
    assert!(matches!(wait(&mut u), Progress::Failed(_)));
    assert!(u.due().unwrap() <= SOON);
    // The list from before is still there.
    assert_eq!(u.releases().len(), 1);
}

#[test]
fn a_watch_tells_of_news_once() {
    let folder = Folder::new("watch");
    let (name, data) = archive();
    let u = portable(&folder.0, release_server(&name, data, None, None));
    let (tell, hear) = std::sync::mpsc::channel();
    let wanted = |automatic| Wanted { automatic, preview: false };
    // Again and again, as fast as it goes.
    let every = Duration::from_millis(20);
    let watch = Watch::with(u, wanted(false), every, move |r| {
        let _ = tell.send(r.map(|r| r.tag.clone()));
    });
    let long = Duration::from_secs(30);
    assert!(hear.recv_timeout(Duration::from_millis(100)).is_err());
    watch.want(wanted(true));
    assert_eq!(hear.recv_timeout(long).unwrap().as_deref(), Some("v2.0.0"));
    assert!(hear.recv_timeout(Duration::from_millis(200)).is_err());
    watch.want(wanted(false));
    assert_eq!(hear.recv_timeout(long).unwrap(), None);
    // Its thread ends.
    drop(watch);
    assert!(matches!(hear.recv_timeout(long), Err(std::sync::mpsc::RecvTimeoutError::Disconnected)));
}
