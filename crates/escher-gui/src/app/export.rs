use core::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::{Controller, with_window};
use crate::error::Result;
use crate::export::{Export, Exported, Exporter, Outcome, Work};
use crate::files::{IMAGE_EXTENSION, Question, readable, shown_name, typed_path};
use crate::masks::{ExportedMasks, MaskExport, MaskFiles, MaskStop};
use crate::news::NewsSender;
use crate::page::{Page, SAMPLES, SHAPES, Shape, Size, pixels};
use crate::panel::{refusal, shown_text};
use crate::save::{Agreement, Destination, Stop, not_saved, question, saved_in, with_extension};
use crate::session::{Action, Session};
use crate::ui::{ExportStage, ExportState, FieldText, MainWindow};

const NOTHING_CHOSEN: &str =
    "No file was chosen. If no dialog appeared, type the path of the file above.";
const NO_PATH: &str = "Type the path of the file first.";
const FIRST_MASK_SIDE: &str = "2048";

#[derive(Debug)]
pub(super) struct ExportPanel {
    exporter: Exporter,
    shown: Cell<Option<Page>>,
    chosen: ChosenPath<Destination>,
    chosen_for_masks: ChosenPath<PathBuf>,
    question: RefCell<Option<Asked>>,
}

#[derive(Debug)]
struct ChosenPath<T>(RefCell<Option<(SharedString, T)>>);

#[derive(Clone, Debug)]
enum Asked {
    Image(Destination),
    Masks(MaskFiles),
}

pub(super) fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let state = export_state(window);
    let labels = |names: Vec<&str>| {
        let names: Vec<SharedString> = names.into_iter().map(SharedString::from).collect();
        ModelRc::new(VecModel::from(names))
    };
    state.set_shapes(labels(SHAPES.iter().map(|&(_, name)| name).collect()));
    state.set_sample_grids(labels(SAMPLES.iter().map(|&(_, name)| name).collect()));
    state.on_shape_chosen(with_window(controller, |controller, window| {
        if let Some(shape) = entry(&SHAPES, export_state(window).get_shape()) {
            controller.act(Action::Single, |session| session.choose_shape(shape));
        }
    }));
    state.on_samples_chosen(with_window(controller, |controller, window| {
        if let Some(samples) = entry(&SAMPLES, export_state(window).get_samples()) {
            controller.act(Action::Single, |session| {
                session.set_page(Page {
                    samples,
                    ..session.page()
                });
            });
        }
    }));
    state.on_size_edited(with_window(controller, |controller, window| {
        let page = controller.session.borrow().page();
        if page.shape == Shape::Typed {
            controller.change(|_| {});
        } else {
            controller.enter_size(window);
        }
    }));
    state.on_size_entered(with_window(controller, |controller, window| {
        controller.enter_size(window);
        ExportPanel::accept_sizes(window);
    }));
    state.on_path_entered(with_window(controller, |_, window| {
        let state = export_state(window);
        state.set_path(shown_text(state.get_path().text));
    }));
    state.on_path_edited(with_window(controller, |_, window| {
        let state = export_state(window);
        state.set_note(SharedString::new());
        state.invoke_forget_result();
    }));
    state.on_choose_file(with_window(controller, Controller::choose_target));
    state.on_start(with_window(
        controller,
        |controller, window| match controller.export_panel.destination(window) {
            Some(destination) => controller.start_export(window, destination),
            None => finish(window, ExportStage::Failed, NO_PATH.into()),
        },
    ));
    state.on_replace(with_window(controller, |controller, window| {
        let question = controller.export_panel.question.borrow().clone();
        match question {
            Some(Asked::Image(destination)) => controller.start_export(window, destination),
            Some(Asked::Masks(files)) => controller.start_masks(window, files),
            None => {}
        }
    }));
    state.on_cancel(with_window(controller, |controller, window| {
        controller.export_panel.exporter.cancel();
        export_state(window).set_stage(ExportStage::Cancelling);
    }));
    connect_masks(&state, controller);
}

