use std::collections::BTreeMap;
use std::sync::Arc;

use escher_scene::{MOST_DEFAULT_COLOURS, PolygonTiling};
use escher_signature::Signature;

use super::Session;
use crate::choices::{Choice, ChoiceSearch, Choices, Previewed};
use crate::ring::disk_for_a_ring;
use crate::search::Finding;
use crate::tiles::{Arrangement, Tiles};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Turning {
    Upright,
    Arranged { has_mirrored_neighbour: bool },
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
        let list = self.selected_list()?;
        list.iter()
            .position(|choice| choice.turning(tiles).is_some())
    }

    fn present_number(&self) -> Option<u8> {
        let number = match &self.artwork.tiles {
            Tiles::Basic(chosen) => {
                let coloured = self.symmetry()?.colouring_or(chosen.as_ref());
                return coloured.number().try_into().ok();
            }
            Tiles::Polygons {
                tiling,
                arrangement,
            } => match arrangement {
                Arrangement::Upright => tiling.upright_pictures(),
                Arrangement::Found(spread) => spread.arrangement.pictures(),
                Arrangement::Plain { .. } => return None,
            },
        };
        number.count().try_into().ok()
    }

    pub(crate) fn watch_tiles_panel(&mut self, is_open: bool) {
        let was_open = core::mem::replace(&mut self.choices.is_open, is_open);
        if is_open && !was_open {
            self.select_present_number();
        }
    }

    pub(super) fn select_present_number(&mut self) {
        let present = self.present_number();
        self.choices.selected = present.or_else(|| self.numbers().first().copied());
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
            Some(Choices::Listed(found)) => Known::Listed(found.len()),
            Some(Choices::Stopped(reason)) => Known::Stopped(reason.clone()),
            Some(Choices::Failed(reason)) => Known::Failed(reason.clone()),
            None if Some(number) == self.choices.selected || self.is_searched(number) => {
                Known::Searching
            }
            None => Known::Nothing,
        }
    }

    fn is_searched(&self, number: u8) -> bool {
        self.search.as_ref().is_some_and(|search| {
            search.number == number
                && marks(search.tiling.as_ref()) == marks(self.artwork.tiles.tiling())
                && Some(&search.signature) == self.choices.signature.as_ref()
        })
    }

    fn selected_list(&self) -> Option<Arc<[Choice]>> {
        let number = self.choices.selected?;
        match self.choices(number) {
            Some(Choices::Listed(found)) => Some(Arc::clone(found)),
            Some(Choices::Stopped(_) | Choices::Failed(_)) | None => {
                let tiling = self.artwork.tiles.tiling()?;
                let has_upright = u32::from(number) == tiling.upright_pictures().count();
                has_upright.then(|| Arc::from([Choice::one_for_each_kind(tiling)]))
            }
        }
    }

    pub(crate) fn has_unlisted_arrangement(&self) -> bool {
        let number = self.present_number();
        let spread = self.artwork.tiles.spread();
        spread.is_some_and(|spread| !spread.arrangement.is_valid())
            && number == self.choices.selected
            && number.is_some_and(|number| matches!(self.known(number), Known::Listed(_)))
    }

    pub(crate) fn has_no_further_arrangement(&self) -> bool {
        let mut further = self.numbers().into_iter().skip(1);
        self.artwork.tiles.tiling().is_some()
            && further.all(|number| self.known(number) == Known::Listed(0))
    }

    pub(crate) fn turnings(&self) -> Vec<Turning> {
        let slots = self.slots();
        let has_picture = (0..slots.active()).any(|slot| slots.shown_picture(slot).is_some());
        let chosen = self.chosen_choice().filter(|_| has_picture);
        let turnings = chosen.map_or_else(Vec::new, |choice| choice.turnings);
        if turnings.is_empty() {
            return Vec::new();
        }
        let arranged = turnings.iter().map(|turning| Turning::Arranged {
            has_mirrored_neighbour: turning.has_mirrored_neighbour(),
        });
        core::iter::once(Turning::Upright).chain(arranged).collect()
    }

    pub(crate) fn chosen_turning(&self) -> Option<usize> {
        self.chosen_choice()?.turning(&self.artwork.tiles)
    }

    pub(crate) fn choose_turning(&mut self, index: usize) {
        let Some(choice) = self.chosen_choice() else {
            return;
        };
        if choice.turning(&self.artwork.tiles) != Some(index)
            && let Some(tiles) = choice.turned(index)
        {
            self.take_tiles(tiles);
        }
    }

    fn chosen_choice(&self) -> Option<Choice> {
        let place = self.chosen_place()?;
        self.selected_list()?.get(place).cloned()
    }

    fn take_tiles(&mut self, tiles: Tiles) {
        if self.artwork.tiles != tiles {
            self.artwork.tiles = tiles;
            self.start_tiles();
        }
    }

    pub(crate) fn previewed(&self) -> Option<Previewed> {
        if !self.choices.is_open {
            return None;
        }
        Some(Previewed {
            symmetry: self.artwork.symmetry.clone()?,
            model: disk_for_a_ring(self.model),
            list: self.selected_list()?,
        })
    }

    pub(crate) fn choose(&mut self, index: usize) {
        let (Some(symmetry), Some(list)) = (&self.artwork.symmetry, self.selected_list()) else {
            return;
        };
        let Some(choice) = list.get(index) else {
            return;
        };
        let mut tiles = choice.tiles.clone();
        if let Tiles::Basic(coloured) = &mut tiles {
            coloured.take_if(|coloured| **coloured == *symmetry.colouring);
            self.choices.has_chosen_default |= coloured.is_none();
        }
        if choice.turning(&self.artwork.tiles).is_none() {
            self.take_tiles(tiles);
        }
    }

    pub(crate) fn take_search(&mut self) -> Option<ChoiceSearch> {
        if self.search.is_some() {
            return None;
        }
        self.search = self.next_choice_search();
        self.search.clone()
    }

    pub(crate) fn receive_finding(&mut self, finding: Finding) {
        self.search = None;
        self.receive_choices(finding);
    }

    fn next_choice_search(&self) -> Option<ChoiceSearch> {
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

    pub(super) fn receive_choices(
        &mut self,
        Finding {
            search, choices, ..
        }: Finding,
    ) {
        if self.choices.signature.as_ref() == Some(&search.signature) {
            let place = (marks(search.tiling.as_ref()), search.number);
            self.choices.known.insert(place, choices);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::{ColouringId, SearchBudget};
    use escher_render::{Colour, Paint};
    use escher_scene::{
        ArrangementChoice, ChosenColouring, ColouringChoice, MOST_DEFAULT_COLOURS, whole_face,
        whole_face_fill,
    };

    use super::{Known, Turning};
    use crate::choices::{Choice, Choices};
    use crate::gallery::Entry;
    use crate::search::Finding;
    use crate::session::tests::{apply, arrange, put_picture, search, session, symmetry};
    use crate::session::{Action, Message, NextTiles, Session};
    use crate::tiles::{Arrangement, Spread, Tiles};
    use crate::ui::Command;

    fn open(text: &str) -> Session {
        let mut session = session(text);
        session.watch_tiles_panel(true);
        session
    }

    fn searched(session: &mut Session, budget: SearchBudget) -> Option<u8> {
        let search = session.take_search()?;
        let number = search.number;
        session.receive_finding(Finding::of(search, budget));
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
        let mut ids = list.iter().map(name);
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
                session.receive_finding(Finding::of(next, SearchBudget::DEFAULT));
            }
            let known: Vec<_> = (1..=MOST_DEFAULT_COLOURS)
                .map(|number| session.known(number))
                .collect();
            assert_eq!(known, counts.map(Known::Listed), "{text}");
            session.select_number(4);
            let ids: Vec<_> = session
                .selected_list()
                .expect("the search is complete")
                .iter()
                .map(name)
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
        session.receive_finding(Finding::of(running, SearchBudget::DEFAULT));
        assert_eq!(session.known(1), Known::Nothing);
    }

    #[test]
    fn failed_search_does_not_end_the_others() {
        let mut session = open("*442");
        let search = session.take_search().expect("a number is searched");
        let choices = Choices::Failed("It failed.".to_owned());
        session.receive_finding(Finding {
            search,
            choices,
            found: None,
        });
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

    fn name(choice: &Choice) -> String {
        match &choice.tiles {
            Tiles::Basic(coloured) => {
                match coloured.as_ref().map(|tiles| tiles.chosen().choice()) {
                    Some(ColouringChoice::Id(id)) => id.to_string(),
                    other => panic!("the colouring has no id: {other:?}"),
                }
            }
            Tiles::Polygons { .. } => spread_name(&choice.tiles),
        }
    }

    fn spread_name(tiles: &Tiles) -> String {
        let spread = tiles.spread().map(|spread| {
            let id = spread.arrangement.id();
            if spread.is_upright {
                ArrangementChoice::UprightIn(id)
            } else {
                id.into()
            }
        });
        spread.unwrap_or(ArrangementChoice::Upright).to_string()
    }

    fn polygons(text: &str, name: &str) -> Session {
        let mut session = open(text);
        choose_polygons(&mut session, name);
        session
    }

    fn search_all(session: &mut Session) {
        while searched(session, SearchBudget::DEFAULT).is_some() {}
    }

    fn turning_names(session: &Session) -> Vec<String> {
        let turnings = session.turnings();
        if turnings.is_empty() {
            return Vec::new();
        }
        let choice = session.chosen_choice().expect("a colouring is present");
        let tiles = (0..=choice.turnings.len()).map(|place| choice.turned(place));
        let names: Vec<_> = tiles
            .map(|tiles| spread_name(&tiles.expect("the turning exists")))
            .collect();
        assert_eq!(names.len(), turnings.len());
        assert_eq!(turnings.first(), Some(&Turning::Upright));
        assert!(!turnings[1..].contains(&Turning::Upright));
        names
    }

    fn choose_turning(session: &mut Session, name: &str) {
        let place = turning_names(session)
            .iter()
            .position(|turning| turning == name);
        let place = place.expect("the turning exists");
        session.act(Action::Single, |session| session.choose_turning(place));
        assert_eq!(session.chosen_turning(), Some(place));
    }

    #[test]
    fn panel_lists_each_colouring_with_every_number_of_pictures_once() {
        for (text, polygons, expected) in [
            ("*632", "{6,3}", [(1, 1), (2, 0), (3, 1), (4, 3)].as_slice()),
            ("*442", "{4,4}", &[(1, 1), (2, 1)]),
            ("*732", "{7,3}", &[(1, 1), (2, 0)]),
            ("*732", "111", &[(3, 1)]),
            ("*(33)32", "{33,3}", &[(1, 1)]),
        ] {
            let mut session = open(text);
            choose_polygons(&mut session, polygons);
            assert_eq!(session.selected_number(), Some(expected[0].0), "{text}");
            search_all(&mut session);
            let numbers = session.numbers().into_iter();
            let known = numbers.map(|number| (number, session.known(number)));
            let known: Vec<_> = known.take(expected.len()).collect();
            let expected = expected.iter();
            let expected = expected.map(|&(number, count)| (number, Known::Listed(count)));
            assert_eq!(known, expected.collect::<Vec<_>>(), "{text} {polygons}");
        }
    }

    #[test]
    fn upright_pictures_come_first_and_the_arrangements_with_as_many_pictures_turn_them() {
        for (text, polygons, number, turnings) in [
            (
                "*632",
                "{6,3}",
                1,
                ["upright", "12a", "12b", "12c", "12d", "12e", "12f", "12g"].as_slice(),
            ),
            ("*732", "{7,3}", 1, &["upright", "14a", "14b", "14c"]),
            (
                "*442",
                "001",
                2,
                &["upright", "8a", "8b", "8c", "8d", "8e", "8f"],
            ),
            ("*632", "111", 3, &["upright"]),
            ("*732", "111", 3, &["upright"]),
        ] {
            let mut session = open(text);
            choose_polygons(&mut session, polygons);
            let before = session
                .previewed()
                .expect("the upright pictures are listed");
            assert_eq!(
                before.list.iter().map(name).collect::<Vec<_>>(),
                ["upright"]
            );
            assert_eq!(session.chosen_place(), Some(0));
            select(&mut session, number);
            let list = session.previewed().expect("the search is complete");
            assert!(list == before, "{text} {polygons}");
            put_picture(&mut session, 0);
            let shown = turning_names(&session);
            let expected = if turnings.len() > 1 { turnings } else { &[] };
            assert_eq!(shown, expected, "{text} {polygons}");
            assert_eq!(session.chosen_turning(), Some(0));
        }
    }

    #[test]
    fn upright_pictures_stay_listed_after_a_stopped_search() {
        let mut session = open("*632");
        choose_polygons(&mut session, "{6,3}");
        let one_step = SearchBudget::new(1).expect("one step is allowed");
        assert_eq!(searched(&mut session, one_step), Some(1));
        assert!(matches!(session.known(1), Known::Stopped(_)));
        assert_eq!(session.chosen_place(), Some(0));
        let previewed = session
            .previewed()
            .expect("the upright pictures are listed");
        assert_eq!(previewed.list.len(), 1);
        session.select_number(3);
        assert!(session.previewed().is_none());
        assert_eq!(searched(&mut session, one_step), Some(3));
        assert!(session.previewed().is_none());
    }

    #[test]
    fn turnings_are_offered_only_for_a_picture_and_the_choice_of_one_is_a_step() {
        let mut session = polygons("*442", "{4,4}");
        select(&mut session, 1);
        assert_eq!(session.turnings(), []);
        put_picture(&mut session, 0);
        let upright = session.artwork.clone();
        assert_eq!(turning_names(&session).len(), 17);
        choose_turning(&mut session, "8c");
        assert_eq!(present_id(&session).as_deref(), Some("8c"));
        assert_eq!(session.chosen_place(), Some(0));
        let turned = session.artwork.clone();
        assert_eq!(turned.slots, upright.slots);
        session.act(Action::Single, |session| session.choose(0));
        assert_eq!(session.artwork, turned);
        session.act(Action::Single, |session| session.choose_turning(99));
        assert_eq!(session.artwork, turned);
        assert!(session.undo());
        assert_eq!(session.artwork, upright);
        select(&mut session, 2);
        assert_eq!(session.turnings(), []);
        session.act(Action::Single, |session| session.choose(0));
        let names = turning_names(&session);
        assert_eq!(names.len(), 7);
        assert_eq!(names[0], format!("upright:{}", names[1]));
        assert_eq!(session.chosen_turning(), Some(0));
        assert_eq!(present_name(&session), names[0]);
        choose_turning(&mut session, &names[3]);
        session.act(Action::Single, |session| session.choose(0));
        assert_eq!(present_name(&session), names[3]);
    }

    #[test]
    fn missing_further_arrangements_are_known_only_after_every_search() {
        let mut session = open("*532");
        assert!(!session.has_no_further_arrangement());
        choose_polygons(&mut session, "{5,3}");
        assert!(!session.has_no_further_arrangement());
        search_all(&mut session);
        let further = session.numbers().into_iter().skip(1);
        let has_none = further
            .map(|number| session.known(number))
            .all(|known| known == Known::Listed(0));
        assert_eq!(session.has_no_further_arrangement(), has_none);
        choose_polygons(&mut session, "111");
        assert_eq!(session.numbers(), [3]);
        assert!(session.has_no_further_arrangement());
        let mut session = open("*442");
        choose_polygons(&mut session, "{4,4}");
        search_all(&mut session);
        assert!(!session.has_no_further_arrangement());
    }

    #[test]
    fn arrangement_outside_the_list_stays_until_another_is_chosen() {
        let mut session = open("*632");
        arrange(&mut session, 0, 2);
        assert_eq!(session.selected_number(), Some(2));
        assert!(!session.has_unlisted_arrangement());
        search(&mut session);
        assert_eq!(session.known(2), Known::Listed(0));
        assert!(session.has_unlisted_arrangement());
        assert_eq!(
            (session.selected_number(), session.chosen_place()),
            (Some(2), None)
        );
        select(&mut session, 1);
        assert!(!session.has_unlisted_arrangement());
        session.act(Action::Single, |session| session.choose(0));
        assert!(!session.has_unlisted_arrangement());
        assert_eq!(present_id(&session), None);
        session.select_number(2);
        assert_eq!(session.selected_number(), Some(1));
        assert!(session.undo());
        assert!(session.has_unlisted_arrangement());
    }

    #[test]
    fn closed_panel_starts_no_search() {
        let mut session = open("*732");
        let running = session.take_search().expect("a number is searched");
        assert!(session.take_search().is_none());
        session.choose_tiles(Some(0));
        assert!(session.take_search().is_none());
        session.receive_finding(Finding::of(running, SearchBudget::DEFAULT));
        assert_eq!(searched(&mut session, SearchBudget::DEFAULT), Some(1));
        session.choose_tiles(None);
        assert_eq!(session.known(2), Known::Listed(1));
        assert!(session.previewed().is_some());
        session.watch_tiles_panel(false);
        assert!(session.take_search().is_none() && session.previewed().is_none());
    }

    #[test]
    fn chosen_arrangement_stays_with_its_tiling() {
        let mut session = polygons("*442", "{4,4}");
        let before = session.artwork.clone();
        choose_arrangement(&mut session, 2, 0);
        let chosen = present_id(&session);
        choose_polygons(&mut session, "{4,4}");
        session.act(Action::Single, |session| {
            session.choose_entry(Entry {
                signature: "*442",
                polygons: Some("{4,4}"),
            });
        });
        assert_eq!(present_id(&session), chosen);
        assert!(session.undo());
        assert_eq!(session.artwork, before);
        assert!(session.redo());
        choose_polygons(&mut session, "011");
        assert!(session.undo());
        assert_eq!(present_id(&session), chosen);
        choose_polygons(&mut session, "011");
        choose_polygons(&mut session, "{4,4}");
        assert_eq!(present_id(&session), None);
        choose_arrangement(&mut session, 2, 0);
        apply(&mut session, "*442");
        assert_eq!(session.artwork.tiles, before.tiles);
    }

    #[test]
    fn arrangement_returns_after_plain_colours_and_a_preview_replaces_them() {
        let mut session = polygons("*442", "001");
        select(&mut session, 2);
        put_picture(&mut session, 0);
        choose_turning(&mut session, "8b");
        let chosen = session.artwork.clone();
        choose_plain(&mut session, true);
        assert!(session.shows_plain_polygons());
        assert_eq!(
            (session.selected_number(), session.chosen_place()),
            (Some(2), None)
        );
        assert_eq!(session.turnings(), []);
        let plain = session.artwork.clone();
        choose_plain(&mut session, false);
        assert_eq!(session.artwork, chosen);
        assert!(session.undo());
        assert_eq!(session.artwork, plain);
        session.act(Action::Single, |session| session.choose(0));
        assert!(!session.shows_plain_polygons());
        assert_eq!(present_id(&session), None);
        assert!(session.undo());
        choose_polygons(&mut session, "011");
        choose_polygons(&mut session, "001");
        choose_plain(&mut session, true);
        choose_plain(&mut session, false);
        assert_eq!(present_id(&session), None);
    }

    fn choose_polygons(session: &mut Session, name: &str) {
        let symmetry = session.symmetry().expect("a symmetry is shown");
        let mut tilings = symmetry.tilings.iter();
        let place = tilings.position(|tiling| tiling.to_string() == name);
        assert!(place.is_some(), "{name}");
        session.act(Action::Single, |session| session.choose_tiles(place));
    }

    fn choose_arrangement(session: &mut Session, pictures: u8, place: usize) {
        select(session, pictures);
        session.act(Action::Single, |session| session.choose(place));
        assert_eq!(session.chosen_place(), Some(place));
    }

    fn present_id(session: &Session) -> Option<String> {
        let spread = session.tiles().spread()?;
        Some(spread.arrangement.id().to_string())
    }

    fn present_name(session: &Session) -> String {
        spread_name(session.tiles())
    }

    #[test]
    fn upright_pictures_of_another_id_are_the_first_turning_of_the_same_colouring() {
        let mut session = polygons("*442", "{4,4}");
        choose_arrangement(&mut session, 2, 0);
        put_picture(&mut session, 0);
        let choice = session.chosen_choice().expect("a colouring is present");
        let other = choice.turnings.last().expect("it has turnings");
        let tiling = session.tiles().tiling().expect("polygons are shown");
        session.artwork.tiles = Tiles::Polygons {
            tiling: Arc::clone(tiling),
            arrangement: Arrangement::Found(Spread::upright(Arc::clone(other))),
        };
        session.start_tiles();
        let stored = session.artwork.clone();
        assert_eq!(session.chosen_turning(), Some(0));
        assert_eq!(session.chosen_place(), Some(0));
        assert!(!session.has_unlisted_arrangement());
        session.act(Action::Single, |session| session.choose_turning(0));
        session.act(Action::Single, |session| session.choose(0));
        assert_eq!(session.artwork, stored);
    }

    #[test]
    fn every_colouring_with_several_pictures_starts_upright() {
        let mut session = polygons("*442", "{4,4}");
        choose_arrangement(&mut session, 4, 0);
        put_picture(&mut session, 0);
        let names = turning_names(&session);
        choose_turning(&mut session, &names[1]);
        for place in [1, 2, 0] {
            choose_arrangement(&mut session, 4, place);
            assert_eq!(session.chosen_turning(), Some(0), "{place}");
            assert!(present_name(&session).starts_with("upright:"), "{place}");
        }
        for _ in 0..3 {
            assert!(session.undo());
        }
        assert_eq!(present_name(&session), names[1]);
        assert_eq!(session.chosen_turning(), Some(1));
    }

    #[test]
    fn chosen_arrangement_fills_like_its_id_in_one_step_and_needs_no_search() {
        for (text, name, marks, pictures, place) in [
            ("*442", "{4,4}", [false, true, false], 2, 0),
            ("*632", "{6,3}", [false, true, false], 4, 0),
            ("*632", "111", [true, true, true], 6, 1),
        ] {
            let mut session = polygons(text, name);
            session.command(Command::ZoomIn);
            let (view, before) = (session.view(), session.artwork.clone());
            let steps = session.can_undo();
            assert!(steps);
            choose_arrangement(&mut session, pictures, place);
            assert_eq!(session.view(), view);
            assert!(session.image_request().is_some());
            let after = session.artwork.clone();
            assert_ne!(before, after, "{text}");
            let request = session.take_request().expect("the tiles changed");
            let face = whole_face(&symmetry(text).domain, marks).expect("the polygons exist");
            let paints = colours(&session).into_iter().map(Paint::Solid).collect();
            let id = present_id(&session).expect("an arrangement is chosen");
            let choice = ColouringId::parse_arrangement(&id).expect("the id is valid");
            let choice = ArrangementChoice::UprightIn(choice);
            let expected = whole_face_fill(face, choice, paints, SearchBudget::DEFAULT);
            assert_eq!(request.fill().ok(), expected.ok(), "{text}");
            assert!(session.undo());
            assert_eq!(session.artwork, before, "{text}");
            assert!(session.redo());
            assert_eq!(session.artwork, after, "{text}");
            assert_eq!(present_id(&session), Some(id));
        }
    }

    fn choose_plain(session: &mut Session, is_plain: bool) {
        session.act(Action::Single, |session| {
            session.choose_plain_polygons(is_plain);
        });
    }

    #[test]
    fn pictures_and_colours_stay_with_their_slots_when_the_arrangement_changes() {
        let mut session = polygons("*442", "{4,4}");
        choose_arrangement(&mut session, 4, 0);
        paint(&mut session, 1, red());
        put_picture(&mut session, 2);
        let (_, kept) = session.slots().listed().nth(2).expect("the slot exists");
        let kept = kept.clone();
        choose_arrangement(&mut session, 1, 0);
        assert_eq!(session.slots().active(), 1);
        assert!(session.slots().shown_picture(2).is_none());
        choose_arrangement(&mut session, 4, 1);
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
        session.receive_finding(Finding::of(late, SearchBudget::DEFAULT));
        assert_eq!(session.artwork, before);
        assert_eq!(session.known(2), Known::Searching);
        assert_eq!(session.chosen_turning(), Some(0));
        search(&mut session);
        choose_polygons(&mut session, "{4,4}");
        assert_eq!(session.known(1), Known::Listed(1));
        put_picture(&mut session, 0);
        assert_eq!(turning_names(&session).len(), 17);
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
        session.receive_finding(Finding::of(late, SearchBudget::DEFAULT));
        assert_eq!(session.artwork, before);
        assert!(session.take_request().is_none());
        assert_eq!(session.known(2), Known::Searching);
        assert!(session.previewed().is_none());
        choose(&mut session, "8c");
        let running = session.take_search().expect("another number is searched");
        let chosen = session.artwork.clone();
        assert!(session.undo() && session.redo());
        session.receive_finding(Finding::of(running, SearchBudget::DEFAULT));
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
