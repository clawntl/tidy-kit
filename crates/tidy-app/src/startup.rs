//! Starting with Windows, for the user who is signed in.
//!
//! Windows' own list is the only place where this is written down, so what the
//! app shows is always right, also after a change in Windows' settings. The
//! uninstaller of `tidy-setup` takes the entry out.

use std::io;

/// Whether there is such a list. Only on Windows so far.
pub const AVAILABLE: bool = cfg!(windows);

/// Whether this program starts when the user signs in. `name` is the entry's,
/// which Windows shows if the program has none.
pub fn is_on(name: &str) -> bool {
    #[cfg(windows)]
    return windows::is_on(windows::LIST, windows::APPROVED, name);
    #[cfg(not(windows))]
    {
        let _ = name;
        false
    }
}

/// Has this program start when the user signs in, with these options, or not.
pub fn set(name: &str, options: &str, on: bool) -> io::Result<()> {
    #[cfg(windows)]
    return windows::set(windows::LIST, windows::APPROVED, name, options, on);
    #[cfg(not(windows))]
    {
        let _ = (name, options, on);
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// For an app that was renamed: if its program with the old name was to start
/// when the user signs in, this one does from now on. `former` is the old name
/// of the entry, `program` that of the file, without `.exe`. Call it when the
/// app starts; it does nothing if there is no such entry.
pub fn renamed(former: &str, program: &str, name: &str, options: &str) -> io::Result<()> {
    #[cfg(windows)]
    return windows::renamed(windows::LIST, windows::APPROVED, former, program, name, options);
    #[cfg(not(windows))]
    {
        let _ = (former, program, name, options);
        Ok(())
    }
}

#[cfg(windows)]
mod windows {
    use std::io;
    use std::path::Path;

    use windows_registry::CURRENT_USER;

    pub const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// What the user has switched off in Windows' settings.
    pub const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    fn command(program: &Path, options: &str) -> String {
        format!("\"{}\" {options}", program.display()).trim_end().into()
    }

    /// Whether a command starts this program, with any options.
    fn is_own(command: &str, program: &Path) -> bool {
        let named = command.strip_prefix('"').and_then(|c| c.split_once('"')).map(|c| c.0);
        named.is_some_and(|n| n.eq_ignore_ascii_case(&program.to_string_lossy()))
    }

    pub fn is_on(list: &str, approved: &str, name: &str) -> bool {
        std::env::current_exe().is_ok_and(|program| is_on_for(list, approved, name, &program))
    }

    fn is_on_for(list: &str, approved: &str, name: &str, program: &Path) -> bool {
        let there = CURRENT_USER.open(list).and_then(|k| k.get_string(name));
        // An odd first byte is "off".
        let state = CURRENT_USER.open(approved).and_then(|k| k.get_value(name));
        let off = state.is_ok_and(|v| v.first().is_some_and(|b| b % 2 == 1));
        !off && there.is_ok_and(|c| is_own(&c, program))
    }

    pub fn renamed(
        list: &str,
        approved: &str,
        former: &str,
        program: &str,
        name: &str,
        options: &str,
    ) -> io::Result<()> {
        // Only the one that this program has taken the place of, not another
        // copy that is still there.
        let old = std::env::current_exe()?.with_file_name(format!("{program}.exe"));
        let there = CURRENT_USER.open(list).and_then(|k| k.get_string(former));
        if old.exists() || !there.is_ok_and(|c| is_own(&c, &old)) {
            return Ok(());
        }
        let on = is_on_for(list, approved, former, &old);
        set(list, approved, former, "", false)?;
        if on { set(list, approved, name, options, true) } else { Ok(()) }
    }

    pub fn set(list: &str, approved: &str, name: &str, options: &str, on: bool) -> io::Result<()> {
        let key = CURRENT_USER.create(list)?;
        if on {
            key.set_string(name, command(&std::env::current_exe()?, options))?;
        } else if key.get_type(name).is_ok() {
            key.remove_value(name)?;
        }
        // Chosen here last, so what was chosen there before no longer counts.
        if let Ok(key) = CURRENT_USER.options().read().write().open(approved) {
            let _ = key.remove_value(name);
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_command_and_back() {
            let program = Path::new(r"C:\Program Files\App\app.exe");
            assert_eq!(command(program, "--tray"), r#""C:\Program Files\App\app.exe" --tray"#);
            assert_eq!(command(program, ""), r#""C:\Program Files\App\app.exe""#);
            assert!(is_own(r#""c:\program files\app\APP.exe" --other"#, program));
            assert!(!is_own(r#""C:\Other\app.exe" --tray"#, program) && !is_own("app.exe", program));
        }

        /// In a key of its own, not in Windows' list.
        #[test]
        fn on_and_off() {
            let own = format!(r"Software\tidy-app-test-{}", std::process::id());
            let (list, approved) = (format!(r"{own}\Run"), format!(r"{own}\Approved"));
            let now = || is_on(&list, &approved, "Test");
            assert!(!now());
            set(&list, &approved, "Test", "", false).unwrap();
            set(&list, &approved, "Test", "--tray", true).unwrap();
            assert!(now());
            // Switched off in Windows' settings, then on again in the app.
            let state = CURRENT_USER.create(&approved).unwrap();
            state.set_bytes("Test", windows_registry::Type::Bytes, &[3, 0, 0, 0]).unwrap();
            assert!(!now());
            set(&list, &approved, "Test", "--tray", true).unwrap();
            assert!(now());
            set(&list, &approved, "Test", "--tray", false).unwrap();
            assert!(!now());

            // The entry of the program's old name.
            let old = std::env::current_exe().unwrap().with_file_name("old-name.exe");
            let run = CURRENT_USER.create(&list).unwrap();
            let rename = || renamed(&list, &approved, "Old", "old-name", "Test", "--tray").unwrap();
            rename();
            assert!(!now(), "there was none");
            run.set_string("Old", r#""C:\Other\old-name.exe" --tray"#).unwrap();
            rename();
            assert!(!now() && run.get_string("Old").is_ok(), "another copy's");
            run.set_string("Old", command(&old, "--tray")).unwrap();
            state.set_bytes("Old", windows_registry::Type::Bytes, &[3, 0, 0, 0]).unwrap();
            rename();
            assert!(!now() && run.get_string("Old").is_err(), "it was switched off");
            run.set_string("Old", command(&old, "--tray")).unwrap();
            rename();
            assert!(now() && run.get_string("Old").is_err());
            CURRENT_USER.remove_tree(&own).unwrap();
        }
    }
}
