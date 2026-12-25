use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use escher_gui::{App, MainWindow};
use escher_render::encode_png;
use i_slint_backend_testing::{AccessibleRole, ElementHandle, init_no_event_loop};
use slint::platform::{Key, PointerEventButton, WindowEvent, update_timers_and_animations};
use slint::{ComponentHandle as _, Image, LogicalPosition, LogicalSize, Model as _, SharedString};

const CHANGED: f64 = 0.2;
pub(crate) const PATH: &str = "Path of a picture";
pub(crate) const PATIENCE: Duration = Duration::from_secs(300);

pub(crate) fn link_file(file: &Path, link: &Path) {
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(file, link);
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(file, link);
    made.expect("the link is made");
}

pub(crate) fn shown_real_path(path: &Path) -> String {
    let path = path.canonicalize().expect("the file exists");
    let path = path.display().to_string();
    if cfg!(windows) {
        path.replacen(r"\\?\", "", 1)
    } else {
        path
    }
}

pub(crate) struct Fixture {
    app: App,
}

impl Fixture {
    pub(crate) fn open() -> Self {
        init_no_event_loop();
        Self::open_another()
    }

    pub(crate) fn open_another() -> Self {
        Self::open_with(None)
    }

    pub(crate) fn open_in(recovery_folder: &Path) -> Self {
        init_no_event_loop();
        Self::open_with(Some(recovery_folder.to_owned()))
    }

    pub(crate) fn open_with(recovery_folder: Option<PathBuf>) -> Self {
        let fixture = Self {
            app: App::new(recovery_folder).expect("the window opens"),
        };
        let window = fixture.window();
        window.show().expect("the window is shown");
        fixture.resize(1000.0, 600.0);
        fixture.wait("the first tiling", |window| {
            window.get_summary() == "*642, hyperbolic plane, 2 colours" && fits(window)
        });
        fixture
    }

    pub(crate) fn resize(&self, width: f32, height: f32) {
        self.send(WindowEvent::Resized {
            size: LogicalSize::new(width, height),
        });
        self.window().invoke_area_changed();
    }

    pub(crate) fn end(self) {
        self.app.close();
    }

    pub(crate) fn window(&self) -> &MainWindow {
        self.app.window()
    }

    pub(crate) fn wait(&self, what: &str, done: impl Fn(&MainWindow) -> bool) {
        let start = Instant::now();
        while !done(self.window()) {
            assert!(start.elapsed() < PATIENCE, "{what} did not appear");
            std::thread::sleep(Duration::from_millis(1));
            self.window().invoke_news_arrived();
            update_timers_and_animations();
        }
    }

    pub(crate) fn wait_for_another(&self, picture: &Image) {
        self.wait("another picture", |window| {
            fits(window) && changed_share(&window.get_canvas(), picture) > CHANGED
        });
    }

    pub(crate) fn wait_for_the_same(&self, picture: &Image) {
        self.wait("the same picture", |window| {
            fits(window) && changed_share(&window.get_canvas(), picture) < CHANGED
        });
    }

    pub(crate) fn enter(&self, text: &str) {
        self.type_into("Signature", text);
    }

    pub(crate) fn type_into(&self, field: &str, text: &str) {
        self.click(self.middle_of(field));
        self.element(field).set_accessible_value(text);
        self.press(Key::Return);
    }

    pub(crate) fn click(&self, position: LogicalPosition) {
        let button = PointerEventButton::Left;
        self.send(WindowEvent::PointerPressed { position, button });
        self.send(WindowEvent::PointerReleased { position, button });
    }

    pub(crate) fn hold_slider(&self, label: &str, shares: &[f32]) -> LogicalPosition {
        let slider = self.element(label);
        let (corner, size) = (slider.absolute_position(), slider.size());
        let mut positions = shares.iter().map(|share| {
            LogicalPosition::new(corner.x + share * size.width, corner.y + size.height / 2.0)
        });
        let button = PointerEventButton::Left;
        let mut position = positions.next().expect("the drag has a start");
        self.send(WindowEvent::PointerPressed { position, button });
        for next in positions {
            position = next;
            self.send(WindowEvent::PointerMoved { position });
        }
        position
    }

    pub(crate) fn release(&self, position: LogicalPosition) {
        let button = PointerEventButton::Left;
        self.send(WindowEvent::PointerReleased { position, button });
    }

    pub(crate) fn drag_slider(&self, label: &str, shares: &[f32]) {
        self.release(self.hold_slider(label, shares));
    }

    pub(crate) fn element(&self, label: &str) -> ElementHandle {
        let mut found = ElementHandle::find_by_accessible_label(self.window(), label);
        found
            .find(|element| element.accessible_role() != Some(AccessibleRole::None))
            .unwrap_or_else(|| panic!("the window has no element {label}"))
    }

    pub(crate) fn middle_of(&self, label: &str) -> LogicalPosition {
        let element = self.element(label);
        let (corner, size) = (element.absolute_position(), element.size());
        LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0)
    }

    pub(crate) fn send(&self, event: WindowEvent) {
        self.window().window().dispatch_event(event);
    }

    pub(crate) fn activate(&self, label: &str) {
        self.element(label).invoke_accessible_default_action();
    }

    pub(crate) fn press(&self, key: impl Into<SharedString>) {
        self.send(WindowEvent::KeyPressed { text: key.into() });
    }

    pub(crate) fn press_with(&self, held: &[Key], key: &str) {
        for &key in held {
            self.press(key);
        }
        self.press(key);
        for text in [key.into()]
            .into_iter()
            .chain(held.iter().rev().map(|&key| key.into()))
        {
            self.send(WindowEvent::KeyReleased { text });
        }
    }

    pub(crate) fn text_of(&self, field: &str) -> SharedString {
        let text = self.element(field).accessible_value();
        text.expect("a field has a text")
    }

    pub(crate) fn is_enabled(&self, label: &str) -> bool {
        self.element(label).accessible_enabled() == Some(true)
    }
}

