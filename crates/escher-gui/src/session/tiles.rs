use std::sync::Arc;

use escher_scene::PolygonTiling;

use super::choices::Known;
use super::{FrameProblem, Session};
use crate::fit::Fits;
use crate::gallery::Entry;
use crate::search::{Finding, Search};
use crate::tiles::{Arrangement, Tiles, no_pictures};

#[derive(Debug, Default)]
pub(super) struct Arrangements {
    known: Vec<(PolygonTiling, Arrangement)>,
}

impl Arrangements {
    pub(super) fn find(&self, tiling: &PolygonTiling) -> Option<&Arrangement> {
        let mut known = self.known.iter();
        known
            .find(|(known, _)| known == tiling)
            .map(|(_, arrangement)| arrangement)
    }

    pub(super) fn learn(&mut self, known: Option<(PolygonTiling, Arrangement)>) {
        self.known.extend(known);
    }

    pub(super) fn settle(&self, tiles: &mut Tiles) {
        if let Tiles::Polygons {
            tiling,
            arrangement,
        } = tiles
            && let Some(known) = self.find(tiling)
            && let Some(settled) = arrangement.settled(known)
        {
            *arrangement = settled;
        }
    }
}

impl Session {
    pub(crate) fn tiles(&self) -> &Tiles {
        &self.artwork.tiles
    }

    pub(crate) fn awaits_arrangement(&self) -> bool {
        matches!(
            self.artwork.tiles,
            Tiles::Polygons {
                arrangement: Arrangement::Awaited,
                ..
            }
        )
    }

    pub(crate) fn choose_tiles(&mut self, polygons: Option<usize>) {
        let Some(symmetry) = &self.artwork.symmetry else {
            return;
        };
        let tiling = polygons.and_then(|index| symmetry.tilings.get(index));
        if tiling.is_some() == polygons.is_some() {
            self.change_tiles(tiling.cloned());
        }
    }

    pub(crate) fn shows_plain_polygons(&self) -> bool {
        matches!(
            &self.artwork.tiles,
            Tiles::Polygons {
                tiling,
                arrangement: Arrangement::Plain(_) | Arrangement::Missing(_),
            } if tiling.has_several_kinds()
        )
    }

    pub(crate) fn offers_arrangements(&self) -> bool {
        self.artwork.tiles.tiling().is_some()
            && self
                .numbers()
                .into_iter()
                .any(|number| matches!(self.known(number), Known::Listed(1..)))
    }

    pub(crate) fn no_pictures(&self) -> Option<String> {
        let Tiles::Polygons {
            tiling,
            arrangement,
        } = &self.artwork.tiles
        else {
            return None;
        };
        if let Arrangement::Found { .. } | Arrangement::Plain(Some(_)) = arrangement {
            return None;
        }
        if let Some(refusal) = tiling.picture_refusal() {
            return Some(no_pictures(refusal));
        }
        match self.arrangements.find(tiling)? {
            Arrangement::Missing(reason) if self.offers_arrangements() => Some(format!(
                "{reason} To use pictures, click a small picture below."
            )),
            Arrangement::Missing(reason) => Some(reason.clone()),
            _ => None,
        }
    }

    pub(crate) fn choose_plain_polygons(&mut self, is_plain: bool) {
        let changes = is_plain != self.shows_plain_polygons() && self.no_pictures().is_none();
        if let Tiles::Polygons {
            tiling,
            arrangement,
        } = &mut self.artwork.tiles
            && tiling.has_several_kinds()
            && changes
        {
            *arrangement = if is_plain {
                arrangement.in_plain_colours()
            } else {
                arrangement.in_pictures()
            };
            self.start_tiles();
        }
    }

    pub(crate) fn choose_entry(&mut self, entry: Entry) {
        self.change_tiles(self.polygons_of(entry));
    }

    fn change_tiles(&mut self, tiling: Option<PolygonTiling>) {
        if tiling.as_ref() != self.artwork.tiles.tiling().map(Arc::as_ref) {
            self.artwork.tiles = Tiles::of(tiling);
            self.start_tiles();
        }
    }

    pub(super) fn polygons_of(&self, entry: Entry) -> Option<PolygonTiling> {
        entry
            .tiling(&self.artwork.symmetry.as_ref()?.tilings)
            .cloned()
    }

