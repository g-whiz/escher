use std::collections::BTreeMap;
use std::sync::Arc;

use escher_group::ColouringsOfIndex;
use escher_scene::{MOST_DEFAULT_COLOURS, PolygonTiling};
use escher_signature::Signature;

use super::Session;
use crate::choices::{ChoiceSearch, Choices, Previewed, chosen};
use crate::ring::disk_for_a_ring;
use crate::search::Search;
use crate::tiles::Tiles;

#[derive(Debug, Default)]
pub(super) struct ChoicePanel {
    pub(super) has_chosen_default: bool,
    is_open: bool,
    selected: Option<u8>,
    signature: Option<Signature>,
    known: BTreeMap<(Marks, u8), Choices>,
}

type Marks = Option<[bool; 3]>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Known {
    Nothing,
    Searching,
    Stopped(String),
    Failed(String),
    Listed(usize),
}

fn marks(tiling: Option<&Arc<PolygonTiling>>) -> Marks {
    tiling.map(|tiling| tiling.marks())
}

impl ChoicePanel {
    pub(super) fn start(&mut self, signature: Option<&Signature>) {
        self.has_chosen_default = false;
        if self.signature.as_ref() != signature {
            self.signature = signature.cloned();
            self.known.clear();
        }
    }
}

impl Session {
    pub(crate) fn numbers(&self) -> Vec<u8> {
        match self.artwork.tiles.tiling() {
            Some(tiling) => {
                let counts = tiling.picture_counts().into_iter();
                counts.filter_map(|count| count.try_into().ok()).collect()
            }
            None => (1..=MOST_DEFAULT_COLOURS).collect(),
        }
    }

    pub(crate) fn chosen_place(&self) -> Option<usize> {
        let tiles = &self.artwork.tiles;
        if self.choices.selected != self.present_number() {
            return None;
        }
        if let Some(coloured) = tiles.coloured(self.symmetry()?) {
            return coloured.place();
        }
        let id = tiles.arrangement()?.id();
        let mut list = self.selected_list()?.list().iter();
        list.position(|found| found.id() == id)
    }

    fn present_number(&self) -> Option<u8> {
        let tiles = &self.artwork.tiles;
        let number = match tiles.coloured(self.symmetry()?) {
            Some(coloured) => coloured.number(),
            None => tiles.arrangement()?.pictures().count(),
        };
        number.try_into().ok()
    }

    pub(crate) fn watch_tiles_panel(&mut self, is_open: bool) {
        let was_open = core::mem::replace(&mut self.choices.is_open, is_open);
        if is_open && !was_open {
            self.select_present_number();
        }
    }

    pub(super) fn select_present_number(&mut self) {
        self.choices.selected = self.present_number().or_else(|| {
            let mut numbers = self.numbers().into_iter();
            numbers.find(|&number| self.known(number) != Known::Listed(0))
        });
    }

    pub(crate) fn selected_number(&self) -> Option<u8> {
        self.choices.selected
    }

    pub(crate) fn select_number(&mut self, number: u8) {
        if self.numbers().contains(&number) && self.known(number) != Known::Listed(0) {
            self.choices.selected = Some(number);
        }
    }

    fn choices(&self, number: u8) -> Option<&Choices> {
        let marks = marks(self.artwork.tiles.tiling());
        self.choices.known.get(&(marks, number))
    }

    pub(crate) fn known(&self, number: u8) -> Known {
        match self.choices(number) {
            Some(Choices::Listed(found)) => Known::Listed(found.list().len()),
            Some(Choices::Stopped(reason)) => Known::Stopped(reason.clone()),
            Some(Choices::Failed(reason)) => Known::Failed(reason.clone()),
            None if Some(number) == self.choices.selected || self.is_searched(number) => {
                Known::Searching
            }
            None => Known::Nothing,
        }
    }

    fn is_searched(&self, number: u8) -> bool {
        match &self.search {
            Some(Search::Choices(search)) => {
                search.number == number
                    && marks(search.tiling.as_ref()) == marks(self.artwork.tiles.tiling())
                    && Some(&search.signature) == self.choices.signature.as_ref()
            }
            Some(Search::Arrangement(_)) | None => false,
        }
    }

