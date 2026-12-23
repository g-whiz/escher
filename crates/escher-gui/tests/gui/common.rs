use std::time::{Duration, Instant};

use escher_gui::{App, MainWindow};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, init_no_event_loop};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, Image, LogicalPosition, LogicalSize, SharedString};

const CHANGED: f64 = 0.2;
pub(crate) const PATIENCE: Duration = Duration::from_secs(300);

pub(crate) struct Fixture {
    app: App,
}

impl Fixture {
    pub(crate) fn open() -> Self {
        init_no_event_loop();
        let fixture = Self {
            app: App::new().expect("the window opens"),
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

    pub(crate) fn window(&self) -> &MainWindow {
        self.app.window()
    }

    pub(crate) fn wait(&self, what: &str, done: impl Fn(&MainWindow) -> bool) {
        let start = Instant::now();
        while !done(self.window()) {
            assert!(start.elapsed() < PATIENCE, "{what} did not appear");
            std::thread::sleep(Duration::from_millis(1));
            self.window().invoke_news_arrived();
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
