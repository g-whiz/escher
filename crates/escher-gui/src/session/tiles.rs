use escher_scene::RegularTiling;

use super::Session;
use crate::gallery::Entry;
use crate::slots::Pictures;
use crate::tiles::{Arrangement, Tiles};

#[derive(Debug, Default)]
pub(super) struct Arrangements {
    known: Vec<(RegularTiling, Arrangement)>,
    searching: bool,
}

impl Session {
    pub(crate) fn tiles(&self) -> &Tiles {
        &self.tiles
    }

    pub(crate) fn awaits_arrangement(&self) -> bool {
        matches!(
            self.tiles,
            Tiles::Polygons {
                arrangement: Arrangement::Awaited,
                ..
            }
        )
    }

    pub(crate) fn choose_tiles(&mut self, polygons: Option<usize>) {
        let Some(symmetry) = &self.symmetry else {
            return;
        };
        let tiling = polygons.and_then(|index| symmetry.tilings.get(index));
        if tiling.is_some() == polygons.is_some() {
            self.change_tiles(tiling.cloned());
        }
    }

    pub(crate) fn choose_entry(&mut self, entry: Entry) {
        self.change_tiles(self.polygons_of(entry));
    }

    fn change_tiles(&mut self, tiling: Option<RegularTiling>) {
        if tiling.as_ref() != self.tiles.tiling() {
            self.at_pan_limit = false;
            self.frame_problem = None;
            self.lay(tiling);
        }
    }

    pub(super) fn polygons_of(&self, entry: Entry) -> Option<RegularTiling> {
        entry.tiling(&self.symmetry.as_ref()?.tilings).cloned()
    }

    pub(super) fn same_polygons(&self) -> Option<RegularTiling> {
        let marks = self.tiles.tiling()?.marks();
        let tilings = &self.symmetry.as_ref()?.tilings;
        tilings
            .iter()
            .find(|tiling| tiling.marks() == marks)
            .cloned()
    }

    pub(super) fn lay(&mut self, polygons: Option<RegularTiling>) {
        self.tiles = polygons.map_or(Tiles::Basic, |tiling| {
            let mut known = self.arrangements.known.iter();
            let arrangement = known
                .find(|(known, _)| *known == tiling)
                .map_or(Arrangement::Awaited, |(_, arrangement)| arrangement.clone());
            Tiles::Polygons {
                tiling: Box::new(tiling),
                arrangement,
            }
        });
        match (&self.tiles, &self.symmetry) {
            (Tiles::Basic, Some(symmetry)) => {
                self.slots.carry_over(&symmetry.colours, symmetry.pictures);
            }
            (Tiles::Polygons { arrangement, .. }, _) => match arrangement {
                Arrangement::Awaited => self.slots.hold_back(Pictures::Awaited),
                Arrangement::Missing(_) => self.slots.hold_back(Pictures::Refused),
                Arrangement::Found { colours, .. } => {
                    self.slots.carry_over(colours, Pictures::Shown);
                }
            },
            (Tiles::Basic, None) => {}
        }
        if self.selected >= self.slots.active() {
            self.selected = 0;
        }
        self.source_hold = None;
        self.entry_refused = false;
        self.end_editing();
        self.laid += 1;
        self.change_image();
    }

    pub(crate) fn take_search(&mut self) -> Option<RegularTiling> {
        match &self.tiles {
            Tiles::Polygons {
                tiling,
                arrangement: Arrangement::Awaited,
            } if !self.arrangements.searching => {
                self.arrangements.searching = true;
                Some((**tiling).clone())
            }
            _ => None,
        }
    }

