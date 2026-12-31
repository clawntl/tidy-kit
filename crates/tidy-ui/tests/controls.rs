//! The controls, worked by name like a screen reader does.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use tidy_ui::{Choice, Glyph, Icon, Row};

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
fn tabs_with_pictures() {
    let (normal, compact) = (work_tabs(false), work_tabs(true));
    assert!(compact < normal, "{compact} is not lower than {normal}");
}

/// Chooses with the pointer and the keyboard. Gives the height of a tab.
fn work_tabs(compact: bool) -> f32 {
    let mut w = window('a', move |ui, s| {
        let tabs = [
            ('a', Glyph::Picture, "Picture"),
            ('b', Glyph::Drop, "Colour"),
            ('c', Glyph::Gear, "A longer one"),
        ];
        match compact {
            true => tidy_ui::compact_tabs(ui, s, &tabs),
            false => tidy_ui::icon_tabs(ui, s, &tabs),
        };
    });
    w.run();
    let widths = ["Picture", "Colour", "A longer one"].map(|name| w.get_by_label(name).rect().width());
    let same = widths.iter().all(|x| (x - widths[0]).abs() < 0.01);
    assert_eq!(same, !compact, "{widths:?}");
    w.get_by_label("Colour").click();
    w.run();
    assert_eq!(*w.state(), 'b');
    // With the keyboard too.
    w.get_by_label("A longer one").focus();
    w.run();
    w.key_press(egui::Key::Enter);
    w.run();
    assert_eq!(*w.state(), 'c');
    w.get_by_label("Colour").rect().height()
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
fn a_level_goes_off_at_its_left_end() {
    let mut w = window((0.5f32, true, false), |ui, s| {
        tidy_ui::picture_row(
            ui,
            |_, _| (),
            "Tilt",
            |ui| {
                tidy_ui::icon_toggle(ui, Glyph::Swap, "Reverse", &mut s.2);
                tidy_ui::level(ui, "Tilt", &mut s.0, Some(&mut s.1), 0.1..=5.0);
            },
        );
    });
    w.run();
    let track = w.get_by_role_and_label(Role::Slider, "Tilt").rect();
    for at in [track.left_center(), track.right_center()] {
        w.drag_at(at);
        w.run();
        w.drop_at(at);
        w.run();
        // Off keeps the value.
        let right = at == track.right_center();
        assert_eq!(*w.state(), (if right { 5.0 } else { 0.5 }, right, false));
    }
    w.get_by_label("Reverse").click();
    w.run();
    assert!(w.state().2);
}

#[test]
fn a_card_is_in_the_middle_beside_its_picture() {
    let mut w = window(1usize, |ui, lines| {
        tidy_ui::beside(
            ui,
            200.0,
            |_, _| (),
            |ui| {
                for i in 0..*lines {
                    tidy_ui::note(ui, &format!("Line {i}"));
                }
            },
        );
    });
    for lines in [1usize, 5] {
        *w.state_mut() = lines;
        w.run();
        let first = w.get_by_label("Line 0").rect();
        let last = w.get_by_label(&format!("Line {}", lines - 1)).rect();
        let middle = (first.top() + last.bottom()) / 2.0;
        assert!((middle - 200.0).abs() < 2.0, "{lines}: {middle}");
    }
}

#[test]
fn a_grey_choice_cannot_be_chosen() {
    let mut w = window(1, |ui, v| {
        let options = [UNITS[0], Choice { enabled: false, note: "Not here", ..UNITS[1] }];
        tidy_ui::dropdown(ui, "Unit", v, &options, 200.0);
    });
    w.run();
    w.get_by_role_and_label(Role::ComboBox, "Unit").click();
    w.run();
    w.get_by_label("Inches").click();
    w.run();
    assert_eq!(*w.state(), 1);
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

const UNITS: [Choice<i32>; 2] = [
    Choice::new(1, "Millimetres"),
    Choice { icon: Some(Icon::Glyph(Glyph::Cube)), ..Choice::new(2, "Inches") },
];

#[test]
fn a_stage_keeps_the_pointer_from_its_picture() {
    let mut w = window((0, 0), |ui, n| {
        let (picture, card) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
        tidy_ui::stage(
            ui,
            600.0,
            |ui, free| {
                assert!(free.bottom() < ui.max_rect().bottom());
                picture.set(ui.interact(ui.max_rect(), ui.scope_id(), egui::Sense::click()).clicked());
            },
            |ui| {
                tidy_ui::note(ui, "On the card");
                card.set(tidy_ui::button(ui, "Press", tidy_ui::Button::Normal).clicked());
            },
        );
        n.0 += i32::from(picture.get());
        n.1 += i32::from(card.get());
    });
    w.run();
    w.get_by_label("On the card").click();
    w.run();
    w.get_by_label("Press").click();
    w.run();
    assert_eq!(*w.state(), (0, 1));
}

#[test]
fn a_picker_closes_when_it_is_done() {
    let mut w = window(0, |ui, n| {
        tidy_ui::picker(ui, "Command", "None", None, 200.0, |ui| {
            let done = tidy_ui::list_row(ui, Row { name: "Measure", ..Row::default() }).clicked();
            *n += i32::from(done);
            done
        });
    });
    w.run();
    w.get_by_role_and_label(Role::ComboBox, "Command").click();
    w.run();
    w.get_by_label("Measure").click();
    w.run();
    assert_eq!(*w.state(), 1);
    assert!(w.query_by_label("Measure").is_none());
}

#[test]
fn a_dropdown_has_a_name_and_chooses() {
    let mut w = window(1, |ui, v| {
        tidy_ui::dropdown(ui, "Unit", v, &UNITS, 160.0);
    });
    w.run();
    w.get_by_role_and_label(Role::ComboBox, "Unit").click();
    w.run();
    w.get_by_label("Inches").click();
    w.run();
    assert_eq!(*w.state(), 2);
}

#[test]
fn a_dialog_waits_and_closes() {
    let mut w = window((false, 0), |ui, s: &mut (bool, i32)| {
        if tidy_ui::icon_button(ui, Glyph::Plus, "Add", tidy_ui::Button::Normal).clicked() {
            s.0 = true;
        }
        let chosen = tidy_ui::dialog(ui, "Which one", 300.0, &mut s.0, |ui| {
            tidy_ui::progress(ui, "Reading", 0.5);
            tidy_ui::list_row(ui, Row { name: "This", note: "New", ..Row::default() }).clicked()
        });
        if chosen == Some(true) {
            *s = (false, s.1 + 1);
        }
    });
    w.run();
    assert!(w.query_by_label("This").is_none());
    w.get_by_label("Add").click();
    w.run();
    w.get_by_label("This").click();
    w.run();
    assert_eq!(*w.state(), (false, 1));
    w.get_by_label("Add").click();
    w.run();
    w.key_press(egui::Key::Escape);
    w.run();
    assert_eq!(*w.state(), (false, 1));
}

#[test]
fn what_appears_works_at_once() {
    let mut w = window((0, 0), |ui, (page, clicks)| {
        if tidy_ui::button(ui, "Next", tidy_ui::Button::Normal).clicked() {
            *page += 1;
        }
        let shown = *page;
        tidy_ui::appear(ui, "page", shown, |ui| {
            if tidy_ui::button(ui, "Press", tidy_ui::Button::Primary).clicked() {
                *clicks += 1;
            }
        });
    });
    w.run();
    let before = w.get_by_label("Press").rect();
    w.get_by_label("Next").click();
    w.step();
    w.get_by_label("Press").click();
    w.step();
    w.step();
    assert_eq!(*w.state(), (1, 1));
    assert_eq!(w.get_by_label("Press").rect(), before);
}

#[test]
fn tiles_are_pressed_and_paged() {
    use tidy_ui::{More, Pressed, Tile};
    let mut w = window(Vec::new(), |ui, pressed: &mut Vec<Pressed>| {
        let names = ["Light", "Mode", "Three", "Four", "Five", "Six", "Seven"];
        let tiles = names.map(|name| Tile {
            name,
            icon: Some(Glyph::Sun.into()),
            on: name == "Light",
            disabled: name == "Six",
            more: match name {
                "Light" => More::Beside,
                "Mode" => More::Whole,
                _ => More::None,
            },
            ..Tile::default()
        });
        pressed.extend(tidy_ui::tiles(ui, "tiles", &tiles));
    });
    w.run();
    w.get_by_role_and_label(Role::CheckBox, "Light").click();
    w.run();
    w.get_by_label("Light: choices").click();
    w.run();
    w.get_by_role_and_label(Role::Button, "Mode").click();
    w.run();
    assert!(w.get_by_label("Six").accesskit_node().is_disabled());
    w.get_by_label("Six").click();
    w.run();
    assert!(w.query_by_label("Seven").is_none());
    w.get_by_label("Page 2").click();
    w.run();
    w.run();
    assert!(w.query_by_label("Light").is_none());
    w.get_by_label("Seven").click();
    w.run();
    let expected = [Pressed::Tile(0), Pressed::More(0), Pressed::More(1), Pressed::Tile(6)];
    assert_eq!(*w.state(), expected);
}

#[test]
fn an_amount_between_two_buttons() {
    let mut w = window((50f32, 0, 0), |ui, s| {
        let (ends, _) = tidy_ui::slider_line(ui, Glyph::Speaker, Some("Mute"), Some("Devices"), |ui| {
            tidy_ui::amount(ui, "Volume", &mut s.0, 0.0..=100.0, 5.0)
        });
        s.1 += i32::from(ends.icon);
        s.2 += i32::from(ends.more);
    });
    w.run();
    w.get_by_label("Mute").click();
    w.run();
    w.get_by_label("Devices").click();
    w.run();
    assert_eq!(*w.state(), (50.0, 1, 1));
    let track = w.get_by_role_and_label(Role::Slider, "Volume").rect();
    w.drag_at(track.right_center());
    w.run();
    w.drop_at(track.right_center());
    w.run();
    assert_eq!(w.state().0, 100.0);
    w.get_by_role_and_label(Role::Slider, "Volume").focus();
    w.run();
    w.key_press(egui::Key::ArrowLeft);
    w.run();
    assert_eq!(w.state().0, 95.0);
}

#[test]
fn a_strip_names_the_chosen_one() {
    let options = [
        (Glyph::Keyboard.into(), "A keyboard with a long name"),
        (Glyph::Mouse.into(), "A mouse with a long name"),
        (Glyph::Monitor.into(), "A monitor with a long name"),
    ];
    let mut w = window(0, move |ui, chosen: &mut usize| {
        ui.set_width(300.0);
        tidy_ui::strip(ui, "strip", chosen, &options);
    });
    w.run();
    let width = |w: &Harness<usize>, name| w.get_by_role_and_label(Role::RadioButton, name).rect().width();
    assert!(width(&w, options[0].1) > 3.0 * width(&w, options[2].1));
    w.get_by_label(options[2].1).click();
    w.run();
    assert_eq!(*w.state(), 2);
    assert!(width(&w, options[2].1) > 3.0 * width(&w, options[0].1));
}

/// Fifteen tiles with numbers, on three pages.
fn numbered() -> Vec<String> {
    (1..=15).map(|i| format!("T{i}")).collect()
}

fn drag(w: &mut Harness<Vec<String>>, from: egui::Pos2, to: egui::Pos2, frames: usize) {
    w.hover_at(from);
    w.step();
    w.drag_at(from);
    w.step();
    for i in 1..=8 {
        w.hover_at(from.lerp(to, i as f32 / 8.0));
        w.step();
    }
    for _ in 0..frames {
        w.step();
    }
    w.drop_at(to);
    for _ in 0..12 {
        w.step();
    }
}

/// So quick that the last way and letting go come together.
fn fling(w: &mut Harness<Vec<String>>, from: egui::Pos2, to: egui::Pos2) {
    w.hover_at(from);
    w.step();
    w.drag_at(from);
    w.step();
    for event in [
        egui::Event::PointerMoved(to),
        egui::Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        },
    ] {
        w.input_mut().events.push(event);
    }
    for _ in 0..12 {
        w.step();
    }
}

#[test]
fn tiles_are_pulled_and_wheeled_sideways() {
    let mut w = window(numbered(), |ui, names: &mut Vec<String>| {
        ui.set_width(300.0);
        let tiles: Vec<_> = names.iter().map(|name| tidy_ui::Tile { name, ..Default::default() }).collect();
        if let Some(pressed) = tidy_ui::tiles(ui, "tiles", &tiles) {
            panic!("{pressed:?}");
        }
    });
    w.run();
    let at = w.get_by_label("T3").rect().center();
    drag(&mut w, at, at - egui::vec2(120.0, 0.0), 0);
    assert!(w.query_by_label("T1").is_none() && w.query_by_label("T7").is_some());
    // Not far enough: it goes back.
    drag(&mut w, at, at - egui::vec2(20.0, 0.0), 0);
    assert!(w.query_by_label("T7").is_some() && w.query_by_label("T13").is_none());
    fling(&mut w, at, at + egui::vec2(120.0, 0.0));
    assert!(w.query_by_label("T1").is_some() && w.query_by_label("T7").is_none());
    fling(&mut w, at, at - egui::vec2(120.0, 0.0));
    assert!(w.query_by_label("T1").is_none() && w.query_by_label("T7").is_some());
    w.hover_at(at);
    for (delta, seen) in [(egui::vec2(-60.0, 0.0), "T13"), (egui::vec2(0.0, 60.0), "T7")] {
        w.event(egui::Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            modifiers: Default::default(),
        });
        for _ in 0..20 {
            w.step();
        }
        assert!(w.query_by_label(seen).is_some(), "{seen}");
    }
}

