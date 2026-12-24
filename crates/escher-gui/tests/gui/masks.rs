use std::path::{Path, PathBuf};

use escher_gui::MainWindow;
use escher_render::{Image, encode_png};
use slint::platform::Key;

use crate::common::{Fixture, PATH, fits, has, texts};

const CONTENTS: &str = "Contents of the export";
const MASK_PATH: &str = "Path of the masks";
const SIDE: &str = "Side in pixels";
const START: &str = "Export masks";
const COLOURS: [[u8; 3]; 6] = [
    [250, 200, 120],
    [120, 200, 250],
    [200, 250, 120],
    [250, 120, 200],
    [120, 250, 200],
    [200, 120, 250],
];

fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("the old folder is removed");
    }
    std::fs::create_dir_all(&folder).expect("the folder is made");
    folder
}

fn open() -> Fixture {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    fixture.wait("the resized tiling", fits);
    fixture
}

fn choose_masks(fixture: &Fixture) {
    fixture.activate("Export");
    fixture.click(fixture.middle_of(CONTENTS));
    fixture.press(Key::Escape);
    fixture.press(Key::DownArrow);
    fixture.element(START);
}

fn painted(mask: &Path, colour: [u8; 3]) -> PathBuf {
    let file = std::fs::File::open(mask).expect("the mask exists");
    let mask_pixels = Image::decode_png(file).expect("the mask is a picture");
    let texels = mask_pixels.texels().as_chunks::<4>().0.iter();
    let pixels: Vec<u8> = texels
        .flat_map(|&[red, green, blue, _]| match [red, green, blue] {
            [255, 255, 255] => colour,
            other => other,
        })
        .collect();
    let file = encode_png(mask_pixels.width(), mask_pixels.height(), &pixels);
    let path = mask.with_extension("painted.png");
    std::fs::write(&path, file.expect("the painting is encoded")).expect("it is written");
    path
}

fn shares(window: &MainWindow, colours: &[[u8; 3]]) -> [f64; 3] {
    let canvas = window.get_canvas().to_rgb8();
    let canvas = canvas.expect("the canvas has pixels");
    let mut counts = [0_u32; 3];
    for pixel in canvas.as_slice() {
        let pixel = [pixel.r, pixel.g, pixel.b];
        let kind = if colours.contains(&pixel) {
            0
        } else if pixel == [0; 3] {
            1
        } else {
            2
        };
        counts[kind] += 1;
    }
    let all = f64::from(counts.iter().sum::<u32>());
    counts.map(|count| f64::from(count) / all)
}

fn check_round_trip(name: &str, signature: &str, polygons: Option<&str>, summary: &str) {
    let folder = folder(name);
    let fixture = open();
    fixture.enter(signature);
    if let Some(polygons) = polygons {
        fixture.activate("Tiles");
        fixture.wait("the polygons", |window| has(window, polygons));
        fixture.activate(polygons);
        fixture.activate("Close");
    }
    fixture.wait("the tiling", |window| window.get_summary() == summary);
    let count = texts(&fixture).len();
    choose_masks(&fixture);
    fixture.type_into(SIDE, "300");
    fixture.type_into(MASK_PATH, &folder.join("mask").to_string_lossy());
    fixture.activate(START);
    fixture.wait("the end of the export", |window| has(window, START));
    fixture.activate("Close");
    fixture.activate("Look");
    fixture.type_into("Border", "0");
    fixture.activate("Close");
    for (letter, colour) in ('A'..='Z').zip(COLOURS).take(count) {
        let mask = folder.join(format!("mask-{letter}.png"));
        let path = painted(&mask, colour);
        fixture.click(fixture.middle_of(&format!("Tile {letter}")));
        fixture.type_into(PATH, &path.to_string_lossy());
        let shown = path.file_name().unwrap_or_default().to_string_lossy();
        fixture.wait("the painted mask", |_| {
            texts(&fixture).iter().any(|text| *text == shown)
        });
    }
    let files = std::fs::read_dir(&folder).expect("the folder is read");
    assert_eq!(files.count(), 2 * count);
    let settled = |window: &MainWindow| {
        let [filled, black, _] = shares(window, &COLOURS[..count]);
        fits(window) && filled > 0.7 && black < 0.05
    };
    fixture.wait("the painted tiling", settled);
    let [_, _, edges] = shares(fixture.window(), &COLOURS[..count]);
    assert!(edges > 0.03, "{edges}");
}

