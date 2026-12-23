use core::cell::RefCell;
use core::fmt;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use escher_render::{HyperbolicModel, View};
use escher_signature::{Geometry, Signature};
use glam::DVec2;
use slint::{BackendSelector, ComponentHandle as _, Image, ModelRc, SharedString, VecModel, Weak};

use crate::error::{Error, Result};
use crate::mailbox::Mailbox;
use crate::painter::{News, Painter};
use crate::session::{Area, Message, Session};
use crate::symmetry::{Symmetry, explained, reason};
use crate::ui::MainWindow;

const FIRST_SIGNATURE: &str = "*642";
const BACKEND_VARIABLE: &str = "SLINT_BACKEND";

const MODELS: [(HyperbolicModel, &str); 4] = [
    (HyperbolicModel::Disk, "Poincare disk"),
    (HyperbolicModel::HalfPlane, "Half-plane"),
    (HyperbolicModel::Band, "Band"),
    (HyperbolicModel::Klein, "Klein disk"),
];

/// The window of Escher with its state and its threads.
///
/// The window shows the tiling of the signature `*642` first. A thread draws
/// it and hands each picture to the event loop, so the canvas stays empty
/// until the event loop runs. That thread ends after the value is dropped.
///
/// The type is neither `Send` nor `Sync`, because a window belongs to the
/// thread that made it.
///
/// # Examples
///
/// ```no_run
/// use slint::ComponentHandle as _;
///
/// let app = escher_gui::App::new()?;
/// app.window().run()?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct App {
    window: MainWindow,
}

impl fmt::Debug for App {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("App").finish_non_exhaustive()
    }
}

impl App {
    /// Creates the window, without showing it, and starts the threads that
    /// draw the tiling.
    ///
    /// Uses the Slint platform of the process, and the default one of Slint
    /// when none is set.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::Window`](crate::ErrorKind::Window) when no window can be
    ///   created, such as without a display,
    /// - [`ErrorKind::Threads`](crate::ErrorKind::Threads) when a thread
    ///   cannot be started.
    pub fn new() -> Result<Self> {
        let (window, _) = assemble()?;
        Ok(Self { window })
    }

    /// Returns the window, to show it or to run the event loop with it.
    #[must_use]
    pub fn window(&self) -> &MainWindow {
        &self.window
    }
}

fn assemble() -> Result<(MainWindow, Rc<Controller>)> {
    let window = MainWindow::new().map_err(Error::window)?;
    let news = Arc::new(Mailbox::default());
    let weak = window.as_weak();
    let painter = Painter::start(Arc::clone(&news), move || announce(&weak))?;
    let controller = Rc::new(Controller {
        window: window.as_weak(),
        session: RefCell::new(Session::new()),
        painter,
        news,
    });
    let labels: Vec<SharedString> = MODELS.iter().map(|&(_, label)| label.into()).collect();
    window.set_models(ModelRc::new(VecModel::from(labels)));
    connect(&window, &controller);
    controller.measure();
    window.set_signature(FIRST_SIGNATURE.into());
    controller.enter(FIRST_SIGNATURE);
    Ok((window, controller))
}

/// Opens the window, runs the program until the artist closes it, and returns
/// the exit status of the process.
///
/// Writes a line to standard error when the window cannot open or its event
/// loop fails. The window is drawn on the CPU, unless the environment variable
/// `SLINT_BACKEND` names another renderer of Slint, such as
/// `winit-femtovg-wgpu`.
pub fn run() -> ExitCode {
    match open() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            #[expect(
                clippy::print_stderr,
                reason = "the program has no window in which it could show why the window failed"
            )]
            {
                eprintln!("error: {}", explained(&error));
            }
            ExitCode::FAILURE
        }
    }
}

fn open() -> Result<()> {
    if std::env::var_os(BACKEND_VARIABLE).is_none() {
        BackendSelector::new()
            .backend_name("winit".to_owned())
            .renderer_name("software".to_owned())
            .select()
            .map_err(Error::window)?;
    }
    let app = App::new()?;
    app.window().show().map_err(Error::window)?;
    slint::run_event_loop().map_err(Error::event_loop)
}

