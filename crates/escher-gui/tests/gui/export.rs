use std::collections::BTreeSet;
use std::path::PathBuf;

use escher_gui::MainWindow;
use escher_reference::link_file;
use escher_render::{Image, encode_png};
use slint::LogicalPosition;
use slint::platform::Key;

use crate::common::{Fixture, fits, has, shown_real_path};

pub(crate) const PATH: &str = "Path of the exported file";
pub(crate) const START: &str = "Export image";

pub(crate) fn open(folder: &str) -> (Fixture, PathBuf) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(folder);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("the old folder is removed");
    }
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    fixture.wait("the resized tiling", fits);
    fixture.activate("Export");
    (fixture, folder)
}

pub(crate) fn choose(fixture: &Fixture, list: &str, steps: usize) {
    fixture.click(fixture.middle_of(list));
    fixture.press(Key::Escape);
    for _ in 0..steps {
        fixture.press(Key::DownArrow);
    }
}

fn choose_shape(fixture: &Fixture, steps: usize) {
    choose(fixture, "Shape of the image", steps);
}

fn type_size(fixture: &Fixture, width: i32, height: i32) {
    fixture.type_into("Width", &width.to_string());
    fixture.type_into("Height", &height.to_string());
}

pub(crate) fn shows_the_file(window: &MainWindow, file: &Image) -> bool {
    let canvas = window.get_canvas().to_rgb8();
    let canvas = canvas.expect("the canvas has pixels");
    let texels = file.texels().as_chunks::<4>().0;
    (canvas.width(), canvas.height()) == (file.width(), file.height())
        && canvas
            .as_slice()
            .iter()
            .zip(texels)
            .all(|(pixel, &[red, green, blue, _])| {
                [pixel.r, pixel.g, pixel.b] == [red, green, blue]
            })
}

pub(crate) fn colours(image: &Image) -> usize {
    let texels = image.texels().as_chunks::<4>().0;
    texels.iter().collect::<BTreeSet<_>>().len()
}

pub(crate) fn decoded(path: &PathBuf) -> Image {
    let file = std::fs::File::open(path).expect("the file exists");
    Image::decode_png(file).expect("the file is a picture")
}

fn check_against_the_canvas(folder: &str, signature: &str, polygons: Option<&str>, summary: &str) {
    let (fixture, folder) = open(folder);
    let window = fixture.window();
    fixture.activate("Close");
    fixture.enter(signature);
    if let Some(polygons) = polygons {
        fixture.activate("Tiles");
        fixture.wait("the polygons", |window| has(window, polygons));
        fixture.activate(polygons);
        fixture.activate("Close");
    }
    fixture.wait("the tiling", |window| window.get_summary() == summary);
    let picture: Vec<u8> = (0..=199).flat_map(|shade| [shade, 90, 9]).collect();
    let source = folder.join("source.png");
    let picture = encode_png(20, 10, &picture).expect("the picture is encoded");
    std::fs::write(&source, picture).expect("the picture is saved");
    fixture.type_into("Path of a picture", &source.to_string_lossy());
    fixture.wait("the picture", MainWindow::get_source_shown);
    let middle = fixture.middle_of("Tiling");
    fixture.click(LogicalPosition::new(middle.x + 30.0, middle.y + 12.0));
    fixture.press("+");
    fixture.press("[");
    fixture.type_into("Turn deg", "30");
    fixture.wait("the outline", MainWindow::get_outline_shown);
    for control in ["Look", "Border 9", "Background 2", "Export"] {
        fixture.activate(control);
    }
    choose_shape(&fixture, 8);
    type_size(&fixture, 3, 1);
    type_size(
        &fixture,
        window.get_pixel_width(),
        window.get_pixel_height(),
    );
    let path = folder.join("a.png");
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.activate(START);
    let saved = format!("Saved a.png in the folder {}.", folder.display());
    fixture.wait("the end of the export", |window| has(window, START));
    fixture.element(&saved);
    let file = decoded(&path);
    assert!(colours(&file) > 100);
    fixture.wait("the pixels of the file", |window| {
        shows_the_file(window, &file)
    });
    assert!(window.get_outline_shown());
}

#[test]
fn exported_file_holds_what_the_canvas_shows_without_the_outline() {
    let summary = "*442, plane, 2 colours";
    check_against_the_canvas("export-same", "*442", None, summary);
}

#[test]
fn exported_file_holds_the_placed_picture_on_the_polygons_of_the_canvas() {
    let summary = "*732, hyperbolic plane, {7,3}, 1 picture";
    let polygons = Some("Heptagons {7,3}");
    check_against_the_canvas("export-polygons", "*732", polygons, summary);
}

#[test]
fn shape_of_the_export_is_the_shape_of_the_picture_area() {
    let (fixture, _) = open("export-shape");
    let window = fixture.window();
    let (width, height) = (window.get_pixel_width(), window.get_pixel_height());
    let area = || (window.get_pixel_width(), window.get_pixel_height());
    choose_shape(&fixture, 1);
    let side = width.min(height);
    assert_eq!(area(), (side, side));
    fixture.element("4096 x 4096 pixels");
    fixture.wait("the square picture", fits);
    fixture.type_into("Longer side", "100");
    fixture.element("100 x 100 pixels");
    choose_shape(&fixture, 7);
    type_size(&fixture, 50, 100);
    let shape = area();
    assert_eq!(shape.1, height);
    assert!(shape.0.abs_diff(height / 2) <= 1, "{shape:?}");
    fixture.type_into("Width", "none");
    fixture.element("Type a whole number of pixels, such as 4096.");
    assert_eq!(area(), shape);
    assert_eq!(fixture.element(START).accessible_enabled(), Some(false));
    fixture.activate("Close");
    assert_eq!(area(), shape);
}

