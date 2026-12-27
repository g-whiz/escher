use std::sync::Arc;

use escher_domain::FundamentalDomain;
use escher_group::SearchBudget;
use escher_render::{Colour, FaceType, Fill, Masks, Paint, WholeFaceFill, Wythoff};
use escher_scene::{
    ChosenColouring, ColouringChoice, PolygonArrangement, PolygonTiling, default_colours,
    wythoff_fill,
};

use crate::masks::MaskSet;
use crate::symmetry::{Symmetry, capitalized, explained};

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

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Arrangement {
    Upright,
    Found(FoundArrangement),
    Plain { kept: Option<FoundArrangement> },
}

#[derive(Clone, Debug)]
pub(crate) enum FoundArrangement {
    Arranged(Arc<PolygonArrangement>),
    Upright(Arc<PolygonArrangement>),
}

impl PartialEq for FoundArrangement {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Arranged(one), Self::Arranged(other))
            | (Self::Upright(one), Self::Upright(other)) => one.id() == other.id(),
            (Self::Arranged(_) | Self::Upright(_), _) => false,
        }
    }
}

impl FoundArrangement {
    pub(crate) fn arrangement(&self) -> &Arc<PolygonArrangement> {
        match self {
            Self::Arranged(arrangement) | Self::Upright(arrangement) => arrangement,
        }
    }

    fn fill(&self, paints: Vec<Paint>) -> escher_scene::Result<Fill> {
        match self {
            Self::Arranged(arrangement) => arrangement.fill(paints),
            Self::Upright(arrangement) => arrangement.upright_fill(paints),
        }
    }
}

impl Arrangement {
    pub(crate) fn in_plain_colours(&self) -> Self {
        Self::Plain {
            kept: match self {
                Self::Upright => None,
                Self::Found(found) => Some(found.clone()),
                Self::Plain { kept } => kept.clone(),
            },
        }
    }

    pub(crate) fn in_pictures(&self) -> Self {
        match self {
            Self::Plain { kept } => kept.clone().map_or(Self::Upright, Self::Found),
            Self::Upright | Self::Found(_) => self.clone(),
        }
    }

    pub(crate) fn colours(&self, tiling: &PolygonTiling) -> Vec<Colour> {
        slot_colours(match self {
            Self::Found(found) => found.arrangement().pictures().count(),
            Self::Upright | Self::Plain { .. } => tiling.upright_pictures().count(),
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
            ) => arrangement == other && tiling == other_tiling,
            (Self::Basic(_), Self::Polygons { .. }) | (Self::Polygons { .. }, Self::Basic(_)) => {
                false
            }
        }
    }
}

impl Tiles {
    pub(crate) fn of(tiling: Option<PolygonTiling>) -> Self {
        tiling.map_or(Self::Basic(None), |tiling| Self::Polygons {
            arrangement: Arrangement::Upright,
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
            Arrangement::Found(found) => {
                let pictures = found.arrangement().pictures().list();
                let corner = pictures.get(slot)?.corner();
                kinds.iter().position(|kind| kind.corner() == corner)?
            }
            Arrangement::Upright | Arrangement::Plain { .. } => slot,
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

    pub(crate) fn found(&self) -> Option<&FoundArrangement> {
        match self {
            Self::Polygons {
                arrangement: Arrangement::Found(found),
                ..
            } => Some(found),
            Self::Basic(_) | Self::Polygons { .. } => None,
        }
    }

    pub(crate) fn polygons(&self) -> Option<WholeFaceFill> {
        let Self::Polygons {
            tiling,
            arrangement,
        } = self
        else {
            return None;
        };
        let paints = arrangement.colours(tiling);
        let paints = paints.into_iter().map(Paint::Solid).collect();
        let fill = match arrangement {
            Arrangement::Upright => tiling.upright_fill(paints),
            Arrangement::Found(found) => found.fill(paints),
            Arrangement::Plain { .. } => return None,
        };
        match fill {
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
                .ok_or_else(|| "the polygons have plain colours".to_owned()),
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
                tiling,
                arrangement: Arrangement::Upright,
            } => tiling
                .upright_fill(paints)
                .map_err(|error| explained(&error)),
            Self::Polygons {
                arrangement: Arrangement::Found(found),
                ..
            } => found.fill(paints).map_err(|error| explained(&error)),
            Self::Polygons {
                tiling,
                arrangement: Arrangement::Plain { .. },
            } => {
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
    reason = "the tilings offer no arrangement with more pictures than there are default colours"
)]
fn slot_colours(count: u32) -> Vec<Colour> {
    default_colours(count).expect("internal error: every picture has a default colour")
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_render::{Colour, Paint};

    use super::{Arrangement, FoundArrangement, Tiles, name};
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
    fn fill_shows_the_chosen_polygons_without_a_search() {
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
        let names = |text, polygons: usize, pictures| {
            let symmetry = symmetry(text);
            let tiling = symmetry.tilings.get(polygons).expect("the tiling exists");
            let found = tiling.arrangements(pictures, SearchBudget::DEFAULT);
            let first = found.ok().map(|found| found.list()[0].clone());
            let first = first.map(|found| tiling.arrangement(found).expect("it is valid"));
            let arrangement = first.map_or(Arrangement::Upright, |found| {
                Arrangement::Found(FoundArrangement::Arranged(Arc::new(found)))
            });
            let tiles = Tiles::Polygons {
                tiling: Arc::new(tiling.clone()),
                arrangement,
            };
            (0..9)
                .map_while(|slot| tiles.kind_name(slot))
                .collect::<Vec<_>>()
        };
        assert_eq!(names("*632", 2, 0), ["Hexagons", "Triangles"]);
        assert_eq!(names("*632", 2, 3), ["Hexagons", "Triangles", "Triangles"]);
        assert_eq!(
            names("*632", 4, 3),
            ["Hexagons 1", "Hexagons 2", "Hexagons 2"]
        );
        assert_eq!(names("*442", 4, 0), ["Octagons 1", "Octagons 2", "Squares"]);
        assert_eq!(names("*632", 0, 1), [""; 0]);
    }
}
