use core::cell::RefCell;
use core::fmt::Debug;
use std::path::{Path, PathBuf};

use crate::files::{readable, shown_name};
use crate::project::{ProjectFile, Ready, Saved, Source};
use crate::save::{Agreement, Destination, PathKind, Stop, not_saved, question, saved_in};
use crate::ui::{ProjectQuestion, ProjectWork};

const UNSAVED: &str = "The project has changes that are not saved. Save them first?";
const CLOSING: &str = "The window closes when the project is saved.";
const NOTHING_CHOSEN: &str = "No file was chosen. If no dialog appeared, type the path of the project in the panel Project and click the button again.";
const DIALOG_OPEN: &str =
    "A file dialog is still open. Answer it first, or type a path in the panel Project.";
const OPENED_WITHOUT_FILE: &str = "Escher did not find a part of the project. The file stays as it was, and Save asks for a new file.";
const DROPPED: &str = "The project was not saved, because something else was started.";
const SKIPPED: &str = "A save that waited was skipped for a newer one.";
const WAITING_CANCELLED: &str = "The save that waited was cancelled.";
const NOT_SAVED: &str = "The project was not saved.";
const LEAVE: &str = "The save has not ended yet. Close without waiting for it? The changes since the last complete save would be lost.";
const NOTHING_UNSAVED: &str =
    "Nothing is unsaved any more, so the question was withdrawn. Click again to go on.";
const LATE_ANSWER: &str = "The file chosen in the dialog was not used, because something else was started after the dialog opened.";

pub(super) trait Desk {
    type Document: Debug;
    type Contents: Debug;

    fn document(&self) -> Option<Self::Document>;
    fn has_unsaved_work(&self) -> bool;
    fn mark_saved(&self, document: Self::Document);
    fn is_complete(&self, contents: &Self::Contents) -> bool;
    fn show_project(&self, contents: Self::Contents);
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purpose {
    Open,
    Save,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
    file: RefCell<Option<ProjectFile>>,
    stage: RefCell<Stage<D>>,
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
            Self::Show(ready) => match ready.file {
                Some(file) => Self::Open(Source::File(file.path)),
                None => Self::Show(ready),
            },
            Self::ChooseProject | Self::Open(_) | Self::Close => self,
        }
    }
}

#[derive(Debug)]
pub(super) struct Shown {
    pub(super) question: ProjectQuestion,
    pub(super) question_text: String,
    pub(super) work: ProjectWork,
    pub(super) name: String,
    pub(super) notice: Option<&'static str>,
}

impl<D: Desk> Default for Work<D> {
    fn default() -> Self {
        Self {
            file: RefCell::default(),
            stage: RefCell::new(Stage::Idle),
        }
    }
}

impl<D: Desk> Work<D> {
    pub(super) fn file(&self) -> Option<PathBuf> {
        self.file.borrow().as_ref().map(|file| file.path.clone())
    }

