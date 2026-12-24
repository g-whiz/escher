#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Subject {
    Symmetry,
    Picture(usize),
}

#[derive(Debug, Default)]
pub(super) struct Requests {
    last: u64,
    waiting: Vec<(Subject, u64)>,
}

impl Requests {
    pub(super) fn ask(&mut self, subject: Subject) -> u64 {
        self.forget(subject);
        self.last += 1;
        self.waiting.push((subject, self.last));
        self.last
    }

    pub(super) fn forget(&mut self, subject: Subject) {
        self.waiting.retain(|&(other, _)| other != subject);
    }

    pub(super) fn forget_all(&mut self) {
        self.waiting.clear();
    }

    pub(super) fn take(&mut self, number: u64) -> bool {
        let place = self.waiting.iter().position(|&(_, other)| other == number);
        if let Some(place) = place {
            self.waiting.remove(place);
        }
        place.is_some()
    }

    pub(super) fn waits_for(&self, number: u64) -> bool {
        self.waiting.iter().any(|&(_, other)| other == number)
    }

    pub(super) fn latest(&self, counts: impl Fn(Subject) -> bool) -> Option<u64> {
        let mut waiting = self.waiting.iter().rev();
        waiting
            .find(|&&(subject, _)| counts(subject))
            .map(|&(_, number)| number)
    }

    pub(super) fn keep_slots_below(&mut self, count: usize) {
        self.waiting.retain(|&(subject, _)| match subject {
            Subject::Symmetry => true,
            Subject::Picture(slot) => slot < count,
        });
    }
}
