use std::time::{Duration, Instant};

use escher_gui::App;
use i_slint_backend_testing::init_integration_test_with_system_time;
use slint::{ComponentHandle as _, Timer, TimerMode};

use crate::common::PATIENCE;

#[test]
fn event_loop_receives_the_first_tiling() {
    init_integration_test_with_system_time();
    let app = App::new(None).expect("the window opens");
    let window = app.window().as_weak();
    let start = Instant::now();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(5), move || {
        let shown = window
            .upgrade()
            .is_some_and(|window| window.get_canvas().size().width > 0);
        if shown || start.elapsed() > PATIENCE {
            slint::quit_event_loop().expect("the event loop runs");
        }
    });
    app.window().run().expect("the event loop runs");
    assert!(app.window().get_canvas().size().width > 0);
    assert_eq!(app.window().get_zoom(), "Zoom 100%");
}
