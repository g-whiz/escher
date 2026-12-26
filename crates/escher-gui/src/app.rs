mod export;
mod look;
mod project;
mod shape;
mod symmetry;
mod tiles;

use core::cell::{Cell, RefCell};
use core::fmt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use escher_render::{HyperbolicModel, PicturePlacement, View};
use escher_scene::parse_colour;
use escher_signature::{Geometry, Signature};
use glam::DVec2;
use slint::{BackendSelector, ComponentHandle as _, Image, ModelRc, SharedString, VecModel, Weak};

use crate::error::{Error, Result};
use crate::files::{Chosen, Files, Opened, Question, typed_path};
use crate::news::{News, NewsSender};
use crate::painter::Painter;
use crate::panel::{Panel, picked_colour, shown_text, source_size};
use crate::project::Missing;
use crate::recovery::recovery_folder;
use crate::search::Searcher;
use crate::session::{Action, Area, DragPath, Message, NextTiles, Session};
use crate::slots::Picture;
use crate::symmetry::{Symmetry, counted, explained, reason, sentence};
use crate::threads::closing_deadline;
use crate::tiles::{Arrangement, Tiles, summary};
use crate::ui::{Command, FieldText, MainWindow, StepState, Wheel};
use export::ExportPanel;
use look::LookPanel;
use project::ProjectPanel;
use shape::ShapePanel;
use symmetry::SymmetryPanel;
use tiles::TilesPanel;

const FIRST_SIGNATURE: &str = "*642";
const NOTHING_CHOSEN: &str = "No picture was chosen. If no dialog appeared, type the path of the picture above and press Enter.";
const OTHER_PROJECT: &str =
    "The picture was not opened, because another project was opened after the dialog.";
const NO_COLOURING: &str =
    "Escher did not find the colouring of the project and shows the default one.";
const NO_ARRANGEMENT: &str =
    "Escher did not find the arrangement of the project and shows the default one.";
const NO_KEPT_ARRANGEMENT: &str =
    "Escher did not find the arrangement that the project keeps for its pictures.";
const BACKEND_VARIABLE: &str = "SLINT_BACKEND";
const DESKTOP_FILE: &str = "escher-gui";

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
/// opens, one shows the file dialogs, one searches the colourings of the tiles
/// and how the pictures lie on the polygons of a tiling, one writes the
/// tiling or the masks of its pictures to files when the artist exports them,
/// and one keeps a recovery copy of unsaved work.
/// Each thread ends after the
/// value is dropped and its present work is done, and a running export is
/// cancelled. [`close`](Self::close) also gives that export a moment to end.
///
/// The type is neither `Send` nor `Sync`, because a window belongs to the
/// thread that made it.
///
/// # Examples
///
/// ```no_run
/// use slint::ComponentHandle as _;
///
/// let app = escher_gui::App::new(escher_gui::recovery_folder())?;
/// app.window().run()?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct App {
    window: MainWindow,
    controller: Rc<Controller>,
}

impl fmt::Debug for App {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("App").finish_non_exhaustive()
    }
}

impl App {
    /// Creates the window, without showing it, and starts the threads that
    /// draw the tiling, open the pictures, search the colourings and the
    /// arrangements, export the tiling, open and save the projects, and keep
    /// the recovery copies.
    ///
    /// The window asks the artist before it closes with unsaved work, and it
    /// stays open until a running save has ended or the artist chooses to
    /// close without it.
    ///
    /// About a minute after a change, it writes a copy of the unsaved work to
    /// `recovery_folder`, which it creates when it is missing, and it asks at
    /// the start about the copies that a crash left there. Pass the result of
    /// [`recovery_folder`] to share the folder with the program. With `None`,
    /// the window keeps no copy and tells the artist so.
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
    pub fn new(recovery_folder: Option<PathBuf>) -> Result<Self> {
        let (window, controller) = assemble(recovery_folder)?;
        Ok(Self { window, controller })
    }

    /// Cancels a running export. A running save of a project is not cancelled,
    /// and this waits until the file is complete, unless the artist chose to
    /// close without it. After that, this waits about a second at most in
    /// total, until the cancelled export and the given up save have removed
    /// their temporary files and the recovery copy of the work is written or
    /// removed.
    ///
    /// Call it after the event loop ends. The threads end without it as well,
    /// but a process that ends first can leave the temporary file or lose the
    /// save.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use slint::ComponentHandle as _;
    ///
    /// let app = escher_gui::App::new(escher_gui::recovery_folder())?;
    /// app.window().run()?;
    /// app.close();
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn close(self) {
        let Controller {
            export_panel,
            project_panel,
            ..
        } = &*self.controller;
        export_panel.end();
        project_panel.end_projects();
        let deadline = closing_deadline();
        project_panel.wait_for_projects(deadline);
        self.controller.read_news();
        project_panel.close_recovery(deadline);
        export_panel.wait_until(deadline);
    }

    /// Returns the window, to show it or to run the event loop with it.
    #[must_use]
    pub fn window(&self) -> &MainWindow {
        &self.window
    }
}

fn assemble(recovery_folder: Option<PathBuf>) -> Result<(MainWindow, Rc<Controller>)> {
    let window = MainWindow::new().map_err(Error::window)?;
    let weak = window.as_weak();
    let sender = NewsSender::new(move || announce(&weak));
    let painter = Painter::start(sender.clone())?;
    let files = Files::start(&sender)?;
    let export_panel = ExportPanel::start(sender.clone())?;
    let project_panel = ProjectPanel::start(recovery_folder, sender.clone())?;
    let searcher = Searcher::start(sender.clone())?;
    let controller = Rc::new(Controller {
        window: window.as_weak(),
        session: RefCell::new(Session::new()),
        painter,
        files,
        export_panel,
        project_panel,
        look_panel: LookPanel::default(),
        shape_panel: ShapePanel::new(&window),
        symmetry_panel: SymmetryPanel::new(&window),
        tiles_panel: TilesPanel::new(&window),
        searcher,
        sender,
        panel: Panel::new(&window),
        typed_opening: Cell::default(),
    });
    let labels: Vec<SharedString> = MODELS.iter().map(|&(_, label)| label.into()).collect();
    window.set_models(ModelRc::new(VecModel::from(labels)));
    connect(&window, &controller);
    controller.measure();
    window.set_signature(shown_text(FIRST_SIGNATURE));
    controller.enter(FIRST_SIGNATURE);
    Ok((window, controller))
}

