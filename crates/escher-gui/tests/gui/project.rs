use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use escher_domain::FundamentalDomain;
use escher_group::SearchBudget;
use escher_project::{
    FoundResult, Look, Page, PageShape, Picture, Project, Slot, Symmetry, TileColouring, Tiles,
};
use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View, encode_png};
use escher_scene::colourings_with;
use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle as _, SharedString};

use crate::common::{Fixture, PATH, fits, has, saved, shows, texts};

pub(crate) const FIELD: &str = "Path of the project";
pub(crate) const UNSAVED: &str = "The project has changes that are not saved. Save them first?";
const RED: [u8; 3] = [200, 30, 40];

pub(crate) fn empty_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("the old folder is removed");
    }
    std::fs::create_dir_all(&folder).expect("the folder is made");
    folder
}

fn open() -> Fixture {
    show_project(Fixture::open())
}

fn open_another() -> Fixture {
    show_project(Fixture::open_another())
}

pub(crate) fn show_project(fixture: Fixture) -> Fixture {
    fixture.resize(1000.0, 820.0);
    fixture.wait("the resized tiling", fits);
    fixture.activate("Project");
    fixture
}

fn open_picture(fixture: &Fixture, path: &Path) {
    fixture.activate("Close");
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.wait("the picture", |window| shows(window, RED));
    fixture.activate("Project");
}

pub(crate) fn title(fixture: &Fixture) -> SharedString {
    fixture.window().get_project_title()
}

pub(crate) fn wait_for_title(fixture: &Fixture, expected: &str) {
    fixture.wait(expected, |window| window.get_project_title() == expected);
}

pub(crate) fn save_as(fixture: &Fixture, path: &Path) {
    fixture.type_into(FIELD, &path.to_string_lossy());
    fixture.activate("Save as");
}

fn open_file(fixture: &Fixture, path: &Path) {
    fixture.type_into(FIELD, &path.to_string_lossy());
    fixture.activate("Open");
}

pub(crate) fn pass_half_a_second() {
    for _ in 0..11 {
        mock_elapsed_time(Duration::from_millis(50));
    }
}

pub(crate) fn let_answers_pass(fixture: &Fixture) {
    pass_half_a_second();
    fixture.window().invoke_news_arrived();
}

pub(crate) fn answer(fixture: &Fixture, label: &str) {
    let_answers_pass(fixture);
    assert!(fixture.is_enabled(label));
    fixture.activate(label);
    let_answers_pass(fixture);
}

pub(crate) fn wait_for_text(fixture: &Fixture, part: &str) {
    fixture.wait(part, |window| {
        let mut elements = ElementHandle::find_by_element_type_name(window, "Text");
        elements.any(|element| {
            let label = element.accessible_label();
            label.is_some_and(|label| label.contains(part))
        })
    });
}

pub(crate) fn change(fixture: &Fixture, signature: &str) {
    let canvas = fixture.window().get_canvas();
    fixture.enter(signature);
    fixture.wait(signature, |window| {
        window
            .get_summary()
            .split(',')
            .next()
            .is_some_and(|name| name == signature)
    });
    fixture.wait_for_another(&canvas);
}

pub(crate) fn close(fixture: &Fixture) {
    fixture.send(WindowEvent::CloseRequested);
}

pub(crate) fn is_visible(fixture: &Fixture) -> bool {
    fixture.window().window().is_visible()
}

pub(crate) fn signature_in(path: &Path) -> String {
    let file = File::open(path).expect("the file exists");
    let project = escher_project::read(file).expect("the file is a project");
    project.symmetry().signature().to_string()
}

