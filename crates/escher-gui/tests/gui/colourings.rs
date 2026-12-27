use escher_gui::MainWindow;
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::platform::{Key, WindowEvent};

use crate::common::{Fixture, PATH, fits, has, saved, select_tile_a, shows, texts};
use crate::export::choose;
use crate::project::{empty_folder, open_file, save_as, wait_for_title};

const TURNINGS: &str = "Turn of the pictures";

fn open(text: &str, summary: &str) -> Fixture {
    open_at([1240.0, 820.0], text, summary)
}

fn open_at([width, height]: [f32; 2], text: &str, summary: &str) -> Fixture {
    let fixture = Fixture::open();
    fixture.resize(width, height);
    let first = fixture.window().get_canvas();
    fixture.enter(text);
    fixture.wait(summary, |window| window.get_summary() == summary);
    fixture.wait_for_another(&first);
    fixture.activate("Tiles");
    fixture.wait("the numbers", |window| has(window, "12 colours"));
    fixture
}

fn previews(window: &MainWindow) -> Vec<String> {
    labels(window, "Colouring ")
}

fn labels(window: &MainWindow, start: &str) -> Vec<String> {
    ElementQuery::from_root(window)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .iter()
        .filter_map(ElementHandle::accessible_label)
        .filter_map(|label| label.strip_prefix(start).map(str::to_owned))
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
    fixture.wait("the default colouring", |window| previews(window) == ["1"]);
    assert!(is_chosen(&fixture, "2 colours") && is_chosen(&fixture, "Colouring 1"));
    choose_number(&fixture, "4 colours", "11 colourings with 4 colours");
    fixture.wait("the first previews", |window| previews(window).len() == 11);
    assert!(!is_chosen(&fixture, "Colouring 1"));
    assert_eq!(window.get_summary(), "*442, plane, 2 colours");
    let first = window.get_canvas();
    fixture.click(fixture.middle_of("Colouring 2"));
    assert_eq!(window.get_summary(), "*442, plane, 4 colours");
    fixture.wait_for_another(&first);
    assert!(is_chosen(&fixture, "Colouring 2") && !is_chosen(&fixture, "Colouring 1"));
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
        previews(window).first().is_some_and(|first| first == "1")
    });
    let shown = previews(window);
    assert!(shown.len() < 40, "{shown:?}");
    let position = fixture.middle_of("Colouring 1");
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
        previews(window).first().is_some_and(|first| first == "1")
    });
}

#[test]
fn tiles_panel_takes_the_place_of_the_others_and_fits_the_smallest_window() {
    let fixture = open("*442", "*442, plane, 2 colours");
    let window = fixture.window();
    fixture.resize(960.0, 600.0);
    assert!(has(window, "4 colours") && !fixture.is_enabled("Tiles"));
    fixture.wait("the preview", |window| previews(window) == ["1"]);
    let preview = fixture.element("Colouring 1");
    let bottom = preview.absolute_position().y + preview.size().height;
    assert!(bottom < 600.0, "{bottom}");
    fixture.activate("Look");
    assert!(!has(window, "4 colours") && has(window, "Border 1"));
    fixture.activate("Tiles");
    assert!(has(window, "4 colours") && !has(window, "Border 1"));
    fixture.wait("the preview again", |window| previews(window) == ["1"]);
    fixture.press(Key::Tab);
    assert!(fixture.is_enabled("Tiles"));
    fixture.activate("Tiles");
    assert!(window.get_panels_shown() && !fixture.is_enabled("Tiles"));
    fixture.click(fixture.middle_of("Squares {4,4}"));
    assert!(!has(window, "4 colours") && has(window, "4 pictures"));
    fixture.click(fixture.middle_of("Basic tiles"));
    assert!(has(window, "4 colours"));
}

