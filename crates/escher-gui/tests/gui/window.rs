use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{LogicalPosition, SharedString};

use crate::common::Fixture;

#[test]
fn signature_field_changes_the_tiling_and_the_model_control() {
    let fixture = Fixture::open();
    let window = fixture.window();
    assert!(window.get_hyperbolic());
    for (text, summary, hyperbolic) in [
        ("*442", "*442, plane, 2 colours", false),
        ("532", "532, sphere, 1 colour", false),
        (
            "*(100)(100)(100)(100)(100)(100)(100)(100)",
            "*(100)(100)(100)(100)(100)(100)(100)(100), hyperbolic plane, 2 colours",
            true,
        ),
    ] {
        let before = window.get_canvas();
        fixture.enter(text);
        fixture.wait(summary, |window| window.get_summary() == summary);
        assert_eq!(window.get_hyperbolic(), hyperbolic, "{text}");
        fixture.wait_for_another(&before);
    }
}

#[test]
fn refused_signature_keeps_the_tiling_and_shows_the_reason() {
    let fixture = Fixture::open();
    let window = fixture.window();
    let summary = window.get_summary();
    for (text, reason) in [
        (
            "*6x2",
            "At character 4: order 2 after a boundary and a handle or crosscap is ambiguous.",
        ),
        ("23", "Bad orbifold, no symmetry group has this signature."),
        ("  ", "The signature is empty."),
        ("4*3", "Escher cannot draw 4*3 yet."),
    ] {
        fixture.enter(text);
        fixture.wait(reason, |window| window.get_signature_error() == reason);
        assert_eq!(window.get_summary(), summary);
        assert_eq!(window.get_signature(), text);
    }
    fixture.enter("*732");
    fixture.wait("the tiling of *732", |window| {
        window.get_summary() == "*732, hyperbolic plane, 2 colours"
    });
    assert_eq!(window.get_signature_error(), "");
}

#[test]
fn spaces_around_a_signature_are_ignored_and_the_wrong_character_is_selected() {
    let fixture = Fixture::open();
    let window = fixture.window();
    fixture.enter(" \u{a0}*442 ");
    fixture.wait("the tiling of *442", |window| {
        window.get_summary() == "*442, plane, 2 colours"
    });
    assert_eq!(window.get_signature_error(), "");
    fixture.enter(" \u{a0}*7q2 ");
    assert_eq!(
        window.get_signature_error(),
        "At character 5: unexpected character 'q'."
    );
    fixture.press("3");
    assert_eq!(window.get_signature(), " \u{a0}*732 ");
}

#[test]
fn text_typed_while_a_tiling_is_built_stays() {
    let fixture = Fixture::open();
    let window = fixture.window();
    fixture.enter("*442");
    fixture.press("6");
    let typed = window.get_signature();
    fixture.wait("the tiling of *442", |window| {
        window.get_summary() == "*442, plane, 2 colours"
    });
    fixture.press("3");
    assert_eq!(window.get_signature(), format!("{typed}3"));
}

#[test]
fn buttons_drag_or_turn_the_tiling_and_home_brings_it_back() {
    let fixture = Fixture::open();
    let window = fixture.window();
    let middle = fixture.middle_of("Tiling");
    let at = |x: f32, y: f32| LogicalPosition::new(middle.x + x, middle.y + y);
    let home = window.get_canvas();
    for (button, slides) in [
        (PointerEventButton::Left, true),
        (PointerEventButton::Middle, true),
        (PointerEventButton::Right, false),
    ] {
        fixture.send(WindowEvent::PointerPressed {
            position: at(40.0, 0.0),
            button,
        });
        assert!(!window.get_away_from_home());
        fixture.send(WindowEvent::PointerMoved {
            position: at(100.0, 0.0),
        });
        assert_eq!(window.get_away_from_home(), slides, "{button:?}");
        let position = at(70.0, 70.0);
        fixture.send(WindowEvent::PointerMoved { position });
        assert!(window.get_away_from_home(), "{button:?}");
        fixture.wait_for_another(&home);
        fixture.send(WindowEvent::PointerReleased { position, button });
        fixture.element("Home").invoke_accessible_default_action();
        assert!(!window.get_away_from_home());
        fixture.wait_for_the_same(&home);
    }
}

