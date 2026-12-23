use std::cell::RefCell;
use std::rc::Rc;

use escher_render::{Colour, PicturePlacement};
use escher_scene::default_colours;
use glam::DVec2;
use slint::Model as _;
use slint::{Image, ModelRc, SharedString, VecModel};

use crate::session::{Marked, Session};
use crate::slots::{letter, placement_text};
use crate::ui::{MainWindow, PlacementField, SlotRow};

const SWATCHES: u32 = 12;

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
        let swatches: Vec<_> = default_colours(SWATCHES)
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
        window.set_slot_has_place(slots.has_place(selected));
        window.set_picture_hint(hint(session).into());
        show_outline(session, window);
        let Some(slot) = slots.get(selected) else {
            return;
        };
        window.set_slot_removable(slot.picture.is_some() || slot.problem.is_some());
        window.set_picture_error(slot.problem.as_deref().unwrap_or_default().into());
        let mut last = self.last.borrow_mut();
        if last.colour != Some(slot.colour) {
            last.colour = Some(slot.colour);
            let [red, green, blue] = slot.colour.to_srgb8();
            window.set_colour_text(format!("#{red:02x}{green:02x}{blue:02x}").into());
            window.invoke_show_colour(shown_colour(slot.colour));
        }
        if last.placement != Some(slot.placement) {
            last.placement = Some(slot.placement);
            let text = |field| SharedString::from(placement_text(slot.placement, field));
            window.set_placement_right(text(PlacementField::Right));
            window.set_placement_down(text(PlacementField::Down));
            window.set_placement_angle(text(PlacementField::Angle));
            window.set_placement_scale(text(PlacementField::Scale));
        }
        window.set_entry_refused(session.entry_refused());
        let source = session.source(source_size(window));
        window.set_source_shown(source.is_some());
        let Some((source, picture)) = source.zip(slot.picture.as_ref()) else {
            return;
        };
        window.set_source_outline(commands(&source.outline(slot.placement)).into());
        window.set_source_picture(picture.preview.clone());
        window.set_source_width(length(source.picture.x));
        window.set_source_height(length(source.picture.y));
    }

    fn show_rows(&self, session: &Session) {
        let slots = session.slots();
        let rows: Vec<_> = slots
            .listed()
            .map(|(index, slot)| {
                let picture = slot.picture.as_ref();
                SlotRow {
                    slot: i32::try_from(index).unwrap_or(-1),
                    letter: letter(index).into(),
                    colour: shown_colour(slot.colour),
                    has_picture: picture.is_some(),
                    greyed: picture.is_some() && !slots.has_place(index),
                    picture: picture.map_or_else(Image::default, |picture| picture.preview.clone()),
                    text: match picture {
                        Some(_) if !slots.has_place(index) => "No place in this symmetry".into(),
                        _ if slot.problem.is_some() => "New picture not opened".into(),
                        None => "Plain colour".into(),
                        Some(picture) => SharedString::from(&picture.name),
                    },
                }
            })
            .collect();
        if self.rows.row_count() == rows.len() {
            for (index, row) in rows.into_iter().enumerate() {
                if self.rows.row_data(index).as_ref() != Some(&row) {
                    self.rows.set_row_data(index, row);
                }
            }
        } else {
            self.rows.set_vec(rows);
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

fn hint(session: &Session) -> &'static str {
    let slots = session.slots();
    if !slots.takes_pictures() {
        "This symmetry takes no pictures."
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

fn shown_colour(colour: Colour) -> slint::Color {
    let [red, green, blue] = colour.to_srgb8();
    slint::Color::from_rgb_u8(red, green, blue)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a length in the window needs no more digits than an f32 has"
)]
fn length(value: f64) -> f32 {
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