/// Opens the window, runs the program until the artist closes it, and returns
/// the exit status of the process.
///
/// Writes a line to standard error when the window cannot open or its event
/// loop fails. On Windows, a build without debug assertions has no console, so
/// it also shows the reason in a message box of the system. The window is drawn
/// on the CPU, unless the environment variable `SLINT_BACKEND` names another
/// renderer of Slint, such as `winit-femtovg-wgpu`.
pub fn run() -> ExitCode {
    match open() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let text = explained(&error);
            #[expect(
                clippy::print_stderr,
                reason = "the program has no window in which it could show why the window failed"
            )]
            {
                eprintln!("error: {text}");
            }
            #[cfg(all(windows, not(debug_assertions)))]
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Escher")
                .set_description(sentence(&text))
                .show();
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
    let app = App::new(recovery_folder())?;
    slint::set_xdg_app_id(DESKTOP_FILE).map_err(Error::window)?;
    app.window().show().map_err(Error::window)?;
    let ended = slint::run_event_loop().map_err(Error::event_loop);
    app.close();
    ended
}

struct Controller {
    window: Weak<MainWindow>,
    session: RefCell<Session>,
    painter: Painter,
    files: Files,
    export_panel: ExportPanel,
    project_panel: ProjectPanel,
    look_panel: LookPanel,
    shape_panel: ShapePanel,
    symmetry_panel: SymmetryPanel,
    tiles_panel: TilesPanel,
    searcher: Searcher,
    sender: NewsSender,
    panel: Panel,
    typed_opening: Cell<Option<u64>>,
}

fn index(place: Option<usize>) -> i32 {
    place
        .and_then(|place| i32::try_from(place).ok())
        .unwrap_or(-1)
}

fn with_window(
    controller: &Rc<Controller>,
    act: fn(&Controller, &MainWindow),
) -> impl Fn() + 'static {
    let handler = Rc::clone(controller);
    move || {
        if let Some(window) = handler.window.upgrade() {
            act(&handler, &window);
        }
    }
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
            handler.act(Action::Single, |session| session.choose_model(model));
        }
    });
    let handler = Rc::clone(controller);
    window.on_command(move |command| {
        handler.act(action_of(command), |session| session.command(command));
    });
    let handler = Rc::clone(controller);
    window.on_grabbed(move |grip, x, y| {
        handler.act(Action::Drag, |session| session.grab(grip, point(x, y)));
    });
    let handler = Rc::clone(controller);
    window.on_dragged(move |x, y, straight| {
        let path = if straight {
            DragPath::OneAxis
        } else {
            DragPath::Free
        };
        handler.drag(|session| session.drag(point(x, y), path));
    });
    let handler = Rc::clone(controller);
    window.on_released(move |grip| handler.act(Action::Drag, |session| session.release(grip)));
    let handler = Rc::clone(controller);
    window.on_scrolled(move |wheel, x, y, distance| {
        let distance = f64::from(distance);
        let action = match wheel {
            Wheel::Zoom => Action::Single,
            Wheel::ScalePicture => Action::ScalePicture,
            Wheel::TurnPicture => Action::TurnPicture,
        };
        handler.act(action, |session| match wheel {
            Wheel::Zoom => session.scroll(point(x, y), distance),
            Wheel::ScalePicture => session.scale_picture(distance),
            Wheel::TurnPicture => session.turn_picture(distance),
        });
    });
    let handler = Rc::clone(controller);
    window.on_over_picture(move |x, y| handler.session.borrow().is_over_picture(point(x, y)));
    connect_panel(window, controller);
    connect_steps(window, controller);
    export::connect(window, controller);
    look::connect(window, controller);
    project::connect(window, controller);
    shape::connect(window, controller);
    symmetry::connect(window, controller);
    tiles::connect(window, controller);
}

fn connect_panel(window: &MainWindow, controller: &Rc<Controller>) {
    let handler = Rc::clone(controller);
    window.on_slot_chosen(move |index| {
        if let Ok(index) = usize::try_from(index) {
            handler.act(Action::Single, |session| session.select(index));
        }
    });
    let handler = Rc::clone(controller);
    window.on_open_picture(move || handler.choose_picture());
    let handler = Rc::clone(controller);
    window.on_path_entered(move |text| handler.open_path(&text));
    let handler = Rc::clone(controller);
    window.on_remove_picture(move || handler.act(Action::Single, Session::remove_picture));
    let handler = Rc::clone(controller);
    window.on_colour_chosen(move |colour, slides| {
        handler.act(choice(slides), |session| {
            session.paint(picked_colour(colour));
        });
    });
    let handler = Rc::clone(controller);
    window.on_colour_entered(move |text| {
        let colour = parse_colour(text.trim());
        handler.panel.forget_colour();
        handler.act(Action::Single, |session| {
            if let Ok(colour) = colour {
                session.paint(colour);
            }
        });
    });
    let handler = Rc::clone(controller);
    window.on_source_grabbed(move |x, y| {
        if let Some(window) = handler.window.upgrade() {
            handler.act(Action::Drag, |session| {
                session.grab_source(source_size(&window), point(x, y));
            });
        }
    });
    let handler = Rc::clone(controller);
    window.on_source_dragged(move |x, y| {
        if let Some(window) = handler.window.upgrade() {
            handler.drag(|session| session.drag_source(source_size(&window), point(x, y)));
        }
    });
    let handler = Rc::clone(controller);
    window.on_source_released(move || handler.act(Action::Drag, Session::release_source));
    let handler = Rc::clone(controller);
    window.on_placement_entered(move |field, text| {
        handler.panel.forget_placement();
        handler.act(Action::Single, |session| {
            session.enter_placement(field, &text);
        });
    });
    let handler = Rc::clone(controller);
    window.on_reset_placement(move || {
        handler.act(Action::Single, |session| {
            session.place_selected(Some(PicturePlacement::default()));
        });
    });
}

fn connect_steps(window: &MainWindow, controller: &Rc<Controller>) {
    let state = window.global::<StepState<'_>>();
    let handler = Rc::clone(controller);
    state.on_undo(move || handler.go_to_step(Session::undo));
    let handler = Rc::clone(controller);
    state.on_redo(move || handler.go_to_step(Session::redo));
    let handler = Rc::clone(controller);
    state.on_slider_released(move || {
        if handler.session.borrow().is_sliding() {
            handler.act(Action::Single, |_| {});
        }
    });
}

