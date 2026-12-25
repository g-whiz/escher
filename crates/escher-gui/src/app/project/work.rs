use core::cell::{Cell, RefCell};
use core::fmt::Debug;
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::keeper::{Keeper, Kept};
use crate::files::{readable, shown_name};
use crate::project::{Origin, ProjectFile, Ready, Saved, Source};
use crate::recovery::{Offer, Order, Place, Told, Unusable};
use crate::save::{Agreement, Destination, PathKind, Stop, not_saved, question, saved_in};
use crate::session::Standing;
use crate::ui::{ProjectQuestion, ProjectWork};

const UNSAVED: &str = "The project has changes that are not saved. Save them first?";
const CLOSING: &str = "The window closes when the project is saved.";
const NOTHING_CHOSEN: &str = "No file was chosen. If no dialog appeared, type the path of the project in the panel Project and click the button again.";
const DIALOG_OPEN: &str =
    "A file dialog is still open. Answer it first, or type a path in the panel Project.";
const OPENED_WITHOUT_FILE: &str = "Escher did not find a part of the project. The file stays as it was, and Save asks for a new file.";
const RECOVERED_WITHOUT_FILE: &str = "Escher did not find a part of the project. The recovery copy stays as it was, and Save asks for a new file.";
const COPY_STAYS: &str = "The copy stays until you delete it.";
const DROPPED: &str = "The project was not saved, because something else was started.";
const SKIPPED: &str = "A save that waited was skipped for a newer one.";
const WAITING_CANCELLED: &str = "The save that waited was cancelled.";
const NOT_SAVED: &str = "The project was not saved.";
const LEAVE: &str = "The save has not ended yet. Close without waiting for it? The changes since the last complete save would be lost.";
const LEAVE_WITH_COPY: &str = "The save has not ended yet. Close without waiting for it? The changes since the last recovery copy would be lost.";
const NOTHING_UNSAVED: &str =
    "Nothing is unsaved any more, so the question was withdrawn. Click again to go on.";
const LATE_ANSWER: &str = "The file chosen in the dialog was not used, because something else was started after the dialog opened.";

pub(super) trait Desk {
    type Document: Debug;
    type Contents: Debug;

