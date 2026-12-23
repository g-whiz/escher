use std::time::Duration;

use i_slint_backend_testing::mock_elapsed_time;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{Color, LogicalPosition, Model as _};

use crate::common::{Fixture, PATH, has, saved, select_tile_a, texts};

type Input<'a> = &'a dyn Fn(&Fixture);

const UNDO: (&[Key], &str) = (&[Key::Control], "z");
const REDO: (&[Key], &str) = (&[Key::Control, Key::Shift], "Z");
const OTHER_REDO: (&[Key], &str) = (&[Key::Control], "y");

fn press(fixture: &Fixture, (held, key): (&[Key], &str)) {
    fixture.press_with(held, key);
}

fn colour(fixture: &Fixture) -> Color {
    let row = fixture.window().get_slots().row_data(0);
    row.expect("the slot exists").colour
}

fn painted() -> (Fixture, [Color; 3]) {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 1600.0);
    fixture.enter("*442");
    fixture.wait("the tiling of *442", |window| {
        window.get_summary() == "*442, plane, 2 colours"
    });
    let first = colour(&fixture);
    fixture.activate("Colour 11");
    let second = colour(&fixture);
    fixture.activate("Colour 8");
    let third = colour(&fixture);
    press(&fixture, UNDO);
    let colours = [first, second, third];
    assert_eq!(colour(&fixture), second);
    assert!(first != second && second != third);
    (fixture, colours)
}

fn with_picture(name: &str) -> (Fixture, [Color; 3]) {
    let (fixture, colours) = painted();
    let path = saved(name, [200, 30, 40]);
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.wait("the picture", |window| {
        texts(&fixture)[0] == name && has(window, "Right %")
    });
    fixture.activate("Colour 8");
    press(&fixture, UNDO);
    assert_eq!(colour(&fixture), colours[1]);
    (fixture, colours)
}

fn check_keys_on_typed_text(fixture: &Fixture, field: &str, [_, second, third]: [Color; 3]) {
    fixture.click(fixture.middle_of(field));
    let shown = fixture.text_of(field);
    fixture.press("1");
    let typed = fixture.text_of(field);
    assert_ne!(typed, shown, "{field}");
    for redo in [REDO, OTHER_REDO] {
        press(fixture, redo);
        assert_eq!(fixture.text_of(field), typed, "{field}");
        assert_eq!(colour(fixture), second, "{field}");
    }
    press(fixture, UNDO);
    assert_eq!(fixture.text_of(field), shown, "{field}");
    assert_eq!(colour(fixture), second, "{field}");
    for redo in [REDO, OTHER_REDO] {
        press(fixture, redo);
        assert_eq!(colour(fixture), third, "{field}");
        press(fixture, UNDO);
        assert_eq!(colour(fixture), second, "{field}");
    }
}

fn check_keys_after_enter(fixture: &Fixture, field: &str, text: &str) {
    let shown = fixture.text_of(field);
    fixture.type_into(field, text);
    let entered = fixture.text_of(field);
    assert_ne!(entered, shown, "{field}");
    press(fixture, UNDO);
    assert_eq!(fixture.text_of(field), shown, "{field}");
    press(fixture, REDO);
    assert_eq!(fixture.text_of(field), entered, "{field}");
    press(fixture, UNDO);
    assert_eq!(fixture.text_of(field), shown, "{field}");
}

#[test]
fn keys_act_on_the_typed_text_of_each_field_until_it_is_applied() {
    let (fixture, colours) = with_picture("keys.png");
    fixture.activate("More");
    for (field, text) in [
        ("Right %", "20"),
        ("Down %", "30"),
        ("Turn deg", "45"),
        ("Size %", "150"),
        ("Colour as #rrggbb", "#102030"),
    ] {
        check_keys_on_typed_text(&fixture, field, colours);
        check_keys_after_enter(&fixture, field, text);
        fixture.activate("Colour 8");
        press(&fixture, UNDO);
    }
    for field in ["Signature", PATH] {
        check_keys_on_typed_text(&fixture, field, colours);
    }
    fixture.activate("Look");
    for (more, field) in [
        ("More", "Border as #rrggbb"),
        ("More", "Background as #rrggbb"),
    ] {
        fixture.activate(more);
        check_keys_on_typed_text(&fixture, field, colours);
        check_keys_after_enter(&fixture, field, "#405060");
        press(&fixture, UNDO);
        fixture.activate("Close");
        fixture.activate("Colour 11");
        fixture.activate("Colour 8");
        press(&fixture, UNDO);
        fixture.activate("Look");
        if field.starts_with("Border") {
            fixture.activate("More");
        }
    }
}

