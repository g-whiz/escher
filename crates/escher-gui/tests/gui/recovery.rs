use std::fs::{self, File, TryLockError};
use std::io::{Read as _, stdin};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use escher_project::{TileColouring, Tiles};
use i_slint_backend_testing::mock_elapsed_time;

use crate::common::{Fixture, PATIENCE, has};
use crate::project::{
    FIELD, UNSAVED, answer, change, close, empty_folder, is_visible, let_answers_pass,
    pass_half_a_second, save_as, show_project, signature_in, title, wait_for_text, wait_for_title,
    write, write_with_an_unknown_colouring,
};

const FOLDER_VARIABLE: &str = "ESCHER_TEST_RECOVERY_FOLDER";
const CHILD: &str = "recovery::window_that_another_test_kills";
const NO_COPY: &str =
    "Escher cannot keep a recovery copy: the recovery folder is a link or a file.";
const HOUR: u64 = 3600;
const MINUTE: Duration = Duration::from_secs(60);

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        self.0.kill().expect("the program is killed");
        self.0.wait().expect("the program ends");
    }
}

fn open(folder: &Path) -> Fixture {
    show_project(Fixture::open_in(folder))
}

fn open_after_a_crash(folder: &Path) -> Fixture {
    let fixture = Fixture::open_in(folder);
    fixture.resize(1000.0, 820.0);
    wait_for_text(&fixture, "Escher kept unsaved work of ");
    fixture
}

fn copy(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.escher"))
}

fn put_copy(folder: &Path, number: u32, signature: &str, age: u64) {
    let path = copy(folder, number);
    let tiles = Tiles::Colouring(TileColouring::Parity);
    write(&path, signature, tiles, Vec::new());
    let file = File::options().write(true).open(path);
    let time = SystemTime::now() - Duration::from_secs(age);
    let set = file.expect("the copy exists").set_modified(time);
    set.expect("the time is set");
}

fn pass_a_minute(fixture: &Fixture) {
    mock_elapsed_time(MINUTE);
    fixture.window().invoke_news_arrived();
}

fn wait_for_copy(fixture: &Fixture, path: &Path, signature: &str) {
    fixture.wait("the copy", |_| {
        path.exists() && signature_in(path) == signature
    });
}

fn change_and_wait_for_copy(fixture: &Fixture, folder: &Path) {
    change(fixture, "*442");
    pass_a_minute(fixture);
    wait_for_copy(fixture, &copy(folder, 1), "*442");
}

fn fail_a_copy(fixture: &Fixture) {
    change(fixture, "*442");
    pass_a_minute(fixture);
    fixture.wait("the problem", |window| has(window, NO_COPY));
}

fn is_locked(folder: &Path, number: u32) -> bool {
    let file = File::open(folder.join(format!("{number}.lock")));
    let locked = file.expect("the lock file exists").try_lock();
    matches!(locked, Err(TryLockError::WouldBlock))
}

#[test]
fn unsaved_work_is_copied_after_a_minute_and_never_into_the_own_file() {
    let folder = empty_folder("recovery-minute");
    let copies = folder.join("copies");
    let path = folder.join("a.escher");
    let fixture = open(&copies);
    save_as(&fixture, &path);
    wait_for_title(&fixture, "a.escher");
    let saved = fs::read(&path).expect("the file exists");
    fixture.click(fixture.middle_of("Tiling"));
    fixture.press("+");
    pass_a_minute(&fixture);
    change(&fixture, "*442");
    fixture.activate("Undo");
    pass_a_minute(&fixture);
    assert_eq!(title(&fixture), "a.escher");
    assert!(!copies.exists());
    fixture.activate("Redo");
    pass_a_minute(&fixture);
    wait_for_copy(&fixture, &copy(&copies, 1), "*442");
    let beside = fs::read_to_string(copies.join("1.path"));
    assert_eq!(beside.map(PathBuf::from).ok(), Some(path.clone()));
    assert_eq!(fs::read(&path).expect("the file exists"), saved);
    fixture.activate("Save");
    fixture.wait("the removal", |_| !copy(&copies, 1).exists());
    assert_eq!(signature_in(&path), "*442");
}

#[test]
fn no_copy_is_made_before_a_minute() {
    let copies = empty_folder("recovery-early").join("copies");
    let fixture = open(&copies);
    change(&fixture, "*442");
    mock_elapsed_time(Duration::from_secs(59));
    fixture.end();
    assert!(!copies.exists());
}

#[test]
fn copy_is_made_during_a_drag() {
    let copies = empty_folder("recovery-drag").join("copies");
    let fixture = open(&copies);
    fixture.activate("Look");
    let position = fixture.hold_slider("Border", &[0.0, 0.5]);
    pass_a_minute(&fixture);
    fixture.wait("the copy", |_| copy(&copies, 1).exists());
    fixture.release(position);
}

