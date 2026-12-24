use std::sync::Arc;

use escher_domain::FundamentalDomain;
use escher_group::{ColouringId, SearchBudget};
use escher_render::{Colour, FaceType, Fill, Masks, Paint, WholeFaceFill, Wythoff};
use escher_scene::{
    ChosenColouring, ColouringChoice, ErrorKind, PictureRefusal, PolygonArrangement, PolygonTiling,
    default_colours, wythoff_fill,
};

use crate::masks::MaskSet;
use crate::symmetry::{Symmetry, capitalized, counted, explained};

#[derive(Clone, Debug)]
pub(crate) enum Tiles {
    Basic(Option<Arc<ColouredTiles>>),
    Polygons {
        tiling: Arc<PolygonTiling>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Plain(Option<ColouringId>),
    Default,
    Chosen(ColouringId),
}

#[derive(Clone, Debug)]
pub(crate) enum Arrangement {
    Plain(Option<Arc<PolygonArrangement>>),
    Awaited,
    Missing(String),
    Found {
        arrangement: Arc<PolygonArrangement>,
        colours: Vec<Colour>,
        is_default: bool,
    },
}

impl Arrangement {
    pub(crate) fn default_of(tiling: &PolygonTiling) -> Self {
        if tiling.takes_pictures() {
            Self::Awaited
        } else {
            Self::Plain(None)
        }
    }

    fn key(&self) -> Key {
        match self {
            Self::Plain(kept) => Key::Plain(kept.as_ref().map(|kept| kept.id())),
            Self::Awaited
            | Self::Missing(_)
            | Self::Found {
                is_default: true, ..
            } => Key::Default,
            Self::Found { arrangement, .. } => Key::Chosen(arrangement.id()),
        }
    }

    pub(crate) fn settled(&self, default: &Self) -> Option<Self> {
        let is_default = |kept: &PolygonArrangement| match default {
            Self::Found { arrangement, .. } => arrangement.id() == kept.id(),
            _ => false,
        };
        match self {
            Self::Awaited => Some(default.clone()),
            Self::Found { arrangement, .. } if is_default(arrangement) => Some(default.clone()),
            Self::Plain(Some(kept)) if is_default(kept) => Some(Self::Plain(None)),
            _ => None,
        }
    }

    pub(crate) fn chosen(arrangement: PolygonArrangement) -> escher_scene::Result<Self> {
        Self::found(Arc::new(arrangement), false)
    }

    pub(crate) fn in_plain_colours(&self) -> Self {
        Self::Plain(match self {
            Self::Found {
                arrangement,
                is_default: false,
                ..
            } => Some(Arc::clone(arrangement)),
            _ => None,
        })
    }

    pub(crate) fn in_pictures(&self) -> Self {
        let kept = match self {
            Self::Plain(kept) => kept.clone(),
            _ => None,
        };
        kept.and_then(|kept| Self::found(kept, false).ok())
            .unwrap_or(Self::Awaited)
    }

    fn found(arrangement: Arc<PolygonArrangement>, is_default: bool) -> escher_scene::Result<Self> {
        Ok(Self::Found {
            colours: default_colours(arrangement.pictures().count())?,
            arrangement,
            is_default,
        })
    }

    pub(crate) fn colours(&self, tiling: &PolygonTiling) -> Vec<Colour> {
        match self {
            Self::Found { colours, .. } => colours.clone(),
            Self::Plain(_) | Self::Awaited | Self::Missing(_) => plain_colours(tiling),
        }
    }

    pub(crate) fn search(tiling: &PolygonTiling, budget: SearchBudget) -> Self {
        let found = tiling.default_arrangement(budget);
        found
            .and_then(|arrangement| Self::found(Arc::new(arrangement), true))
            .unwrap_or_else(|error| {
                Self::Missing(missing(tiling, error.kind(), &explained(&error)))
            })
    }
}

impl PartialEq for Tiles {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Basic(chosen), Self::Basic(other)) => chosen == other,
            (
                Self::Polygons {
                    tiling,
                    arrangement,
                },
                Self::Polygons {
                    tiling: other_tiling,
                    arrangement: other,
                },
            ) => arrangement.key() == other.key() && tiling == other_tiling,
            (Self::Basic(_), Self::Polygons { .. }) | (Self::Polygons { .. }, Self::Basic(_)) => {
                false
            }
        }
    }
}

impl Tiles {
    pub(crate) fn of(tiling: Option<PolygonTiling>) -> Self {
        tiling.map_or(Self::Basic(None), |tiling| Self::Polygons {
            arrangement: Arrangement::default_of(&tiling),
            tiling: Arc::new(tiling),
        })
    }

    pub(crate) fn default_colours(&self, symmetry: &Symmetry) -> Vec<Colour> {
        match self {
            Self::Basic(chosen) => symmetry.colouring_or(chosen.as_ref()).colours.clone(),
            Self::Polygons {
                tiling,
                arrangement,
            } => arrangement.colours(tiling),
        }
    }

