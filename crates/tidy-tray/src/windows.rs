//! The icon and the panel's window. The only module with `unsafe`; every block
//! says why it is sound.
//!
//! Windows calls [`wndproc`] also in the middle of other calls. So that only
//! notes down what happened, and the loop in [`run`] does the work.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::io;
use std::ptr::{null, null_mut};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage, Key, Modifiers, PointerButton, Ui, pos2, vec2};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromPoint, SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_BACK,
    VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT,
    VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_NOSOUND, NIIF_RESPECT_QUIET_TIME, NIIF_USER,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT, NINF_KEY,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    GetSystemMetrics, HICON, IDC_ARROW, IDC_HAND, IDI_APPLICATION, IMAGE_ICON, KillTimer, LR_SHARED,
    LoadCursorW, LoadIconW, LoadImageW, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_SHOW,
    SetCursor, SetForegroundWindow, SetTimer, ShowWindow, SystemParametersInfoW, TranslateMessage, ULW_ALPHA,
    UpdateLayeredWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CHAR, WM_CLOSE, WM_CONTEXTMENU, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_TIMER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::{Panel, SHADOW, Screen};

/// From Windows, about the icon.
const ICON: u32 = WM_APP + 1;
/// The text under the pointer has changed.
const TIP: u32 = WM_APP + 2;
/// There is a notification to show.
const SAY: u32 = WM_APP + 4;
/// There is something noted down.
const LOOK: u32 = WM_APP + 3;

/// Tries again to add the icon.
const RETRY: usize = 1;
/// The next picture is due.
const PAINT: usize = 2;

/// How long the panel takes to appear.
const APPEAR: f32 = 0.12;
/// How far it rises meanwhile, and its distance from the screen's edges.
const RISE: f32 = 6.0;
const GAP: f32 = 8.0;
/// A click on the icon closes the open panel, as every click elsewhere, and
/// must not open it again.
const SAME_CLICK: Duration = Duration::from_millis(300);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The icon. It goes when this is dropped.
pub struct Tray {
    /// The window's handle, as a number: other threads only post to it.
    window: usize,
    tip: Arc<Mutex<String>>,
    /// The title and the text of a notification.
    said: Arc<Mutex<Option<[String; 2]>>>,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    /// Shows the icon, with a text for when the pointer is on it. `ui` fills
    /// the panel, which is `width` points wide. It runs on a thread of the
    /// icon, and only while the panel is open.
    pub fn start(
        tip: &str,
        width: f32,
        ui: impl FnMut(&mut Ui, &mut Panel) + Send + 'static,
    ) -> io::Result<Self> {
        let tip = Arc::new(Mutex::new(tip.to_owned()));
        let (tell, hear) = channel();
        let said = Arc::default();
        let shared = (tip.clone(), Arc::clone(&said));
        let work = move || run(shared, width, Box::new(ui), |window| drop(tell.send(window)));
        let thread = std::thread::Builder::new().name("tray".into()).spawn(work)?;
        let window = hear.recv().unwrap_or_else(|_| Err(io::Error::other("its thread ended")))?;
        Ok(Self { window, tip, said, thread: Some(thread) })
    }

    /// Changes the text for when the pointer is on the icon.
    pub fn tip(&self, text: &str) {
        text.clone_into(&mut self.tip.lock().unwrap_or_else(PoisonError::into_inner));
        post(self.window as HWND, TIP);
    }

    /// Shows a notification of Windows, without a sound. A click on it opens
    /// the panel. Windows shows none while the user does not want any. Only
    /// for what the user has to know and would not see otherwise.
    pub fn notify(&self, title: &str, text: &str) {
        *self.said.lock().unwrap_or_else(PoisonError::into_inner) = Some([title.into(), text.into()]);
        post(self.window as HWND, SAY);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        post(self.window as HWND, WM_CLOSE);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn post(window: HWND, message: u32) {
    // SAFETY: posting to any window handle is allowed; it fails if the window
    // is gone.
    unsafe { PostMessageW(window, message, 0, 0) };
}

/// What [`wndproc`] notes down.
enum News {
    /// A click on the icon, or a key.
    Open,
    /// Something else has the focus.
    Away,
    /// Explorer has started again, or the icon could not be added before.
    Add,
    Tip,
    Say,
    Paint,
    Input(egui::Event),
    Close,
}

thread_local! {
    static NEWS: RefCell<Vec<News>> = const { RefCell::new(Vec::new()) };
    /// Pixels per point of the open panel.
    static SCALE: Cell<f32> = const { Cell::new(1.0) };
    /// The message with which the taskbar says that it is new.
    static TASKBAR: Cell<u32> = const { Cell::new(0) };
}

type Shared = (Arc<Mutex<String>>, Arc<Mutex<Option<[String; 2]>>>);

struct Icon {
    window: HWND,
    tip: Arc<Mutex<String>>,
    said: Arc<Mutex<Option<[String; 2]>>>,
}

/// Puts a text into a field of Windows. One less than there is room for: it
/// has to end with a zero.
fn fill(field: &mut [u16], text: &str) {
    let room = field.len() - 1;
    for (to, from) in field[..room].iter_mut().zip(text.encode_utf16()) {
        *to = from;
    }
}

impl Icon {
    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: ICON,
            hIcon: load_icon(),
            ..Default::default()
        };
        // A copy, as the structure is packed for 32 bits.
        let mut text = data.szTip;
        fill(&mut text, &self.tip.lock().unwrap_or_else(PoisonError::into_inner));
        data.szTip = text;
        data
    }

