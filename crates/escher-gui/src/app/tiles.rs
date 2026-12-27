use core::cell::{Cell, RefCell};
use core::ops::Range;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle as _, Image, ModelRc, SharedString, VecModel};

use super::{Controller, index};
use crate::choices::{
    Choice, Place, Preview, PreviewOrder, Previewed, Previews, Words, shows_alike,
};
use crate::panel::update_rows;
use crate::session::{Action, Known, Session, Turning};
use crate::symmetry::{capitalized, counted};
use crate::tiles::name;
use crate::ui::{MainWindow, NumberItem, PreviewItem, TilesState};

const NO_FURTHER_ARRANGEMENT: &str =
    "Escher finds no other arrangement here in which equal pictures never touch.";
const UNLISTED: &str =
    "The arrangement of the project is not in this list. It stays until you choose another.";

pub(super) struct TilesPanel {
    names: Rc<VecModel<SharedString>>,
    numbers: Rc<VecModel<NumberItem>>,
    previews: Rc<VecModel<PreviewItem>>,
    turnings: Rc<VecModel<SharedString>>,
    drawn: RefCell<Drawn>,
    set: Cell<u64>,
}

#[derive(Debug, Default)]
struct Drawn {
    of: Option<Previewed>,
    side: u32,
    large_side: u32,
    visible: Range<usize>,
    pointed: Option<usize>,
    pictures: BTreeMap<Place, Result<Image, String>>,
}

impl Drawn {
    fn small(&self, index: usize) -> Place {
        let side = self.side;
        Place { index, side }
    }

    fn large(&self, index: usize) -> Place {
        let side = self.large_side;
        Place { index, side }
    }

    fn keeps(&self, place: Place) -> bool {
        self.visible.contains(&place.index)
            && (place == self.small(place.index) || place == self.large(place.index))
    }

    fn missing(&self) -> VecDeque<Place> {
        let small = self.visible.clone().map(|index| self.small(index));
        let large = self.pointed.map(|index| self.large(index));
        small
            .chain(large)
            .filter(|place| !self.pictures.contains_key(place))
            .collect()
    }

    fn pointed_picture(&self) -> Option<&Image> {
        let picture = |place| self.pictures.get(&place)?.as_ref().ok();
        let index = self.pointed?;
        picture(self.large(index)).or_else(|| picture(self.small(index)))
    }
}

pub(super) fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let state = window.global::<TilesState<'_>>();
    let handler = Rc::clone(controller);
    state.on_choose(move |index| {
        if let Ok(index) = usize::try_from(index) {
            handler.act(Action::Single, |session| {
                session.choose_tiles(index.checked_sub(1));
            });
        }
    });
    let handler = Rc::clone(controller);
    state.on_choose_number(move |number| {
        if let Ok(number) = u8::try_from(number) {
            handler.act(Action::Single, |session| session.select_number(number));
        }
    });
    let handler = Rc::clone(controller);
    state.on_choose_preview(move |index| {
        if let Ok(index) = usize::try_from(index) {
            handler.act(Action::Single, |session| session.choose(index));
        }
    });
    let handler = Rc::clone(controller);
    state.on_choose_plain(move |is_plain| {
        handler.act(Action::Single, |session| {
            session.choose_plain_polygons(is_plain);
        });
    });
    let handler = Rc::clone(controller);
    state.on_choose_turning(move |index| {
        if let Ok(index) = usize::try_from(index) {
            handler.act(Action::Single, |session| session.choose_turning(index));
        }
    });
    let handler = Rc::clone(controller);
    state.on_view_changed(move || handler.change(|_| {}));
}

impl TilesPanel {
    pub(super) fn new(window: &MainWindow) -> Self {
        let names = Rc::new(VecModel::default());
        let numbers = Rc::new(VecModel::default());
        let previews = Rc::new(VecModel::default());
        let turnings = Rc::new(VecModel::default());
        let state = window.global::<TilesState<'_>>();
        state.set_names(ModelRc::from(Rc::clone(&names)));
        state.set_numbers(ModelRc::from(Rc::clone(&numbers)));
        state.set_previews(ModelRc::from(Rc::clone(&previews)));
        state.set_turnings(ModelRc::from(Rc::clone(&turnings)));
        Self {
            names,
            numbers,
            previews,
            turnings,
            drawn: RefCell::default(),
            set: Cell::default(),
        }
    }