    pub(super) fn same_polygons(&self) -> Option<PolygonTiling> {
        let marks = self.artwork.tiles.tiling()?.marks();
        let tilings = &self.artwork.symmetry.as_ref()?.tilings;
        tilings
            .iter()
            .find(|tiling| tiling.stands_for(marks))
            .cloned()
    }

    pub(super) fn start_tiles(&mut self) {
        self.at_pan_limit = false;
        self.frame_problem
            .take_if(|problem| matches!(problem, FrameProblem::Other(_)));
        self.ring.is_wanted = false;
        self.missing = None;
        self.follow_tiles();
    }

    fn follow_tiles(&mut self) {
        self.artwork.settle(&self.arrangements);
        self.fits = Fits::of(&self.artwork.tiles);
        let slots = &self.artwork.slots;
        self.problems.retain(|&slot, _| slots.keeps(slot));
        if self.selected >= slots.active() {
            self.selected = 0;
        }
        self.source_hold = None;
        self.entry_refused = false;
        self.end_editing();
        self.laid += 1;
        self.outlined = None;
        self.change_image();
        self.select_present_number();
    }

    pub(crate) fn take_search(&mut self) -> Option<Search> {
        if self.search.is_some() {
            return None;
        }
        self.search = match &self.artwork.tiles {
            Tiles::Polygons {
                tiling,
                arrangement: Arrangement::Awaited,
            } => Some(Search::Arrangement(PolygonTiling::clone(tiling))),
            _ => self.next_choice_search().map(Search::Choices),
        };
        self.search.clone()
    }

    pub(crate) fn receive_finding(&mut self, finding: Finding) {
        self.search = None;
        match finding {
            Finding::Arrangement(tiling, arrangement) => {
                self.receive_arrangement(tiling, arrangement);
            }
            Finding::Choices(search, found) => self.receive_choices(&search, found),
        }
    }