#[test]
fn discarding_at_the_closing_removes_the_copy_and_leaving_a_save_loses_no_work() {
    let folder = empty_folder("recovery-closing");
    let copies = folder.join("discarded");
    let fixture = open(&copies);
    change_and_wait_for_copy(&fixture, &copies);
    close(&fixture);
    answer(&fixture, "Discard");
    assert!(!is_visible(&fixture));
    fixture.wait("the removal", |_| !copy(&copies, 1).exists());
    fixture.end();

    let copies = folder.join("left");
    fs::write(&copies, "").expect("a file takes the place of the folder");
    let fixture = show_project(Fixture::open_with(Some(copies.clone())));
    fail_a_copy(&fixture);
    fs::remove_file(&copies).expect("the file is removed");
    pass_a_minute(&fixture);
    fixture.wait("the report of the copy", |window| !has(window, NO_COPY));
    let path = folder.join("a.escher");
    save_as(&fixture, &path);
    close(&fixture);
    close(&fixture);
    let text = "The save has not ended yet. Close without waiting for it? The changes since the last recovery copy would be lost.";
    fixture.element(text);
    pass_half_a_second();
    fixture.activate("Close without saving");
    assert!(!is_visible(&fixture));
    fixture.end();
    assert!(copy(&copies, 1).exists() || signature_in(&path) == "*442");
}

#[test]
#[ignore = "another test starts it as a program of its own and kills it"]
fn window_that_another_test_kills() {
    let folder = std::env::var_os(FOLDER_VARIABLE);
    let folder = PathBuf::from(folder.expect("the test that kills it names a folder"));
    let fixture = open(&folder);
    change_and_wait_for_copy(&fixture, &folder);
    let read = stdin().read(&mut [0]);
    read.expect("the test that kills it holds the input open");
}