#[test]
fn tiles_are_moved_removed_and_added() {
    use tidy_ui::{Edit, Tile};
    let mut w = window(numbered(), |ui, names: &mut Vec<String>| {
        ui.set_width(300.0);
        let tiles: Vec<_> = names.iter().map(|name| Tile { name, ..Default::default() }).collect();
        match tidy_ui::edit_tiles(ui, "tiles", &tiles) {
            Some(Edit::Move(from, to)) => {
                let name = names.remove(from);
                names.insert(to, name);
            }
            Some(Edit::Remove(i)) => _ = names.remove(i),
            None => {}
        }
        if ui.button("Add").clicked() {
            names.push("New".into());
        }
    });
    w.run();
    let at = |w: &Harness<Vec<String>>, name| w.get_by_role_and_label(Role::ListItem, name).rect().center();
    let (first, fifth) = (at(&w, "T1"), at(&w, "T5"));
    drag(&mut w, first, fifth, 0);
    assert_eq!(w.state()[..6], ["T2", "T3", "T4", "T5", "T1", "T6"]);
    let (first, fifth) = (at(&w, "T2"), at(&w, "T1"));
    fling(&mut w, first, fifth);
    assert_eq!(w.state()[..6], ["T3", "T4", "T5", "T1", "T2", "T6"]);
    let (first, fifth) = (at(&w, "T2"), at(&w, "T3"));
    fling(&mut w, first, fifth);
    assert_eq!(w.state()[..6], ["T2", "T3", "T4", "T5", "T1", "T6"]);
    let first = fifth;
    // Held at the edge, the page turns.
    let edge = egui::pos2(306.0, first.y);
    drag(&mut w, first, edge, 3);
    let to = w.state().iter().position(|n| n == "T2").unwrap();
    assert!(to >= 6, "{to}");
    assert!(w.query_by_label("T3").is_none());
    let count = w.state().len();
    w.get_by_label("Remove T2").click();
    w.step();
    w.step();
    assert!(w.state().len() == count - 1 && !w.state().contains(&"T2".into()));
    w.get_by_label("Add").click();
    for _ in 0..12 {
        w.step();
    }
    // The page with the new one shows.
    w.get_by_role_and_label(Role::ListItem, "New").focus();
    w.step();
    w.step();
    w.key_press(egui::Key::ArrowLeft);
    w.step();
    w.step();
    assert_eq!(w.state()[count - 2], "New");
    w.key_press(egui::Key::Delete);
    w.step();
    w.step();
    assert!(!w.state().contains(&"New".into()));
}

#[test]
fn a_row_that_is_not_full_is_in_the_middle() {
    let mut w = window(1, |ui, count: &mut usize| {
        ui.set_width(300.0);
        let names = ["1", "2", "3", "4", "5"];
        let tiles: Vec<_> =
            names[..*count].iter().map(|name| tidy_ui::Tile { name, ..Default::default() }).collect();
        tidy_ui::tiles(ui, "tiles", &tiles);
    });
    let mut middle = |count: usize, names: [&str; 2]| {
        *w.state_mut() = count;
        w.run();
        names.map(|n| w.get_by_label(n).rect().center().x).iter().sum::<f32>() / 2.0
    };
    let full = middle(3, ["1", "3"]);
    for (count, names) in [(1, ["1", "1"]), (2, ["1", "2"]), (4, ["4", "4"]), (5, ["4", "5"])] {
        assert!((middle(count, names) - full).abs() < 0.6, "{count}");
    }
}
