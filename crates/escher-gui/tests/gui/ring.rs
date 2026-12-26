use core::num::NonZeroU8;
use std::fs::File;
use std::path::Path;

use escher_gui::MainWindow;
use escher_project::{Look, Page, PageShape, Project, Slot, Symmetry, TileColouring, Tiles};
use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{LogicalPosition, Model as _, SharedString};

use crate::common::{Fixture, fits, has, saved, shows};
use crate::export::{self, START, choose, colours, decoded, shows_the_file};
use crate::project::{
    FIELD, answer, empty_folder, save_as, show_project, wait_for_text, wait_for_title,
};

const UNMATCHED: &str = "The colours do not match where the ring closes. Try another colouring.";
const TOO_LONG: &str = "This tiling repeats too rarely to close into a ring. Try another model.";

fn ring(side: Option<u32>, repeats: Option<u8>) -> HyperbolicModel {
    HyperbolicModel::Ring {
        side,
        repeats: repeats.and_then(NonZeroU8::new),
    }
}

fn save(path: &Path, signature: &str, model: HyperbolicModel) -> Project {
    let signature = signature.parse().expect("the signature is valid");
    let slot = |colour| Slot::new(colour, None, PicturePlacement::default());
    let project = Project::new(
        Symmetry::new(signature, Vec::new()).expect("the signature has no shape"),
        Tiles::Colouring(TileColouring::Parity),
        [Colour::BLACK, Colour::WHITE].map(slot).to_vec(),
        Look::new(0.0, Colour::BLACK, Colour::WHITE, Shading::Flat),
        View::new(View::HOME.centre(), 0.5, 1.5).expect("the view is valid"),
        model,
        Page::new(PageShape::Window, 4096, [4096, 4096], 4),
    );
    let project = project.expect("the parts fit together");
    let mut file = File::create(path).expect("the file is made");
    escher_project::write(&project, &mut file).expect("the project is written");
    project
}

fn read(path: &Path) -> Project {
    let file = File::open(path).expect("the file exists");
    escher_project::read(file).expect("the file is a project")
}

fn open_file(fixture: &Fixture, path: &Path) {
    fixture.type_into(FIELD, &path.to_string_lossy());
    fixture.activate("Open");
    let name = path.file_name().expect("the path names a file");
    wait_for_title(fixture, &name.to_string_lossy());
}

fn check(fixture: &Fixture, control: &str, expected: &str) {
    fixture.wait(&format!("{expected} in {control}"), |window| {
        has(window, control) && fixture.text_of(control) == expected
    });
}

fn choose_ring(fixture: &Fixture) {
    choose(fixture, "Model", 4);
    check(fixture, "Model", "Ring");
}

fn choose_colouring(fixture: &Fixture, [from, to]: [&str; 2], id: &str) {
    fixture.activate("Tiles");
    fixture.wait("the present colouring", |window| {
        has(window, &format!("Colouring {from}a"))
    });
    let to = format!("{to} colours");
    for label in [to.clone(), format!("Colouring {id}")] {
        fixture.wait(&label, |window| has(window, &label));
        fixture.activate(&label);
    }
    fixture.wait("the colouring", |window| {
        window.get_summary().ends_with(&to)
    });
    fixture.activate("Close");
}

fn wait_for_message(fixture: &Fixture, message: &str) {
    fixture.wait(message, |window| window.get_message() == message);
}

fn check_banner(fixture: &Fixture, hint: &str) {
    let banner = fixture.element(&format!("Hint on the picture: {hint}"));
    let (corner, size) = (banner.absolute_position(), banner.size());
    let window = fixture.window();
    let tiling = fixture.element("Tiling").absolute_position();
    assert!(corner.y >= tiling.y && corner.y + size.height < tiling.y + 100.0);
    assert!(corner.x >= tiling.x && size.width <= window.get_area_width());
    assert!(window.get_canvas_opacity() < 0.5);
}

fn has_banner(window: &MainWindow) -> bool {
    window.get_canvas_opacity() < 1.0 || !window.get_ring_hint().is_empty()
}

fn models(window: &MainWindow) -> Vec<SharedString> {
    window.get_models().iter().collect()
}

#[test]
fn ring_that_does_not_close_keeps_the_picture_and_the_controls() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    let window = fixture.window();
    fixture.enter("*433");
    fixture.wait("*433", |window| window.get_summary().starts_with("*433"));
    choose_ring(&fixture);
    fixture.wait("the ring", |window| {
        fits(window) && fixture.text_of("Repeats").starts_with("Automatic (")
    });
    let repeats = fixture.text_of("Repeats");
    let picture = window.get_canvas();
    choose_colouring(&fixture, ["2", "10"], "10a");
    wait_for_message(&fixture, UNMATCHED);
    check(&fixture, "Model", "Ring");
    check(&fixture, "Repeats", "Automatic");
    fixture.wait_for_the_same(&picture);
    check_banner(&fixture, UNMATCHED);
    fixture.activate("Export");
    assert!(has(window, UNMATCHED));
    assert!(!fixture.is_enabled(START));
    choose_colouring(&fixture, ["10", "2"], "2a");
    wait_for_message(&fixture, "");
    assert!(!has_banner(window));
    check(&fixture, "Repeats", &repeats);
    fixture.activate("Export");
    assert!(fixture.is_enabled(START) && !has(window, UNMATCHED));
}