#[test]
fn project_with_a_picture_opens_as_it_was_without_the_file_of_the_picture() {
    let folder = empty_folder("project-round");
    let path = folder.join("fish");
    let picture = saved("project-red.png", RED);
    let fixture = open();
    assert_eq!(title(&fixture), "Untitled");
    change(&fixture, "*442");
    open_picture(&fixture, &picture);
    assert_eq!(title(&fixture), "*Untitled");
    let slots = texts(&fixture);
    save_as(&fixture, &path);
    wait_for_title(&fixture, "fish.escher");
    fixture.element(&format!(
        "Saved fish.escher in the folder {}.",
        folder.display()
    ));
    std::fs::remove_file(picture).expect("the picture is removed");
    fixture.activate("New");
    wait_for_title(&fixture, "Untitled");
    fixture.wait("the first tiling", |window| {
        window.get_summary() == "*642, hyperbolic plane, 2 colours"
    });
    assert!(!fixture.is_enabled("Undo"));
    assert_eq!(texts(&fixture), ["Plain colour", "Plain colour"]);
    open_file(&fixture, &folder.join("fish.escher"));
    wait_for_title(&fixture, "fish.escher");
    fixture.wait("the picture", |window| shows(window, RED));
    assert_eq!(texts(&fixture), slots);
    assert_eq!(fixture.window().get_summary(), "*442, plane, 2 colours");
    assert_eq!(fixture.text_of("Signature"), "*442");
    assert!(!fixture.is_enabled("Undo"));
    close(&fixture);
    assert!(!is_visible(&fixture));
}

#[test]
fn undo_back_to_the_saved_state_clears_the_mark_and_a_view_sets_none() {
    let folder = empty_folder("project-mark");
    let fixture = open();
    save_as(&fixture, &folder.join("a.escher"));
    wait_for_title(&fixture, "a.escher");
    fixture.activate("Close");
    fixture.click(fixture.middle_of("Tiling"));
    fixture.press("+");
    assert_eq!(fixture.window().get_zoom(), "Zoom 110%");
    assert_eq!(title(&fixture), "a.escher");
    change(&fixture, "*442");
    assert_eq!(title(&fixture), "*a.escher");
    fixture.activate("Undo");
    assert_eq!(title(&fixture), "a.escher");
    fixture.activate("Redo");
    assert_eq!(title(&fixture), "*a.escher");
    fixture.press_with(&[Key::Control], "s");
    wait_for_title(&fixture, "a.escher");
    assert_eq!(signature_in(&folder.join("a.escher")), "*442");
    assert!(fixture.is_enabled("Undo"));
}

#[test]
fn closing_asks_about_unsaved_work_and_follows_each_answer() {
    let folder = empty_folder("project-close");
    let path = folder.join("a.escher");
    let fixture = open();
    fixture.activate("Close");
    change(&fixture, "*442");
    close(&fixture);
    assert!(is_visible(&fixture));
    fixture.element(UNSAVED);
    answer(&fixture, "Cancel");
    assert!(!has(fixture.window(), UNSAVED));
    assert!(is_visible(&fixture));
    close(&fixture);
    fixture.type_into(FIELD, &path.to_string_lossy());
    answer(&fixture, "Save");
    fixture.wait("the end", |window| !window.window().is_visible());
    assert_eq!(signature_in(&path), "*442");
    let fixture = open_another();
    change(&fixture, "*442");
    close(&fixture);
    answer(&fixture, "Discard");
    assert!(!is_visible(&fixture));
}

#[test]
fn closing_during_a_save_waits_for_the_file_and_asks_about_later_changes() {
    let folder = empty_folder("project-closing");
    let path = folder.join("a.escher");
    let fixture = open();
    change(&fixture, "*442");
    save_as(&fixture, &path);
    close(&fixture);
    assert!(is_visible(&fixture));
    fixture.wait("the end", |window| !window.window().is_visible());
    assert_eq!(signature_in(&path), "*442");

    let fixture = open_another();
    save_as(&fixture, &folder.join("b.escher"));
    fixture.activate("Look");
    fixture.activate("Background 2");
    close(&fixture);
    fixture.wait("the question", |window| has(window, UNSAVED));
    assert!(is_visible(&fixture));
    assert_eq!(title(&fixture), "*b.escher");
}