    fn document(&self) -> Option<Self::Document>;
    fn has_unsaved_work(&self) -> bool;
    fn has_unsaved_changes(&self) -> bool;
    fn has_same_work(&self, document: &Self::Document) -> bool;
    fn mark_saved(&self, document: Self::Document);
    fn is_complete(&self, contents: &Self::Contents) -> bool;
    fn show_project(&self, contents: Self::Contents, standing: Standing);
    fn has_open_dialog(&self) -> bool;
    fn ask_for_file(&self, purpose: Purpose);
    fn write(&self, document: &Self::Document, destination: Destination) -> Result<(), String>;
    fn cancel_writing(&self);
    fn read(&self, source: Source);
    fn cancel_reading(&self);
    fn abandon_writing(&self);
    fn give_path_back(&self, path: &Path, purpose: Purpose);
    fn say(&self, said: Said, text: String);
    fn show_question(&self);
    fn close(&self);
    fn start_wait(&self);
    fn clean_up_copies(&self);
    fn end_wait(&self);
    fn write_copy(
        &self,
        order: Order,
        document: &Self::Document,
        file: Option<PathBuf>,
    ) -> Result<(), String>;
    fn remove_copy(&self, order: Order);
    fn adopt_copy(&self, order: Order, number: u32);
    fn delete_copy(&self, number: u32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purpose {
    Open,
    Save,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Said {
    #[default]
    Nothing,
    Saved,
    Note,
    Problem,
}

#[derive(Clone, Debug)]
pub(super) enum Goal {
    Own,
    Ask,
    To(Destination),
}

#[derive(Debug)]
pub(super) struct Work<D: Desk> {
    file: RefCell<OwnFile>,
    stage: RefCell<Stage<D>>,
    offers: RefCell<VecDeque<Offer>>,
    found_offers: Cell<usize>,
    keeper: Keeper<D>,
    left_copy: RefCell<Option<String>>,
    unusable_copies: RefCell<Vec<Unusable>>,
}

#[derive(Clone, Debug, Default)]
enum OwnFile {
    #[default]
    None,
    Known(ProjectFile),
    Recovered(PathBuf),
}

impl OwnFile {
    fn of(origin: &Origin) -> Self {
        match origin {
            Origin::Start | Origin::Copy(Offer { path: None, .. }) => Self::None,
            Origin::File(file) => Self::Known(file.clone()),
            Origin::Copy(Offer {
                path: Some(path), ..
            }) => Self::Recovered(path.clone()),
        }
    }

    fn path(&self) -> Option<&Path> {
        match self {
            Self::None => None,
            Self::Known(file) => Some(&file.path),
            Self::Recovered(path) => Some(path),
        }
    }
}

#[derive(Debug)]
enum Stage<D: Desk> {
    Idle,
    ChoosingProject,
    Opening(Source),
    ChoosingFile(Save<D>),
    Saving(Running<D>),
    Unsaved(Next<D>),
    Replacing {
        save: Save<D>,
        destination: Destination,
        text: String,
    },
    Recovering(Option<String>),
}

#[derive(Debug)]
struct Save<D: Desk> {
    document: D::Document,
    next: Option<Next<D>>,
    earlier: Option<(Said, String)>,
}

#[derive(Debug)]
struct Waiting<D: Desk> {
    document: D::Document,
    goal: Goal,
    earlier: Option<(Said, String)>,
}

#[derive(Debug)]
struct Running<D: Desk> {
    save: Save<D>,
    destination: Destination,
    waiting: Option<Waiting<D>>,
    progress: Progress,
    leaving: Leaving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Writing,
    Cancelling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaving {
    Unasked,
    Asked,
}

#[derive(Debug)]
pub(super) enum Next<D: Desk> {
    ChooseProject,
    Open(Source),
    Show(Box<Ready<D::Contents>>),
    Close,
}

impl<D: Desk> Next<D> {
    fn read_again(self) -> Self {
        match self {
            Self::Show(ready) => match ready.origin {
                Origin::File(file) => Self::Open(Source::File(file.path)),
                Origin::Start | Origin::Copy(_) => Self::Show(ready),
            },
            Self::ChooseProject | Self::Open(_) | Self::Close => self,
        }
    }

    fn copy(&self) -> Option<u32> {
        match self {
            Self::Open(source) => source.copy(),
            Self::Show(ready) => ready.origin.copy(),
            Self::ChooseProject | Self::Close => None,
        }
    }

    fn into_offer(self) -> Option<Offer> {
        match self {
            Self::Open(Source::Copy(offer)) => Some(offer),
            Self::Show(ready) => match ready.origin {
                Origin::Copy(offer) => Some(offer),
                Origin::Start | Origin::File(_) => None,
            },
            Self::Open(Source::Start(_) | Source::File(_)) | Self::ChooseProject | Self::Close => {
                None
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct Shown {
    pub(super) question: ProjectQuestion,
    pub(super) question_text: String,
    pub(super) copy: Option<u32>,
    pub(super) work: ProjectWork,
    pub(super) name: String,
    pub(super) notice: Option<&'static str>,
}

impl<D: Desk> Default for Work<D> {
    fn default() -> Self {
        Self {
            file: RefCell::default(),
            stage: RefCell::new(Stage::Idle),
            offers: RefCell::default(),
            found_offers: Cell::default(),
            keeper: Keeper::default(),
            left_copy: RefCell::default(),
            unusable_copies: RefCell::default(),
        }
    }
}

impl<D: Desk> Work<D> {
    pub(super) fn file(&self) -> Option<PathBuf> {
        self.file.borrow().path().map(Path::to_owned)
    }

    pub(super) fn copy_problem(&self) -> String {
        let kept = self.keeper.failure();
        let kept = kept.map(|reason| format!("Escher cannot keep a recovery copy: {reason}."));
        let left = self.left_copy.borrow();
        let left = left.as_ref();
        let left = left.map(|reason| format!("Escher cannot delete a recovery copy: {reason}."));
        let unusable = self.unusable_copies.borrow();
        let unusable = unusable.iter().map(|Unusable { copy, reason }| {
            let name = shown_name(copy);
            format!("Escher cannot use the recovery copy {name}: {reason}.")
        });
        let problems: Vec<_> = kept.into_iter().chain(left).chain(unusable).collect();
        problems.join(" ")
    }

    fn recovered_copy(&self) -> Option<u32> {
        match &*self.stage.borrow() {
            Stage::Opening(source) => source.copy(),
            Stage::ChoosingFile(save)
            | Stage::Saving(Running { save, .. })
            | Stage::Replacing { save, .. } => save.next.as_ref().and_then(Next::copy),
            Stage::Unsaved(next) => next.copy(),
            Stage::Idle | Stage::ChoosingProject | Stage::Recovering(_) => None,
        }
    }

    pub(super) fn offers_in_use(&self) -> BTreeSet<u32> {
        let next = self.recovered_copy();
        let offers = self.offers.borrow();
        offers
            .iter()
            .map(|offer| offer.number)
            .chain(next)
            .collect()
    }

    fn place_of_the_offer(&self) -> Option<Place> {
        let count = self.found_offers.get();
        let number = (count + 1).checked_sub(self.offers.borrow().len())?;
        (count > 1).then_some(Place { number, count })
    }

    fn leave_offers(&self) {
        if self.is_recovering() || self.recovered_copy().is_some() {
            self.offers.borrow_mut().clear();
        }
    }

    fn offer_again(&self, offer: Option<Offer>) {
        if let Some(offer) = offer {
            self.offers.borrow_mut().push_front(offer);
        }
    }

    pub(super) fn can_ask_about_an_offer(&self, desk: &D) -> bool {
        matches!(*self.stage.borrow(), Stage::Idle)
            && !self.offers.borrow().is_empty()
            && !desk.has_open_dialog()
    }

    pub(super) fn shown(&self) -> Shown {
        let idle = Shown {
            question: ProjectQuestion::None,
            question_text: String::new(),
            copy: None,
            work: ProjectWork::None,
            name: String::new(),
            notice: None,
        };
        match &*self.stage.borrow() {
            Stage::Idle | Stage::ChoosingProject | Stage::ChoosingFile(_) => idle,
            Stage::Opening(source) => Shown {
                work: ProjectWork::Opening,
                name: source.name(),
                ..idle
            },
            Stage::Saving(running) => Shown {
                question: match running.leaving {
                    Leaving::Unasked => ProjectQuestion::None,
                    Leaving::Asked => ProjectQuestion::Leave,
                },
                question_text: match running.leaving {
                    Leaving::Unasked => String::new(),
                    Leaving::Asked => match self.keeper.copy() {
                        Kept::Nothing | Kept::Ordered | Kept::Failed => LEAVE.to_owned(),
                        Kept::Complete => LEAVE_WITH_COPY.to_owned(),
                    },
                },
                copy: None,
                work: match running.progress {
                    Progress::Writing => ProjectWork::Saving,
                    Progress::Cancelling => ProjectWork::Cancelling,
                },
                name: shown_name(&running.destination.path),
                notice: match (&running.save.next, running.leaving) {
                    (Some(Next::Close), Leaving::Unasked) => Some(CLOSING),
                    _ => None,
                },
            },
            Stage::Unsaved(_) => Shown {
                question: ProjectQuestion::Unsaved,
                question_text: UNSAVED.to_owned(),
                ..idle
            },
            Stage::Replacing { text, .. } => Shown {
                question: ProjectQuestion::Replace,
                question_text: text.clone(),
                ..idle
            },
            Stage::Recovering(problem) => match self.offers.borrow().front() {
                Some(offer) => Shown {
                    question: ProjectQuestion::Recover,
                    question_text: match problem {
                        Some(problem) => format!("{problem} {COPY_STAYS}"),
                        None => offer.question(SystemTime::now(), self.place_of_the_offer()),
                    },
                    copy: Some(offer.number),
                    ..idle
                },
                None => idle,
            },
        }
    }

    pub(super) fn go_to(&self, desk: &D, next: Next<D>) {
        if matches!(next, Next::ChooseProject) && desk.has_open_dialog() {
            desk.say(Said::Note, DIALOG_OPEN.to_owned());
            return;
        }
        desk.say(Said::Nothing, String::new());
        self.leave_offers();
        match self.stage.replace(Stage::Idle) {
            Stage::Saving(mut running) => {
                let closes_again = matches!(
                    (&running.save.next, &next),
                    (Some(Next::Close), Next::Close)
                );
                running.leaving = if closes_again {
                    Leaving::Asked
                } else {
                    Leaving::Unasked
                };
                running.save.next = Some(next);
                self.stage.replace(Stage::Saving(running));
                if closes_again {
                    desk.show_question();
                }
                return;
            }
            Stage::Opening(source) => {
                desk.cancel_reading();
                if matches!(next, Next::Close) {
                    desk.say(Said::Note, cancelled(&source));
                }
            }
            Stage::ChoosingFile(save) => {
                let (said, text) = joined(save.earlier, Said::Note, DROPPED);
                desk.say(said, text);
            }
            Stage::Replacing {
                save, destination, ..
            } => {
                let (said, text) = kept(desk, save.earlier, &destination.path);
                desk.say(said, text);
            }
            Stage::Idle | Stage::ChoosingProject | Stage::Unsaved(_) | Stage::Recovering(_) => {}
        }
        self.follow(desk, next, None);
    }

    pub(super) fn save(&self, desk: &D, goal: Goal) {
        let Some(document) = desk.document() else {
            return;
        };
        let asks = match &goal {
            Goal::Own => self.file.borrow().path().is_none(),
            Goal::Ask => true,
            Goal::To(_) => false,
        };
        let mut stage = self.stage.borrow_mut();
        match &mut *stage {
            Stage::Saving(running) => {
                let (goal, earlier) = match running.waiting.take() {
                    Some(before) => before.merged_with(goal),
                    None => (goal, None),
                };
                running.waiting = Some(Waiting {
                    document,
                    goal,
                    earlier,
                });
                return;
            }
            Stage::ChoosingFile(save) if asks => {
                save.document = document;
                return;
            }
            _ if asks && desk.has_open_dialog() => {
                desk.say(Said::Note, DIALOG_OPEN.to_owned());
                return;
            }
            _ => {}
        }
        let is_new_action = matches!(*stage, Stage::Opening(_) | Stage::Recovering(_));
        drop(stage);
        if is_new_action {
            self.leave_offers();
        }
        let before = self.stage.replace(Stage::Idle);
        let (next, earlier) = match before {
            Stage::Opening(source) => {
                desk.cancel_reading();
                (None, Some((Said::Note, cancelled(&source))))
            }
            Stage::Unsaved(next) => (Some(next), None),
            Stage::ChoosingFile(save) => {
                (save.next, Some(joined(save.earlier, Said::Note, DROPPED)))
            }
            Stage::Replacing {
                save, destination, ..
            } => {
                let path = &destination.path;
                let earlier = if self.aims_at(&goal, path) {
                    save.earlier
                } else {
                    Some(joined(save.earlier, Said::Note, &not_replaced(path)))
                };
                (save.next, earlier)
            }
            Stage::Idle | Stage::ChoosingProject | Stage::Recovering(_) | Stage::Saving(_) => {
                (None, None)
            }
        };
        desk.say(Said::Nothing, String::new());
        let save = Save {
            document,
            next,
            earlier,
        };
        self.start(desk, save, goal);
    }

    pub(super) fn choose_project(&self, desk: &D, chosen: Option<PathBuf>) {
        let waits = matches!(*self.stage.borrow(), Stage::ChoosingProject);
        match chosen {
            Some(path) if waits => self.follow(desk, Next::Open(Source::File(path)), None),
            None if waits => {
                self.stage.replace(Stage::Idle);
                desk.say(Said::Note, NOTHING_CHOSEN.to_owned());
            }
            Some(_) => desk.say(Said::Note, LATE_ANSWER.to_owned()),
            None => {}
        }
    }

    pub(super) fn choose_file(&self, desk: &D, chosen: Option<Destination>) {
        match (self.stage.replace(Stage::Idle), chosen) {
            (Stage::ChoosingFile(save), Some(destination)) => {
                self.start(desk, save, Goal::To(destination));
            }
            (Stage::ChoosingFile(save), None) => {
                self.stop(desk, save, Said::Note, NOTHING_CHOSEN);
            }
            (stage, chosen) => {
                self.stage.replace(stage);
                if chosen.is_some() {
                    desk.say(Said::Note, LATE_ANSWER.to_owned());
                }
            }
        }
    }

    pub(super) fn discard(&self, desk: &D) {
        match self.stage.replace(Stage::Idle) {
            Stage::Unsaved(next) => {
                desk.say(Said::Nothing, String::new());
                self.complete(desk, next, None);
            }
            Stage::Saving(mut running) if running.leaving == Leaving::Asked => {
                running.save.next = None;
                running.waiting = None;
                running.progress = Progress::Cancelling;
                running.leaving = Leaving::Unasked;
                self.stage.replace(Stage::Saving(running));
                desk.abandon_writing();
                desk.close();
            }
            stage => {
                self.stage.replace(stage);
            }
        }
    }

    pub(super) fn replace(&self, desk: &D) {
        match self.stage.replace(Stage::Idle) {
            Stage::Replacing {
                save, destination, ..
            } => self.start(desk, save, Goal::To(destination)),
            stage => {
                self.stage.replace(stage);
            }
        }
    }

    pub(super) fn keep(&self, desk: &D) {
        match self.stage.replace(Stage::Idle) {
            Stage::Replacing {
                save, destination, ..
            } => {
                let (said, text) = kept(desk, save.earlier, &destination.path);
                match save.next {
                    Some(next) => self.go_on(desk, next, said, text),
                    None => desk.say(said, text),
                }
            }
            stage => {
                self.stage.replace(stage);
            }
        }
    }

    pub(super) fn receive_told(&self, desk: &D, told: Told) {
        match told {
            Told::Looked {
                offers,
                unusable,
                result,
            } => {
                self.unusable_copies.replace(unusable);
                self.found_offers.set(offers.len());
                self.offers.borrow_mut().extend(offers);
                if let Err(reason) = result {
                    let text = format!("Escher cannot look for recovery copies: {reason}.");
                    desk.say(Said::Problem, text);
                }
            }
            Told::Copied { order, result } => self.keeper.copied(order, result),
            Told::CleanedUp(result) => {
                self.left_copy.replace(result.err());
            }
        }
    }

    pub(super) fn recover(&self, desk: &D) {
        if self.is_recovering() {
            let offer = self.offers.borrow_mut().pop_front();
            let next = offer.map(|offer| Next::Open(Source::Copy(offer)));
            self.stage.replace(Stage::Idle);
            desk.say(Said::Nothing, String::new());
            if let Some(next) = next {
                self.follow(desk, next, None);
            }
        }
    }

    pub(super) fn delete_offer(&self, desk: &D) {
        if let Some(offer) = self.answer_offer() {
            desk.delete_copy(offer.number);
        }
    }

    pub(super) fn answer_offer(&self) -> Option<Offer> {
        if !self.is_recovering() {
            return None;
        }
        let mut offers = self.offers.borrow_mut();
        let offer = offers.pop_front();
        self.stage.replace(if offers.is_empty() {
            Stage::Idle
        } else {
            Stage::Recovering(None)
        });
        offer
    }

    fn is_recovering(&self) -> bool {
        matches!(*self.stage.borrow(), Stage::Recovering(_))
    }

    pub(super) fn wait_ended(&self, desk: &D) {
        self.keeper.wait_ended(desk, self.file());
    }

    pub(super) fn follow_changes(&self, desk: &D) {
        self.withdraw_needless_question(desk);
        self.keeper.follow(desk);
        if self.can_ask_about_an_offer(desk) {
            self.stage.replace(Stage::Recovering(None));
            desk.show_question();
        }
    }

    fn withdraw_needless_question(&self, desk: &D) {
        if desk.has_unsaved_work() {
            return;
        }
        match self.stage.replace(Stage::Idle) {
            Stage::Unsaved(next) if next.copy().is_some() => self.complete(desk, next, None),
            Stage::Unsaved(_) => desk.say(Said::Saved, NOTHING_UNSAVED.to_owned()),
            stage => {
                self.stage.replace(stage);
            }
        }
    }

    pub(super) fn withdraw_question(&self, desk: &D) {
        match self.stage.replace(Stage::Idle) {
            Stage::Unsaved(next) => self.offer_again(next.into_offer()),
            Stage::Recovering(_) => self.offers.borrow_mut().clear(),
            Stage::Saving(mut running) => {
                running.leaving = Leaving::Unasked;
                self.stage.replace(Stage::Saving(running));
            }
            Stage::Replacing {
                save, destination, ..
            } => {
                let (said, text) = kept(desk, save.earlier, &destination.path);
                desk.say(said, text);
            }
            stage => {
                self.stage.replace(stage);
            }
        }
    }

    pub(super) fn cancel(&self, desk: &D) {
        match self.stage.replace(Stage::Idle) {
            Stage::Opening(source) => {
                desk.cancel_reading();
                desk.say(Said::Note, cancelled(&source));
                self.offer_again(Next::<D>::Open(source).into_offer());
            }
            Stage::Saving(mut running) => {
                desk.cancel_writing();
                running.progress = Progress::Cancelling;
                if let Some(waiting) = running.waiting.take() {
                    let earlier = match (running.save.earlier.take(), waiting.earlier) {
                        (Some((said, text)), Some((_, skipped))) => {
                            Some((said, format!("{text} {skipped}")))
                        }
                        (earlier, skipped) => earlier.or(skipped),
                    };
                    let earlier = joined(earlier, Said::Note, WAITING_CANCELLED);
                    running.save.earlier = Some(earlier);
                }
                self.offer_again(running.save.next.take().and_then(Next::into_offer));
                running.leaving = Leaving::Unasked;
                self.stage.replace(Stage::Saving(running));
            }
            stage => {
                self.stage.replace(stage);
            }
        }
    }

    pub(super) fn opened(&self, desk: &D, result: Result<Box<Ready<D::Contents>>, String>) {
        let source = match self.stage.replace(Stage::Idle) {
            Stage::Opening(source) => source,
            stage => {
                self.stage.replace(stage);
                return;
            }
        };
        match result {
            Ok(ready) => self.follow(desk, Next::Show(ready), None),
            Err(problem) => match source {
                Source::Copy(offer) => {
                    self.offer_again(Some(offer));
                    self.stage.replace(Stage::Recovering(Some(problem)));
                    desk.show_question();
                }
                Source::File(path) => {
                    desk.give_path_back(&path, Purpose::Open);
                    desk.say(Said::Problem, problem);
                }
                Source::Start(_) => desk.say(Said::Problem, problem),
            },
        }
    }

    pub(super) fn saved(&self, desk: &D, saved: Saved) {
        let running = match self.stage.replace(Stage::Idle) {
            Stage::Saving(running) => running,
            stage => {
                self.stage.replace(stage);
                return;
            }
        };
        let Running {
            save,
            destination,
            waiting,
            progress,
            ..
        } = running;
        let Saved { kind, result } = saved;
        let result = match (result, progress) {
            (Err(Stop::Exists(_)), Progress::Cancelling) => Err(Stop::Cancelled),
            (result, _) => result,
        };
        let path = &destination.path;
        if matches!(result, Err(Stop::Failed(_))) {
            desk.give_path_back(path, Purpose::Save);
        }
        match (result, waiting) {
            (Ok(file), waiting) => self.complete_save(desk, save, file, waiting),
            (Err(Stop::Exists(file)), None) => {
                self.ask_to_replace(desk, save, destination, kind, file);
            }
            (Err(Stop::Exists(file)), Some(waiting)) if matches!(waiting.goal, Goal::Own) => {
                let document = waiting.document;
                let save = Save { document, ..save };
                self.ask_to_replace(desk, save, destination, kind, file);
            }
            (Err(stop), Some(waiting)) => {
                let is_aimed_here = self.aims_at(&waiting.goal, path);
                let (said, text) = failure(path, stop);
                if matches!(waiting.goal, Goal::Own) && !is_aimed_here {
                    self.stop(desk, save, said, &format!("{text} {NOT_SAVED}"));
                } else {
                    let earlier = if is_aimed_here {
                        save.earlier
                    } else {
                        Some(joined(save.earlier, said, &text))
                    };
                    self.start_waiting(desk, waiting, save.next, earlier);
                }
            }
            (Err(stop), None) => {
                let (said, text) = failure(path, stop);
                self.stop(desk, save, said, &text);
            }
        }
    }

    fn aims_at(&self, goal: &Goal, path: &Path) -> bool {
        match goal {
            Goal::Own => self.file().as_deref() == Some(path),
            Goal::Ask => false,
            Goal::To(destination) => destination.path == path,
        }
    }

    fn start_waiting(
        &self,
        desk: &D,
        waiting: Waiting<D>,
        next: Option<Next<D>>,
        earlier: Option<(Said, String)>,
    ) {
        let Waiting {
            document,
            goal,
            earlier: skipped,
        } = waiting;
        let earlier = match skipped {
            Some((said, text)) => Some(joined(earlier, said, &text)),
            None => earlier,
        };
        let save = Save {
            document,
            next,
            earlier,
        };
        self.start(desk, save, goal);
    }

    fn complete_save(
        &self,
        desk: &D,
        save: Save<D>,
        file: ProjectFile,
        waiting: Option<Waiting<D>>,
    ) {
        let Save {
            document,
            next,
            earlier,
        } = save;
        desk.mark_saved(document);
        let next = next.map(Next::read_again);
        let (said, text) = joined(
            earlier.clone(),
            Said::Saved,
            &saved_in(&shown_name(&file.path), &file.path),
        );
        self.file.replace(OwnFile::Known(file));
        self.keeper.saved(desk, self.file());
        match (waiting, next) {
            (Some(waiting), next) => {
                desk.say(said, text);
                self.start_waiting(desk, waiting, next, earlier);
            }
            (None, Some(next)) => self.go_on(desk, next, said, text),
            (None, None) => desk.say(said, text),
        }
    }

    fn start(&self, desk: &D, save: Save<D>, goal: Goal) {
        let own = self.file.borrow().clone();
        let destination = match (goal, own) {
            (Goal::To(destination), _) => destination,
            (Goal::Own, OwnFile::Known(ProjectFile { path, real, stamp })) => Destination {
                path,
                agreement: Agreement::Unchanged { file: real, stamp },
            },
            (Goal::Own, OwnFile::Recovered(path)) => Destination::unagreed(path),
            (Goal::Own, OwnFile::None) | (Goal::Ask, _) => {
                if desk.has_open_dialog() {
                    self.stop(desk, save, Said::Note, DIALOG_OPEN);
                } else {
                    self.stage.replace(Stage::ChoosingFile(save));
                    desk.ask_for_file(Purpose::Save);
                }
                return;
            }
        };
        match desk.write(&save.document, destination.clone()) {
            Ok(()) => {
                self.stage.replace(Stage::Saving(Running {
                    save,
                    destination,
                    waiting: None,
                    progress: Progress::Writing,
                    leaving: Leaving::Unasked,
                }));
            }
            Err(reason) => {
                desk.give_path_back(&destination.path, Purpose::Save);
                let text = not_saved(&destination.path, &reason);
                self.stop(desk, save, Said::Problem, &text);
            }
        }
    }

    fn stop(&self, desk: &D, save: Save<D>, said: Said, text: &str) {
        let (said, text) = joined(save.earlier, said, text);
        desk.say(said, text.clone());
        match save.next {
            Some(next @ (Next::Show(_) | Next::Close)) if desk.has_unsaved_work() => {
                self.ask_about_unsaved(desk, next);
            }
            Some(next) if next.copy().is_some() => {
                self.complete(desk, next, Some((said, text)));
            }
            _ => {}
        }
    }

    fn go_on(&self, desk: &D, next: Next<D>, said: Said, text: String) {
        desk.say(said, text.clone());
        let hides_the_problem = said == Said::Problem && matches!(next, Next::Close);
        if !hides_the_problem || desk.has_unsaved_work() {
            self.follow(desk, next, Some((said, text)));
        }
    }

    fn ask_about_unsaved(&self, desk: &D, next: Next<D>) {
        self.stage.replace(Stage::Unsaved(next));
        desk.show_question();
    }

    fn ask_to_replace(
        &self,
        desk: &D,
        save: Save<D>,
        Destination { path, agreement }: Destination,
        kind: PathKind,
        file: PathBuf,
    ) {
        let name = shown_name(&path);
        let text = match (agreement, kind) {
            (Agreement::Unchanged { .. }, PathKind::File) => {
                format!("Another program has changed {name}. Replace it?")
            }
            (Agreement::Unchanged { .. }, PathKind::Link) => format!(
                "Another program has changed {}, the file behind the link {name}. Replace it?",
                readable(file.as_os_str())
            ),
            (Agreement::None | Agreement::File(_), _) => question(&name, kind, &file),
        };
        let destination = Destination {
            path,
            agreement: Agreement::File(file),
        };
        self.stage.replace(Stage::Replacing {
            save,
            destination,
            text,
        });
        desk.show_question();
    }

    fn follow(&self, desk: &D, next: Next<D>, earlier: Option<(Said, String)>) {
        match next {
            next @ (Next::Show(_) | Next::Close) if desk.has_unsaved_work() => {
                self.ask_about_unsaved(desk, next);
            }
            next => self.complete(desk, next, earlier),
        }
    }

    fn complete(&self, desk: &D, next: Next<D>, earlier: Option<(Said, String)>) {
        match next {
            Next::ChooseProject if desk.has_open_dialog() => {
                let (said, text) = joined(earlier, Said::Note, DIALOG_OPEN);
                desk.say(said, text);
            }
            Next::ChooseProject => {
                self.stage.replace(Stage::ChoosingProject);
                desk.ask_for_file(Purpose::Open);
            }
            Next::Open(source) => {
                self.stage.replace(Stage::Opening(source.clone()));
                desk.read(source);
            }
            Next::Show(ready) => {
                let Ready { contents, origin } = *ready;
                let is_complete = desk.is_complete(&contents);
                self.file.replace(if is_complete {
                    OwnFile::of(&origin)
                } else {
                    OwnFile::None
                });
                let copy = origin.copy();
                if copy.is_some() {
                    self.offers.borrow_mut().clear();
                }
                desk.show_project(
                    contents,
                    match copy {
                        Some(_) => Standing::Recovered,
                        None => Standing::Saved,
                    },
                );
                let without_file = match copy {
                    Some(number) if is_complete => {
                        self.keeper.recovered(desk, number);
                        None
                    }
                    Some(_) => {
                        self.keeper.write_at_once(desk, None);
                        Some(RECOVERED_WITHOUT_FILE)
                    }
                    None => (!is_complete).then_some(OPENED_WITHOUT_FILE),
                };
                if let Some(text) = without_file {
                    let (said, text) = joined(earlier, Said::Note, text);
                    desk.say(said, text);
                }
            }
            Next::Close => {
                self.keeper.remove(desk);
                desk.close();
            }
        }
    }
}

impl<D: Desk> Waiting<D> {
    fn merged_with(self, newer: Goal) -> (Goal, Option<(Said, String)>) {
        let is_same = match (&self.goal, &newer) {
            (_, Goal::Own) => return (self.goal, self.earlier),
            (Goal::Ask, Goal::Ask) => true,
            (Goal::To(before), Goal::To(now)) => before.path == now.path,
            (Goal::Own | Goal::Ask, Goal::To(_)) | (Goal::Own | Goal::To(_), Goal::Ask) => false,
        };
        let skipped = (!is_same).then(|| (Said::Problem, SKIPPED.to_owned()));
        (newer, self.earlier.or(skipped))
    }
}

fn not_replaced(path: &Path) -> String {
    format!("{} was not replaced.", shown_name(path))
}

fn kept<D: Desk>(desk: &D, earlier: Option<(Said, String)>, path: &Path) -> (Said, String) {
    let text = not_replaced(path);
    let text = if desk.has_unsaved_work() {
        format!("{text} {NOT_SAVED}")
    } else {
        text
    };
    joined(earlier, Said::Note, &text)
}

fn cancelled(source: &Source) -> String {
    format!("Opening {} was cancelled.", source.name())
}

fn joined(earlier: Option<(Said, String)>, said: Said, text: &str) -> (Said, String) {
    match earlier {
        None => (said, text.to_owned()),
        Some((before, earlier)) => (before.max(said), format!("{earlier} {text}")),
    }
}

fn failure(path: &Path, stop: Stop) -> (Said, String) {
    let name = shown_name(path);
    match stop {
        Stop::Cancelled => (
            Said::Note,
            format!("Saving cancelled. {name} was not written."),
        ),
        Stop::Exists(_) => (Said::Problem, not_replaced(path)),
        Stop::Failed(reason) => (Said::Problem, not_saved(path, &reason)),
    }
}

#[cfg(test)]
mod tests {
    use core::cell::{Cell, RefCell};
    use std::collections::{BTreeMap, BTreeSet, VecDeque};
    use std::path::{Path, PathBuf};

    use proptest::prelude::*;

    use super::{
        DIALOG_OPEN, DROPPED, Desk, Goal, LEAVE, LEAVE_WITH_COPY, NOT_SAVED, NOTHING_CHOSEN,
        NOTHING_UNSAVED, Next, OwnFile, Purpose, RECOVERED_WITHOUT_FILE, SKIPPED, Said, Stage,
        WAITING_CANCELLED, Work,
    };
    use crate::files::shown_name;
    use crate::project::{Origin, ProjectFile, Ready, Saved, Source};
    use crate::recovery::{Offer, Order, Told};
    use crate::save::{Agreement, Destination, PathKind, Stamp, Stop, saved_in};
    use crate::session::Standing;
    use crate::ui::{ProjectQuestion, ProjectWork};

    const EVENTS: [Event; 37] = [
        Event::Edit,
        Event::Undo,
        Event::New,
        Event::Open("/fish"),
        Event::Open("/link-to-fish"),
        Event::Open("/bird"),
        Event::Open("/half"),
        Event::AskToOpen,
        Event::Save,
        Event::SaveAs("/fish"),
        Event::SaveAs("/link-to-fish"),
        Event::SaveAs("/bird"),
        Event::AskToSave,
        Event::Close,
        Event::Discard,
        Event::Replace,
        Event::Keep,
        Event::Withdraw,
        Event::Cancel,
        Event::EndWriting,
        Event::EndWritingBeforeCancel,
        Event::FailWriting,
        Event::EndReading,
        Event::FailReading,
        Event::Choose(Some("/fish")),
        Event::Choose(None),
        Event::RefuseWriting,
        Event::EndWait,
        Event::EndCopy,
        Event::FailCopy,
        Event::FailRemoval,
        Event::StartCopy,
        Event::Offer,
        Event::Recover,
        Event::Delete,
        Event::NotNow,
        Event::Crash,
    ];

    const LATE_EVENTS: [Event; 12] = [
        Event::Edit,
        Event::Undo,
        Event::EndWait,
        Event::SaveAs("/fish"),
        Event::EndWriting,
        Event::StartCopy,
        Event::EndCopyUnread,
        Event::FailCopyUnread,
        Event::FailRemoval,
        Event::Read,
        Event::Recover,
        Event::Delete,
    ];

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Event {
        Edit,
        Undo,
        New,
        Open(&'static str),
        AskToOpen,
        Save,
        SaveAs(&'static str),
        AskToSave,
        Close,
        Discard,
        Replace,
        Keep,
        Withdraw,
        Cancel,
        EndWriting,
        EndWritingBeforeCancel,
        FailWriting,
        EndReading,
        FailReading,
        Choose(Option<&'static str>),
        ChangeByAnother(&'static str),
        RefuseWriting,
        EndWait,
        EndCopy,
        FailCopy,
        FailRemoval,
        StartCopy,
        EndCopyUnread,
        FailCopyUnread,
        Read,
        RefuseCopy,
        StartPicture,
        EndPicture,
        Offer,
        Recover,
        Delete,
        NotNow,
        Crash,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Kept {
        document: u32,
        path: Option<PathBuf>,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Job {
        Write(Order, Kept),
        Remove,
        Adopt(u32),
        Delete(u32),
        CleanUp,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Fails {
        Nothing,
        Write,
        Removal,
    }

    #[derive(Debug)]
    struct Writing {
        document: u32,
        destination: Destination,
        is_cancelled: bool,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Target {
        Own,
        Asked,
        File(PathBuf),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Place {
        First,
        Waiting,
        Skipped,
        Cancelled,
    }

    #[derive(Debug)]
    struct Promise {
        document: u32,
        target: Target,
        place: Place,
    }

    #[derive(Debug, Default)]
    struct World {
        present: Cell<u32>,
        saved: Cell<u32>,
        last: Cell<u32>,
        disk: RefCell<BTreeMap<PathBuf, u32>>,
        foreign: RefCell<BTreeSet<u32>>,
        writing: RefCell<Option<Writing>>,
        reading: RefCell<Option<Source>>,
        dialog: Cell<Option<Purpose>>,
        agreed: RefCell<BTreeSet<PathBuf>>,
        refuses_writing: Cell<bool>,
        is_cancelled: Cell<bool>,
        is_fronted: Cell<bool>,
        given_back: RefCell<Vec<(PathBuf, Purpose)>>,
        file_read: RefCell<Option<PathBuf>>,
        is_discarding: Cell<bool>,
        shown: Cell<Option<u32>>,
        is_closed: Cell<bool>,
        promises: RefCell<Vec<Promise>>,
        said: RefCell<(Said, String)>,
        asked_to_close: Cell<bool>,
        read_after_own_save: Cell<u32>,
        writes: RefCell<Vec<PathBuf>>,
        is_recovered: Cell<bool>,
        waits: Cell<bool>,
        refuses_copy: Cell<bool>,
        copies: RefCell<BTreeMap<u32, Kept>>,
        own_number: Cell<Option<u32>>,
        jobs: RefCell<VecDeque<Job>>,
        running: RefCell<Option<(Order, Kept)>>,
        newest_order: Cell<Order>,
        oldest_wanted: Cell<Order>,
        outdated: RefCell<BTreeSet<u32>>,
        told: RefCell<Vec<Told>>,
        lacks_copy: Cell<bool>,
        lacks_removal: Cell<bool>,
        locked: RefCell<BTreeSet<u32>>,
        offers: Cell<u32>,
        awaits_picture: Cell<bool>,
        documents: Cell<u32>,
        ends_save_after_leaving: Cell<bool>,
    }

    fn real(path: &Path) -> PathBuf {
        PathBuf::from(if path == Path::new("/link-to-fish") {
            "/fish".as_ref()
        } else {
            path
        })
    }

    fn looked(offers: Vec<Offer>) -> Told {
        Told::Looked {
            offers,
            unusable: Vec::new(),
            result: Ok(()),
        }
    }

    impl World {
        fn new_number(&self) -> u32 {
            self.last.set(self.last.get() + 1);
            self.last.get()
        }

        fn own_copy(&self) -> Option<Kept> {
            self.copies.borrow().get(&self.own_number.get()?).cloned()
        }

        fn wanted_number(&self) -> Option<u32> {
            let jobs = self.jobs.borrow();
            jobs.iter()
                .fold(self.own_number.get(), |own, job| match job {
                    Job::Write(..) | Job::Delete(_) | Job::CleanUp => own,
                    Job::Remove => None,
                    Job::Adopt(number) => Some(*number),
                })
        }

        fn wanted_copy(&self) -> Option<Kept> {
            self.copies.borrow().get(&self.wanted_number()?).cloned()
        }

        fn wanted_writes(&self) -> Vec<Kept> {
            let running = self.running.borrow().clone();
            let jobs = self.jobs.borrow();
            let waiting = jobs.iter().filter_map(|job| match job {
                Job::Write(order, kept) => Some((*order, kept.clone())),
                Job::Remove | Job::Adopt(_) | Job::Delete(_) | Job::CleanUp => None,
            });
            running
                .into_iter()
                .chain(waiting)
                .filter(|(order, _)| *order >= self.oldest_wanted.get())
                .map(|(_, kept)| kept)
                .collect()
        }

        fn is_removed(&self) -> bool {
            self.wanted_copy().is_none() && self.wanted_writes().is_empty()
        }

        fn has_copy_of_the_work(&self) -> bool {
            let mut kept = self.wanted_copy().into_iter().chain(self.wanted_writes());
            kept.any(|kept| kept.document == self.present.get())
        }

        fn has_unread_failure(&self) -> bool {
            self.told.borrow().iter().any(|told| {
                matches!(told, Told::Copied { order, result: Err(_) } if *order == self.newest_order.get())
            })
        }

        fn replace_writes(&self, job: Job) {
            let mut jobs = self.jobs.borrow_mut();
            jobs.retain(|waiting| !matches!(waiting, Job::Write(..)));
            jobs.push_back(job);
        }

        fn start_copy(&self) {
            while self.running.borrow().is_none() {
                let next = self.jobs.borrow().front().cloned();
                match next {
                    Some(Job::Write(order, kept)) => {
                        self.jobs.borrow_mut().pop_front();
                        self.running.replace(Some((order, kept)));
                    }
                    Some(_) => self.run_job(Fails::Nothing),
                    None => return,
                }
            }
        }

        fn run_job(&self, fails: Fails) {
            let running = self.running.take();
            let running = running.map(|(order, kept)| Job::Write(order, kept));
            let Some(job) = running.or_else(|| self.jobs.borrow_mut().pop_front()) else {
                return;
            };
            match job {
                Job::CleanUp => {}
                Job::Write(order, _) if order < self.oldest_wanted.get() => {}
                Job::Write(order, _) if fails == Fails::Write => {
                    let result = Err("the disk is full".to_owned());
                    self.told.borrow_mut().push(Told::Copied { order, result });
                }
                Job::Write(order, kept) => {
                    self.store(kept);
                    let result = Ok(());
                    self.told.borrow_mut().push(Told::Copied { order, result });
                }
                Job::Remove => self.outdated.borrow_mut().extend(self.own_number.take()),
                Job::Adopt(number) => {
                    let own = self.own_number.replace(Some(number));
                    self.outdated.borrow_mut().extend(own);
                }
                Job::Delete(number) => {
                    self.outdated.borrow_mut().insert(number);
                }
            }
            self.clean_up(fails);
        }

        fn clean_up(&self, fails: Fails) {
            if self.outdated.borrow().is_empty() {
                return;
            }
            self.told
                .borrow_mut()
                .push(Told::CleanedUp(if fails == Fails::Removal {
                    Err("its files may not be removed".to_owned())
                } else {
                    let outdated = self.outdated.take();
                    let mut copies = self.copies.borrow_mut();
                    copies.retain(|number, _| !outdated.contains(number));
                    Ok(())
                }));
        }

        fn store(&self, kept: Kept) {
            let own = self.own_number.get();
            let stays = self.own_copy().is_none_or(|own| own.path == kept.path);
            let mut copies = self.copies.borrow_mut();
            let free = (1..100).find(|number| !copies.contains_key(number));
            let number = own.filter(|_| stays).or(free);
            let number = number.expect("a number is free");
            copies.insert(number, kept);
            let left = own.filter(|&own| own != number);
            self.outdated.borrow_mut().extend(left);
            self.own_number.set(Some(number));
        }

        fn run_jobs(&self, fails: Fails) {
            while self.running.borrow().is_some() || !self.jobs.borrow().is_empty() {
                self.run_job(fails);
            }
        }

        fn deliver(&self, work: &Work<Self>) {
            for told in self.told.take() {
                match &told {
                    Told::Copied { order, result } => {
                        if *order == self.newest_order.get() {
                            self.lacks_copy.set(result.is_err());
                        }
                    }
                    Told::CleanedUp(result) => self.lacks_removal.set(result.is_err()),
                    Told::Looked { .. } => {}
                }
                work.receive_told(self, told);
            }
        }

        fn offers(&self) -> Vec<Offer> {
            let copies = self.copies.borrow();
            let left = copies
                .iter()
                .filter(|&(&number, _)| Some(number) != self.own_number.get());
            left.map(|(&number, kept)| Offer {
                number,
                copy: format!("/{number}").into(),
                path: kept.path.clone(),
                written: None,
            })
            .collect()
        }

        fn crash(&mut self) -> Work<Self> {
            let present = self.new_number();
            *self = Self {
                present: Cell::new(present),
                saved: Cell::new(present),
                last: Cell::new(present),
                disk: self.disk.take().into(),
                foreign: self.foreign.take().into(),
                copies: self.copies.take().into(),
                offers: self.offers.clone(),
                ..Self::default()
            };
            let work = Work::default();
            work.receive_told(self, looked(self.offers()));
            work.follow_changes(self);
            self.locked.replace(work.offers_in_use());
            assert_eq!(self.locked.borrow().len(), self.copies.borrow().len());
            work
        }

        fn promise(&self, work: &Work<Self>, goal: &Goal) {
            let (place, waiting) = match &*work.stage.borrow() {
                Stage::Saving(running) => {
                    let waiting = running.waiting.as_ref().map(|save| save.goal.clone());
                    (Place::Waiting, waiting)
                }
                _ => (Place::First, None),
            };
            let is_second = waiting.is_some();
            let goal = match (waiting, goal) {
                (Some(waiting), Goal::Own) => waiting,
                (_, goal) => goal.clone(),
            };
            let new_file = match &*work.stage.borrow() {
                Stage::Saving(running) => {
                    let path = running.destination.path.clone();
                    (work.file().as_ref() != Some(&path)).then_some(path)
                }
                _ => None,
            };
            let target = match goal {
                Goal::Own => new_file.map_or(Target::Own, Target::File),
                Goal::Ask => Target::Asked,
                Goal::To(destination) => Target::File(destination.path),
            };
            let mut promises = self.promises.borrow_mut();
            for promise in promises.iter_mut().filter(|_| is_second) {
                if promise.place == Place::Waiting && promise.target != target {
                    promise.place = Place::Skipped;
                }
            }
            promises.push(Promise {
                document: self.present.get(),
                target,
                place,
            });
        }

        fn keep_promises_to(&self, path: &Path, document: u32) {
            let mut promises = self.promises.borrow_mut();
            let newest = promises
                .iter()
                .rposition(|promise| promise.document == document);
            let mut place = 0;
            promises.retain(|promise| {
                let is_included = newest.is_some_and(|newest| place <= newest);
                place += 1;
                let is_kept = match &promise.target {
                    Target::Own | Target::Asked => true,
                    Target::File(file) => real(file) == real(path),
                };
                !(is_included && is_kept)
            });
        }

        fn end_promises_by_text(&self, own: Option<&Path>) {
            let (said, text) = &*self.said.borrow();
            if !matches!(said, Said::Note | Said::Problem) {
                return;
            }
            self.asked_to_close.set(false);
            let mut promises = self.promises.borrow_mut();
            promises.retain(|promise| match promise.place {
                Place::First | Place::Waiting => true,
                Place::Cancelled => !text.contains(WAITING_CANCELLED),
                Place::Skipped => !text.contains(SKIPPED),
            });
            let says_unsaved = text.contains(NOT_SAVED) || text.contains(DROPPED);
            let is_answered = says_unsaved || !self.has_unsaved_work();
            let lacks_file = [NOTHING_CHOSEN, DIALOG_OPEN, DROPPED]
                .iter()
                .any(|reason| text.contains(reason));
            promises.retain(|promise| match &promise.target {
                Target::Asked => !lacks_file,
                Target::Own => {
                    let is_named = own.is_some_and(|own| text.contains(&shown_name(own)));
                    !(is_named || is_answered || (own.is_none() && lacks_file))
                }
                Target::File(path) => !text.contains(&shown_name(path)),
            });
        }

        fn written(&self, writing: Writing) -> Result<ProjectFile, Stop> {
            let Writing {
                document,
                destination: Destination { path, agreement },
                is_cancelled,
            } = writing;
            let real = real(&path);
            let mut disk = self.disk.borrow_mut();
            if let Some(&content) = disk.get(&real) {
                if !agreement.covers(&real, Stamp::of_length(content.into())) {
                    return Err(Stop::Exists(real));
                }
                if is_cancelled {
                    return Err(Stop::Cancelled);
                }
                if let Agreement::File(file) = agreement {
                    assert!(self.agreed.borrow_mut().remove(&file), "nobody agreed");
                }
            }
            if is_cancelled {
                return Err(Stop::Cancelled);
            }
            self.keep_promises_to(&path, document);
            disk.insert(real.clone(), document);
            self.writes.borrow_mut().push(real.clone());
            Ok(ProjectFile {
                path,
                real,
                stamp: Stamp::of_length(document.into()),
            })
        }
    }

    impl Desk for World {
        type Document = u32;
        type Contents = u32;

        fn document(&self) -> Option<u32> {
            self.documents.set(self.documents.get() + 1);
            Some(self.present.get())
        }

        fn has_unsaved_work(&self) -> bool {
            self.has_unsaved_changes() || self.awaits_picture.get()
        }

        fn has_unsaved_changes(&self) -> bool {
            self.is_recovered.get() || self.present != self.saved
        }

        fn has_same_work(&self, document: &u32) -> bool {
            self.present.get() == *document
        }

        fn mark_saved(&self, document: u32) {
            self.is_recovered.set(false);
            self.saved.set(document);
        }

        fn is_complete(&self, _: &u32) -> bool {
            self.file_read.borrow().as_deref() != Some(Path::new("/half"))
        }

        fn show_project(&self, contents: u32, standing: Standing) {
            assert!(
                !self.has_unsaved_work() || self.is_discarding.get(),
                "work was lost"
            );
            self.awaits_picture.set(false);
            self.present.set(contents);
            self.saved.set(contents);
            self.shown.set(Some(contents));
            self.is_recovered.set(standing == Standing::Recovered);
        }

        fn has_open_dialog(&self) -> bool {
            self.dialog.get().is_some()
        }

        fn ask_for_file(&self, purpose: Purpose) {
            assert_eq!(self.dialog.replace(Some(purpose)), None);
        }

        fn write(&self, &document: &u32, destination: Destination) -> Result<(), String> {
            assert!(!self.is_cancelled.get(), "a cancelled save was started");
            if self.refuses_writing.take() {
                return Err("it is too large".to_owned());
            }
            let writing = Writing {
                document,
                destination,
                is_cancelled: false,
            };
            assert!(self.writing.replace(Some(writing)).is_none());
            Ok(())
        }

        fn cancel_writing(&self) {
            let mut writing = self.writing.borrow_mut();
            writing.as_mut().expect("a save runs").is_cancelled = true;
        }

        fn read(&self, source: Source) {
            if let Source::File(path) = &source
                && self.writes.borrow().contains(&real(path))
            {
                self.read_after_own_save
                    .set(self.read_after_own_save.get() + 1);
            }
            assert!(self.reading.replace(Some(source)).is_none());
        }

        fn cancel_reading(&self) {
            assert!(self.reading.take().is_some());
        }

        fn abandon_writing(&self) {
            self.cancel_writing();
        }

        fn give_path_back(&self, path: &Path, purpose: Purpose) {
            let given = (path.to_owned(), purpose);
            self.given_back.borrow_mut().push(given);
        }

        fn say(&self, said: Said, text: String) {
            if matches!(said, Said::Note | Said::Problem) {
                assert_ne!(text, "");
            }
            self.said.replace((said, text));
        }

        fn show_question(&self) {
            self.is_fronted.set(true);
        }

        fn close(&self) {
            assert!(
                !self.has_unsaved_work() || self.is_discarding.get(),
                "work was lost"
            );
            self.is_closed.set(true);
        }

        fn start_wait(&self) {
            assert!(!self.waits.replace(true));
        }

        fn clean_up_copies(&self) {
            self.jobs.borrow_mut().push_back(Job::CleanUp);
        }

        fn end_wait(&self) {
            assert!(self.waits.replace(false));
        }

        fn write_copy(
            &self,
            order: Order,
            &document: &u32,
            path: Option<PathBuf>,
        ) -> Result<(), String> {
            assert!(order > self.newest_order.replace(order));
            if self.refuses_copy.take() {
                self.lacks_copy.set(true);
                return Err("it is too large".to_owned());
            }
            self.replace_writes(Job::Write(order, Kept { document, path }));
            Ok(())
        }

        fn remove_copy(&self, order: Order) {
            assert!(order > self.newest_order.replace(order));
            self.oldest_wanted.set(order);
            self.lacks_copy.set(false);
            self.replace_writes(Job::Remove);
        }

        fn adopt_copy(&self, order: Order, number: u32) {
            assert!(
                self.locked.borrow().contains(&number),
                "the lock was given up"
            );
            assert!(order > self.newest_order.replace(order));
            self.oldest_wanted.set(order);
            self.lacks_copy.set(false);
            self.replace_writes(Job::Adopt(number));
        }

        fn delete_copy(&self, number: u32) {
            assert!(
                self.locked.borrow().contains(&number),
                "the lock was given up"
            );
            self.jobs.borrow_mut().push_back(Job::Delete(number));
        }
    }

    fn act(world: &World, work: &Work<World>, event: Event) {
        world.is_discarding.set(event == Event::Discard);
        world.shown.set(None);
        world.said.take();
        world.is_fronted.set(false);
        let asked = work.shown().question;
        let disk = world.disk.borrow().clone();
        let save = |goal| {
            world.promise(work, &goal);
            world.is_cancelled.set(false);
            work.save(world, goal);
        };
        let go_to = |next| {
            world.writes.borrow_mut().clear();
            world.asked_to_close.set(matches!(next, Next::Close));
            work.go_to(world, next);
        };
        match event {
            Event::Edit => world.present.set(world.new_number()),
            Event::Undo => world.present.set(world.saved.get()),
            Event::New => go_to(Next::Open(Source::Start("*642"))),
            Event::Open(path) => go_to(Next::Open(Source::File(path.into()))),
            Event::AskToOpen => go_to(Next::ChooseProject),
            Event::Save => save(Goal::Own),
            Event::SaveAs(path) => save(Goal::To(Destination::unagreed(path.into()))),
            Event::AskToSave => save(Goal::Ask),
            Event::Close => go_to(Next::Close),
            Event::Discard => {
                work.discard(world);
                assert_ne!(work.shown().question, ProjectQuestion::Unsaved);
            }
            Event::Replace => {
                if let Stage::Replacing { destination, .. } = &*work.stage.borrow() {
                    world.agreed.borrow_mut().insert(real(&destination.path));
                }
                work.replace(world);
            }
            Event::Keep => work.keep(world),
            Event::Withdraw if work.shown().question != ProjectQuestion::None => {
                world.asked_to_close.set(false);
                work.withdraw_question(world);
                assert_eq!(work.shown().question, ProjectQuestion::None);
            }
            Event::Cancel if work.shown().work != ProjectWork::None => {
                world.asked_to_close.set(false);
                world.is_cancelled.set(true);
                for promise in &mut *world.promises.borrow_mut() {
                    if promise.place == Place::Waiting {
                        promise.place = Place::Cancelled;
                    }
                }
                work.cancel(world);
            }
            Event::Withdraw | Event::Cancel => {}
            Event::EndWriting | Event::EndWritingBeforeCancel | Event::FailWriting => {
                end_writing(world, work, event);
            }
            Event::EndReading | Event::FailReading => {
                let Some(source) = world.reading.take() else {
                    return;
                };
                work.opened(world, read(world, source, event));
            }
            Event::Choose(path) => choose(world, work, path),
            Event::RefuseWriting => world.refuses_writing.set(true),
            Event::EndWait => {
                if world.waits.take() {
                    work.wait_ended(world);
                }
            }
            Event::EndCopy
            | Event::FailCopy
            | Event::FailRemoval
            | Event::StartCopy
            | Event::EndCopyUnread
            | Event::FailCopyUnread
            | Event::Read => run_thread(world, work, event),
            Event::StartPicture => world.awaits_picture.set(true),
            Event::EndPicture => world.awaits_picture.set(false),
            Event::RefuseCopy => world.refuses_copy.set(true),
            Event::Offer => offer(world, work),
            Event::Recover => work.recover(world),
            Event::Delete => work.delete_offer(world),
            Event::NotNow => drop(work.answer_offer()),
            Event::Crash => panic!("a crash needs a new window"),
            Event::ChangeByAnother(path) => {
                let content = world.new_number();
                world.foreign.borrow_mut().insert(content);
                world.disk.borrow_mut().insert(path.into(), content);
            }
        }
        assert!(changes_a_file(event) || disk == *world.disk.borrow());
        finish(world, work, asked);
    }

    fn end_writing(world: &World, work: &Work<World>, event: Event) {
        let Some(mut writing) = world.writing.take() else {
            return;
        };
        let was_cancelled = writing.is_cancelled;
        writing.is_cancelled &= event == Event::EndWriting;
        let result = if event == Event::FailWriting {
            Err(Stop::Failed("the disk is full".to_owned()))
        } else {
            world.written(writing)
        };
        let kind = PathKind::File;
        work.saved(world, Saved { kind, result });
        let asks = work.shown().question == ProjectQuestion::Replace;
        assert!(!(was_cancelled && asks), "a cancelled save asks");
        assert!(
            !world.is_closed.get() || world.said.borrow().0 != Said::Problem,
            "the window closed on a problem"
        );
    }

    fn run_thread(world: &World, work: &Work<World>, event: Event) {
        match event {
            Event::EndCopy => world.run_jobs(Fails::Nothing),
            Event::FailCopy => world.run_jobs(Fails::Write),
            Event::FailRemoval => world.run_jobs(Fails::Removal),
            Event::StartCopy => world.start_copy(),
            Event::EndCopyUnread => {
                world.start_copy();
                world.run_job(Fails::Nothing);
            }
            Event::FailCopyUnread => {
                world.start_copy();
                world.run_job(Fails::Write);
            }
            _ => {}
        }
        if matches!(
            event,
            Event::EndCopy | Event::FailCopy | Event::FailRemoval | Event::Read
        ) {
            world.deliver(work);
        }
    }

    fn close(world: &World, work: &Work<World>, asked: ProjectQuestion) {
        let leaves = asked == ProjectQuestion::Leave;
        assert!(leaves || world.is_removed());
        if leaves && let Some(writing) = world.writing.take() {
            assert!(writing.is_cancelled);
            let is_cancelled = !world.ends_save_after_leaving.get();
            let result = world.written(Writing {
                is_cancelled,
                ..writing
            });
            let kind = PathKind::File;
            work.saved(world, Saved { kind, result });
        }
        work.follow_changes(world);
        let keeps = !world.is_removed();
        assert!(!keeps || (leaves && world.has_unsaved_changes()));
        world.run_jobs(Fails::Nothing);
        world.clean_up(Fails::Nothing);
        world.deliver(work);
        assert_eq!(world.own_copy().is_some(), keeps);
        assert!(world.outdated.borrow().is_empty(), "a copy is left");
    }

    fn changes_a_file(event: Event) -> bool {
        matches!(
            event,
            Event::EndWriting | Event::EndWritingBeforeCancel | Event::ChangeByAnother(_)
        )
    }

    fn finish(world: &World, work: &Work<World>, asked: ProjectQuestion) {
        if world.is_closed.get() {
            close(world, work, asked);
        }
        let is_needless = asked == ProjectQuestion::Unsaved && !world.has_unsaved_work();
        work.follow_changes(world);
        if is_needless && work.shown().question != ProjectQuestion::Unsaved {
            world.asked_to_close.set(false);
        }
        world.locked.replace(work.offers_in_use());
        let asks = work.shown().question;
        if asks != asked && asks != ProjectQuestion::None {
            assert!(world.is_fronted.get(), "the question stays hidden");
        }
        if world.shown.get().is_some() {
            let file = world.file_read.take();
            assert_eq!(work.file(), file.filter(|file| file != "/half"));
        }
    }

    fn offer(world: &World, work: &Work<World>) {
        if world.offers.replace(1) == 0 {
            for (number, path) in [(8, "/bird"), (9, "/half")] {
                let document = world.new_number();
                let path = Some(path.into());
                let kept = Kept { document, path };
                world.copies.borrow_mut().insert(number, kept);
            }
            let left = world.offers().into_iter();
            let offers = left.filter(|offer| offer.number > 7).collect();
            work.receive_told(world, looked(offers));
        }
    }

    fn choose(world: &World, work: &Work<World>, path: Option<&str>) {
        match world.dialog.take() {
            Some(Purpose::Open) => work.choose_project(world, path.map(PathBuf::from)),
            Some(Purpose::Save) => {
                let chosen = path.map(|path| {
                    for promise in &mut *world.promises.borrow_mut() {
                        let is_asked = match promise.target {
                            Target::Own => work.file().is_none(),
                            Target::Asked => true,
                            Target::File(_) => false,
                        };
                        if is_asked && matches!(*work.stage.borrow(), Stage::ChoosingFile(_)) {
                            promise.target = Target::File(path.into());
                        }
                    }
                    if matches!(*work.stage.borrow(), Stage::ChoosingFile(_)) {
                        world.agreed.borrow_mut().insert(real(path.as_ref()));
                    }
                    Destination {
                        path: path.into(),
                        agreement: Agreement::File(real(path.as_ref())),
                    }
                });
                work.choose_file(world, chosen);
            }
            None => {}
        }
    }

    fn read(world: &World, source: Source, event: Event) -> Result<Box<Ready<u32>>, String> {
        if event == Event::FailReading {
            return Err("it is damaged".to_owned());
        }
        world.file_read.replace(match &source {
            Source::Start(_) => None,
            Source::File(path) => Some(path.clone()),
            Source::Copy(offer) => offer.path.clone(),
        });
        Ok(Box::new(match source {
            Source::Start(_) => Ready {
                contents: world.new_number(),
                origin: Origin::Start,
            },
            Source::Copy(offer) => {
                assert!(world.locked.borrow().contains(&offer.number));
                let copies = world.copies.borrow();
                Ready {
                    contents: copies.get(&offer.number).expect("the copy exists").document,
                    origin: Origin::Copy(offer),
                }
            }
            Source::File(path) => {
                let real = real(&path);
                let disk = world.disk.borrow();
                let content = disk.get(&real).ok_or("there is no such file")?;
                Ready {
                    contents: *content,
                    origin: Origin::File(ProjectFile {
                        path,
                        real,
                        stamp: Stamp::of_length((*content).into()),
                    }),
                }
            }
        }))
    }

    fn check(world: &World, work: &Work<World>) {
        let shown = work.shown();
        let writes = matches!(shown.work, ProjectWork::Saving | ProjectWork::Cancelling);
        assert_eq!(writes, world.writing.borrow().is_some());
        let reads = shown.work == ProjectWork::Opening;
        assert_eq!(reads, world.reading.borrow().is_some());
        if world.has_unsaved_changes() {
            assert!(
                world.waits.get() || world.has_copy_of_the_work() || world.has_unread_failure(),
                "no copy of the work is kept"
            );
        } else {
            assert!(!world.waits.get(), "a copy of saved work is due");
            assert!(world.is_removed(), "a copy of saved work is left");
        }
        let problem = work.copy_problem();
        assert_eq!(problem.contains("cannot keep"), world.lacks_copy.get());
        assert_eq!(problem.contains("cannot delete"), world.lacks_removal.get());
        if shown.question_text == LEAVE_WITH_COPY {
            assert!(world.wanted_copy().is_some(), "no copy is complete");
        }
        if let OwnFile::Known(file) = &*work.file.borrow() {
            let disk = world.disk.borrow();
            let content = disk.get(&file.real).expect("the file exists");
            assert!(
                *content == world.saved.get() || world.foreign.borrow().contains(content),
                "the window shows an old state of the file as saved"
            );
        }
        world.end_promises_by_text(work.file().as_deref());
        let is_saving = matches!(
            *work.stage.borrow(),
            Stage::Saving(_) | Stage::ChoosingFile(_) | Stage::Replacing { .. }
        );
        assert!(
            is_saving || world.is_closed.get() || world.promises.borrow().is_empty(),
            "a save was dropped: {:?}",
            world.promises
        );
        if matches!(*work.stage.borrow(), Stage::Idle) {
            assert!(
                world.is_closed.get() || !world.asked_to_close.get(),
                "the closing was dropped"
            );
        }
    }

    fn run(events: impl IntoIterator<Item = Event>) -> (World, Work<World>) {
        let (mut world, mut work) = (World::default(), Work::default());
        act(&world, &work, Event::ChangeByAnother("/half"));
        for event in events {
            if event == Event::Crash {
                work = world.crash();
            } else {
                act(&world, &work, event);
            }
            check(&world, &work);
            if world.is_closed.get() {
                break;
            }
        }
        (world, work)
    }

    fn assert_closes_without_an_answer(world: &World, work: &Work<World>) {
        for event in [Event::Close, Event::Close, Event::Discard] {
            if !world.is_closed.get() {
                act(world, work, event);
            }
        }
        assert!(world.is_closed.get(), "the window is trapped");
    }

    #[test]
    fn every_short_sequence_keeps_the_work_and_the_file_in_step() {
        let saved = [Event::SaveAs("/fish"), Event::EndWriting, Event::Edit];
        let starts: [&[Event]; 8] = [
            &[],
            &[Event::Open("/link-to-fish"), Event::EndReading],
            &[Event::Open("/fish"), Event::EndReading, Event::Save],
            &[Event::Save, Event::Edit],
            &[Event::SaveAs("/bird"), Event::Edit, Event::Close],
            &[
                Event::ChangeByAnother("/bird"),
                Event::SaveAs("/bird"),
                Event::Edit,
                Event::Save,
            ],
            &[Event::EndWait, Event::EndCopy, Event::Offer],
            &[Event::Offer, Event::NotNow, Event::Recover],
        ];
        let mut read_after_own_save = 0;
        for start in starts {
            let start = saved.iter().chain(start);
            for number in 0..EVENTS.len().pow(3) {
                let digits = [1, EVENTS.len(), EVENTS.len().pow(2)];
                let events = digits.map(|digit| EVENTS[number / digit % EVENTS.len()]);
                let end = [Event::EndWriting, Event::EndWriting, Event::EndReading];
                let events = start.clone().copied().chain(events).chain(end);
                let (world, work) = run(events);
                read_after_own_save += world.read_after_own_save.get();
                assert_closes_without_an_answer(&world, &work);
            }
        }
        assert!(read_after_own_save > 0);
    }

    #[test]
    fn late_reports_and_single_failures_lose_no_work() {
        for start in [None, Some(Event::Offer)] {
            for number in 0..LATE_EVENTS.len().pow(4) {
                let digits = (0..4).map(|place| LATE_EVENTS.len().pow(place));
                let events = digits.map(|digit| LATE_EVENTS[number / digit % LATE_EVENTS.len()]);
                let events = start
                    .into_iter()
                    .chain([Event::Edit, Event::EndWait])
                    .chain(events);
                let (world, work) = run(events);
                assert_closes_without_an_answer(&world, &work);
            }
        }
    }

    #[test]
    fn file_that_is_saved_before_its_opening_is_read_again() {
        for (own, opened) in [
            ("/fish", "/fish"),
            ("/fish", "/link-to-fish"),
            ("/link-to-fish", "/fish"),
        ] {
            let (world, work) = run([
                Event::SaveAs(own),
                Event::EndWriting,
                Event::Edit,
                Event::Open(opened),
                Event::EndReading,
                Event::Save,
                Event::EndWriting,
            ]);
            assert_eq!(world.read_after_own_save.get(), 1);
            let edited = world.present.get();
            act(&world, &work, Event::EndReading);
            check(&world, &work);
            assert_eq!(world.shown.get(), Some(edited));
            assert_eq!(work.file(), Some(opened.into()));
        }
    }

    #[test]
    fn save_as_asks_before_it_replaces_the_own_file_and_save_does_not() {
        for (event, question) in [
            (Event::Save, ProjectQuestion::None),
            (Event::SaveAs("/fish"), ProjectQuestion::Replace),
        ] {
            let start = [Event::SaveAs("/fish"), Event::EndWriting, Event::Edit];
            let (_, work) = run(start.into_iter().chain([event, Event::EndWriting]));
            assert_eq!(work.shown().question, question, "{event:?}");
        }
    }

    #[test]
    fn waiting_save_as_keeps_its_path_when_a_save_follows() {
        let (world, work) = run([
            Event::SaveAs("/fish"),
            Event::Edit,
            Event::SaveAs("/bird"),
            Event::Edit,
            Event::Save,
            Event::EndWriting,
            Event::EndWriting,
        ]);
        let disk = world.disk.borrow();
        assert_eq!(disk.get(Path::new("/fish")), Some(&0));
        assert_eq!(disk.get(Path::new("/bird")), Some(&world.present.get()));
        assert_eq!(work.file(), Some("/bird".into()));
    }

    fn save_behind_a_save_as(end: &[Event]) -> (World, Work<World>) {
        let start = [
            Event::SaveAs("/fish"),
            Event::EndWriting,
            Event::ChangeByAnother("/bird"),
            Event::Edit,
            Event::SaveAs("/bird"),
            Event::Edit,
            Event::Save,
        ];
        run(start.into_iter().chain(end.iter().copied()))
    }

    #[test]
    fn save_behind_a_save_as_goes_only_to_the_new_file() {
        let (world, work) =
            save_behind_a_save_as(&[Event::EndWriting, Event::Replace, Event::EndWriting]);
        let disk = world.disk.borrow();
        assert_eq!(disk.get(Path::new("/bird")), Some(&world.present.get()));
        assert_eq!(disk.get(Path::new("/fish")), Some(&0));
        assert_eq!(work.file(), Some("/bird".into()));
        let kept = "bird was not replaced. The project was not saved.";
        let failed = "Escher cannot save bird: the disk is full. The project was not saved.";
        for (end, text) in [
            (&[Event::EndWriting, Event::Keep][..], kept),
            (&[Event::FailWriting], failed),
        ] {
            let (world, work) = save_behind_a_save_as(end);
            assert_eq!(world.said.borrow().1, text);
            assert_eq!(world.disk.borrow().get(Path::new("/fish")), Some(&0));
            assert!(world.writing.borrow().is_none() && world.has_unsaved_work());
            assert_eq!(work.file(), Some("/fish".into()));
        }
    }

    #[test]
    fn save_behind_a_save_runs_after_a_failure() {
        let (world, _) = run([
            Event::SaveAs("/fish"),
            Event::EndWriting,
            Event::Edit,
            Event::Save,
            Event::Edit,
            Event::Save,
            Event::FailWriting,
            Event::EndWriting,
        ]);
        let written = world.disk.borrow().get(Path::new("/fish")).copied();
        assert_eq!(written, Some(world.present.get()));
    }

    #[test]
    fn second_closing_offers_to_leave_a_save_that_does_not_end() {
        for cancels in [false, true] {
            let start = [Event::Edit, Event::SaveAs("/fish")];
            let cancel = cancels.then_some(Event::Cancel);
            let closes = [Event::Close, Event::Close];
            let (world, work) = run(start.into_iter().chain(cancel).chain(closes));
            assert_eq!(work.shown().question, ProjectQuestion::Leave);
            act(&world, &work, Event::Withdraw);
            assert_eq!(work.shown().question, ProjectQuestion::None);
            assert!(!world.is_closed.get());
            act(&world, &work, Event::Close);
            act(&world, &work, Event::Discard);
            assert!(world.is_closed.get());
            assert!(world.disk.borrow().get(Path::new("/fish")).is_none());
        }
    }

    #[test]
    fn save_is_left_only_after_the_question() {
        let (world, work) = run([
            Event::Edit,
            Event::SaveAs("/fish"),
            Event::Close,
            Event::Discard,
        ]);
        assert!(!world.is_closed.get());
        assert!(world.writing.borrow().is_some());
        assert_eq!(work.shown().question, ProjectQuestion::None);
    }

    #[test]
    fn path_returns_after_a_failure_and_not_after_a_cancel() {
        let save = Event::SaveAs("/fish");
        let open = Event::Open("/bird");
        for (events, given) in [
            (
                &[save, Event::FailWriting][..],
                Some(("/fish", Purpose::Save)),
            ),
            (
                &[Event::RefuseWriting, save],
                Some(("/fish", Purpose::Save)),
            ),
            (&[open, Event::FailReading], Some(("/bird", Purpose::Open))),
            (&[save, Event::Cancel, Event::EndWriting], None),
            (&[open, Event::Cancel], None),
            (&[save, Event::EndWriting], None),
        ] {
            let (world, _) = run(events.iter().copied());
            let given = given.map(|(path, purpose)| (PathBuf::from(path), purpose));
            assert_eq!(
                world.given_back.borrow().first(),
                given.as_ref(),
                "{events:?}"
            );
        }
    }

    #[test]
    fn question_is_withdrawn_when_nothing_is_unsaved_any_more() {
        let (world, work) = run([Event::Edit, Event::Close]);
        work.withdraw_needless_question(&world);
        assert_eq!(work.shown().question, ProjectQuestion::Unsaved);
        world.present.set(world.saved.get());
        work.withdraw_needless_question(&world);
        assert_eq!(work.shown().question, ProjectQuestion::None);
        assert_eq!(world.said.borrow().1, NOTHING_UNSAVED);
        assert!(!world.is_closed.get());
    }

    #[test]
    fn cancelled_save_does_not_ask_to_replace_a_file() {
        let (world, work) = run([
            Event::ChangeByAnother("/bird"),
            Event::Edit,
            Event::SaveAs("/bird"),
            Event::Cancel,
            Event::EndWriting,
        ]);
        assert_eq!(work.shown().question, ProjectQuestion::None);
        let said = world.said.borrow();
        assert_eq!(said.1, "Saving cancelled. bird was not written.");
    }

    #[test]
    fn closing_goes_on_when_a_file_is_kept_and_nothing_is_unsaved() {
        let (world, _) = run([
            Event::SaveAs("/fish"),
            Event::EndWriting,
            Event::ChangeByAnother("/bird"),
            Event::SaveAs("/bird"),
            Event::Close,
            Event::EndWriting,
            Event::Keep,
        ]);
        assert!(world.is_closed.get());
    }

    #[test]
    fn closing_goes_on_after_the_question_about_a_changed_file() {
        let start = [
            Event::SaveAs("/fish"),
            Event::EndWriting,
            Event::Edit,
            Event::ChangeByAnother("/fish"),
            Event::Save,
            Event::Close,
            Event::EndWriting,
        ];
        let (world, work) = run(start);
        let shown = work.shown();
        assert_eq!(
            shown.question_text,
            "Another program has changed fish. Replace it?"
        );
        act(&world, &work, Event::Replace);
        act(&world, &work, Event::EndWriting);
        assert!(world.is_closed.get());
        let (world, work) = run(start.into_iter().chain([Event::Keep]));
        assert_eq!(work.shown().question, ProjectQuestion::Unsaved);
        assert!(!world.is_closed.get());
    }

    #[test]
    fn cancelling_a_save_cancels_the_closing_too() {
        let (world, work) = run([
            Event::Edit,
            Event::SaveAs("/fish"),
            Event::Close,
            Event::Cancel,
            Event::EndWriting,
        ]);
        assert!(!world.is_closed.get());
        assert_eq!(work.shown().question, ProjectQuestion::None);
        assert_eq!(world.disk.borrow().get(Path::new("/fish")), None);
    }

    #[test]
    fn answer_of_a_dialog_reaches_only_the_action_that_asked() {
        for between in [Event::New, Event::Open("/bird"), Event::Close] {
            let (world, _) = run([
                Event::Edit,
                Event::AskToSave,
                between,
                Event::Choose(Some("/fish")),
                Event::EndWriting,
            ]);
            let written = world.disk.borrow().get(Path::new("/fish")).copied();
            assert_eq!(written, None, "{between:?}");
        }
    }

    fn edited_and_copied() -> [Event; 3] {
        [Event::Edit, Event::EndWait, Event::EndCopy]
    }

    #[test]
    fn copy_waits_for_the_minute_and_is_replaced_at_once_after_a_save() {
        let (world, work) = run([Event::Edit, Event::EndWait]);
        assert!(world.own_copy().is_none() && !world.waits.get());
        act(&world, &work, Event::EndCopy);
        let kept = |document, path: Option<&str>| {
            let path = path.map(PathBuf::from);
            Some(Kept { document, path })
        };
        assert_eq!(world.own_copy(), kept(world.present.get(), None));
        for event in [Event::SaveAs("/fish"), Event::Edit, Event::EndWriting] {
            act(&world, &work, event);
        }
        assert!(!world.waits.get());
        act(&world, &work, Event::EndCopy);
        assert_eq!(world.own_copy(), kept(world.present.get(), Some("/fish")));
    }

    #[test]
    fn wait_goes_on_after_a_save_when_there_was_no_copy() {
        let (world, _) = run([
            Event::Edit,
            Event::SaveAs("/fish"),
            Event::Edit,
            Event::EndWriting,
        ]);
        assert!(world.waits.get());
        assert!(world.is_removed());
    }

    #[test]
    fn redo_after_an_undo_starts_a_new_wait() {
        let (world, work) = run(edited_and_copied().into_iter().chain([Event::Undo]));
        act(&world, &work, Event::EndCopy);
        assert!(world.copies.borrow().is_empty() && !world.waits.get());
        act(&world, &work, Event::Edit);
        assert!(world.waits.get());
    }

    #[test]
    fn failed_copy_is_said_until_one_succeeds_and_the_old_one_stays() {
        for fails in [Event::FailCopy, Event::RefuseCopy] {
            let (world, work) = run(edited_and_copied());
            let first = world.own_copy();
            act(&world, &work, Event::Edit);
            if fails == Event::RefuseCopy {
                act(&world, &work, fails);
            }
            act(&world, &work, Event::EndWait);
            act(&world, &work, Event::FailCopy);
            assert_ne!(work.copy_problem(), "", "{fails:?}");
            assert_eq!(world.own_copy(), first);
            assert!(world.waits.get());
            act(&world, &work, Event::EndWait);
            act(&world, &work, Event::EndCopy);
            assert_eq!(work.copy_problem(), "");
            assert!(world.has_copy_of_the_work());
        }
    }

    #[test]
    fn question_about_a_running_save_names_what_would_be_lost() {
        let closes = [
            Event::Edit,
            Event::SaveAs("/fish"),
            Event::Close,
            Event::Close,
        ];
        let first_copy = |end: Option<Event>| [Event::Edit, Event::EndWait].into_iter().chain(end);
        for start in [None, Some(Event::StartCopy), Some(Event::FailCopy)] {
            let (_, work) = run(first_copy(start).chain(closes));
            assert_eq!(work.shown().question_text, LEAVE);
        }
        let (world, work) = run(edited_and_copied().into_iter().chain(closes));
        assert_eq!(work.shown().question_text, LEAVE_WITH_COPY);
        act(&world, &work, Event::Discard);
        assert!(world.is_closed.get() && world.own_copy().is_some());
    }

    #[test]
    fn recovered_project_stays_unsaved_and_asks_before_it_replaces_its_file() {
        let (world, work) = run([
            Event::ChangeByAnother("/bird"),
            Event::Offer,
            Event::Recover,
            Event::EndReading,
            Event::Undo,
        ]);
        assert!(world.has_unsaved_work() && !world.waits.get());
        assert_eq!(work.file(), Some("/bird".into()));
        assert_eq!(world.wanted_number(), Some(8));
        assert_eq!(work.shown().question, ProjectQuestion::None);
        act(&world, &work, Event::Save);
        act(&world, &work, Event::EndWriting);
        assert_eq!(work.shown().question, ProjectQuestion::Replace);
        act(&world, &work, Event::Replace);
        act(&world, &work, Event::EndWriting);
        act(&world, &work, Event::EndCopy);
        assert!(!world.has_unsaved_work());
        assert_eq!(world.copies.borrow().keys().collect::<Vec<_>>(), [&9]);
    }

    #[test]
    fn recovered_project_with_a_missing_part_leaves_its_copy_and_gets_another() {
        let (world, work) = run([
            Event::Offer,
            Event::NotNow,
            Event::Recover,
            Event::EndReading,
        ]);
        assert_eq!(world.said.borrow().1, RECOVERED_WITHOUT_FILE);
        assert_eq!(work.file(), None);
        act(&world, &work, Event::EndCopy);
        assert_eq!(
            world.copies.borrow().keys().collect::<Vec<_>>(),
            [&1, &8, &9]
        );
    }

    #[test]
    fn note_after_a_save_stays_a_note() {
        let recovery = [
            Event::Offer,
            Event::NotNow,
            Event::Edit,
            Event::Recover,
            Event::EndReading,
            Event::SaveAs("/fish"),
            Event::EndWriting,
        ];
        let saved = saved_in("fish", "/fish".as_ref());
        let (world, _) = run(recovery);
        let text = format!("{saved} {RECOVERED_WITHOUT_FILE}");
        assert_eq!(*world.said.borrow(), (Said::Note, text));
        let (world, work) = run([Event::Edit, Event::SaveAs("/fish"), Event::AskToOpen]);
        world.dialog.set(Some(Purpose::Save));
        act(&world, &work, Event::EndWriting);
        let text = format!("{saved} {DIALOG_OPEN}");
        assert_eq!(*world.said.borrow(), (Said::Note, text));
    }

    #[test]
    fn copy_that_cannot_be_opened_is_asked_about_again() {
        let start = [Event::Offer, Event::Recover, Event::FailReading];
        let (world, work) = run(start);
        let text = "it is damaged The copy stays until you delete it.";
        assert_eq!(work.shown().question_text, text);
        assert_eq!(work.shown().copy, Some(8));
        act(&world, &work, Event::Delete);
        act(&world, &work, Event::EndCopy);
        assert_eq!(work.shown().copy, Some(9));
        assert_eq!(world.copies.borrow().keys().collect::<Vec<_>>(), [&9]);
    }

    #[test]
    fn action_or_answer_leaves_every_copy_and_every_lock() {
        for action in [
            &[Event::New][..],
            &[Event::Save],
            &[Event::Withdraw],
            &[Event::Recover, Event::New],
            &[Event::NotNow, Event::NotNow],
        ] {
            let events = [Event::Offer].into_iter().chain(action.iter().copied());
            let (world, work) = run(events);
            assert!(world.locked.borrow().is_empty(), "{action:?}");
            assert_eq!(world.copies.borrow().len(), 2);
            assert_ne!(work.shown().question, ProjectQuestion::Recover);
        }
    }

    #[test]
    fn question_about_a_copy_waits_until_the_window_is_idle() {
        let (world, work) = run([Event::AskToOpen, Event::Offer]);
        assert_eq!(work.shown().question, ProjectQuestion::None);
        assert_eq!(world.locked.borrow().len(), 2);
        act(&world, &work, Event::Choose(None));
        assert_eq!(work.shown().question, ProjectQuestion::Recover);
    }

    #[test]
    fn open_question_about_a_copy_is_not_asked_again() {
        let (world, work) = run([]);
        assert!(!work.can_ask_about_an_offer(&world));
        let offer = Offer {
            number: 1,
            copy: "/1".into(),
            path: None,
            written: None,
        };
        work.receive_told(&world, looked(vec![offer]));
        assert!(work.can_ask_about_an_offer(&world));
        work.follow_changes(&world);
        assert_eq!(work.shown().question, ProjectQuestion::Recover);
        assert!(!work.can_ask_about_an_offer(&world));
    }

    #[test]
    fn stopped_recovery_asks_about_its_copy_again_and_then_about_the_rest() {
        let start = [Event::Offer, Event::Edit, Event::Recover];
        let read = Event::EndReading;
        for end in [
            &[Event::FailReading][..],
            &[Event::Cancel],
            &[read, Event::Withdraw],
            &[
                read,
                Event::SaveAs("/fish"),
                Event::Cancel,
                Event::EndWriting,
            ],
        ] {
            let (world, work) = run(start.into_iter().chain(end.iter().copied()));
            for copy in [8, 9] {
                assert_eq!(work.shown().copy, Some(copy), "{end:?}");
                assert_eq!(work.shown().question, ProjectQuestion::Recover);
                act(&world, &work, Event::NotNow);
            }
            assert!(world.locked.borrow().is_empty());
        }
        let (world, work) = run(start.into_iter().take(1));
        act(&world, &work, Event::Recover);
        assert_eq!(world.locked.borrow().len(), 2);
        act(&world, &work, read);
        assert_eq!(world.locked.borrow().len(), 0);
    }

    #[test]
    fn recovery_goes_on_when_nothing_is_unsaved_any_more() {
        let start = [Event::Offer, Event::Edit, Event::Recover, Event::EndReading];
        for end in [
            &[Event::Undo][..],
            &[Event::AskToSave, Event::Undo, Event::Choose(None)],
            &[Event::SaveAs("/fish"), Event::Undo, Event::FailWriting],
        ] {
            let (world, work) = run(start);
            assert_eq!(work.shown().question, ProjectQuestion::Unsaved);
            for &event in end {
                act(&world, &work, event);
                check(&world, &work);
            }
            assert_eq!(world.wanted_number(), Some(8), "{end:?}");
            assert_eq!(work.file(), Some("/bird".into()));
        }
    }

    #[test]
    fn late_failure_of_an_older_copy_says_nothing_and_its_success_counts() {
        let start = [Event::Edit, Event::EndWait, Event::StartCopy, Event::Edit];
        let (world, work) = run(start.into_iter().chain([Event::EndWait]));
        act(&world, &work, Event::FailCopyUnread);
        act(&world, &work, Event::Read);
        assert_eq!(work.copy_problem(), "");
        let leaves = [Event::SaveAs("/fish"), Event::Close, Event::Close];
        let (_, work) = run(start
            .into_iter()
            .chain([Event::EndWait, Event::EndCopyUnread, Event::Read])
            .chain(leaves));
        assert_eq!(work.shown().question_text, LEAVE_WITH_COPY);
    }

    #[test]
    fn late_report_of_a_removed_copy_does_not_count() {
        let (_, work) = run([
            Event::Edit,
            Event::EndWait,
            Event::EndCopyUnread,
            Event::Undo,
            Event::Edit,
            Event::Read,
            Event::SaveAs("/fish"),
            Event::Close,
            Event::Close,
        ]);
        assert_eq!(work.shown().question_text, LEAVE);
    }

    #[test]
    fn deleted_offer_neither_hides_a_failed_copy_nor_its_report() {
        let (world, work) = run([
            Event::Offer,
            Event::Edit,
            Event::EndWait,
            Event::StartCopy,
            Event::FailCopyUnread,
            Event::Delete,
            Event::EndCopyUnread,
            Event::Read,
        ]);
        let problem = "Escher cannot keep a recovery copy: the disk is full.";
        assert_eq!(work.copy_problem(), problem);
        assert!(world.waits.get());
    }

    #[test]
    fn copy_that_cannot_be_removed_is_said_and_removed_at_the_next_change() {
        let end = [Event::Undo, Event::FailRemoval];
        let (world, work) = run(edited_and_copied().into_iter().chain(end));
        let problem = "Escher cannot delete a recovery copy: its files may not be removed.";
        assert_eq!(work.copy_problem(), problem);
        assert_eq!(world.copies.borrow().len(), 1);
        act(&world, &work, Event::Edit);
        act(&world, &work, Event::EndCopy);
        assert!(world.copies.borrow().is_empty() && world.waits.get());
        assert_eq!(work.copy_problem(), "");
    }

    #[test]
    fn copy_goes_when_the_save_ends_although_the_window_left_it() {
        let closes = [Event::SaveAs("/fish"), Event::Close, Event::Close];
        let (world, work) = run(edited_and_copied().into_iter().chain(closes));
        world.ends_save_after_leaving.set(true);
        act(&world, &work, Event::Discard);
        assert!(world.is_closed.get());
        assert_eq!(
            world.disk.borrow().get(Path::new("/fish")),
            Some(&world.present.get())
        );
        assert!(world.copies.borrow().is_empty());
    }

    #[test]
    fn copy_that_holds_the_work_again_takes_the_present_document() {
        let (world, work) = run(edited_and_copied());
        let copied = world.present.get();
        act(&world, &work, Event::Edit);
        world.present.set(copied);
        let documents = world.documents.get();
        act(&world, &work, Event::EndWait);
        assert_eq!(world.documents.get(), documents + 1);
        assert!(world.wanted_writes().is_empty() && !world.waits.get());
    }

    #[test]
    fn failed_search_for_copies_is_said() {
        let (world, work) = run([]);
        let result = Err("their folder may not be read".to_owned());
        let offers = Vec::new();
        let unusable = Vec::new();
        let told = Told::Looked {
            offers,
            unusable,
            result,
        };
        work.receive_told(&world, told);
        let text = "Escher cannot look for recovery copies: their folder may not be read.";
        assert_eq!(*world.said.borrow(), (Said::Problem, text.to_owned()));
    }

    #[test]
    fn crash_offers_the_last_copy() {
        let (world, work) = run(edited_and_copied()
            .into_iter()
            .chain([Event::Edit, Event::Crash]));
        assert_eq!(work.shown().question, ProjectQuestion::Recover);
        act(&world, &work, Event::Recover);
        act(&world, &work, Event::EndReading);
        assert_eq!(world.present.get(), 2);
    }

    fn event() -> impl Strategy<Value = Event> {
        prop_oneof![
            6 => prop::sample::select(&EVENTS[..]),
            2 => Just(Event::Edit),
            2 => Just(Event::EndWriting),
            2 => Just(Event::EndReading),
            2 => Just(Event::EndWait),
            2 => Just(Event::EndCopy),
            4 => prop::sample::select(&LATE_EVENTS[..]),
            1 => prop::sample::select(vec![
                Event::RefuseCopy,
                Event::StartPicture,
                Event::EndPicture,
            ]),
            1 => prop::sample::select(vec![
                Event::ChangeByAnother("/fish"),
                Event::ChangeByAnother("/bird"),
            ]),
        ]
    }

    proptest! {
        #[test]
        fn long_sequences_keep_the_work_and_the_file_in_step(
            events in prop::collection::vec(event(), 0..60),
        ) {
            let (world, work) = run(events);
            assert_closes_without_an_answer(&world, &work);
        }
    }
}
