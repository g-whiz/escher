mod keeper;
mod work;

use core::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{CloseRequestResponse, ComponentHandle as _, SharedString, Timer, TimerMode};

use super::{Controller, FIRST_SIGNATURE, with_window};
use crate::error::Result;
use crate::files::{PROJECT_EXTENSION, Question, shown_name, typed_path};
use crate::news::NewsSender;
use crate::panel::shown_text;
use crate::project::{Contents, Opened, Origin, Projects, Saved, Source};
use crate::recovery::{Order, Recovery, Told};
use crate::save::{Destination, with_extension};
use crate::session::{Document, Session, Standing};
use crate::ui::{MainWindow, ProjectState};
use work::{Desk, Goal, Next, Purpose, Said, Work};

const UNTITLED: &str = "Untitled";
const ANSWER_TICK: Duration = Duration::from_millis(50);
const ANSWER_TICKS: u32 = 11;
const COPY_DELAY: Duration = Duration::from_secs(60);

pub(super) struct ProjectPanel {
    projects: Projects,
    recovery: Recovery,
    work: Work<Controller>,
    said: Cell<Said>,
    text: RefCell<SharedString>,
    typed: RefCell<Option<(PathBuf, SharedString)>>,
    answer_ticks: Rc<Timer>,
    asked_copy: Cell<Option<u32>>,
    copy_delay: Timer,
}

pub(super) fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let state = project_state(window);
    state.on_start_new(with_window(controller, |controller, _| {
        controller.go_to(Next::Open(Source::Start(FIRST_SIGNATURE)));
    }));
    state.on_open(with_window(controller, |controller, window| {
        let typed = controller.take_path(window, None).map(Source::File);
        controller.go_to(typed.map_or(Next::ChooseProject, Next::Open));
    }));
    state.on_save(with_window(controller, |controller, window| {
        let typed = match controller.project_panel.work.file() {
            None if project_state(window).get_path_refused() => None,
            None => controller.take_target(window),
            Some(_) => None,
        };
        controller.save_project(typed.map_or(Goal::Own, Goal::To));
    }));
    state.on_save_as(with_window(controller, |controller, window| {
        let typed = controller.take_target(window);
        controller.save_project(typed.map_or(Goal::Ask, Goal::To));
    }));
    state.on_discard(with_window(controller, |controller, _| {
        controller.change_work(|work| work.discard(controller));
    }));
    state.on_replace(with_window(controller, |controller, _| {
        controller.change_work(|work| work.replace(controller));
    }));
    state.on_keep(with_window(controller, |controller, _| {
        controller.change_work(|work| work.keep(controller));
    }));
    state.on_withdraw_question(with_window(controller, |controller, _| {
        controller.change_work(|work| work.withdraw_question(controller));
    }));
    state.on_recover(with_window(controller, |controller, _| {
        controller.change_work(|work| work.recover(controller));
    }));
    state.on_delete_copy(with_window(controller, |controller, _| {
        controller.change_work(|work| work.delete_offer(controller));
    }));
    state.on_leave_copy(with_window(controller, |controller, _| {
        controller.change_work(|work| drop(work.answer_offer()));
    }));
    state.on_copy_due(with_window(controller, |controller, _| {
        controller.change_work(|work| work.wait_ended(controller));
    }));
    state.on_cancel_work(with_window(controller, |controller, _| {
        controller.change_work(|work| work.cancel(controller));
    }));
    state.on_path_edited(with_window(controller, |controller, window| {
        project_state(window).set_path_refused(false);
        let said = controller.project_panel.said.get();
        if matches!(said, Said::Note | Said::Problem) {
            controller.change_work(|_| controller.say(Said::Nothing, String::new()));
        }
    }));
    state.on_path_entered(with_window(controller, |_, window| {
        let state = project_state(window);
        state.set_path(shown_text(state.get_path().text));
    }));
    let handler = Rc::clone(controller);
    window.window().on_close_requested(move || {
        handler.go_to(Next::Close);
        CloseRequestResponse::KeepWindowShown
    });
}

fn project_state(window: &MainWindow) -> ProjectState<'_> {
    window.global::<ProjectState<'_>>()
}

impl Controller {
    fn take_path(&self, window: &MainWindow, extension: Option<&str>) -> Option<PathBuf> {
        if !window.get_project_shown() {
            return None;
        }
        let state = project_state(window);
        let text = state.get_path().text;
        state.set_path(shown_text(SharedString::new()));
        state.set_path_refused(false);
        let path = typed_path(&text)?;
        let path = match extension {
            Some(extension) => with_extension(path, extension),
            None => path,
        };
        let typed = Some((path.clone(), text));
        self.project_panel.typed.replace(typed);
        Some(path)
    }