#[test]
fn failed_save_leaves_the_work_and_the_question() {
    let folder = empty_folder("project-failed");
    let fixture = open();
    change(&fixture, "*442");
    close(&fixture);
    fixture.type_into(FIELD, &folder.join("absent/a.escher").to_string_lossy());
    answer(&fixture, "Save");
    wait_for_text(&fixture, "Escher cannot save a.escher: ");
    fixture.element(UNSAVED);
    assert!(is_visible(&fixture));
    assert_eq!(title(&fixture), "*Untitled");
}

#[test]
fn file_that_another_window_changed_is_replaced_only_after_a_question() {
    let folder = empty_folder("project-two");
    let path = folder.join("a.escher");
    let question = "Another program has changed a.escher. Replace it?";
    let one = open();
    save_as(&one, &path);
    wait_for_title(&one, "a.escher");
    let other = open_another();
    open_file(&other, &path);
    wait_for_title(&other, "a.escher");
    let picture = saved("project-two.png", RED);
    open_picture(&other, &picture);
    wait_for_title(&other, "*a.escher");
    other.activate("Save");
    wait_for_title(&other, "a.escher");
    let theirs = std::fs::read(&path).expect("the file exists");
    change(&one, "*442");
    one.activate("Save");
    one.wait("the question", |window| has(window, question));
    answer(&one, "Keep");
    assert!(!has(one.window(), question));
    assert_eq!(std::fs::read(&path).expect("the file exists"), theirs);
    assert_eq!(title(&one), "*a.escher");
    one.activate("Save");
    one.wait("the question", |window| has(window, question));
    answer(&one, "Replace");
    wait_for_title(&one, "a.escher");
    assert_eq!(signature_in(&path), "*442");
    one.activate("Save");
    wait_for_text(&one, "Saved a.escher in the folder ");
}

#[test]
fn opened_project_waits_for_the_answer_about_unsaved_work() {
    let folder = empty_folder("project-open");
    let path = folder.join("a.escher");
    let fixture = open();
    save_as(&fixture, &path);
    wait_for_title(&fixture, "a.escher");
    fixture.activate("New");
    wait_for_title(&fixture, "Untitled");
    change(&fixture, "*442");
    open_file(&fixture, &path);
    fixture.wait("the question", |window| has(window, UNSAVED));
    assert_eq!(fixture.window().get_summary(), "*442, plane, 2 colours");
    fixture.activate("Close");
    fixture.wait("no question", |window| !has(window, UNSAVED));
    assert_eq!(title(&fixture), "*Untitled");
    let_answers_pass(&fixture);
    fixture.activate("Project");
    open_file(&fixture, &path);
    fixture.wait("the question", |window| has(window, UNSAVED));
    answer(&fixture, "Discard");
    wait_for_title(&fixture, "a.escher");
    assert_eq!(fixture.text_of("Signature"), "*642");
}

#[test]
fn cancelled_or_refused_opening_changes_nothing() {
    let folder = empty_folder("project-refused");
    let path = folder.join("a.escher");
    let fixture = open();
    save_as(&fixture, &path);
    wait_for_title(&fixture, "a.escher");
    change(&fixture, "*442");
    open_file(&fixture, &path);
    fixture.activate("Cancel");
    fixture.window().invoke_news_arrived();
    assert!(!has(fixture.window(), UNSAVED));
    wait_for_text(&fixture, "Opening a.escher was cancelled.");
    let whole = std::fs::read(&path).expect("the file exists");
    let half = whole.get(..whole.len() / 2).expect("the file has bytes");
    std::fs::write(folder.join("half.escher"), half).expect("the file is written");
    open_file(&fixture, &folder.join("half.escher"));
    fixture.wait("the reason", |window| {
        has(
            window,
            "Escher cannot open half.escher: the file is damaged or incomplete.",
        )
    });
    assert_eq!(title(&fixture), "*a.escher");
    assert_eq!(fixture.window().get_summary(), "*442, plane, 2 colours");
    assert!(fixture.is_enabled("Undo"));
}