    pub(crate) fn kind_name(&self, slot: usize) -> Option<String> {
        let Self::Polygons {
            tiling,
            arrangement,
        } = self
        else {
            return None;
        };
        let kinds = tiling.kinds();
        let kind = match arrangement {
            Arrangement::Found { arrangement, .. } => {
                let pictures = arrangement.pictures().list();
                let corner = pictures.get(slot)?.corner();
                kinds.iter().position(|kind| kind.corner() == corner)?
            }
            _ => slot,
        };
        let sides = kinds
            .get(kind)
            .filter(|_| tiling.has_several_kinds())?
            .sides();
        let alike = |kinds: &[FaceType]| kinds.iter().filter(|kind| kind.sides() == sides).count();
        let name = capitalized(&polygons(sides));
        Some(if alike(kinds) > 1 {
            format!("{name} {}", alike(kinds.get(..=kind)?))
        } else {
            name
        })
    }

    pub(crate) fn arrangement(&self) -> Option<&PolygonArrangement> {
        match self {
            Self::Polygons {
                arrangement: Arrangement::Found { arrangement, .. },
                ..
            } => Some(arrangement),
            Self::Basic(_) | Self::Polygons { .. } => None,
        }
    }

    pub(crate) fn has_mirrored_neighbour(&self) -> bool {
        self.arrangement()
            .is_some_and(PolygonArrangement::has_mirrored_neighbour)
    }

    pub(crate) fn polygons(&self) -> Option<WholeFaceFill> {
        let Self::Polygons {
            arrangement:
                Arrangement::Found {
                    arrangement,
                    colours,
                    ..
                },
            ..
        } = self
        else {
            return None;
        };
        let paints = colours.iter().copied().map(Paint::Solid).collect();
        match arrangement.fill(paints) {
            Ok(Fill::WholeFace(polygons)) => Some(polygons),
            _ => None,
        }
    }

    pub(crate) fn masks(&self, symmetry: &Symmetry) -> Result<MaskSet, String> {
        match self {
            Self::Basic(chosen) => {
                let chosen = symmetry.colouring_or(chosen.as_ref()).chosen().clone();
                let colouring = chosen
                    .resolve(&symmetry.domain, SearchBudget::DEFAULT)
                    .map_err(|error| explained(&error))?;
                Masks::new(&symmetry.domain, &colouring)
                    .map(MaskSet::Tiles)
                    .map_err(|error| explained(&error))
            }
            Self::Polygons { .. } => self
                .polygons()
                .map(MaskSet::Polygons)
                .ok_or_else(|| "these polygons take no pictures".to_owned()),
        }
    }

    pub(crate) fn tiling(&self) -> Option<&Arc<PolygonTiling>> {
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

#[expect(
    clippy::expect_used,
    reason = "a tiling has at most three kinds of polygon, and there are more default colours"
)]
fn plain_colours(tiling: &PolygonTiling) -> Vec<Colour> {
    let count = u32::try_from(tiling.kinds().len()).ok();
    count
        .and_then(|count| default_colours(count).ok())
        .expect("internal error: a tiling has at most three kinds of polygon")
}

pub(crate) fn name(tiling: &PolygonTiling) -> String {
    let words = capitalized(&polygons_text(tiling));
    if tiling.has_several_kinds() {
        words
    } else {
        format!("{words} {tiling}")
    }
}

pub(crate) fn summary(tiling: &PolygonTiling) -> String {
    if tiling.has_several_kinds() {
        polygons_text(tiling)
    } else {
        tiling.to_string()
    }
}

fn polygons_text(tiling: &PolygonTiling) -> String {
    let mut groups: Vec<(u32, usize)> = Vec::new();
    for kind in tiling.kinds() {
        match groups.iter_mut().find(|(sides, _)| *sides == kind.sides()) {
            Some((_, count)) => *count += 1,
            None => groups.push((kind.sides(), 1)),
        }
    }
    let group = |&(sides, count): &(u32, usize)| match count {
        1 => polygons(sides),
        2 => format!("{} of two kinds", polygons(sides)),
        _ => format!("{} of three kinds", polygons(sides)),
    };
    let groups: Vec<_> = groups.iter().map(group).collect();
    match groups.as_slice() {
        [first, second] => format!("{first} and {second}"),
        [first, second, third] => format!("{first}, {second}, and {third}"),
        groups => groups.concat(),
    }
}

fn polygons(sides: u32) -> String {
    match sides {
        3 => "triangles",
        4 => "squares",
        5 => "pentagons",
        6 => "hexagons",
        7 => "heptagons",
        8 => "octagons",
        9 => "nonagons",
        10 => "decagons",
        12 => "dodecagons",
        sides => return format!("{sides}-gons"),
    }
    .to_owned()
}