    pub(super) fn show(&self, session: &Session, window: &MainWindow) -> Option<PreviewOrder> {
        let symmetry = session.symmetry()?;
        let state = window.global::<TilesState<'_>>();
        let names = core::iter::once(SharedString::from("Basic tiles"))
            .chain(symmetry.tilings.iter().map(|tiling| name(tiling).into()));
        update_rows(&self.names, names.collect());
        let polygons = session.tiles().tiling();
        let chosen = polygons
            .and_then(|tiling| symmetry.tilings.iter().position(|other| *other == **tiling))
            .map_or(0, |place| place + 1);
        state.set_chosen(index(Some(chosen)));
        state.set_mixed(polygons.is_some_and(|tiling| tiling.has_several_kinds()));
        state.set_plain(session.shows_plain_polygons());
        if !window.get_tiles_shown() {
            return self.show_previews(None, window);
        }
        let words = Words::of(polygons.map(Arc::as_ref));
        let numbers = session.numbers().into_iter();
        let numbers = numbers.map(|number| number_item(words, number, &session.known(number)));
        update_rows(&self.numbers, numbers.collect());
        state.set_number_heading(format!("Number of {}s", words.part).into());
        let selected = session.selected_number();
        state.set_number(selected.map_or(0, i32::from));
        let note = selected.map(|number| note(words, number, session.known(number)));
        state.set_note(note.unwrap_or_default().into());
        state.set_remark(remark(session).into());
        state.set_chosen_preview(index(session.chosen_place()));
        let turnings = session.turnings().into_iter().map(turning_text);
        update_rows(&self.turnings, turnings.collect());
        state.set_turning(index(session.chosen_turning()));
        self.show_previews(session.previewed(), window)
    }

    fn show_previews(&self, of: Option<Previewed>, window: &MainWindow) -> Option<PreviewOrder> {
        let state = window.global::<TilesState<'_>>();
        let side = |pixels| u32::try_from(pixels).ok().filter(|&side| side > 0);
        let large_side = side(window.get_large_preview_pixels())?;
        let side = side(window.get_preview_pixels())?;
        let mut drawn = self.drawn.borrow_mut();
        let is_new = drawn.of != of || (drawn.side, drawn.large_side) != (side, large_side);
        if is_new {
            let is_same_list = match (&drawn.of, &of) {
                (Some(drawn), Some(of)) => shows_alike(&drawn.list, &of.list),
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            };
            if !is_same_list {
                state.set_preview_count(index(of.as_ref().map(|of| of.list.len())).max(0));
                state.set_scroll(0.0);
            }
            *drawn = Drawn {
                of,
                side,
                large_side,
                ..Drawn::default()
            };
            self.set.set(self.set.get() + 1);
        }
        let count = drawn.of.as_ref().map_or(0, |of| of.list.len());
        let [first, rows, columns] = [
            state.get_first_row(),
            state.get_row_count(),
            state.get_columns(),
        ]
        .map(|number| usize::try_from(number).unwrap_or(0));
        let first = (first * columns).min(count);
        let visible = first..(first + rows * columns).min(count);
        let pointed = usize::try_from(state.get_pointed()).ok();
        let pointed = pointed.filter(|index| visible.contains(index));
        if !is_new && (&drawn.visible, drawn.pointed) == (&visible, pointed) {
            return None;
        }
        drawn.visible = visible;
        drawn.pointed = pointed;
        let mut pictures = core::mem::take(&mut drawn.pictures);
        pictures.retain(|&place, _| drawn.keeps(place));
        drawn.pictures = pictures;
        self.show_visible(&drawn);
        show_pointed(&drawn, &state);
        let Some(of) = drawn.of.clone() else {
            return Some(PreviewOrder::Stop);
        };
        Some(PreviewOrder::Draw(Previews {
            set: self.set.get(),
            of,
            left: drawn.missing(),
        }))
    }

