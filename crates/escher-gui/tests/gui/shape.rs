use slint::LogicalSize;
use slint::platform::Key;

use crate::common::{Fixture, PATH, has, saved, select_tile_a, texts};

const SHAPE_PROBLEM: &str = "The shape is too extreme to build accurately.";

fn open(text: &str, summary: &str) -> Fixture {
    let fixture = Fixture::open();
    fixture.resize(1240.0, 820.0);
    let first = fixture.window().get_canvas();
    fixture.enter(text);
    fixture.wait(summary, |window| window.get_summary() == summary);
    fixture.wait_for_another(&first);
    fixture.activate("Shape");
    fixture
}

fn torus() -> Fixture {
    open("o", "o, plane, 2 colours")
}

fn undo(fixture: &Fixture) {
    fixture.press_with(&[Key::Control], "z");
}

fn value(fixture: &Fixture, label: &str) -> f64 {
    let text = fixture.text_of(label);
    text.parse().expect("a slider has a number")
}

#[test]
fn slide_changes_the_canvas_in_one_step() {
    let fixture = torus();
    let first = fixture.window().get_canvas();
    fixture.drag_slider("Proportions", &[0.6, 0.7, 0.8]);
    assert_ne!(fixture.text_of("Proportions as a number"), "1");
    fixture.wait_for_another(&first);
    undo(&fixture);
    assert_eq!(fixture.text_of("Proportions as a number"), "1");
    assert!(value(&fixture, "Proportions").abs() < 0.01);
    fixture.wait_for_the_same(&first);
    undo(&fixture);
    assert_ne!(fixture.window().get_summary(), "o, plane, 2 colours");
}

#[test]
fn typed_values_move_the_slider_and_refused_text_stays() {
    let fixture = torus();
    let (field, slider) = ("Slant as a number", "Slant");
    fixture.type_into(field, "0,25");
    assert_eq!(fixture.text_of(field), "0.25");
    assert!((value(&fixture, slider) - 0.25).abs() < 0.01);
    fixture.type_into(field, "9");
    assert_eq!(fixture.text_of(field), "0.5");
    fixture.type_into(field, "9");
    assert_eq!(fixture.text_of(field), "0.5");
    fixture.type_into(field, "wide");
    assert_eq!(fixture.text_of(field), "wide");
    let problem = "Type a number, such as 1.5.";
    assert!(has(fixture.window(), problem));
    fixture.click(fixture.middle_of("Tiling"));
    undo(&fixture);
    assert!(!has(fixture.window(), problem));
    assert_eq!(fixture.text_of(field), "0.25");
    fixture.type_into("Proportions as a number", "2");
    fixture.activate("Reset the shape");
    assert_eq!(fixture.text_of(field), "0");
    assert_eq!(fixture.text_of("Proportions as a number"), "1");
    fixture.type_into(field, "wide");
    fixture.activate("Reset the shape");
    assert_eq!(fixture.text_of(field), "0");
    assert!(!has(fixture.window(), problem));
}

#[test]
fn refused_text_leaves_the_field_with_another_symmetry_and_the_same_one_again() {
    let fixture = open("*2222", "*2222, plane, 2 colours");
    let (field, problem) = ("Proportions as a number", "Type a number, such as 1.5.");
    for signature in ["22*", "22*"] {
        fixture.type_into(field, "wide");
        assert!(has(fixture.window(), problem));
        fixture.enter(signature);
        fixture.wait("the symmetry", |window| !has(window, problem));
        assert!(fixture.window().get_summary().starts_with(signature));
        assert_eq!(fixture.text_of(field), "1");
    }
}

#[test]
fn slider_returns_to_the_last_shape_that_could_be_built() {
    let fixture = open("*22222222", "*22222222, hyperbolic plane, 2 colours");
    for (field, text) in [
        ("Side 1 as a number", "3.5"),
        ("Side 2 as a number", "3.5"),
        ("Side 3 as a number", "0.5"),
        ("Side 4 as a number", "3.5"),
    ] {
        fixture.type_into(field, text);
        assert!(!has(fixture.window(), SHAPE_PROBLEM), "{field}");
    }
    let (field, slider) = ("Width as a number", "Width");
    let end = fixture.hold_slider(slider, &[0.4, 0.3, 0.0]);
    assert!(has(fixture.window(), SHAPE_PROBLEM));
    assert!((value(&fixture, slider) - 0.5).abs() < 0.01);
    assert_ne!(fixture.text_of(field), "0.5");
    fixture.release(end);
    assert!(has(fixture.window(), SHAPE_PROBLEM));
    let shown = fixture.text_of(field).parse::<f64>();
    let shown = shown.expect("the field has a number");
    assert!(shown > 0.5);
    assert!((value(&fixture, slider) - shown).abs() < 0.01);
    fixture.type_into(field, "0.5");
    assert_eq!(fixture.text_of(field), "0.5");
    assert!((value(&fixture, slider) - shown).abs() < 0.01);
    assert!(has(fixture.window(), SHAPE_PROBLEM));
    fixture.type_into(field, "1");
    assert!(!has(fixture.window(), SHAPE_PROBLEM));
}