#[test]
fn answers_stay_disabled_after_a_stall_of_the_window() {
    let fixture = open();
    change(&fixture, "*442");
    fixture.activate("New");
    fixture.wait("the question", |window| has(window, UNSAVED));
    mock_elapsed_time(Duration::from_secs(5));
    assert!(!fixture.is_enabled("Discard"));
    for _ in 0..9 {
        mock_elapsed_time(Duration::from_millis(50));
    }
    assert!(!fixture.is_enabled("Discard"));
    mock_elapsed_time(Duration::from_millis(50));
    assert!(fixture.is_enabled("Discard"));
}

#[test]
fn canvas_takes_the_keys_when_an_answer_removes_its_button() {
    let fixture = open();
    change(&fixture, "*442");
    for answer in ["Cancel", "Discard"] {
        let canvas = fixture.window().get_canvas();
        fixture.activate("New");
        fixture.wait("the question", |window| has(window, UNSAVED));
        let_answers_pass(&fixture);
        fixture.click(fixture.middle_of(answer));
        fixture.wait("the end of the question", |window| !has(window, UNSAVED));
        if answer == "Discard" {
            fixture.wait_for_another(&canvas);
        }
        let (zoom, before) = (fixture.window().get_zoom(), fixture.window().get_canvas());
        fixture.press("+");
        assert_ne!(fixture.window().get_zoom(), zoom, "{answer}");
        fixture.wait_for_another(&before);
        let_answers_pass(&fixture);
    }
}

#[test]
fn keys_of_the_project_work_from_another_panel() {
    let folder = empty_folder("project-keys");
    let (first, second) = (folder.join("a.escher"), folder.join("b.escher"));
    let fixture = open();
    save_as(&fixture, &first);
    wait_for_title(&fixture, "a.escher");
    fixture.activate("Look");
    fixture.activate("Background 2");
    fixture.press_with(&[Key::Control], "s");
    wait_for_title(&fixture, "a.escher");
    fixture.activate("Background 3");
    fixture.press_with(&[Key::Control], "n");
    fixture.wait("the question", |window| has(window, UNSAVED));
    answer(&fixture, "Cancel");
    let before = std::fs::read(&first).expect("the file exists");
    fixture.type_into(FIELD, &second.to_string_lossy());
    press_save_as(&fixture);
    wait_for_title(&fixture, "b.escher");
    assert_eq!(std::fs::read(&first).expect("the file exists"), before);
    assert_ne!(std::fs::read(&second).expect("the file exists"), before);
    fixture.type_into(FIELD, &first.to_string_lossy());
    fixture.press_with(&[Key::Control], "o");
    wait_for_title(&fixture, "a.escher");
}

#[test]
fn project_with_twelve_pictures_is_saved_again_without_a_loss() {
    let folder = empty_folder("project-twelve");
    let (first, second) = (folder.join("a.escher"), folder.join("b.escher"));
    let slots = (0..12_u8).map(|index| {
        let name = format!("{index}.png");
        let file = encode_png(30, 20, &[index * 20, 30, 40].repeat(600));
        let file = file.expect("the picture is encoded");
        let picture = Picture::new(name, file).expect("the bytes are a picture");
        Slot::new(Colour::BLACK, Some(picture), PicturePlacement::default())
    });
    let tiles = Tiles::Colouring(TileColouring::Parity);
    let project = write(&first, "*442", tiles, slots.collect());
    let fixture = open();
    open_file(&fixture, &first);
    wait_for_title(&fixture, "a.escher");
    save_as(&fixture, &second);
    wait_for_title(&fixture, "b.escher");
    let file = File::open(&second).expect("the file exists");
    let read = escher_project::read(file).expect("the file is a project");
    assert_eq!(read, project);
}

