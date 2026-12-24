use std::collections::BTreeMap;
use std::sync::Arc;

use escher_group::ColouringsOfIndex;
use escher_scene::MOST_DEFAULT_COLOURS;
use escher_signature::Signature;

use super::Session;
use crate::colourings::{ColouringSearch, Colourings, Previewed, coloured};
use crate::search::Search;
use crate::tiles::{ColouredTiles, Tiles};

#[derive(Debug, Default)]
pub(super) struct ColouringPanel {
    pub(super) has_chosen_default: bool,
    is_open: bool,
    selected: u8,
    signature: Option<Signature>,
    known: BTreeMap<u8, Colourings>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Known {
    Nothing,
    Searching,
    Stopped(String),
    Failed(String),
    Listed(usize),
}

impl ColouringPanel {
    pub(super) fn start(&mut self, signature: Option<&Signature>) {
        self.has_chosen_default = false;
        if self.signature.as_ref() != signature {
            self.signature = signature.cloned();
            self.known.clear();
        }
    }

    fn next(&self) -> Option<u8> {
        let is_unknown = |number: &u8| !self.known.contains_key(number);
        Some(self.selected).filter(is_unknown).or_else(|| {
            (1..=MOST_DEFAULT_COLOURS)
                .take_while(|number| {
                    !matches!(self.known.get(number), Some(Colourings::Stopped(_)))
                })
                .find(is_unknown)
        })
    }
}

impl Session {
    pub(crate) fn present_colouring(&self) -> Option<&ColouredTiles> {
        self.artwork.tiles.coloured(self.symmetry()?)
    }

    pub(crate) fn watch_tiles_panel(&mut self, is_open: bool) {
        let was_open = core::mem::replace(&mut self.colourings.is_open, is_open);
        if is_open && !was_open {
            self.select_present_number();
        }
    }

    pub(super) fn select_present_number(&mut self) {
        let number = self.present_colouring().map(ColouredTiles::number);
        if let Some(Ok(number)) = number.map(u8::try_from) {
            self.colourings.selected = number;
        }
    }

    pub(crate) fn selected_number(&self) -> u8 {
        self.colourings.selected
    }

    pub(crate) fn select_number(&mut self, number: u8) {
        if (1..=MOST_DEFAULT_COLOURS).contains(&number) && self.known(number) != Known::Listed(0) {
            self.colourings.selected = number;
        }
    }

    pub(crate) fn known(&self, number: u8) -> Known {
        match self.colourings.known.get(&number) {
            Some(Colourings::Listed(found)) => Known::Listed(found.list().len()),
            Some(Colourings::Stopped(reason)) => Known::Stopped(reason.clone()),
            Some(Colourings::Failed(reason)) => Known::Failed(reason.clone()),
            None if number == self.colourings.selected || self.is_searched(number) => {
                Known::Searching
            }
            None => Known::Nothing,
        }
    }

    fn is_searched(&self, number: u8) -> bool {
        match &self.search {
            Some(Search::Colourings(search)) => {
                search.colours == number
                    && Some(&search.signature) == self.colourings.signature.as_ref()
            }
            Some(Search::Arrangement(_)) | None => false,
        }
    }

    fn selected_list(&self) -> Option<&Arc<ColouringsOfIndex>> {
        match self.colourings.known.get(&self.colourings.selected)? {
            Colourings::Listed(found) => Some(found),
            Colourings::Stopped(_) | Colourings::Failed(_) => None,
        }
    }

    pub(crate) fn previewed(&self) -> Option<Previewed> {
        if !self.colourings.is_open || self.artwork.tiles.tiling().is_some() {
            return None;
        }
        Some(Previewed {
            symmetry: self.artwork.symmetry.clone()?,
            model: self.model,
            list: Arc::clone(self.selected_list()?),
        })
    }

