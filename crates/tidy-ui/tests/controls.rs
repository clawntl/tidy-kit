//! The controls, worked by name like a screen reader does.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tidy_ui::Row;

fn window<S: 'static>(state: S, ui: impl FnMut(&mut egui::Ui, &mut S) + 'static) -> Harness<'static, S> {
    let mut ui = ui;
    let mut ready = false;
    Harness::builder().with_size([600.0, 400.0]).build_ui_state(
        move |u, s| {
            // Fonts come with the frame after.
            if !std::mem::replace(&mut ready, true) {
                tidy_ui::theme::install(u.ctx());
                return;
            }
            ui(u, s);
        },
        state,
    )
}

#[test]
fn a_switch_and_a_choice() {
    let mut w = window((false, 'a'), |ui, s| {
        tidy_ui::card(ui, Some("Card"), |ui| {
            tidy_ui::row(ui, "Row", "Hint", |ui| tidy_ui::switch(ui, "Light", &mut s.0));
        });
        tidy_ui::segments(ui, &mut s.1, &[('a', "First"), ('b', "Second")]);
        // Two of them have to get along.
        tidy_ui::segments(ui, &mut s.0, &[(false, "Off"), (true, "On")]);
    });
    w.run();
    w.get_by_role_and_label(Role::CheckBox, "Light").click();
    w.run();
    w.get_by_label("Second").click();
    w.run();
    assert_eq!(*w.state(), (true, 'b'));
}

#[test]
fn a_slider_moves_and_returns() {
    let mut w = window(1f32, |ui, v| {
        tidy_ui::slider(ui, "Speed", v, 0.1..=5.0);
    });
    w.run();
    let track = w.get_by_role_and_label(Role::Slider, "Speed").rect();
    w.drag_at(track.left_center());
    w.run();
    w.drop_at(track.left_center());
    w.run();
    assert_eq!(*w.state(), 0.1);
    w.get_by_role_and_label(Role::Slider, "Speed").focus();
    w.run();
    w.key_press(egui::Key::ArrowRight);
    w.run();
    assert!((*w.state() - 0.15).abs() < 1e-4, "{}", w.state());
}

#[test]
fn a_disabled_button_does_nothing() {
    let mut w = window(0, |ui, n| {
        for (on, name) in [(true, "Go"), (false, "Stop")] {
            if tidy_ui::button_enabled(ui, on, name, tidy_ui::Button::Primary).clicked() {
                *n += 1;
            }
        }
    });
    w.run();
    w.get_by_label("Stop").click();
    w.run();
    assert_eq!(*w.state(), 0);
    w.get_by_label("Go").click();
    w.run();
    assert_eq!(*w.state(), 1);
}

#[test]
fn a_list_and_a_search() {
    let mut w = window((0, "wheel".to_owned()), |ui, s| {
        tidy_ui::search(ui, &mut s.1, "Search", 200.0);
        for (i, name) in ["One", "Two"].into_iter().enumerate() {
            let row = Row { name, selected: s.0 == i, ..Row::default() };
            if tidy_ui::list_row(ui, row).clicked() {
                s.0 = i;
            }
        }
    });
    w.run();
    w.get_by_label("Two").click();
    w.run();
    w.get_by_label("Clear").click();
    w.run();
    assert_eq!(*w.state(), (1, String::new()));
}

#[test]
fn a_dropdown_has_a_name_and_chooses() {
    let mut w = window(1, |ui, v| {
        tidy_ui::dropdown(ui, "Unit", v, &[(1, "Millimetres"), (2, "Inches")], 160.0);
    });
    w.run();
    w.get_by_role_and_label(Role::ComboBox, "Unit").click();
    w.run();
    w.get_by_label("Inches").click();
    w.run();
    assert_eq!(*w.state(), 2);
}
