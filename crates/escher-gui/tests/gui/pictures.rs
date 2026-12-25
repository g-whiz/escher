use escher_gui::MainWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{LogicalPosition, Model as _};

use crate::common::{Fixture, PATH, fits, saved, select_tile_a, shows, texts};

const FIRST: [u8; 3] = [0xe9, 0xc4, 0x6a];
const SECOND: [u8; 3] = [0x2a, 0x9d, 0x8f];

fn open(name: &str) -> Fixture {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    fixture.wait("the resized tiling", fits);
    let before = fixture.window().get_canvas();
    fixture.enter("*442");
    fixture.wait("the tiling of *442", |window| {
        window.get_summary() == "*442, plane, 2 colours"
    });
    fixture.wait_for_another(&before);
    let path = saved(name, [200, 30, 40]);
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.wait("the picture", |_| texts(&fixture)[0] == name);
    fixture
}

fn colours(fixture: &Fixture) -> Vec<[u8; 3]> {
    let rows = fixture.window().get_slots();
    rows.iter()
        .map(|row| [row.colour.red(), row.colour.green(), row.colour.blue()])
        .collect()
}

#[test]
fn typed_path_puts_a_picture_on_the_chosen_tile_and_remove_takes_it_off() {
    let fixture = open("typed.png");
    let window = fixture.window();
    assert_eq!(texts(&fixture), ["typed.png", "Plain colour"]);
    assert_eq!(window.get_picture_error(), "");
    fixture.click(fixture.middle_of("Tile B"));
    assert_eq!(window.get_selected_slot(), 1);
    fixture.type_into(PATH, "/tmp/escher-no-such-picture.png");
    fixture.wait("the message", |window| {
        window.get_picture_error()
            == "Escher cannot open escher-no-such-picture.png: there is no such file."
    });
    assert_eq!(texts(&fixture)[1], "New picture not opened");
    fixture.click(fixture.middle_of("Tile A"));
    assert_eq!(window.get_picture_error(), "");
    fixture.click(fixture.middle_of("Tile B"));
    assert!(window.get_picture_error().contains("no such file"));
    let other = saved("other.png", [20, 30, 200]);
    fixture.type_into(PATH, &other.to_string_lossy());
    fixture.wait("the second picture", |_| texts(&fixture)[1] == "other.png");
    assert_eq!(window.get_picture_error(), "");
    let coloured = window.get_canvas();
    fixture.enter("732");
    fixture.wait("the greyed row", |_| {
        texts(&fixture) == ["typed.png", "No place in this symmetry"]
    });
    fixture.wait_for_another(&coloured);
    let plane = window.get_canvas();
    fixture.enter("*632");
    fixture.wait("the return of the second picture", |_| {
        texts(&fixture) == ["typed.png", "other.png"]
    });
    fixture.wait_for_another(&plane);
    let before = window.get_canvas();
    fixture.click(fixture.middle_of("Remove"));
    assert_eq!(texts(&fixture), ["Plain colour", "other.png"]);
    fixture.wait_for_another(&before);
}

#[test]
fn jpeg_photo_fills_the_tiles_and_lies_upright_in_the_panel() {
    let fixture = open("before.png");
    let window = fixture.window();
    fixture.wait("the first picture", |window| shows(window, [200, 30, 40]));
    let photo = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pictures/turned.jpg");
    fixture.type_into(PATH, photo);
    fixture.wait("the photo", |_| texts(&fixture)[0] == "turned.jpg");
    fixture.wait("the photo on the tiles", |window| {
        shows(window, [40, 190, 200])
    });
    let shown = window.get_source_picture().size();
    assert_eq!((shown.width, shown.height), (32, 48));
    assert_eq!(window.get_picture_error(), "");
}