struct Controller {
    window: Weak<MainWindow>,
    session: RefCell<Session>,
    painter: Painter,
    news: Arc<Mailbox<News>>,
}

fn announce(window: &Weak<MainWindow>) {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "without an event loop the program is ending, and nobody waits for the news"
    )]
    let _ = window.upgrade_in_event_loop(|window| window.invoke_news_arrived());
}

fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let handler = Rc::clone(controller);
    window.on_news_arrived(move || handler.read_news());
    let handler = Rc::clone(controller);
    window.on_area_changed(move || handler.measure());
    let handler = Rc::clone(controller);
    window.on_signature_entered(move |text| handler.enter(&text));
    let handler = Rc::clone(controller);
    window.on_model_chosen(move |index| {
        let model = usize::try_from(index)
            .ok()
            .and_then(|index| MODELS.get(index));
        if let Some(&(model, _)) = model {
            handler.change(|session| session.choose_model(model));
        }
    });
    let handler = Rc::clone(controller);
    window.on_command(move |command| handler.change(|session| session.command(command)));
    let handler = Rc::clone(controller);
    window.on_grabbed(move |grip, x, y| handler.change(|session| session.grab(grip, point(x, y))));
    let handler = Rc::clone(controller);
    window.on_dragged(move |x, y| handler.change(|session| session.drag(point(x, y))));
    let handler = Rc::clone(controller);
    window.on_released(move || handler.change(Session::release));
    let handler = Rc::clone(controller);
    window.on_scrolled(move |x, y, distance| {
        handler.change(|session| session.scroll(point(x, y), f64::from(distance)));
    });
}

fn point(x: f32, y: f32) -> DVec2 {
    DVec2::new(f64::from(x), f64::from(y))
}

impl Controller {
    fn change(&self, change: impl FnOnce(&mut Session)) {
        let mut session = self.session.borrow_mut();
        change(&mut session);
        if let Some(request) = session.take_request() {
            self.painter.give(|work| work.request = Some(request));
        }
        if let Some(window) = self.window.upgrade() {
            describe(&session, &window);
        }
    }

    fn measure(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let area = Area {
            size: point(window.get_area_width(), window.get_area_height()),
            width: u32::try_from(window.get_pixel_width()).unwrap_or(0),
            height: u32::try_from(window.get_pixel_height()).unwrap_or(0),
        };
        self.change(|session| session.resize(area));
    }

    fn enter(&self, text: &str) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let number = self.session.borrow_mut().next_number();
        match text.trim().parse::<Signature>() {
            Ok(signature) => {
                self.painter
                    .give(|work| work.signature = Some((number, signature)));
            }
            Err(error) => refuse(&window, text, &error),
        }
    }

    fn read_news(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let News { built, frame } = self.news.take();
        if let Some((number, built)) = built {
            self.receive(&window, number, built);
        }
        match frame {
            Some(Ok(frame)) => {
                self.change(|session| {
                    if session.show(frame.shown) {
                        window.set_canvas(Image::from_rgb8(frame.pixels));
                    }
                });
            }
            Some(Err(problem)) => self.change(|session| session.report(problem)),
            None => {}
        }
    }

    fn receive(
        &self,
        window: &MainWindow,
        number: u64,
        built: core::result::Result<Symmetry, String>,
    ) {
        if !self.session.borrow().awaits(number) {
            return;
        }
        match built {
            Ok(symmetry) => {
                window.set_signature_error(SharedString::new());
                self.change(|session| session.apply(number, symmetry));
            }
            Err(problem) => window.set_signature_error(problem.into()),
        }
    }
}

fn refuse(window: &MainWindow, text: &str, error: &escher_signature::Error) {
    let typed = text.trim();
    let before = text.len() - text.trim_start().len();
    let [start, end] = [error.span().start, error.span().end].map(|index| before + index);
    let reason = reason(error, "cannot parse orbifold signature: ");
    let message = if error.span() == (0..typed.len()) {
        let mut letters = reason.chars();
        let first = letters.next().map(|letter| letter.to_ascii_uppercase());
        format!("{}{}.", first.unwrap_or_default(), letters.as_str())
    } else {
        let position = text
            .char_indices()
            .take_while(|&(index, _)| index <= start)
            .count();
        format!("At character {position}: {reason}.")
    };
    window.set_signature_error(message.into());
    let [start, end] = [start, end].map(|index| i32::try_from(index).unwrap_or(i32::MAX));
    window.invoke_mark_signature(start, end);
}