    fn add(&self) {
        let mut data = self.data();
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: `data` says how large it is, and its window is this
        // thread's, as is the timer.
        unsafe {
            KillTimer(self.window, RETRY);
            if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
                // Right after signing in the taskbar may not be there yet.
                SetTimer(self.window, RETRY, 2000, None);
                return;
            }
            Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    fn update(&self) {
        // SAFETY: as in `add`.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data()) };
    }

    /// The notification to show, if there is one.
    fn notification(&self) -> Option<NOTIFYICONDATAW> {
        let [title, text] = self.said.lock().unwrap_or_else(PoisonError::into_inner).take()?;
        let mut data = self.data();
        data.uFlags |= NIF_INFO;
        // With the icon of the program.
        data.dwInfoFlags = NIIF_USER | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME;
        let (mut to_title, mut to_text) = (data.szInfoTitle, data.szInfo);
        fill(&mut to_title, &title);
        fill(&mut to_text, &text);
        (data.szInfoTitle, data.szInfo) = (to_title, to_text);
        Some(data)
    }

    fn say(&self) {
        if let Some(data) = self.notification() {
            // SAFETY: as in `add`.
            unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
        }
    }

    fn remove(&self) {
        // SAFETY: as in `add`.
        unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data()) };
    }

    /// Where it is on the screen, or the pointer if Windows does not say.
    fn place(&self) -> RECT {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.window,
            uID: 1,
            ..Default::default()
        };
        let mut rect = RECT::default();
        let mut at = POINT::default();
        // SAFETY: `id` says how large it is; the others are valid out pointers.
        unsafe {
            if Shell_NotifyIconGetRect(&id, &mut rect) == 0 && rect.right > rect.left {
                return rect;
            }
            GetCursorPos(&mut at);
        }
        RECT { left: at.x, top: at.y, right: at.x, bottom: at.y }
    }
}

fn load_icon() -> HICON {
    // SAFETY: the program's first icon by its number, at the size of the tray;
    // shared, so nobody has to free it.
    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let number = std::ptr::without_provenance(1);
        let icon = LoadImageW(GetModuleHandleW(null()), number, IMAGE_ICON, w, h, LR_SHARED);
        match icon.is_null() {
            // A program without resources, such as a test.
            true => LoadIconW(null_mut(), IDI_APPLICATION),
            false => icon,
        }
    }
}

/// "Animation effects" in Windows' settings.
fn animations() -> bool {
    let mut on = 1_i32;
    // SAFETY: this query writes one BOOL, to a variable that outlives the call.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}

fn dark() -> bool {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let light = windows_registry::CURRENT_USER.open(key).and_then(|k| k.get_u32("AppsUseLightTheme"));
    light.is_ok_and(|light| light == 0)
}

/// The room on a screen without the taskbar, and its pixels per point.
fn screen_at(at: POINT) -> (RECT, f32) {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut other) = (96, 96);
    // SAFETY: there is always a nearest screen; `info` says how large it is,
    // and the others are valid out pointers.
    unsafe {
        let screen = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(screen, &mut info);
        GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
    }
    (info.rcWork, dpi as f32 / 96.0)
}

/// The top left corner of a panel for an icon: in the middle above it, or
/// below it if the taskbar is at the top, and always inside `room`.
fn corner(icon: RECT, room: RECT, [w, h]: [i32; 2], gap: i32) -> POINT {
    let within = |at: i32, low: i32, high: i32| at.min(high).max(low);
    let above = icon.top - gap - h;
    let y = if above >= room.top { above } else { icon.bottom + gap };
    POINT {
        x: within((icon.left + icon.right - w) / 2, room.left + gap, room.right - gap - w),
        y: within(y, room.top + gap, room.bottom - gap - h),
    }
}

