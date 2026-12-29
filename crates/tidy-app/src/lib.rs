//! Starts an egui app the way all of the author's apps start.
//!
//! ```no_run
//! # struct MyApp;
//! # impl eframe::App for MyApp {
//! #     fn ui(&mut self, _: &mut eframe::egui::Ui, _: &mut eframe::Frame) {}
//! # }
//! use tidy_app::{Shot, Start};
//!
//! let mut args: Vec<String> = std::env::args().skip(1).collect();
//! let shot = Shot::from_args(&mut args);
//! // What is left in `args` is the app's own.
//! Start::new("CAN Bench", "can-bench")
//!     .size([1280.0, 800.0], [900.0, 560.0])
//!     .running("CanBench.Running")
//!     .one_window()
//!     .shot(shot)
//!     .run(|cc| {
//!         // tidy_ui::theme::install(&cc.egui_ctx);
//!         Box::new(MyApp)
//!     })
//!     .unwrap();
//! ```
//!
//! - The window has a name that Linux desktops find the menu entry by, and an
//!   icon.
//! - While the app runs, it holds a name that its Windows installer waits for
//!   ([`Start::running`]).
//! - Starting it twice shows the open window ([`Start::one_window`]).
//! - An app with an icon next to the clock can start without its window
//!   ([`Start::hidden`]), put it away ([`hide`]) and bring it back ([`show`]).
//! - An app can start with Windows ([`startup`]).
//! - `--screenshot page.png` draws the window into a file, without getting in
//!   the user's way ([`Shot`]).

pub mod startup;
#[cfg(windows)]
mod windows;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{self, Pos2, Ui};

pub use eframe;

/// Brings an open window with this title to the front. `false` if there is
/// none, and on other systems than Windows, which do not let an app do that.
pub fn show_window(title: &str) -> bool {
    #[cfg(windows)]
    return windows::show_window(title);
    #[cfg(not(windows))]
    {
        let _ = title;
        false
    }
}

/// Puts the window away, for an app with an icon next to the clock. The app
/// goes on: `App::logic` is called as before, `App::ui` is not.
///
/// It is minimised as well, because eframe goes on painting a window that is
/// only hidden. Starting the app again ([`Start::one_window`]) brings it back;
/// the app then finds [`is_hidden`] false and calls [`show`], so that eframe
/// knows about it.
pub fn hide(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
}

/// Brings a window back that was put away with [`hide`] or [`Start::hidden`].
pub fn show(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}

/// Whether the window that was put away still is.
pub fn is_hidden(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().minimized) == Some(true)
}

/// How the app starts.
#[must_use = "it starts with `run`"]
pub struct Start {
    title: String,
    id: String,
    size: Option<([f32; 2], [f32; 2])>,
    fixed: bool,
    icon: Option<egui::IconData>,
    running: Option<String>,
    one: bool,
    hidden: bool,
    shot: Option<Shot>,
}

impl Start {
    /// `title` is the window's. `id` is the name of its `.desktop` file, by
    /// which Linux desktops find the icon.
    pub fn new(title: &str, id: &str) -> Self {
        Self {
            title: title.into(),
            id: id.into(),
            size: None,
            fixed: false,
            icon: None,
            running: None,
            one: false,
            hidden: false,
            shot: None,
        }
    }

    /// The window's size at first, and the smallest one.
    pub fn size(mut self, first: [f32; 2], smallest: [f32; 2]) -> Self {
        self.size = Some((first, smallest));
        self
    }

    /// A window that is always this large.
    pub fn fixed_size(mut self, size: [f32; 2]) -> Self {
        self.size = Some((size, size));
        self.fixed = true;
        self
    }

    /// The picture in the title bar and the taskbar: a PNG file, for example
    /// from `include_bytes!`. One that cannot be read is left out.
    pub fn icon(mut self, png: &[u8]) -> Self {
        self.icon = eframe::icon_data::from_png_bytes(png).ok();
        self
    }

    /// The name that says that the app is running, on Windows. The installer
    /// waits until no program holds it (`running` in `tidy.toml`).
    pub fn running(mut self, name: &str) -> Self {
        self.running = Some(name.into());
        self
    }

