use core::num::NonZeroU8;

use escher_render::HyperbolicModel;
use glam::DVec2;

use super::{FrameProblem, Session, Shown, TURN_STEP};
use crate::ring::{AUTOMATIC, Layouts, Refusal, is_ring};

#[derive(Debug)]
pub(super) struct RingMemory {
    last: HyperbolicModel,
    layouts: Option<Layouts>,
    pub(super) is_wanted: bool,
}

impl Default for RingMemory {
    fn default() -> Self {
        Self {
            last: AUTOMATIC,
            layouts: None,
            is_wanted: false,
        }
    }
}

impl Session {
    pub(crate) fn choose_model(&mut self, model: HyperbolicModel) {
        self.ring.is_wanted = false;
        if self.model != model {
            if is_ring(self.model) {
                self.ring.last = self.model;
            }
            self.model = model;
            self.change_place();
            self.restart_gesture();
        }
    }

    pub(crate) fn choose_ring(&mut self) {
        if is_ring(self.model) {
            return;
        }
        self.at_pan_limit = false;
        if self.refused_ring().is_some() {
            self.ring.is_wanted = true;
            return;
        }
        self.choose_model(self.ring.last);
    }

    pub(crate) fn choose_layout(&mut self, side: Option<u32>) {
        if let HyperbolicModel::Ring { repeats, .. } = self.model {
            self.choose_model(HyperbolicModel::Ring { side, repeats });
        }
    }

    pub(crate) fn choose_repeats(&mut self, repeats: Option<NonZeroU8>) {
        if let HyperbolicModel::Ring { side, .. } = self.model {
            self.choose_model(HyperbolicModel::Ring { side, repeats });
        }
    }

    pub(crate) fn receive_layouts(&mut self, layouts: Layouts) {
        self.ring.layouts = Some(layouts);
    }

    fn present_layouts(&self) -> Option<&Layouts> {
        self.ring
            .layouts
            .as_ref()
            .filter(|layouts| (layouts.number, layouts.formed) == (self.laid, self.formed))
    }

    pub(crate) fn closing_layouts(&self) -> &[u32] {
        let layouts = self.ring.layouts.as_ref();
        layouts.map_or(&[], |layouts| layouts.sides.as_deref().unwrap_or(&[]))
    }

    pub(crate) fn refused_ring(&self) -> Option<Refusal> {
        let layouts = self.present_layouts().filter(|_| !is_ring(self.model))?;
        layouts.sides.as_ref().err().copied()
    }

    pub(crate) fn open_ring(&self) -> Option<Refusal> {
        match self.frame_problem {
            Some(FrameProblem::OpenRing(refusal)) => Some(refusal),
            Some(FrameProblem::Other(_)) | None => None,
        }
    }

    pub(crate) fn ring_hint(&self) -> Option<&'static str> {
        let wanted = || self.refused_ring().filter(|_| self.ring.is_wanted);
        self.open_ring_hint()
            .or_else(|| Some(wanted()?.reason(&self.artwork.tiles)))
    }

    pub(crate) fn open_ring_hint(&self) -> Option<&'static str> {
        Some(self.open_ring()?.hint(&self.artwork.tiles))
    }

    pub(crate) fn drawn_ring(&self) -> Option<escher_render::Ring> {
        if self.open_ring().is_some() {
            return None;
        }
        self.shown_tiles()?.renderer.ring()
    }

    pub(super) fn follow_layout(&mut self, shown: &Shown) {
        if !self.has_unsaved_work() {
            return;
        }
        if let HyperbolicModel::Ring {
            side: side @ Some(_),
            ..
        } = &mut self.model
            && shown.place == self.place
            && shown.formed == self.formed
            && let Some(ring) = shown.renderer.ring()
            && *side != Some(ring.side())
        {
            *side = None;
        }
    }

    pub(super) fn shows_ring(&self) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|shown| shown.renderer.ring().is_some())
    }

    pub(super) fn step_around(&mut self, direction: DVec2) {
        self.turn(-direction.x * TURN_STEP.to_radians());
    }

    pub(super) fn drag_ring(&mut self, last: DVec2, at: DVec2) {
        let (Some(gesture), Some(shown)) = (self.gesture, &self.shown) else {
            return;
        };
        let renderer = &shown.renderer;
        let is_drawn = |place| renderer.shows(gesture.view, self.pixels(shown, place));
        let middle = self.middle();
        let nearest = nearest_on(last, at, middle);
        let crosses_the_hole =
            !is_drawn(nearest) && nearest.distance(middle) < gesture.from.distance(middle);
        if crosses_the_hole || !is_drawn(gesture.from) {
            self.restart_gesture();
            return;
        }
        let [from, to] = [gesture.from, at].map(|place| self.pixels(shown, place));
        if let Some(view) = renderer.dragged(gesture.view, from, to) {
            self.set_view(view);
        }
    }
}