type Content = Box<dyn FnMut(&mut Ui, &mut Panel)>;

/// The open panel.
struct Shown {
    screen: Screen,
    since: Instant,
    animated: bool,
    icon: RECT,
    room: RECT,
    scale: f32,
    dark: bool,
    events: Vec<egui::Event>,
}

impl Shown {
    fn open(icon: &Icon, width: f32, content: &mut Content) -> Self {
        let place = icon.place();
        let middle = POINT { x: (place.left + place.right) / 2, y: (place.top + place.bottom) / 2 };
        let (room, scale) = screen_at(middle);
        SCALE.set(scale);
        let animated = animations();
        let mut shown = Self {
            screen: Screen::new(width, animated),
            since: Instant::now(),
            animated,
            icon: place,
            room,
            scale,
            dark: dark(),
            events: vec![egui::Event::WindowFocused(true)],
        };
        shown.screen.settle(scale, shown.dark, content);
        shown.since = Instant::now();
        shown.paint(icon.window, content);
        // SAFETY: this thread's own window.
        unsafe {
            ShowWindow(icon.window, SW_SHOW);
            // Windows allows it after a click on the icon.
            SetForegroundWindow(icon.window);
        }
        shown
    }

    /// Paints what is due. False once the panel is to close.
    fn paint(&mut self, window: HWND, content: &mut Content) -> bool {
        let time = self.since.elapsed().as_secs_f32();
        let events = std::mem::take(&mut self.events);
        // After the time of `settle`.
        let drawn = self.screen.frame(events, self.scale, self.dark, 1.0 + f64::from(time), content);
        let there = if self.animated { (time / APPEAR).min(1.0) } else { 1.0 };
        // Fast at first.
        let there = 1.0 - (1.0 - there).powi(3);
        // The shadow does not count as the panel's edge.
        let around = (f32::from(SHADOW) * self.scale).round() as i32;
        let size = drawn.image.resolution().map(|s| s as i32);
        let plate = size.map(|s| s - 2 * around);
        let mut at = corner(self.icon, self.room, plate, (GAP * self.scale).round() as i32);
        at.x -= around;
        at.y -= around - ((1.0 - there) * RISE * self.scale).round() as i32;
        show(window, &drawn.image, at, (there * 255.0).round() as u8);
        let wait = if there < 1.0 { Duration::ZERO } else { drawn.wait };
        // SAFETY: a shared cursor of Windows; the timer is of this thread's
        // window.
        unsafe {
            SetCursor(LoadCursorW(null_mut(), if drawn.hand { IDC_HAND } else { IDC_ARROW }));
            match u32::try_from(wait.as_millis()) {
                Ok(wait) => SetTimer(window, PAINT, wait.clamp(10, 60_000), None),
                Err(_) => KillTimer(window, PAINT) as usize,
            };
        }
        !self.screen.panel.close
    }
}

/// Puts a picture on the screen.
fn show(window: HWND, image: &ColorImage, at: POINT, alpha: u8) {
    let [w, h] = image.resolution().map(|s| s as i32);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            // From the top.
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: alpha,
        AlphaFormat: AC_SRC_ALPHA as u8,
        ..Default::default()
    };
    let mut bits = null_mut();
    // SAFETY: Windows makes a bitmap of `w * h` pixels of 32 bits, as `info`
    // says, and `image` has as many. It is written before Windows reads it, and
    // everything made here is released here, the bitmap once it is no longer
    // selected.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bitmap.is_null() && !bits.is_null() {
            let pixels = std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), image.pixels().len());
            for (to, from) in pixels.iter_mut().zip(image.pixels()) {
                let [r, g, b, a] = Color32::to_array(from);
                *to = [b, g, r, a];
            }
            let old = SelectObject(dc, bitmap);
            let (size, from) = (SIZE { cx: w, cy: h }, POINT::default());
            UpdateLayeredWindow(window, null_mut(), &at, &size, dc, &from, 0, &blend, ULW_ALPHA);
            SelectObject(dc, old);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
    }
}