fn action_of(command: Command) -> Action {
    match command {
        Command::GoLeft | Command::GoRight | Command::GoUp | Command::GoDown => Action::ArrowKeys,
        Command::Cancel => Action::Drag,
        Command::Home
        | Command::ZoomIn
        | Command::ZoomOut
        | Command::TurnLeft
        | Command::TurnRight => Action::Single,
    }
}

fn choice(slides: bool) -> Action {
    if slides {
        Action::Slide
    } else {
        Action::Single
    }
}

fn point(x: f32, y: f32) -> DVec2 {
    DVec2::new(f64::from(x), f64::from(y))
}

impl Controller {
    fn act(&self, action: Action, change: impl FnOnce(&mut Session)) {
        self.change(|session| session.act(action, change));
    }

    fn drag(&self, change: impl FnOnce(&mut Session)) {
        if self.session.borrow().is_dragging() {
            self.act(Action::Drag, change);
        }
    }

    fn go_to_step(&self, go: fn(&mut Session) -> bool) {
        if !go(&mut self.session.borrow_mut()) {
            return;
        }
        if let Some(window) = self.window.upgrade() {
            self.forget_texts(&window);
        }
        self.change(|_| {});
    }

    fn forget_texts(&self, window: &MainWindow) {
        self.panel.forget();
        self.look_panel.forget();
        self.shape_panel.forget();
        if !self.session.borrow().awaits_symmetry() {
            window.set_signature(shown_text(self.present_signature()));
        }
        window.set_signature_error(SharedString::new());
        window.set_picture_note(SharedString::new());
    }

    fn change(&self, change: impl FnOnce(&mut Session)) {
        change(&mut self.session.borrow_mut());
        self.follow_changes();
        let mut session = self.session.borrow_mut();
        let window = self.window.upgrade();
        if let Some(window) = &window {
            session.watch_tiles_panel(window.get_tiles_shown());
        }
        if let Some(request) = session.take_request() {
            self.painter.give(|work| work.request = Some(request));
        }
        if let Some(search) = session.take_search() {
            self.searcher.search(search);
        }
        if let Some(window) = window {
            describe(&session, &window);
            self.panel.show(&session, &window);
            self.export_panel.show(&session, &window);
            self.look_panel.show(&session, &window);
            self.project_panel.show(&session, &window);
            self.shape_panel.show(&session, &window);
            self.symmetry_panel.show(&session, &window);
            if let Some(order) = self.tiles_panel.show(&session, &window) {
                self.painter.give(|work| work.previews = Some(order));
            }
            let typed = self.typed_opening.get();
            if typed.is_some_and(|opening| !session.waits_for(opening)) {
                self.typed_opening.set(None);
                window.set_picture_path(FieldText {
                    applied: SharedString::new(),
                    ..window.get_picture_path()
                });
            }
        }
    }

    fn present_signature(&self) -> SharedString {
        let session = self.session.borrow();
        let symmetry = session.symmetry();
        symmetry.map_or_else(SharedString::new, |symmetry| {
            symmetry.signature.to_string().into()
        })
    }

    fn keep_typed_signature(&self, window: &MainWindow) {
        window.set_signature(FieldText {
            applied: self.present_signature(),
            ..window.get_signature()
        });
    }

    fn selected_place(&self) -> Option<usize> {
        let session = self.session.borrow();
        let selected = session.selected();
        session.slots().can_open(selected).then_some(selected)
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
            let document = self.session.borrow().document_number();
            self.files.ask(Question::Picture { slot, document });
        }
    }

    fn open_path(&self, text: &str) {
        if let Some((path, slot)) = typed_path(text).zip(self.selected_place()) {
            let opening = self.open(slot, path);
            self.typed_opening.set(opening);
            if let Some(window) = self.window.upgrade() {
                window.set_picture_path(shown_text(text));
            }
        }
    }

    fn open(&self, slot: usize, path: PathBuf) -> Option<u64> {
        if let Some(window) = self.window.upgrade() {
            window.set_picture_note(SharedString::new());
        }
        let mut opening = None;
        self.act(Action::Single, |session| {
            opening = session.open_picture(slot);
        });
        if let Some(opening) = opening {
            self.files.open(slot, opening, path);
        }
        opening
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
        let canvas = [
            window.get_canvas_pixel_width(),
            window.get_canvas_pixel_height(),
        ];
        let [width, height] = canvas.map(|side| u32::try_from(side).unwrap_or(0));
        self.measure_thumbnails(&window);
        self.change(|session| {
            session.measure_canvas(width, height);
            session.resize(area);
        });
    }

    fn enter(&self, text: &str) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        match text.trim().parse::<Signature>() {
            Ok(signature) => {
                window.set_signature(shown_text(text));
                self.ask(NextTiles::Same, signature);
            }
            Err(error) => {
                self.act(Action::Single, Session::forget_symmetry);
                self.keep_typed_signature(&window);
                refuse(&window, text, &error);
            }
        }
    }

    fn ask(&self, tiles: NextTiles, signature: Signature) {
        self.act(Action::Single, |session| {
            let number = session.ask_symmetry(tiles);
            self.painter
                .give(|work| work.signature = Some((number, signature)));
        });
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
            finding,
            thumbnails,
            previews,
            chosen,
            progress,
            exported,
            saved,
            opened,
            recovery,
        } = self.sender.take();
        if let Some((number, built)) = built {
            self.receive(&window, number, built);
        }
        if let Some(finding) = finding {
            self.change(|session| session.receive_finding(finding));
        }
        match frame {
            Some(Ok(frame)) => {
                self.change(|session| {
                    if session.show(frame.shown) {
                        window.set_canvas(Image::from_rgb8(frame.pixels));
                    }
                });
            }
            Some(Err(failure)) => self.change(|session| session.report(failure)),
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
            let picture = picture.map(Picture::from);
            if picture.is_ok() && self.session.borrow().waits_for(number) {
                self.typed_opening
                    .set(self.typed_opening.get().filter(|&typed| typed != number));
            }
            self.change(|session| session.receive_picture(slot, number, picture));
        }
        for thumbnail in thumbnails {
            self.symmetry_panel.receive(thumbnail);
        }
        for preview in previews {
            self.tiles_panel.receive(preview, &window);
        }
        if let Some(chosen) = chosen {
            window.set_dialog_open(false);
            match chosen {
                Chosen::Picture { path: None, .. } => {
                    window.set_picture_note(NOTHING_CHOSEN.into());
                }
                Chosen::Picture {
                    slot,
                    document,
                    path: Some(path),
                } => {
                    if document == self.session.borrow().document_number() {
                        self.open(slot, path);
                    } else {
                        window.set_picture_note(OTHER_PROJECT.into());
                    }
                }
                Chosen::Target(target) => self.export_panel.receive_target(&window, target),
                Chosen::MaskTarget(path) => self.export_panel.receive_mask_target(&window, path),
                Chosen::Project(path) => self.receive_project_path(path),
                Chosen::ProjectTarget(target) => self.receive_project_target(target),
            }
        }
        self.export_panel.receive(&window, progress, exported);
        if let Some(saved) = saved {
            self.receive_saved(saved);
        }
        if let Some(opened) = opened {
            self.receive_opened(opened);
        }
        self.receive_recovery(recovery);
    }

    fn receive(
        &self,
        window: &MainWindow,
        number: u64,
        built: core::result::Result<Symmetry, String>,
    ) {
        if !self.session.borrow_mut().accept_answer(number) {
            return;
        }
        match built {
            Ok(symmetry) => {
                window.set_signature_error(SharedString::new());
                self.shape_panel.forget();
                self.change(|session| session.receive_symmetry(symmetry));
                let field = window.get_signature();
                if field.text == field.applied {
                    window.set_signature(shown_text(self.present_signature()));
                }
            }
            Err(problem) => {
                window.set_signature_error(problem.into());
                self.keep_typed_signature(window);
                self.change(|_| {});
            }
        }
    }
}