pub(crate) fn write(path: &Path, signature: &str, tiles: Tiles, slots: Vec<Slot>) -> Project {
    let signature = signature.parse().expect("the signature is valid");
    let project = Project::new(
        Symmetry::new(signature, Vec::new()).expect("the signature has no shape"),
        tiles,
        slots,
        Look::new(0.0, Colour::BLACK, Colour::WHITE, Shading::Flat),
        View::HOME,
        HyperbolicModel::Disk,
        Page::new(PageShape::Window, 4096, [4096, 4096], 4),
    );
    let project = project.expect("the parts fit together");
    let mut file = File::create(path).expect("the file is made");
    escher_project::write(&project, &mut file).expect("the project is written");
    project
}

fn press_save_as(fixture: &Fixture) {
    fixture.press_with(&[Key::Control, Key::Shift], "S");
}

#[test]
fn path_left_in_a_closed_panel_is_not_used_by_the_keys() {
    let folder = empty_folder("project-left-path");
    let path = folder.join("a.escher");
    let fixture = open();
    save_as(&fixture, &path);
    wait_for_title(&fixture, "a.escher");
    change(&fixture, "*442");
    fixture.type_into(FIELD, &folder.join("b.escher").to_string_lossy());
    fixture.window().set_dialog_open(true);
    for leave in ["Close", "Tab"] {
        if leave == "Tab" {
            fixture.activate("Project");
            fixture.click(fixture.middle_of("Tiling"));
            fixture.press(Key::Tab);
        } else {
            fixture.activate(leave);
        }
        fixture.press_with(&[Key::Control], "o");
        assert!(!has(fixture.window(), "Opening b.escher"), "{leave}");
        press_save_as(&fixture);
        assert!(!has(fixture.window(), "Saving b.escher"), "{leave}");
    }
}

#[test]
fn save_as_during_a_save_writes_the_newest_work_to_its_own_path() {
    let folder = empty_folder("project-queued");
    let fixture = open();
    save_as(&fixture, &folder.join("a.escher"));
    fixture.activate("Look");
    fixture.activate("Background 2");
    fixture.activate("Project");
    save_as(&fixture, &folder.join("b.escher"));
    fixture.activate("Save");
    close(&fixture);
    fixture.wait("the end", |window| !window.window().is_visible());
    let read = |name| std::fs::read(folder.join(name)).expect("the file exists");
    assert_ne!(read("a.escher"), read("b.escher"));
    assert_eq!(title(&fixture), "b.escher");
}

#[test]
fn save_after_a_failed_save_as_leaves_the_file_of_the_project() {
    let folder = empty_folder("project-after-failure");
    let (path, absent) = (folder.join("a.escher"), folder.join("absent/b"));
    let fixture = open();
    save_as(&fixture, &path);
    wait_for_title(&fixture, "a.escher");
    let before = std::fs::read(&path).expect("the file exists");
    change(&fixture, "*442");
    save_as(&fixture, &absent);
    fixture.activate("Save");
    wait_for_text(&fixture, "The project was not saved.");
    assert_eq!(title(&fixture), "*a.escher");
    assert_eq!(std::fs::read(&path).expect("the file exists"), before);
    assert_eq!(fixture.text_of(FIELD), absent.to_string_lossy().as_ref());
}

#[test]
fn path_that_failed_returns_only_to_an_empty_field_and_never_replaces_a_file_unasked() {
    let folder = empty_folder("project-path-back");
    let path = folder.join("a.escher");
    std::fs::write(&path, "no project").expect("the file is written");
    let fixture = open();
    open_file(&fixture, &path);
    wait_for_text(&fixture, "Escher cannot open a.escher: ");
    assert_eq!(fixture.text_of(FIELD), path.to_string_lossy().as_ref());
    press_save_as(&fixture);
    fixture.wait("the question", |window| {
        has(window, "a.escher exists already. Replace it?")
    });
    answer(&fixture, "Keep");
    assert_eq!(fixture.text_of(FIELD), "");
    let old = std::fs::read(&path).expect("the file exists");
    assert_eq!(old, b"no project");
    open_file(&fixture, &path);
    fixture.type_into(FIELD, "typed-meanwhile");
    wait_for_text(&fixture, "Escher cannot open a.escher: ");
    assert_eq!(fixture.text_of(FIELD), "typed-meanwhile");
    open_file(&fixture, &path);
    fixture.activate("Close");
    wait_for_text(&fixture, "Escher cannot open a.escher: ");
    fixture.activate("Project");
    assert_eq!(fixture.text_of(FIELD), "");
}