#[test]
fn chosen_arrangement_shows_on_the_canvas_and_the_panel_scrolls_to_it() {
    let fixture = open("*442", "*442, plane, 2 colours");
    let window = fixture.window();
    fixture.click(fixture.middle_of("Squares of two kinds"));
    let upright = "*442, plane, squares of two kinds, 2 pictures";
    assert_eq!(window.get_summary(), upright);
    assert!(is_chosen(&fixture, "One for each kind"));
    assert!(has(window, "Number of pictures") && !has(window, "Number of colours"));
    assert!(is_chosen(&fixture, "2 pictures") && !has(window, "11 colours"));
    choose_number(&fixture, "4 pictures", "8 colourings with 4 pictures");
    fixture.wait("the previews", |window| {
        labels(window, "Colouring ").len() > 1
    });
    assert!(!has(window, "One for each kind"));
    let first = window.get_canvas();
    let second = format!("Colouring {}", labels(window, "Colouring ")[1]);
    fixture.click(fixture.middle_of(&second));
    let chosen = "*442, plane, squares of two kinds, 4 pictures";
    assert_eq!(window.get_summary(), chosen);
    fixture.wait_for_another(&first);
    assert!(is_chosen(&fixture, &second));
    fixture.click(fixture.middle_of("Plain colours"));
    assert!(is_chosen(&fixture, "2 pictures"));
    fixture.press_with(&[Key::Control], "z");
    assert_eq!(window.get_summary(), chosen);
    assert!(is_chosen(&fixture, "4 pictures"));
    fixture.press_with(&[Key::Control], "z");
    assert_eq!(window.get_summary(), upright);
    choose_number(&fixture, "4 pictures", "8 colourings with 4 pictures");

    fixture.resize(960.0, 600.0);
    let position = fixture.middle_of("Plain colours");
    fixture.send(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y: -1000.0,
    });
    fixture.wait("the previews below the numbers", |window| {
        !labels(window, "Colouring ").is_empty()
    });
    let first = labels(window, "Colouring ").remove(0);
    let preview = fixture.element(&format!("Colouring {first}"));
    let bottom = preview.absolute_position().y + preview.size().height;
    assert!(bottom < 540.0, "{bottom}");
}

fn larger(window: &MainWindow) -> Option<String> {
    let images = ElementQuery::from_root(window).match_accessible_role(AccessibleRole::Image);
    let labels = images.find_all().into_iter();
    labels
        .filter_map(|image| image.accessible_label())
        .find_map(|label| label.strip_prefix("Larger preview of ").map(str::to_owned))
}

fn move_to(fixture: &Fixture, position: slint::LogicalPosition) {
    fixture.send(WindowEvent::PointerMoved { position });
}

fn under(fixture: &Fixture, position: slint::LogicalPosition, start: &str) -> Option<String> {
    let names = labels(fixture.window(), start).into_iter();
    names.map(|name| format!("{start}{name}")).find(|name| {
        let button = fixture.element(name);
        let (corner, size) = (button.absolute_position(), button.size());
        (corner.x..corner.x + size.width).contains(&position.x)
            && (corner.y..corner.y + size.height + 2.0).contains(&position.y)
    })
}

fn highlighted(fixture: &Fixture, start: &str) -> Vec<String> {
    let highlights = ElementQuery::from_root(fixture.window())
        .match_id("PictureButton::highlight")
        .find_all();
    let corners: Vec<_> = highlights
        .iter()
        .map(ElementHandle::absolute_position)
        .collect();
    let names = labels(fixture.window(), start).into_iter();
    names
        .map(|name| format!("{start}{name}"))
        .filter(|name| corners.contains(&fixture.element(name).absolute_position()))
        .collect()
}

fn choose_ten_pictures(fixture: &Fixture) {
    fixture.click(fixture.middle_of("Heptagons and triangles"));
    choose_number(fixture, "10 pictures", "14 colourings with 10 pictures");
    fixture.wait("the first previews", |window| has(window, "Colouring 2"));
}

fn wait_for_the_one_under(fixture: &Fixture, position: slint::LogicalPosition, start: &str) {
    fixture.wait("the preview under the pointer", |window| {
        larger(window) == under(fixture, position, start).map(|name| name.to_lowercase())
    });
}

