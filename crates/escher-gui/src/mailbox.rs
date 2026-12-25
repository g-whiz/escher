use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub(crate) struct Mailbox<T> {
    slot: Mutex<Slot<T>>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct Slot<T> {
    content: T,
    waiting: bool,
    closed: bool,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Delivery<T> {
    Content(T),
    Quiet,
    Closed,
}

impl<T: Default> Mailbox<T> {
    pub(crate) fn put(&self, change: impl FnOnce(&mut T)) -> bool {
        let mut slot = self.lock();
        change(&mut slot.content);
        let first = !slot.waiting;
        slot.waiting = true;
        drop(slot);
        self.changed.notify_one();
        first
    }

    pub(crate) fn take(&self) -> T {
        self.lock().empty()
    }

    pub(crate) fn wait(&self, limit: Option<Duration>) -> Delivery<T> {
        let slot = self.lock();
        let idle = |slot: &mut Slot<T>| !slot.waiting && !slot.closed;
        let mut slot = match limit {
            Some(limit) => {
                self.changed
                    .wait_timeout_while(slot, limit, idle)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
            None => self
                .changed
                .wait_while(slot, idle)
                .unwrap_or_else(PoisonError::into_inner),
        };
        if slot.closed {
            Delivery::Closed
        } else if slot.waiting {
            Delivery::Content(slot.empty())
        } else {
            Delivery::Quiet
        }
    }

    pub(crate) fn wait_until(&self, deadline: Instant) -> Delivery<T> {
        self.wait(Some(deadline.saturating_duration_since(Instant::now())))
    }

    pub(crate) fn has_news(&self) -> bool {
        self.has_news_that(|_| true)
    }

    pub(crate) fn has_news_that(&self, matters: impl FnOnce(&T) -> bool) -> bool {
        let slot = self.lock();
        slot.closed || (slot.waiting && matters(&slot.content))
    }

    pub(crate) fn close(&self) {
        self.lock().closed = true;
        self.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, Slot<T>> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T: Default> Slot<T> {
    fn empty(&mut self) -> T {
        self.waiting = false;
        core::mem::take(&mut self.content)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use super::{Delivery, Mailbox};

    #[test]
    fn put_replaces_the_waiting_content_and_reports_only_the_first() {
        let mailbox = Mailbox::<Option<u32>>::default();
        assert!(mailbox.put(|content| *content = Some(1)));
        assert!(!mailbox.put(|content| *content = Some(2)));
        assert!(mailbox.has_news());
        assert_eq!(mailbox.take(), Some(2));
        assert!(!mailbox.has_news());
        assert_eq!(mailbox.take(), None);
        assert!(mailbox.put(|content| *content = Some(3)));
    }

    #[test]
    fn wait_ends_with_content_after_its_limit_and_on_close() {
        let mailbox = Arc::new(Mailbox::<Option<u32>>::default());
        assert_eq!(
            mailbox.wait(Some(Duration::from_millis(1))),
            Delivery::Quiet
        );
        let sender = Arc::clone(&mailbox);
        let thread = std::thread::spawn(move || sender.put(|content| *content = Some(1)));
        assert_eq!(mailbox.wait(None), Delivery::Content(Some(1)));
        assert!(thread.join().is_ok_and(|first| first));
        mailbox.put(|content| *content = Some(2));
        mailbox.close();
        assert_eq!(mailbox.wait(None), Delivery::Closed);
    }
}
