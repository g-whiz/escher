use std::collections::VecDeque;
use std::sync::Arc;

use escher_domain::FundamentalDomain;
use escher_group::{Colouring, ColouringsOfIndex, SearchBudget};
use escher_render::{HyperbolicModel, View};
use escher_scene::{ChosenColouring, PolygonTiling, colourings_with, default_colours};
use escher_signature::{Geometry, Signature};
use rayon::ThreadPool;
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::figure::with_figures;
use crate::symmetry::{Symmetry, counted, explained};
use crate::thumbnail::{self, THIN_BORDER};
use crate::tiles::{Arrangement, ColouredTiles, Tiles};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Words {
    pub(crate) choice: &'static str,
    pub(crate) part: &'static str,
}

impl Words {
    pub(crate) fn of(tiling: Option<&PolygonTiling>) -> Self {
        if tiling.is_some() {
            Self {
                choice: "arrangement",
                part: "picture",
            }
        } else {
            Self {
                choice: "colouring",
                part: "colour",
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
    Listed(Arc<ColouringsOfIndex>),
    Stopped(String),
    Failed(String),
}

impl ChoiceSearch {
    pub(crate) fn run(&self, budget: SearchBudget) -> Choices {
        let Words { choice, part } = Words::of(self.tiling.as_deref());
        let counted = counted(self.number, part);
        let found = match &self.tiling {
            Some(tiling) => tiling.arrangements(self.number.into(), budget),
            None => colourings_with(&self.domain, self.number.into(), budget),
        };
        match found {
            Ok(found) if found.is_complete() => Choices::Listed(Arc::new(found)),
            Ok(_) => Choices::Stopped(format!(
                "There are too many {choice}s with {counted} to search."
            )),
            Err(error) => Choices::Failed(format!(
                "Escher cannot search the {choice}s with {counted}: {}.",
                explained(&error)
            )),
        }
    }
}

pub(crate) fn chosen(
    tiling: Option<&Arc<PolygonTiling>>,
    found: &Colouring,
) -> Result<Tiles, String> {
    let tiles = match tiling {
        Some(tiling) => tiling
            .arrangement(found.clone())
            .and_then(Arrangement::chosen)
            .map(|arrangement| Tiles::Polygons {
                tiling: Arc::clone(tiling),
                arrangement,
            }),
        None => default_colours(found.colours()).map(|colours| {
            let chosen = ChosenColouring::from(found.clone());
            Tiles::Basic(Some(Arc::new(ColouredTiles::new(chosen, colours))))
        }),
    };
    tiles.map_err(|error| explained(&error))
}

#[derive(Clone, Debug)]
pub(crate) struct Previewed {
    pub(crate) symmetry: Arc<Symmetry>,
    pub(crate) model: HyperbolicModel,
    pub(crate) tiling: Option<Arc<PolygonTiling>>,
    pub(crate) list: Arc<ColouringsOfIndex>,
}

impl PartialEq for Previewed {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            symmetry,
            model,
            tiling: _,
            list,
        } = self;
        Arc::ptr_eq(list, &other.list) && (symmetry, model) == (&other.symmetry, &other.model)
    }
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
    pub(crate) is_mirrored: bool,
}

impl Previews {
    pub(crate) fn draw(
        &self,
        pool: &ThreadPool,
        place: Place,
        stops: impl Fn() -> bool + Sync,
    ) -> Option<Preview> {
        let found = self.of.list.list().get(place.index);
        let tiles = found
            .ok_or_else(|| "The list has no such place.".to_owned())
            .and_then(|found| chosen(self.of.tiling.as_ref(), found));
        let is_mirrored = tiles.as_ref().is_ok_and(Tiles::has_mirrored_neighbour);
        let pixels = tiles.and_then(|tiles| self.pixels(pool, tiles, place.side, stops));
        Some(Preview {
            set: self.set,
            place,
            picture: pixels.transpose()?,
            is_mirrored,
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
        let figures = match tiles.tiling() {
            Some(_) => {
                let polygons = tiles.polygons();
                let polygons = polygons.ok_or("The arrangement has no polygons.")?;
                Some(with_figures(&polygons, &colours)?)
            }
            None => None,
        };
        let border = if is_flat && colours.len() > 1 && figures.is_none() {
            0.0
        } else {
            THIN_BORDER
        };
        let mut request = thumbnail::plain_request(
            symmetry,
            tiles,
            &colours,
            self.of.model,
            View::HOME,
            side,
            border,
        );
        if let Some(figures) = figures {
            request.paints = figures;
        }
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
            match search.run(budget) {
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
        let reason = "There are too many arrangements with 2 pictures to search.";
        let polygons = polygons.as_ref();
        assert_eq!(run(polygons, 2, one_step), ("stopped", reason.to_owned()));
        let reason = "Escher cannot search the arrangements with 9 pictures: cannot search arrangements to choose from: the arrangements with 9 pictures cannot be searched.";
        let refused = run(polygons, 9, SearchBudget::DEFAULT);
        assert_eq!(refused, ("failed", reason.to_owned()));
    }
}