#[test]
fn keys_act_on_the_artwork_after_enter_in_the_export_panel() {
    let (fixture, colours) = painted();
    fixture.activate("Export");
    for (field, text) in [
        ("Longer side", "300"),
        ("Path of the exported file", "/tmp/escher-keys.png"),
        ("Width", "200"),
        ("Height", "100"),
    ] {
        if field == "Width" {
            fixture.click(fixture.middle_of("Shape of the image"));
            for _ in 0..20 {
                fixture.press(Key::DownArrow);
            }
            fixture.press(Key::Return);
            assert!(has(fixture.window(), "Width"));
        }
        check_keys_on_typed_text(&fixture, field, colours);
        fixture.type_into(field, text);
        press(&fixture, UNDO);
        assert_eq!(colour(&fixture), colours[0], "{field}");
        assert_eq!(fixture.text_of(field), text);
        press(&fixture, REDO);
        assert_eq!(colour(&fixture), colours[1], "{field}");
    }
    fixture.type_into("Height", "0");
    press(&fixture, UNDO);
    assert_eq!(colour(&fixture), colours[1]);
}

#[test]
fn refused_text_is_not_applied_at_once_or_after_a_while() {
    let (fixture, colours) = painted();
    let window = fixture.window();
    for (text, reason) in [
        ("23", "Bad orbifold, no symmetry group has this signature."),
        ("4*3", "Escher cannot draw 4*3 yet."),
    ] {
        fixture.enter(text);
        fixture.wait(reason, |window| window.get_signature_error() == reason);
        press(&fixture, REDO);
        press(&fixture, OTHER_REDO);
        assert_eq!(colour(&fixture), colours[1], "{text}");
        assert_eq!(window.get_signature_error(), reason);
    }
    fixture.click(fixture.middle_of("Tile A"));
    fixture.type_into(PATH, "/tmp/escher-no-such-picture.png");
    fixture.wait("the message", |window| window.get_picture_error() != "");
    press(&fixture, OTHER_REDO);
    assert_eq!(colour(&fixture), colours[1]);
    assert_ne!(window.get_picture_error(), "");

    fixture.click(fixture.middle_of("Tiling"));
    press(&fixture, REDO);
    assert_eq!(colour(&fixture), colours[2]);
    assert_eq!(window.get_picture_error(), "");
    assert_eq!(window.get_signature_error(), "");
    assert_eq!(window.get_signature().text, "*442");
    assert_eq!(fixture.text_of(PATH), "/tmp/escher-no-such-picture.png");
}

#[test]
fn undo_puts_the_artwork_into_fields_that_were_left_with_other_text() {
    let (fixture, colours) = with_picture("left.png");
    let shown = fixture.text_of("Right %");
    let leave = |field: &str| {
        fixture.click(fixture.middle_of(field));
        fixture.press("7");
        assert!(fixture.text_of(field).contains('7'), "{field}");
        fixture.click(fixture.middle_of("Tiling"));
    };
    leave("Right %");
    leave("Signature");
    fixture.activate("Look");
    fixture.activate("More");
    let border = fixture.text_of("Border as #rrggbb");
    leave("Border as #rrggbb");
    press(&fixture, REDO);
    assert_eq!(colour(&fixture), colours[2]);
    assert_eq!(fixture.text_of("Border as #rrggbb"), border);
    assert_eq!(fixture.window().get_placement_right().text, shown);
    assert_eq!(fixture.window().get_signature().text, "*442");
}

