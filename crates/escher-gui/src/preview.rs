use std::time::Duration;

const PAUSE: Duration = Duration::from_millis(140);
const SLOWEST_FULL_SIZE: Duration = Duration::from_millis(33);
const FULL_SIZE_AGAIN: Duration = Duration::from_millis(25);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pass {
    Fast,
    FastHalfSize,
    Full,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Event<T> {
    Request(T),
    Quiet,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Finished(Duration),
    Interrupted,
    Unneeded,
}

pub(crate) trait Stage {
    type Request;

    fn next(&mut self, limit: Option<Duration>) -> Event<Self::Request>;

    fn draw(&mut self, request: &Self::Request, pass: Pass) -> Outcome;
}

pub(crate) fn run<S: Stage>(stage: &mut S) {
    let mut fast = Pass::Fast;
    let mut unfinished = None;
    loop {
        match stage.next(unfinished.is_some().then_some(PAUSE)) {
            Event::Request(request) => {
                if let Outcome::Finished(time) = stage.draw(&request, fast) {
                    fast = next_fast_pass(fast, time);
                }
                unfinished = Some(request);
            }
            Event::Quiet => {
                if let Some(request) = unfinished.take()
                    && stage.draw(&request, Pass::Full) == Outcome::Interrupted
                {
                    unfinished = Some(request);
                }
            }
            Event::Closed => return,
        }
    }
}

fn next_fast_pass(last: Pass, time: Duration) -> Pass {
    let slow = match last {
        Pass::FastHalfSize => 4 * time >= FULL_SIZE_AGAIN,
        Pass::Fast | Pass::Full => time > SLOWEST_FULL_SIZE,
    };
    if slow { Pass::FastHalfSize } else { Pass::Fast }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::time::Duration;

    use super::{Event, Outcome, PAUSE, Pass, Stage, run};

    const QUICK: Outcome = Outcome::Finished(Duration::from_millis(5));

    struct Script {
        events: VecDeque<Event<u32>>,
        outcomes: VecDeque<Outcome>,
        limits: Vec<Option<Duration>>,
        drawn: Vec<(u32, Pass)>,
    }

    impl Stage for Script {
        type Request = u32;

        fn next(&mut self, limit: Option<Duration>) -> Event<u32> {
            self.limits.push(limit);
            self.events.pop_front().unwrap_or(Event::Closed)
        }

        fn draw(&mut self, request: &u32, pass: Pass) -> Outcome {
            self.drawn.push((*request, pass));
            self.outcomes.pop_front().unwrap_or(QUICK)
        }
    }

    fn played(
        events: impl IntoIterator<Item = Event<u32>>,
        outcomes: impl IntoIterator<Item = Outcome>,
    ) -> Script {
        let mut script = Script {
            events: events.into_iter().collect(),
            outcomes: outcomes.into_iter().collect(),
            limits: Vec::new(),
            drawn: Vec::new(),
        };
        run(&mut script);
        script
    }

    fn milliseconds(time: u64) -> Outcome {
        Outcome::Finished(Duration::from_millis(time))
    }

    #[test]
    fn run_draws_every_request_fast_and_the_last_one_fully_after_a_pause() {
        let script = played([Event::Request(1), Event::Request(2), Event::Quiet], []);
        assert_eq!(
            script.drawn,
            [(1, Pass::Fast), (2, Pass::Fast), (2, Pass::Full)]
        );
        assert_eq!(script.limits, [None, Some(PAUSE), Some(PAUSE), None]);
    }

    #[test]
    fn run_starts_an_interrupted_full_pass_again_unless_a_request_replaces_it() {
        let again = played(
            [Event::Request(1), Event::Quiet, Event::Quiet],
            [QUICK, Outcome::Interrupted],
        );
        assert_eq!(
            again.drawn,
            [(1, Pass::Fast), (1, Pass::Full), (1, Pass::Full)]
        );
        let replaced = played(
            [
                Event::Request(1),
                Event::Quiet,
                Event::Request(2),
                Event::Quiet,
            ],
            [QUICK, Outcome::Interrupted],
        );
        assert_eq!(
            replaced.drawn,
            [
                (1, Pass::Fast),
                (1, Pass::Full),
                (2, Pass::Fast),
                (2, Pass::Full)
            ]
        );
    }

    #[test]
    fn run_keeps_the_size_of_the_fast_pass_when_a_request_needs_no_picture() {
        let script = played(
            (1..=3).map(Event::Request),
            [milliseconds(34), Outcome::Unneeded, QUICK],
        );
        assert_eq!(
            script.drawn,
            [
                (1, Pass::Fast),
                (2, Pass::FastHalfSize),
                (3, Pass::FastHalfSize)
            ]
        );
    }

    #[test]
    fn run_halves_the_size_while_a_fast_pass_would_be_slow() {
        let script = played(
            (1..=6).map(Event::Request),
            [33, 34, 9, 7, 6, 6].map(milliseconds),
        );
        let passes: Vec<Pass> = script.drawn.iter().map(|&(_, pass)| pass).collect();
        assert_eq!(
            passes,
            [
                Pass::Fast,
                Pass::Fast,
                Pass::FastHalfSize,
                Pass::FastHalfSize,
                Pass::FastHalfSize,
                Pass::Fast
            ]
        );
    }
}