    pub(super) fn receive(&self, preview: Preview, window: &MainWindow) {
        let Preview {
            set,
            place,
            picture,
        } = preview;
        let mut drawn = self.drawn.borrow_mut();
        if set == self.set.get() && drawn.keeps(place) {
            let picture = picture.map(Image::from_rgb8);
            drawn.pictures.insert(place, picture);
            self.show_visible(&drawn);
            show_pointed(&drawn, &window.global::<TilesState<'_>>());
        }
    }

    fn show_visible(&self, drawn: &Drawn) {
        let list = drawn.of.iter().flat_map(|of| of.list.iter());
        let visible = list.enumerate().skip(drawn.visible.start);
        let items = visible.take(drawn.visible.len()).map(|(place, choice)| {
            let drawn = drawn.pictures.get(&drawn.small(place));
            let (picture, problem) = match drawn {
                Some(Ok(picture)) => (picture.clone(), SharedString::new()),
                Some(Err(problem)) => (Image::default(), problem.into()),
                None => Default::default(),
            };
            let name = preview_name(choice);
            PreviewItem {
                index: index(Some(place)),
                label: match choice.id() {
                    Some(id) => {
                        let words = Words::of(choice.tiles.tiling().map(Arc::as_ref));
                        format!("{} {id}", capitalized(words.choice)).into()
                    }
                    None => name.clone(),
                },
                name,
                picture,
                problem,
            }
        });
        update_rows(&self.previews, items.collect());
    }
}

fn show_pointed(drawn: &Drawn, state: &TilesState<'_>) {
    let found = drawn
        .of
        .as_ref()
        .zip(drawn.pointed)
        .and_then(|(of, index)| {
            let choice = of.list.get(index)?;
            Some(match choice.id() {
                Some(id) => {
                    let words = Words::of(choice.tiles.tiling().map(Arc::as_ref));
                    format!("Larger preview of {} {id}", words.choice)
                }
                None => format!("Larger preview: {}", preview_name(choice)),
            })
        });
    let picture = drawn.pointed_picture();
    state.set_pointed_shown(picture.is_some());
    state.set_pointed_label(found.unwrap_or_default().into());
    state.set_pointed_picture(picture.cloned().unwrap_or_default());
}

fn preview_name(choice: &Choice) -> SharedString {
    match (choice.id(), choice.tiles.tiling()) {
        (Some(id), _) => id.to_string().into(),
        (None, Some(tiling)) if tiling.has_several_kinds() => "One picture for each kind".into(),
        (None, _) => "One picture for all".into(),
    }
}

fn turning_text(turning: Turning) -> SharedString {
    match turning {
        Turning::Upright => "Upright".into(),
        Turning::Arranged {
            id,
            has_mirrored_neighbour: false,
        } => id.to_string().into(),
        Turning::Arranged {
            id,
            has_mirrored_neighbour: true,
        } => format!("{id}, with mirrored neighbours").into(),
    }
}

fn remark(session: &Session) -> String {
    let unlisted = session.has_unlisted_arrangement().then_some(UNLISTED);
    let further = session
        .has_no_further_arrangement()
        .then_some(NO_FURTHER_ARRANGEMENT);
    let remarks: Vec<_> = unlisted.into_iter().chain(further).collect();
    remarks.join(" ")
}

fn number_item(words: Words, number: u8, known: &Known) -> NumberItem {
    let Words {
        choice,
        part,
        condition,
    } = words;
    let (note, description) = match known {
        Known::Nothing => (String::new(), String::new()),
        Known::Searching => ("Searching".to_owned(), "Searching".to_owned()),
        Known::Stopped(reason) => ("too many".to_owned(), reason.clone()),
        Known::Failed(reason) => ("failed".to_owned(), reason.clone()),
        Known::Listed(0) => (String::new(), format!("No {choice}s{condition}")),
        Known::Listed(count) => (count.to_string(), counted(*count, choice)),
    };
    NumberItem {
        number: number.into(),
        label: counted(number, part).into(),
        note: note.into(),
        description: description.into(),
        refused: *known == Known::Listed(0),
    }
}

fn note(words: Words, number: u8, known: Known) -> String {
    let Words {
        choice,
        part,
        condition,
    } = words;
    let parts = counted(number, part);
    match known {
        Known::Nothing => String::new(),
        Known::Searching => format!("Searching the {choice}s with {parts}"),
        Known::Stopped(reason) | Known::Failed(reason) => reason,
        Known::Listed(0) => format!("No {choice}s with {parts}{condition}"),
        Known::Listed(count) => format!("{} with {parts}", counted(count, choice)),
    }
}

#[cfg(test)]
mod tests {
    use core::time::Duration;
    use std::rc::Rc;
    use std::time::Instant;