#[test]
fn undo_after_enter_withdraws_a_signature_and_a_picture() {
    let (fixture, colours) = painted();
    let window = fixture.window();
    fixture.enter("*632");
    press(&fixture, UNDO);
    assert_eq!(window.get_signature().text, "*442");
    assert_eq!(colour(&fixture), colours[1]);
    let path = saved("withdrawn.png", [200, 30, 40]);
    fixture.click(fixture.middle_of("Tile A"));
    fixture.type_into(PATH, &path.to_string_lossy());
    press(&fixture, UNDO);
    assert_eq!(colour(&fixture), colours[1]);
    fixture.click(fixture.middle_of("Tile B"));
    let other = saved("not-withdrawn.png", [20, 30, 200]);
    fixture.type_into(PATH, &other.to_string_lossy());
    fixture.wait("the other picture", |_| {
        texts(&fixture)[1] == "not-withdrawn.png"
    });
    assert_eq!(texts(&fixture)[0], "Plain colour");
    assert_eq!(window.get_summary(), "*442, plane, 2 colours");
    press(&fixture, UNDO);
    assert_eq!(texts(&fixture), ["Plain colour"; 2]);
    press(&fixture, REDO);
    assert_eq!(texts(&fixture)[1], "not-withdrawn.png");
}

#[test]
fn field_keeps_a_signature_while_its_request_runs() {
    let (fixture, colours) = painted();
    let window = fixture.window();
    fixture.enter("*632");
    press(&fixture, REDO);
    assert_eq!(colour(&fixture), colours[2]);
    assert_eq!(window.get_signature().text, "*632");
    fixture.wait("the tiling of *632", |window| {
        window.get_summary() == "*632, plane, 2 colours"
    });
    assert_eq!(window.get_signature().text, "*632");

    fixture.enter("4*3");
    fixture.click(fixture.middle_of("Tile A"));
    fixture.type_into(PATH, "/tmp/escher-no-such-picture.png");
    press(&fixture, UNDO);
    assert_eq!(window.get_signature().text, "4*3");
    fixture.wait("the refusal", |window| {
        window.get_signature_error() == "Escher cannot draw 4*3 yet."
    });
    assert_eq!(window.get_signature().text, "4*3");
    fixture.click(fixture.middle_of("Signature"));
    press(&fixture, UNDO);
    assert_eq!(window.get_summary(), "*632, plane, 2 colours");
}

#[test]
fn signature_that_a_refused_entry_replaced_is_not_applied() {
    let (fixture, colours) = painted();
    let window = fixture.window();
    fixture.enter("*632");
    fixture.enter("23");
    assert_eq!(window.get_signature().text, "23");
    fixture.element("Signature").set_accessible_value("*632");
    for keys in [UNDO, REDO] {
        press(&fixture, keys);
        assert_eq!(colour(&fixture), colours[1]);
    }
    assert_eq!(window.get_summary(), "*442, plane, 2 colours");
}

#[test]
fn path_whose_opening_was_dropped_is_not_applied() {
    let (fixture, colours) = with_picture("dropped.png");
    let path = saved("never-opened.png", [20, 30, 200]);
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.activate("Remove");
    press(&fixture, UNDO);
    assert_eq!(texts(&fixture)[0], "Plain colour");
    fixture.click(fixture.middle_of("Tiling"));
    press(&fixture, UNDO);
    assert_eq!(texts(&fixture)[0], "dropped.png");
    assert_eq!(colour(&fixture), colours[1]);

    fixture.type_into(PATH, &path.to_string_lossy());
    press(&fixture, UNDO);
    press(&fixture, UNDO);
    assert_eq!(texts(&fixture)[0], "dropped.png");
}

fn wheel(fixture: &Fixture, key: Key, position: LogicalPosition) {
    fixture.press(key);
    fixture.send(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y: 60.0,
    });
    fixture.send(WindowEvent::KeyReleased { text: key.into() });
}