#[test]
fn ring_that_cannot_close_is_marked_and_its_choice_says_why() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    let window = fixture.window();
    fixture.enter("*433");
    fixture.wait("*433", |window| window.get_summary().starts_with("*433"));
    choose_colouring(&fixture, ["2", "10"], "10a");
    fixture.wait("the mark", |window| {
        models(window).last().map(SharedString::as_str) == Some("Ring (not possible)")
    });
    assert_eq!(window.get_message(), "");
    choose(&fixture, "Model", 3);
    check(&fixture, "Model", "Klein disk");
    fixture.press(Key::DownArrow);
    wait_for_message(&fixture, UNMATCHED);
    assert!(!has_banner(window));
    check(&fixture, "Model", "Klein disk");
    assert!(!has(window, "Repeats") && !has(window, "Layout"));
    fixture.press(Key::UpArrow);
    wait_for_message(&fixture, "");
    check(&fixture, "Model", "Band");
    fixture.enter("*732");
    fixture.wait("the ring in the list", |window| {
        models(window).last().map(SharedString::as_str) == Some("Ring")
    });
}

#[test]
fn values_of_the_ring_are_chosen_and_come_back_from_a_file() {
    let folder = empty_folder("ring-values");
    let path = folder.join("ring.escher");
    let fixture = show_project(Fixture::open());
    let window = fixture.window();
    assert!(!has(window, "Repeats") && !has(window, "Layout"));
    choose_ring(&fixture);
    check(&fixture, "Repeats", "Automatic (14)");
    assert!(!fixture.is_enabled("Undo"));
    let before = window.get_canvas();
    choose(&fixture, "Repeats", 3);
    check(&fixture, "Repeats", "3");
    fixture.wait_for_another(&before);
    choose(&fixture, "Layout", 1);
    check(&fixture, "Layout", "Layout 1");
    assert!(!fixture.is_enabled("Undo"));
    save_as(&fixture, &path);
    wait_for_title(&fixture, "ring.escher");
    assert_eq!(read(&path).model(), ring(Some(0), Some(3)));
    fixture.press_with(&[Key::Control], "n");
    check(&fixture, "Model", "Poincare disk");
    choose_ring(&fixture);
    check(&fixture, "Repeats", "Automatic (14)");
    check(&fixture, "Layout", "Automatic");
    fixture.enter("*442");
    fixture.wait("no ring", |window| !has(window, "Repeats"));
    let long = folder.join("long.escher");
    save(&long, "*732", ring(Some(1), Some(200)));
    let fixture = show_project(Fixture::open_another());
    open_file(&fixture, &long);
    check(&fixture, "Repeats", "200");
    check(&fixture, "Layout", "Layout 2");
}

#[test]
fn project_of_the_first_version_opens_and_is_saved_with_the_same_contents() {
    let folder = empty_folder("ring-first-version");
    let old = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../escher-project/tests/project/files/colouring-1.escher");
    let fixture = show_project(Fixture::open());
    open_file(&fixture, &old);
    fixture.wait("the tiling", |window| {
        window.get_summary().starts_with("2222")
    });
    let path = folder.join("new.escher");
    save_as(&fixture, &path);
    wait_for_title(&fixture, "new.escher");
    let (new, old) = (read(&path), read(&old));
    assert_eq!(new.symmetry(), old.symmetry());
    assert_eq!(new.tiles(), old.tiles());
    assert_eq!(new.look(), old.look());
    assert_eq!((new.view(), new.model()), (old.view(), old.model()));
    assert_eq!(new.page(), old.page());
    assert!(new.slots().starts_with(old.slots()));
}

#[test]
fn project_with_a_ring_that_does_not_close_opens_with_the_hint() {
    let folder = empty_folder("ring-too-long");
    let path = folder.join("long.escher");
    let project = save(&path, "*(100)(100)(100)", ring(None, None));
    let fixture = show_project(Fixture::open());
    let window = fixture.window();
    open_file(&fixture, &path);
    wait_for_message(&fixture, TOO_LONG);
    check(&fixture, "Model", "Ring");
    assert_eq!(window.get_canvas().size().width, 0);
    check_banner(&fixture, TOO_LONG);
    let copy = folder.join("copy.escher");
    save_as(&fixture, &copy);
    wait_for_title(&fixture, "copy.escher");
    assert_eq!(read(&copy), project);
    choose(&fixture, "Model", 0);
    fixture.press(Key::UpArrow);
    check(&fixture, "Model", "Klein disk");
    wait_for_message(&fixture, "");
    fixture.wait("the tiling", fits);
    assert!(!has_banner(window));
}