#[test]
fn focus_stays_during_undo_of_a_shape() {
    let fixture = torus();
    fixture.type_into("Slant as a number", "0.25");
    fixture.type_into("Slant as a number", "0.5");
    undo(&fixture);
    assert_eq!(fixture.text_of("Slant as a number"), "0.25");
    fixture.press("7");
    assert!(fixture.text_of("Slant as a number").contains('7'));

    fixture.activate("Close");
    select_tile_a(&fixture);
    let path = saved("shape.png", [200, 30, 40]);
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.wait("the picture", |window| {
        texts(&fixture)[0] == "shape.png" && has(window, "Right %")
    });
    fixture.activate("Shape");
    let default = fixture.window().get_canvas();
    fixture.type_into("Proportions as a number", "2");
    fixture.activate("Close");
    fixture.click(fixture.middle_of("Right %"));
    fixture.wait_for_another(&default);
    let wide = fixture.window().get_canvas();
    undo(&fixture);
    fixture.press("7");
    assert_eq!(fixture.text_of("Right %").matches('7').count(), 1);
    fixture.wait_for_another(&wide);
    fixture.press("7");
    assert_eq!(fixture.text_of("Right %").matches('7').count(), 2);
}

#[test]
fn shape_panel_is_there_only_for_symmetries_with_parameters() {
    let fixture = torus();
    let window = fixture.window();
    fixture.activate("Look");
    assert!(!has(window, "Proportions") && has(window, "Border 1"));
    fixture.activate("Shape");
    assert!(has(window, "Proportions") && !has(window, "Border 1"));
    fixture.click(fixture.middle_of("Slant as a number"));
    fixture.enter("*632");
    fixture.wait("the tiling of *632", |window| {
        window.get_summary() == "*632, plane, 2 colours"
    });
    assert!(!has(window, "Shape") && !has(window, "Proportions"));
    assert!(has(window, "Tile A"));
    undo(&fixture);
    assert!(has(window, "Shape") && !has(window, "Proportions"));
}

#[test]
fn thumbnail_of_the_present_symmetry_keeps_the_shape_and_its_signature_does_not() {
    let fixture = torus();
    fixture.type_into("Slant as a number", "0.25");
    fixture.activate("Plane");
    fixture.resize(1000.0, 1600.0);
    fixture.activate("o");
    assert_eq!(fixture.text_of("Slant as a number"), "0.25");
    fixture.enter("o");
    fixture.wait("the default shape", |_| {
        fixture.text_of("Slant as a number") == "0"
    });
    undo(&fixture);
    assert_eq!(fixture.text_of("Slant as a number"), "0.25");
}

#[test]
fn five_rows_and_the_toolbar_fit_the_smallest_window() {
    let fixture = open("*22222222", "*22222222, hyperbolic plane, 2 colours");
    fixture.resize(960.0, 560.0);
    let last = fixture.element("Width as a number");
    let bottom = last.absolute_position().y + last.size().height;
    assert!(bottom < 560.0, "{bottom}");
    let export = fixture.element("Export");
    let LogicalSize { width, .. } = export.size();
    let right = export.absolute_position().x + width;
    assert!(right <= 960.0, "{right}");
}

#[test]
fn drag_on_a_second_slider_is_one_step() {
    let fixture = torus();
    let fields = ["Proportions as a number", "Slant as a number"];
    let shown = || fields.map(|field| fixture.text_of(field));
    fixture.drag_slider("Proportions", &[0.6, 0.7]);
    let first = shown();
    fixture.drag_slider("Slant", &[0.2, 0.3, 0.4]);
    let second = shown();
    assert_ne!(first, second);
    fixture.press(Key::RightArrow);
    assert_ne!(shown(), second);
    let third = shown();
    fixture.drag_slider("Proportions", &[0.2, 0.3]);
    for expected in [third, second, first] {
        undo(&fixture);
        assert_eq!(shown(), expected);
    }
    undo(&fixture);
    assert_eq!(shown(), ["1", "0"]);
}

#[test]
fn slide_ends_when_the_panel_closes() {
    let fixture = torus();
    let field = "Proportions as a number";
    for closes in [
        |fixture: &Fixture| fixture.press_with(&[Key::Control], "e"),
        |fixture: &Fixture| fixture.activate("Look"),
        |fixture: &Fixture| fixture.activate("Close"),
    ] {
        fixture.hold_slider("Proportions", &[0.6, 0.7]);
        closes(&fixture);
        assert!(!has(fixture.window(), field));
        undo(&fixture);
        fixture.activate("Shape");
        assert_eq!(fixture.text_of(field), "1");
        fixture.release(fixture.middle_of("Tiling"));
    }
}

#[test]
fn keys_work_after_undo_removed_the_slider_with_the_focus() {
    let fixture = torus();
    let field = "Proportions as a number";
    fixture.drag_slider("Proportions", &[0.6, 0.7]);
    let wide = fixture.text_of(field);
    undo(&fixture);
    undo(&fixture);
    assert!(!has(fixture.window(), field));
    for _ in 0..2 {
        fixture.press_with(&[Key::Control], "y");
    }
    fixture.activate("Shape");
    assert_eq!(fixture.text_of(field), wide);
}
