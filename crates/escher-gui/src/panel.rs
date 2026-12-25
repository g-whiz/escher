use std::cell::RefCell;
use std::rc::Rc;

use escher_render::{Colour, PicturePlacement};
use escher_scene::{MOST_DEFAULT_COLOURS, colour_text, default_colours};
use glam::DVec2;
use slint::Model as _;
use slint::{Image, ModelRc, SharedString, VecModel};

use crate::files::shortened;
use crate::session::{Marked, Session};
use crate::slots::{Pictures, letter, placement_text};
use crate::tiles::{Arrangement, Tiles};
use crate::ui::{FieldText, MainWindow, PlacementField, SlotRow};

pub(crate) struct Panel {
    rows: Rc<VecModel<SlotRow>>,
    last: RefCell<Last>,
}

#[derive(Debug, Default)]
struct Last {
    colour: Option<Colour>,
    placement: Option<PicturePlacement>,
}

impl Panel {
    pub(crate) fn new(window: &MainWindow) -> Self {
        let rows = Rc::new(VecModel::default());
        window.set_slots(ModelRc::from(Rc::clone(&rows)));
        let swatches: Vec<_> = default_colours(MOST_DEFAULT_COLOURS.into())
            .unwrap_or_default()
            .into_iter()
            .map(shown_colour)
            .collect();
        window.set_swatches(ModelRc::new(VecModel::from(swatches)));
        Self {
            rows,
            last: RefCell::default(),
        }
    }

    pub(crate) fn forget_colour(&self) {
        self.last.borrow_mut().colour = None;
    }

    pub(crate) fn forget(&self) {
        self.forget_colour();
        self.forget_placement();
    }

    pub(crate) fn forget_placement(&self) {
        self.last.borrow_mut().placement = None;
    }

    pub(crate) fn show(&self, session: &Session, window: &MainWindow) {
        self.show_rows(session);
        let slots = session.slots();
        let selected = session.selected();
        window.set_selected_slot(i32::try_from(selected).unwrap_or(-1));
        window.set_selected_letter(letter(selected).into());
        window.set_slot_active(selected < slots.active());
        window.set_slot_can_open(slots.can_open(selected));
        window.set_picture_hint(hint(session).into());
        show_outline(session, window);
        let Some(slot) = slots.get(selected) else {
            return;
        };
        let problem = session.problem(selected);
        window.set_slot_removable(slot.picture.is_some() || problem.is_some());
        window.set_picture_error(problem.unwrap_or_default().into());
        let mut last = self.last.borrow_mut();
        if last.colour != Some(slot.colour) {
            last.colour = Some(slot.colour);
            window.set_colour_text(shown_text(colour_text(slot.colour)));
            window.set_slot_colour(shown_colour(slot.colour));
        }
        if last.placement != Some(slot.placement) {
            last.placement = Some(slot.placement);
            let text = |field| shown_text(placement_text(slot.placement, field));
            window.set_placement_right(text(PlacementField::Right));
            window.set_placement_down(text(PlacementField::Down));
            window.set_placement_angle(text(PlacementField::Angle));
            window.set_placement_scale(text(PlacementField::Scale));
        }
        window.set_entry_refused(session.entry_refused());
        let source = session.source(source_size(window));
        window.set_source_shown(source.is_some());
        let Some((source, picture)) = source.zip(slot.picture.as_deref()) else {
            return;
        };
        window.set_source_outline(commands(&source.outline(slot.placement)).into());
        window.set_source_picture(picture.preview.clone());
        window.set_source_width(to_f32(source.picture.x));
        window.set_source_height(to_f32(source.picture.y));
    }

    fn show_rows(&self, session: &Session) {
        let slots = session.slots();
        let placeless = placeless(session);
        let rows: Vec<_> = slots
            .listed()
            .map(|(index, slot)| {
                let picture = slot.picture.as_deref();
                SlotRow {
                    slot: i32::try_from(index).unwrap_or(-1),
                    letter: letter(index).into(),
                    colour: shown_colour(slot.colour),
                    has_picture: picture.is_some(),
                    greyed: picture.is_some() && !slots.has_place(index),
                    picture: picture.map_or_else(Image::default, |picture| picture.preview.clone()),
                    kind: session.tiles().kind_name(index).unwrap_or_default().into(),
                    text: match picture {
                        Some(_) if !slots.has_place(index) => placeless.into(),
                        _ if session.problem(index).is_some() => "New picture not opened".into(),
                        None => "Plain colour".into(),
                        Some(picture) => shortened(&picture.name).into(),
                    },
                }
            })
            .collect();
        update_rows(&self.rows, rows);
    }
}