#[test]
fn new_during_a_save_takes_the_place_of_a_closing() {
    let folder = empty_folder("project-new-closing");
    let path = folder.join("a.escher");
    let fixture = open();
    change(&fixture, "*442");
    save_as(&fixture, &path);
    close(&fixture);
    fixture.press_with(&[Key::Control], "n");
    fixture.wait("the new project", |window| {
        window.get_project_title() == "Untitled"
            && window.get_summary() == "*642, hyperbolic plane, 2 colours"
    });
    assert!(is_visible(&fixture));
    assert_eq!(signature_in(&path), "*442");
}

#[test]
fn window_stays_open_with_the_reason_when_the_copy_before_the_closing_fails() {
    let folder = empty_folder("project-copy");
    let fixture = open();
    save_as(&fixture, &folder.join("a.escher"));
    wait_for_title(&fixture, "a.escher");
    save_as(&fixture, &folder.join("absent/b.escher"));
    close(&fixture);
    wait_for_text(&fixture, "Escher cannot save b.escher: ");
    assert!(is_visible(&fixture));
    assert!(!has(fixture.window(), UNSAVED));
}

#[test]
fn save_goes_on_with_the_new_or_the_opened_project() {
    let folder = empty_folder("project-save-first");
    let (first, second) = (folder.join("a.escher"), folder.join("b.escher"));
    let fixture = open();
    save_as(&fixture, &first);
    wait_for_title(&fixture, "a.escher");
    change(&fixture, "*442");
    fixture.activate("New");
    fixture.wait("the question", |window| has(window, UNSAVED));
    answer(&fixture, "Save");
    wait_for_title(&fixture, "Untitled");
    assert_eq!(signature_in(&first), "*442");
    fixture.wait("the first tiling", |window| {
        window.get_summary() == "*642, hyperbolic plane, 2 colours"
    });
    change(&fixture, "*632");
    open_file(&fixture, &first);
    fixture.wait("the question", |window| has(window, UNSAVED));
    fixture.type_into(FIELD, &second.to_string_lossy());
    answer(&fixture, "Save");
    wait_for_title(&fixture, "a.escher");
    assert_eq!(signature_in(&second), "*632");
    assert_eq!(fixture.text_of("Signature"), "*442");
}

#[test]
fn change_during_an_opening_brings_the_question() {
    let folder = empty_folder("project-late-change");
    let path = folder.join("a.escher");
    let fixture = open();
    save_as(&fixture, &path);
    wait_for_title(&fixture, "a.escher");
    open_file(&fixture, &path);
    fixture.activate("Look");
    fixture.activate("Background 2");
    fixture.wait("the question", |window| has(window, UNSAVED));
    assert_eq!(title(&fixture), "*a.escher");
}

#[test]
fn used_path_leaves_the_field_and_save_as_asks_before_it_replaces_the_own_file() {
    let folder = empty_folder("project-used-path");
    let path = folder.join("a.escher");
    let fixture = open();
    save_as(&fixture, &path);
    assert_eq!(fixture.text_of(FIELD), "");
    fixture.type_into(FIELD, "typed-meanwhile");
    wait_for_title(&fixture, "a.escher");
    assert_eq!(fixture.text_of(FIELD), "typed-meanwhile");
    open_file(&fixture, &folder.join("absent.escher"));
    assert_eq!(fixture.text_of(FIELD), "");
    wait_for_text(&fixture, "Escher cannot open absent.escher: ");
    let typed = folder.join("absent.escher");
    assert_eq!(fixture.text_of(FIELD), typed.to_string_lossy().as_ref());
    change(&fixture, "*442");
    let before = std::fs::read(&path).expect("the file exists");
    save_as(&fixture, &path);
    fixture.wait("the question", |window| {
        has(window, "a.escher exists already. Replace it?")
    });
    assert_eq!(std::fs::read(&path).expect("the file exists"), before);
    answer(&fixture, "Replace");
    wait_for_title(&fixture, "a.escher");
    assert_eq!(signature_in(&path), "*442");
}

