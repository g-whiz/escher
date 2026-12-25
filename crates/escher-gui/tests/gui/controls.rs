use std::fs::File;
use std::path::Path;

use escher_project::{Look, Page, PageShape, Project, Slot, Symmetry, TileColouring, Tiles, write};
use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
use slint::platform::Key;

use crate::common::{Fixture, has};
use crate::project::{FIELD, answer, empty_folder, show_project, wait_for_text, wait_for_title};

const FIRST: &str = "*642, hyperbolic plane, 2 colours";
const NUMBERS: [&str; 2] = ["Side 1 as a number", "Side 2 as a number"];

fn save(path: &Path, signature: &str, shape: Vec<f64>, model: HyperbolicModel, look: Look) {
    let signature = signature.parse().expect("the signature is valid");
    let slot = |colour| Slot::new(colour, None, PicturePlacement::default());
    let project = Project::new(
        Symmetry::new(signature, shape).expect("the shape fits the signature"),
        Tiles::Colouring(TileColouring::Parity),
        [Colour::BLACK, Colour::WHITE].map(slot).to_vec(),
        look,
        View::new(View::HOME.centre(), 0.0, 2.0).expect("the zoom is in range"),
        model,
        Page::new(PageShape::Typed, 1000, [640, 480], 8),
    );
    let project = project.expect("the parts fit together");
    let mut file = File::create(path).expect("the file is made");
    write(&project, &mut file).expect("the project is written");
}

fn plain_look() -> Look {
    let [border, background] =
        [[16, 32, 48], [64, 80, 96]].map(|[red, green, blue]| Colour::from_srgb8(red, green, blue));
    Look::new(0.012, border, background, Shading::Flat)
}

fn open_file(fixture: &Fixture, path: &Path) {
    fixture.type_into(FIELD, &path.to_string_lossy());
    fixture.activate("Open");
    let name = path.file_name().expect("the path names a file");
    wait_for_title(fixture, &name.to_string_lossy());
}

fn start_new(fixture: &Fixture) {
    fixture.press_with(&[Key::Control], "n");
    wait_for_title(fixture, "Untitled");
    fixture.wait("the first tiling", |window| window.get_summary() == FIRST);
}

fn choose_klein(fixture: &Fixture) {
    fixture.click(fixture.middle_of("Model"));
    fixture.press(Key::Escape);
    for _ in 0..3 {
        fixture.press(Key::DownArrow);
    }
    check(fixture, "Model", "Klein disk");
}

fn check(fixture: &Fixture, control: &str, expected: &str) {
    fixture.wait(&format!("{expected} in {control}"), |window| {
        has(window, control) && fixture.text_of(control) == expected
    });
}

fn check_number(fixture: &Fixture, control: &str, expected: f64) {
    fixture.wait(&format!("{expected} in {control}"), |_| {
        let shown = fixture.text_of(control).parse::<f64>();
        shown.is_ok_and(|shown| (shown - expected).abs() < 1e-3)
    });
}

#[test]
fn model_list_names_the_model_of_the_opened_the_new_and_the_next_tiling() {
    let folder = empty_folder("controls-model");
    let path = folder.join("band.escher");
    save(
        &path,
        "*732",
        Vec::new(),
        HyperbolicModel::Band,
        plain_look(),
    );
    let fixture = show_project(Fixture::open());
    open_file(&fixture, &path);
    check(&fixture, "Model", "Band");
    start_new(&fixture);
    check(&fixture, "Model", "Poincare disk");
    choose_klein(&fixture);
    for signature in ["*442", "*732"] {
        fixture.enter(signature);
        fixture.wait(signature, |window| {
            window.get_summary().starts_with(signature)
        });
    }
    check(&fixture, "Model", "Klein disk");
}

#[test]
fn model_list_names_the_model_of_recovered_work() {
    let folder = empty_folder("controls-recovered");
    let path = folder.join("1.escher");
    save(
        &path,
        "*732",
        Vec::new(),
        HyperbolicModel::Band,
        plain_look(),
    );
    let fixture = Fixture::open_in(&folder);
    fixture.resize(1000.0, 820.0);
    wait_for_text(&fixture, "Escher kept unsaved work of ");
    answer(&fixture, "Recover");
    fixture.wait("the work", |window| {
        window.get_summary().starts_with("*732")
    });
    check(&fixture, "Model", "Band");
}