fn connect_masks(state: &ExportState<'_>, controller: &Rc<Controller>) {
    state.set_mask_side(shown_text(FIRST_MASK_SIDE));
    state.on_mask_side_edited(with_window(controller, |controller, _| {
        controller.change(|_| {});
    }));
    state.on_mask_side_entered(with_window(controller, |_, window| {
        ExportPanel::accept_mask_side(window);
    }));
    state.on_mask_path_entered(with_window(controller, |_, window| {
        let state = export_state(window);
        state.set_mask_path(shown_text(state.get_mask_path().text));
    }));
    state.on_choose_mask_file(with_window(controller, Controller::choose_mask_target));
    state.on_start_masks(with_window(
        controller,
        |controller, window| match controller.export_panel.mask_path(window) {
            Some(path) => controller.start_masks(window, MaskFiles::unagreed(path)),
            None => finish(window, ExportStage::Failed, NO_PATH.into()),
        },
    ));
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

fn mask_side(state: &ExportState<'_>) -> core::result::Result<u32, String> {
    let side = state.get_mask_side().text;
    Size::typed(&side, &side).map(|size| size.width)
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
        let last = self.export_panel.destination(window);
        self.ask_for_target(window, last.map(|last| last.path), Question::Target);
    }

    fn choose_mask_target(&self, window: &MainWindow) {
        let last = self.export_panel.mask_path(window);
        self.ask_for_target(window, last, Question::MaskTarget);
    }

    fn ask_for_target(
        &self,
        window: &MainWindow,
        last: Option<PathBuf>,
        question: impl FnOnce(Option<PathBuf>) -> Question,
    ) {
        if window.get_dialog_open() {
            return;
        }
        window.set_dialog_open(true);
        export_state(window).set_note(SharedString::new());
        let last = last.and_then(|last| std::path::absolute(last).ok());
        self.files.ask(question(last));
    }

    fn start_masks(&self, window: &MainWindow, files: MaskFiles) {
        let state = export_state(window);
        let Ok(side) = mask_side(&state) else {
            return;
        };
        ExportPanel::accept_mask_side(window);
        if state.get_busy() {
            return;
        }
        let Some(request) = self.session.borrow().mask_request() else {
            return;
        };
        state.set_mask_count(i32::try_from(request.count).unwrap_or(i32::MAX));
        state.set_progress(0);
        state.set_note(SharedString::new());
        finish(window, ExportStage::Running, SharedString::new());
        let export = MaskExport {
            request,
            side,
            files,
        };
        self.export_panel.exporter.give(Work::Masks(export));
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
        state.set_mask_count(0);
        state.set_progress(0);
        state.set_note(SharedString::new());
        finish(window, ExportStage::Running, SharedString::new());
        if let Some((_, chosen)) = self.export_panel.chosen.0.borrow_mut().as_mut() {
            chosen.agreement = Agreement::None;
        }
        self.export_panel
            .exporter
            .give(Work::Image(Box::new(Export {
                request,
                samples: session.page().samples,
                destination,
            })));
    }
}

impl<T> Default for ChosenPath<T> {
    fn default() -> Self {
        Self(RefCell::default())
    }
}

impl<T: Clone> ChosenPath<T> {
    fn shown_as(&self, text: &SharedString, typed: impl FnOnce(PathBuf) -> T) -> Option<T> {
        match self.0.borrow().as_ref() {
            Some((shown, chosen)) if shown == text => Some(chosen.clone()),
            _ => typed_path(text).map(|path| typed(with_extension(path, IMAGE_EXTENSION))),
        }
    }

    fn receive(
        &self,
        window: &MainWindow,
        chosen: Option<T>,
        path: impl FnOnce(&T) -> &Path,
        show: impl FnOnce(&ExportState<'_>, FieldText),
    ) {
        let state = export_state(window);
        let Some(chosen) = chosen else {
            state.set_note(NOTHING_CHOSEN.into());
            return;
        };
        let text = SharedString::from(readable(path(&chosen).as_os_str()));
        show(&state, shown_text(text.clone()));
        state.invoke_forget_result();
        self.0.replace(Some((text, chosen)));
    }
}

impl ExportPanel {
    pub(super) fn start(sender: NewsSender) -> Result<Self> {
        Ok(Self {
            exporter: Exporter::start(sender)?,
            shown: Cell::default(),
            chosen: ChosenPath::default(),
            chosen_for_masks: ChosenPath::default(),
            question: RefCell::default(),
        })
    }