    pub(crate) fn choose_colouring(&mut self, index: usize) {
        let (Some(symmetry), Some(list)) = (&self.artwork.symmetry, self.selected_list()) else {
            return;
        };
        let Some(chosen) = coloured(list, index) else {
            return;
        };
        let is_default = chosen == *symmetry.colouring;
        let tiles = Tiles::Basic((!is_default).then(|| Arc::new(chosen)));
        self.colourings.has_chosen_default |= is_default;
        if self.artwork.tiles != tiles {
            self.artwork.tiles = tiles;
            self.start_tiles();
        }
    }

    pub(super) fn next_colouring_search(&self) -> Option<ColouringSearch> {
        let symmetry = self.artwork.symmetry.as_ref()?;
        if !self.colourings.is_open || self.artwork.tiles.tiling().is_some() {
            return None;
        }
        Some(ColouringSearch {
            signature: symmetry.signature.clone(),
            domain: Arc::clone(&symmetry.domain),
            colours: self.colourings.next()?,
        })
    }

    pub(super) fn receive_colourings(&mut self, search: &ColouringSearch, found: Colourings) {
        if self.colourings.signature.as_ref() == Some(&search.signature) {
            self.colourings.known.insert(search.colours, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_render::{Colour, Paint};
    use escher_scene::{ChosenColouring, ColouringChoice};

    use escher_scene::MOST_DEFAULT_COLOURS;

    use super::Known;
    use crate::colourings::Colourings;
    use crate::gallery::Entry;
    use crate::search::{Finding, Search};
    use crate::session::tests::{apply, put_picture, search, session, symmetry};
    use crate::session::{Action, Message, NextTiles, Session};
    use crate::ui::Command;

    fn open(text: &str) -> Session {
        let mut session = session(text);
        session.watch_tiles_panel(true);
        session
    }

    fn searched(session: &mut Session, budget: SearchBudget) -> Option<u8> {
        let search = session.take_search()?;
        let Search::Colourings(colourings) = &search else {
            panic!("another search runs: {search:?}");
        };
        let number = colourings.colours;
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
        session.act(Action::Single, |session| session.choose_colouring(place));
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
        assert_eq!(session.selected_number(), 2);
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
        assert_eq!(session.selected_number(), 8);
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
        let Some(Search::Colourings(search)) = search else {
            panic!("another search runs: {search:?}");
        };
        let failed = Colourings::Failed("It failed.".to_owned());
        session.receive_finding(Finding::Colourings(search, failed));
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
    fn closed_panel_and_polygons_start_no_search_and_an_arrangement_comes_first() {
        let mut session = open("*732");
        let running = session.take_search().expect("a number is searched");
        assert!(session.take_search().is_none());
        session.choose_tiles(Some(0));
        assert!(session.take_search().is_none());
        session.receive_finding(running.run(SearchBudget::DEFAULT));
        let next = session.take_search();
        assert!(matches!(next, Some(Search::Arrangement(_))), "{next:?}");
        session.receive_finding(next.expect("a search runs").run(SearchBudget::DEFAULT));
        assert!(session.take_search().is_none() && session.previewed().is_none());
        session.choose_tiles(None);
        assert_eq!(session.known(2), Known::Listed(1));
        assert!(session.previewed().is_some());
        session.watch_tiles_panel(false);
        assert!(session.take_search().is_none() && session.previewed().is_none());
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
            let present = session.present_colouring().expect("basic tiles are shown");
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
        assert_eq!(session.selected_number(), 8);
        assert!(session.undo());
        assert_eq!(session.selected_number(), 8);
        assert!(session.undo());
        assert_eq!(session.selected_number(), 2);
        assert!(!session.can_undo() && session.redo());
        assert_eq!(session.selected_number(), 4);
        select(&mut session, 8);
        session.watch_tiles_panel(false);
        session.watch_tiles_panel(true);
        assert_eq!(session.selected_number(), 4);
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
        session.act(Action::Single, |session| session.choose_colouring(0));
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
