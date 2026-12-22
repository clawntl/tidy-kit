//! What the installer has to ask Windows for. The only module with `unsafe`;
//! every block says why it is sound.
#![allow(unsafe_code)]

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    IPersistFile,
};
use windows::Win32::System::LibraryLoader::{
    FindResourceW, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadResource, LockResource, SetDefaultDllDirectories,
    SizeofResource,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, INFINITE, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_ProgramFiles,
    FOLDERID_Programs, FOLDERID_PublicDesktop, FOLDERID_RoamingAppData, FOLDERID_System,
    FOLDERID_UserProgramFiles, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
    IShellLinkW, IsUserAnAdmin, KF_FLAG_DONT_VERIFY, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    SHGetKnownFolderPath, SIGDN_FILESYSPATH, ShellExecuteExW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, IDYES, MB_ICONERROR, MB_ICONQUESTION, MB_YESNO, MessageBoxW, SMTO_ABORTIFHUNG,
    SW_SHOWNORMAL, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, w};

/// Loads libraries only from Windows' own folder, not from the downloads.
pub fn safe_libraries() {
    // SAFETY: takes a flag only.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

/// What `tidy-pack` has put into this program.
pub fn resource(name: &str) -> Option<&'static [u8]> {
    const RT_RCDATA: PCWSTR = PCWSTR(10 as *const u16);
    let name = HSTRING::from(name);
    // SAFETY: `name` ends with a zero. The resource is part of the program's
    // own image, which stays in memory and unchanged until it ends.
    unsafe {
        let found = FindResourceW(None, &name, RT_RCDATA);
        if found.is_invalid() {
            return None;
        }
        let len = SizeofResource(None, found) as usize;
        let data = LockResource(LoadResource(None, found).ok()?);
        (!data.is_null()).then(|| std::slice::from_raw_parts(data.cast::<u8>(), len))
    }
}

/// A folder of Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    Programs {
        all_users: bool,
    },
    StartMenu {
        all_users: bool,
    },
    Desktop {
        all_users: bool,
    },
    /// `%APPDATA%` of the user.
    Roaming,
    /// `%LOCALAPPDATA%` of the user.
    Local,
    System,
}

pub fn folder(which: Folder) -> Result<PathBuf, String> {
    let id: GUID = match which {
        Folder::Programs { all_users: true } => FOLDERID_ProgramFiles,
        Folder::Programs { all_users: false } => FOLDERID_UserProgramFiles,
        Folder::StartMenu { all_users: true } => FOLDERID_CommonPrograms,
        Folder::StartMenu { all_users: false } => FOLDERID_Programs,
        Folder::Desktop { all_users: true } => FOLDERID_PublicDesktop,
        Folder::Desktop { all_users: false } => FOLDERID_Desktop,
        Folder::Roaming => FOLDERID_RoamingAppData,
        Folder::Local => FOLDERID_LocalAppData,
        Folder::System => FOLDERID_System,
    };
    // SAFETY: the text ends with a zero, and is freed after it was copied.
    unsafe {
        // The folder for a user's programs may not exist yet.
        let path = SHGetKnownFolderPath(&id, KF_FLAG_DONT_VERIFY, None)
            .map_err(|e| format!("Windows does not say where its folders are: {}", e.message()))?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        text.map(Into::into).map_err(|e| e.to_string())
    }
}

pub fn is_admin() -> bool {
    // SAFETY: takes nothing.
    unsafe { IsUserAnAdmin() }.as_bool()
}

/// Whether a program holds this name (`Start::running` of `tidy-app`).
pub fn is_running(name: &str) -> bool {
    // SAFETY: the name ends with a zero; the handle is closed once.
    unsafe {
        let mutex = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(name));
        mutex.map(|m| CloseHandle(m)).is_ok()
    }
}

/// Tells the programs that run, above all the Explorer, that `PATH` is
/// another one. Those that are started from now on have it.
pub fn environment_changed() {
    let text = w!("Environment");
    // SAFETY: the text ends with a zero and is a constant; Windows copies it
    // for the other programs.
    unsafe {
        let text = LPARAM(text.as_ptr() as isize);
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), text, SMTO_ABORTIFHUNG, 1000, None);
    }
}

/// Makes a `.lnk` file that starts a program.
pub fn shortcut(link: &Path, program: &Path) -> Result<(), String> {
    let make = || -> windows::core::Result<()> {
        // SAFETY: COM is used on this thread only; all texts end with a zero.
        unsafe {
            // It may be started already, in another way: that is fine too.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shell.SetPath(&HSTRING::from(program))?;
            if let Some(folder) = program.parent() {
                shell.SetWorkingDirectory(&HSTRING::from(folder))?;
            }
            shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
        }
    };
    make().map_err(|e| format!("The shortcut {} cannot be made: {}", link.display(), e.message()))
}