#[test]
fn own_file_that_is_saved_before_its_opening_is_read_again() {
    let folder = empty_folder("project-again");
    let path = folder.join("a.escher");
    let fixture = open();
    save_as(&fixture, &path);
    wait_for_title(&fixture, "a.escher");
    change(&fixture, "*442");
    open_file(&fixture, &folder.join("../project-again/a.escher"));
    fixture.wait("the question", |window| has(window, UNSAVED));
    answer(&fixture, "Save");
    fixture.wait("the opened project", |window| {
        !has(window, UNSAVED) && !has(window, "Cancel")
    });
    assert_eq!(signature_in(&path), "*442");
    assert_eq!(fixture.text_of("Signature"), "*442");
    assert_eq!(title(&fixture), "a.escher");
}

#[test]
fn closing_goes_on_after_the_question_about_an_existing_file() {
    let folder = empty_folder("project-existing");
    let path = folder.join("a.escher");
    let question = "a.escher exists already. Replace it?";
    std::fs::write(&path, "old").expect("the file is written");
    let fixture = open();
    change(&fixture, "*442");
    close(&fixture);
    for answer in ["Keep", "Replace"] {
        fixture.type_into(FIELD, &path.to_string_lossy());
        let_answers_pass(&fixture);
        fixture.activate("Save");
        fixture.wait("the question", |window| has(window, question));
        assert_eq!(std::fs::read(&path).expect("the file exists"), b"old");
        self::answer(&fixture, answer);
        if answer == "Keep" {
            fixture.element(UNSAVED);
        }
    }
    fixture.wait("the end", |window| !window.window().is_visible());
    assert_eq!(signature_in(&path), "*442");
}

#[test]
fn closing_waits_for_a_picture_that_is_still_read() {
    let picture = saved("project-late.png", RED);
    let fixture = open();
    fixture.activate("Close");
    fixture.type_into(PATH, &picture.to_string_lossy());
    close(&fixture);
    assert!(is_visible(&fixture));
    fixture.element(UNSAVED);
}

#[test]
fn question_goes_away_when_the_picture_that_was_read_is_refused() {
    let picture = empty_folder("project-bad-picture").join("bad.png");
    std::fs::write(&picture, "no picture").expect("the file is written");
    let fixture = open();
    fixture.activate("Close");
    fixture.type_into(PATH, &picture.to_string_lossy());
    close(&fixture);
    fixture.element(UNSAVED);
    wait_for_text(&fixture, "Nothing is unsaved any more");
    assert!(!has(fixture.window(), UNSAVED));
    assert!(is_visible(&fixture));
    close(&fixture);
    assert!(!is_visible(&fixture));
}

#[test]
fn question_goes_away_when_undo_leaves_nothing_unsaved() {
    let fixture = open();
    let withdrawn = "Nothing is unsaved any more";
    change(&fixture, "*442");
    close(&fixture);
    fixture.element(UNSAVED);
    fixture.activate("Undo");
    assert!(!has(fixture.window(), UNSAVED));
    wait_for_text(&fixture, withdrawn);
    fixture.enter("*632");
    close(&fixture);
    fixture.element(UNSAVED);
    fixture.activate("Undo");
    assert!(!has(fixture.window(), UNSAVED));
    wait_for_text(&fixture, withdrawn);
    close(&fixture);
    assert!(!is_visible(&fixture));
}

