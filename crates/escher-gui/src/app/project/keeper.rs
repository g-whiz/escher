use core::cell::{Cell, RefCell};
use std::path::PathBuf;

use super::work::Desk;
use crate::recovery::Order;

#[derive(Debug)]
pub(super) struct Keeper<D: Desk> {
    held: RefCell<Option<D::Document>>,
    copy: Cell<Kept>,
    wait: Cell<Wait>,
    order: Cell<Order>,
    oldest_wanted: Cell<Order>,
    failure: RefCell<Option<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    Nothing,
    Ordered,
    Failed,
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
            oldest_wanted: Cell::default(),
            failure: RefCell::default(),
        }
    }
}

impl<D: Desk> Keeper<D> {
    pub(super) fn copy(&self) -> Kept {
        self.copy.get()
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
            desk.clean_up_copies();
        }
    }

    pub(super) fn remove(&self, desk: &D) {
        self.end_wait(desk);
        self.failure.take();
        if self.copy.replace(Kept::Nothing) != Kept::Nothing {
            self.held.take();
            desk.remove_copy(self.give_up_earlier_orders());
        }
    }

    pub(super) fn wait_ended(&self, desk: &D, file: Option<PathBuf>) {
        if self.wait.replace(Wait::Ended) == Wait::Ended || !desk.has_unsaved_changes() {
            return;
        }
        if self.holds_the_work(desk) {
            self.held.replace(desk.document());
        } else {
            self.write(desk, file);
        }
    }

    pub(super) fn saved(&self, desk: &D, file: Option<PathBuf>) {
        let has_copy = match self.copy.get() {
            Kept::Nothing | Kept::Failed => false,
            Kept::Ordered | Kept::Complete => true,
        };
        if desk.has_unsaved_changes() && has_copy {
            self.write_at_once(desk, file);
        }
    }

    pub(super) fn write_at_once(&self, desk: &D, file: Option<PathBuf>) {
        self.end_wait(desk);
        self.write(desk, file);
    }

    pub(super) fn recovered(&self, desk: &D, number: u32) {
        self.end_wait(desk);
        desk.adopt_copy(self.give_up_earlier_orders(), number);
        self.held.replace(desk.document());
        self.copy.set(Kept::Complete);
        self.failure.take();
    }

    pub(super) fn copied(&self, order: Order, result: Result<(), String>) {
        if order < self.oldest_wanted.get() {
            return;
        }
        let is_newest = order == self.order.get();
        match result {
            Ok(()) => {
                self.copy.set(Kept::Complete);
                if is_newest {
                    self.failure.take();
                }
            }
            Err(reason) if is_newest => self.fail(reason),
            Err(_) => {}
        }
    }

    fn fail(&self, reason: String) {
        self.held.take();
        self.failure.replace(Some(reason));
        if self.copy.get() != Kept::Complete {
            self.copy.set(Kept::Failed);
        }
    }

    fn next_order(&self) -> Order {
        self.order.set(self.order.get().next());
        self.order.get()
    }

    fn give_up_earlier_orders(&self) -> Order {
        let order = self.next_order();
        self.oldest_wanted.set(order);
        order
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
        match desk.write_copy(self.next_order(), &document, file) {
            Ok(()) => {
                self.held.replace(Some(document));
                if self.copy.get() != Kept::Complete {
                    self.copy.set(Kept::Ordered);
                }
            }
            Err(reason) => self.fail(reason),
        }
    }
}