pub(crate) fn no_pictures(refusal: PictureRefusal) -> String {
    match refusal {
        PictureRefusal::TooManyPictures { fewest, most } => format!(
            "These polygons take plain colours only. They would need at least {fewest} different pictures, and Escher offers up to {most}."
        ),
        PictureRefusal::TooManySides => {
            "These polygons take plain colours only. They have too many sides for the search for pictures."
                .to_owned()
        }
    }
}

fn missing(tiling: &PolygonTiling, kind: ErrorKind, cause: &str) -> String {
    match kind {
        ErrorKind::NoArrangement { max_pictures } => format!(
            "No arrangement with up to {} was found.",
            counted(max_pictures, "picture")
        ),
        ErrorKind::DefaultArrangementSearchStopped { pictures } => format!(
            "The search stopped. An arrangement with {} may exist.",
            counted(pictures, "picture")
        ),
        _ => format!(
            "Escher cannot arrange pictures on {}: {cause}.",
            summary(tiling)
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_render::{Colour, Paint};
    use escher_scene::ErrorKind;

    use super::{Arrangement, Tiles, missing, name, no_pictures};
    use crate::symmetry::Symmetry;

    fn symmetry(text: &str) -> Symmetry {
        Symmetry::build(text.parse().expect("the signature is valid"))
            .expect("the signature is supported")
    }

    #[test]
    fn name_tells_the_polygons_in_words() {
        for (text, names) in [
            (
                "*732",
                [
                    "Heptagons {7,3}",
                    "Triangles {3,7}",
                    "Heptagons and triangles",
                    "14-gons and triangles",
                    "Heptagons and hexagons",
                    "Heptagons, triangles, and squares",
                    "14-gons, hexagons, and squares",
                ]
                .as_slice(),
            ),
            (
                "*632",
                &[
                    "Hexagons {6,3}",
                    "Triangles {3,6}",
                    "Hexagons and triangles",
                    "Dodecagons and triangles",
                    "Hexagons of two kinds",
                    "Hexagons, triangles, and squares",
                    "Dodecagons, hexagons, and squares",
                ],
            ),
            (
                "*442",
                &[
                    "Squares {4,4}",
                    "Squares of two kinds",
                    "Octagons and squares",
                    "Squares of three kinds",
                    "Octagons of two kinds and squares",
                ],
            ),
            (
                "*333",
                &[
                    "Triangles of two kinds",
                    "Hexagons and triangles of two kinds",
                    "Hexagons of three kinds",
                ],
            ),
            ("732", &[]),
        ] {
            let found: Vec<_> = symmetry(text).tilings.iter().map(name).collect();
            assert_eq!(found, names, "{text}");
        }
    }

    fn paints(colours: Vec<Colour>) -> Vec<Paint> {
        colours.into_iter().map(Paint::Solid).collect()
    }

    #[test]
    fn fill_shows_the_chosen_polygons_while_the_arrangement_is_awaited() {
        let symmetry = symmetry("*732");
        let mut fills = Vec::new();
        for tiling in &symmetry.tilings {
            let tiles = Tiles::of(Some(tiling.clone()));
            let paints = paints(tiles.default_colours(&symmetry));
            assert_eq!(paints.len(), tiling.kinds().len());
            let fill = tiles.fill(&symmetry, paints).expect("the fill is valid");
            assert!(!fills.contains(&fill));
            fills.push(fill);
        }
        assert_eq!(fills.len(), 7);
    }

    #[test]
    fn kind_name_tells_the_polygons_of_each_slot() {
        let names = |text, polygons: usize, arranged| {
            let symmetry = symmetry(text);
            let tiling = symmetry.tilings.get(polygons).expect("the tiling exists");
            let arrangement = if arranged {
                Arrangement::search(tiling, SearchBudget::DEFAULT)
            } else {
                Arrangement::Plain(None)
            };
            let tiles = Tiles::Polygons {
                tiling: Arc::new(tiling.clone()),
                arrangement,
            };
            (0..9)
                .map_while(|slot| tiles.kind_name(slot))
                .collect::<Vec<_>>()
        };
        assert_eq!(names("*632", 2, false), ["Hexagons", "Triangles"]);
        assert_eq!(
            names("*632", 2, true),
            ["Hexagons", "Triangles", "Triangles"]
        );
        assert_eq!(
            names("*632", 4, true),
            ["Hexagons 1", "Hexagons 2", "Hexagons 2"]
        );
        assert_eq!(
            names("*442", 4, false),
            ["Octagons 1", "Octagons 2", "Squares"]
        );
        assert_eq!(names("*632", 0, true), [""; 0]);
    }

    #[test]
    fn no_pictures_tells_the_number_or_the_sides() {
        for (text, polygons, words) in [
            ("*532", 6, "at least 31 different pictures"),
            ("*(50)(50)2", 0, "too many sides"),
        ] {
            let tilings = symmetry(text).tilings;
            let tiling = tilings.get(polygons).expect("the tiling exists");
            let refusal = tiling.picture_refusal().expect("they take no pictures");
            assert!(no_pictures(refusal).contains(words), "{text}");
        }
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