    pub(super) fn end(&self) {
        self.exporter.end();
    }

    pub(super) fn wait_until(&self, deadline: Instant) {
        self.exporter.wait_until(deadline);
    }

    pub(super) fn forget(&self) {
        self.shown.set(None);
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
        let open_ring = session.open_ring().and(session.ring_hint());
        state.set_image_refusal(open_ring.unwrap_or_default().into());
        state.set_size(text.into());
        state.set_size_problem(problem.into());
        state.set_mask_side_problem(mask_side(&state).err().unwrap_or_default().into());
        state.set_mask_refusal(refusal(session).unwrap_or_default().into());
    }

    fn accept_mask_side(window: &MainWindow) {
        let state = export_state(window);
        if mask_side(&state).is_ok() {
            state.set_mask_side(shown_text(state.get_mask_side().text));
        }
    }

    fn mask_path(&self, window: &MainWindow) -> Option<PathBuf> {
        let text = export_state(window).get_mask_path().text;
        self.chosen_for_masks.shown_as(&text, |path| path)
    }

    pub(super) fn receive_mask_target(&self, window: &MainWindow, chosen: Option<PathBuf>) {
        let chosen = chosen.map(|path| with_extension(path, IMAGE_EXTENSION));
        let show = |state: &ExportState<'_>, text| state.set_mask_path(text);
        self.chosen_for_masks
            .receive(window, chosen, |path| path, show);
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
        self.chosen.shown_as(&text, Destination::unagreed)
    }

    pub(super) fn receive_target(&self, window: &MainWindow, chosen: Option<Destination>) {
        let show = |state: &ExportState<'_>, text| state.set_path(text);
        self.chosen
            .receive(window, chosen, |destination| &destination.path, show);
    }

    pub(super) fn receive(
        &self,
        window: &MainWindow,
        progress: Option<u32>,
        exported: Option<Outcome>,
    ) {
        let state = export_state(window);
        if let Some(progress) = progress.and_then(|percent| i32::try_from(percent).ok()) {
            state.set_progress(progress.max(state.get_progress()));
        }
        let (outcome, message) = match exported {
            Some(Outcome::Image(exported)) => self.receive_image(exported),
            Some(Outcome::Masks(exported)) => self.receive_masks(exported),
            None => return,
        };
        finish(window, outcome, message.into());
    }

    fn receive_masks(&self, exported: ExportedMasks) -> (ExportStage, String) {
        let message = exported.message();
        let stage = match exported.result {
            Ok(()) => ExportStage::Saved,
            Err(MaskStop::Cancelled) => ExportStage::Cancelled,
            Err(MaskStop::Exists(files)) => {
                self.question.replace(Some(Asked::Masks(files)));
                ExportStage::Asking
            }
            Err(MaskStop::Failed(_)) => ExportStage::Failed,
        };
        (stage, message)
    }

    fn receive_image(&self, exported: Exported) -> (ExportStage, String) {
        let Exported { path, kind, result } = exported;
        let name = shown_name(&path);
        match result {
            Ok(()) => (ExportStage::Saved, saved_in(&name, &path)),
            Err(Stop::Cancelled) => (
                ExportStage::Cancelled,
                format!("Export cancelled. {name} was not written."),
            ),
            Err(Stop::Exists(file)) => {
                let message = question(&name, kind, &file);
                self.question.replace(Some(Asked::Image(Destination {
                    path,
                    agreement: Agreement::File(file),
                })));
                (ExportStage::Asking, message)
            }
            Err(Stop::Failed(reason)) => (ExportStage::Failed, not_saved(&path, &reason)),
        }
    }
}