fn run((tip, said): Shared, width: f32, mut content: Content, tell: impl FnOnce(io::Result<usize>)) {
    let class = wide("TidyTray");
    // SAFETY: the texts end with a zero and outlive the calls; `wndproc` is a
    // static function; the window belongs to this thread.
    let window = unsafe {
        // Sharp on every screen.
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        // Fails if there was one before, which is as good.
        RegisterClassW(&wc);
        let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let none = null_mut();
        CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, none, none, instance, null())
    };
    if window.is_null() {
        return tell(Err(io::Error::last_os_error()));
    }
    let icon = Icon { window, tip, said };
    icon.add();
    tell(Ok(window as usize));
    let mut shown: Option<Shown> = None;
    let mut closed: Option<Instant> = None;
    let mut message = MSG::default();
    // SAFETY: `message` is a valid out pointer; the messages are this thread's.
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        // SAFETY: a message that Windows has just filled in.
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let mut paint = false;
        for news in NEWS.take() {
            match news {
                News::Open if shown.is_some() || closed.is_some_and(|c| c.elapsed() < SAME_CLICK) => {}
                News::Open => shown = Some(Shown::open(&icon, width, &mut content)),
                News::Away => {
                    if shown.take().is_some() {
                        closed = Some(Instant::now());
                        hide(window);
                    }
                }
                News::Add => icon.add(),
                News::Tip => icon.update(),
                News::Say => icon.say(),
                News::Paint => paint = true,
                News::Input(event) => {
                    if let Some(shown) = &mut shown {
                        shown.events.push(event);
                        paint = true;
                    }
                }
                News::Close => {
                    icon.remove();
                    // SAFETY: this thread's own window.
                    unsafe {
                        DestroyWindow(window);
                        PostQuitMessage(0);
                    }
                }
            }
        }
        if paint && shown.as_mut().is_some_and(|s| !s.paint(window, &mut content)) {
            shown = None;
            hide(window);
        }
    }
}

fn hide(window: HWND) {
    // SAFETY: this thread's own window and timer.
    unsafe {
        KillTimer(window, PAINT);
        ShowWindow(window, SW_HIDE);
    }
}

fn modifiers() -> Modifiers {
    // SAFETY: plain calls without pointers.
    let down = |key: u16| unsafe { GetKeyState(key.into()) } < 0;
    let ctrl = down(VK_CONTROL);
    Modifiers { shift: down(VK_SHIFT), ctrl, command: ctrl, ..Default::default() }
}

fn key(code: u16) -> Option<Key> {
    Some(match code {
        VK_TAB => Key::Tab,
        VK_RETURN => Key::Enter,
        VK_SPACE => Key::Space,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_LEFT => Key::ArrowLeft,
        VK_RIGHT => Key::ArrowRight,
        VK_UP => Key::ArrowUp,
        VK_DOWN => Key::ArrowDown,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        _ => return None,
    })
}