#[test]
fn only_layouts_that_close_are_offered_and_a_single_one_has_no_list() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    let window = fixture.window();
    fixture.enter("*(20)(20)2");
    fixture.wait("the tiling", |window| {
        window.get_summary().starts_with("*(20)(20)2")
    });
    choose_ring(&fixture);
    check(&fixture, "Layout", "Automatic");
    let layouts = |window: &MainWindow| window.get_layouts().iter().collect::<Vec<_>>();
    assert_eq!(
        layouts(window),
        ["Automatic", "Layout 1", "Layout 2", "Layout 3"]
    );
    choose_colouring(&fixture, ["2", "5"], "5a");
    fixture.wait("two layouts", |window| {
        layouts(window) == ["Automatic", "Layout 1", "Layout 2"]
    });
    assert!(has(window, "Layout"));
    choose_colouring(&fixture, ["5", "9"], "9c");
    fixture.wait("no list", |window| !has(window, "Layout"));
    assert!(has(window, "Repeats"));
    wait_for_message(&fixture, "");
}

#[test]
fn stored_side_that_the_tile_lacks_counts_as_automatic_until_a_change() {
    let folder = empty_folder("ring-stored-layout");
    let path = folder.join("layout.escher");
    let project = save(&path, "*732", ring(Some(99), None));
    let fixture = show_project(Fixture::open());
    let window = fixture.window();
    open_file(&fixture, &path);
    check(&fixture, "Repeats", "Automatic (7)");
    check(&fixture, "Layout", "Automatic");
    fixture.wait("the ring", fits);
    assert_eq!(window.get_project_title(), "layout.escher");
    let copy = folder.join("copy.escher");
    save_as(&fixture, &copy);
    wait_for_title(&fixture, "copy.escher");
    assert_eq!(read(&copy), project);
    let before = window.get_canvas();
    choose(&fixture, "Repeats", 3);
    wait_for_title(&fixture, "*copy.escher");
    fixture.wait_for_another(&before);
    fixture.press_with(&[Key::Control], "s");
    wait_for_title(&fixture, "copy.escher");
    assert_eq!(read(&copy).model(), ring(None, Some(3)));
}

#[test]
fn recovered_work_shows_its_ring() {
    let folder = empty_folder("ring-recovered");
    save(&folder.join("1.escher"), "*732", ring(Some(2), Some(9)));
    let fixture = Fixture::open_in(&folder);
    fixture.resize(1000.0, 820.0);
    wait_for_text(&fixture, "Escher kept unsaved work of ");
    answer(&fixture, "Recover");
    check(&fixture, "Model", "Ring");
    check(&fixture, "Repeats", "9");
    check(&fixture, "Layout", "Layout 3");
    assert_eq!(fixture.window().get_zoom(), "Zoom 150%");
}

#[test]
fn exported_ring_with_a_picture_holds_what_the_turned_canvas_shows() {
    let (fixture, folder) = export::open("export-ring");
    let window = fixture.window();
    fixture.activate("Close");
    choose_ring(&fixture);
    let colour = [200, 30, 40];
    let picture = saved("ring.png", colour);
    fixture.type_into(crate::common::PATH, &picture.to_string_lossy());
    fixture.wait("the picture", |window| shows(window, colour));
    let middle = fixture.middle_of("Tiling");
    let at = |x: f32, y: f32| LogicalPosition::new(middle.x + x, middle.y + y);
    let button = PointerEventButton::Right;
    let position = at(0.0, 150.0);
    fixture.send(WindowEvent::PointerPressed {
        position: at(150.0, 0.0),
        button,
    });
    fixture.send(WindowEvent::PointerMoved { position });
    fixture.send(WindowEvent::PointerReleased { position, button });
    assert!(window.get_away_from_home());
    fixture.press("+");
    for control in ["Look", "Border 9", "Export"] {
        fixture.activate(control);
    }
    choose(&fixture, "Shape of the image", 8);
    fixture.type_into("Width", &window.get_pixel_width().to_string());
    fixture.type_into("Height", &window.get_pixel_height().to_string());
    let path = folder.join("a.png");
    fixture.type_into(export::PATH, &path.to_string_lossy());
    fixture.activate(START);
    let saved = format!("Saved a.png in the folder {}.", folder.display());
    fixture.wait("the end of the export", |window| has(window, &saved));
    let file = decoded(&path);
    assert!(colours(&file) > 2);
    fixture.wait("the pixels of the file", |window| {
        shows_the_file(window, &file)
    });
}

#[test]
fn click_on_the_ring_outlines_a_tile_and_one_in_the_hole_does_not() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    choose_ring(&fixture);
    check(&fixture, "Repeats", "Automatic (14)");
    fixture.wait("the ring", fits);
    let window = fixture.window();
    let middle = fixture.middle_of("Tiling");
    fixture.click(middle);
    assert!(!window.get_outline_shown());
    fixture.click(LogicalPosition::new(middle.x + 150.0, middle.y + 12.0));
    fixture.wait("the outline", MainWindow::get_outline_shown);
}