    fn take_target(&self, window: &MainWindow) -> Option<Destination> {
        let path = self.take_path(window, Some(PROJECT_EXTENSION))?;
        Some(Destination::unagreed(path))
    }

    pub(super) fn follow_changes(&self) {
        let ProjectPanel { work, recovery, .. } = &self.project_panel;
        work.follow_changes(self);
        recovery.use_only(work.offers_in_use());
    }

    pub(super) fn receive_recovery(&self, news: Vec<Told>) {
        let work = &self.project_panel.work;
        if !news.is_empty() || work.can_ask_about_an_offer(self) {
            for told in news {
                work.receive_told(self, told);
            }
            self.change(|_| {});
        }
    }

    fn forget_typed(&self, used: &Path) {
        let mut typed = self.project_panel.typed.borrow_mut();
        if typed.as_ref().is_some_and(|(path, _)| path == used) {
            *typed = None;
        }
    }

    fn change_work(&self, act: impl FnOnce(&Work<Self>)) {
        act(&self.project_panel.work);
        self.change(|_| {});
    }

    fn go_to(&self, next: Next<Self>) {
        self.change_work(|work| work.go_to(self, next));
    }

    fn save_project(&self, goal: Goal) {
        self.change_work(|work| work.save(self, goal));
    }

    pub(super) fn receive_project_path(&self, chosen: Option<PathBuf>) {
        self.change_work(|work| work.choose_project(self, chosen));
    }

    pub(super) fn receive_project_target(&self, chosen: Option<Destination>) {
        self.change_work(|work| work.choose_file(self, chosen));
    }

    pub(super) fn receive_opened(&self, Opened { cancel, result }: Opened) {
        if cancel.is_cancelled() {
            return;
        }
        self.project_panel.projects.end_opening();
        if let Ok(ready) = &result
            && let Origin::File(file) = &ready.origin
        {
            self.forget_typed(&file.path);
        }
        self.change_work(|work| work.opened(self, result));
    }

    pub(super) fn receive_saved(&self, saved: Saved) {
        self.project_panel.projects.end_save();
        if let Ok(file) = &saved.result {
            self.forget_typed(&file.path);
        }
        self.change_work(|work| work.saved(self, saved));
    }
}

impl Desk for Controller {
    type Document = Document;
    type Contents = Contents;

    fn document(&self) -> Option<Document> {
        self.session.borrow().document()
    }

    fn has_unsaved_work(&self) -> bool {
        let session = self.session.borrow();
        session.has_unsaved_work() || session.awaits_artwork()
    }

    fn has_unsaved_changes(&self) -> bool {
        self.session.borrow().has_unsaved_work()
    }

    fn has_same_work(&self, document: &Document) -> bool {
        self.session.borrow().has_same_work(document)
    }

    fn mark_saved(&self, document: Document) {
        self.session.borrow_mut().mark_saved(document);
    }

    fn is_complete(&self, contents: &Contents) -> bool {
        contents.missing.is_none()
    }

    fn show_project(&self, contents: Contents, standing: Standing) {
        self.session.borrow_mut().replace(contents, standing);
        self.typed_opening.set(None);
        self.export_panel.forget();
        self.symmetry_panel.forget();
        if let Some(window) = self.window.upgrade() {
            self.forget_texts(&window);
            window.set_picture_path(shown_text(SharedString::new()));
        }
    }

    fn has_open_dialog(&self) -> bool {
        let window = self.window.upgrade();
        window.is_some_and(|window| window.get_dialog_open())
    }

    fn ask_for_file(&self, purpose: Purpose) {
        let last = self.project_panel.work.file();
        let last = last.and_then(|path| std::path::absolute(path).ok());
        if let Some(window) = self.window.upgrade() {
            window.set_dialog_open(true);
        }
        self.files.ask(match purpose {
            Purpose::Open => Question::Project(last),
            Purpose::Save => Question::ProjectTarget(last),
        });
    }

    fn write(
        &self,
        document: &Document,
        destination: Destination,
    ) -> core::result::Result<(), String> {
        let project = document.to_project()?;
        self.project_panel.projects.save(project, destination);
        Ok(())
    }

    fn cancel_writing(&self) {
        self.project_panel.projects.cancel_save();
    }

    fn read(&self, source: Source) {
        self.project_panel.projects.open(source);
    }

    fn cancel_reading(&self) {
        self.project_panel.projects.cancel_opening();
    }

    fn abandon_writing(&self) {
        self.project_panel.projects.abandon_save();
    }

