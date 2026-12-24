use std::sync::Arc;

use escher_domain::FundamentalDomain;
use escher_group::SearchBudget;
use escher_render::{Colour, Fill, Paint, Wythoff};
use escher_scene::{
    ChosenColouring, ColouringChoice, DefaultArrangement, ErrorKind, RegularTiling,
    default_colours, wythoff_fill,
};

use crate::symmetry::{Symmetry, counted, explained};

#[derive(Clone, Debug)]
pub(crate) enum Tiles {
    Basic(Option<Arc<ColouredTiles>>),
    Polygons {
        tiling: Arc<RegularTiling>,
        arrangement: Arrangement,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct ColouredTiles {
    chosen: ChosenColouring,
    pub(crate) colours: Vec<Colour>,
}

impl ColouredTiles {
    pub(crate) fn new(chosen: ChosenColouring, colours: Vec<Colour>) -> Self {
        Self { chosen, colours }
    }

    pub(crate) fn chosen(&self) -> &ChosenColouring {
        &self.chosen
    }

    fn key(&self) -> (u32, u32) {
        match self.chosen.choice() {
            ColouringChoice::Id(id) => (id.colours(), id.ordinal()),
            choice => (choice.colours(), 1),
        }
    }

    pub(crate) fn number(&self) -> u32 {
        self.key().0
    }

    pub(crate) fn place(&self) -> Option<usize> {
        usize::try_from(self.key().1).ok()?.checked_sub(1)
    }

    pub(crate) fn fill(
        &self,
        domain: &FundamentalDomain,
        paints: Vec<Paint>,
    ) -> Result<Fill, String> {
        self.chosen
            .clone()
            .fill(domain, paints, SearchBudget::DEFAULT)
            .map_err(|error| explained(&error))
    }
}

impl PartialEq for ColouredTiles {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Arrangement {
    Awaited,
    Missing(String),
    Found {
        arrangement: Arc<DefaultArrangement>,
        colours: Vec<Colour>,
    },
}

impl Arrangement {
    pub(crate) fn search(tiling: &RegularTiling, budget: SearchBudget) -> Self {
        let found = tiling.default_arrangement(budget).and_then(|arrangement| {
            Ok((
                default_colours(arrangement.pictures().count())?,
                arrangement,
            ))
        });
        match found {
            Ok((colours, arrangement)) => Self::Found {
                arrangement: Arc::new(arrangement),
                colours,
            },
            Err(error) => Self::Missing(missing(tiling, error.kind(), &explained(&error))),
        }
    }
}

impl PartialEq for Tiles {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Basic(chosen), Self::Basic(other)) => chosen == other,
            (
                Self::Polygons {
                    tiling,
                    arrangement: _,
                },
                Self::Polygons {
                    tiling: other,
                    arrangement: _,
                },
            ) => tiling == other,
            (Self::Basic(_), Self::Polygons { .. }) | (Self::Polygons { .. }, Self::Basic(_)) => {
                false
            }
        }
    }
}

impl Tiles {
    pub(crate) fn of(tiling: Option<RegularTiling>) -> Self {
        tiling.map_or(Self::Basic(None), |tiling| Self::Polygons {
            tiling: Arc::new(tiling),
            arrangement: Arrangement::Awaited,
        })
    }

    pub(crate) fn tiling(&self) -> Option<&RegularTiling> {
        match self {
            Self::Basic(_) => None,
            Self::Polygons { tiling, .. } => Some(tiling),
        }
    }

    pub(crate) fn coloured<'a>(&'a self, symmetry: &'a Symmetry) -> Option<&'a ColouredTiles> {
        match self {
            Self::Basic(chosen) => Some(symmetry.colouring_or(chosen.as_ref())),
            Self::Polygons { .. } => None,
        }
    }

    pub(crate) fn fill(&self, symmetry: &Symmetry, paints: Vec<Paint>) -> Result<Fill, String> {
        match self {
            Self::Basic(chosen) => symmetry
                .colouring_or(chosen.as_ref())
                .fill(&symmetry.domain, paints),
            Self::Polygons {
                arrangement: Arrangement::Found { arrangement, .. },
                ..
            } => arrangement.fill(paints).map_err(|error| explained(&error)),
            Self::Polygons { tiling, .. } => {
                let colours = paints
                    .iter()
                    .filter_map(|paint| match paint {
                        Paint::Solid(colour) => Some(*colour),
                        _ => None,
                    })
                    .collect();
                Wythoff::new(&symmetry.domain, tiling.marks())
                    .map_err(|error| explained(&error))
                    .and_then(|polygons| {
                        wythoff_fill(polygons, colours).map_err(|error| explained(&error))
                    })
            }
        }
    }
}