#[test]
fn typed_size_of_the_export_does_not_stay_for_another_project() {
    let folder = empty_folder("controls-export");
    let path = folder.join("a.escher");
    save(
        &path,
        "*732",
        Vec::new(),
        HyperbolicModel::Disk,
        plain_look(),
    );
    let fixture = show_project(Fixture::open());
    fixture.activate("Export");
    fixture.type_into("Longer side", "wide");
    assert_eq!(fixture.text_of("Longer side"), "wide");
    start_new(&fixture);
    check(&fixture, "Longer side", "4096");
    fixture.activate("Project");
    open_file(&fixture, &path);
    fixture.activate("Export");
    fixture.element("Width").set_accessible_value("500");
    fixture.activate("Project");
    open_file(&fixture, &path);
    fixture.activate("Export");
    check(&fixture, "Width", "640");
    fixture.element("640 x 480 pixels");
}

#[test]
fn another_project_opens_the_tab_of_its_symmetry() {
    let fixture = show_project(Fixture::open());
    let is_shown = |tab: &str| fixture.element(tab).accessible_item_selected() == Some(true);
    fixture.activate("Sphere");
    assert!(is_shown("Sphere"));
    start_new(&fixture);
    fixture.wait("the tab", |_| is_shown("Hyperbolic"));
    assert!(!is_shown("Sphere"));
}

#[test]
fn controls_of_the_look_and_the_view_follow_the_project() {
    let folder = empty_folder("controls-look");
    let [flat, ball] = ["flat.escher", "ball.escher"].map(|name| folder.join(name));
    save(
        &flat,
        "*732",
        Vec::new(),
        HyperbolicModel::Disk,
        plain_look(),
    );
    save(
        &ball,
        "*532",
        Vec::new(),
        HyperbolicModel::Disk,
        plain_look(),
    );
    let fixture = show_project(Fixture::open());
    open_file(&fixture, &flat);
    fixture.activate("Look");
    for _ in 0..2 {
        fixture.activate("More");
    }
    check_number(&fixture, "Border", 12.0);
    check(&fixture, "Border as #rrggbb", "#102030");
    check(&fixture, "Background as #rrggbb", "#405060");
    check_number(&fixture, "Hue", 210.0);
    assert_eq!(fixture.window().get_zoom(), "Zoom 200%");
    start_new(&fixture);
    check_number(&fixture, "Border", 2.0);
    check(&fixture, "Border as #rrggbb", "#000000");
    check(&fixture, "Background as #rrggbb", "#ffffff");
    check_number(&fixture, "Brightness", 0.0);
    assert_eq!(fixture.window().get_zoom(), "Zoom 100%");
    fixture.activate("Project");
    open_file(&fixture, &ball);
    fixture.activate("Look");
    let shaded = |fixture: &Fixture| fixture.element("Shaded ball").accessible_checked();
    assert_eq!(shaded(&fixture), Some(false));
    start_new(&fixture);
    fixture.enter("*532");
    fixture.wait("the ball", |window| has(window, "Shaded ball"));
    assert_eq!(shaded(&fixture), Some(true));
}

#[test]
fn sliders_of_the_shape_and_lists_of_the_export_follow_the_project() {
    let folder = empty_folder("controls-shape");
    let [first, second] = ["first.escher", "second.escher"].map(|name| folder.join(name));
    let disk = HyperbolicModel::Disk;
    save(&first, "*22222", vec![1.5, 0.75], disk, plain_look());
    save(&second, "*22222", vec![0.75, 1.5], disk, plain_look());
    let fixture = show_project(Fixture::open());
    for (path, values) in [(&first, ["1.5", "0.75"]), (&second, ["0.75", "1.5"])] {
        open_file(&fixture, path);
        fixture.activate("Shape");
        for (field, value) in NUMBERS.into_iter().zip(values) {
            check(&fixture, field, value);
        }
        fixture.activate("Project");
    }
    fixture.activate("Export");
    check(&fixture, "Shape of the image", "Width and height");
    check(&fixture, "Samples for each pixel", "8 x 8");
    start_new(&fixture);
    check(&fixture, "Shape of the image", "As the window");
    check(&fixture, "Samples for each pixel", "4 x 4");
}