#[test]
fn pointer_and_wheel_change_the_picture_of_the_outlined_tile_and_not_the_view() {
    let fixture = open("dragged.png");
    let window = fixture.window();
    let at = select_tile_a(&fixture);
    fixture.wait("the outline", MainWindow::get_outline_shown);
    let button = PointerEventButton::Left;
    let to = LogicalPosition::new(at.x + 9.0, at.y);
    let drag = |held: bool| {
        if held {
            fixture.press(" ");
        }
        fixture.send(WindowEvent::PointerPressed {
            position: at,
            button,
        });
        fixture.send(WindowEvent::PointerMoved { position: to });
        fixture.send(WindowEvent::PointerReleased {
            position: to,
            button,
        });
    };
    drag(false);
    assert_ne!(window.get_placement_right().text, "0");
    let wheel = |key: Key, [delta_x, delta_y]: [f32; 2]| {
        fixture.press(key);
        fixture.send(WindowEvent::PointerScrolled {
            position: at,
            delta_x,
            delta_y,
        });
        fixture.send(WindowEvent::KeyReleased { text: key.into() });
    };
    wheel(Key::Control, [0.0, 60.0]);
    assert_eq!(window.get_placement_scale().text, "105");
    wheel(Key::Shift, [0.0, 60.0]);
    let turn = window.get_placement_angle().text;
    assert!(["5", "-5"].contains(&turn.as_str()), "{turn}");
    wheel(Key::Shift, [-60.0, 0.0]);
    let back = if cfg!(target_os = "macos") {
        "0"
    } else {
        turn.as_str()
    };
    assert_eq!(window.get_placement_angle().text, back);
    wheel(Key::Shift, [60.0, 0.0]);
    assert_eq!(window.get_placement_angle().text, turn);
    assert!(!window.get_away_from_home());
    fixture.activate("Reset");
    assert_eq!(window.get_placement_right().text, "0");
    assert_eq!(window.get_placement_scale().text, "100");
    drag(true);
    assert!(window.get_away_from_home());
    assert_eq!(window.get_placement_right().text, "0");
}

#[test]
fn panel_places_the_picture_and_colours_the_tile() {
    let fixture = open("placed.png");
    let window = fixture.window();
    for (field, text) in [("Right %", "250"), ("Down %", "-12.5"), ("Turn deg", "45")] {
        fixture.type_into(field, text);
    }
    fixture.type_into("Size %", "9999");
    fixture.type_into("Down %", "nothing");
    assert_eq!(window.get_placement_right().text, "250");
    assert_eq!(window.get_placement_down().text, "-12.5");
    assert!(window.get_entry_refused());
    fixture.element("Type a number, such as 12.5.");
    fixture.type_into("Down %", "-12,5");
    assert_eq!(window.get_placement_down().text, "-12.5");
    assert!(!window.get_entry_refused());
    assert_eq!(window.get_placement_angle().text, "45");
    assert_eq!(window.get_placement_scale().text, "2000");
    let picture = fixture.middle_of("Picture");
    let to = LogicalPosition::new(picture.x + 20.0, picture.y + 10.0);
    let button = PointerEventButton::Left;
    fixture.activate("Reset");
    fixture.send(WindowEvent::PointerPressed {
        position: picture,
        button,
    });
    fixture.send(WindowEvent::PointerMoved { position: to });
    fixture.send(WindowEvent::PointerReleased {
        position: to,
        button,
    });
    assert!(window.get_placement_right().text.starts_with('-'));
    fixture.activate("Remove");
    fixture.wait("the plain tiling", |window| shows(window, FIRST));
    fixture.click(fixture.middle_of("Colour 11"));
    let eleventh = [0x51, 0x9a, 0x47];
    assert_eq!(colours(&fixture), [eleventh, SECOND]);
    fixture.wait("the chosen colour", |window| shows(window, eleventh));
}

#[test]
fn typed_colour_paints_the_chosen_tile_and_other_text_changes_nothing() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    fixture.activate("More");
    let field = "Colour as #rrggbb";
    let typed = [0x10, 0x20, 0x30];
    fixture.type_into(field, " #102030 ");
    assert_eq!(colours(&fixture), [typed, SECOND]);
    fixture.wait("the typed colour", |window| shows(window, typed));
    fixture.type_into(field, "red");
    assert_eq!(colours(&fixture), [typed, SECOND]);
    assert_eq!(fixture.window().get_colour_text().text, "#102030");
}

#[test]
fn hint_names_the_next_step() {
    let fixture = open("hinted.png");
    let hint = || fixture.window().get_picture_hint();
    assert_eq!(hint(), "Click a tile, then drag it to move its picture.");
    select_tile_a(&fixture);
    assert_eq!(hint(), "Drag the outlined tile to move its picture.");
    fixture.click(fixture.middle_of("Tile B"));
    assert_eq!(hint(), "");
    fixture.click(fixture.middle_of("Tile A"));
    fixture.activate("Remove");
    assert_eq!(hint(), "Click a tile to choose it, then open a picture.");
    fixture.enter("*222");
    fixture.wait("the note", |window| {
        window.get_picture_hint() == "This symmetry takes no pictures."
    });
}