    fn selected_list(&self) -> Option<&Arc<ColouringsOfIndex>> {
        match self.choices(self.choices.selected?)? {
            Choices::Listed(found) => Some(found),
            Choices::Stopped(_) | Choices::Failed(_) => None,
        }
    }

    pub(crate) fn previewed(&self) -> Option<Previewed> {
        if !self.choices.is_open {
            return None;
        }
        Some(Previewed {
            symmetry: self.artwork.symmetry.clone()?,
            model: disk_for_a_ring(self.model),
            tiling: self.artwork.tiles.tiling().cloned(),
            list: Arc::clone(self.selected_list()?),
        })
    }

    pub(crate) fn choose(&mut self, index: usize) {
        let (Some(symmetry), Some(list)) = (&self.artwork.symmetry, self.selected_list()) else {
            return;
        };
        let Some(found) = list.list().get(index) else {
            return;
        };
        let Ok(mut tiles) = chosen(self.artwork.tiles.tiling(), found) else {
            return;
        };
        if let Tiles::Basic(coloured) = &mut tiles {
            coloured.take_if(|coloured| **coloured == *symmetry.colouring);
            self.choices.has_chosen_default |= coloured.is_none();
        }
        self.arrangements.settle(&mut tiles);
        if self.artwork.tiles != tiles {
            self.artwork.tiles = tiles;
            self.start_tiles();
        }
    }

    pub(super) fn next_choice_search(&self) -> Option<ChoiceSearch> {
        let symmetry = self.artwork.symmetry.as_ref()?;
        if !self.choices.is_open {
            return None;
        }
        let is_unknown = |number: &u8| self.choices(*number).is_none();
        let number = self.choices.selected.filter(is_unknown).or_else(|| {
            let mut numbers = self
                .numbers()
                .into_iter()
                .take_while(|&number| !matches!(self.choices(number), Some(Choices::Stopped(_))));
            numbers.find(is_unknown)
        })?;
        Some(ChoiceSearch {
            signature: symmetry.signature.clone(),
            domain: Arc::clone(&symmetry.domain),
            tiling: self.artwork.tiles.tiling().cloned(),
            number,
        })
    }