    use escher_render::HyperbolicModel;
    use i_slint_backend_testing::init_no_event_loop;
    use slint::{ComponentHandle as _, Model as _, SharedPixelBuffer};

    use super::{Drawn, Words, number_item};
    use crate::app::{Controller, assemble};
    use crate::choices::{Place, Preview, PreviewOrder};
    use crate::session::{Action, Known, NextTiles};
    use crate::symmetry::Symmetry;
    use crate::threads::PATIENCE;
    use crate::ui::{MainWindow, Panel, PanelState, PreviewItem, TilesState};

    fn wait(window: &MainWindow, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < PATIENCE, "nothing changed");
            std::thread::sleep(Duration::from_millis(1));
            window.invoke_news_arrived();
        }
    }

    fn open(text: &str) -> (MainWindow, Rc<Controller>) {
        init_no_event_loop();
        let (window, controller) = assemble(None).expect("the window opens");
        wait(&window, || controller.session.borrow().symmetry().is_some());
        let built = Symmetry::build(text.parse().expect("the signature is valid"));
        let number = controller
            .session
            .borrow_mut()
            .ask_symmetry(NextTiles::Same);
        window.global::<PanelState<'_>>().set_open(Panel::Tiles);
        window.global::<TilesState<'_>>().set_visible_height(200.0);
        controller.receive(&window, number, built);
        wait(&window, || row(&window, 0).is_some());
        (window, controller)
    }

    fn row(window: &MainWindow, index: usize) -> Option<PreviewItem> {
        window
            .global::<TilesState<'_>>()
            .get_previews()
            .row_data(index)
    }

    fn width(window: &MainWindow, index: usize) -> u32 {
        let row = row(window, index).expect("the preview has a place");
        row.picture.size().width
    }

    #[test]
    fn panel_shows_only_the_previews_that_it_waits_for() {
        let (window, controller) = open("*22222");
        let panel = &controller.tiles_panel;
        window.global::<TilesState<'_>>().invoke_choose_number(4);
        assert!(row(&window, 0).is_none());
        wait(&window, || row(&window, 1).is_some());
        assert_eq!([0, 1].map(|index| width(&window, index)), [0, 0]);
        let set = panel.set.get();
        let small_side = u32::try_from(window.get_preview_pixels()).expect("the side is positive");
        let send = |set, index, picture| {
            let side = small_side;
            let preview = Preview {
                set,
                place: Place { index, side },
                picture,
            };
            panel.receive(preview, &window);
        };
        let small = || Ok(SharedPixelBuffer::new(3, 3));
        send(set - 1, 0, small());
        send(set, 64, small());
        assert_eq!([0, 1].map(|index| width(&window, index)), [0, 0]);
        send(set, 1, small());
        assert_eq!([0, 1].map(|index| width(&window, index)), [0, 3]);
        send(set, 0, Err("It failed.".to_owned()));
        let failed = row(&window, 0).expect("the preview has a place");
        assert_eq!(failed.problem, "It failed.");
        let side = u32::try_from(window.get_preview_pixels()).expect("the side is positive");
        for change in [
            |controller: &Controller| {
                controller.change(|session| session.choose_model(HyperbolicModel::Band));
            },
            |controller: &Controller| {
                controller.act(Action::Single, |session| session.set_shape_value(0, 1.5));
            },
        ] {
            change(&controller);
            assert_eq!([0, 1].map(|index| width(&window, index)), [0, 0]);
            wait(&window, || width(&window, 0) == side);
        }
    }

    fn point(window: &MainWindow, index: i32) {
        let state = window.global::<TilesState<'_>>();
        state.set_pointed(index);
        state.invoke_view_changed();
    }

    #[test]
    fn pointed_preview_is_shown_larger_and_follows_from_one_to_the_next() {
        let (window, controller) = open("*22222");
        let state = window.global::<TilesState<'_>>();
        state.invoke_choose_number(4);
        wait(&window, || {
            row(&window, 1).is_some_and(|row| row.picture.size().width > 0)
        });
        assert!(!state.get_pointed_shown());
        let small = width(&window, 0);
        let large = u32::try_from(window.get_large_preview_pixels()).expect("it has a size");
        let shown = || state.get_pointed_picture().size().width;
        point(&window, 0);
        assert!(state.get_pointed_shown());
        assert_eq!(shown(), small);
        wait(&window, || shown() == large);
        assert_eq!(width(&window, 0), small);
        let first = state.get_pointed_picture();
        assert_eq!(state.get_pointed_label(), "Larger preview of colouring 4a");
        point(&window, 1);
        assert_eq!(shown(), small);
        assert_eq!(state.get_pointed_label(), "Larger preview of colouring 4b");
        wait(&window, || shown() == large);
        assert_ne!(state.get_pointed_picture(), first);
        point(&window, 0);
        assert_eq!(state.get_pointed_picture(), first);
        for beside in [-1, 1000] {
            point(&window, beside);
            assert!(!state.get_pointed_shown());
        }
        point(&window, 0);
        assert!(state.get_pointed_shown());
        window.global::<PanelState<'_>>().set_open(Panel::None);
        controller.change(|_| {});
        assert!(!state.get_pointed_shown());
    }

    #[test]
    fn missing_small_previews_come_before_the_larger_one() {
        let mut drawn = Drawn {
            side: 72,
            large_side: 360,
            visible: 3..6,
            pointed: Some(4),
            ..Drawn::default()
        };
        let place = |index, side| Place { index, side };
        let order = [place(3, 72), place(4, 72), place(5, 72), place(4, 360)];
        assert_eq!(drawn.missing(), order);
        assert!(order.into_iter().all(|place| drawn.keeps(place)));
        assert!(drawn.keeps(place(5, 360)));
        assert!(!drawn.keeps(place(6, 360)) && !drawn.keeps(place(4, 24)));
        let picture = Err("It failed.".to_owned());
        drawn.pictures.insert(place(4, 72), picture);
        assert_eq!(drawn.missing(), [order[0], order[2], order[3]]);
        assert!(drawn.pointed_picture().is_none());
    }

    #[test]
    fn closed_panel_takes_its_previews_back() {
        let (window, controller) = open("*442");
        window.global::<PanelState<'_>>().set_open(Panel::None);
        let session = controller.session.borrow();
        let show = || controller.tiles_panel.show(&session, &window);
        assert!(matches!(show(), Some(PreviewOrder::Stop)));
        assert!(show().is_none());
    }

    #[test]
    fn numbers_tell_a_stopped_search_from_a_failed_one() {
        let reason = || "The reason.".to_owned();
        for (known, note) in [
            (Known::Stopped(reason()), "too many"),
            (Known::Failed(reason()), "failed"),
        ] {
            let item = number_item(Words::of(None), 4, &known);
            assert_eq!((item.note.as_str(), item.refused), (note, false));
            assert_eq!(item.description, reason().as_str());
        }
    }
}