pub(crate) fn name(tiling: &RegularTiling) -> String {
    let polygons = match tiling.sides() {
        3 => "Triangles",
        4 => "Squares",
        5 => "Pentagons",
        6 => "Hexagons",
        7 => "Heptagons",
        8 => "Octagons",
        9 => "Nonagons",
        10 => "Decagons",
        12 => "Dodecagons",
        sides => return format!("Polygons with {sides} sides {tiling}"),
    };
    format!("{polygons} {tiling}")
}

fn missing(tiling: &RegularTiling, kind: ErrorKind, cause: &str) -> String {
    match kind {
        ErrorKind::NoArrangement { max_pictures } => format!(
            "No arrangement with up to {} was found.",
            counted(max_pictures, "picture")
        ),
        ErrorKind::DefaultArrangementSearchStopped { pictures } => format!(
            "The search stopped. An arrangement with {} may exist.",
            counted(pictures, "picture")
        ),
        _ => format!("Escher cannot arrange pictures on {tiling}: {cause}."),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_render::{Colour, Paint};
    use escher_scene::ErrorKind;

    use super::{Arrangement, Tiles, missing, name};
    use crate::symmetry::Symmetry;

    fn symmetry(text: &str) -> Symmetry {
        Symmetry::build(text.parse().expect("the signature is valid"))
            .expect("the signature is supported")
    }

    #[test]
    fn name_tells_the_polygons_in_words() {
        for (text, names) in [
            ("*732", ["Heptagons {7,3}", "Triangles {3,7}"].as_slice()),
            ("*442", &["Squares {4,4}"]),
            (
                "*(20)32",
                &["Polygons with 20 sides {20,3}", "Triangles {3,20}"],
            ),
            ("732", &[]),
        ] {
            let found: Vec<_> = symmetry(text).tilings.iter().map(name).collect();
            assert_eq!(found, names, "{text}");
        }
    }

    #[test]
    fn fill_shows_the_chosen_polygons_while_the_arrangement_is_awaited() {
        let symmetry = symmetry("*732");
        let fills: Vec<_> = symmetry
            .tilings
            .iter()
            .map(|tiling| {
                let tiles = Tiles::Polygons {
                    tiling: Arc::new(tiling.clone()),
                    arrangement: Arrangement::Awaited,
                };
                let paints = vec![Paint::Solid(Colour::WHITE)];
                tiles.fill(&symmetry, paints).expect("the fill is valid")
            })
            .collect();
        assert!(matches!(fills.as_slice(), [first, second] if first != second));
    }

    #[test]
    fn stopped_search_tells_that_an_arrangement_may_exist() {
        let budget = SearchBudget::new(1).expect("one step is allowed");
        let tilings = symmetry("*732").tilings;
        let heptagons = tilings.first().expect("the symmetry has polygons");
        let Arrangement::Missing(reason) = Arrangement::search(heptagons, budget) else {
            panic!("the search did not stop");
        };
        assert_eq!(
            reason,
            "The search stopped. An arrangement with 1 picture may exist."
        );
    }

    #[test]
    fn missing_tells_the_number_of_pictures_or_the_cause() {
        let tilings = symmetry("*732").tilings;
        let heptagons = tilings.first().expect("the symmetry has polygons");
        for (kind, expected) in [
            (
                ErrorKind::DefaultArrangementSearchStopped { pictures: 2 },
                "The search stopped. An arrangement with 2 pictures may exist.",
            ),
            (
                ErrorKind::NoArrangement { max_pictures: 4 },
                "No arrangement with up to 4 pictures was found.",
            ),
            (
                ErrorKind::Library,
                "Escher cannot arrange pictures on {7,3}: the cause.",
            ),
        ] {
            assert_eq!(missing(heptagons, kind, "the cause"), expected);
        }
    }
}