    fn give_path_back(&self, failed: &Path, purpose: Purpose) {
        let typed = self.project_panel.typed.take();
        let Some((_, text)) = typed.filter(|(path, _)| path == failed) else {
            return;
        };
        if let Some(window) = self.window.upgrade() {
            let state = project_state(&window);
            if window.get_project_shown() && state.get_path().text.is_empty() {
                state.set_path(shown_text(text));
                state.set_path_refused(purpose == Purpose::Open);
            }
        }
    }

    fn say(&self, said: Said, text: String) {
        self.project_panel.said.set(said);
        self.project_panel.text.replace(text.into());
    }

    fn show_question(&self) {
        if let Some(window) = self.window.upgrade() {
            window.invoke_show_project();
        }
    }

    fn close(&self) {
        if let Some(window) = self.window.upgrade() {
            #[expect(
                clippy::let_underscore_must_use,
                let_underscore_drop,
                reason = "a window that cannot be hidden stays open, and the artist can try again"
            )]
            let _ = window.hide();
        }
    }

    fn start_wait(&self) {
        let window = self.window.clone();
        let delay = &self.project_panel.copy_delay;
        delay.start(TimerMode::SingleShot, COPY_DELAY, move || {
            if let Some(window) = window.upgrade() {
                project_state(&window).invoke_copy_due();
            }
        });
    }

    fn clean_up_copies(&self) {
        self.project_panel.recovery.clean_up();
    }

    fn end_wait(&self) {
        self.project_panel.copy_delay.stop();
    }

    fn write_copy(
        &self,
        order: Order,
        document: &Document,
        file: Option<PathBuf>,
    ) -> core::result::Result<(), String> {
        let project = document.to_project()?;
        self.project_panel.recovery.write(order, project, file);
        Ok(())
    }

    fn remove_copy(&self, order: Order) {
        self.project_panel.recovery.remove(order);
    }

    fn adopt_copy(&self, order: Order, number: u32) {
        self.project_panel.recovery.adopt(order, number);
    }

    fn delete_copy(&self, number: u32) {
        self.project_panel.recovery.delete(number);
    }
}

impl ProjectPanel {
    pub(super) fn start(recovery_folder: Option<PathBuf>, sender: NewsSender) -> Result<Self> {
        Ok(Self {
            projects: Projects::start(sender.clone())?,
            recovery: Recovery::start(recovery_folder, sender)?,
            work: Work::default(),
            said: Cell::default(),
            text: RefCell::default(),
            typed: RefCell::default(),
            answer_ticks: Rc::default(),
            asked_copy: Cell::default(),
            copy_delay: Timer::default(),
        })
    }

    pub(super) fn end_projects(&self) {
        self.projects.end();
    }

    pub(super) fn wait_for_projects(&self, deadline: Instant) {
        self.projects.wait_until(deadline);
    }

    pub(super) fn close_recovery(&self, deadline: Instant) {
        self.recovery.close(deadline);
    }

    pub(super) fn show(&self, session: &Session, window: &MainWindow) {
        let state = project_state(window);
        let file = self.work.file();
        let name = file.as_deref().map_or(UNTITLED.to_owned(), shown_name);
        state.set_has_file(file.is_some());
        let is_unsaved = session.has_unsaved_work();
        let mark = if is_unsaved { "*" } else { "" };
        state.set_title(format!("{mark}{name}").into());
        if is_unsaved && self.said.get() == Said::Saved {
            self.said.set(Said::Nothing);
            self.text.take();
        }
        let shown = self.work.shown();
        state.set_question_text(shown.question_text.into());
        let is_other_copy = self.asked_copy.replace(shown.copy) != shown.copy;
        if state.get_question() != shown.question || is_other_copy {
            state.set_buttons_ready(false);
            self.enable_buttons_later(window);
        }
        state.set_question(shown.question);
        state.set_work_name(shown.name.into());
        state.set_work(shown.work);
        let text = self.text.borrow().clone();
        state.set_failed(shown.notice.is_none() && self.said.get() == Said::Problem);
        state.set_copy_problem(self.work.copy_problem().into());
        state.set_message(shown.notice.map_or(text, SharedString::from));
    }

    fn enable_buttons_later(&self, window: &MainWindow) {
        let window = window.as_weak();
        let timer = Rc::downgrade(&self.answer_ticks);
        let mut ticks = 0;
        self.answer_ticks
            .start(TimerMode::Repeated, ANSWER_TICK, move || {
                ticks += 1;
                if ticks < ANSWER_TICKS {
                    return;
                }
                if let Some(timer) = timer.upgrade() {
                    timer.stop();
                }
                if let Some(window) = window.upgrade() {
                    project_state(&window).set_buttons_ready(true);
                }
            });
    }
}
