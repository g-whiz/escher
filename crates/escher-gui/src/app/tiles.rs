use core::cell::{Cell, RefCell};
use core::ops::Range;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use escher_scene::{MOST_DEFAULT_COLOURS, PolygonTiling};
use slint::{ComponentHandle as _, Image, ModelRc, SharedString, VecModel};

use super::{Controller, index};
use crate::colourings::{Preview, PreviewOrder, Previewed, Previews};
use crate::panel::update_rows;
use crate::session::{Action, Known, Session};
use crate::symmetry::counted;
use crate::tiles::{ColouredTiles, name};
use crate::ui::{MainWindow, NumberItem, PreviewItem, TilesState};

pub(super) struct TilesPanel {
    names: Rc<VecModel<SharedString>>,
    numbers: Rc<VecModel<NumberItem>>,
    previews: Rc<VecModel<PreviewItem>>,
    drawn: RefCell<Drawn>,
    set: Cell<u64>,
}

#[derive(Debug, Default)]
struct Drawn {
    of: Option<Previewed>,
    side: u32,
    visible: Range<usize>,
    pictures: BTreeMap<usize, Result<Image, String>>,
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
            handler.act(Action::Single, |session| session.choose_colouring(index));
        }
    });
    let handler = Rc::clone(controller);
    state.on_choose_plain(move |is_plain| {
        handler.act(Action::Single, |session| {
            session.choose_plain_polygons(is_plain);
        });
    });
    let handler = Rc::clone(controller);
    state.on_view_changed(move || handler.change(|_| {}));
}

impl TilesPanel {
    pub(super) fn new(window: &MainWindow) -> Self {
        let names = Rc::new(VecModel::default());
        let numbers = Rc::new(VecModel::default());
        let previews = Rc::new(VecModel::default());
        let state = window.global::<TilesState<'_>>();
        state.set_names(ModelRc::from(Rc::clone(&names)));
        state.set_numbers(ModelRc::from(Rc::clone(&numbers)));
        state.set_previews(ModelRc::from(Rc::clone(&previews)));
        Self {
            names,
            numbers,
            previews,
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
            .and_then(|tiling| symmetry.tilings.iter().position(|other| other == tiling))
            .map_or(0, |place| place + 1);
        state.set_chosen(index(Some(chosen)));
        state.set_mixed(polygons.is_some_and(PolygonTiling::has_several_kinds));
        state.set_plain(session.shows_plain_polygons());
        state.set_no_pictures(session.no_pictures().unwrap_or_default().into());
        if !window.get_tiles_shown() {
            return self.show_previews(None, window);
        }
        let numbers =
            (1..=MOST_DEFAULT_COLOURS).map(|number| number_item(number, &session.known(number)));
        update_rows(&self.numbers, numbers.collect());
        let selected = session.selected_number();
        state.set_number(selected.into());
        state.set_note(note(selected, session.known(selected)).into());
        let present = session.present_colouring();
        let present = present.filter(|tiles| tiles.number() == selected.into());
        state.set_chosen_preview(index(present.and_then(ColouredTiles::place)));
        self.show_previews(session.previewed(), window)
    }

    fn show_previews(&self, of: Option<Previewed>, window: &MainWindow) -> Option<PreviewOrder> {
        let state = window.global::<TilesState<'_>>();
        let side = u32::try_from(window.get_preview_pixels()).ok();
        let side = side.filter(|&side| side > 0)?;
        let mut drawn = self.drawn.borrow_mut();
        let is_new = drawn.of != of || drawn.side != side;
        if is_new {
            let list = |of: &Option<Previewed>| of.as_ref().map(|of| Arc::as_ptr(&of.list));
            if list(&drawn.of) != list(&of) {
                state.set_preview_count(index(of.as_ref().map(|of| of.list.list().len())).max(0));
                state.set_scroll(0.0);
            }
            *drawn = Drawn {
                of,
                side,
                ..Drawn::default()
            };
            self.set.set(self.set.get() + 1);
        }
        let count = drawn.of.as_ref().map_or(0, |of| of.list.list().len());
        let [first, rows, columns] = [
            state.get_first_row(),
            state.get_row_count(),
            state.get_columns(),
        ]
        .map(|number| usize::try_from(number).unwrap_or(0));
        let first = (first * columns).min(count);
        let visible = first..(first + rows * columns).min(count);
        if !is_new && drawn.visible == visible {
            return None;
        }
        drawn.pictures.retain(|index, _| visible.contains(index));
        drawn.visible = visible;
        self.show_visible(&drawn);
        let Some(of) = drawn.of.clone() else {
            return Some(PreviewOrder::Stop);
        };
        let is_missing = |index: &usize| !drawn.pictures.contains_key(index);
        Some(PreviewOrder::Draw(Previews {
            set: self.set.get(),
            of,
            side,
            left: drawn.visible.clone().filter(is_missing).collect(),
        }))
    }

    pub(super) fn receive(&self, preview: Preview) {
        let Preview {
            set,
            index,
            picture,
        } = preview;
        let mut drawn = self.drawn.borrow_mut();
        if set == self.set.get() && drawn.visible.contains(&index) {
            drawn.pictures.insert(index, picture.map(Image::from_rgb8));
            self.show_visible(&drawn);
        }
    }

    fn show_visible(&self, drawn: &Drawn) {
        let list = drawn.of.iter().flat_map(|of| of.list.list().iter());
        let visible = list.enumerate().skip(drawn.visible.start);
        let items = visible.take(drawn.visible.len()).map(|(place, colouring)| {
            let (picture, problem) = match drawn.pictures.get(&place) {
                Some(Ok(picture)) => (picture.clone(), SharedString::new()),
                Some(Err(problem)) => (Image::default(), problem.into()),
                None => Default::default(),
            };
            PreviewItem {
                index: index(Some(place)),
                name: colouring.id().to_string().into(),
                picture,
                problem,
            }
        });
        update_rows(&self.previews, items.collect());
    }
}

fn number_item(number: u8, known: &Known) -> NumberItem {
    let (note, description) = match known {
        Known::Nothing => (String::new(), String::new()),
        Known::Searching => ("Searching".to_owned(), "Searching".to_owned()),
        Known::Stopped(reason) => ("too many".to_owned(), reason.clone()),
        Known::Failed(reason) => ("failed".to_owned(), reason.clone()),
        Known::Listed(0) => (String::new(), "No colourings".to_owned()),
        Known::Listed(count) => (count.to_string(), counted(*count, "colouring")),
    };
    NumberItem {
        number: number.into(),
        note: note.into(),
        description: description.into(),
        refused: *known == Known::Listed(0),
    }
}

fn note(number: u8, known: Known) -> String {
    let colours = counted(number, "colour");
    match known {
        Known::Nothing => String::new(),
        Known::Searching => format!("Searching the colourings with {colours}"),
        Known::Stopped(reason) | Known::Failed(reason) => reason,
        Known::Listed(0) => format!("No colourings with {colours}"),
        Known::Listed(count) => format!("{} with {colours}", counted(count, "colouring")),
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

    use super::number_item;
    use crate::app::{Controller, assemble};
    use crate::colourings::{Preview, PreviewOrder};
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
        let (window, controller) = assemble().expect("the window opens");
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
        let send = |set, index, picture| {
            panel.receive(Preview {
                set,
                index,
                picture,
            });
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
            let item = number_item(4, &known);
            assert_eq!((item.note.as_str(), item.refused), (note, false));
            assert_eq!(item.description, reason().as_str());
        }
    }
}