#[test]
fn painted_masks_fill_the_basic_tiles_to_their_edges() {
    check_round_trip("masks-basic", "*442", None, "*442, plane, 2 colours");
}

#[test]
fn painted_mask_fills_the_polygons_of_one_kind_to_their_edges() {
    let summary = "*442, plane, {4,4}, 1 picture";
    check_round_trip("masks-one", "*442", Some("Squares {4,4}"), summary);
}

#[test]
fn painted_masks_fill_large_and_small_polygons_to_their_edges() {
    let summary = "*632, plane, hexagons and triangles, 3 pictures";
    check_round_trip(
        "masks-several",
        "*632",
        Some("Hexagons and triangles"),
        summary,
    );
}

#[test]
fn one_answer_replaces_or_keeps_all_masks() {
    let folder = folder("masks-answers");
    let paths = ["mask-A.png", "mask-B.png"].map(|name| folder.join(name));
    for path in &paths {
        std::fs::write(path, "old").expect("the file is written");
    }
    let old = || {
        paths
            .each_ref()
            .map(|path| std::fs::read(path).is_ok_and(|content| content == b"old"))
    };
    let fixture = open();
    choose_masks(&fixture);
    fixture.type_into(SIDE, "20");
    fixture.type_into(MASK_PATH, &folder.join("mask.png").to_string_lossy());
    let question = "mask-A.png and mask-B.png exist already. Replace them?";
    let asks = |window: &MainWindow| has(window, question);
    fixture.activate(START);
    fixture.wait("the question", asks);
    fixture.activate("Keep");
    assert!(!asks(fixture.window()));
    assert_eq!(old(), [true; 2]);
    fixture.activate(START);
    fixture.wait("the question", asks);
    fixture.activate("Replace");
    fixture.wait("the end of the export", |window| has(window, START));
    assert_eq!(old(), [false; 2]);
    fixture.element(&format!(
        "Saved mask-A.png and mask-B.png in the folder {}.",
        folder.display()
    ));
}

#[test]
fn side_and_path_are_checked_before_the_export_starts() {
    let fixture = open();
    choose_masks(&fixture);
    assert_eq!(fixture.text_of(SIDE), "2048");
    fixture.activate(START);
    fixture.element("Type the path of the file first.");
    for side in ["0", "8193", "wide"] {
        fixture.type_into(SIDE, side);
        assert!(!fixture.is_enabled(START), "{side}");
    }
    for side in ["1", "8192"] {
        fixture.type_into(SIDE, side);
        assert!(fixture.is_enabled(START), "{side}");
    }
}

#[test]
fn tiles_without_pictures_have_no_masks_and_the_panel_says_why() {
    let fixture = open();
    choose_masks(&fixture);
    assert!(fixture.is_enabled(START));
    fixture.enter("*22");
    let note = "This symmetry takes no pictures.";
    fixture.wait("the note", |window| has(window, note));
    assert!(!fixture.is_enabled(START));
}

#[test]
fn cancelled_masks_leave_no_file_and_the_contents_cannot_change_meanwhile() {
    let folder = folder("masks-cancelled");
    let fixture = open();
    choose_masks(&fixture);
    fixture.type_into(SIDE, "8192");
    fixture.type_into(MASK_PATH, &folder.join("mask.png").to_string_lossy());
    fixture.activate(START);
    fixture.element("Drawing mask 1 of 2");
    assert!(!fixture.is_enabled(CONTENTS));
    fixture.activate("Cancel");
    fixture.wait("the end of the export", |window| {
        has(window, "Export cancelled. No mask was written.")
    });
    let files = std::fs::read_dir(&folder).expect("the folder is read");
    assert_eq!(files.count(), 0);
}
