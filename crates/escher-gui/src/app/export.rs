use core::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::Controller;
use crate::error::Result;
use crate::export::{Export, Exported, Exporter, PathKind};
use crate::files::{Question, readable, shown_name, typed_path};
use crate::news::NewsSender;
use crate::page::{Page, SAMPLES, SHAPES, Shape, Size, pixels};
use crate::panel::shown_text;
use crate::save::{Destination, Stop, with_extension};
use crate::session::{Action, Session};
use crate::ui::{ExportStage, ExportState, MainWindow};

const NOTHING_CHOSEN: &str =
    "No file was chosen. If no dialog appeared, type the path of the file above.";
const NO_PATH: &str = "Type the path of the file first.";

#[derive(Debug)]
pub(super) struct ExportPanel {
    exporter: Exporter,
    shown: Cell<Option<Page>>,
    chosen: RefCell<Option<(SharedString, Destination)>>,
    question: RefCell<Option<Destination>>,
}

pub(super) fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let state = export_state(window);
    let labels = |names: Vec<&str>| {
        let names: Vec<SharedString> = names.into_iter().map(SharedString::from).collect();
        ModelRc::new(VecModel::from(names))
    };
    state.set_shapes(labels(SHAPES.iter().map(|&(_, name)| name).collect()));
    state.set_sample_grids(labels(SAMPLES.iter().map(|&(_, name)| name).collect()));
    let with_window = |act: fn(&Controller, &MainWindow)| {
        let handler = Rc::clone(controller);
        move || {
            if let Some(window) = handler.window.upgrade() {
                act(&handler, &window);
            }
        }
    };
    state.on_shape_chosen(with_window(|controller, window| {
        if let Some(shape) = entry(&SHAPES, export_state(window).get_shape()) {
            controller.act(Action::Single, |session| session.choose_shape(shape));
        }
    }));
    state.on_samples_chosen(with_window(|controller, window| {
        if let Some(samples) = entry(&SAMPLES, export_state(window).get_samples()) {
            controller.act(Action::Single, |session| {
                session.set_page(Page {
                    samples,
                    ..session.page()
                });
            });
        }
    }));
    state.on_size_edited(with_window(|controller, window| {
        let page = controller.session.borrow().page();
        if page.shape == Shape::Typed {
            controller.change(|_| {});
        } else {
            controller.enter_size(window);
        }
    }));
    state.on_size_entered(with_window(|controller, window| {
        controller.enter_size(window);
        ExportPanel::accept_sizes(window);
    }));
    state.on_path_entered(with_window(|_, window| {
        let state = export_state(window);
        state.set_path(shown_text(state.get_path().text));
    }));
    state.on_path_edited(with_window(|_, window| {
        let state = export_state(window);
        state.set_note(SharedString::new());
        state.invoke_forget_result();
    }));
    state.on_choose_file(with_window(Controller::choose_target));
    state.on_start(with_window(|controller, window| {
        match controller.export_panel.destination(window) {
            Some(destination) => controller.start_export(window, destination),
            None => finish(window, ExportStage::Failed, NO_PATH.into()),
        }
    }));
    state.on_replace(with_window(|controller, window| {
        let question = controller.export_panel.question.borrow().clone();
        if let Some(destination) = question {
            controller.start_export(window, destination);
        }
    }));
    state.on_cancel(with_window(|controller, window| {
        controller.export_panel.exporter.cancel();
        export_state(window).set_stage(ExportStage::Cancelling);
    }));
}

fn export_state(window: &MainWindow) -> ExportState<'_> {
    window.global::<ExportState<'_>>()
}

fn entry<T: Copy>(list: &[(T, &str)], index: i32) -> Option<T> {
    let index = usize::try_from(index).ok()?;
    list.get(index).map(|&(value, _)| value)
}

fn index<T: PartialEq>(list: &[(T, &str)], value: &T) -> i32 {
    super::index(list.iter().position(|(listed, _)| listed == value))
}

fn page_with_texts(page: Page, state: &ExportState<'_>) -> core::result::Result<Page, String> {
    if page.shape == Shape::Typed {
        let typed = Size::typed(&state.get_width().text, &state.get_height().text)?;
        Ok(Page { typed, ..page })
    } else {
        let longer = pixels(&state.get_longer_side().text)?;
        Ok(Page { longer, ..page })
    }
}

fn finish(window: &MainWindow, stage: ExportStage, message: SharedString) {
    let shown = export_state(window);
    shown.set_stage(stage);
    shown.set_message(message);
}

impl Controller {
    fn enter_size(&self, window: &MainWindow) {
        let page = self.session.borrow().page();
        if let Ok(page) = page_with_texts(page, &export_state(window)) {
            self.export_panel.shown.set(Some(page));
            self.act(Action::Single, |session| session.set_page(page));
        } else {
            self.change(|_| {});
        }
    }

