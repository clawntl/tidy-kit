//! What Windows has to be asked for. The only module with `unsafe`; every
//! block says why it is sound.
#![allow(unsafe_code)]

use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, SPI_GETCLIENTAREAANIMATION, SW_RESTORE, SetForegroundWindow, ShowWindow,
    SystemParametersInfoW,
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

pub fn show_window(title: &str) -> bool {
    let title = wide(title);
    // SAFETY: `title` ends with a zero; the other calls take any window
    // handle, also of a window closed meanwhile.
    unsafe {
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        if window.is_null() {
            return false;
        }
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window);
    }
    true
}