fn describe(session: &Session, window: &MainWindow) {
    let geometry = session
        .symmetry()
        .map(|symmetry| symmetry.domain.geometry());
    window.set_hyperbolic(geometry == Some(Geometry::Hyperbolic));
    if let Some(symmetry) = session.symmetry() {
        let surface = match symmetry.domain.geometry() {
            Geometry::Hyperbolic => "hyperbolic plane",
            Geometry::Euclidean => "plane",
            Geometry::Spherical => "sphere",
        };
        let colours = match symmetry.colours {
            1 => "1 colour".to_owned(),
            colours => format!("{colours} colours"),
        };
        window.set_summary(format!("{}, {surface}, {colours}", symmetry.signature).into());
    }
    window.set_zoom(format!("Zoom {:.0}%", 100.0 * session.view().zoom()).into());
    window.set_away_from_home(session.view() != View::HOME);
    let message = session.message();
    let offers_home = message == Message::PanLimit;
    let message = match message {
        Message::None => SharedString::new(),
        Message::PanLimit => "The view cannot move further.".into(),
        Message::Problem(problem) => problem.into(),
    };
    window.set_message(message);
    window.set_message_offers_home(offers_home);
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use glam::DVec2;
    use i_slint_backend_testing::init_no_event_loop;
    use slint::platform::{Key, WindowEvent};
    use slint::{ComponentHandle as _, SharedString};

    use super::assemble;
    use crate::symmetry::Symmetry;

    #[test]
    fn result_of_an_older_signature_changes_nothing() {
        init_no_event_loop();
        let (window, controller) = assemble().expect("the window opens");
        let number = controller.session.borrow_mut().next_number();
        controller.enter("*6x2");
        let refused = window.get_signature_error();
        assert!(!refused.is_empty());
        let built = || Symmetry::build("*442".parse().expect("the signature is valid"));
        controller.receive(&window, number, built());
        assert_eq!(window.get_signature_error(), refused);
        assert!(controller.session.borrow().symmetry().is_none());
        let number = controller.session.borrow_mut().next_number();
        controller.receive(&window, number, built());
        assert_eq!(window.get_signature_error(), "");
        assert_eq!(window.get_summary(), "*442, plane, 2 colours");
    }

    #[test]
    fn keys_move_and_turn_the_view_in_the_direction_that_they_show() {
        init_no_event_loop();
        let (window, controller) = assemble().expect("the window opens");
        window.show().expect("the window is shown");
        window.invoke_area_changed();
        let start = Instant::now();
        while window.get_canvas().size().width == 0 {
            assert!(start.elapsed() < Duration::from_secs(30), "no picture");
            std::thread::sleep(Duration::from_millis(1));
            window.invoke_news_arrived();
        }
        let press = |text: SharedString| {
            window
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text });
        };
        for (key, direction, turn) in [
            (Key::LeftArrow.into(), DVec2::NEG_X, 0.0),
            (Key::RightArrow.into(), DVec2::X, 0.0),
            (Key::UpArrow.into(), DVec2::Y, 0.0),
            (Key::DownArrow.into(), DVec2::NEG_Y, 0.0),
            (SharedString::from("["), DVec2::ZERO, 1.0),
            (SharedString::from("]"), DVec2::ZERO, -1.0),
        ] {
            press(key);
            let view = controller.session.borrow().view();
            let moved = view.centre().truncate().normalize_or_zero();
            assert!(moved.distance(direction) < 1.0e-6, "{direction}: {moved}");
            let turned = view.turn().to_degrees();
            assert!((turned - 5.0 * turn).abs() < 1.0e-6, "{turn}: {turned}");
            press(Key::Home.into());
        }
    }
}
