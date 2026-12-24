use core::cell::{Cell, RefCell};
use std::path::PathBuf;

use super::work::Desk;
use crate::recovery::{Copy, Report};

#[derive(Debug)]
pub(super) struct Keeper<D: Desk> {
    held: RefCell<Option<D::Document>>,
    copy: Cell<Kept>,
    wait: Cell<Wait>,
    order: Cell<u64>,
    failure: RefCell<Option<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    Nothing,
    Ordered,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wait {
    Ended,
    Running,
}

impl<D: Desk> Default for Keeper<D> {
    fn default() -> Self {
        Self {
            held: RefCell::new(None),
            copy: Cell::new(Kept::Nothing),
            wait: Cell::new(Wait::Ended),
            order: Cell::default(),
            failure: RefCell::default(),
        }
    }
}

impl<D: Desk> Keeper<D> {
    pub(super) fn copy(&self) -> Copy {
        match self.copy.get() {
            Kept::Nothing | Kept::Ordered => Copy::None,
            Kept::Complete => Copy::Complete,
        }
    }

    pub(super) fn failure(&self) -> Option<String> {
        self.failure.borrow().clone()
    }

    pub(super) fn follow(&self, desk: &D) {
        if !desk.has_unsaved_changes() {
            self.remove(desk);
        } else if self.wait.get() == Wait::Ended && !self.holds_the_work(desk) {
            self.wait.set(Wait::Running);
            desk.start_wait();
        }
    }

    pub(super) fn remove(&self, desk: &D) {
        self.end_wait(desk);
        if self.copy.replace(Kept::Nothing) != Kept::Nothing {
            self.held.take();
            self.order.set(desk.remove_copy());
        }
    }

    pub(super) fn wait_ended(&self, desk: &D, file: Option<PathBuf>) {
        let wait = self.wait.replace(Wait::Ended);
        if wait == Wait::Running && desk.has_unsaved_changes() && !self.holds_the_work(desk) {
            self.write(desk, file);
        }
    }

    pub(super) fn saved(&self, desk: &D, file: Option<PathBuf>) {
        if desk.has_unsaved_changes() && self.copy.get() != Kept::Nothing {
            self.write_at_once(desk, file);
        }
    }

    pub(super) fn write_at_once(&self, desk: &D, file: Option<PathBuf>) {
        self.end_wait(desk);
        self.write(desk, file);
    }

    pub(super) fn recovered(&self, desk: &D, number: u32) {
        self.end_wait(desk);
        self.order.set(desk.adopt_copy(number));
        self.held.replace(desk.document());
        self.copy.set(Kept::Complete);
        self.failure.take();
    }

    pub(super) fn receive(&self, report: Report) {
        let Report {
            order,
            copy,
            result,
        } = report;
        if order == self.order.get() && self.copy.get() != Kept::Nothing {
            self.copy.set(match copy {
                Copy::None => Kept::Nothing,
                Copy::Complete => Kept::Complete,
            });
            if result.is_err() {
                self.held.take();
            }
        }
        self.failure.replace(result.err());
    }

    fn holds_the_work(&self, desk: &D) -> bool {
        let held = self.held.borrow();
        held.as_ref().is_some_and(|held| desk.has_same_work(held))
    }

    fn end_wait(&self, desk: &D) {
        if self.wait.replace(Wait::Ended) == Wait::Running {
            desk.end_wait();
        }
    }

    fn write(&self, desk: &D, file: Option<PathBuf>) {
        let Some(document) = desk.document() else {
            return;
        };
        match desk.write_copy(&document, file) {
            Ok(order) => {
                self.order.set(order);
                self.held.replace(Some(document));
                if self.copy.get() == Kept::Nothing {
                    self.copy.set(Kept::Ordered);
                }
            }
            Err(reason) => {
                self.held.take();
                self.failure.replace(Some(reason));
            }
        }
    }
}
