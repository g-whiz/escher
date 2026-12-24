use std::collections::VecDeque;
use std::sync::Arc;

use escher_domain::FundamentalDomain;
use escher_group::{ColouringsOfIndex, SearchBudget};
use escher_render::{HyperbolicModel, View};
use escher_scene::{ChosenColouring, colourings_with, default_colours};
use escher_signature::{Geometry, Signature};
use rayon::ThreadPool;
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::symmetry::{Symmetry, counted, explained};
use crate::thumbnail::{self, THIN_BORDER};
use crate::tiles::{ColouredTiles, Tiles};

#[derive(Clone, Debug)]
pub(crate) struct ColouringSearch {
    pub(crate) signature: Signature,
    pub(crate) domain: Arc<FundamentalDomain>,
    pub(crate) colours: u8,
}

#[derive(Clone, Debug)]
pub(crate) enum Colourings {
    Listed(Arc<ColouringsOfIndex>),
    Stopped(String),
    Failed(String),
}

impl ColouringSearch {
    pub(crate) fn run(&self, budget: SearchBudget) -> Colourings {
        let counted = counted(self.colours, "colour");
        match colourings_with(&self.domain, self.colours.into(), budget) {
            Ok(found) if found.is_complete() => Colourings::Listed(Arc::new(found)),
            Ok(_) => Colourings::Stopped(format!(
                "There are too many colourings with {counted} to search."
            )),
            Err(error) => Colourings::Failed(format!(
                "Escher cannot search the colourings with {counted}: {}.",
                explained(&error)
            )),
        }
    }
}

pub(crate) fn coloured(list: &ColouringsOfIndex, index: usize) -> Option<ColouredTiles> {
    let chosen = ChosenColouring::from(list.list().get(index)?.clone());
    let colours = default_colours(list.colours()).ok()?;
    Some(ColouredTiles::new(chosen, colours))
}

#[derive(Clone, Debug)]
pub(crate) struct Previewed {
    pub(crate) symmetry: Arc<Symmetry>,
    pub(crate) model: HyperbolicModel,
    pub(crate) list: Arc<ColouringsOfIndex>,
}

impl PartialEq for Previewed {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            symmetry,
            model,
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
    pub(crate) side: u32,
    pub(crate) left: VecDeque<usize>,
}

#[derive(Debug)]
pub(crate) struct Preview {
    pub(crate) set: u64,
    pub(crate) index: usize,
    pub(crate) picture: Result<SharedPixelBuffer<Rgb8Pixel>, String>,
}

impl Previews {
    pub(crate) fn draw(
        &self,
        pool: &ThreadPool,
        index: usize,
        stops: impl Fn() -> bool + Sync,
    ) -> Option<Preview> {
        let picture = self.pixels(pool, index, stops).transpose()?;
        Some(Preview {
            set: self.set,
            index,
            picture,
        })
    }

    fn pixels(
        &self,
        pool: &ThreadPool,
        index: usize,
        stops: impl Fn() -> bool + Sync,
    ) -> Result<Option<SharedPixelBuffer<Rgb8Pixel>>, String> {
        let Previewed {
            symmetry,
            model,
            list,
        } = &self.of;
        let tiles = coloured(list, index).ok_or("This colouring has no default colours.")?;
        let colours = tiles.colours.clone();
        let tiles = Tiles::Basic(Some(Arc::new(tiles)));
        let symmetry = Arc::clone(symmetry);
        let is_flat = symmetry.domain.geometry() == Geometry::Euclidean;
        let border = if is_flat && colours.len() > 1 {
            0.0
        } else {
            THIN_BORDER
        };
        let request = thumbnail::plain_request(
            symmetry,
            tiles,
            &colours,
            *model,
            View::HOME,
            self.side,
            border,
        );
        thumbnail::pixels(pool, &request, stops)
    }
}

#[cfg(test)]
mod tests {
    use escher_group::SearchBudget;

    use super::{ColouringSearch, Colourings};
    use crate::symmetry::Symmetry;

    #[test]
    fn search_tells_a_stop_from_a_failure() {
        let symmetry = Symmetry::build("*442".parse().expect("the signature is valid"));
        let symmetry = symmetry.expect("the signature is supported");
        let run = |colours, budget| {
            let search = ColouringSearch {
                signature: symmetry.signature.clone(),
                domain: symmetry.domain.clone(),
                colours,
            };
            match search.run(budget) {
                Colourings::Listed(_) => panic!("the search ends"),
                Colourings::Stopped(reason) => ("stopped", reason),
                Colourings::Failed(reason) => ("failed", reason),
            }
        };
        let one_step = SearchBudget::new(1).expect("one step is allowed");
        let reason = "There are too many colourings with 4 colours to search.";
        assert_eq!(run(4, one_step), ("stopped", reason.to_owned()));
        let reason = "Escher cannot search the colourings with 0 colours: cannot list colourings: cannot search subgroups: the index limit 0 is not between 1 and 64.";
        let refused = run(0, SearchBudget::DEFAULT);
        assert_eq!(refused, ("failed", reason.to_owned()));
    }
}