#[test]
fn copy_of_a_killed_program_is_offered_and_recovered() {
    let folder = empty_folder("recovery-killed");
    let copies = folder.join("copies");
    let program = std::env::current_exe().expect("the test program has a path");
    let killed = Command::new(program)
        .args(["--exact", CHILD, "--ignored"])
        .env(FOLDER_VARIABLE, &copies)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn();
    let mut killed = Killed(killed.expect("the program starts"));
    let start = Instant::now();
    while !copy(&copies, 1).exists() {
        let status = killed.0.try_wait().expect("the program is watched");
        assert_eq!(status, None, "the program ended without a copy");
        assert!(start.elapsed() < PATIENCE, "the program made no copy");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(is_locked(&copies, 1));
    drop(killed);
    while is_locked(&copies, 1) {
        assert!(start.elapsed() < PATIENCE, "the lock stays");
        std::thread::sleep(Duration::from_millis(5));
    }

    let fixture = open_after_a_crash(&copies);
    assert!(is_locked(&copies, 1));
    answer(&fixture, "Recover");
    wait_for_title(&fixture, "*Untitled");
    assert_eq!(fixture.window().get_summary(), "*442, plane, 2 colours");
    assert!(!fixture.is_enabled("Undo"));
    assert!(is_locked(&copies, 1));
    close(&fixture);
    fixture.element(UNSAVED);
    answer(&fixture, "Cancel");
    save_as(&fixture, &folder.join("a.escher"));
    wait_for_title(&fixture, "a.escher");
    fixture.wait("the removal", |_| !copy(&copies, 1).exists());
}

#[test]
fn each_copy_is_asked_about_and_only_a_deleted_one_goes() {
    let folder = empty_folder("recovery-answers");
    for (number, signature, age) in [
        (1, "*442", 60 * HOUR),
        (2, "*632", 11 * HOUR / 2),
        (3, "*333", 3 * HOUR / 2),
    ] {
        put_copy(&folder, number, signature, age);
    }
    fs::write(
        folder.join("2.path"),
        folder.join("fish.escher").as_os_str().as_encoded_bytes(),
    )
    .expect("the path is written");
    let fixture = open_after_a_crash(&folder);
    let question = |number: u32, age: &str, name: &str| {
        format!(
            "Escher kept unsaved work of {name} from {age} ago (copy {number} of 3). Recover it?"
        )
    };
    fixture.element(&question(1, "1 hour", "an untitled project"));
    let_answers_pass(&fixture);
    fixture.activate("Delete");
    fixture.element(&question(2, "5 hours", "fish.escher"));
    assert!(!fixture.is_enabled("Delete"));
    answer(&fixture, "Not now");
    fixture.element(&question(3, "2 days", "an untitled project"));
    answer(&fixture, "Not now");
    assert!(!has(fixture.window(), "Recover"));
    fixture.wait("the released locks", |_| {
        !is_locked(&folder, 1) && !is_locked(&folder, 2) && !copy(&folder, 3).exists()
    });
    assert!(copy(&folder, 1).exists() && copy(&folder, 2).exists());
}

#[test]
fn double_click_on_recover_saves_nothing() {
    let folder = empty_folder("recovery-double");
    let copies = folder.join("copies");
    fs::create_dir(&copies).expect("the folder is made");
    let path = folder.join("fish.escher");
    put_copy(&copies, 1, "*442", 60);
    fs::write(copies.join("1.path"), path.as_os_str().as_encoded_bytes())
        .expect("the path is written");
    let fixture = open_after_a_crash(&copies);
    let_answers_pass(&fixture);
    let position = fixture.middle_of("Recover");
    fixture.click(position);
    fixture.click(position);
    assert!(!fixture.is_enabled("Save") && !fixture.is_enabled("New"));
    wait_for_title(&fixture, "*fish.escher");
    assert!(!path.exists());
    let_answers_pass(&fixture);
    assert!(fixture.is_enabled("Save") && fixture.is_enabled("New"));
}

#[test]
fn closing_the_panel_leaves_every_copy() {
    let folder = empty_folder("recovery-panel");
    put_copy(&folder, 1, "*442", 60);
    put_copy(&folder, 2, "*632", 120);
    let fixture = open_after_a_crash(&folder);
    fixture.activate("Close");
    fixture.wait("the released locks", |_| {
        !is_locked(&folder, 1) && !is_locked(&folder, 2)
    });
    assert!(!has(fixture.window(), "Recover"));
    assert!(copy(&folder, 1).exists() && copy(&folder, 2).exists());
}

#[test]
fn copy_that_cannot_be_read_stays_until_it_is_deleted() {
    let folder = empty_folder("recovery-damaged");
    fs::write(copy(&folder, 1), "damaged").expect("the copy is written");
    let fixture = open_after_a_crash(&folder);
    answer(&fixture, "Recover");
    wait_for_text(
        &fixture,
        "Escher cannot open the recovery copy of an untitled project: ",
    );
    assert_eq!(title(&fixture), "Untitled");
    assert!(copy(&folder, 1).exists());
    answer(&fixture, "Delete");
    fixture.wait("the removal", |_| !copy(&folder, 1).exists());
}

#[test]
fn recovered_project_replaces_its_file_only_after_a_question() {
    let folder = empty_folder("recovery-file");
    let copies = folder.join("copies");
    fs::create_dir(&copies).expect("the folder is made");
    let path = folder.join("fish.escher");
    write(
        &path,
        "*632",
        Tiles::Colouring(TileColouring::Parity),
        Vec::new(),
    );
    put_copy(&copies, 1, "*442", 60);
    fs::write(copies.join("1.path"), path.as_os_str().as_encoded_bytes())
        .expect("the path is written");
    let fixture = open_after_a_crash(&copies);
    answer(&fixture, "Recover");
    wait_for_title(&fixture, "*fish.escher");
    fixture.activate("Save");
    fixture.wait("the question", |window| {
        has(window, "fish.escher exists already. Replace it?")
    });
    assert_eq!(signature_in(&path), "*632");
    answer(&fixture, "Replace");
    wait_for_title(&fixture, "fish.escher");
    assert_eq!(signature_in(&path), "*442");
    fixture.wait("the removal", |_| !copy(&copies, 1).exists());
}

#[test]
fn note_about_a_missing_part_stays_after_the_save_before_the_recovery() {
    let folder = empty_folder("recovery-part");
    let copies = folder.join("copies");
    fs::create_dir(&copies).expect("the folder is made");
    write_with_an_unknown_colouring(&copy(&copies, 1));
    let fixture = open_after_a_crash(&copies);
    change(&fixture, "*442");
    answer(&fixture, "Recover");
    fixture.wait("the question", |window| has(window, UNSAVED));
    let_answers_pass(&fixture);
    let path = folder.join("a.escher");
    fixture.type_into(FIELD, &path.to_string_lossy());
    fixture.activate("Save");
    wait_for_title(&fixture, "*Untitled");
    fixture.wait("the recovered project", |window| {
        window.get_summary().starts_with("*542")
    });
    assert_eq!(signature_in(&path), "*442");
    wait_for_text(
        &fixture,
        "The recovery copy stays as it was, and Save asks for a new file.",
    );
}

#[test]
fn copy_with_an_unusable_lock_is_named_until_the_window_closes() {
    let copies = empty_folder("recovery-lock");
    put_copy(&copies, 1, "*442", HOUR);
    put_copy(&copies, 2, "*632", HOUR);
    fs::create_dir(copies.join("1.lock")).expect("the folder is made");
    let fixture = open_after_a_crash(&copies);
    let note = "Escher cannot use the recovery copy 1.escher: its lock file 1.lock cannot be used: the lock is not a regular file.";
    fixture.element(note);
    answer(&fixture, "Recover");
    wait_for_title(&fixture, "*Untitled");
    fixture.element(note);
    assert!(copy(&copies, 1).exists());
}

#[test]
fn missing_copy_is_said_until_a_copy_succeeds() {
    let copies = empty_folder("recovery-missing").join("copies");
    fs::write(&copies, "").expect("a file takes the place of the folder");
    let fixture = open(&copies);
    let note = "Escher cannot look for recovery copies: the recovery folder is a link or a file.";
    fixture.wait("the note", |window| has(window, note));
    fail_a_copy(&fixture);
    fixture.activate("Look");
    fixture.element(note);
    fixture.element(NO_COPY);
    fs::remove_file(&copies).expect("the file is removed");
    pass_a_minute(&fixture);
    wait_for_copy(&fixture, &copy(&copies, 1), "*442");
    fixture.wait("the end of the problem", |window| !has(window, NO_COPY));
}
