use std::sync::Arc;

use escher_scene::PolygonTiling;

use super::{FrameProblem, Session};
use crate::fit::Fits;
use crate::gallery::Entry;
use crate::tiles::{Arrangement, Tiles};

impl Session {
    pub(crate) fn tiles(&self) -> &Tiles {
        &self.artwork.tiles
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
            self.artwork.tiles,
            Tiles::Polygons {
                arrangement: Arrangement::Plain { .. },
                ..
            }
        )
    }

    pub(crate) fn choose_plain_polygons(&mut self, is_plain: bool) {
        let changes = is_plain != self.shows_plain_polygons();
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
        self.artwork.settle();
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
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use escher_render::{Colour, Fill, Location, Paint, PicturePlacement, RenderOptions, Renderer};
    use escher_scene::PolygonTiling;
    use glam::DVec2;

    use crate::gallery::Entry;
    use crate::session::tests::{
        MIDDLE, SIZE, arrange, failure, put_picture, session, shown, symmetry,
    };
    use crate::session::{Action, DragPath, Message, NextTiles, Session, Shown};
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
        for (text, polygons, arranged, slack, turned) in [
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
            ("*442", 2, 0, 1.0e-6, false),
            ("*632", 6, 0, 1.0e-6, false),
            ("*732", 0, 0, 0.3, true),
            ("*732", 6, 0, 0.3, false),
            ("*532", 4, 0, 0.3, false),
        ] {
            let mut session = session(text);
            session.choose_tiles(Some(polygons));
            if arranged > 0 {
                arrange(&mut session, polygons, arranged);
            }
            let slots = session.slots().active();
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

    fn with_pictures(text: &str, polygons: usize, arranged: u32) -> Session {
        let mut session = session(text);
        session.choose_tiles(Some(polygons));
        if arranged > 0 {
            arrange(&mut session, polygons, arranged);
        }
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
        for (text, polygons, arranged) in [
            ("*632", 2, 3),
            ("*632", 6, 6),
            ("*732", 2, 10),
            ("*532", 4, 0),
            ("*732", 6, 0),
        ] {
            let mut session = with_pictures(text, polygons, arranged);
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
            let session = with_pictures(text, polygons, slots);
            for slot in 0..session.slots().active() {
                assert_eq!(placed(&session, slot), PicturePlacement::default());
            }
        }
    }

    #[test]
    fn reset_returns_to_the_fitted_start_and_the_image_shows_the_same_pictures() {
        let mut session = with_pictures("*632", 6, 6);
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
    fn pictures_and_colours_return_with_the_number_of_slots() {
        let mut session = session("*732");
        put_picture(&mut session, 0);
        session.select(1);
        let red = Colour::from_srgb8(200, 0, 0);
        session.paint(red);
        session.command(Command::ZoomIn);
        let view = session.view();
        session.choose_tiles(Some(1));
        assert_eq!(session.message(), Message::None);
        assert_eq!((session.selected(), session.view()), (0, view));
        assert_eq!(pictures(&session), [true]);
        assert!(session.slots().can_open(0) && !session.slots().can_open(1));
        let request = session.take_request().expect("the tiles changed");
        assert!(matches!(request.fill(), Ok(Fill::WholeFace(_))));
        arrange(&mut session, 1, 3);
        assert_eq!(session.view(), view);
        assert_eq!(pictures(&session), [true, false, false]);
        assert_eq!(session.slots().get(1).map(|slot| slot.colour), Some(red));
        put_picture(&mut session, 2);
        session.choose_tiles(None);
        assert_eq!(pictures(&session), [true, false, false]);
        arrange(&mut session, 1, 3);
        assert_eq!(pictures(&session), [true, false, true]);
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
    fn slots_of_several_kinds_carry_over_to_the_next_symmetry() {
        let mut session = session("*433");
        session.choose_tiles(Some(4));
        session.select(2);
        session.paint(red());
        session.receive_symmetry(symmetry("*443"));
        assert_eq!(session.slots().active(), 3);
        assert_eq!(colour(&session, 2), Some(red()));
    }

    #[test]
    fn every_polygon_of_several_kinds_shows_its_picture_upright_without_a_search() {
        let mut session = session("*732");
        put_picture(&mut session, 0);
        session.act(Action::Single, |session| session.choose_tiles(Some(6)));
        assert!(session.take_search().is_none());
        assert_eq!(session.message(), Message::None);
        assert!(!session.shows_plain_polygons());
        assert_eq!(pictures(&session), [true, false, false]);
        assert!(session.slots().can_open(2) && !session.slots().can_open(3));
        for request in [session.image_request(), session.take_request()] {
            let request = request.expect("nothing is searched");
            assert!(matches!(request.fill(), Ok(Fill::WholeFace(_))));
        }
    }

    #[test]
    fn choice_between_plain_colours_and_pictures_is_one_step() {
        let mut session = session("*632");
        session.act(Action::Single, |session| arrange(session, 2, 3));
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
        let plain = session.artwork.clone();
        choose_plain(&mut session, true);
        assert_eq!(session.artwork, plain);
        assert!(session.undo());
        assert_eq!(session.artwork, with_pictures);
        assert!(session.redo());
        assert_eq!(session.artwork, plain);
        choose_plain(&mut session, false);
        assert_eq!(session.artwork, with_pictures);
        assert_eq!(colour(&session, 2), Some(red()));
    }

    #[test]
    fn regular_polygons_offer_no_choice_of_plain_colours() {
        let mut session = session("*732");
        session.choose_tiles(Some(0));
        let before = session.artwork.clone();
        choose_plain(&mut session, true);
        assert_eq!(session.artwork, before);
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
        choose_plain(&mut session, true);
        assert!(session.is_editing());
        arrange(&mut session, 1, 3);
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
        assert_eq!(session.message(), Message::None);
        let failed = failure(session.laid);
        session.report(failed.clone());
        assert_eq!(session.message(), Message::Problem("no frame".to_owned()));
        session.choose_tiles(None);
        assert_eq!(session.message(), Message::None);
        session.report(failed);
        assert_eq!(session.message(), Message::None);
    }
}