fn nearest_on(start: DVec2, end: DVec2, place: DVec2) -> DVec2 {
    let along = end - start;
    let share = (place - start).dot(along) / along.length_squared();
    if share.is_finite() {
        start + along * share.clamp(0.0, 1.0)
    } else {
        start
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU8;
    use std::sync::Arc;

    use escher_group::{Colouring, SearchBudget};
    use escher_render::{HyperbolicModel, View};
    use escher_scene::{ChosenColouring, colourings_with, default_colours};
    use glam::DVec2;

    use super::super::tests::{MIDDLE, apply, search, session, shown, symmetry};
    use super::super::{
        Action, Command, DragPath, Failure, FrameProblem, Grip, Message, Session, Shown,
    };
    use crate::look::Look;
    use crate::ring::{AUTOMATIC, Layouts, Refusal, is_ring};
    use crate::tiles::{ColouredTiles, Tiles};

    fn draw(session: &mut Session) {
        let shown = shown(session, session.laid, 1.0);
        assert!(session.show(shown));
    }

    fn ring(text: &str) -> Session {
        let mut session = session(text);
        session.choose_ring();
        draw(&mut session);
        session
    }

    fn on_the_ring(degrees: f64) -> DVec2 {
        MIDDLE + 100.0 * DVec2::from_angle(degrees.to_radians())
    }

    fn drag_through(session: &mut Session, places: &[DVec2]) -> Vec<f64> {
        let mut turns = Vec::new();
        for &place in places {
            session.drag(place, DragPath::Free);
            turns.push(session.view().turn());
        }
        turns
    }

    fn layouts(session: &Session, sides: Result<Vec<u32>, Refusal>) -> Layouts {
        Layouts {
            number: session.laid,
            formed: session.formed,
            sides,
        }
    }

    #[test]
    fn every_button_turns_the_ring_with_the_pointer() {
        for grip in [Grip::Slide, Grip::Pan, Grip::Turn] {
            let mut session = ring("*732");
            session.grab(grip, on_the_ring(0.0));
            let turns = drag_through(&mut session, &[on_the_ring(20.0), on_the_ring(50.0)]);
            assert_eq!(session.view().centre(), View::HOME.centre());
            for (turn, degrees) in turns.iter().zip([20.0_f64, 50.0]) {
                let error = turn.abs() - degrees.to_radians();
                assert!(error.abs() < 1.0e-9, "{grip:?}: {turn}");
            }
            assert_eq!(turns[0].signum(), turns[1].signum());
        }
    }

    #[test]
    fn drag_across_the_hole_neither_jumps_nor_ends() {
        let middle = [MIDDLE + DVec2::new(5.0, 1.0)];
        for stops in [&[][..], &middle[..]] {
            let mut session = ring("*732");
            session.grab(Grip::Slide, on_the_ring(0.0));
            let before = drag_through(&mut session, &[on_the_ring(10.0)])[0];
            for turn in drag_through(&mut session, stops) {
                assert_eq!(turn, before);
            }
            let after = drag_through(&mut session, &[on_the_ring(180.0)])[0];
            assert_eq!(after, before);
            let turned = drag_through(&mut session, &[on_the_ring(190.0)])[0];
            assert!((turned - 2.0 * before).abs() < 1.0e-9, "{turned}, {before}");
        }
    }

    #[test]
    fn drag_that_leaves_the_ring_outwards_goes_on_where_it_returns() {
        let mut session = ring("*732");
        session.act(Action::Drag, |session| {
            session.grab(Grip::Slide, on_the_ring(0.0));
        });
        let [first, second] = [40.0, 60.0].map(|y| MIDDLE + DVec2::new(190.0, y));
        let places = [on_the_ring(10.0), first, second, on_the_ring(30.0)];
        let turns = drag_through(&mut session, &places);
        assert_eq!([turns[1], turns[2]], [turns[0]; 2]);
        assert!((turns[3] - 3.0 * turns[0]).abs() < 1.0e-9, "{turns:?}");
        assert_eq!(session.message(), Message::None);
        session.command(Command::Cancel);
        assert_eq!(session.view(), View::HOME);
        drag_through(&mut session, &[on_the_ring(50.0)]);
        assert_eq!(session.view(), View::HOME);
    }

    #[test]
    fn drag_from_the_hole_starts_when_it_reaches_the_ring() {
        let mut session = ring("*732");
        session.grab(Grip::Slide, MIDDLE);
        let turns = drag_through(&mut session, &[on_the_ring(0.0), on_the_ring(10.0)]);
        assert_eq!(turns[0], 0.0);
        assert!((turns[1].abs() - 10.0_f64.to_radians()).abs() < 1.0e-9);
    }

    #[test]
    fn arrow_keys_turn_the_ring_and_home_brings_it_back() {
        let mut session = ring("*732");
        for (direction, degrees) in [
            (DVec2::new(-1.0, 0.0), 5.0_f64),
            (DVec2::new(1.0, 0.0), -5.0),
            (DVec2::new(0.0, 1.0), 0.0),
            (DVec2::new(0.0, -1.0), 0.0),
        ] {
            session.go(direction);
            let error = session.view().turn() - degrees.to_radians();
            assert!(error.abs() < 1.0e-12, "{direction}: {error}");
            session.command(Command::Home);
            assert_eq!(session.view(), View::HOME);
        }
    }

    #[test]
    fn ring_returns_with_its_values_and_leaves_undo_alone() {
        let mut session = session("*732");
        session.act(Action::Single, Session::choose_ring);
        assert_eq!(session.model(), AUTOMATIC);
        let chosen = HyperbolicModel::Ring {
            side: Some(1),
            repeats: NonZeroU8::new(3),
        };
        session.act(Action::Single, |session| session.choose_layout(Some(1)));
        session.act(Action::Single, |session| {
            session.choose_repeats(NonZeroU8::new(3));
        });
        session.act(Action::Single, Session::choose_ring);
        assert_eq!(session.model(), chosen);
        session.act(Action::Single, |session| {
            session.choose_model(HyperbolicModel::Band);
        });
        session.choose_repeats(None);
        session.choose_layout(None);
        assert_eq!(session.model(), HyperbolicModel::Band);
        session.act(Action::Single, Session::choose_ring);
        assert_eq!(session.model(), chosen);
        assert!(!session.can_undo());
    }

    #[test]
    fn layout_that_the_picture_does_not_use_returns_to_automatic() {
        let mut session = ring("*732");
        let saved = session.document().expect("a symmetry is applied");
        session.mark_saved(saved);
        let other = shown(&session, session.laid, 1.0);
        let used = session.drawn_ring().expect("a ring is shown").side();
        session.choose_layout(Some(used));
        draw(&mut session);
        assert!(
            matches!(session.model(), HyperbolicModel::Ring { side: Some(side), .. } if side == used)
        );
        session.choose_layout(Some(used + 1));
        let present = session.model();
        assert!(session.show(shown_again(&other, session.place - 1)));
        assert_eq!(session.model(), present);
        assert!(session.show(shown_again(&other, session.place)));
        assert_eq!(session.model(), AUTOMATIC);
    }

    #[test]
    fn stored_layout_stays_until_a_change_when_the_picture_does_not_use_it() {
        let mut session = ring("*732");
        let other = shown(&session, session.laid, 1.0);
        let used = session.drawn_ring().expect("a ring is shown").side();
        session.choose_layout(Some(used + 1));
        let stored = session.model();
        let saved = session.document().expect("a symmetry is applied");
        session.mark_saved(saved);
        session.command(Command::TurnLeft);
        assert!(session.show(shown_again(&other, session.place)));
        assert_eq!(session.model(), stored);
        assert!(!session.has_unsaved_work());
        session.set_look(Look::DEFAULT.with_border(0.0));
        assert!(session.show(shown_again(&other, session.place)));
        assert_eq!(session.model(), AUTOMATIC);
    }

    fn shown_again(shown: &Shown, place: u64) -> Shown {
        Shown {
            place,
            renderer: Arc::clone(&shown.renderer),
            ..*shown
        }
    }

    #[test]
    fn hint_stays_until_a_picture_and_refuses_the_export() {
        let hint = "The colours do not match where the ring closes. Try another colouring.";
        let mut session = ring("*732");
        session.measure_canvas(400, 300);
        assert!(session.image_request().is_some());
        let failure = Failure {
            number: session.laid,
            problem: FrameProblem::OpenRing(Refusal::Unmatched),
        };
        session.report(failure);
        assert_eq!(session.message(), Message::Problem(hint.to_owned()));
        assert!(session.image_request().is_none());
        assert!(session.has_picture() && is_ring(session.model()));
        session.receive_symmetry(symmetry("*642"));
        assert_eq!(session.message(), Message::Problem(hint.to_owned()));
        draw(&mut session);
        assert_eq!(session.message(), Message::None);
        assert!(session.image_request().is_some());
    }

    #[test]
    fn hint_for_pictures_on_polygons_names_the_arrangement() {
        let mut session = session("*732");
        session.choose_tiles(Some(0));
        search(&mut session);
        let problem = FrameProblem::OpenRing(Refusal::Unmatched);
        let number = session.laid;
        session.report(Failure { number, problem });
        let hint = "The pictures do not match where the ring closes. Try another arrangement.";
        assert_eq!(session.message(), Message::Problem(hint.to_owned()));
    }

    #[test]
    fn reason_for_a_refused_ring_takes_the_place_of_the_pan_limit() {
        let mut session = session("*642");
        let refused = layouts(&session, Err(Refusal::TooLong));
        session.receive_layouts(refused);
        for _ in 0..100 {
            session.command(Command::GoLeft);
        }
        assert_eq!(session.message(), Message::PanLimit);
        session.choose_ring();
        let reason = "This tiling repeats too rarely to close into a ring.";
        assert_eq!(session.message(), Message::Problem(reason.to_owned()));
    }

    #[test]
    fn answers_for_an_old_shape_change_neither_the_layout_nor_the_ring() {
        let mut session = ring("*22222");
        let saved = session.document().expect("a symmetry is applied");
        session.mark_saved(saved);
        let old = shown(&session, session.laid, 1.0);
        let other = session.drawn_ring().expect("a ring is shown").side() + 1;
        let refused = layouts(&session, Err(Refusal::Unmatched));
        session.choose_layout(Some(other));
        let present = session.model();
        let value = session.shape().expect("it has a shape").values()[0];
        session.set_shape_value(0, value + 0.1);
        assert_ne!(old.formed, session.formed);
        assert!(session.show(shown_again(&old, session.place)));
        assert_eq!(session.model(), present);
        session.choose_model(HyperbolicModel::Disk);
        session.receive_layouts(refused);
        assert_eq!(session.refused_ring(), None);
        session.choose_ring();
        assert_eq!(session.model(), present);
    }

    #[test]
    fn ring_that_cannot_close_is_not_chosen_and_says_why() {
        for (refusal, reason) in [
            (
                Refusal::Unmatched,
                "The colours do not match where the ring closes. Try another colouring.",
            ),
            (
                Refusal::TooLong,
                "This tiling repeats too rarely to close into a ring.",
            ),
        ] {
            let mut session = session("*732");
            let refused = layouts(&session, Err(refusal));
            session.receive_layouts(refused);
            assert_eq!(session.message(), Message::None);
            session.choose_ring();
            assert_eq!(session.model(), HyperbolicModel::Disk);
            assert_eq!(session.message(), Message::Problem(reason.to_owned()));
            apply(&mut session, "*642");
            assert_eq!(session.message(), Message::None);
            assert_eq!(session.refused_ring(), None);
            session.choose_ring();
            assert!(is_ring(session.model()));
        }
    }

    #[test]
    fn layouts_name_the_sides_that_close_in_the_present_colours() {
        let sides = |session: &mut Session| {
            let request = session.take_request().expect("the tiling changed");
            Layouts::of(&request).map(|layouts| layouts.sides)
        };
        let mut session = session("*732");
        session.command(Command::ZoomIn);
        assert_eq!(sides(&mut session), Some(Ok(vec![0, 1, 2])));
        for (text, colours, id, expected) in [
            ("*433", 10, "10a", Err(Refusal::Unmatched)),
            ("*642", 11, "11a", Ok(vec![0, 1])),
        ] {
            apply(&mut session, text);
            let present = session.symmetry().expect("a symmetry is applied");
            let found = colourings_with(&present.domain, colours, SearchBudget::DEFAULT);
            let found = found.expect("the search ends");
            let named = |colouring: &&Colouring| colouring.id().to_string() == id;
            let colouring = found
                .list()
                .iter()
                .find(named)
                .expect("it is found")
                .clone();
            let colours = default_colours(colours).expect("there are colours");
            let tiles = ColouredTiles::new(ChosenColouring::from(colouring), colours);
            session.artwork.tiles = Tiles::Basic(Some(Arc::new(tiles)));
            session.start_tiles();
            assert_eq!(sides(&mut session), Some(expected), "{text}");
        }
        apply(&mut session, "*(100)(100)(100)");
        session.command(Command::ZoomIn);
        assert_eq!(sides(&mut session), Some(Err(Refusal::TooLong)));
        apply(&mut session, "*442");
        session.command(Command::ZoomIn);
        assert_eq!(sides(&mut session), Some(Ok(Vec::new())));
    }
}