pub(crate) fn has(window: &MainWindow, label: &str) -> bool {
    ElementHandle::find_by_accessible_label(window, label)
        .next()
        .is_some()
}

pub(crate) fn fits(window: &MainWindow) -> bool {
    let size = window.get_canvas().size();
    i32::try_from(size.width) == Ok(window.get_pixel_width())
        && i32::try_from(size.height) == Ok(window.get_pixel_height())
}

pub(crate) fn saved(name: &str, colour: [u8; 3]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let file = encode_png(30, 20, &colour.repeat(600)).expect("the picture is encoded");
    std::fs::write(&path, file).expect("the picture is saved");
    path
}

pub(crate) fn texts(fixture: &Fixture) -> Vec<SharedString> {
    let rows = fixture.window().get_slots();
    rows.iter().map(|row| row.text).collect()
}

pub(crate) fn shows(window: &MainWindow, colour: [u8; 3]) -> bool {
    let pixels = window.get_canvas().to_rgb8();
    let pixels = pixels.expect("the canvas has pixels");
    let pixels = pixels.as_slice().iter();
    let near = |[red, green, blue]: [u8; 3]| {
        [(red, colour[0]), (green, colour[1]), (blue, colour[2])]
            .iter()
            .all(|&(found, expected)| found.abs_diff(expected) < 4)
    };
    pixels
        .map(|pixel| [pixel.r, pixel.g, pixel.b])
        .filter(|&pixel| near(pixel))
        .count()
        > 5000
}

pub(crate) fn select_tile_a(fixture: &Fixture) -> LogicalPosition {
    let middle = fixture.middle_of("Tiling");
    for step in [30.0, -30.0] {
        let position = LogicalPosition::new(middle.x + step, middle.y + 12.0);
        fixture.click(position);
        if fixture.window().get_selected_slot() == 0 {
            return position;
        }
    }
    panic!("no tile A is near the middle");
}

fn changed_share(one: &Image, other: &Image) -> f64 {
    let pixels = |image: &Image| image.to_rgb8().expect("the canvas has pixels");
    let (one, other) = (pixels(one), pixels(other));
    if (one.width(), one.height()) != (other.width(), other.height()) {
        return 1.0;
    }
    let mut changed = 0.0;
    let mut all = 0.0;
    for (a, b) in one.as_slice().iter().zip(other.as_slice()) {
        let far = |a: u8, b: u8| a.abs_diff(b) > 60;
        all += 1.0;
        if far(a.r, b.r) || far(a.g, b.g) || far(a.b, b.b) {
            changed += 1.0;
        }
    }
    changed / all
}