    fn choose_target(&self, window: &MainWindow) {
        if window.get_dialog_open() {
            return;
        }
        window.set_dialog_open(true);
        export_state(window).set_note(SharedString::new());
        let last = self.export_panel.destination(window);
        let last = last.and_then(|last| std::path::absolute(last.path).ok());
        self.files.ask(Question::Target(last));
    }

    fn start_export(&self, window: &MainWindow, destination: Destination) {
        self.enter_size(window);
        let state = export_state(window);
        if state.get_busy() || !state.get_size_problem().is_empty() {
            return;
        }
        let session = self.session.borrow();
        let Some(request) = session.image_request() else {
            return;
        };
        state.set_progress(0);
        state.set_note(SharedString::new());
        finish(window, ExportStage::Running, SharedString::new());
        if let Some((_, chosen)) = self.export_panel.chosen.borrow_mut().as_mut() {
            chosen.agreed = None;
        }
        self.export_panel.exporter.give(Export {
            request,
            samples: session.page().samples,
            destination,
        });
    }
}

impl ExportPanel {
    pub(super) fn start(sender: NewsSender) -> Result<Self> {
        Ok(Self {
            exporter: Exporter::start(sender)?,
            shown: Cell::default(),
            chosen: RefCell::default(),
            question: RefCell::default(),
        })
    }

    pub(super) fn close(&self) {
        self.exporter.close();
    }

    pub(super) fn show(&self, session: &Session, window: &MainWindow) {
        let state = export_state(window);
        let page = session.page();
        if self.shown.replace(Some(page)) != Some(page) {
            state.set_longer_side(shown_text(page.longer.to_string()));
            state.set_width(shown_text(page.typed.width.to_string()));
            state.set_height(shown_text(page.typed.height.to_string()));
        }
        state.set_shape(index(&SHAPES, &page.shape));
        state.set_samples(index(&SAMPLES, &page.samples));
        state.set_typed(page.shape == Shape::Typed);
        state.set_ratio(page.picture_area().map_or(0.0, Size::ratio));
        let size = page_with_texts(page, &state).and_then(|page| session.image_size(page));
        let (text, problem) = match size {
            Ok(Size { width, height }) => (format!("{width} x {height} pixels"), String::new()),
            Err(problem) => (String::new(), problem),
        };
        state.set_waiting(session.awaits_arrangement());
        state.set_size(text.into());
        state.set_size_problem(problem.into());
    }

    fn accept_sizes(window: &MainWindow) {
        let state = export_state(window);
        if state.get_size_problem().is_empty() {
            state.set_longer_side(shown_text(state.get_longer_side().text));
            state.set_width(shown_text(state.get_width().text));
            state.set_height(shown_text(state.get_height().text));
        }
    }

    fn destination(&self, window: &MainWindow) -> Option<Destination> {
        let text = export_state(window).get_path().text;
        let chosen = self.chosen.borrow().clone();
        match chosen {
            Some((shown, destination)) if shown == text => Some(destination),
            _ => typed_path(&text).map(|path| Destination {
                path: with_extension(path),
                agreed: None,
            }),
        }
    }

    pub(super) fn receive_target(&self, window: &MainWindow, chosen: Option<Destination>) {
        let state = export_state(window);
        let Some(destination) = chosen else {
            state.set_note(NOTHING_CHOSEN.into());
            return;
        };
        let text = SharedString::from(readable(destination.path.as_os_str()));
        state.set_path(shown_text(text.clone()));
        state.invoke_forget_result();
        self.chosen.replace(Some((text, destination)));
    }

    pub(super) fn receive(
        &self,
        window: &MainWindow,
        progress: Option<u32>,
        exported: Option<Exported>,
    ) {
        let state = export_state(window);
        if let Some(progress) = progress.and_then(|percent| i32::try_from(percent).ok()) {
            state.set_progress(progress.max(state.get_progress()));
        }
        let Some(Exported { path, kind, result }) = exported else {
            return;
        };
        let name = shown_name(&path);
        let whole = std::path::absolute(&path).unwrap_or_else(|_| path.clone());
        let (outcome, message) = match result {
            Ok(()) => {
                let folder = whole.parent().unwrap_or(&whole);
                let folder = readable(folder.as_os_str());
                (
                    ExportStage::Saved,
                    format!("Saved {name} in the folder {folder}."),
                )
            }
            Err(Stop::Cancelled) => (
                ExportStage::Cancelled,
                format!("Export cancelled. {name} was not written."),
            ),
            Err(Stop::Exists(file)) => {
                let message = match kind {
                    PathKind::Link => {
                        let file = readable(file.as_os_str());
                        format!("{name} is a link to {file}. Replace that file?")
                    }
                    PathKind::File => format!("{name} exists already. Replace it?"),
                };
                self.question.replace(Some(Destination {
                    path,
                    agreed: Some(file),
                }));
                (ExportStage::Asking, message)
            }
            Err(Stop::Failed(reason)) => (
                ExportStage::Failed,
                format!("Escher cannot save {name}: {reason}."),
            ),
        };
        finish(window, outcome, message.into());
    }
}
