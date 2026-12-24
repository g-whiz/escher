use escher_render::View;

use super::Session;
use super::artwork::Artwork;
use super::requests::Subject;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Single,
    Drag,
    Slide,
    ScalePicture,
    TurnPicture,
    ArrowKeys,
}

#[derive(Clone, Debug)]
struct Moment {
    artwork: Artwork,
    view: View,
}

#[derive(Debug)]
struct Running {
    action: Action,
    before: Moment,
}

#[derive(Debug, Default)]
pub(super) struct History {
    past: Vec<Moment>,
    future: Vec<Moment>,
    running: Option<Running>,
}

impl History {
    pub(super) fn is_running(&self, action: Action) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.action == action)
    }

    fn record(&mut self, before: Moment) {
        if before.artwork.symmetry.is_some() {
            self.past.push(before);
            self.future.clear();
        }
    }
}

impl Session {
    pub(crate) fn act(&mut self, action: Action, change: impl FnOnce(&mut Self)) {
        if !self.history.is_running(Action::Drag) && !self.history.is_running(action) {
            self.end_action();
        }
        if action == Action::Single {
            self.make_step(change);
            return;
        }
        if self.history.running.is_none() {
            let before = self.moment();
            self.history.running = Some(Running { action, before });
        }
        change(self);
        self.follow_drag();
    }

    pub(super) fn make_step(&mut self, change: impl FnOnce(&mut Self)) {
        let present = self.moment();
        change(self);
        if self.differ(&present.artwork, &self.artwork) {
            if let Some(Running { before, .. }) = self.history.running.take()
                && self.differ(&before.artwork, &present.artwork)
            {
                self.history.record(before);
            }
            self.history.record(present);
        }
        self.follow_drag();
    }

    fn follow_drag(&mut self) {
        let is_followed = self.history.is_running(Action::Drag);
        if self.is_dragging() && !is_followed {
            self.history.running = Some(Running {
                action: Action::Drag,
                before: self.moment(),
            });
        } else if !self.is_dragging() && is_followed {
            self.end_action();
        }
    }

    pub(super) fn take_drag_back(&mut self) {
        self.gesture = None;
        self.source_hold = None;
        if let Some(Running { before, .. }) = self.history.running.take() {
            let artwork = before.artwork.settled(&self.arrangements);
            let left = core::mem::replace(&mut self.artwork, artwork);
            self.follow_shape(&left);
            self.change_image();
            self.replace_view(before.view);
        }
    }

    pub(crate) fn can_undo(&self) -> bool {
        !self.is_moving()
            && (!self.history.past.is_empty()
                || self.has_running_change()
                || self.withdrawable().is_some())
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.is_moving() && !self.history.future.is_empty() && !self.has_running_change()
    }

    pub(crate) fn undo(&mut self) -> bool {
        if self.is_held() {
            return false;
        }
        self.end_action();
        if let Some(number) = self.withdrawable() {
            self.clear_messages();
            return self.requests.take(number);
        }
        let Some(moment) = self.history.past.pop() else {
            return false;
        };
        let left = self.restore(moment);
        self.history.future.push(left);
        true
    }

    pub(crate) fn redo(&mut self) -> bool {
        if self.is_held() {
            return false;
        }
        self.end_action();
        let Some(moment) = self.history.future.pop() else {
            return false;
        };
        let left = self.restore(moment);
        self.history.past.push(left);
        self.requests.keep_slots_below(self.slots().count());
        true
    }

    fn restore(&mut self, Moment { artwork, view }: Moment) -> Moment {
        let left = self.moment();
        self.artwork = artwork;
        if left.artwork.signature() != self.artwork.signature() {
            self.start_symmetry(view);
        } else if left.artwork.tiles != self.artwork.tiles {
            self.start_tiles();
        } else {
            self.follow_shape(&left.artwork);
            self.artwork.settle(&self.arrangements);
            if !self.slots().is_listed(self.selected) {
                self.select(0);
            }
            self.change_image();
        }
        self.clear_messages();
        left
    }

    fn clear_messages(&mut self) {
        self.entry_refused = false;
        self.shape_problem = None;
        self.problems.clear();
    }