    /// Shows the open window instead of a second one. On Windows only.
    pub fn one_window(mut self) -> Self {
        self.one = true;
        self
    }

    /// Starts without showing the window, for an app with an icon next to the
    /// clock, until it calls [`show`]. If the app is running already and has
    /// [`Start::one_window`], nothing happens. On Windows only.
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Draws the window into a file and exits.
    pub fn shot(mut self, shot: Option<Shot>) -> Self {
        self.shot = shot;
        self
    }

    fn options(&self) -> eframe::NativeOptions {
        let mut viewport = egui::ViewportBuilder::default().with_title(&self.title).with_app_id(&self.id);
        if let Some((first, smallest)) = self.size {
            viewport = viewport.with_inner_size(first).with_min_inner_size(smallest);
        }
        if self.fixed {
            viewport = viewport.with_resizable(false).with_maximize_button(false);
        }
        // Without one, egui would put its own there.
        viewport = viewport.with_icon(self.icon.clone().unwrap_or_default());
        if self.shot.is_some() {
            // Not over the user's work.
            viewport = viewport.with_active(false).with_taskbar(false);
            if cfg!(windows) {
                viewport = viewport.with_position([-20000.0, -20000.0]);
            }
        }
        eframe::NativeOptions { viewport, ..Default::default() }
    }

    /// Runs the app until its window closes.
    pub fn run(
        self,
        make: impl FnOnce(&eframe::CreationContext) -> Box<dyn eframe::App> + 'static,
    ) -> eframe::Result {
        #[cfg(windows)]
        if self.shot.is_none() && self.hidden && self.one && windows::is_open(&self.title) {
            return Ok(());
        }
        if self.shot.is_none() {
            if self.one && show_window(&self.title) {
                return Ok(());
            }
            #[cfg(windows)]
            if let Some(name) = &self.running {
                windows::hold(name);
            }
        }
        let options = self.options();
        eframe::run_native(
            &self.id,
            options,
            Box::new(move |cc| {
                let app = make(cc);
                #[cfg(windows)]
                let still = !windows::animations();
                #[cfg(not(windows))]
                let still = false;
                // A picture shows how things end.
                if still || self.shot.is_some() {
                    cc.egui_ctx.all_styles_mut(|s| s.animation_time = 0.0);
                }
                #[cfg(windows)]
                if self.hidden && self.shot.is_none() {
                    windows::start_hidden(cc);
                }
                Ok(match self.shot {
                    Some(shot) => Box::new(Shooting::new(app, shot)),
                    None => app,
                })
            }),
        )
    }
}

/// A picture of the window, for tests and for looking at a change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shot {
    /// The PNG file to write.
    pub file: PathBuf,
    /// Clicked before, one after the other, in points.
    pub clicks: Vec<Pos2>,
    /// How long to wait at least, for an app that loads something.
    pub after: Duration,
}

impl Shot {
    /// Draws the window as it is once its layout has settled.
    pub fn new(file: impl Into<PathBuf>) -> Self {
        Self { file: file.into(), ..Self::default() }
    }

    /// Takes `--screenshot <file>`, `--click <x>,<y>` (any number of them) and
    /// `--after <seconds>` out of the arguments.
    pub fn from_args(args: &mut Vec<String>) -> Option<Self> {
        let mut take = |name: &str| {
            let at = args.iter().position(|a| a == name)?;
            (at + 1 < args.len()).then(|| {
                args.remove(at);
                args.remove(at)
            })
        };
        let mut shot = Self::new(take("--screenshot")?);
        while let Some(at) = take("--click") {
            if let Some(at) = position(&at) {
                shot.clicks.push(at);
            }
        }
        let after = take("--after").and_then(|s| Duration::try_from_secs_f32(s.parse().ok()?).ok());
        shot.after = after.unwrap_or_default();
        Some(shot)
    }
}