#[test]
fn pointing_at_a_preview_shows_it_larger_beside_the_panel_until_the_pointer_leaves() {
    let fixture = open("*442", "*442, plane, 2 colours");
    let window = fixture.window();
    choose_number(&fixture, "4 colours", "11 colourings with 4 colours");
    fixture.wait("the first previews", |window| has(window, "Colouring 2"));
    for size in [(1240.0, 820.0), (960.0, 600.0)] {
        fixture.resize(size.0, size.1);
        for id in ["1", "2"] {
            let name = format!("Colouring {id}");
            move_to(&fixture, fixture.middle_of(&name));
            let expected = format!("colouring {id}");
            fixture.wait("the larger preview", |window| {
                larger(window).as_ref() == Some(&expected)
            });
            let large = fixture.element(&format!("Larger preview of {expected}"));
            let (corner, extent) = (large.absolute_position(), large.size());
            let small = fixture.element(&name).absolute_position();
            assert!(corner.x + extent.width < small.x);
            assert!(corner.x >= 0.0 && corner.y >= 0.0);
            assert!(corner.y + extent.height < size.1);
        }
        move_to(&fixture, fixture.middle_of("Tiling"));
        fixture.wait("the canvas alone", |window| larger(window).is_none());
    }
    let position = fixture.middle_of("Colouring 1");
    move_to(&fixture, position);
    fixture.wait("the larger preview", |window| larger(window).is_some());
    fixture.click(position);
    assert!(is_chosen(&fixture, "Colouring 1"));
    fixture.press(Key::Tab);
    assert!(larger(window).is_none());
}

#[test]
fn larger_preview_is_that_of_the_item_that_scrolls_under_a_resting_pointer() {
    let fixture = open("*732", "*732, hyperbolic plane, 2 colours");
    let window = fixture.window();
    choose_ten_pictures(&fixture);
    let position = fixture.middle_of("Colouring 1");
    let scroll = |delta_y| {
        fixture.send(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y,
        });
    };
    move_to(&fixture, position);
    fixture.wait("the first larger preview", |window| {
        larger(window).as_deref() == Some("colouring 1")
    });
    scroll(-130.0);
    fixture.wait("another larger preview", |window| {
        larger(window).is_some_and(|label| label != "colouring 1")
    });
    wait_for_the_one_under(&fixture, position, "Colouring ");
    scroll(-1.0e5);
    fixture.wait("the last previews", |window| has(window, "Colouring 14"));
    wait_for_the_one_under(&fixture, position, "Colouring ");
    assert!(larger(window).is_some());
    move_to(&fixture, fixture.middle_of("Tiling"));
    fixture.wait("the canvas alone", |window| larger(window).is_none());
}

#[test]
fn highlighted_enlarged_and_clicked_preview_are_the_same_after_scrolling() {
    let fixture = open_at([960.0, 820.0], "*442", "*442, plane, 2 colours");
    fixture.click(fixture.middle_of("Squares {4,4}"));
    choose_number(&fixture, "8 pictures", "17 colourings with 8 pictures");
    fixture.wait("the first previews", |window| {
        !labels(window, "Colouring ").is_empty()
    });
    let first = labels(fixture.window(), "Colouring ").remove(0);
    let position = fixture.middle_of(&format!("Colouring {first}"));
    move_to(&fixture, position);
    for delta_y in [-130.0, -70.0, -1.0e5] {
        fixture.send(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y,
        });
        fixture.wait("another preview", |_| {
            under(&fixture, position, "Colouring ").is_some_and(|name| !is_chosen(&fixture, &name))
        });
        wait_for_the_one_under(&fixture, position, "Colouring ");
        let name = under(&fixture, position, "Colouring ").expect("a preview is there");
        assert_eq!(highlighted(&fixture, "Colouring "), [name.as_str()]);
        fixture.click(position);
        assert!(is_chosen(&fixture, &name), "{name}");
        assert_eq!(under(&fixture, position, "Colouring "), Some(name));
    }
    let last = labels(fixture.window(), "Colouring ").pop();
    let last = last.expect("the list has an end");
    let name = &format!("Colouring {last}");
    let button = fixture.element(name);
    let mut between_rows = fixture.middle_of(name);
    between_rows.y = button.absolute_position().y + button.size().height + 1.0;
    move_to(&fixture, between_rows);
    wait_for_the_one_under(&fixture, between_rows, "Colouring ");
    assert_eq!(highlighted(&fixture, "Colouring "), [name.as_str()]);
    fixture.click(between_rows);
    assert!(is_chosen(&fixture, name));
}