#[test]
fn wheel_steps_and_arrow_keys_on_a_picture_are_one_step() {
    let (fixture, _) = with_picture("run.png");
    let at = select_tile_a(&fixture);
    let scale = |fixture: &Fixture| wheel(fixture, Key::Control, at);
    let turn = |fixture: &Fixture| wheel(fixture, Key::Shift, at);
    let go = |fixture: &Fixture| {
        for key in [
            Key::LeftArrow,
            Key::RightArrow,
            Key::UpArrow,
            Key::LeftArrow,
        ] {
            fixture.press(key);
        }
    };
    let runs: [(&str, Input<'_>); 3] = [("Size %", &scale), ("Turn deg", &turn), ("Right %", &go)];
    for (field, step) in runs {
        let before = fixture.text_of(field);
        for shift in [1.0, 2.0, 3.0] {
            step(&fixture);
            assert_ne!(fixture.text_of(field), before, "{field}");
            fixture.send(WindowEvent::PointerMoved {
                position: LogicalPosition::new(at.x + shift, at.y),
            });
        }
        press(&fixture, UNDO);
        assert_eq!(fixture.text_of(field), before, "{field}");
    }
}

#[test]
fn buttons_are_disabled_while_a_drag_moves() {
    let (fixture, _) = painted();
    let enabled = || ["Undo", "Redo"].map(|label| fixture.is_enabled(label));
    let from = fixture.middle_of("Tiling");
    let to = LogicalPosition::new(from.x + 20.0, from.y);
    let button = PointerEventButton::Left;
    assert_eq!(enabled(), [true; 2]);
    fixture.send(WindowEvent::PointerPressed {
        position: from,
        button,
    });
    assert_eq!(enabled(), [true; 2]);
    fixture.send(WindowEvent::PointerMoved { position: to });
    assert_eq!(enabled(), [false; 2]);
    fixture.send(WindowEvent::PointerReleased {
        position: to,
        button,
    });
    assert_eq!(enabled(), [true; 2]);
}

#[test]
fn buttons_undo_and_redo_and_are_disabled_without_a_step() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 1600.0);
    let enabled = || ["Undo", "Redo"].map(|label| fixture.is_enabled(label));
    assert_eq!(enabled(), [false, false]);
    let first = colour(&fixture);
    fixture.activate("Colour 11");
    let second = colour(&fixture);
    assert_eq!(enabled(), [true, false]);
    fixture.click(fixture.middle_of("Undo"));
    assert_eq!((colour(&fixture), enabled()), (first, [false, true]));
    fixture.click(fixture.middle_of("Redo"));
    assert_eq!((colour(&fixture), enabled()), (second, [true, false]));
    fixture.enter("*442");
    fixture.wait("the tiling of *442", |window| {
        window.get_summary() == "*442, plane, 2 colours"
    });
    fixture.activate("Undo");
    assert_eq!(
        fixture.window().get_summary(),
        "*642, hyperbolic plane, 2 colours"
    );
    assert_eq!(fixture.window().get_signature().text, "*642");
}

#[test]
fn slider_change_is_one_step_from_the_press_to_the_release() {
    let (fixture, colours) = painted();
    fixture.activate("More");
    let hue = fixture.middle_of("Hue");
    let button = PointerEventButton::Left;
    let at = |shift: f32| LogicalPosition::new(hue.x + shift, hue.y);
    fixture.send(WindowEvent::PointerMoved { position: at(0.0) });
    fixture.send(WindowEvent::PointerPressed {
        position: at(0.0),
        button,
    });
    for shift in [10.0, 20.0, 30.0] {
        fixture.send(WindowEvent::PointerMoved {
            position: at(shift),
        });
        let changed = colour(&fixture);
        press(&fixture, UNDO);
        assert_eq!(colour(&fixture), changed);
    }
    fixture.send(WindowEvent::PointerReleased {
        position: at(30.0),
        button,
    });
    press(&fixture, UNDO);
    assert_eq!(colour(&fixture), colours[1]);
    fixture.activate("Look");
    let border = fixture.element("Border").accessible_value();
    for width in ["8", "12"] {
        fixture.element("Border").set_accessible_value(width);
    }
    press(&fixture, UNDO);
    let shown = fixture.element("Border").accessible_value();
    assert_eq!(shown.as_deref(), Some("8"));
    press(&fixture, UNDO);
    assert_eq!(fixture.element("Border").accessible_value(), border);
}