/// Runs a program as administrator, after Windows has asked the user, and
/// returns its exit code. `None` if the user said no.
pub fn run_as_admin(program: &Path, args: &[String]) -> Result<Option<u32>, String> {
    const CANCELLED: i32 = 0x800704C7_u32 as i32;
    let (file, args) = (HSTRING::from(program), HSTRING::from(command_line(args)));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the texts live until the end of this function; the handle is
    // the new process's, and closed once.
    unsafe {
        match ShellExecuteExW(&mut info) {
            Ok(()) => {}
            Err(e) if e.code().0 == CANCELLED => return Ok(None),
            Err(e) => return Err(format!("The installer cannot be started again: {}", e.message())),
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        Ok(Some(code))
    }
}

/// Arguments as one line. They are options and paths: no quotation marks.
fn command_line(args: &[String]) -> String {
    let quoted = |a: &String| match a.contains([' ', '\t']) {
        // A "\" before the last mark would take its meaning away.
        true => format!("\"{}\"", a.trim_end_matches('\\')),
        false => a.clone(),
    };
    args.iter().map(quoted).collect::<Vec<_>>().join(" ")
}

/// Starts the app, not as administrator even if this program is one.
pub fn start(program: &Path) {
    let result = match is_admin() {
        true => Command::new("explorer.exe").arg(program).spawn(),
        false => Command::new(program).current_dir(program.parent().unwrap_or(program)).spawn(),
    };
    if let Err(e) = result {
        message_error("Setup", &format!("{} does not start: {e}", program.display()));
    }
}

pub fn message_error(title: &str, text: &str) {
    let (title, text) = (HSTRING::from(title), HSTRING::from(text));
    // SAFETY: both texts end with a zero.
    unsafe { MessageBoxW(None, &text, &title, MB_ICONERROR) };
}

pub fn message_question(title: &str, text: &str) -> bool {
    let (title, text) = (HSTRING::from(title), HSTRING::from(text));
    // SAFETY: both texts end with a zero.
    unsafe { MessageBoxW(None, &text, &title, MB_YESNO | MB_ICONQUESTION) == IDYES }
}

/// Lets the user choose a folder.
pub fn choose_folder() -> Option<PathBuf> {
    // SAFETY: COM is used on this thread only, which owns the window; the
    // text ends with a zero, and is freed after it was copied.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let owner: HWND = GetActiveWindow();
        dialog.Show(Some(owner)).ok()?;
        let path = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0.cast()));
        text.map(Into::into)
    }
}

/// Deletes a file, and its folder if that is empty or `all` is set, once these processes have
/// ended: a program cannot delete itself.
pub fn delete_after(processes: &[u32], file: &Path, folder: &Path, all: bool) -> Result<(), String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SCRIPT: &str = "Wait-Process -Id ($env:TIDY_IDS -split ',') -ErrorAction SilentlyContinue; \
        foreach ($i in 1..20) { \
            Remove-Item -LiteralPath $env:TIDY_FILE -Force -ErrorAction SilentlyContinue; \
            if (-not (Test-Path -LiteralPath $env:TIDY_FILE)) { break }; \
            Start-Sleep -Milliseconds 250 }; \
        foreach ($i in 1..20) { \
            try { [IO.Directory]::Delete($env:TIDY_FOLDER, $env:TIDY_ALL -eq '1'); break } catch { }; \
            if ($env:TIDY_ALL -ne '1' -or -not (Test-Path -LiteralPath $env:TIDY_FOLDER)) { break }; \
            Start-Sleep -Milliseconds 250 }";
    let system = self::folder(Folder::System)?;
    let ids: Vec<String> = processes.iter().map(u32::to_string).collect();
    Command::new(system.join(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("TIDY_IDS", ids.join(","))
        .env("TIDY_FILE", file)
        .env("TIDY_FOLDER", folder)
        .env("TIDY_ALL", if all { "1" } else { "0" })
        // Not in the folder that is to go.
        .current_dir(&system)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(|e| format!("The uninstaller cannot delete itself: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_quoted() {
        let args = ["--everyone", r"--folder=C:\Program Files\X\", r"--folder=C:\X\"].map(String::from);
        assert_eq!(command_line(&args), r#"--everyone "--folder=C:\Program Files\X" --folder=C:\X\"#);
    }

    #[test]
    fn windows_has_folders() {
        for all_users in [true, false] {
            for which in [
                Folder::Programs { all_users },
                Folder::StartMenu { all_users },
                Folder::Desktop { all_users },
            ] {
                assert!(folder(which).unwrap().is_absolute(), "{which:?}");
            }
        }
        assert!(!is_running("tidy-setup: nothing has this name"));
        assert_eq!(resource("NOTHING"), None);
    }
}