    pub(super) fn shown(&self) -> Shown {
        let idle = Shown {
            question: ProjectQuestion::None,
            question_text: String::new(),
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
                    Leaving::Asked => LEAVE.to_owned(),
                },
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
        }
    }

    pub(super) fn go_to(&self, desk: &D, next: Next<D>) {
        if matches!(next, Next::ChooseProject) && desk.has_open_dialog() {
            desk.say(Said::Note, DIALOG_OPEN.to_owned());
            return;
        }
        desk.say(Said::Nothing, String::new());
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
            Stage::Idle | Stage::ChoosingProject | Stage::Unsaved(_) => {}
        }
        self.follow(desk, next, None);
    }

    pub(super) fn save(&self, desk: &D, goal: Goal) {
        let Some(document) = desk.document() else {
            return;
        };
        let asks = match &goal {
            Goal::Own => self.file.borrow().is_none(),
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
        let before = core::mem::replace(&mut *stage, Stage::Idle);
        drop(stage);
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
            Stage::Idle | Stage::ChoosingProject | Stage::Saving(_) => (None, None),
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
            Stage::Saving(running) if running.leaving == Leaving::Asked => {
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

    pub(super) fn withdraw_needless_question(&self, desk: &D) {
        let asks = matches!(*self.stage.borrow(), Stage::Unsaved(_));
        if asks && !desk.has_unsaved_work() {
            self.stage.replace(Stage::Idle);
            desk.say(Said::Saved, NOTHING_UNSAVED.to_owned());
        }
    }

    pub(super) fn withdraw_question(&self, desk: &D) {
        match self.stage.replace(Stage::Idle) {
            Stage::Unsaved(_) => {}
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
                running.save.next = None;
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
            Err(problem) => {
                if let Source::File(path) = &source {
                    desk.give_path_back(path, Purpose::Open);
                }
                desk.say(Said::Problem, problem);
            }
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
        self.file.replace(Some(file));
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
            (Goal::Own, Some(ProjectFile { path, real, stamp })) => Destination {
                path,
                agreement: Agreement::Unchanged { file: real, stamp },
            },
            (Goal::Own, None) | (Goal::Ask, _) => {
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
        desk.say(said, text);
        match save.next {
            Some(next @ (Next::Show(_) | Next::Close)) if desk.has_unsaved_work() => {
                self.ask_about_unsaved(desk, next);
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
                let Ready { contents, file } = *ready;
                let is_complete = desk.is_complete(&contents);
                self.file.replace(file.filter(|_| is_complete));
                desk.show_project(contents);
                if !is_complete {
                    let (said, text) = joined(earlier, Said::Note, OPENED_WITHOUT_FILE);
                    desk.say(said, text);
                }
            }
            Next::Close => desk.close(),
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
        Some((before, earlier)) => {
            let said = if said == Said::Problem { said } else { before };
            (said, format!("{earlier} {text}"))
        }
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
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    use proptest::prelude::*;

    use super::{
        DIALOG_OPEN, DROPPED, Desk, Goal, NOT_SAVED, NOTHING_CHOSEN, NOTHING_UNSAVED, Next,
        Purpose, SKIPPED, Said, Stage, WAITING_CANCELLED, Work,
    };
    use crate::files::shown_name;
    use crate::project::{ProjectFile, Ready, Saved, Source};
    use crate::save::{Agreement, Destination, PathKind, Stamp, Stop};
    use crate::ui::{ProjectQuestion, ProjectWork};

    const EVENTS: [Event; 27] = [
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
    }

    fn real(path: &Path) -> PathBuf {
        PathBuf::from(if path == Path::new("/link-to-fish") {
            "/fish".as_ref()
        } else {
            path
        })
    }

    impl World {
        fn new_number(&self) -> u32 {
            self.last.set(self.last.get() + 1);
            self.last.get()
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
            Some(self.present.get())
        }

        fn has_unsaved_work(&self) -> bool {
            self.present != self.saved
        }

        fn mark_saved(&self, document: u32) {
            self.saved.set(document);
        }

        fn is_complete(&self, _: &u32) -> bool {
            self.file_read.borrow().as_deref() != Some(Path::new("/half"))
        }

        fn show_project(&self, contents: u32) {
            assert!(
                !self.has_unsaved_work() || self.is_discarding.get(),
                "work was lost"
            );
            self.present.set(contents);
            self.saved.set(contents);
            self.shown.set(Some(contents));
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
            assert!(self.writing.take().is_some());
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
    }

    fn act(world: &World, work: &Work<World>, event: Event) {
        world.is_discarding.set(event == Event::Discard);
        world.shown.set(None);
        world.said.take();
        world.is_fronted.set(false);
        let asked = work.shown().question;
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
            Event::EndReading | Event::FailReading => {
                let Some(source) = world.reading.take() else {
                    return;
                };
                work.opened(world, read(world, source, event));
            }
            Event::Choose(path) => choose(world, work, path),
            Event::RefuseWriting => world.refuses_writing.set(true),
            Event::ChangeByAnother(path) => {
                let content = world.new_number();
                world.foreign.borrow_mut().insert(content);
                world.disk.borrow_mut().insert(path.into(), content);
            }
        }
        let asks = work.shown().question;
        if asks != asked && asks != ProjectQuestion::None {
            assert!(world.is_fronted.get(), "the question stays hidden");
        }
        if world.shown.get().is_some() {
            let file = world.file_read.take();
            assert_eq!(work.file(), file.filter(|file| file != "/half"));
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
        });
        Ok(Box::new(match source {
            Source::Start(_) => Ready {
                contents: world.new_number(),
                file: None,
            },
            Source::File(path) => {
                let real = real(&path);
                let disk = world.disk.borrow();
                let content = disk.get(&real).ok_or("there is no such file")?;
                Ready {
                    contents: *content,
                    file: Some(ProjectFile {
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
        if let Some(file) = &*work.file.borrow() {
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
        let (world, work) = (World::default(), Work::default());
        act(&world, &work, Event::ChangeByAnother("/half"));
        for event in events {
            act(&world, &work, event);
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
        let starts: [&[Event]; 6] = [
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

    fn event() -> impl Strategy<Value = Event> {
        prop_oneof![
            6 => prop::sample::select(&EVENTS[..]),
            2 => Just(Event::Edit),
            2 => Just(Event::EndWriting),
            2 => Just(Event::EndReading),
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
