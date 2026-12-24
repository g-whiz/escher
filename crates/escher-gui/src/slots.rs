use std::rc::Rc;

use escher_render::{Colour, Image, Paint, PicturePlacement};

use crate::fit::{Fits, fitted};
use crate::ui::PlacementField;

#[derive(Clone, Debug)]
pub(crate) struct Slot {
    pub(crate) colour: Colour,
    pub(crate) picture: Option<Rc<Picture>>,
    pub(crate) placement: PicturePlacement,
}

impl Slot {
    fn plain(colour: Colour) -> Self {
        Self {
            colour,
            picture: None,
            placement: PicturePlacement::default(),
        }
    }
}

impl PartialEq for Slot {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            colour,
            picture,
            placement,
        } = self;
        (colour, placement) == (&other.colour, &other.placement)
            && match (picture, &other.picture) {
                (Some(one), Some(other)) => Rc::ptr_eq(one, other) || one == other,
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Picture {
    pub(crate) name: String,
    pub(crate) image: Image,
    pub(crate) preview: slint::Image,
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            name,
            image,
            preview: _,
        } = self;
        (name, image) == (&other.name, &other.image)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pictures {
    #[default]
    Refused,
    Awaited,
    Shown,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Slots {
    list: Vec<Slot>,
    active: usize,
    carried: usize,
    kept: usize,
    held: Option<usize>,
    pictures: Pictures,
}

impl Slots {
    pub(crate) fn carry_over(&mut self, defaults: &[Colour], pictures: Pictures) {
        self.show(defaults, pictures);
        self.carried = self.active;
        self.kept = self.carried.max(self.held.take().unwrap_or(self.kept));
    }

    pub(crate) fn start_symmetry(&mut self) {
        self.kept = self.carried;
        self.held = Some(0);
    }

    pub(crate) fn hold_back(&mut self, defaults: &[Colour], pictures: Pictures) {
        self.show(defaults, pictures);
        self.carried = self.carried.max(self.active);
        self.kept = self.kept.max(self.active);
        self.held = self.held.map(|held| held.max(self.active));
    }

    fn show(&mut self, defaults: &[Colour], pictures: Pictures) {
        self.pictures = pictures;
        self.active = defaults.len();
        for (index, &colour) in defaults.iter().enumerate().skip(self.kept) {
            match self.list.get_mut(index) {
                Some(slot) if slot.picture.is_some() => {}
                Some(slot) => *slot = Slot::plain(colour),
                None => self.list.push(Slot::plain(colour)),
            }
        }
    }

    pub(crate) fn pictures(&self) -> Pictures {
        self.pictures
    }

    pub(crate) fn active(&self) -> usize {
        self.active
    }

    pub(crate) fn can_open(&self, index: usize) -> bool {
        self.pictures != Pictures::Refused && index < self.active
    }

    pub(crate) fn get(&self, index: usize) -> Option<&Slot> {
        self.list.get(index)
    }

    pub(crate) fn get_mut(&mut self, index: usize) -> Option<&mut Slot> {
        self.list.get_mut(index)
    }

    pub(crate) fn has_place(&self, index: usize) -> bool {
        self.pictures == Pictures::Shown && index < self.active
    }

    pub(crate) fn shown_picture(&self, index: usize) -> Option<&Picture> {
        self.get(index)
            .filter(|_| self.has_place(index))
            .and_then(|slot| slot.picture.as_deref())
    }

    pub(crate) fn has_pictures(&self) -> bool {
        self.list.iter().any(|slot| slot.picture.is_some())
    }

    pub(crate) fn listed(&self) -> impl Iterator<Item = (usize, &Slot)> {
        self.list
            .iter()
            .enumerate()
            .filter(|&(index, _)| self.is_listed(index))
    }

    pub(crate) fn is_listed(&self, index: usize) -> bool {
        index < self.active || self.has_picture(index)
    }

    pub(crate) fn keeps(&self, index: usize) -> bool {
        index < self.kept || self.has_picture(index)
    }

    pub(crate) fn count(&self) -> usize {
        self.list.len()
    }

    fn has_picture(&self, index: usize) -> bool {
        self.get(index).is_some_and(|slot| slot.picture.is_some())
    }

    pub(crate) fn paints(&self, fits: &Fits) -> Vec<Paint> {
        self.list
            .iter()
            .take(self.active)
            .enumerate()
            .map(|(index, slot)| match &slot.picture {
                Some(picture) if self.pictures == Pictures::Shown => Paint::Placed {
                    image: picture.image.clone(),
                    placement: fitted(
                        slot.placement,
                        fits.scale(index, [picture.image.width(), picture.image.height()]),
                    ),
                    backing: Some(slot.colour),
                },
                _ => Paint::Solid(slot.colour),
            })
            .collect()
    }
}

pub(crate) fn placement_text(placement: PicturePlacement, field: PlacementField) -> String {
    let value = match field {
        PlacementField::Right => 100.0 * placement.offset().x,
        PlacementField::Down => 100.0 * placement.offset().y,
        PlacementField::Angle => {
            let turn = placement.angle().to_degrees();
            turn - 360.0 * (turn / 360.0).round()
        }
        PlacementField::Scale => 100.0 * placement.scale(),
    };
    let text = format!("{value:.1}");
    match text.strip_suffix(".0").unwrap_or(&text) {
        "-0" => "0".to_owned(),
        text => text.to_owned(),
    }
}

pub(crate) fn typed_number(text: &str) -> Option<f64> {
    let number = text.trim().replace(',', ".").parse::<f64>().ok();
    number.filter(|number| !number.is_nan())
}

pub(crate) fn letter(index: usize) -> String {
    ('A'..='Z')
        .nth(index)
        .map_or_else(|| (index + 1).to_string(), String::from)
}

#[cfg(test)]
mod tests {
    use escher_render::PicturePlacement;
    use glam::DVec2;

    use super::placement_text;
    use crate::ui::PlacementField;

    #[test]
    fn placement_text_shows_a_turn_within_half_a_turn_and_no_negative_zero() {
        for (degrees, text) in [
            (0.0_f64, "0"),
            (270.0, "-90"),
            (365.0, "5"),
            (-725.5, "-5.5"),
            (-0.01, "0"),
        ] {
            let placement = PicturePlacement::nearest(DVec2::ZERO, degrees.to_radians(), 1.0);
            let placement = placement.expect("the angle is finite");
            assert_eq!(placement_text(placement, PlacementField::Angle), text);
        }
        let placement = PicturePlacement::nearest(DVec2::new(0.333_37, -0.000_1), 0.0, 1.05);
        let placement = placement.expect("the values are numbers");
        for (field, text) in [
            (PlacementField::Right, "33.3"),
            (PlacementField::Down, "0"),
            (PlacementField::Scale, "105"),
        ] {
            assert_eq!(placement_text(placement, field), text);
        }
    }
}