#[test]
fn escape_takes_a_drag_back_and_the_release_of_a_second_button_ends_one() {
    let fixture = Fixture::open();
    let window = fixture.window();
    let middle = fixture.middle_of("Tiling");
    let at = |x: f32| LogicalPosition::new(middle.x + x, middle.y);
    let press = |x, button| {
        fixture.send(WindowEvent::PointerPressed {
            position: at(x),
            button,
        });
    };
    let release = |x, button| {
        fixture.send(WindowEvent::PointerReleased {
            position: at(x),
            button,
        });
    };
    press(0.0, PointerEventButton::Left);
    fixture.send(WindowEvent::PointerMoved { position: at(50.0) });
    assert!(window.get_away_from_home());
    fixture.press(Key::Escape);
    assert!(!window.get_away_from_home());
    release(50.0, PointerEventButton::Left);

    press(0.0, PointerEventButton::Left);
    press(0.0, PointerEventButton::Right);
    release(0.0, PointerEventButton::Right);
    let outside = LogicalPosition::new(20.0, middle.y);
    fixture.send(WindowEvent::PointerMoved { position: outside });
    fixture.send(WindowEvent::PointerReleased {
        position: outside,
        button: PointerEventButton::Left,
    });
    fixture.send(WindowEvent::PointerMoved { position: at(80.0) });
    assert!(!window.get_away_from_home());
    press(0.0, PointerEventButton::Left);
    fixture.send(WindowEvent::PointerMoved { position: at(50.0) });
    assert!(window.get_away_from_home());
}

#[test]
fn wheel_and_keys_move_the_view_without_waiting_for_a_picture() {
    let fixture = Fixture::open();
    let window = fixture.window();
    let position = fixture.middle_of("Tiling");
    for _ in 0..3 {
        fixture.send(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: 60.0,
        });
    }
    assert_eq!(window.get_zoom(), "Zoom 133%");
    for (key, zoom) in [("+", "Zoom 146%"), ("-", "Zoom 133%")] {
        fixture.press(key);
        assert_eq!(window.get_zoom(), zoom);
    }
    fixture.press(Key::Home);
    assert_eq!(window.get_zoom(), "Zoom 100%");
    for key in [SharedString::from("["), "]".into(), Key::UpArrow.into()] {
        assert!(!window.get_away_from_home());
        fixture.press(key);
        assert!(window.get_away_from_home());
        fixture.press(Key::Home);
    }
    for _ in 0..100 {
        fixture.press(Key::RightArrow);
    }
    assert_eq!(window.get_message(), "The view cannot move further.");
    fixture
        .element("Home view")
        .invoke_accessible_default_action();
    assert_eq!(window.get_message(), "");
    assert!(!window.get_away_from_home());
    fixture.press(Key::Tab);
    assert!(!window.get_panels_shown());
}

#[test]
fn model_control_changes_the_picture() {
    let fixture = Fixture::open();
    let window = fixture.window();
    fixture.click(fixture.middle_of("Signature"));
    fixture.press(Key::Backtab);
    fixture.press(Key::Backtab);
    for (label, bounded) in [("Half-plane", false), ("Band", false), ("Klein disk", true)] {
        let before = window.get_canvas();
        fixture.press(Key::DownArrow);
        let shown = fixture.element("Model").accessible_value();
        assert_eq!(shown.as_deref(), Some(label));
        fixture.wait_for_another(&before);
        let canvas = window.get_canvas().to_rgb8().expect("a picture is shown");
        let corner = canvas.as_slice().first().expect("the picture has pixels");
        assert_eq!(
            [corner.r, corner.g, corner.b] == [255; 3],
            bounded,
            "{label}"
        );
    }
}
