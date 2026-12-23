use core::cell::RefCell;
use core::fmt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use escher_render::{Colour, HyperbolicModel, PicturePlacement, View};
use escher_scene::parse_colour;
use escher_signature::{Geometry, Signature};
use glam::DVec2;
use slint::{BackendSelector, ComponentHandle as _, Image, ModelRc, SharedString, VecModel, Weak};

use crate::error::{Error, Result};
use crate::files::{Chosen, Files, Loaded, Opened, typed_path};
use crate::news::{News, NewsSender};
use crate::painter::Painter;
use crate::panel::{Panel, source_size};
use crate::session::{Area, DragPath, Message, Session};
use crate::slots::Picture;
use crate::symmetry::{Symmetry, explained, reason};
use crate::ui::{MainWindow, Wheel};

const FIRST_SIGNATURE: &str = "*642";
const NOTHING_CHOSEN: &str = "No picture was chosen. If no dialog appeared, type the path of the picture above and press Enter.";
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
/// until the event loop runs. Another thread reads the pictures that the artist
/// opens, and one more shows the file dialogs. Each thread ends after the value
/// is dropped and its present work is done.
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
    /// draw the tiling and open the pictures.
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
    let weak = window.as_weak();
    let sender = NewsSender::new(move || announce(&weak));
    let painter = Painter::start(sender.clone())?;
    let files = Files::start(&sender)?;
    let controller = Rc::new(Controller {
        window: window.as_weak(),
        session: RefCell::new(Session::new()),
        painter,
        files,
        sender,
        panel: Panel::new(&window),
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
    files: Files,
    sender: NewsSender,
    panel: Panel,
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
    window.on_dragged(move |x, y, straight| {
        let path = if straight {
            DragPath::OneAxis
        } else {
            DragPath::Free
        };
        handler.change(|session| session.drag(point(x, y), path));
    });
    let handler = Rc::clone(controller);
    window.on_released(move |grip| handler.change(|session| session.release(grip)));
    let handler = Rc::clone(controller);
    window.on_scrolled(move |wheel, x, y, distance| {
        let distance = f64::from(distance);
        handler.change(|session| match wheel {
            Wheel::Zoom => session.scroll(point(x, y), distance),
            Wheel::ScalePicture => session.scale_picture(distance),
            Wheel::TurnPicture => session.turn_picture(distance),
        });
    });
    let handler = Rc::clone(controller);
    window.on_over_picture(move |x, y| handler.session.borrow().is_over_picture(point(x, y)));
    connect_panel(window, controller);
}

fn connect_panel(window: &MainWindow, controller: &Rc<Controller>) {
    let handler = Rc::clone(controller);
    window.on_slot_chosen(move |index| {
        if let Ok(index) = usize::try_from(index) {
            handler.change(|session| session.select(index));
        }
    });
    let handler = Rc::clone(controller);
    window.on_open_picture(move || handler.choose_picture());
    let handler = Rc::clone(controller);
    window.on_path_entered(move |text| handler.open_path(&text));
    let handler = Rc::clone(controller);
    window.on_remove_picture(move || handler.change(Session::remove_picture));
    let handler = Rc::clone(controller);
    window.on_colour_chosen(move |colour| {
        handler.change(|session| {
            session.paint(Colour::from_srgb8(
                colour.red(),
                colour.green(),
                colour.blue(),
            ));
        });
    });
    let handler = Rc::clone(controller);
    window.on_colour_entered(move |text| {
        let colour = parse_colour(text.trim());
        handler.panel.forget_colour();
        handler.change(|session| {
            if let Ok(colour) = colour {
                session.paint(colour);
            }
        });
    });
    let handler = Rc::clone(controller);
    window.on_source_grabbed(move |x, y| {
        if let Some(window) = handler.window.upgrade() {
            handler.change(|session| session.grab_source(source_size(&window), point(x, y)));
        }
    });
    let handler = Rc::clone(controller);
    window.on_source_dragged(move |x, y| {
        if let Some(window) = handler.window.upgrade() {
            handler.change(|session| session.drag_source(source_size(&window), point(x, y)));
        }
    });
    let handler = Rc::clone(controller);
    window.on_source_released(move || handler.change(Session::release_source));
    let handler = Rc::clone(controller);
    window.on_placement_entered(move |field, text| {
        handler.panel.forget_placement();
        handler.change(|session| session.enter_placement(field, &text));
    });
    let handler = Rc::clone(controller);
    window.on_reset_placement(move || {
        handler.change(|session| session.place_selected(Some(PicturePlacement::default())));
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
            self.panel.show(&session, &window);
        }
    }

    fn selected_place(&self) -> Option<usize> {
        let session = self.session.borrow();
        let selected = session.selected();
        session.slots().has_place(selected).then_some(selected)
    }

    fn choose_picture(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if !window.get_dialog_open()
            && let Some(slot) = self.selected_place()
        {
            window.set_dialog_open(true);
            window.set_picture_note(SharedString::new());
            self.files.choose(slot);
        }
    }

    fn open_path(&self, text: &str) {
        if let Some((path, slot)) = typed_path(text).zip(self.selected_place()) {
            self.open(slot, path);
        }
    }

    fn open(&self, slot: usize, path: PathBuf) {
        if let Some(window) = self.window.upgrade() {
            window.set_picture_note(SharedString::new());
        }
        self.change(|session| {
            if let Some(opening) = session.open_picture(slot) {
                self.files.open(slot, opening, path);
            }
        });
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
        let News {
            built,
            frame,
            trace,
            pictures,
            chosen,
        } = self.sender.take();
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
        if let Some(trace) = trace {
            self.change(|session| session.receive_trace(trace));
        }
        for Opened {
            slot,
            number,
            picture,
        } in pictures
        {
            let picture = picture.map(
                |Loaded {
                     name,
                     image,
                     preview,
                 }| Picture {
                    name,
                    image,
                    preview: Image::from_rgba8(preview),
                },
            );
            self.change(|session| session.receive_picture(slot, number, picture));
        }
        if let Some(Chosen { slot, path }) = chosen {
            window.set_dialog_open(false);
            match path {
                Some(path) => self.open(slot, path),
                None => window.set_picture_note(NOTHING_CHOSEN.into()),
            }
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
        let colours = match symmetry.colours.len() {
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