    pub(crate) fn receive_arrangement(&mut self, tiling: RegularTiling, arrangement: Arrangement) {
        self.arrangements.searching = false;
        self.arrangements.known.push((tiling.clone(), arrangement));
        if self.tiles.tiling() == Some(&tiling) {
            self.lay(Some(tiling));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_render::{
        Colour, Fill, Image, Location, Paint, RenderOptions, Renderer, encode_png,
    };
    use escher_scene::RegularTiling;
    use glam::DVec2;

    use crate::gallery::Entry;
    use crate::session::tests::{MIDDLE, SIZE, failure, session, symmetry};
    use crate::session::{DragPath, Message, NextTiles, Session, Shown};
    use crate::slots::Picture;
    use crate::tiles::Arrangement;
    use crate::ui::{Command, Grip};

    const STEP: DVec2 = DVec2::new(7.0, -4.0);

    fn put_picture(session: &mut Session, slot: usize) {
        let file = encode_png(30, 20, &[90; 1800]).expect("the picture is encoded");
        let opening = session.open_picture(slot).expect("the slot exists");
        let picture = Picture {
            name: "grey.png".to_owned(),
            image: Image::decode_png(file.as_slice()).expect("the picture is decoded"),
            preview: slint::Image::default(),
        };
        session.receive_picture(slot, opening, Ok(picture));
    }

    fn search(session: &mut Session) {
        let tiling = session.take_search().expect("a search is needed");
        let arrangement = Arrangement::search(&tiling, SearchBudget::DEFAULT);
        session.receive_arrangement(tiling, arrangement);
    }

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
            number: request.number,
            place: request.place,
            asked: request.view,
            view: request.view,
            renderer: Arc::clone(&renderer),
            size: SIZE,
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

    fn offset(session: &Session, slot: usize) -> DVec2 {
        let slot = session.slots().get(slot).expect("the slot exists");
        slot.placement.offset()
    }

    fn pictures(session: &Session) -> Vec<bool> {
        let slots = session.slots();
        slots
            .listed()
            .map(|(index, _)| slots.shown_picture(index).is_some())
            .collect()
    }

    #[test]
    fn dragged_picture_follows_the_pointer_on_turned_polygons() {
        for (text, polygons, slots, slack) in [
            ("*442", 0, 1, 1.0e-6),
            ("*632", 0, 1, 1.0e-6),
            ("*732", 0, 1, 0.3),
            ("*732", 1, 3, 0.3),
            ("*642", 0, 1, 0.3),
            ("*532", 0, 1, 0.3),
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
                let start = offset(&session, slot);
                session.grab(Grip::Slide, at);
                session.drag(at + STEP, DragPath::Free);
                session.release(Grip::Slide);
                let missed = (offset(&session, slot) - start).distance(moved) / moved.length();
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
            assert!(directions.len() > 1, "{text}: {directions:?}");
            assert!(filled.iter().all(|&filled| filled), "{text}: {filled:?}");
        }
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
            session.apply(symmetry(text));
            assert_eq!(tiling(&session).as_deref(), expected, "{text}");
        }
        session.choose_tiles(Some(1));
        for (text, expected) in [("*642", Some("{4,6}")), ("*442", None), ("*732", None)] {
            session.apply(symmetry(text));
            assert_eq!(tiling(&session).as_deref(), expected, "{text}");
        }
        session.choose_tiles(Some(0));
        session.apply(symmetry("732"));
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
        let heptagons = session.take_search().expect("a search is needed");
        let found = Arrangement::search(&heptagons, SearchBudget::DEFAULT);
        session.choose_tiles(Some(1));
        assert!(session.take_search().is_none());
        draw(&mut session);
        session.receive_arrangement(heptagons, found);
        assert_eq!(session.message(), Message::Searching);
        assert!(session.take_request().is_none());
        let triangles = session.take_search().expect("the next search can start");
        assert_eq!(triangles.sides(), 3);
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
        let tiling = session.take_search().expect("a search is needed");
        session.receive_arrangement(tiling, Arrangement::Missing("none".to_owned()));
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
        let tiling = session.take_search().expect("a search is needed");
        session.receive_arrangement(tiling, Arrangement::Missing("none".to_owned()));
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
        let sides = |session: &Session| session.tiles().tiling().map(RegularTiling::sides);
        session.next_number(NextTiles::Of(entry(Some("{3,7}"))));
        session.apply(symmetry("*732"));
        assert_eq!(sides(&session), Some(3));
        session.next_number(NextTiles::Same);
        session.apply(symmetry("*832"));
        assert_eq!(sides(&session), Some(3));
        session.next_number(NextTiles::Of(entry(None)));
        session.apply(symmetry("*732"));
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