fn refuse(window: &MainWindow, text: &str, error: &escher_signature::Error) {
    let typed = text.trim();
    let before = text.len() - text.trim_start().len();
    let [start, end] = [error.span().start, error.span().end].map(|index| before + index);
    let reason = reason(error, "cannot parse orbifold signature: ");
    let message = if error.span() == (0..typed.len()) {
        sentence(&reason)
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
    let state = window.global::<StepState<'_>>();
    state.set_can_undo(session.can_undo());
    state.set_can_redo(session.can_redo());
    let geometry = session
        .symmetry()
        .map(|symmetry| symmetry.domain.geometry());
    window.set_hyperbolic(geometry == Some(Geometry::Hyperbolic));
    let model = MODELS
        .iter()
        .position(|&(model, _)| model == session.model());
    window.set_model(index(model));
    if let Some(symmetry) = session.symmetry() {
        let surface = match symmetry.domain.geometry() {
            Geometry::Hyperbolic => "hyperbolic plane",
            Geometry::Euclidean => "plane",
            Geometry::Spherical => "sphere",
        };
        let fills = match session.tiles() {
            Tiles::Basic(chosen) => {
                counted(symmetry.colouring_or(chosen.as_ref()).number(), "colour")
            }
            Tiles::Polygons {
                tiling,
                arrangement: Arrangement::Found { colours, .. },
            } => format!("{}, {}", summary(tiling), counted(colours.len(), "picture")),
            Tiles::Polygons { tiling, .. } if session.shows_plain_polygons() => {
                let colours = counted(tiling.kinds().len(), "colour");
                format!("{}, {colours}", summary(tiling))
            }
            Tiles::Polygons { tiling, .. } => summary(tiling),
        };
        window.set_summary(format!("{}, {surface}, {fills}", symmetry.signature).into());
    }
    window.set_zoom(format!("Zoom {:.0}%", 100.0 * session.view().zoom()).into());
    window.set_away_from_home(session.view() != View::HOME);
    let message = session.message();
    let offers_home = message == Message::PanLimit;
    let message = match message {
        Message::None => SharedString::new(),
        Message::PanLimit => "The view cannot move further.".into(),
        Message::Searching => "Finding the arrangement".into(),
        Message::Problem(problem) => problem.into(),
        Message::Missing(Missing::Colouring) => NO_COLOURING.into(),
        Message::Missing(Missing::Arrangement) => NO_ARRANGEMENT.into(),
        Message::Missing(Missing::KeptArrangement) => NO_KEPT_ARRANGEMENT.into(),
    };
    window.set_message(message);
    window.set_message_offers_home(offers_home);
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use escher_group::SearchBudget;
    use escher_render::{Colour, Fill, PictureMap, RenderOptions, Renderer};
    use glam::DVec2;
    use i_slint_backend_testing::{
        AccessibleRole, ElementHandle, init_no_event_loop, mock_elapsed_time,
    };
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{ComponentHandle as _, LogicalPosition, LogicalSize, Model as _, SharedString};

    use super::{App, Controller, MainWindow, assemble};
    use crate::files::Chosen;
    use crate::panel::shown_text;
    use crate::project::{ProjectFile, Saved};
    use crate::save::{Destination, PathKind, Stamp, Stop};
    use crate::search::Finding;
    use crate::session::{Action, NextTiles, Shown};
    use crate::slots::Picture;
    use crate::symmetry::Symmetry;
    use crate::threads::{Cancel, PATIENCE};
    use crate::tiles::Arrangement;
    use crate::ui::{
        ExportStage, ExportState, Panel, PanelState, ProjectQuestion, ProjectState, ProjectWork,
        SymmetryState, TilesState,
    };

    fn let_answers_pass() {
        for _ in 0..11 {
            mock_elapsed_time(Duration::from_millis(50));
        }
    }

    #[test]
    fn result_of_an_older_signature_changes_nothing() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        let number = controller
            .session
            .borrow_mut()
            .ask_symmetry(NextTiles::Same);
        controller.enter("*6x2");
        let refused = window.get_signature_error();
        assert!(!refused.is_empty());
        let built = || Symmetry::build("*442".parse().expect("the signature is valid"));
        controller.receive(&window, number, built());
        assert_eq!(window.get_signature_error(), refused);
        assert!(controller.session.borrow().symmetry().is_none());
        let number = controller
            .session
            .borrow_mut()
            .ask_symmetry(NextTiles::Same);
        controller.receive(&window, number, built());
        assert_eq!(window.get_signature_error(), "");
        assert_eq!(window.get_summary(), "*442, plane, 2 colours");
    }

    #[test]
    fn click_on_the_shown_symmetry_drops_the_one_that_is_being_built() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        let built = |text: &str| Symmetry::build(text.parse().expect("the signature is valid"));
        let number = controller
            .session
            .borrow_mut()
            .ask_symmetry(NextTiles::Same);
        controller.receive(&window, number, built("*442"));
        let pending = controller
            .session
            .borrow_mut()
            .ask_symmetry(NextTiles::Same);
        let state = window.global::<SymmetryState<'_>>();
        let plane = state.get_groups().row_data(0).expect("the plane has a tab");
        let mut items = plane.signatures.iter();
        let shown = items.find(|item| item.name == "*442");
        state.invoke_choose(shown.expect("the symmetry has a thumbnail").index);
        controller.receive(&window, pending, built("*632"));
        assert_eq!(window.get_summary(), "*442, plane, 2 colours");
    }

    #[test]
    fn thumbnails_are_drawn_again_only_for_another_size() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        let pixels = window.get_thumbnail_pixels();
        let panel = &controller.symmetry_panel;
        assert_eq!(panel.new_side(pixels), None);
        assert_eq!(panel.new_side(75), Some(75));
        assert_eq!(panel.new_side(75), None);
    }

    #[test]
    fn answer_of_the_save_dialog_names_the_masks_and_agrees_to_no_file() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        let folder = format!("escher-mask-dialog-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).expect("the folder is made");
        let old = folder.join("chosen-A.png");
        std::fs::write(&old, "old").expect("the file is written");
        let state = window.global::<ExportState<'_>>();
        let start = Instant::now();
        let wait = |done: &dyn Fn() -> bool| {
            while !done() {
                assert!(start.elapsed() < PATIENCE, "no answer");
                std::thread::sleep(Duration::from_millis(1));
                window.invoke_news_arrived();
            }
        };
        let export = || {
            state.invoke_start_masks();
            wait(&|| !state.get_busy());
            state.get_stage()
        };
        let choose = |path: Option<PathBuf>| {
            controller.sender.tell(|news| {
                news.chosen = Some(Chosen::MaskTarget(path));
            });
            window.invoke_news_arrived();
        };
        wait(&|| controller.session.borrow().mask_request().is_some());
        state.set_mask_side(shown_text("16"));
        state.set_mask_path(shown_text("kept.png"));
        state.invoke_choose_mask_file();
        assert!(window.get_dialog_open());
        choose(None);
        assert!(!window.get_dialog_open());
        assert_ne!(state.get_note(), "");
        assert_eq!(state.get_mask_path().text, "kept.png");
        choose(Some(folder.join("chosen")));
        let shown = folder.join("chosen.png");
        assert_eq!(state.get_mask_path().text, shown.to_string_lossy().as_ref());
        assert_eq!(export(), ExportStage::Asking);
        assert_eq!(std::fs::read(&old).expect("the file is read"), b"old");
        let typed = folder.join("typed.png");
        state.set_mask_path(shown_text(typed.to_string_lossy().as_ref()));
        state.invoke_path_edited();
        assert_eq!(export(), ExportStage::Saved);
        assert!(folder.join("typed-A.png").is_file());
        assert_eq!(std::fs::read(&old).expect("the file is read"), b"old");
        #[cfg(target_os = "linux")]
        {
            choose(Some(
                folder.join(escher_reference::not_unicode("raw", ".png")),
            ));
            assert_eq!(export(), ExportStage::Saved);
            assert!(
                folder
                    .join(escher_reference::not_unicode("raw", "-A.png"))
                    .is_file()
            );
        }
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
    }

    #[test]
    fn answer_of_the_save_dialog_agrees_to_one_file_and_one_export() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        let folder = format!("escher-dialog-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).expect("the folder is made");
        let paths = ["a.png", "b.png"].map(|name| folder.join(name));
        for path in &paths {
            std::fs::write(path, "old").expect("the file is written");
        }
        let [first, second] = paths;
        let state = window.global::<ExportState<'_>>();
        let start = Instant::now();
        let wait = |done: &dyn Fn() -> bool| {
            while !done() {
                assert!(start.elapsed() < PATIENCE, "no answer");
                std::thread::sleep(Duration::from_millis(1));
                window.invoke_news_arrived();
            }
        };
        let export = || {
            state.invoke_start();
            wait(&|| !state.get_busy());
            state.get_stage()
        };
        let panel = &controller.export_panel;
        let choose = |path: &PathBuf| {
            panel.receive_target(&window, Some(Destination::chosen_in_dialog(path, "png")));
        };
        panel.receive_target(&window, None);
        assert_ne!(state.get_note(), "");
        wait(&|| controller.session.borrow().symmetry().is_some());
        state.set_longer_side(shown_text("20"));
        state.invoke_size_edited();
        choose(&first);
        assert_eq!(state.get_path().text, first.to_string_lossy().as_ref());
        assert_eq!(export(), ExportStage::Saved);
        assert_eq!(export(), ExportStage::Asking);
        choose(&first);
        state.set_path(shown_text(second.to_string_lossy().as_ref()));
        state.invoke_path_edited();
        assert_eq!(export(), ExportStage::Asking);
        assert_eq!(std::fs::read(&second).expect("the file is read"), b"old");
        assert_ne!(std::fs::read(&first).expect("the file is read"), b"old");
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
    }

    #[test]
    fn answers_of_the_dialogs_reach_only_the_project_that_asked() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        let folder = format!("escher-answers-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).expect("the folder is made");
        let (project, picture) = (folder.join("a.escher"), folder.join("b.png"));
        let bytes = Arc::clone(&Picture::grey("b.png").file);
        std::fs::write(&picture, bytes).expect("the file is written");
        let start = Instant::now();
        let wait = |done: &dyn Fn() -> bool| {
            while !done() {
                assert!(start.elapsed() < PATIENCE, "no answer");
                std::thread::sleep(Duration::from_millis(1));
                window.invoke_news_arrived();
            }
        };
        let answer = |chosen| {
            controller.sender.tell(|news| news.chosen = Some(chosen));
            window.invoke_news_arrived();
        };
        let state = window.global::<ProjectState<'_>>();
        let number = || controller.session.borrow().document_number();
        let target = || Chosen::ProjectTarget(Some(Destination::unagreed(project.clone())));
        let rest = || state.get_work() == ProjectWork::None;
        let text = || window.get_slots().row_data(0).map(|row| row.text);
        wait(&|| controller.session.borrow().symmetry().is_some());

        controller.act(Action::Single, |session| session.paint(Colour::BLACK));
        window.invoke_open_picture();
        let late = Chosen::Picture {
            slot: 0,
            document: number(),
            path: Some(picture.clone()),
        };
        state.invoke_start_new();
        wait(&|| state.get_question() == ProjectQuestion::Unsaved);
        state.invoke_save();
        assert_eq!(state.get_question(), ProjectQuestion::Unsaved);
        assert_ne!(state.get_message(), "");
        state.invoke_discard();
        answer(late);
        assert_ne!(window.get_picture_note(), "");
        assert!(!controller.session.borrow().awaits_picture());
        assert_eq!(text().as_deref(), Some("Plain colour"));
        window.invoke_open_picture();
        answer(Chosen::Picture {
            slot: 0,
            document: number(),
            path: Some(picture.clone()),
        });
        wait(&|| text().as_deref() == Some("b.png"));

        state.invoke_start_new();
        wait(&|| state.get_question() == ProjectQuestion::Unsaved);
        state.invoke_save();
        assert!(window.get_dialog_open());
        answer(Chosen::ProjectTarget(None));
        assert_eq!(state.get_question(), ProjectQuestion::Unsaved);
        assert_ne!(state.get_message(), "");
        state.invoke_save();
        state.invoke_start_new();
        wait(&|| state.get_question() == ProjectQuestion::Unsaved);
        state.invoke_discard();
        answer(target());
        assert!(rest() && !project.exists());
        assert_ne!(state.get_message(), "");
        state.invoke_save_as();
        answer(target());
        assert!(!rest());
        wait(&rest);
        assert_eq!(state.get_title(), "a.escher");
        assert!(project.exists());
        state.invoke_save();
        state.invoke_cancel_work();
        assert_eq!(state.get_work(), ProjectWork::Cancelling);
        controller.project_panel.end_projects();
        controller.sender.tell(|news| {
            news.saved = Some(Saved {
                kind: PathKind::File,
                result: Err(Stop::Cancelled),
            });
        });
        window.invoke_news_arrived();
        assert!(rest());
        assert_eq!(
            state.get_message(),
            "Saving cancelled. a.escher was not written."
        );
        state.invoke_open();
        answer(Chosen::Project(None));
        assert_ne!(state.get_message(), "");
        state.invoke_open();
        answer(Chosen::Project(Some(project.clone())));
        let cancel = Cancel::default();
        cancel.cancel();
        controller.receive_opened(crate::project::Opened {
            cancel,
            result: Err("The first opening failed late.".to_owned()),
        });
        assert_eq!(state.get_work(), ProjectWork::Opening);
        assert_eq!(state.get_message(), "");
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
    }

    #[test]
    fn window_closes_without_a_save_that_does_not_end() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        window.show().expect("the window is shown");
        let start = Instant::now();
        while controller.session.borrow().symmetry().is_none() {
            assert!(start.elapsed() < PATIENCE, "no answer");
            std::thread::sleep(Duration::from_millis(1));
            window.invoke_news_arrived();
        }
        let state = window.global::<ProjectState<'_>>();
        let close = || {
            let request = WindowEvent::CloseRequested;
            window.window().dispatch_event(request);
        };
        let shows = |label| {
            ElementHandle::find_by_accessible_label(&window, label)
                .next()
                .is_some()
        };
        controller.project_panel.end_projects();
        window.invoke_show_project();
        state.set_path(shown_text("/tmp/never.escher"));
        state.invoke_save_as();
        close();
        assert_eq!(state.get_question(), ProjectQuestion::None);
        state.invoke_cancel_work();
        close();
        close();
        assert_eq!(state.get_question(), ProjectQuestion::Leave);
        assert_eq!(state.get_work(), ProjectWork::Cancelling);
        assert!(shows("Close without saving"));
        state.invoke_withdraw_question();
        assert!(!shows("Close without saving"));
        close();
        assert!(window.window().is_visible());
        state.invoke_discard();
        assert!(!window.window().is_visible());
        controller.project_panel.end_projects();
    }

    fn ask_to_leave_a_save(window: &MainWindow, controller: &Controller) {
        window.show().expect("the window is shown");
        let start = Instant::now();
        while controller.session.borrow().symmetry().is_none() {
            assert!(start.elapsed() < PATIENCE, "no answer");
            std::thread::sleep(Duration::from_millis(1));
            window.invoke_news_arrived();
        }
        controller.project_panel.end_projects();
        window.invoke_show_project();
        let state = window.global::<ProjectState<'_>>();
        state.set_path(shown_text("/tmp/never.escher"));
        state.invoke_save_as();
        for _ in 0..2 {
            window.window().dispatch_event(WindowEvent::CloseRequested);
        }
        assert_eq!(state.get_question(), ProjectQuestion::Leave);
        assert!(!state.get_buttons_ready());
        let_answers_pass();
        assert!(state.get_buttons_ready());
    }

    #[test]
    fn copy_goes_at_the_closing_when_the_save_that_was_left_has_ended() {
        init_no_event_loop();
        let folder = format!("escher-app-closing-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let (window, controller) = assemble(Some(folder.clone())).expect("the window opens");
        let start = Instant::now();
        let wait = |is_done: &dyn Fn() -> bool| {
            while !is_done() {
                assert!(start.elapsed() < PATIENCE, "no answer");
                std::thread::sleep(Duration::from_millis(1));
                window.invoke_news_arrived();
            }
        };
        wait(&|| controller.session.borrow().symmetry().is_some());
        window.invoke_model_chosen(1);
        let state = window.global::<ProjectState<'_>>();
        state.invoke_copy_due();
        let copy = folder.join("1.escher");
        wait(&|| copy.exists());
        ask_to_leave_a_save(&window, &controller);
        state.invoke_discard();
        assert!(!window.window().is_visible());
        controller.sender.tell(|news| {
            news.saved = Some(Saved {
                kind: PathKind::File,
                result: Ok(ProjectFile {
                    path: "/tmp/never.escher".into(),
                    real: "/tmp/never.escher".into(),
                    stamp: Stamp::of_length(1),
                }),
            });
        });
        let window = window.clone_strong();
        App { window, controller }.close();
        let lock = File::open(folder.join("1.lock")).expect("the lock file exists");
        while lock.try_lock().is_err() {
            assert!(start.elapsed() < PATIENCE, "the lock stays");
            std::thread::sleep(Duration::from_millis(1));
        }
        let is_left = copy.exists();
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
        assert!(!is_left);
    }

    #[test]
    fn answer_meant_for_one_question_does_not_reach_the_next() {
        init_no_event_loop();
        let button = PointerEventButton::Left;
        for changes in [false, true] {
            for uses_key in [false, true] {
                let (window, controller) = assemble(None).expect("the window opens");
                ask_to_leave_a_save(&window, &controller);
                let state = window.global::<ProjectState<'_>>();
                let send = |event| window.window().dispatch_event(event);
                let middle = |label| {
                    let mut found = ElementHandle::find_by_accessible_label(&window, label);
                    let found = found.next().expect("the button exists");
                    let (corner, size) = (found.absolute_position(), found.size());
                    LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0)
                };
                let position = middle("Close without saving");
                if uses_key {
                    for _ in 0..8 {
                        let text = SharedString::from(Key::Backtab);
                        send(WindowEvent::KeyPressed { text: text.clone() });
                        send(WindowEvent::KeyReleased { text });
                        mock_elapsed_time(Duration::from_millis(1));
                    }
                    assert!(window.window().is_visible());
                }
                if changes {
                    controller.sender.tell(|news| {
                        news.saved = Some(Saved {
                            kind: PathKind::File,
                            result: Err(Stop::Exists("/tmp/never.escher".into())),
                        });
                    });
                    window.invoke_news_arrived();
                    assert_eq!(state.get_question(), ProjectQuestion::Replace);
                }
                let text = SharedString::from(Key::Return);
                if uses_key {
                    send(WindowEvent::KeyPressed { text: text.clone() });
                    send(WindowEvent::KeyReleased { text });
                } else {
                    let mut positions = vec![position];
                    if changes {
                        positions.push(middle("Replace"));
                    }
                    for position in positions {
                        send(WindowEvent::PointerPressed { position, button });
                        send(WindowEvent::PointerReleased { position, button });
                    }
                }
                assert_eq!(window.window().is_visible(), changes);
                if changes {
                    assert_eq!(state.get_question(), ProjectQuestion::Replace);
                    let_answers_pass();
                    let position = middle("Replace");
                    send(WindowEvent::PointerPressed { position, button });
                    send(WindowEvent::PointerReleased { position, button });
                    assert_eq!(state.get_question(), ProjectQuestion::None);
                    assert_eq!(state.get_work(), ProjectWork::Saving);
                    controller.project_panel.end_projects();
                }
            }
        }
    }

    #[test]
    fn missing_arrangement_is_explained_until_the_basic_tiles_return() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        let number = controller
            .session
            .borrow_mut()
            .ask_symmetry(NextTiles::Same);
        let built = Symmetry::build("*732".parse().expect("the signature is valid"));
        controller.receive(&window, number, built);
        let picture = Picture::grey("grey.png");
        controller.change(|session| {
            let opening = session.open_picture(0).expect("the slot exists");
            session.receive_picture(0, opening, Ok(picture));
        });
        let text = || window.get_slots().row_data(0).map(|row| row.text);
        assert_eq!(text().as_deref(), Some("grey.png"));
        let export = window.global::<ExportState<'_>>();
        assert!(!export.get_waiting());
        window.global::<TilesState<'_>>().invoke_choose(1);
        assert!(export.get_waiting());
        assert_eq!(text().as_deref(), Some("Finding its place"));
        assert_eq!(window.get_message(), "Finding the arrangement");
        assert_eq!(window.global::<TilesState<'_>>().get_chosen(), 1);
        let tiling = controller.session.borrow().tiles().tiling().cloned();
        let tiling = Arc::unwrap_or_clone(tiling.expect("the heptagons are chosen"));
        let missing = Arrangement::Missing("None was found.".to_owned());
        let missing = Finding::Arrangement(tiling, missing);
        controller.change(|session| session.receive_finding(missing));
        assert!(!export.get_waiting());
        assert_eq!(window.get_message(), "None was found.");
        assert_eq!(window.get_summary(), "*732, hyperbolic plane, {7,3}");
        assert_eq!(text().as_deref(), Some("No place on these polygons"));
        assert_eq!(
            window.get_picture_hint(),
            "These polygons take no pictures. Choose others with the button Tiles."
        );
        assert!(!window.get_slot_can_open());
        window.global::<TilesState<'_>>().invoke_choose(0);
        assert_eq!(window.get_message(), "");
        assert_eq!(window.global::<TilesState<'_>>().get_chosen(), 0);
        assert_eq!(window.get_summary(), "*732, hyperbolic plane, 2 colours");
    }

    #[test]
    fn placement_field_keeps_the_focus_when_a_frame_has_no_outlines_yet() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        window.show().expect("the window is shown");
        let send = |event| window.window().dispatch_event(event);
        send(WindowEvent::Resized {
            size: LogicalSize::new(1240.0, 820.0),
        });
        window.invoke_area_changed();
        let number = controller
            .session
            .borrow_mut()
            .ask_symmetry(NextTiles::Same);
        let built = Symmetry::build("o".parse().expect("the signature is valid"));
        controller.receive(&window, number, built);
        let picture = Picture::grey("grey.png");
        controller.change(|session| {
            let opening = session.open_picture(0).expect("the slot exists");
            session.receive_picture(0, opening, Ok(picture));
        });
        let start = Instant::now();
        while !window.get_source_shown() {
            assert!(start.elapsed() < PATIENCE, "no outline");
            std::thread::sleep(Duration::from_millis(1));
            window.invoke_news_arrived();
        }
        let request = controller.session.borrow().image_request();
        let request = request.expect("the size is accepted");
        let field = ElementHandle::find_by_accessible_label(&window, "Right %")
            .find(|element| element.accessible_role() == Some(AccessibleRole::TextInput));
        let field = field.expect("the field is shown");
        let (corner, size) = (field.absolute_position(), field.size());
        let position =
            LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        send(WindowEvent::PointerPressed { position, button });
        send(WindowEvent::PointerReleased { position, button });
        mock_elapsed_time(Duration::from_millis(1));
        let sevens = || window.get_placement_right().text.matches('7').count();
        send(WindowEvent::KeyPressed { text: "7".into() });
        assert_eq!(sevens(), 1);

        let domain = &request.symmetry.domain;
        let options = RenderOptions::builder(Fill::One(Colour::WHITE)).size(400, 300);
        let options = options.build().expect("the options are valid");
        let renderer = Renderer::with_picture_map(domain, options, &PictureMap::new(domain));
        let frame = Shown {
            number: request.number,
            formed: request.formed,
            place: request.place,
            asked: request.view,
            view: request.view,
            renderer: Arc::new(renderer.expect("the domain has a renderer")),
            size: DVec2::new(400.0, 300.0),
            lost_pictures: false,
        };
        assert!(!frame.renderer.is_picture_map_ready());
        controller.change(|session| {
            session.act(Action::Single, |session| session.set_shape_value(0, 2.0));
            assert!(session.show(frame));
        });
        mock_elapsed_time(Duration::from_millis(1));
        send(WindowEvent::KeyPressed { text: "7".into() });
        assert_eq!(sevens(), 2);
    }

    #[test]
    fn plain_colours_and_pictures_of_several_kinds_are_explained() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        let receive = |text: &str| {
            let number = controller
                .session
                .borrow_mut()
                .ask_symmetry(NextTiles::Same);
            let built = Symmetry::build(text.parse().expect("the signature is valid"));
            controller.receive(&window, number, built);
        };
        receive("*632");
        let state = window.global::<TilesState<'_>>();
        state.invoke_choose(3);
        assert_eq!(window.get_summary(), "*632, plane, hexagons and triangles");
        let picture = Picture::grey("grey.png");
        let tiling = controller.session.borrow().tiles().tiling().cloned();
        let tiling = Arc::unwrap_or_clone(tiling.expect("the polygons are chosen"));
        let found = Arrangement::search(&tiling, SearchBudget::DEFAULT);
        controller.change(|session| {
            let opening = session.open_picture(0).expect("the slot exists");
            session.receive_picture(0, opening, Ok(picture));
            session.receive_finding(Finding::Arrangement(tiling, found));
        });
        assert_eq!(
            window.get_summary(),
            "*632, plane, hexagons and triangles, 3 pictures"
        );
        let text = || window.get_slots().row_data(0).map(|row| row.text);
        assert_eq!(text().as_deref(), Some("grey.png"));
        state.invoke_choose_plain(true);
        assert_eq!(text().as_deref(), Some("No place on plain colours"));
        assert_eq!(
            window.get_picture_hint(),
            "Plain colours are chosen. To use pictures, choose them with the button Tiles."
        );
        receive("*732");
        state.invoke_choose(7);
        assert_eq!(text().as_deref(), Some("No place on plain colours"));
        assert_eq!(
            window.get_picture_hint(),
            "These polygons take no pictures. Choose others with the button Tiles."
        );
    }

    #[test]
    fn export_and_replace_wait_for_the_arrangement() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        window.show().expect("the window is shown");
        let start = Instant::now();
        let wait = |done: &dyn Fn() -> bool| {
            while !done() {
                assert!(start.elapsed() < PATIENCE, "no answer");
                std::thread::sleep(Duration::from_millis(1));
                window.invoke_news_arrived();
            }
        };
        wait(&|| controller.session.borrow().symmetry().is_some());
        let number = controller
            .session
            .borrow_mut()
            .ask_symmetry(NextTiles::Same);
        let built = Symmetry::build("*442".parse().expect("the signature is valid"));
        controller.receive(&window, number, built);
        let file = format!("escher-waiting-{}.png", std::process::id());
        let file = std::env::temp_dir().join(file);
        std::fs::write(&file, "old").expect("the file is written");
        let state = window.global::<ExportState<'_>>();
        window.global::<PanelState<'_>>().set_open(Panel::Export);
        state.set_longer_side(shown_text("20"));
        state.invoke_size_edited();
        state.set_path(shown_text(file.to_string_lossy().as_ref()));
        state.invoke_path_edited();
        let find = |label: &str| ElementHandle::find_by_accessible_label(&window, label).next();
        let enabled = |label: &str| find(label).and_then(|button| button.accessible_enabled());
        let note = "The export can start when the arrangement of the pictures is found.";
        assert_eq!(enabled("Export image"), Some(true));
        assert!(find(note).is_none());
        state.invoke_start();
        wait(&|| !state.get_busy());
        assert_eq!(state.get_stage(), ExportStage::Asking);
        assert_eq!(enabled("Replace"), Some(true));

        window.global::<TilesState<'_>>().invoke_choose(1);
        assert_eq!(enabled("Replace"), Some(false));
        assert!(find(note).is_some());
        state.invoke_replace();
        assert_eq!(state.get_stage(), ExportStage::Asking);
        state.invoke_forget_result();
        assert_eq!(enabled("Export image"), Some(false));
        assert!(find(note).is_some());
        state.invoke_start();
        assert_eq!(state.get_stage(), ExportStage::Idle);

        wait(&|| !controller.session.borrow().awaits_arrangement());
        assert_eq!(enabled("Export image"), Some(true));
        assert!(find(note).is_none());
        state.invoke_start();
        wait(&|| !state.get_busy());
        assert_eq!(state.get_stage(), ExportStage::Asking);
        assert_eq!(enabled("Replace"), Some(true));
        assert!(find(note).is_none());

        state.invoke_replace();
        wait(&|| !state.get_busy());
        assert_eq!(state.get_stage(), ExportStage::Saved);
        let saved = state.get_status();
        assert!(find(&saved).is_some());
        window.global::<TilesState<'_>>().invoke_choose(0);
        let other = Symmetry::build("*732".parse().expect("the signature is valid"));
        controller
            .change(|session| session.receive_symmetry(other.expect("the signature is supported")));
        window.global::<TilesState<'_>>().invoke_choose(1);
        assert!(state.get_waiting());
        assert!(find(&saved).is_none());
        wait(&|| !state.get_waiting());
        assert!(find(&saved).is_some());
        std::fs::remove_file(&file).expect("the file is removed");
    }

    #[test]
    fn keys_move_and_turn_the_view_in_the_direction_that_they_show() {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        window.show().expect("the window is shown");
        window.invoke_area_changed();
        let start = Instant::now();
        while window.get_canvas().size().width == 0 {
            assert!(start.elapsed() < PATIENCE, "no picture");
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