#[test]
fn larger_preview_leaves_when_the_window_changes_its_size_under_the_pointer() {
    let fixture = open("*732", "*732, hyperbolic plane, 2 colours");
    choose_ten_pictures(&fixture);
    let position = fixture.middle_of("Colouring 1");
    move_to(&fixture, position);
    fixture.wait("the larger preview", |window| larger(window).is_some());
    fixture.resize(1400.0, 1100.0);
    fixture.wait("no larger preview", |window| larger(window).is_none());
    let position = fixture.middle_of("Colouring 2");
    move_to(&fixture, position);
    fixture.wait("the next larger preview", |window| {
        larger(window).as_deref() == Some("colouring 2")
    });
    fixture.resize(1400.0, 700.0);
    wait_for_the_one_under(&fixture, position, "Colouring ");
    move_to(&fixture, fixture.middle_of("Tiling"));
    fixture.wait("the canvas alone", |window| larger(window).is_none());
}

#[test]
fn turnings_are_offered_with_a_picture_and_turn_it() {
    let fixture = open("*442", "*442, plane, 2 colours");
    let window = fixture.window();
    fixture.click(fixture.middle_of("Squares {4,4}"));
    assert!(is_chosen(&fixture, "One for all"));
    fixture.wait("the end of the search", |window| {
        has(window, "1 colouring with 1 picture")
    });
    assert!(!has(window, TURNINGS));
    fixture.activate("Close");
    let path = saved("turned.png", [200, 30, 40]);
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.wait("the picture", |window| shows(window, [200, 30, 40]));
    fixture.activate("Tiles");
    fixture.wait("the present turning", |window| has(window, TURNINGS));
    assert_eq!(fixture.text_of(TURNINGS), "Upright");
    fixture.wait("the first canvas", fits);
    let upright = window.get_canvas();
    choose(&fixture, TURNINGS, 3);
    assert_eq!(fixture.text_of(TURNINGS), "Turn 3, some pictures mirrored");
    fixture.wait("the turned pictures", |window| {
        fits(window) && window.get_canvas() != upright
    });
    fixture.press_with(&[Key::Control], "z");
    fixture.press_with(&[Key::Control], "z");
    assert_eq!(fixture.text_of(TURNINGS), "Turn 1, some pictures mirrored");
    choose_number(&fixture, "2 pictures", "1 colouring with 2 pictures");
    assert!(!has(window, TURNINGS));
}

#[test]
fn turning_of_an_opened_project_is_named_also_after_that_of_another_colouring() {
    let fixture = open("*442", "*442, plane, 2 colours");
    let folder = empty_folder("turnings");
    fixture.click(fixture.middle_of("Squares {4,4}"));
    fixture.activate("Close");
    let path = saved("turning.png", [200, 30, 40]);
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.wait("the picture", |window| shows(window, [200, 30, 40]));
    fixture.activate("Tiles");
    choose_number(&fixture, "4 pictures", "8 colourings with 4 pictures");
    let [plain, mirrored] = [
        ("Colouring 2", "Turn 1", "plain.escher"),
        (
            "Colouring 3",
            "Turn 1, some pictures mirrored",
            "mirrored.escher",
        ),
    ];
    for (colouring, turning, file) in [plain, mirrored] {
        fixture.wait(colouring, |window| has(window, colouring));
        fixture.click(fixture.middle_of(colouring));
        assert_eq!(fixture.text_of(TURNINGS), "Upright");
        choose(&fixture, TURNINGS, 1);
        assert_eq!(fixture.text_of(TURNINGS), turning);
        fixture.activate("Project");
        save_as(&fixture, &folder.join(file));
        wait_for_title(&fixture, file);
        fixture.activate("Tiles");
        assert_eq!(fixture.text_of(TURNINGS), turning);
    }
    for (colouring, turning, file) in [plain, mirrored] {
        fixture.activate("Project");
        open_file(&fixture, &folder.join(file));
        fixture.activate("Tiles");
        fixture.wait("the present turning", |window| has(window, TURNINGS));
        choose(&fixture, TURNINGS, 0);
        fixture.press(Key::UpArrow);
        fixture.press(Key::DownArrow);
        wait_for_title(&fixture, file);
        fixture.wait(colouring, |window| has(window, colouring));
        assert!(is_chosen(&fixture, colouring));
        assert_eq!(fixture.text_of(TURNINGS), turning);
    }
}
