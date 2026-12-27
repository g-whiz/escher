use std::collections::VecDeque;
use std::sync::Arc;

use escher_domain::FundamentalDomain;
use escher_group::{Colouring, ColouringId, SearchBudget};
use escher_render::{HyperbolicModel, View};
use escher_scene::{
    ChosenColouring, ColouringChoice, PolygonColouring, PolygonTiling, colourings_with,
    default_colours, table_entries,
};
use escher_signature::{Geometry, Signature};
use rayon::ThreadPool;
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::symmetry::{Symmetry, counted, explained};
use crate::thumbnail::{self, THIN_BORDER};
use crate::tiles::{Arrangement, ColouredTiles, Tiles};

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
                choice: "arrangement",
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
    pub(crate) turnings: Vec<Arrangement>,
}

impl Choice {
    pub(crate) fn upright(tiling: &Arc<PolygonTiling>) -> Self {
        Self::polygons(tiling, Arrangement::Upright, vec![Arrangement::Upright])
    }

    fn polygons(
        tiling: &Arc<PolygonTiling>,
        default: Arrangement,
        turnings: Vec<Arrangement>,
    ) -> Self {
        Self {
            tiles: Tiles::Polygons {
                tiling: Arc::clone(tiling),
                arrangement: default,
            },
            turnings,
        }
    }

    fn arranged(tiling: &Arc<PolygonTiling>, colouring: &PolygonColouring) -> Self {
        let default = Arc::new(colouring.default_turning().clone());
        Self::polygons(
            tiling,
            Arrangement::Found(default),
            turnings(colouring).collect(),
        )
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
        self.turnings
            .iter()
            .position(|turning| turning == arrangement)
    }

    pub(crate) fn stored(&self, domain: &FundamentalDomain, table: &[u32]) -> Option<Tiles> {
        match &self.tiles {
            Tiles::Basic(coloured) => {
                let chosen = coloured.as_ref()?.chosen().clone();
                let colouring = chosen.resolve(domain, SearchBudget::DEFAULT).ok()?;
                (table_entries(&colouring) == table).then(|| self.tiles.clone())
            }
            Tiles::Polygons { tiling, .. } => {
                let mut turnings = self.turnings.iter();
                let turning = turnings.find(|turning| match turning {
                    Arrangement::Found(found) => table_entries(found.colouring()) == table,
                    Arrangement::Upright | Arrangement::Plain { .. } => false,
                });
                Some(Tiles::Polygons {
                    tiling: Arc::clone(tiling),
                    arrangement: turning?.clone(),
                })
            }
        }
    }

    pub(crate) fn id(&self) -> Option<ColouringId> {
        match &self.tiles {
            Tiles::Basic(coloured) => match coloured.as_ref()?.chosen().choice() {
                ColouringChoice::Id(id) => Some(id),
                _ => None,
            },
            Tiles::Polygons { arrangement, .. } => match arrangement {
                Arrangement::Found(arrangement) => Some(arrangement.id()),
                Arrangement::Upright | Arrangement::Plain { .. } => None,
            },
        }
    }
}

fn turnings(colouring: &PolygonColouring) -> impl Iterator<Item = Arrangement> {
    let turnings = colouring.turnings().iter().cloned();
    turnings.map(|turning| Arrangement::Found(Arc::new(turning)))
}

impl ChoiceSearch {
    pub(crate) fn run(&self, budget: SearchBudget) -> Choices {
        let Words { choice, part, .. } = Words::of(self.tiling.as_deref());
        let counted = counted(self.number, part);
        match self.choices(budget) {
            Ok(Some(choices)) => Choices::Listed(choices.into()),
            Ok(None) => Choices::Stopped(format!(
                "There are too many {choice}s with {counted} to search."
            )),
            Err(reason) => Choices::Failed(format!(
                "Escher cannot search the {choice}s with {counted}: {reason}."
            )),
        }
    }

    fn choices(&self, budget: SearchBudget) -> Result<Option<Vec<Choice>>, String> {
        let number = self.number.into();
        let Some(tiling) = &self.tiling else {
            let found = colourings_with(&self.domain, number, budget);
            let found = found.map_err(|error| explained(&error))?;
            let choices = found.list().iter().map(Choice::coloured);
            let choices = choices.collect::<Result<_, _>>()?;
            return Ok(found.is_complete().then_some(choices));
        };
        let found = tiling.colourings(number, budget);
        let found = found.map_err(|error| explained(&error))?;
        let colourings = found.list().iter();
        let choices = if number == tiling.upright_pictures().count() {
            let mut upright = Choice::upright(tiling);
            upright.turnings.extend(colourings.flat_map(turnings));
            vec![upright]
        } else {
            colourings
                .map(|colouring| Choice::arranged(tiling, colouring))
                .collect()
        };
        Ok(found.is_complete().then_some(choices))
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
