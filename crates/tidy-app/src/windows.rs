//! What Windows has to be asked for. The only module with `unsafe`; every
//! block says why it is sound.
#![allow(unsafe_code)]

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_RESTORE, SW_SHOWMINNOACTIVE,
    SetForegroundWindow, ShowWindow, SystemParametersInfoW,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Until the process ends: Windows closes it then.
pub fn hold(name: &str) {
    let name = wide(name);
    // SAFETY: `name` ends with a zero; no security attributes are allowed.
    unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
}

/// "Animation effects" in Windows' settings.
pub fn animations() -> bool {
    let mut on = 1_i32;
    // SAFETY: this query writes one BOOL, to a variable that outlives the call.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}

/// The window of an app with this title, also a hidden one.
fn find(title: &str) -> HWND {
    // The name winit gives to all of them. Without it, a folder of the app's
    // name in Explorer would count too.
    let (class, title) = (wide("Window Class"), wide(title));
    // SAFETY: both texts end with a zero.
    unsafe { FindWindowW(class.as_ptr(), title.as_ptr()) }
}

pub fn is_open(title: &str) -> bool {
    !find(title).is_null()
}

/// Before the first frame: eframe shows a window once it is painted, and does
/// not paint a minimised one.
pub fn start_hidden(cc: &eframe::CreationContext) {
    let Ok(RawWindowHandle::Win32(handle)) = cc.window_handle().map(|h| h.as_raw()) else { return };
    let window = handle.hwnd.get() as _;
    // SAFETY: `cc` has a window that exists, of this thread.
    unsafe {
        ShowWindow(window, SW_SHOWMINNOACTIVE);
        ShowWindow(window, SW_HIDE);
    }
}

pub fn show_window(title: &str) -> bool {
    let window = find(title);
    if window.is_null() {
        return false;
    }
    // SAFETY: these calls take any window handle, also of a window closed
    // meanwhile.
    unsafe {
        // One that was put away is minimised too.
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window);
    }
    true
}