/// `120,40` as a place in the window.
pub fn position(text: &str) -> Option<Pos2> {
    let (x, y) = text.split_once(',')?;
    Some(Pos2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Frames for each click.
const CLICK: u32 = 8;
/// Frames until the layout has settled.
const SETTLED: u32 = 12;

/// The app while its picture is taken.
struct Shooting {
    app: Box<dyn eframe::App>,
    shot: Shot,
    frames: u32,
    started: Instant,
    asked: bool,
    done: Arc<AtomicBool>,
}

impl Shooting {
    fn new(app: Box<dyn eframe::App>, shot: Shot) -> Self {
        Self {
            app,
            shot,
            frames: 0,
            started: Instant::now(),
            asked: false,
            done: Arc::new(AtomicBool::new(false)),
        }
    }

    fn step(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        ctx.request_repaint();
        let settled = self.frames >= SETTLED + CLICK * self.shot.clicks.len() as u32;
        if settled && !self.asked && self.started.elapsed() >= self.shot.after {
            self.asked = true;
            let (file, done) = (self.shot.file.clone(), self.done.clone());
            let save = egui::ScreenshotCallback::new(move |image| {
                if let Err(e) = save(&file, &image) {
                    eprintln!("{}: {e}", file.display());
                }
                done.store(true, Ordering::Relaxed);
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(save));
        }
        // Some systems do not draw a window that cannot be seen.
        let late = self.started.elapsed() > self.shot.after + Duration::from_secs(20);
        if self.done.load(Ordering::Relaxed) || late {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for Shooting {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.step(&ui.ctx().clone());
        self.app.ui(ui, frame);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.app.clear_color(visuals)
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.app.raw_input_hook(ctx, input);
        let Some(&pos) = self.shot.clicks.get((self.frames / CLICK) as usize) else { return };
        input.events.push(egui::Event::PointerMoved(pos));
        let step = self.frames % CLICK;
        if step == 4 || step == 5 {
            input.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: step == 4,
                modifiers: egui::Modifiers::default(),
            });
        }
    }
}

/// Writes a picture as a PNG file.
fn save(file: &Path, image: &egui::ColorImage) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let out = std::io::BufWriter::new(std::fs::File::create(file)?);
    let mut png = png::Encoder::new(out, image.width() as u32, image.height() as u32);
    png.set_color(png::ColorType::Rgb);
    let rgb: Vec<u8> = image.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
    let mut png = png.write_header()?;
    png.write_image_data(&rgb)?;
    png.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_of_a_shot() {
        let args = |text: &str| -> Vec<String> { text.split(' ').map(Into::into).collect() };
        let mut all = args("--demo --screenshot a.png --click 1,2.5 --page x --click 30,40 --after 1.5");
        let shot = Shot::from_args(&mut all).unwrap();
        let clicks = vec![Pos2::new(1.0, 2.5), Pos2::new(30.0, 40.0)];
        assert_eq!(shot, Shot { file: "a.png".into(), clicks, after: Duration::from_millis(1500) });
        assert_eq!(all, args("--demo --page x"));
        for none in ["--demo", "--screenshot"] {
            let mut all = args(none);
            assert_eq!(Shot::from_args(&mut all), None);
            assert_eq!(all, args(none));
        }
        let mut odd = args("--screenshot a.png --click here --after -1");
        assert_eq!(Shot::from_args(&mut odd), Some(Shot::new("a.png")));
        assert_eq!(odd, [""; 0]);
    }

    #[test]
    fn a_picture_is_written() {
        let folder = std::env::temp_dir().join(format!("tidy-app-{}", std::process::id()));
        let file = folder.join("deep").join("a.png");
        let mut image = egui::ColorImage::filled([3, 2], egui::Color32::BLACK);
        image.pixels_mut()[4] = egui::Color32::from_rgb(10, 20, 30);
        save(&file, &image).unwrap();
        let read = eframe::icon_data::from_png_bytes(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!((read.width, read.height), (3, 2));
        assert_eq!(read.rgba[16..20], [10, 20, 30, 255]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn no_window_no_problem() {
        windows::hold("tidy-app test");
        assert!(!show_window("tidy-app: there is no window with this title"));
    }
}