    fn receive_arrangement(&mut self, tiling: PolygonTiling, arrangement: Arrangement) {
        let is_awaited = self.awaits_arrangement()
            && self.artwork.tiles.tiling().map(Arc::as_ref) == Some(&tiling);
        self.arrangements.learn(Some((tiling, arrangement)));
        if is_awaited {
            self.follow_tiles();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_render::{Colour, Fill, Location, Paint, PicturePlacement, RenderOptions, Renderer};
    use escher_scene::PolygonTiling;
    use glam::DVec2;

    use crate::gallery::Entry;
    use crate::search::Finding;
    use crate::session::tests::{
        MIDDLE, SIZE, failure, put_picture, search, session, shown, symmetry, take_polygons,
    };
    use crate::session::{Action, DragPath, Message, NextTiles, Session, Shown};
    use crate::tiles::Arrangement;
    use crate::ui::{Command, Grip};

    type Act = fn(&mut Session);

    const STEP: DVec2 = DVec2::new(7.0, -4.0);

    fn draw(session: &mut Session) -> Arc<Renderer> {
        let request = session.take_request().expect("something changed");
        let options = RenderOptions::builder(request.fill().expect("the fill is valid"))
            .size(400, 300)
            .view(request.view)
            .build()
            .expect("the options are valid");
        let renderer = Renderer::new(&request.symmetry.domain, options);
        let renderer = Arc::new(renderer.expect("the domain has a renderer"));
        assert!(session.show(Shown {
            formed: request.formed,
            number: request.number,
            place: request.place,
            asked: request.view,
            view: request.view,
            renderer: Arc::clone(&renderer),
            size: SIZE,
            lost_pictures: false,
        }));
        renderer
    }

    fn click(session: &mut Session, at: DVec2) {
        session.grab(Grip::Slide, at);
        session.release(Grip::Slide);
    }

    fn tiling(session: &Session) -> Option<String> {
        session.tiles().tiling().map(ToString::to_string)
    }

    fn sides(tiling: &PolygonTiling) -> u32 {
        tiling.kinds().first().map_or(0, |kind| kind.sides())
    }

    fn placed(session: &Session, slot: usize) -> PicturePlacement {
        let request = session.request().expect("a symmetry is shown");
        match request.paints[slot] {
            Paint::Placed { placement, .. } => placement,
            _ => panic!("slot {slot} shows no picture"),
        }
    }

    fn pictures(session: &Session) -> Vec<bool> {
        let slots = session.slots();
        slots
            .listed()
            .map(|(index, _)| slots.shown_picture(index).is_some())
            .collect()
    }

    #[test]
    fn source_of_earlier_tiles_or_of_a_removed_picture_is_never_shown() {
        let changes: [(&str, Act); 5] = [
            ("another symmetry", |session| {
                session.receive_symmetry(symmetry("*632"));
            }),
            ("the same symmetry", |session| {
                session.receive_symmetry(symmetry("*442"));
            }),
            ("an earlier symmetry", |session| {
                let present = session.artwork.signature().cloned();
                while session.artwork.signature() == present.as_ref() {
                    assert!(session.undo());
                }
            }),
            ("polygons", |session| {
                session.choose_tiles(Some(0));
                search(session);
                assert!(session.slots().shown_picture(0).is_some());
            }),
            ("a removed picture", Session::remove_picture),
        ];
        for (name, change) in changes {
            let mut session = session("*732");
            session.receive_symmetry(symmetry("*442"));
            put_picture(&mut session, 0);
            let frame = shown(&session, session.laid, 1.0);
            assert!(session.show(frame.clone()));
            assert!(session.show(frame.clone()));
            assert!(session.outlined.is_some(), "{name}");
            assert!(session.source(SIZE).is_some(), "{name}");
            change(&mut session);
            assert_eq!(session.source(SIZE), None, "{name}");
            session.show(frame);
            assert_eq!(session.source(SIZE), None, "{name}");
        }
    }

    #[test]
    fn dragged_picture_follows_the_pointer_on_turned_polygons() {
        for (text, polygons, slots, slack, turned) in [
            ("*442", 0, 1, 1.0e-6, true),
            ("*632", 0, 1, 1.0e-6, true),
            ("*732", 0, 1, 0.3, true),
            ("*732", 1, 3, 0.3, true),
            ("*642", 0, 1, 0.3, true),
            ("*532", 0, 1, 0.3, true),
            ("*442", 2, 2, 1.0e-6, true),
            ("*632", 2, 3, 1.0e-6, true),
            ("*632", 6, 6, 1.0e-6, false),
            ("*443", 1, 2, 0.3, true),
            ("*332", 1, 2, 0.3, true),
        ] {
            let mut session = session(text);
            session.choose_tiles(Some(polygons));
            search(&mut session);
            assert_eq!(session.slots().active(), slots, "{text}");
            for slot in 0..slots {
                put_picture(&mut session, slot);
            }
            let renderer = draw(&mut session);
            let picture = |at| renderer.locate(at, 30, 20).and_then(Location::picture);
            let mut directions: Vec<DVec2> = Vec::new();
            let mut filled = vec![false; slots];
            for index in 0..300 {
                let at = MIDDLE + DVec2::new(f64::from(index % 20), f64::from(index / 20)) * 9.0
                    - DVec2::new(87.0, 64.0);
                let tile = |at| renderer.locate(at, 1, 1).and_then(Location::tile);
                if tile(at).is_none() || tile(at) != tile(at + STEP) {
                    continue;
                }
                let shift = |share| Some(picture(at + share * STEP)? - picture(at)?);
                let moved = shift(1.0).expect("the polygon shows a picture");
                let is_even = [-0.125, 0.125].into_iter().all(|share| {
                    let is_near =
                        |part: DVec2| (part / share).distance(moved) < 0.2 * moved.length();
                    shift(share).is_none_or(is_near)
                });
                if !is_even {
                    continue;
                }
                click(&mut session, at);
                let slot = session.selected();
                session.place_selected(Some(PicturePlacement::default()));
                session.grab(Grip::Slide, at);
                session.drag(at + STEP, DragPath::Free);
                session.release(Grip::Slide);
                let missed = placed(&session, slot).offset().distance(moved) / moved.length();
                assert!(missed < slack, "{text} at {at}: {missed}");
                if let Some(filled) = filled.get_mut(slot) {
                    *filled = true;
                }
                let direction = moved.normalize();
                if directions
                    .iter()
                    .all(|other| other.distance(direction) > 0.8)
                {
                    directions.push(direction);
                }
            }
            assert_eq!(directions.len() > 1, turned, "{text}: {directions:?}");
            assert!(filled.iter().all(|&filled| filled), "{text}: {filled:?}");
        }
    }

    fn with_pictures(text: &str, polygons: usize) -> Session {
        let mut session = session(text);
        session.choose_tiles(Some(polygons));
        search(&mut session);
        for slot in 0..session.slots().active() {
            put_picture(&mut session, slot);
        }
        session
    }

    fn reach(outline: &[DVec2], placement: PicturePlacement) -> DVec2 {
        let shown = outline
            .iter()
            .map(|&corner| placement.inverse().transform_point2(corner).abs());
        shown.fold(DVec2::ZERO, DVec2::max)
    }

    #[test]
    fn picture_starts_fitted_to_its_own_polygon_and_reads_as_unscaled() {
        for (text, polygons) in [("*632", 2), ("*632", 6), ("*732", 2), ("*532", 4)] {
            let mut session = with_pictures(text, polygons);
            let renderer = draw(&mut session);
            let room = DVec2::new(1.5, 1.0) / 2.0 - DVec2::splat(1.0 / 32.0);
            let kinds = session.tiles().tiling().map(|tiling| tiling.kinds().len());
            let mut tight = BTreeSet::new();
            for slot in 0..session.slots().active() {
                let number = u32::try_from(slot).expect("there are few slots");
                let outline = renderer.picture_outline(number, 30, 20);
                let outline = outline.expect("the polygon has an outline");
                let share = reach(&outline, placed(&session, slot)) / room;
                assert!(share.max_element() < 1.0 + 1.0e-9, "{text} {slot}: {share}");
                assert!(share.max_element() > 0.7, "{text} {slot}: {share}");
                if share.max_element() > 1.0 - 1.0e-9 {
                    tight.insert(outline.len());
                }
                let stored = session.slots().get(slot).expect("the slot exists");
                assert_eq!(stored.placement, PicturePlacement::default());
            }
            assert_eq!(Some(tight.len()), kinds, "{text}: {tight:?}");
        }
    }

    #[test]
    fn pictures_of_regular_polygons_keep_the_scale_of_the_arrangement() {
        for (text, polygons, slots) in [("*442", 0, 1), ("*732", 0, 1), ("*732", 1, 3)] {
            let session = with_pictures(text, polygons);
            assert_eq!(session.slots().active(), slots);
            for slot in 0..slots {
                assert_eq!(placed(&session, slot), PicturePlacement::default());
            }
        }
    }

    #[test]
    fn reset_returns_to_the_fitted_start_and_the_image_shows_the_same_pictures() {
        let mut session = with_pictures("*632", 6);
        session.select(4);
        let start = placed(&session, 4);
        assert!(start.scale() < 0.4, "{start:?}");
        session.place_selected(PicturePlacement::nearest(DVec2::new(0.5, 0.2), 0.3, 2.0));
        let moved = placed(&session, 4);
        assert!((moved.scale() / start.scale() - 2.0).abs() < 1.0e-12);
        assert!((moved.offset() / start.scale() - DVec2::new(0.5, 0.2)).length() < 1.0e-12);
        let image = session.image_request().expect("the image can be drawn");
        let canvas = session.request().expect("the canvas can be drawn");
        assert_eq!(image.paints, canvas.paints);
        assert_eq!(image.fill().ok(), canvas.fill().ok());
        session.place_selected(PicturePlacement::nearest(DVec2::ZERO, 0.0, 0.05));
        let least = session.slots().get(4).expect("the slot exists").placement;
        assert!((least.scale() * start.scale() - 0.05).abs() < 1.0e-12);
        session.place_selected(Some(PicturePlacement::default()));
        assert_eq!(placed(&session, 4), start);
    }

    #[test]
    fn polygons_stay_where_the_next_symmetry_has_the_same_construction() {
        let mut session = session("*732");
        session.choose_tiles(Some(0));
        for (text, expected) in [
            ("*642", Some("{6,4}")),
            ("*442", Some("{4,4}")),
            ("*532", Some("{5,3}")),
        ] {
            session.receive_symmetry(symmetry(text));
            assert_eq!(tiling(&session).as_deref(), expected, "{text}");
        }
        session.choose_tiles(Some(1));
        for (text, expected) in [
            ("*642", Some("{4,6}")),
            ("*442", Some("{4,4}")),
            ("*732", Some("{7,3}")),
        ] {
            session.receive_symmetry(symmetry(text));
            assert_eq!(tiling(&session).as_deref(), expected, "{text}");
        }
        for (from, polygons, to, expected) in [
            ("*632", 4, "*442", "011"),
            ("*732", 2, "*433", "010"),
            ("*433", 0, "*333", "010"),
        ] {
            session.receive_symmetry(symmetry(from));
            session.choose_tiles(Some(polygons));
            session.receive_symmetry(symmetry(to));
            assert_eq!(tiling(&session).as_deref(), Some(expected), "{from} {to}");
        }
        session.receive_symmetry(symmetry("732"));
        assert_eq!(tiling(&session), None);
        session.choose_tiles(Some(0));
        assert_eq!(tiling(&session), None);
    }

    #[test]
    fn pictures_and_colours_outlast_a_search() {
        let mut session = session("*732");
        put_picture(&mut session, 0);
        session.select(1);
        let red = Colour::from_srgb8(200, 0, 0);
        session.paint(red);
        session.command(Command::ZoomIn);
        let view = session.view();
        session.choose_tiles(Some(1));
        assert_eq!(session.message(), Message::Searching);
        assert_eq!((session.selected(), session.view()), (0, view));
        assert_eq!(pictures(&session), [false]);
        assert!(session.slots().can_open(0) && !session.slots().can_open(1));
        let request = session.take_request().expect("the tiles changed");
        assert!(matches!(request.fill(), Ok(Fill::Wythoff(_))));
        search(&mut session);
        assert_eq!(session.message(), Message::None);
        assert_eq!(session.view(), view);
        assert_eq!(pictures(&session), [true, false, false]);
        assert_eq!(session.slots().get(1).map(|slot| slot.colour), Some(red));
        put_picture(&mut session, 2);
        session.choose_tiles(None);
        assert_eq!(pictures(&session), [true, false, false]);
        session.choose_tiles(Some(1));
        assert_eq!(pictures(&session), [true, false, true]);
        assert!(session.take_search().is_none());
    }

    #[test]
    fn result_for_other_polygons_changes_nothing_and_is_kept() {
        let mut session = session("*732");
        session.choose_tiles(Some(0));
        let heptagons = take_polygons(&mut session);
        let found = Arrangement::search(&heptagons, SearchBudget::DEFAULT);
        session.choose_tiles(Some(1));
        assert!(session.take_search().is_none());
        draw(&mut session);
        session.receive_finding(Finding::Arrangement(heptagons, found));
        assert_eq!(session.message(), Message::Searching);
        assert!(session.take_request().is_none());
        let triangles = take_polygons(&mut session);
        assert_eq!(sides(&triangles), 3);
        session.choose_tiles(Some(0));
        assert_eq!(session.message(), Message::None);
        assert!(session.take_search().is_none());
    }

    #[test]
    fn missing_arrangement_greys_the_pictures_until_the_basic_tiles_return() {
        let mut session = session("*732");
        put_picture(&mut session, 0);
        put_picture(&mut session, 1);
        session.choose_tiles(Some(0));
        let tiling = take_polygons(&mut session);
        session.receive_finding(Finding::Arrangement(
            tiling,
            Arrangement::Missing("none".to_owned()),
        ));
        assert_eq!(session.message(), Message::Problem("none".to_owned()));
        assert_eq!(pictures(&session), [false, false]);
        assert!(!session.slots().can_open(0));
        let request = session.take_request().expect("the tiles changed");
        assert!(matches!(request.paints.as_slice(), [Paint::Solid(_)]));
        assert!(matches!(request.fill(), Ok(Fill::Wythoff(_))));
        assert!(session.take_search().is_none());
        session.choose_tiles(None);
        assert_eq!(session.message(), Message::None);
        assert_eq!(pictures(&session), [true, true]);
    }

    fn colour(session: &Session, slot: usize) -> Option<Colour> {
        session.slots().get(slot).map(|slot| slot.colour)
    }

    fn red() -> Colour {
        Colour::from_srgb8(200, 0, 0)
    }

    fn choose_plain(session: &mut Session, is_plain: bool) {
        session.act(Action::Single, |session| {
            session.choose_plain_polygons(is_plain);
        });
    }

    #[test]
    fn several_kinds_wait_in_one_plain_colour_each_and_keep_a_change_of_it() {
        let mut session = session("*433");
        put_picture(&mut session, 0);
        session.act(Action::Single, |session| session.choose_tiles(Some(4)));
        assert_eq!(session.message(), Message::Searching);
        assert_eq!(session.slots().active(), 3);
        assert_eq!(pictures(&session), [false; 3]);
        let request = session.take_request().expect("the tiles changed");
        assert!(matches!(request.fill(), Ok(Fill::Wythoff(_))));
        session.select(2);
        session.paint(red());
        search(&mut session);
        assert_eq!(session.message(), Message::None);
        assert_eq!(session.slots().active(), 11);
        assert_eq!(colour(&session, 2), Some(red()));
        assert_eq!(session.selected(), 2);
        assert!(session.slots().shown_picture(0).is_some());
        let request = session.take_request().expect("the arrangement is known");
        assert!(matches!(request.fill(), Ok(Fill::WholeFace(_))));
    }

    #[test]
    fn colour_of_a_waiting_kind_returns_after_other_tiles_in_a_new_symmetry() {
        let mut session = session("*433");
        session.choose_tiles(Some(4));
        session.receive_symmetry(symmetry("*443"));
        assert!(session.awaits_arrangement());
        session.select(2);
        session.paint(red());
        session.choose_tiles(None);
        assert_eq!(session.slots().active(), 2);
        session.choose_tiles(Some(4));
        assert_eq!(colour(&session, 2), Some(red()));
    }

    #[test]
    fn late_result_leaves_chosen_plain_colours_alone() {
        let mut session = session("*632");
        session.act(Action::Single, |session| session.choose_tiles(Some(2)));
        let polygons = take_polygons(&mut session);
        put_picture(&mut session, 0);
        choose_plain(&mut session, true);
        draw(&mut session);
        click(&mut session, MIDDLE);
        assert!(session.is_editing());
        let (artwork, laid) = (session.artwork.clone(), session.laid);
        let found = Arrangement::search(&polygons, SearchBudget::DEFAULT);
        session.receive_finding(Finding::Arrangement(polygons, found));
        assert!(session.shows_plain_polygons() && session.is_editing());
        assert_eq!((&session.artwork, session.laid), (&artwork, laid));
        assert_eq!(session.slots().active(), 2);
        choose_plain(&mut session, false);
        assert!(session.take_search().is_none());
        assert_eq!(session.slots().active(), 3);
    }

    #[test]
    fn late_failure_keeps_the_selected_slot_and_refuses_the_pictures() {
        let mut session = session("*433");
        session.choose_tiles(Some(4));
        put_picture(&mut session, 2);
        session.choose_tiles(Some(0));
        let polygons = take_polygons(&mut session);
        choose_plain(&mut session, true);
        session.select(2);
        assert_eq!((session.selected(), session.slots().active()), (2, 2));
        let missing = Arrangement::Missing("none".to_owned());
        session.receive_finding(Finding::Arrangement(polygons, missing));
        assert!(session.shows_plain_polygons());
        assert_eq!(session.selected(), 2);
        assert_eq!(session.message(), Message::None);
        assert_eq!(session.no_pictures().as_deref(), Some("none"));
    }

    fn miss(session: &mut Session) {
        let polygons = take_polygons(session);
        let missing = Arrangement::Missing("none".to_owned());
        session.receive_finding(Finding::Arrangement(polygons, missing));
    }

    #[test]
    fn regular_polygons_without_an_arrangement_pass_every_colour_on() {
        let mut session = session("*732");
        session.select(1);
        session.paint(red());
        session.choose_tiles(Some(0));
        miss(&mut session);
        session.receive_symmetry(symmetry("*642"));
        session.choose_tiles(None);
        assert_eq!(colour(&session, 1), Some(red()));
    }

    #[test]
    fn several_kinds_without_an_arrangement_pass_only_their_colours_on() {
        let mut session = session("*732");
        session.choose_tiles(Some(2));
        search(&mut session);
        for slot in [1, 4] {
            session.select(slot);
            session.paint(red());
        }
        session.choose_tiles(Some(3));
        miss(&mut session);
        session.receive_symmetry(symmetry("*642"));
        search(&mut session);
        assert_eq!(session.slots().active(), 5);
        assert_eq!(colour(&session, 1), Some(red()));
        assert_ne!(colour(&session, 4), Some(red()));
    }

    #[test]
    fn slots_of_waiting_kinds_carry_over_to_the_next_symmetry() {
        let mut session = session("*433");
        session.choose_tiles(Some(4));
        session.select(2);
        session.paint(red());
        session.receive_symmetry(symmetry("*443"));
        assert_eq!(session.slots().active(), 3);
        assert_eq!(colour(&session, 2), Some(red()));
    }

    #[test]
    fn polygons_that_need_too_many_pictures_take_plain_colours_without_a_search() {
        let mut session = session("*732");
        put_picture(&mut session, 0);
        session.act(Action::Single, |session| session.choose_tiles(Some(6)));
        assert!(session.take_search().is_none());
        assert_eq!(session.message(), Message::None);
        assert!(session.shows_plain_polygons());
        assert_eq!(pictures(&session), [false; 3]);
        assert!(!session.slots().can_open(0));
        assert_eq!(
            session.no_pictures().as_deref(),
            Some(
                "These polygons take plain colours only. They would need at least 41 different pictures, and Escher offers up to 12."
            )
        );
        let request = session.image_request().expect("nothing is searched");
        assert!(matches!(request.fill(), Ok(Fill::Wythoff(_))));
        let before = session.artwork.clone();
        choose_plain(&mut session, false);
        assert_eq!(session.artwork, before);
        session.choose_tiles(None);
        assert!(session.slots().shown_picture(0).is_some());
    }

    #[test]
    fn choice_between_plain_colours_and_pictures_is_one_step_and_searches_once() {
        let mut session = session("*632");
        session.act(Action::Single, |session| session.choose_tiles(Some(2)));
        search(&mut session);
        put_picture(&mut session, 2);
        session.select(2);
        session.paint(red());
        let with_pictures = session.artwork.clone();
        choose_plain(&mut session, true);
        assert!(session.shows_plain_polygons());
        assert_eq!(session.message(), Message::None);
        assert_eq!(session.selected(), 0);
        assert_eq!(pictures(&session), [false; 3]);
        assert_eq!(session.slots().active(), 2);
        assert!(session.no_pictures().is_none());
        let plain = session.artwork.clone();
        choose_plain(&mut session, true);
        assert_eq!(session.artwork, plain);
        assert!(session.undo());
        assert_eq!(session.artwork, with_pictures);
        assert!(session.redo());
        assert_eq!(session.artwork, plain);
        choose_plain(&mut session, false);
        assert!(session.take_search().is_none());
        assert_eq!(session.artwork, with_pictures);
        assert_eq!(colour(&session, 2), Some(red()));
    }

    #[test]
    fn kinds_without_an_arrangement_fall_back_to_plain_colours_with_the_reason() {
        let mut session = session("*332");
        session.act(Action::Single, |session| session.choose_tiles(Some(3)));
        search(&mut session);
        let reason = "No arrangement with up to 7 pictures was found.".to_owned();
        assert_eq!(session.message(), Message::Problem(reason.clone()));
        assert_eq!(session.no_pictures(), Some(reason));
        assert_eq!(session.slots().active(), 3);
        assert!(session.shows_plain_polygons());
        let before = session.artwork.clone();
        for is_plain in [false, true] {
            choose_plain(&mut session, is_plain);
            assert_eq!(session.artwork, before);
        }
    }

    #[test]
    fn regular_polygons_offer_no_choice_of_plain_colours() {
        let mut session = session("*732");
        session.choose_tiles(Some(0));
        search(&mut session);
        let before = session.artwork.clone();
        choose_plain(&mut session, true);
        assert_eq!(session.artwork, before);
    }

    #[test]
    fn image_waits_for_the_arrangement_and_shows_the_polygons() {
        let mut session = session("*732");
        put_picture(&mut session, 0);
        session.choose_tiles(Some(0));
        assert!(session.image_request().is_none());
        search(&mut session);
        let request = session.image_request().expect("the arrangement is known");
        assert!(matches!(request.paints.as_slice(), [Paint::Placed { .. }]));
        assert!(matches!(request.fill(), Ok(Fill::WholeFace(_))));
        session.choose_tiles(Some(1));
        let tiling = take_polygons(&mut session);
        session.receive_finding(Finding::Arrangement(
            tiling,
            Arrangement::Missing("none".to_owned()),
        ));
        let request = session.image_request().expect("the polygons are plain");
        assert!(matches!(request.fill(), Ok(Fill::Wythoff(_))));
    }

    #[test]
    fn change_of_tiles_ends_the_editing_and_waits_for_a_frame_before_the_next() {
        let mut session = session("*732");
        put_picture(&mut session, 0);
        draw(&mut session);
        let at = MIDDLE + DVec2::new(12.0, 20.0);
        click(&mut session, at);
        assert!(session.is_editing());
        session.choose_tiles(Some(1));
        assert!(!session.is_editing());
        click(&mut session, at);
        assert!(!session.is_editing());
        draw(&mut session);
        click(&mut session, at);
        assert!(session.is_editing());
        search(&mut session);
        assert!(!session.is_editing());
        click(&mut session, at);
        assert!(!session.is_editing());
        draw(&mut session);
        click(&mut session, at);
        assert!(session.is_editing());
    }

    #[test]
    fn entry_sets_the_tiles_of_the_next_symmetry_and_a_typed_signature_does_not() {
        let entry = |polygons| Entry {
            signature: "*732",
            polygons,
        };
        let mut session = session("*442");
        let sides = |session: &Session| session.tiles().tiling().map(|tiling| sides(tiling));
        session.ask_symmetry(NextTiles::Of(entry(Some("{3,7}"))));
        session.receive_symmetry(symmetry("*732"));
        assert_eq!(sides(&session), Some(3));
        session.ask_symmetry(NextTiles::Same);
        session.receive_symmetry(symmetry("*832"));
        assert_eq!(sides(&session), Some(3));
        session.ask_symmetry(NextTiles::Of(entry(None)));
        session.receive_symmetry(symmetry("*732"));
        assert_eq!(sides(&session), None);
        draw(&mut session);
        session.command(Command::ZoomIn);
        let view = session.view();
        session.choose_entry(entry(Some("{7,3}")));
        assert_eq!((sides(&session), session.view()), (Some(7), view));
        session.choose_entry(entry(None));
        assert_eq!(sides(&session), None);
    }

    #[test]
    fn choice_of_the_present_tiles_changes_nothing() {
        let mut session = session("*732");
        session.choose_tiles(Some(1));
        search(&mut session);
        draw(&mut session);
        click(&mut session, MIDDLE + DVec2::new(12.0, 20.0));
        assert!(session.is_editing());
        assert!(session.take_request().is_some());
        session.choose_tiles(Some(1));
        assert!(session.is_editing());
        assert!(session.take_request().is_none());
    }

    #[test]
    fn change_of_tiles_clears_the_messages_of_the_view_and_the_frame() {
        let mut session = session("*732");
        for _ in 0..100 {
            session.command(Command::GoLeft);
        }
        assert_eq!(session.message(), Message::PanLimit);
        session.choose_tiles(Some(0));
        assert_eq!(session.message(), Message::Searching);
        let failed = failure(session.laid);
        session.report(failed.clone());
        assert_eq!(session.message(), Message::Problem("no frame".to_owned()));
        session.choose_tiles(None);
        assert_eq!(session.message(), Message::None);
        session.report(failed);
        assert_eq!(session.message(), Message::None);
    }

    #[test]
    fn drag_of_the_view_goes_on_when_a_result_arrives() {
        let mut session = session("*732");
        session.choose_tiles(Some(0));
        draw(&mut session);
        session.grab(Grip::Slide, MIDDLE);
        session.drag(MIDDLE + DVec2::new(20.0, 0.0), DragPath::Free);
        let before = session.view();
        search(&mut session);
        session.drag(MIDDLE + DVec2::new(40.0, 0.0), DragPath::Free);
        assert_ne!(session.view(), before);
    }
}
