use std::collections::VecDeque;
use std::sync::Arc;

use escher_domain::FundamentalDomain;
use escher_group::{Colouring, ColouringsOfIndex, SearchBudget};
use escher_render::{HyperbolicModel, View};
use escher_scene::{
    ChosenColouring, ErrorKind, PolygonArrangement, PolygonColouring, PolygonTiling,
    colourings_with, default_colours,
};
use escher_signature::{Geometry, Signature};
use rayon::ThreadPool;
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::symmetry::{Symmetry, counted, explained};
use crate::thumbnail::{self, THIN_BORDER};
use crate::tiles::{Arrangement, ColouredTiles, FoundArrangement, Tiles};

const WIDE_ZOOM: f64 = 0.5;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Words {
    pub(crate) choice: &'static str,
    pub(crate) part: &'static str,
    pub(crate) condition: &'static str,
}

impl Words {
    pub(crate) fn of(tiling: Option<&PolygonTiling>) -> Self {
        if tiling.is_some() {
            Self {
                choice: "colouring",
                part: "picture",
                condition: " in which equal pictures never touch",
            }
        } else {
            Self {
                choice: "colouring",
                part: "colour",
                condition: "",
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ChoiceSearch {
    pub(crate) signature: Signature,
    pub(crate) domain: Arc<FundamentalDomain>,
    pub(crate) tiling: Option<Arc<PolygonTiling>>,
    pub(crate) number: u8,
}

#[derive(Clone, Debug)]
pub(crate) enum Choices {
    Listed(Arc<[Choice]>),
    Stopped(String),
    Failed(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Choice {
    pub(crate) tiles: Tiles,
    pub(crate) turnings: Vec<Arc<PolygonArrangement>>,
}

impl Choice {
    pub(crate) fn one_for_each_kind(tiling: &Arc<PolygonTiling>, number: u8) -> Option<Self> {
        let is_number = u32::from(number) == tiling.upright_pictures().count();
        is_number.then(|| Self::polygons(tiling, Arrangement::Upright, Vec::new()))
    }

    fn polygons(
        tiling: &Arc<PolygonTiling>,
        arrangement: Arrangement,
        turnings: Vec<Arc<PolygonArrangement>>,
    ) -> Self {
        Self {
            tiles: Tiles::Polygons {
                tiling: Arc::clone(tiling),
                arrangement,
            },
            turnings,
        }
    }

    fn several(tiling: &Arc<PolygonTiling>, colouring: &PolygonColouring) -> Self {
        let turnings: Vec<_> = turnings(colouring).collect();
        let upright = FoundArrangement::Upright(Arc::clone(&turnings[0]));
        Self::polygons(tiling, Arrangement::Found(upright), turnings)
    }

    pub(crate) fn coloured(found: &Colouring) -> Result<Self, String> {
        let colours = default_colours(found.colours()).map_err(|error| explained(&error))?;
        let chosen = ChosenColouring::from(found.clone());
        Ok(Self {
            tiles: Tiles::Basic(Some(Arc::new(ColouredTiles::new(chosen, colours)))),
            turnings: Vec::new(),
        })
    }

    pub(crate) fn turning(&self, present: &Tiles) -> Option<usize> {
        let Tiles::Polygons { arrangement, .. } = present else {
            return None;
        };
        let found = match arrangement {
            Arrangement::Upright => return (self.tiles == *present).then_some(0),
            Arrangement::Plain { .. } => return None,
            Arrangement::Found(found) => found,
        };
        let id = found.arrangement().id();
        let place = self
            .turnings
            .iter()
            .position(|turning| turning.id() == id)?;
        Some(match found {
            FoundArrangement::Upright(_) => 0,
            FoundArrangement::Arranged(_) => place + 1,
        })
    }

    pub(crate) fn turned(&self, turning: usize) -> Option<Tiles> {
        let mut tiles = self.tiles.clone();
        if let (Tiles::Polygons { arrangement, .. }, Some(place)) =
            (&mut tiles, turning.checked_sub(1))
        {
            let turning = Arc::clone(self.turnings.get(place)?);
            *arrangement = Arrangement::Found(FoundArrangement::Arranged(turning));
        }
        Some(tiles)
    }

    pub(crate) fn is_one_for_each_kind(&self) -> bool {
        matches!(
            self.tiles,
            Tiles::Polygons {
                arrangement: Arrangement::Upright,
                ..
            }
        )
    }
}

fn turnings(colouring: &PolygonColouring) -> impl Iterator<Item = Arc<PolygonArrangement>> {
    colouring.turnings().iter().cloned().map(Arc::new)
}

impl ChoiceSearch {
    pub(crate) fn run(&self, budget: SearchBudget) -> (Choices, Option<ColouringsOfIndex>) {
        let Words { choice, part, .. } = Words::of(self.tiling.as_deref());
        let counted = counted(self.number, part);
        let failed = |reason| {
            Choices::Failed(format!(
                "Escher cannot search the {choice}s with {counted}: {reason}."
            ))
        };
        let number = self.number.into();
        let found = match &self.tiling {
            Some(tiling) => tiling.arrangements(number, budget),
            None => colourings_with(&self.domain, number, budget),
        };
        let found = match (found, self.one_for_each_kind()) {
            (Ok(found), _) => found,
            (Err(error), Some(only))
                if matches!(error.kind(), ErrorKind::InvalidPictureCount { .. }) =>
            {
                return (Choices::Listed([only].into()), None);
            }
            (Err(error), _) => return (failed(explained(&error)), None),
        };
        if !found.is_complete() {
            let reason = format!("There are too many {choice}s with {counted} to search.");
            return (Choices::Stopped(reason), None);
        }
        match self.choices(&found) {
            Ok(choices) => (Choices::Listed(choices.into()), Some(found)),
            Err(reason) => (failed(reason), None),
        }
    }

    fn one_for_each_kind(&self) -> Option<Choice> {
        Choice::one_for_each_kind(self.tiling.as_ref()?, self.number)
    }

    fn choices(&self, found: &ColouringsOfIndex) -> Result<Vec<Choice>, String> {
        let Some(tiling) = &self.tiling else {
            return found.list().iter().map(Choice::coloured).collect();
        };
        let found = tiling
            .colourings_among(found)
            .map_err(|error| explained(&error))?;
        let colourings = found.list().iter();
        Ok(if let Some(mut only) = self.one_for_each_kind() {
            only.turnings.extend(colourings.flat_map(turnings));
            vec![only]
        } else {
            colourings
                .map(|colouring| Choice::several(tiling, colouring))
                .collect()
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Previewed {
    pub(crate) symmetry: Arc<Symmetry>,
    pub(crate) model: HyperbolicModel,
    pub(crate) list: Arc<[Choice]>,
}

impl PartialEq for Previewed {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            symmetry,
            model,
            list,
        } = self;
        (symmetry, model) == (&other.symmetry, &other.model) && shows_alike(list, &other.list)
    }
}

pub(crate) fn shows_alike(one: &Arc<[Choice]>, other: &Arc<[Choice]>) -> bool {
    Arc::ptr_eq(one, other)
        || (one.len() == other.len()
            && one
                .iter()
                .zip(other.iter())
                .all(|(one, other)| one.tiles == other.tiles))
}

#[derive(Debug)]
pub(crate) enum PreviewOrder {
    Draw(Previews),
    Stop,
}

#[derive(Debug)]
pub(crate) struct Previews {
    pub(crate) set: u64,
    pub(crate) of: Previewed,
    pub(crate) left: VecDeque<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    pub(crate) index: usize,
    pub(crate) side: u32,
}

#[derive(Debug)]
pub(crate) struct Preview {
    pub(crate) set: u64,
    pub(crate) place: Place,
    pub(crate) picture: Result<SharedPixelBuffer<Rgb8Pixel>, String>,
}

impl Previews {
    pub(crate) fn draw(
        &self,
        pool: &ThreadPool,
        place: Place,
        stops: impl Fn() -> bool + Sync,
    ) -> Option<Preview> {
        let choice = self.of.list.get(place.index);
        let pixels = choice
            .ok_or_else(|| "The list has no such place.".to_owned())
            .and_then(|choice| self.pixels(pool, choice.tiles.clone(), place.side, stops));
        Some(Preview {
            set: self.set,
            place,
            picture: pixels.transpose()?,
        })
    }

    fn pixels(
        &self,
        pool: &ThreadPool,
        tiles: Tiles,
        side: u32,
        stops: impl Fn() -> bool + Sync,
    ) -> Result<Option<SharedPixelBuffer<Rgb8Pixel>>, String> {
        let symmetry = Arc::clone(&self.of.symmetry);
        let colours = tiles.default_colours(&symmetry);
        let is_flat = symmetry.domain.geometry() == Geometry::Euclidean;
        let view = if is_flat && tiles.tiling().is_some() {
            View::new(View::HOME.centre(), 0.0, WIDE_ZOOM).map_err(|error| explained(&error))?
        } else {
            View::HOME
        };
        let border = if is_flat && colours.len() > 1 {
            0.0
        } else {
            THIN_BORDER
        };
        let request =
            thumbnail::plain_request(symmetry, tiles, &colours, self.of.model, view, side, border);
        thumbnail::pixels(pool, &request, stops)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_scene::PolygonTiling;

    use super::{ChoiceSearch, Choices};
    use crate::symmetry::Symmetry;

    #[test]
    fn search_tells_a_stop_from_a_failure() {
        let symmetry = Symmetry::build("*442".parse().expect("the signature is valid"));
        let symmetry = symmetry.expect("the signature is supported");
        let polygons = symmetry.tilings.first().cloned().map(Arc::new);
        let run = |tiling: Option<&Arc<PolygonTiling>>, number, budget| {
            let search = ChoiceSearch {
                signature: symmetry.signature.clone(),
                domain: symmetry.domain.clone(),
                tiling: tiling.cloned(),
                number,
            };
            match search.run(budget).0 {
                Choices::Listed(_) => panic!("the search ends"),
                Choices::Stopped(reason) => ("stopped", reason),
                Choices::Failed(reason) => ("failed", reason),
            }
        };
        let one_step = SearchBudget::new(1).expect("one step is allowed");
        let reason = "There are too many colourings with 4 colours to search.";
        assert_eq!(run(None, 4, one_step), ("stopped", reason.to_owned()));
        let reason = "Escher cannot search the colourings with 0 colours: cannot list colourings: cannot search subgroups: the index limit 0 is not between 1 and 64.";
        let refused = run(None, 0, SearchBudget::DEFAULT);
        assert_eq!(refused, ("failed", reason.to_owned()));
        let reason = "There are too many colourings with 2 pictures to search.";
        let polygons = polygons.as_ref();
        assert_eq!(run(polygons, 2, one_step), ("stopped", reason.to_owned()));
        let reason = "Escher cannot search the colourings with 9 pictures: cannot search arrangements to choose from: the arrangements with 9 pictures cannot be searched.";
        let refused = run(polygons, 9, SearchBudget::DEFAULT);
        assert_eq!(refused, ("failed", reason.to_owned()));
    }
}