#[test]
fn slider_change_without_a_release_ends_with_the_undo_button_or_the_focus() {
    let (fixture, colours) = painted();
    fixture.activate("More");
    fixture.click(fixture.middle_of("Brightness"));
    press(&fixture, UNDO);
    let leave = || {
        fixture.press(Key::Tab);
        mock_elapsed_time(Duration::from_millis(1));
        press(&fixture, UNDO);
    };
    let click = || fixture.activate("Undo");
    let ways: [&dyn Fn(); 2] = [&click, &leave];
    for take_back in ways {
        assert_eq!(colour(&fixture), colours[1]);
        fixture.press(Key::LeftArrow);
        let changed = colour(&fixture);
        assert_ne!(changed, colours[1]);
        press(&fixture, UNDO);
        assert_eq!(colour(&fixture), changed);
        take_back();
        assert_eq!(colour(&fixture), colours[1]);
    }
}

#[test]
fn canvas_takes_the_keys_when_the_field_with_the_focus_is_gone() {
    let (fixture, colours) = with_picture("focus.png");
    let window = fixture.window();
    let settle = || mock_elapsed_time(Duration::from_millis(1));
    let check = |what: &str| {
        settle();
        fixture.wait(what, |window| {
            fixture.press("+");
            window.get_zoom() == "Zoom 110%"
        });
        fixture.press(Key::Home);
    };
    fixture.click(fixture.middle_of("Right %"));
    settle();
    fixture.activate("Remove");
    check("placement");
    fixture.activate("More");
    let field = "Colour as #rrggbb";
    fixture.click(fixture.middle_of(field));
    settle();
    fixture.press("+");
    assert_eq!(window.get_zoom(), "Zoom 100%");
    fixture.activate("Fewer");
    check("colour");
    for (panel, field) in [("Look", "Border as #rrggbb"), ("Export", "Longer side")] {
        fixture.activate(panel);
        if panel == "Look" {
            fixture.activate("More");
        }
        fixture.click(fixture.middle_of(field));
        settle();
        fixture.activate("Close");
        check(panel);
    }
    fixture.click(fixture.middle_of(PATH));
    settle();
    fixture.activate("Colour 11");
    fixture.enter("*222");
    fixture.click(fixture.middle_of(PATH));
    settle();
    fixture.wait("the tiling of *222", |window| {
        window.get_picture_hint() == "This symmetry takes no pictures."
    });
    check("path");
    press(&fixture, UNDO);
    assert_eq!(colour(&fixture), colours[1]);
}

#[test]
fn field_keeps_the_focus_when_other_fields_disappear() {
    let (fixture, _) = with_picture("kept.png");
    fixture.click(fixture.middle_of("Signature"));
    mock_elapsed_time(Duration::from_millis(1));
    fixture.activate("Remove");
    mock_elapsed_time(Duration::from_millis(1));
    fixture.press("7");
    assert!(fixture.window().get_signature().text.contains('7'));
}

#[test]
fn escape_restores_the_picture_after_a_drag_in_the_source_panel() {
    let (fixture, _) = with_picture("source.png");
    let window = fixture.window();
    let from = fixture.middle_of("Picture");
    let to = LogicalPosition::new(from.x + 20.0, from.y + 10.0);
    let button = PointerEventButton::Left;
    fixture.send(WindowEvent::PointerPressed {
        position: from,
        button,
    });
    fixture.send(WindowEvent::PointerMoved { position: to });
    assert_ne!(window.get_placement_right().text, "0");
    fixture.press(Key::Escape);
    assert_eq!(window.get_placement_right().text, "0");
    fixture.send(WindowEvent::PointerMoved { position: from });
    assert_eq!(window.get_placement_right().text, "0");
}