pub(crate) fn update_rows<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (index, row) in rows.into_iter().enumerate() {
        if model.row_data(index).as_ref() != Some(&row) {
            model.set_row_data(index, row);
        }
    }
}

pub(crate) fn source_size(window: &MainWindow) -> DVec2 {
    DVec2::new(
        f64::from(window.get_source_panel_width()),
        f64::from(window.get_source_panel_height()),
    )
}

fn commands(outline: &[DVec2]) -> String {
    let points: Vec<_> = outline
        .iter()
        .map(|point| format!("{:.2} {:.2}", point.x, point.y))
        .collect();
    format!("M{}Z", points.join("L"))
}

fn show_outline(session: &Session, window: &MainWindow) {
    let marked = session.marked();
    window.set_outline_shown(marked.is_some());
    if let Some(Marked { image, corner }) = marked {
        window.set_outline(image.clone());
        let [x, y] = corner.map(|side| i32::try_from(side).unwrap_or(0));
        window.set_outline_x(x);
        window.set_outline_y(y);
    }
}

fn placeless(session: &Session) -> &'static str {
    match session.tiles() {
        Tiles::Basic(_) if has_lost_pictures(session) => "No place on this shape",
        Tiles::Basic(_) => "No place in this symmetry",
        Tiles::Polygons { .. } if session.slots().pictures() == Pictures::Awaited => {
            "Finding its place"
        }
        Tiles::Polygons {
            arrangement: Arrangement::Plain(_),
            ..
        } => "No place on plain colours",
        Tiles::Polygons { .. } => "No place on these polygons",
    }
}

fn has_lost_pictures(session: &Session) -> bool {
    session
        .symmetry()
        .is_some_and(|symmetry| symmetry.has_lost_pictures)
}

pub(crate) fn refusal(session: &Session) -> Option<&'static str> {
    (session.slots().pictures() == Pictures::Refused).then(|| match session.tiles() {
        Tiles::Basic(_) if has_lost_pictures(session) => {
            "Escher cannot place pictures on this shape. Change the shape or the symmetry to see them again."
        }
        Tiles::Basic(_) => "This symmetry takes no pictures.",
        Tiles::Polygons { .. }
            if session.no_pictures().is_none() || session.offers_arrangements() =>
        {
            "Plain colours are chosen. To use pictures, choose them with the button Tiles."
        }
        Tiles::Polygons { .. } => {
            "These polygons take no pictures. Choose others with the button Tiles."
        }
    })
}

fn hint(session: &Session) -> &'static str {
    let slots = session.slots();
    if let Some(refusal) = refusal(session) {
        refusal
    } else if !slots.has_pictures() {
        "Click a tile to choose it, then open a picture."
    } else if slots.shown_picture(session.selected()).is_none() {
        ""
    } else if session.is_editing() {
        "Drag the outlined tile to move its picture."
    } else {
        "Click a tile, then drag it to move its picture."
    }
}

pub(crate) fn shown_text(text: impl Into<SharedString>) -> FieldText {
    let text = text.into();
    FieldText {
        applied: text.clone(),
        text,
    }
}

pub(crate) fn picked_colour(colour: slint::Color) -> Colour {
    Colour::from_srgb8(colour.red(), colour.green(), colour.blue())
}

pub(crate) fn shown_colour(colour: Colour) -> slint::Color {
    let [red, green, blue] = colour.to_srgb8();
    slint::Color::from_rgb_u8(red, green, blue)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a number that the window shows needs no more digits than an f32 has"
)]
pub(crate) fn to_f32(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::commands;

    #[test]
    fn commands_draw_a_closed_line_through_the_corners() {
        let outline = [(1.0, 2.5), (-30.0, 4.004), (5.25, 1.0e5)].map(DVec2::from);
        assert_eq!(commands(&outline), "M1.00 2.50L-30.00 4.00L5.25 100000.00Z");
    }
}