#[test]
fn save_does_not_use_a_path_that_could_not_be_opened() {
    let folder = empty_folder("project-mistyped");
    let path = folder.join("fihs.escher");
    let fixture = open();
    let typed = |fixture: &Fixture| fixture.text_of(FIELD) == path.to_string_lossy().as_ref();
    open_file(&fixture, &path);
    wait_for_text(&fixture, "Escher cannot open fihs.escher: ");
    assert!(typed(&fixture));
    fixture.window().set_dialog_open(true);
    fixture.activate("Save");
    wait_for_text(&fixture, "A file dialog is still open.");
    assert!(typed(&fixture));
    fixture.window().set_dialog_open(false);
    press_save_as(&fixture);
    wait_for_title(&fixture, "fihs.escher");
    assert!(path.exists());
}

#[test]
fn path_that_was_used_does_not_return_after_a_later_failure() {
    let folder = empty_folder("project-forgotten-path");
    let own = folder.join("own");
    std::fs::create_dir_all(&own).expect("the folder is made");
    let path = own.join("a.escher");
    let first = open();
    for (fixture, opens) in [(first, false), (open_another(), true)] {
        if opens {
            open_file(&fixture, &path);
        } else {
            save_as(&fixture, &path);
        }
        wait_for_title(&fixture, "a.escher");
        std::fs::rename(&own, folder.join("away")).expect("the folder is moved");
        fixture.activate("Save");
        wait_for_text(&fixture, "Escher cannot save a.escher: ");
        assert_eq!(fixture.text_of(FIELD), "");
        std::fs::rename(folder.join("away"), &own).expect("the folder is moved back");
    }
}

#[test]
fn closing_asks_while_a_symmetry_is_still_built() {
    let fixture = open();
    fixture.enter("*442");
    close(&fixture);
    assert!(is_visible(&fixture));
    fixture.element(UNSAVED);
}

pub(crate) fn write_with_an_unknown_colouring(path: &Path) {
    let domain = FundamentalDomain::build(&"*333".parse().expect("the signature is valid"));
    let domain = domain.expect("the signature has a domain");
    let found = colourings_with(&domain, 3, SearchBudget::DEFAULT).expect("the search runs");
    let found = found.list().first().expect("a colouring exists");
    let slots =
        [Colour::BLACK; 3].map(|colour| Slot::new(colour, None, PicturePlacement::default()));
    let tiles = Tiles::Colouring(TileColouring::Found(FoundResult::new(found)));
    write(path, "*542", tiles, slots.to_vec());
}

#[test]
fn project_with_an_unknown_colouring_opens_without_its_file() {
    let folder = empty_folder("project-unknown");
    let path = folder.join("a.escher");
    write_with_an_unknown_colouring(&path);
    let before = std::fs::read(&path).expect("the file exists");
    let fixture = open();
    open_file(&fixture, &path);
    wait_for_text(
        &fixture,
        "The file stays as it was, and Save asks for a new file.",
    );
    assert_eq!(title(&fixture), "Untitled");
    wait_for_text(&fixture, "Escher did not find the colouring of the project");
    fixture.type_into(FIELD, &path.to_string_lossy());
    fixture.activate("Save");
    fixture.wait("the question", |window| {
        has(window, "a.escher exists already. Replace it?")
    });
    assert_eq!(std::fs::read(&path).expect("the file exists"), before);
}

#[cfg(unix)]
#[test]
fn question_about_a_changed_file_names_the_file_behind_a_link() {
    let folder = empty_folder("project-link");
    let (path, link) = (folder.join("a.escher"), folder.join("link.escher"));
    let fixture = open();
    save_as(&fixture, &path);
    wait_for_title(&fixture, "a.escher");
    std::os::unix::fs::symlink(&path, &link).expect("the link is made");
    open_file(&fixture, &link);
    wait_for_title(&fixture, "link.escher");
    std::fs::write(&path, "another").expect("the file is written");
    fixture.activate("Save");
    fixture.wait("the question", |window| has(window, "Replace"));
    let file = path.canonicalize().expect("the file exists");
    fixture.element(&format!(
        "Another program has changed {}, the file behind the link link.escher. Replace it?",
        file.display()
    ));
}
