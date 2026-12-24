use escher_gui::MainWindow;
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::platform::{Key, WindowEvent};

use crate::common::{Fixture, has, select_tile_a, texts};

fn open(text: &str, summary: &str) -> Fixture {
    let fixture = Fixture::open();
    fixture.resize(1240.0, 820.0);
    let first = fixture.window().get_canvas();
    fixture.enter(text);
    fixture.wait(summary, |window| window.get_summary() == summary);
    fixture.wait_for_another(&first);
    fixture.activate("Tiles");
    fixture.wait("the numbers", |window| has(window, "12 colours"));
    fixture
}

fn previews(window: &MainWindow) -> Vec<String> {
    ElementQuery::from_root(window)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .iter()
        .filter_map(ElementHandle::accessible_label)
        .filter_map(|label| label.strip_prefix("Colouring ").map(str::to_owned))
        .collect()
}

fn choose_number(fixture: &Fixture, number: &str, note: &str) {
    fixture.click(fixture.middle_of(number));
    fixture.wait(note, |window| has(window, note));
}

fn is_chosen(fixture: &Fixture, label: &str) -> bool {
    fixture.element(label).accessible_checked() == Some(true)
}

#[test]
fn chosen_preview_colours_the_canvas_and_undo_takes_it_back() {
    let fixture = open("*442", "*442, plane, 2 colours");
    let window = fixture.window();
    fixture.wait("the default colouring", |window| previews(window) == ["2a"]);
    assert!(is_chosen(&fixture, "2 colours") && is_chosen(&fixture, "Colouring 2a"));
    choose_number(&fixture, "4 colours", "11 colourings with 4 colours");
    fixture.wait("the first previews", |window| previews(window).len() == 11);
    assert!(!is_chosen(&fixture, "Colouring 4a"));
    assert_eq!(window.get_summary(), "*442, plane, 2 colours");
    let first = window.get_canvas();
    fixture.click(fixture.middle_of("Colouring 4b"));
    assert_eq!(window.get_summary(), "*442, plane, 4 colours");
    fixture.wait_for_another(&first);
    assert!(is_chosen(&fixture, "Colouring 4b") && !is_chosen(&fixture, "Colouring 4a"));
    fixture.wait("the count of 3 colours", |_| {
        !fixture.is_enabled("3 colours")
    });
    fixture.press_with(&[Key::Control], "z");
    assert_eq!(window.get_summary(), "*442, plane, 2 colours");
    assert!(is_chosen(&fixture, "2 colours"));
    fixture.wait_for_the_same(&first);
    fixture.activate("Close");
    assert_eq!(texts(&fixture).len(), 2);
    select_tile_a(&fixture);
}

#[test]
fn list_of_thousands_shows_the_visible_previews_and_scrolls_to_the_others() {
    let fixture = open("*22222", "*22222, hyperbolic plane, 2 colours");
    let window = fixture.window();
    choose_number(&fixture, "8 colours", "3740 colourings with 8 colours");
    fixture.wait("the first previews", |window| {
        previews(window).first().is_some_and(|first| first == "8a")
    });
    let shown = previews(window);
    assert!(shown.len() < 40, "{shown:?}");
    let position = fixture.middle_of("Colouring 8a");
    let scroll = |delta_y| {
        fixture.send(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y,
        });
    };
    scroll(-50_000.0);
    fixture.wait("other previews", |window| {
        let present = previews(window);
        !present.is_empty() && present.iter().all(|name| !shown.contains(name))
    });
    let middle = previews(window);
    scroll(-1.0e6);
    fixture.wait("the last previews", |window| {
        let present = previews(window);
        !present.is_empty() && present.iter().all(|name| !middle.contains(name))
    });
    let last = previews(window);
    assert!(last.len() < 40, "{last:?}");
    let last = last.last().expect("the list has an end");
    fixture.activate(&format!("Colouring {last}"));
    assert_eq!(window.get_summary(), "*22222, hyperbolic plane, 8 colours");
    choose_number(&fixture, "4 colours", "65 colourings with 4 colours");
    fixture.wait("the start of the list", |window| {
        previews(window).first().is_some_and(|first| first == "4a")
    });
}

#[test]
fn tiles_panel_takes_the_place_of_the_others_and_fits_the_smallest_window() {
    let fixture = open("*442", "*442, plane, 2 colours");
    let window = fixture.window();
    fixture.resize(960.0, 560.0);
    assert!(has(window, "4 colours") && !fixture.is_enabled("Tiles"));
    fixture.wait("the preview", |window| previews(window) == ["2a"]);
    let preview = fixture.element("Colouring 2a");
    let bottom = preview.absolute_position().y + preview.size().height;
    assert!(bottom < 560.0, "{bottom}");
    fixture.activate("Look");
    assert!(!has(window, "4 colours") && has(window, "Border 1"));
    fixture.activate("Tiles");
    assert!(has(window, "4 colours") && !has(window, "Border 1"));
    fixture.wait("the preview again", |window| previews(window) == ["2a"]);
    fixture.press(Key::Tab);
    assert!(fixture.is_enabled("Tiles"));
    fixture.activate("Tiles");
    assert!(window.get_panels_shown() && !fixture.is_enabled("Tiles"));
    fixture.click(fixture.middle_of("Squares {4,4}"));
    assert!(!has(window, "4 colours"));
    fixture.click(fixture.middle_of("Basic tiles"));
    assert!(has(window, "4 colours"));
}
