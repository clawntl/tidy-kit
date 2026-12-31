//! The page, worked by name, with a server of our own instead of GitHub.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tidy_ui::egui;
use tidy_update_ui::{Options, Updates, update::App};

fn server() -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    // One file for each system the tests run on.
    let files: Vec<String> = ["windows", "linux", "macos"]
        .iter()
        .map(|s| {
            format!(
                r#"{{"name":"tool-{s}.zip","browser_download_url":"x","size":1,"digest":null}},
                            {{"name":"tool-{s}.tar.gz","browser_download_url":"x","size":1,"digest":null}}"#
            )
        })
        .collect();
    let release = |tag: &str, preview: bool, day: u8, notes: &str| {
        format!(
            r##"{{"tag_name":"{tag}","prerelease":{preview},"published_at":"2026-12-{day}T00:00:00Z",
                 "body":"{notes}","html_url":"https://github.com/me/tool","assets":[{}]}}"##,
            files.join(",")
        )
    };
    let body = format!(
        "[{},{},{}]",
        release("v1.1.0-beta.1", true, 22, &format!("# Early{}", "\\n- One more".repeat(60))),
        release("v1.0.0", false, 21, "- **Faster**"),
        release("v0.9.0", false, 20, "First")
    );
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
            let head =
                format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            stream.write_all((head + &body).as_bytes()).unwrap();
        }
    });
    address
}

struct State {
    updates: Updates,
    options: Options,
    ready: bool,
}

#[test]
fn from_the_look_to_the_choice() {
    let mut app = App::new("me/tool", "tool", "1.0.0");
    app.api = server();
    let options = Options { automatic: false, ..Options::default() };
    let state = State { updates: Updates::new("Tool", app), options, ready: false };
    let mut w = Harness::builder().with_size([900.0, 700.0]).build_ui_state(
        |ui: &mut egui::Ui, s: &mut State| {
            if !std::mem::replace(&mut s.ready, true) {
                tidy_ui::theme::install(ui.ctx());
                return;
            }
            s.updates.poll(ui.ctx(), &s.options);
            assert_eq!(s.updates.page(ui, &mut s.options), None);
        },
        state,
    );
    w.run();
    w.get_by_label("Not checked for updates yet.");
    w.get_by_label("Check now").click();
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        w.run();
        if w.query_by_label("Up to date. Checked just now.").is_some() {
            break;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(w.query_by_label("Update now").is_none());
    w.get_by_label("Preview").click();
    w.run();
    w.get_by_label("1.1.0-beta.1");
    w.get_by_label("Update available. You have Tool 1.0.0.");
    w.get_by_label("Update now");
    w.get_by_label("Early");
    w.get_by_label("Versions").click();
    w.run();
    // Taller than the list of three: all are there.
    w.get_by_label("0.9.0").click();
    w.run();
    w.get_by_label("20 December 2026");
    // The other one is still on offer.
    w.get_by_label("Update to 1.1.0-beta.1");
    w.get_by_label("First");
}

/// Long notes scroll by themselves, not also the page around them.
#[test]
fn one_scroll_bar() {
    let mut app = App::new("me/tool", "tool", "1.0.0");
    app.api = server();
    let options = Options { preview: true, ..Options::default() };
    let state = (State { updates: Updates::new("Tool", app), options, ready: false }, 0.0);
    let mut w = Harness::builder().with_size([900.0, 700.0]).build_ui_state(
        |ui: &mut egui::Ui, (s, over): &mut (State, f32)| {
            if !std::mem::replace(&mut s.ready, true) {
                tidy_ui::theme::install(ui.ctx());
                return;
            }
            s.updates.poll(ui.ctx(), &s.options);
            let page = egui::ScrollArea::vertical().show(ui, |ui| s.updates.page(ui, &mut s.options));
            *over = page.content_size.y - page.inner_rect.height();
        },
        state,
    );
    let end = Instant::now() + Duration::from_secs(30);
    while w.query_by_label("Early").is_none() {
        assert!(Instant::now() < end);
        w.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    (0..10).for_each(|_| w.step());
    assert!(w.state().1 <= 0.0, "{} too high", w.state().1);
}

/// Without the page: the dialog comes by itself, once, and with the button.
#[test]
fn a_new_version_is_announced_once() {
    let mut app = App::new("me/tool", "tool", "0.9.0");
    app.api = server();
    let state = State { updates: Updates::new("Tool", app), options: Options::default(), ready: false };
    let mut w = Harness::builder().with_size([900.0, 700.0]).build_ui_state(
        |ui: &mut egui::Ui, s: &mut State| {
            if !std::mem::replace(&mut s.ready, true) {
                tidy_ui::theme::install(ui.ctx());
                return;
            }
            s.updates.poll(ui.ctx(), &s.options);
            s.updates.reminder(ui, &s.options);
            assert_eq!(s.updates.prompt(ui, &s.options), None);
        },
        state,
    );
    const TITLE: &str = "Update available";
    let end = Instant::now() + Duration::from_secs(30);
    // Not `run`: the next look is due in hours, which it would wait for.
    while w.query_by_label(TITLE).is_none() {
        assert!(Instant::now() < end);
        w.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let steps = |w: &mut Harness<State>| (0..40).for_each(|_| w.step());
    steps(&mut w);
    w.get_by_label("1.0.0");
    w.get_by_label("21 December 2026");
    w.get_by_label("Faster");
    w.get_by_label("Update now");
    w.get_by_label("Later").click();
    steps(&mut w);
    assert!(w.query_by_label(TITLE).is_none());
    // The button stays, and brings it back.
    w.get_by_label("Update to 1.0.0").click();
    steps(&mut w);
    w.get_by_label(TITLE);
}
