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
        let Ok(program) = std::env::current_exe() else { return false };
        let there = CURRENT_USER.open(list).and_then(|k| k.get_string(name));
        // An odd first byte is "off".
        let state = CURRENT_USER.open(approved).and_then(|k| k.get_value(name));
        let off = state.is_ok_and(|v| v.first().is_some_and(|b| b % 2 == 1));
        !off && there.is_ok_and(|c| is_own(&c, &program))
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
            CURRENT_USER.remove_tree(&own).unwrap();
        }
    }
}