    fn end_action(&mut self) {
        if let Some(Running { before, .. }) = self.history.running.take()
            && self.differ(&before.artwork, &self.artwork)
        {
            self.history.record(before);
        }
    }

    fn is_held(&self) -> bool {
        self.history.is_running(Action::Drag) || self.history.is_running(Action::Slide)
    }

    fn has_running_change(&self) -> bool {
        let running = self.history.running.as_ref();
        running.is_some_and(|running| self.differ(&running.before.artwork, &self.artwork))
    }

    fn withdrawable(&self) -> Option<u64> {
        self.requests.latest(|subject| match subject {
            Subject::Symmetry => self.artwork.symmetry.is_some(),
            Subject::Picture(_) => true,
        })
    }

    fn differ(&self, one: &Artwork, other: &Artwork) -> bool {
        one.settled(&self.arrangements) != other.settled(&self.arrangements)
    }

    fn moment(&self) -> Moment {
        Moment {
            artwork: self.artwork.clone(),
            view: self.view,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use escher_group::SearchBudget;
    use escher_render::{
        Colour, HyperbolicModel, Image, PicturePlacement, Shading, View, encode_png,
    };
    use escher_scene::RegularTiling;
    use glam::DVec2;

    use super::Action;
    use crate::look::Look;
    use crate::session::artwork::Artwork;
    use crate::session::tests::{MIDDLE, SIZE, session, shown, symmetry};
    use crate::session::{DragPath, NextTiles, Session};
    use crate::slots::Picture;
    use crate::tiles::Arrangement;
    use crate::ui::{Command, Grip, PlacementField};

    type Act = fn(&mut Session);
    type Go = fn(&mut Session) -> bool;

    const AT: DVec2 = DVec2::new(212.0, 170.0);
    const STEP: DVec2 = DVec2::new(7.0, -4.0);

    fn red() -> Colour {
        Colour::from_srgb8(200, 0, 0)
    }

    fn picture(name: &str) -> Picture {
        let file = encode_png(30, 20, &[90; 1800]).expect("the picture is encoded");
        Picture {
            name: name.to_owned(),
            image: Image::decode_png(file.as_slice()).expect("the picture is decoded"),
            preview: slint::Image::default(),
        }
    }

    fn ask(session: &mut Session, slot: usize) -> u64 {
        let mut opening = None;
        session.act(Action::Single, |session| {
            opening = session.open_picture(slot);
        });
        opening.expect("the slot exists")
    }

    fn put(session: &mut Session, slot: usize, name: &str) {
        let opening = ask(session, slot);
        session.receive_picture(slot, opening, Ok(picture(name)));
    }

    fn ask_symmetry(session: &mut Session) -> u64 {
        let mut number = 0;
        session.act(Action::Single, |session| {
            number = session.ask_symmetry(NextTiles::Same);
        });
        number
    }

    fn receive_symmetry(session: &mut Session, number: u64, text: &str) {
        if session.accept_answer(number) {
            session.receive_symmetry(symmetry(text));
        }
    }

    fn choose_symmetry(session: &mut Session, text: &str) {
        let number = ask_symmetry(session);
        receive_symmetry(session, number, text);
    }

    fn draw(session: &mut Session) {
        let frame = shown(session, session.laid, 1.0);
        assert!(session.show(frame));
    }

    fn drag_by(session: &mut Session, distance: DVec2) {
        session.act(Action::Drag, |session| session.grab(Grip::Slide, AT));
        session.act(Action::Drag, |session| {
            session.drag(AT + distance, DragPath::Free);
        });
    }

    fn release(session: &mut Session) {
        session.act(Action::Drag, |session| session.release(Grip::Slide));
    }

    fn click(session: &mut Session) {
        session.act(Action::Drag, |session| session.grab(Grip::Slide, AT));
        release(session);
        assert!(session.is_editing());
    }

    fn paint(session: &mut Session, colour: Colour) {
        session.act(Action::Single, |session| session.paint(colour));
    }

    fn select(session: &mut Session, slot: usize) {
        session.act(Action::Single, |session| session.select(slot));
    }

    fn slide(session: &mut Session, shade: u8) {
        session.act(Action::Slide, |session| {
            session.paint(Colour::from_srgb8(shade, 0, 0));
        });
    }

    fn command(session: &mut Session, action: Action, command: Command) {
        session.act(action, |session| session.command(command));
    }

    fn choose_tiles(session: &mut Session, polygons: Option<usize>) {
        session.act(Action::Single, |session| session.choose_tiles(polygons));
    }

    fn search(session: &mut Session) {
        let tiling = session.take_search().expect("a search is needed");
        let arrangement = Arrangement::search(&tiling, SearchBudget::DEFAULT);
        session.receive_arrangement(tiling, arrangement);
    }

    fn edited() -> Session {
        let mut session = session("*442");
        for slot in [0, 1] {
            put(&mut session, slot, "first.png");
        }
        click(&mut session);
        session.history = super::History::default();
        session
    }

    fn placement(session: &Session) -> PicturePlacement {
        let slot = session.slots().get(session.selected());
        slot.expect("the slot exists").placement
    }

    fn undo_all(session: &mut Session) -> Vec<Artwork> {
        let mut states = vec![session.artwork.clone()];
        while session.undo() {
            states.push(session.artwork.clone());
        }
        states
    }

    #[test]
    fn each_action_makes_one_step_that_undo_and_redo_restore() {
        let actions: [(&str, Act); 15] = [
            ("colour", |session| paint(session, red())),
            ("typed placement", |session| {
                session.act(Action::Single, |session| {
                    session.enter_placement(PlacementField::Right, "20");
                });
            }),
            ("picture", |session| put(session, 1, "second.png")),
            ("removal", |session| {
                session.act(Action::Single, Session::remove_picture);
            }),
            ("polygons", |session| choose_tiles(session, Some(0))),
            ("polygons with their result", |session| {
                choose_tiles(session, Some(0));
                search(session);
            }),
            ("look", |session| {
                session.act(Action::Single, |session| {
                    session.set_look(Look {
                        shading: Shading::Flat,
                        ..session.look()
                    });
                });
            }),
            ("symmetry", |session| choose_symmetry(session, "732")),
            ("symmetry with as many slots", |session| {
                choose_symmetry(session, "*642");
            }),
            ("drag", |session| {
                drag_by(session, STEP);
                drag_by(session, 2.0 * STEP);
                release(session);
            }),
            ("drag in the source panel", |session| {
                session.act(Action::Drag, |session| session.grab_source(SIZE, MIDDLE));
                for distance in [1.0, 2.0] {
                    session.act(Action::Drag, |session| {
                        session.drag_source(SIZE, MIDDLE + distance * STEP);
                    });
                }
                session.act(Action::Drag, Session::release_source);
            }),
            ("slider", |session| {
                for shade in [10, 20, 30] {
                    slide(session, shade);
                }
                session.act(Action::Single, |_| {});
            }),
            ("wheel with Ctrl", |session| {
                for _ in 0..3 {
                    session.act(Action::ScalePicture, |session| session.scale_picture(60.0));
                }
            }),
            ("wheel with Shift", |session| {
                for _ in 0..3 {
                    session.act(Action::TurnPicture, |session| session.turn_picture(60.0));
                }
            }),
            ("arrow keys", |session| {
                for direction in [Command::GoLeft, Command::GoUp, Command::GoUp] {
                    command(session, Action::ArrowKeys, direction);
                }
            }),
        ];
        for (name, action) in actions {
            let mut session = edited();
            let before = session.artwork.clone();
            action(&mut session);
            let after = session.artwork.clone();
            assert_ne!(before, after, "{name}");
            assert!(session.can_undo() && !session.can_redo(), "{name}");
            for _ in 0..2 {
                assert!(session.undo(), "{name}");
                assert_eq!(session.artwork, before, "{name}");
                assert!(!session.can_undo() && session.can_redo(), "{name}");
                assert!(!session.undo(), "{name}");
                assert!(session.redo(), "{name}");
                assert_eq!(session.artwork, after, "{name}");
                assert!(session.can_undo() && !session.can_redo(), "{name}");
                assert!(!session.redo(), "{name}");
            }
        }
    }

    #[test]
    fn action_without_a_change_of_the_artwork_makes_no_step_and_keeps_the_redo_steps() {
        let actions: [(&str, Act); 13] = [
            ("present colour", |session| {
                let colour = session.slots().get(session.selected()).expect("a slot");
                paint(session, colour.colour);
            }),
            ("refused entry", |session| {
                session.act(Action::Single, |session| {
                    session.enter_placement(PlacementField::Right, "wide");
                });
            }),
            ("present tiles", |session| choose_tiles(session, None)),
            ("other slot", |session| {
                let other = 1 - session.selected();
                select(session, other);
            }),
            ("view", |session| {
                command(session, Action::Single, Command::ZoomIn);
            }),
            ("model", |session| {
                session.act(Action::Single, |session| {
                    session.choose_model(HyperbolicModel::Klein);
                });
            }),
            ("click", click),
            ("drag there and back", |session| {
                drag_by(session, STEP);
                session.act(Action::Drag, |session| session.drag(AT, DragPath::Free));
                release(session);
            }),
            ("drag with Escape", |session| {
                drag_by(session, STEP);
                command(session, Action::Drag, Command::Cancel);
            }),
            ("slider there and back", |session| {
                let slot = session.slots().get(session.selected()).expect("a slot");
                let colour = slot.colour;
                slide(session, 10);
                session.act(Action::Slide, |session| session.paint(colour));
                session.act(Action::Single, |_| {});
            }),
            ("same picture again", |session| {
                put(session, 0, "first.png");
            }),
            ("refused picture", |session| {
                let opening = ask(session, 0);
                session.receive_picture(0, opening, Err("refused".to_owned()));
            }),
            ("present symmetry", |session| {
                command(session, Action::Single, Command::ZoomIn);
                choose_symmetry(session, "*442");
                assert_eq!(session.view(), View::HOME);
            }),
        ];
        for (name, action) in actions {
            let mut session = edited();
            paint(&mut session, red());
            let painted = session.artwork.clone();
            assert!(session.undo());
            let before = session.artwork.clone();
            action(&mut session);
            assert_eq!(session.artwork, before, "{name}");
            assert!(!session.can_undo() && session.can_redo(), "{name}");
            assert!(!session.undo(), "{name}");
            assert!(session.redo(), "{name}");
            assert_eq!(session.artwork, painted, "{name}");
        }
    }

    #[test]
    fn new_step_discards_the_steps_that_could_be_redone() {
        let mut session = edited();
        paint(&mut session, red());
        assert!(session.undo());
        session.act(Action::ScalePicture, |session| session.scale_picture(60.0));
        assert!(!session.can_redo());
        assert!(!session.redo());
        assert_eq!(undo_all(&mut session).len(), 2);
    }

    #[test]
    fn run_ends_with_anything_else_that_the_artist_does() {
        let scale = |session: &mut Session| {
            session.act(Action::ScalePicture, |session| session.scale_picture(60.0));
        };
        let between: [(&str, Act, usize); 5] = [
            ("nothing", |_| {}, 2),
            (
                "turn",
                |session| {
                    session.act(Action::TurnPicture, |session| session.turn_picture(60.0));
                },
                4,
            ),
            (
                "arrow key",
                |session| command(session, Action::ArrowKeys, Command::GoLeft),
                4,
            ),
            (
                "view",
                |session| command(session, Action::Single, Command::ZoomIn),
                3,
            ),
            (
                "request",
                |session| {
                    let opening = ask(session, 0);
                    session.receive_picture(0, opening, Err("refused".to_owned()));
                },
                3,
            ),
        ];
        for (name, act, states) in between {
            let mut session = edited();
            scale(&mut session);
            scale(&mut session);
            act(&mut session);
            scale(&mut session);
            assert_eq!(undo_all(&mut session).len(), states, "{name}");
        }
    }

    #[test]
    fn undo_and_redo_wait_for_the_end_of_a_drag_or_a_slider_change() {
        let mut session = edited();
        paint(&mut session, red());
        paint(&mut session, Colour::WHITE);
        assert!(session.undo());
        let begin: [(&str, Act); 3] = [
            ("drag", |session| {
                session.act(Action::Drag, |session| session.grab(Grip::Slide, AT));
            }),
            ("source", |session| {
                session.act(Action::Drag, |session| session.grab_source(SIZE, MIDDLE));
            }),
            ("slider", |session| slide(session, 200)),
        ];
        for (name, begin) in begin {
            begin(&mut session);
            let before = session.artwork.clone();
            assert!(!session.undo() && !session.redo(), "{name}");
            assert_eq!(session.artwork, before, "{name}");
            release(&mut session);
            session.act(Action::Drag, Session::release_source);
            assert!(session.can_redo(), "{name}");
        }
        assert!(session.redo());
    }

    #[test]
    fn slider_that_is_never_released_ends_with_the_next_action() {
        let mut session = edited();
        slide(&mut session, 10);
        select(&mut session, 1);
        assert!(session.undo());
        assert!(!session.can_undo());
    }

    #[test]
    fn escape_restores_the_placement_and_the_view_from_the_press() {
        for in_source_panel in [false, true] {
            let mut session = edited();
            let (before, view) = (session.artwork.clone(), session.view());
            if in_source_panel {
                session.act(Action::Drag, |session| session.grab_source(SIZE, MIDDLE));
                session.act(Action::Drag, |session| {
                    session.drag_source(SIZE, MIDDLE + STEP);
                });
            } else {
                drag_by(&mut session, STEP);
            }
            assert_ne!(session.artwork, before);
            session.act(Action::ScalePicture, |session| session.scale_picture(60.0));
            session.act(Action::Single, |session| session.scroll(AT, 60.0));
            assert_ne!(session.view(), view);
            command(&mut session, Action::Drag, Command::Cancel);
            assert_eq!(session.artwork, before);
            assert_eq!(session.view(), view);
            assert!(session.is_editing() && !session.is_dragging());
            assert!(!session.can_undo());
        }
    }

    #[test]
    fn picture_that_arrives_splits_a_drag_and_escape_keeps_the_part_before_it() {
        let mut session = edited();
        let other = 1 - session.selected();
        let opening = ask(&mut session, other);
        drag_by(&mut session, STEP);
        let moved = placement(&session);
        session.receive_picture(other, opening, Ok(picture("late.png")));
        let arrived = session.artwork.clone();
        session.act(Action::Drag, |session| {
            session.drag(AT + 2.0 * STEP, DragPath::Free);
        });
        assert_ne!(placement(&session), moved);
        command(&mut session, Action::Drag, Command::Cancel);
        assert_eq!(session.artwork, arrived);
        assert_eq!(placement(&session), moved);
        assert_eq!(undo_all(&mut session).len(), 3);
    }

    #[test]
    fn symmetry_that_arrives_ends_a_drag_a_slider_change_and_a_run() {
        let begin: [(&str, Act); 3] = [
            ("drag", |session| drag_by(session, STEP)),
            ("slider", |session| slide(session, 10)),
            ("run", |session| {
                session.act(Action::ScalePicture, |session| session.scale_picture(60.0));
            }),
        ];
        for (name, begin) in begin {
            let mut session = edited();
            let number = ask_symmetry(&mut session);
            begin(&mut session);
            let changed = session.artwork.clone();
            receive_symmetry(&mut session, number, "*632");
            assert!(session.undo(), "{name}");
            assert_eq!(session.artwork, changed, "{name}");
            assert_eq!(undo_all(&mut session).len(), 2, "{name}");
        }
    }

    #[test]
    fn result_of_a_search_keeps_a_drag_and_the_end_of_the_editing_ends_one() {
        let mut session = session("*732");
        put(&mut session, 0, "first.png");
        choose_tiles(&mut session, Some(0));
        draw(&mut session);
        session.act(Action::Drag, |session| session.grab(Grip::Slide, AT));
        search(&mut session);
        assert!(session.is_dragging());
        release(&mut session);
        assert_eq!(undo_all(&mut session).len(), 3);

        let mut session = edited();
        drag_by(&mut session, STEP);
        let other = 1 - session.selected();
        select(&mut session, other);
        assert!(!session.is_dragging());
        assert!(session.undo());
        assert!(!session.can_undo());
    }

    #[test]
    fn undo_withdraws_the_latest_request_and_leaves_the_artwork() {
        let mut session = edited();
        paint(&mut session, red());
        let before = session.artwork.clone();
        let number = ask_symmetry(&mut session);
        let openings = [0, 1].map(|slot| ask(&mut session, slot));
        for _ in 0..3 {
            assert!(session.can_undo());
            assert!(session.undo());
            assert_eq!(session.artwork, before);
            assert!(!session.can_redo());
        }
        for (slot, opening) in openings.into_iter().enumerate() {
            session.receive_picture(slot, opening, Ok(picture("late.png")));
        }
        receive_symmetry(&mut session, number, "*632");
        assert_eq!(session.artwork, before);
        assert!(session.undo());
        assert_ne!(session.artwork, before);
    }

    #[test]
    fn withdrawal_takes_the_latest_request_first() {
        let mut session = edited();
        let first = ask(&mut session, 0);
        let second = ask(&mut session, 1);
        assert!(session.undo());
        session.receive_picture(1, second, Ok(picture("second.png")));
        assert!(session.history.past.is_empty());
        session.receive_picture(0, first, Ok(picture("late.png")));
        assert_eq!(undo_all(&mut session).len(), 2);
    }

    #[test]
    fn replaced_request_no_longer_counts() {
        let mut session = edited();
        ask(&mut session, 0);
        ask(&mut session, 0);
        ask_symmetry(&mut session);
        ask_symmetry(&mut session);
        assert!(session.undo() && session.undo());
        assert!(!session.can_undo());
        ask_symmetry(&mut session);
        session.act(Action::Single, Session::forget_symmetry);
        let selected = session.selected();
        ask(&mut session, selected);
        session.act(Action::Single, Session::remove_picture);
        assert_eq!(undo_all(&mut session).len(), 2);
    }

    #[test]
    fn requests_go_on_after_a_redo_and_make_their_step_when_they_apply() {
        let mut session = edited();
        paint(&mut session, red());
        assert!(session.undo());
        let opening = ask(&mut session, 0);
        let number = ask_symmetry(&mut session);
        assert!(session.can_redo());
        assert!(session.redo());
        let painted = session.artwork.clone();
        session.receive_picture(0, opening, Ok(picture("late.png")));
        let opened = session.artwork.clone();
        receive_symmetry(&mut session, number, "*632");
        assert!(session.undo());
        assert_eq!(session.artwork, opened);
        assert!(session.undo());
        assert_eq!(session.artwork, painted);
    }

    #[test]
    fn redo_withdraws_an_opening_whose_slot_is_gone() {
        let mut session = session("*732");
        choose_tiles(&mut session, Some(1));
        choose_tiles(&mut session, None);
        assert!(session.undo());
        search(&mut session);
        assert_eq!(session.slots().active(), 3);
        let kept = ask(&mut session, 1);
        let gone = ask(&mut session, 2);
        assert!(session.redo());
        assert_eq!(session.slots().count(), 2);
        session.receive_picture(2, gone, Err("refused".to_owned()));
        assert_eq!(session.problem(2), None);
        session.receive_picture(1, kept, Ok(picture("kept.png")));
        assert!(session.slots().has_pictures());
    }

    #[test]
    fn first_symmetry_makes_no_step_and_cannot_be_withdrawn() {
        let mut session = Session::new();
        let first = ask_symmetry(&mut session);
        assert!(!session.can_undo() && !session.undo());
        session.act(Action::Single, |session| {
            session.set_look(session.look().with_border(0.01));
        });
        session.act(Action::Slide, |session| {
            session.set_look(session.look().with_border(0.015));
        });
        receive_symmetry(&mut session, first, "*442");
        assert!(session.symmetry().is_some());
        assert!(!session.can_undo() && !session.undo());
    }

    #[test]
    fn result_of_a_search_makes_no_step_and_applies_to_each_state_with_its_polygons() {
        let mut session = session("*732");
        put(&mut session, 0, "first.png");
        choose_tiles(&mut session, Some(1));
        paint(&mut session, red());
        assert!(session.undo() && session.undo());
        let basic = session.artwork.clone();
        search_for(&mut session, 1);
        assert_eq!(session.artwork, basic);
        assert!(session.redo());
        assert!(!session.awaits_arrangement());
        assert!(session.take_search().is_none());
        assert_eq!(session.slots().active(), 3);
        assert!(session.slots().shown_picture(0).is_some());
        assert!(session.redo());
        assert_eq!(session.slots().active(), 3);
        let slot = session.slots().get(0).expect("the slot exists");
        assert_eq!(slot.colour, red());
        assert!(session.undo() && session.undo());
        assert_eq!(session.artwork, basic);
    }

    fn search_for(session: &mut Session, polygons: usize) {
        let symmetry = session.symmetry().expect("a symmetry is applied");
        let tiling = symmetry.tilings.get(polygons).cloned();
        let tiling: RegularTiling = tiling.expect("the symmetry has the polygons");
        let arrangement = Arrangement::search(&tiling, SearchBudget::DEFAULT);
        session.receive_arrangement(tiling, arrangement);
    }

    #[test]
    fn restored_polygons_without_a_result_wait_for_the_search() {
        let mut session = session("*732");
        choose_tiles(&mut session, Some(1));
        choose_tiles(&mut session, None);
        assert!(session.undo());
        assert!(session.awaits_arrangement());
        search(&mut session);
        assert!(!session.awaits_arrangement());
        assert_eq!(session.slots().active(), 3);
        assert!(session.can_redo());
        assert!(session.undo());
        assert!(!session.can_undo());
    }

    #[test]
    fn slider_change_there_and_back_makes_no_step_when_a_search_ends_during_it() {
        let mut session = session("*732");
        choose_tiles(&mut session, Some(1));
        let colour = session.slots().get(0).expect("the slot exists").colour;
        slide(&mut session, 10);
        search(&mut session);
        session.act(Action::Slide, |session| session.paint(colour));
        session.act(Action::Single, |_| {});
        assert_eq!(undo_all(&mut session).len(), 2);
    }

    #[test]
    fn view_returns_only_with_the_symmetry() {
        let mut session = edited();
        paint(&mut session, red());
        command(&mut session, Action::Single, Command::ZoomIn);
        let plane = session.view();
        assert!(session.undo());
        assert_eq!(session.view(), plane);
        assert!(session.redo());
        assert_eq!(session.view(), plane);
        choose_symmetry(&mut session, "*642");
        draw(&mut session);
        command(&mut session, Action::Single, Command::ZoomOut);
        let hyperbolic = session.view();
        assert_ne!(hyperbolic, View::HOME);
        assert!(session.undo());
        assert_eq!(session.view(), plane);
        draw(&mut session);
        command(&mut session, Action::Single, Command::ZoomIn);
        let nearer = session.view();
        assert_ne!(nearer, plane);
        assert!(session.redo());
        assert_eq!(session.view(), hyperbolic);
        assert!(session.undo());
        assert_eq!(session.view(), nearer);
        choose_tiles(&mut session, Some(0));
        assert!(session.undo());
        assert_eq!(session.view(), nearer);
    }

    #[test]
    fn editing_ends_only_with_a_change_of_the_symmetry_or_the_tiles() {
        let mut session = edited();
        choose_tiles(&mut session, Some(0));
        assert!(session.undo());
        draw(&mut session);
        select(&mut session, 1);
        paint(&mut session, red());
        click(&mut session);
        assert!(session.undo());
        assert!(session.is_editing());
        assert!(session.redo() && session.is_editing());
        assert!(session.undo());
        choose_tiles(&mut session, Some(0));
        draw(&mut session);
        assert!(session.undo());
        assert!(!session.is_editing());
    }

    #[test]
    fn slot_a_is_selected_when_the_selected_slot_leaves_the_list() {
        let mut session = session("*442");
        let opening = ask(&mut session, 1);
        choose_symmetry(&mut session, "732");
        session.receive_picture(1, opening, Ok(picture("late.png")));
        select(&mut session, 1);
        assert_eq!(session.selected(), 1);
        assert!(session.undo());
        assert_eq!(session.slots().listed().count(), 1);
        assert_eq!(session.selected(), 0);
    }

    #[test]
    fn undo_and_redo_clear_the_messages_about_entries_and_pictures() {
        let pairs: [[Go; 2]; 2] = [
            [Session::undo, Session::redo],
            [Session::undo, Session::undo],
        ];
        for steps in pairs {
            let mut session = edited();
            paint(&mut session, red());
            paint(&mut session, Colour::WHITE);
            for step in steps {
                let opening = ask(&mut session, 0);
                session.receive_picture(0, opening, Err("refused".to_owned()));
                session.act(Action::Single, |session| {
                    session.enter_placement(PlacementField::Right, "wide");
                });
                assert!(session.problem(0).is_some() && session.entry_refused());
                assert!(step(&mut session));
                assert!(session.problem(0).is_none() && !session.entry_refused());
            }
        }
    }

    #[test]
    fn undo_that_withdraws_a_request_clears_the_messages() {
        let mut session = edited();
        let refused = ask(&mut session, 0);
        session.receive_picture(0, refused, Err("refused".to_owned()));
        ask(&mut session, 1);
        session.act(Action::Single, |session| {
            session.enter_placement(PlacementField::Right, "wide");
        });
        assert!(session.problem(0).is_some() && session.entry_refused());
        let before = session.artwork.clone();
        assert!(session.undo());
        assert!(session.problem(0).is_none() && !session.entry_refused());
        assert_eq!(session.artwork, before);
    }

    #[test]
    fn result_during_a_drag_that_has_changed_nothing_is_one_step() {
        let arrivals: [(&str, Act); 2] = [
            ("picture", |session| {
                let other = 1 - session.selected();
                let opening = ask(session, other);
                session.act(Action::Drag, |session| session.grab(Grip::Slide, AT));
                session.receive_picture(other, opening, Ok(picture("late.png")));
            }),
            ("symmetry", |session| {
                let number = ask_symmetry(session);
                session.act(Action::Drag, |session| session.grab(Grip::Slide, AT));
                receive_symmetry(session, number, "*632");
            }),
        ];
        for (name, arrive) in arrivals {
            let mut session = edited();
            arrive(&mut session);
            release(&mut session);
            assert_eq!(undo_all(&mut session).len(), 2, "{name}");
        }
    }

    #[test]
    fn undo_and_redo_are_not_offered_while_a_drag_moves() {
        let mut session = edited();
        paint(&mut session, red());
        paint(&mut session, Colour::WHITE);
        assert!(session.undo());
        let offered = |session: &Session| (session.can_undo(), session.can_redo());
        session.act(Action::Drag, |session| session.grab(Grip::Turn, AT));
        assert_eq!(offered(&session), (true, true));
        session.act(Action::Drag, |session| {
            session.drag(AT + STEP, DragPath::Free);
        });
        assert_eq!(offered(&session), (false, false));
        session.act(Action::Drag, |session| session.release(Grip::Turn));
        assert_eq!(offered(&session), (true, true));
        session.act(Action::Drag, |session| session.grab_source(SIZE, MIDDLE));
        assert_eq!(offered(&session), (false, false));
        session.act(Action::Drag, Session::release_source);
        assert_eq!(offered(&session), (true, true));
    }

    #[test]
    fn equal_picture_that_arrives_leaves_the_present_one_in_its_place() {
        let mut session = edited();
        let shown = |session: &Session| {
            let slot = session.slots().get(0).expect("the slot exists");
            Rc::clone(slot.picture.as_ref().expect("the slot has a picture"))
        };
        let present = shown(&session);
        put(&mut session, 0, "first.png");
        assert!(Rc::ptr_eq(&present, &shown(&session)));
        put(&mut session, 0, "second.png");
        assert_eq!(shown(&session).name, "second.png");
    }

    #[test]
    fn removed_and_replaced_pictures_return() {
        let mut session = edited();
        put(&mut session, 0, "second.png");
        select(&mut session, 0);
        session.act(Action::Single, Session::remove_picture);
        let name = |session: &Session| {
            let picture = session.slots().shown_picture(0);
            picture.map(|picture| picture.name.clone())
        };
        assert_eq!(name(&session), None);
        assert!(session.undo());
        assert_eq!(name(&session).as_deref(), Some("second.png"));
        assert!(session.undo());
        assert_eq!(name(&session).as_deref(), Some("first.png"));
    }
}