unsafe extern "system" fn wndproc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let note = |news| {
        NEWS.with_borrow_mut(|n| n.push(news));
    };
    // For what Windows calls this with directly, as for clicks on the icon:
    // `GetMessageW` does not return for that, so the loop would not look.
    let wake = || post(window, LOOK);
    let input = |event| note(News::Input(event));
    let at = || {
        let (x, y) = (lparam as i16, (lparam >> 16) as i16);
        pos2(f32::from(x), f32::from(y)) / SCALE.get()
    };
    let button = |pressed| {
        input(egui::Event::PointerButton {
            pos: at(),
            button: PointerButton::Primary,
            pressed,
            modifiers: modifiers(),
        });
    };
    match message {
        ICON => {
            const WITH_KEY: u32 = NIN_SELECT | NINF_KEY;
            if matches!(lparam as u32 & 0xFFFF, WM_CONTEXTMENU | NIN_SELECT | WITH_KEY | NIN_BALLOONUSERCLICK)
            {
                note(News::Open);
                wake();
            }
        }
        TIP => note(News::Tip),
        SAY => note(News::Say),
        LOOK => {}
        WM_TIMER if wparam == RETRY => note(News::Add),
        WM_TIMER => note(News::Paint),
        WM_ACTIVATE if wparam as u32 & 0xFFFF == WA_INACTIVE => {
            note(News::Away);
            wake();
        }
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            // SAFETY: `track` says how large it is and names this window.
            unsafe { TrackMouseEvent(&mut track) };
            input(egui::Event::PointerMoved(at()));
        }
        WM_MOUSELEAVE => input(egui::Event::PointerGone),
        WM_LBUTTONDOWN => {
            // A slider follows the pointer beyond the panel.
            // SAFETY: this thread's own window.
            unsafe { SetCapture(window) };
            button(true);
        }
        WM_LBUTTONUP => {
            // SAFETY: plain call without pointers.
            unsafe { ReleaseCapture() };
            button(false);
        }
        // To the right is positive, and egui says how the content moves.
        WM_MOUSEHWHEEL => input(egui::Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(-f32::from((wparam >> 16) as i16) / 120.0, 0.0),
            phase: egui::TouchPhase::Move,
            modifiers: modifiers(),
        }),
        WM_MOUSEWHEEL => input(egui::Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, f32::from((wparam >> 16) as i16) / 120.0),
            phase: egui::TouchPhase::Move,
            modifiers: modifiers(),
        }),
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => note(News::Away),
        WM_KEYDOWN | WM_KEYUP => {
            if let Some(key) = key(wparam as u16) {
                input(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: message == WM_KEYDOWN,
                    repeat: false,
                    modifiers: modifiers(),
                });
            }
        }
        WM_CHAR => {
            let text = char::from_u32(wparam as u32).filter(|c| !c.is_control());
            if let Some(text) = text {
                input(egui::Event::Text(text.into()));
            }
        }
        WM_CLOSE => {
            note(News::Close);
            wake();
        }
        m if m == TASKBAR.get() && m != 0 => {
            note(News::Add);
            wake();
        }
        // SAFETY: forwards the arguments Windows passed in.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::SendNotifyMessageW;

    use super::*;

    /// Windows sends clicks on the icon instead of posting them. Here to a
    /// thread that has the loop's way of waiting, but neither icon nor window
    /// on the screen.
    #[test]
    fn a_sent_click_wakes_the_loop() {
        let (tell, hear) = channel();
        let (done, noted) = channel();
        std::thread::spawn(move || {
            let class = wide("TidyTrayTest");
            let mut message = MSG::default();
            // SAFETY: as in `run`; the message is this thread's.
            unsafe {
                let instance = GetModuleHandleW(null());
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wndproc),
                    hInstance: instance,
                    lpszClassName: class.as_ptr(),
                    ..Default::default()
                };
                RegisterClassW(&wc);
                let none = null_mut();
                let window =
                    CreateWindowExW(0, class.as_ptr(), null(), 0, 0, 0, 0, 0, none, none, instance, null());
                tell.send(window as usize).unwrap();
                // Windows may have other messages for a new window.
                while NEWS.with_borrow(Vec::is_empty) {
                    GetMessageW(&mut message, null_mut(), 0, 0);
                }
            }
            done.send(matches!(NEWS.take()[..], [News::Open])).unwrap();
        });
        let window = hear.recv().unwrap() as HWND;
        // SAFETY: the window of the thread above; the message has no pointers.
        unsafe { SendNotifyMessageW(window, ICON, 0, NIN_SELECT as LPARAM) };
        assert_eq!(noted.recv_timeout(Duration::from_secs(5)), Ok(true));
    }

    /// Nothing is shown: only what Windows would get.
    #[test]
    fn a_notification_is_said_once() {
        let said = Arc::new(Mutex::new(Some(["Title".into(), "x".repeat(300)])));
        let icon = Icon { window: null_mut(), tip: Arc::default(), said };
        let data = icon.notification().unwrap();
        let (title, text, flags) = (data.szInfoTitle, data.szInfo, data.uFlags);
        assert_eq!(String::from_utf16_lossy(&title[..6]), "Title\0");
        // Cut off, and still with its end.
        assert_eq!((text[254], text[255]), (u16::from(b'x'), 0));
        assert_ne!(flags & NIF_INFO, 0);
        assert!(icon.notification().is_none());
    }

    #[test]
    fn the_panel_is_at_the_icon() {
        let rect = |left, top, right, bottom| RECT { left, top, right, bottom };
        let at = |icon, room| {
            let p = corner(icon, room, [300, 200], 8);
            (p.x, p.y)
        };
        // Taskbar at the bottom, icon near the right end.
        let room = rect(0, 0, 1920, 1032);
        assert_eq!(at(rect(1200, 1032, 1232, 1080), room), (1066, 824));
        assert_eq!(at(rect(1880, 1032, 1912, 1080), room), (1612, 824));
        // At the top, left and right; the last on a screen left of the main one.
        assert_eq!(at(rect(1200, 0, 1232, 48), rect(0, 48, 1920, 1080)), (1066, 56));
        assert_eq!(at(rect(0, 1000, 48, 1032), rect(48, 0, 1920, 1080)), (56, 792));
        assert_eq!(at(rect(-48, 1000, 0, 1032), rect(-1920, 0, -48, 1080)), (-356, 792));
    }
}