#[test]
fn artist_agrees_before_a_file_is_replaced() {
    let (fixture, folder) = open("export-replace");
    let path = folder.join("a.png");
    std::fs::write(&path, "old").expect("the file is written");
    fixture.type_into("Longer side", "40");
    fixture.type_into(PATH, &path.to_string_lossy());
    let question = "a.png exists already. Replace it?";
    let saved = format!("Saved a.png in the folder {}.", folder.display());
    let asks = |window: &MainWindow| has(window, question);
    let content = || std::fs::read(&path).expect("the file is read");
    fixture.activate(START);
    fixture.wait("the question", asks);
    fixture.activate("Keep");
    assert!(!asks(fixture.window()));
    assert_eq!(content(), b"old");
    fixture.activate(START);
    fixture.wait("the question", asks);
    fixture.activate("Replace");
    fixture.wait("the end of the export", |window| has(window, START));
    fixture.element(&saved);
    let file = decoded(&path);
    assert_eq!(file.width().max(file.height()), 40);
    fixture.activate(START);
    fixture.wait("another question", asks);
}

#[test]
fn question_names_the_file_behind_a_link() {
    let (fixture, folder) = open("export-link");
    let [file, link] = ["a.png", "b.png"].map(|name| folder.join(name));
    std::fs::write(&file, "old").expect("the file is written");
    link_file(&file, &link);
    fixture.type_into(PATH, &link.to_string_lossy());
    fixture.activate(START);
    let file = shown_real_path(&file);
    let question = format!("b.png is a link to {file}. Replace that file?");
    fixture.wait("the question", |window| has(window, &question));
}

#[test]
fn replace_never_acts_on_a_path_that_was_typed_after_the_question() {
    let (fixture, folder) = open("export-other-path");
    let paths = ["a.png", "b.png"].map(|name| folder.join(name));
    for path in &paths {
        std::fs::write(path, "old").expect("the file is written");
    }
    let [first, second] = &paths;
    fixture.type_into("Longer side", "40");
    fixture.type_into(PATH, &first.to_string_lossy());
    fixture.activate(START);
    let question = "a.png exists already. Replace it?";
    fixture.wait("the question", |window| has(window, question));
    fixture.type_into(PATH, &second.to_string_lossy());
    assert!(!has(fixture.window(), question));
    assert!(!has(fixture.window(), "Replace"));
    fixture.activate(START);
    fixture.type_into(PATH, &first.to_string_lossy());
    fixture.wait("the question about the second file", |window| {
        has(window, "b.png exists already. Replace it?")
    });
    fixture.activate("Replace");
    fixture.wait("the end of the export", |window| has(window, START));
    assert_eq!(std::fs::read(first).expect("the file is read"), b"old");
    assert_eq!(decoded(second).width().max(decoded(second).height()), 40);
}

#[test]
fn samples_and_a_name_without_an_extension_reach_the_file() {
    let (fixture, folder) = open("export-samples");
    fixture.type_into("Longer side", "60");
    let export = |name: &str| {
        fixture.type_into(PATH, &folder.join(name).to_string_lossy());
        fixture.activate(START);
        fixture.wait("the end of the export", |window| has(window, START));
        decoded(&folder.join(name).with_extension("png"))
    };
    let smooth = export("smooth");
    choose(&fixture, "Samples for each pixel", 0);
    fixture.press(Key::UpArrow);
    fixture.press(Key::UpArrow);
    let rough = export("rough.png");
    assert!(colours(&rough) < colours(&smooth));
}

#[test]
fn blank_path_is_explained_and_opening_a_picture_closes_the_panel() {
    let (fixture, _) = open("export-blank");
    let message = "Type the path of the file first.";
    fixture.activate(START);
    fixture.element(message);
    fixture.type_into(PATH, "  ");
    assert!(!has(fixture.window(), message));
    fixture.activate(START);
    fixture.element(message);
    fixture.window().set_dialog_open(true);
    fixture.press_with(&[Key::Control, Key::Shift], "O");
    assert!(!has(fixture.window(), START));
    fixture.element("Path of a picture");
}

#[test]
fn cancelled_and_failed_exports_say_so_and_write_nothing() {
    let (fixture, folder) = open("export-stopped");
    let path = folder.join("a.png");
    fixture.type_into("Longer side", "8192");
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.activate(START);
    fixture.activate("Close");
    fixture.activate("Cancel export");
    fixture.element("Cancelling the export");
    assert!(!has(fixture.window(), "Cancel export"));
    fixture.activate("Export");
    assert!(!has(fixture.window(), START));
    fixture.activate("Close");
    fixture.press(Key::Home);
    fixture.wait("the end of the export", |window| {
        has(window, "Export cancelled. a.png was not written.")
    });
    let files = std::fs::read_dir(&folder).expect("the folder is read");
    assert_eq!(files.count(), 0);
    fixture.activate("Export");
    fixture.type_into(PATH, &folder.join("none/a.png").to_string_lossy());
    fixture.activate(START);
    fixture.wait("the reason", |window| {
        has(window, "Escher cannot save a.png: there is no such folder.")
    });
}
