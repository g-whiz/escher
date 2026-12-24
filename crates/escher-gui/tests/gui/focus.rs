use std::path::PathBuf;
use std::time::Duration;

use escher_gui::MainWindow;
use i_slint_backend_testing::mock_elapsed_time;
use slint::platform::Key;

use crate::common::{Fixture, has};

fn settle() {
    mock_elapsed_time(Duration::from_millis(1));
}

fn focus(fixture: &Fixture, field: &str, key: Key, steps: usize) {
    fixture.click(fixture.middle_of(field));
    settle();
    for _ in 0..steps {
        fixture.press(key);
        settle();
    }
    fixture.press("+");
    assert_eq!(fixture.window().get_zoom(), "Zoom 100%");
}

fn check_canvas_has_the_keys(fixture: &Fixture, what: &str) {
    settle();
    fixture.press("+");
    assert_eq!(fixture.window().get_zoom(), "Zoom 110%", "{what}");
    fixture.press(Key::Home);
}

fn enter(fixture: &Fixture, text: &str) {
    let first = fixture.window().get_canvas();
    fixture.enter(text);
    fixture.wait_for_another(&first);
}

fn check_undo_removes(fixture: &Fixture, control: &str) {
    assert!(has(fixture.window(), control));
    let first = fixture.window().get_canvas();
    fixture.press_with(&[Key::Control], "z");
    fixture.wait_for_another(&first);
    assert!(!has(fixture.window(), control));
    check_canvas_has_the_keys(fixture, control);
}

#[test]
fn canvas_takes_the_keys_when_undo_removes_the_check_box_with_the_focus() {
    let fixture = Fixture::open();
    enter(&fixture, "*532");
    fixture.activate("Look");
    fixture.activate("More");
    focus(&fixture, "Border as #rrggbb", Key::Backtab, 5);
    let shaded = || fixture.element("Shaded ball").accessible_checked();
    let first = shaded();
    fixture.press(Key::Space);
    assert_ne!(shaded(), first);
    fixture.press_with(&[Key::Control], "z");
    assert_eq!(shaded(), first);
    check_undo_removes(&fixture, "Shaded ball");
}

#[test]
fn canvas_takes_the_keys_when_undo_removes_the_model_list_with_the_focus() {
    let fixture = Fixture::open();
    enter(&fixture, "*442");
    enter(&fixture, "*732");
    focus(&fixture, "Signature", Key::Backtab, 4);
    fixture.press(Key::DownArrow);
    let shown = fixture.element("Model").accessible_value();
    assert_eq!(shown.as_deref(), Some("Half-plane"));
    check_undo_removes(&fixture, "Model");
}

#[test]
fn canvas_takes_the_keys_when_undo_removes_the_shape_button_with_the_focus() {
    let fixture = Fixture::open();
    enter(&fixture, "*2222");
    focus(&fixture, "Signature", Key::Backtab, 3);
    check_undo_removes(&fixture, "Shape");
}

#[test]
fn canvas_takes_the_keys_when_a_button_of_the_export_with_the_focus_goes() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("focus-export");
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let path = folder.join("a.png");
    std::fs::write(&path, "old").expect("the file is written");
    let field = "Path of the exported file";
    let start = "Export image";
    let shows_start = |window: &MainWindow| has(window, start);
    let asks = |window: &MainWindow| has(window, "Keep");
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    fixture.activate("Export");
    fixture.type_into("Longer side", "40");
    fixture.type_into(field, &path.to_string_lossy());
    for (answer, steps) in [("Keep", 3), ("Replace", 2)] {
        focus(&fixture, field, Key::Tab, 2);
        fixture.press(Key::Return);
        fixture.wait("the question", asks);
        check_canvas_has_the_keys(&fixture, start);
        focus(&fixture, field, Key::Tab, steps);
        fixture.press(Key::Return);
        fixture.wait("the end of the question", shows_start);
        check_canvas_has_the_keys(&fixture, answer);
    }
    fixture.type_into("Longer side", "4096");
    fixture.activate(start);
    fixture.wait("the question", asks);
    fixture.activate("Replace");
    focus(&fixture, field, Key::Tab, 2);
    fixture.press(Key::Return);
    fixture.wait("the end of the export", shows_start);
    check_canvas_has_the_keys(&fixture, "Cancel");
}