    pub(super) fn receive_choices(&mut self, search: &ChoiceSearch, found: Choices) {
        if self.choices.signature.as_ref() != Some(&search.signature) {
            return;
        }
        let place = (marks(search.tiling.as_ref()), search.number);
        self.choices.known.insert(place, found);
        let selected = self.choices.selected.map(|number| self.known(number));
        if self.present_number().is_none() && selected == Some(Known::Listed(0)) {
            self.select_present_number();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::{ColouringId, SearchBudget};
    use escher_render::{Colour, Paint};
    use escher_scene::{
        ChosenColouring, ColouringChoice, MOST_DEFAULT_COLOURS, whole_face, whole_face_fill,
    };

    use super::Known;
    use crate::choices::Choices;
    use crate::gallery::Entry;
    use crate::search::{Finding, Search};
    use crate::session::tests::{apply, put_picture, search, session, symmetry};
    use crate::session::{Action, Message, NextTiles, Session};
    use crate::tiles::Arrangement;
    use crate::ui::Command;

    fn open(text: &str) -> Session {
        let mut session = session(text);
        session.watch_tiles_panel(true);
        session
    }

    fn searched(session: &mut Session, budget: SearchBudget) -> Option<u8> {
        let search = session.take_search()?;
        let Search::Choices(choices) = &search else {
            panic!("another search runs: {search:?}");
        };
        let number = choices.number;
        session.receive_finding(search.run(budget));
        Some(number)
    }

    fn select(session: &mut Session, number: u8) {
        session.act(Action::Single, |session| session.select_number(number));
        while session.known(number) == Known::Searching {
            search(session);
        }
    }

    fn choose(session: &mut Session, id: &str) {
        let digits = id.trim_end_matches(char::is_alphabetic);
        select(session, digits.parse().expect("the id has a number"));
        let list = session.selected_list().expect("the search is complete");
        let mut ids = list.list().iter().map(|found| found.id().to_string());
        let place = ids.position(|found| found == id);
        let place = place.expect("the colouring exists");
        session.act(Action::Single, |session| session.choose(place));
    }

    fn colours(session: &Session) -> Vec<Colour> {
        let slots = session.slots().listed();
        slots.map(|(_, slot)| slot.colour).collect()
    }

    fn paint(session: &mut Session, slot: usize, colour: Colour) {
        session.act(Action::Single, |session| session.select(slot));
        session.act(Action::Single, |session| session.paint(colour));
    }

    fn red() -> Colour {
        Colour::from_srgb8(200, 0, 0)
    }

    #[test]
    fn panel_lists_the_colourings_of_every_number() {
        for (text, counts) in [
            ("*442", [1, 1, 0, 11, 0, 1, 0, 38, 1, 2, 0, 19]),
            ("o", [1, 1, 2, 5, 4, 10, 6, 13, 11, 16, 10, 26]),
            ("732", [1, 0, 0, 0, 0, 0, 2, 1, 1, 0, 0, 0]),
        ] {
            let mut session = open(text);
            while let Some(next) = session.take_search() {
                session.receive_finding(next.run(SearchBudget::DEFAULT));
            }
            let known: Vec<_> = (1..=MOST_DEFAULT_COLOURS)
                .map(|number| session.known(number))
                .collect();
            assert_eq!(known, counts.map(Known::Listed), "{text}");
            session.select_number(4);
            let ids: Vec<_> = session
                .selected_list()
                .expect("the search is complete")
                .list()
                .iter()
                .map(|found| found.id().to_string())
                .collect();
            match text {
                "o" => assert_eq!(ids, ["4a", "4b", "4c", "4d", "4e"]),
                "732" => assert_eq!(ids, ["1a"]),
                _ => assert_eq!(ids.len(), 11),
            }
        }
    }

    #[test]
    fn selected_number_comes_first_and_a_stopped_search_ends_the_others() {
        let mut session = session("*442");
        assert!(session.take_search().is_none());
        session.watch_tiles_panel(true);
        assert_eq!(session.selected_number(), Some(2));
        let enough = SearchBudget::DEFAULT;
        let stops = SearchBudget::new(1).expect("one step is allowed");
        assert_eq!(searched(&mut session, enough), Some(2));
        assert_eq!(session.known(8), Known::Nothing);
        session.select_number(8);
        assert_eq!(session.known(8), Known::Searching);
        assert_eq!(searched(&mut session, enough), Some(8));
        assert_eq!(searched(&mut session, enough), Some(1));
        assert_eq!(searched(&mut session, enough), Some(3));
        session.select_number(3);
        assert_eq!(session.selected_number(), Some(8));
        assert_eq!(searched(&mut session, stops), Some(4));
        assert!(matches!(session.known(4), Known::Stopped(_)));
        assert_eq!(searched(&mut session, enough), None);
        assert_eq!(session.known(5), Known::Nothing);
        session.select_number(6);
        assert!(session.previewed().is_none());
        assert_eq!(searched(&mut session, enough), Some(6));
        assert!(session.previewed().is_some());
        assert_eq!(searched(&mut session, enough), None);
    }

    #[test]
    fn number_in_search_says_so_without_being_selected() {
        let mut session = open("o");
        assert_eq!(searched(&mut session, SearchBudget::DEFAULT), Some(2));
        let running = session.take_search().expect("a number is searched");
        assert_eq!(session.known(1), Known::Searching);
        assert_eq!(session.known(3), Known::Nothing);
        apply(&mut session, "*442");
        assert_eq!(session.known(1), Known::Nothing);
        session.receive_finding(running.run(SearchBudget::DEFAULT));
        assert_eq!(session.known(1), Known::Nothing);
    }

    #[test]
    fn failed_search_does_not_end_the_others() {
        let mut session = open("*442");
        let search = session.take_search();
        let Some(Search::Choices(search)) = search else {
            panic!("another search runs: {search:?}");
        };
        let failed = Choices::Failed("It failed.".to_owned());
        session.receive_finding(Finding::Choices(search, failed));
        let next = std::iter::from_fn(|| searched(&mut session, SearchBudget::DEFAULT));
        assert_eq!(next.count(), usize::from(MOST_DEFAULT_COLOURS) - 1);
    }

    #[test]
    fn message_of_a_stopped_default_search_goes_with_a_choice() {
        let mut stopped = symmetry("*442");
        let mut other = symmetry("732").colouring;
        core::mem::swap(&mut stopped.colouring, &mut other);
        stopped.uncoloured = Some("the search stopped".to_owned());
        let message = Message::Problem("the search stopped".to_owned());
        for id in ["4a", "1a"] {
            let mut session = open("o");
            session.receive_symmetry(stopped.clone());
            assert_eq!(session.message(), message);
            choose(&mut session, id);
            assert_eq!(session.message(), Message::None, "{id}");
        }
    }

    #[test]
    fn closed_panel_starts_no_search_and_the_awaited_arrangement_comes_first() {
        let mut session = open("*732");
        let running = session.take_search().expect("a number is searched");
        assert!(session.take_search().is_none());
        session.choose_tiles(Some(0));
        assert!(session.take_search().is_none());
        session.receive_finding(running.run(SearchBudget::DEFAULT));
        assert_eq!(session.known(2), Known::Nothing);
        let next = session.take_search();
        assert!(matches!(next, Some(Search::Arrangement(_))), "{next:?}");
        session.receive_finding(next.expect("a search runs").run(SearchBudget::DEFAULT));
        assert_eq!(searched(&mut session, SearchBudget::DEFAULT), Some(1));
        assert!(session.previewed().is_some());
        session.choose_tiles(None);
        assert_eq!(session.known(2), Known::Listed(1));
        assert!(session.previewed().is_some());
        session.watch_tiles_panel(false);
        assert!(session.take_search().is_none() && session.previewed().is_none());
    }

    fn polygons(text: &str, name: &str) -> Session {
        let mut session = open(text);
        choose_polygons(&mut session, name);
        search(&mut session);
        session
    }

    fn choose_polygons(session: &mut Session, name: &str) {
        let symmetry = session.symmetry().expect("a symmetry is shown");
        let mut tilings = symmetry.tilings.iter();
        let place = tilings.position(|tiling| tiling.to_string() == name);
        assert!(place.is_some(), "{name}");
        session.act(Action::Single, |session| session.choose_tiles(place));
    }

    fn choose_arrangement(session: &mut Session, pictures: u8, id: &str) {
        select(session, pictures);
        let list = session.selected_list().expect("the search is complete");
        let mut ids = list.list().iter().map(|found| found.id().to_string());
        let place = ids.position(|found| found == id);
        let place = place.expect("the arrangement exists");
        session.act(Action::Single, |session| session.choose(place));
        assert_eq!(session.chosen_place(), Some(place));
    }

    fn present_id(session: &Session) -> Option<String> {
        let arrangement = session.tiles().arrangement()?;
        Some(arrangement.id().to_string())
    }

    #[test]
    fn panel_lists_the_arrangements_of_every_number_that_can_occur() {
        for (text, name, expected) in [
            ("*632", "{6,3}", [(1, 7)].as_slice()),
            ("*532", "{5,3}", &[(1, 1), (2, 2), (3, 1), (4, 1), (5, 0)]),
            ("*632", "111", &[(6, 3), (12, 5)]),
            ("*732", "001", &[(10, 14)]),
            ("*732", "111", &[]),
        ] {
            let mut session = open(text);
            choose_polygons(&mut session, name);
            while let Some(next) = session.take_search() {
                session.receive_finding(next.run(SearchBudget::DEFAULT));
            }
            let numbers = session.numbers();
            let known = numbers
                .iter()
                .map(|&number| (number, session.known(number)));
            let known: Vec<_> = known.take(expected.len().max(1)).collect();
            let expected = expected
                .iter()
                .map(|&(number, count)| (number, Known::Listed(count)));
            assert_eq!(known, expected.collect::<Vec<_>>(), "{text} {name}");
            assert_eq!(
                session.selected_number(),
                numbers.first().copied(),
                "{text} {name}"
            );
        }
    }

    #[test]
    fn chosen_arrangement_fills_like_its_id_in_one_step_and_needs_no_search() {
        for (text, name, marks, pictures, id) in [
            ("*442", "{4,4}", [false, true, false], 1, "8c"),
            ("*632", "001", [false, false, true], 6, "24b"),
            ("*732", "{7,3}", [false, true, false], 2, "28c"),
        ] {
            let mut session = polygons(text, name);
            session.command(Command::ZoomIn);
            let (view, before) = (session.view(), session.artwork.clone());
            let steps = session.can_undo();
            assert!(steps);
            choose_arrangement(&mut session, pictures, id);
            assert_eq!(session.view(), view);
            assert!(!session.awaits_arrangement() && session.image_request().is_some());
            let after = session.artwork.clone();
            assert_ne!(before, after, "{text}");
            let request = session.take_request().expect("the tiles changed");
            let face = whole_face(&symmetry(text).domain, marks).expect("the polygons exist");
            let paints = colours(&session).into_iter().map(Paint::Solid).collect();
            let id = ColouringId::parse_arrangement(id).expect("the id is valid");
            let expected = whole_face_fill(face, id, paints, SearchBudget::DEFAULT);
            assert_eq!(request.fill().ok(), expected.ok(), "{text}");
            assert!(session.undo());
            assert_eq!(session.artwork, before, "{text}");
            assert!(session.redo());
            assert_eq!(session.artwork, after, "{text}");
            assert_eq!(present_id(&session), Some(id.to_string()));
        }
    }

    #[test]
    fn chosen_arrangement_stays_with_its_tiling_and_the_default_is_no_step() {
        let mut session = polygons("*442", "{4,4}");
        let default = present_id(&session).expect("the default is found");
        choose_arrangement(&mut session, 1, &default);
        let before = session.artwork.clone();
        choose_arrangement(&mut session, 1, "8c");
        choose_arrangement(&mut session, 1, "8c");
        choose_polygons(&mut session, "{4,4}");
        session.act(Action::Single, |session| {
            session.choose_entry(Entry {
                signature: "*442",
                polygons: Some("{4,4}"),
            });
        });
        assert_eq!(present_id(&session).as_deref(), Some("8c"));
        assert!(session.undo());
        assert_eq!(session.artwork, before);
        assert!(session.redo());
        choose_polygons(&mut session, "011");
        search(&mut session);
        assert!(session.undo());
        assert_eq!(present_id(&session).as_deref(), Some("8c"));
        choose_polygons(&mut session, "011");
        choose_polygons(&mut session, "{4,4}");
        assert_eq!(present_id(&session), Some(default));
        choose_arrangement(&mut session, 1, "8c");
        apply(&mut session, "*442");
        assert_eq!(session.artwork.tiles, before.tiles);
    }

    #[test]
    fn plain_polygons_offer_the_arrangements_and_a_choice_replaces_the_colours() {
        let mut session = polygons("*632", "001");
        let default = present_id(&session).expect("the default is found");
        session.act(Action::Single, |session| {
            session.choose_plain_polygons(true);
        });
        assert_eq!(
            (session.selected_number(), session.chosen_place()),
            (Some(3), None)
        );
        let plain = session.artwork.clone();
        for id in ["12b", default.as_str()] {
            choose_arrangement(&mut session, 3, id);
            assert!(!session.shows_plain_polygons());
            assert_eq!(present_id(&session).as_deref(), Some(id));
            assert_eq!(session.slots().active(), 3);
            assert!(session.undo());
            assert_eq!(session.artwork, plain);
        }
    }

    fn choose_plain(session: &mut Session, is_plain: bool) {
        session.act(Action::Single, |session| {
            session.choose_plain_polygons(is_plain);
        });
    }

    #[test]
    fn pictures_return_in_the_chosen_arrangement_of_the_same_tiling() {
        let mut session = polygons("*632", "001");
        let default = present_id(&session);
        choose_arrangement(&mut session, 3, "12b");
        put_picture(&mut session, 2);
        let chosen = session.artwork.clone();
        choose_plain(&mut session, true);
        assert!(session.shows_plain_polygons() && session.no_pictures().is_none());
        let plain = session.artwork.clone();
        choose_plain(&mut session, false);
        assert_eq!(session.artwork, chosen);
        assert_eq!(present_id(&session).as_deref(), Some("12b"));
        assert!(!session.awaits_arrangement() && session.image_request().is_some());
        assert!(session.undo());
        assert_eq!(session.artwork, plain);
        assert!(session.undo() && session.redo());
        assert_eq!(session.artwork, plain);
        choose_plain(&mut session, false);
        assert_eq!(session.artwork, chosen);
        choose_plain(&mut session, true);
        choose_polygons(&mut session, "011");
        choose_polygons(&mut session, "001");
        assert_eq!(present_id(&session), default);
        choose_plain(&mut session, true);
        choose_plain(&mut session, false);
        assert_eq!(present_id(&session), default);
    }

    fn stop_default(session: &mut Session) {
        let Some(Search::Arrangement(tiling)) = session.take_search() else {
            panic!("the default is searched");
        };
        let missing = Arrangement::Missing("It stopped.".to_owned());
        session.receive_finding(Finding::Arrangement(tiling, missing));
    }

    #[test]
    fn pictures_need_a_choice_after_a_stopped_search_and_then_keep_it() {
        let mut session = open("*632");
        choose_polygons(&mut session, "001");
        stop_default(&mut session);
        assert_eq!(session.no_pictures().as_deref(), Some("It stopped."));
        assert!(!session.offers_arrangements());
        select(&mut session, 3);
        assert!(session.offers_arrangements());
        assert_eq!(
            session.no_pictures().as_deref(),
            Some("It stopped. To use pictures, click a small picture below.")
        );
        let before = session.artwork.clone();
        choose_plain(&mut session, false);
        assert_eq!(session.artwork, before);
        choose_arrangement(&mut session, 3, "12b");
        choose_plain(&mut session, true);
        assert!(session.no_pictures().is_none());
        choose_plain(&mut session, false);
        assert_eq!(present_id(&session).as_deref(), Some("12b"));
        assert!(session.undo() && session.undo() && session.undo());
        assert_eq!(session.artwork, before);
        assert!(session.no_pictures().is_some());
    }

    #[test]
    fn plain_colours_after_the_choice_of_a_late_default_return_to_it() {
        let mut session = open("*632");
        choose_polygons(&mut session, "001");
        let awaited = session.take_search().expect("the default is searched");
        choose_plain(&mut session, true);
        let default = awaited.run(SearchBudget::DEFAULT);
        let Finding::Arrangement(_, Arrangement::Found { arrangement, .. }) = &default else {
            panic!("the tiling has an arrangement: {default:?}");
        };
        let id = arrangement.id().to_string();
        session.receive_finding(Finding::Arrangement(
            symmetry("*442").tilings.remove(0),
            Arrangement::Missing("none".to_owned()),
        ));
        choose_arrangement(&mut session, 3, &id);
        choose_plain(&mut session, true);
        session.receive_finding(default);
        choose_plain(&mut session, false);
        assert_eq!(present_id(&session), Some(id));
        let settled = session.artwork.settled(&session.arrangements);
        assert_eq!(session.artwork, settled);
        assert!(session.undo());
        assert!(session.shows_plain_polygons());
        assert!(session.undo());
        assert!(!session.shows_plain_polygons());
    }

    #[test]
    fn default_that_arrives_after_its_own_choice_makes_no_step() {
        let mut session = open("*632");
        choose_polygons(&mut session, "001");
        let awaited = session.take_search().expect("the default is searched");
        session.act(Action::Single, |session| {
            session.choose_plain_polygons(true);
        });
        let default = awaited.run(SearchBudget::DEFAULT);
        let Finding::Arrangement(_, Arrangement::Found { arrangement, .. }) = &default else {
            panic!("the tiling has an arrangement: {default:?}");
        };
        let id = arrangement.id().to_string();
        session.receive_finding(Finding::Arrangement(
            symmetry("*442").tilings.remove(0),
            Arrangement::Plain(None),
        ));
        choose_arrangement(&mut session, 3, &id);
        session.receive_finding(default);
        choose_arrangement(&mut session, 3, &id);
        assert!(session.undo());
        assert!(session.shows_plain_polygons());
    }

    #[test]
    fn arrangement_can_be_chosen_where_the_default_search_failed() {
        let mut session = open("*732");
        choose_polygons(&mut session, "{3,7}");
        stop_default(&mut session);
        assert_eq!(session.selected_number(), Some(1));
        while session
            .selected_list()
            .is_none_or(|list| list.list().is_empty())
        {
            assert!(searched(&mut session, SearchBudget::DEFAULT).is_some());
        }
        assert_eq!(
            (session.selected_number(), session.known(2)),
            (Some(3), Known::Listed(0))
        );
        choose_arrangement(&mut session, 3, "18a");
        assert_eq!(session.message(), Message::None);
        assert!(session.no_pictures().is_none());
        assert!(session.undo());
        assert_eq!(
            session.message(),
            Message::Problem("It stopped.".to_owned())
        );
    }

    #[test]
    fn pictures_and_colours_stay_with_their_slots_when_the_arrangement_changes() {
        let mut session = polygons("*442", "{4,4}");
        choose_arrangement(&mut session, 3, "24a");
        paint(&mut session, 1, red());
        put_picture(&mut session, 2);
        let (_, kept) = session.slots().listed().nth(2).expect("the slot exists");
        let kept = kept.clone();
        choose_arrangement(&mut session, 1, "8c");
        assert_eq!(session.slots().active(), 1);
        assert!(session.slots().shown_picture(2).is_none());
        choose_arrangement(&mut session, 3, "24b");
        assert_eq!(colours(&session)[1], red());
        assert!(session.slots().shown_picture(2).is_some());
        assert_eq!(session.slots().get(2), Some(&kept));
    }

    #[test]
    fn late_arrangements_change_only_their_own_list() {
        let mut session = polygons("*442", "{4,4}");
        let late = session.take_search().expect("a number is searched");
        choose_polygons(&mut session, "011");
        let before = session.artwork.clone();
        session.receive_finding(late.run(SearchBudget::DEFAULT));
        assert_eq!(session.artwork, before);
        assert_eq!(session.known(2), Known::Searching);
        assert!(session.previewed().is_none());
        search(&mut session);
        choose_polygons(&mut session, "{4,4}");
        assert_eq!(session.known(1), Known::Listed(16));
    }

    #[test]
    fn choice_fills_like_its_id_in_one_step_and_needs_no_search() {
        for (text, id) in [("*442", "4c"), ("o", "5b"), ("732", "7b"), ("*642", "1a")] {
            let mut session = open(text);
            session.command(Command::ZoomIn);
            let (view, before) = (session.view(), session.artwork.clone());
            choose(&mut session, id);
            let after = session.artwork.clone();
            assert_ne!(before, after, "{text}");
            assert_eq!(session.view(), view);
            let request = session.take_request().expect("the tiles changed");
            let paints: Vec<_> = colours(&session).into_iter().map(Paint::Solid).collect();
            let present = session
                .tiles()
                .coloured(session.symmetry().expect("it is shown"));
            let present = present.expect("basic tiles are shown");
            let one_step = SearchBudget::new(1).expect("one step is allowed");
            let chosen = present.chosen().clone();
            let found = chosen.fill(&symmetry(text).domain, paints.clone(), one_step);
            assert_eq!(request.fill().ok(), found.ok(), "{text}");
            let choice = ColouringChoice::Id(id.parse().expect("the id is valid"));
            let expected = ChosenColouring::from(choice).fill(
                &symmetry(text).domain,
                paints,
                SearchBudget::DEFAULT,
            );
            assert_eq!(request.fill().ok(), expected.ok(), "{text}");
            assert!(session.undo());
            assert_eq!(session.artwork, before, "{text}");
            assert!(!session.can_undo());
            assert!(session.redo());
            assert_eq!(session.artwork, after, "{text}");
        }
    }

    #[test]
    fn choice_of_the_present_colouring_is_no_step() {
        let mut session = open("*442");
        choose(&mut session, "2a");
        assert!(!session.can_undo());
        choose(&mut session, "4b");
        choose(&mut session, "4b");
        let chosen = session.artwork.clone();
        session.act(Action::Single, |session| session.choose_tiles(None));
        session.act(Action::Single, |session| {
            session.choose_entry(Entry {
                signature: "*442",
                polygons: None,
            });
        });
        assert_eq!(session.artwork, chosen);
        assert!(session.undo() && !session.can_undo());
        session.act(Action::Single, |session| session.choose_tiles(Some(0)));
        session.act(Action::Single, |session| session.choose_tiles(None));
        assert_eq!(session.slots().active(), 2);
    }

    #[test]
    fn selected_number_follows_the_tiles_and_makes_no_step() {
        let mut session = open("*442");
        choose(&mut session, "4b");
        select(&mut session, 8);
        assert_eq!(session.slots().active(), 4);
        session.act(Action::Single, |session| session.paint(red()));
        assert_eq!(session.selected_number(), Some(8));
        assert!(session.undo());
        assert_eq!(session.selected_number(), Some(8));
        assert!(session.undo());
        assert_eq!(session.selected_number(), Some(2));
        assert!(!session.can_undo() && session.redo());
        assert_eq!(session.selected_number(), Some(4));
        select(&mut session, 8);
        session.watch_tiles_panel(false);
        session.watch_tiles_panel(true);
        assert_eq!(session.selected_number(), Some(4));
    }

    #[test]
    fn hidden_slots_keep_their_colour_and_picture_until_the_symmetry_changes() {
        let mut session = open("*442");
        choose(&mut session, "4a");
        let defaults = colours(&session);
        paint(&mut session, 2, red());
        put_picture(&mut session, 3);
        choose(&mut session, "2a");
        let listed: Vec<_> = session.slots().listed().map(|(slot, _)| slot).collect();
        assert_eq!(listed, [0, 1, 3]);
        choose(&mut session, "4b");
        assert_eq!(colours(&session)[2], red());
        assert!(session.slots().shown_picture(3).is_some());
        assert!(session.undo());
        assert!(session.undo());
        assert_eq!(colours(&session)[2], red());

        choose(&mut session, "2a");
        apply(&mut session, "o");
        choose(&mut session, "4a");
        assert_eq!(colours(&session), defaults);
        assert!(session.slots().shown_picture(3).is_some());
        paint(&mut session, 2, red());
        apply(&mut session, "*442");
        choose(&mut session, "4a");
        assert_eq!(colours(&session), defaults);
    }

    #[test]
    fn late_result_changes_neither_the_tiles_nor_the_list_of_another_symmetry() {
        let mut session = open("o");
        let late = session.take_search().expect("a number is searched");
        apply(&mut session, "*442");
        let before = session.artwork.clone();
        session.act(Action::Single, |session| session.choose(0));
        session.receive_finding(late.run(SearchBudget::DEFAULT));
        assert_eq!(session.artwork, before);
        assert!(session.take_request().is_none());
        assert_eq!(session.known(2), Known::Searching);
        assert!(session.previewed().is_none());
        choose(&mut session, "8c");
        let running = session.take_search().expect("another number is searched");
        let chosen = session.artwork.clone();
        assert!(session.undo() && session.redo());
        session.receive_finding(running.run(SearchBudget::DEFAULT));
        assert_eq!(session.artwork, chosen);
    }

    #[test]
    fn results_and_the_colouring_outlast_a_shape_and_end_with_the_symmetry() {
        let mut session = open("o");
        choose(&mut session, "4c");
        let list = session.previewed().expect("the list is shown").list;
        session.act(Action::Single, |session| session.set_shape_value(0, 2.0));
        let reshaped = session.previewed().expect("the list is shown");
        assert!(Arc::ptr_eq(&list, &reshaped.list));
        assert_eq!(session.slots().active(), 4);
        assert!(
            session
                .take_request()
                .expect("the shape changed")
                .fill()
                .is_ok()
        );
        session.act(Action::Single, |session| {
            session.ask_symmetry(NextTiles::Same);
        });
        apply(&mut session, "o");
        assert_eq!(session.slots().active(), 2);
        assert_eq!(session.known(4), Known::Listed(5));
        apply(&mut session, "*442");
        assert_eq!(session.known(4), Known::Nothing);
    }
}
