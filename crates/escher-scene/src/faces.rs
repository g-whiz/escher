use core::fmt;

use escher_domain::FundamentalDomain;
use escher_group::{
    Colouring, ColouringId, ColouringsOfIndex, IndexLimit, SearchBudget, free_classes_of_index,
};
use escher_render::{
    Colour, EdgeMeeting, FaceType, Fill, Paint, WholeFace, WholeFaceFill, Wythoff, WythoffFill,
};

use crate::error::{Error, ErrorKind, Result, check_paint_count};

const WYTHOFF_FILL: &str = "build fill of polygons";
const WHOLE_FACE: &str = "prepare polygons for pictures";
const COUNT_PICTURES: &str = "count pictures of arrangement";
const LIST_PICTURES: &str = "list pictures of arrangements";
const SEARCH_ARRANGEMENTS: &str = "search arrangements";
const RESOLVE_ARRANGEMENT: &str = "find arrangement";
const WHOLE_FACE_FILL: &str = "build picture fill of polygons";

/// Returns the fill that draws the polygons of a Wythoff construction, a
/// tiling made by reflecting one point in the sides of a triangle, with one
/// colour for each kind of polygon.
///
/// Use this for polygons in plain colours. The colours follow the order of the
/// corners of the triangle that have a polygon. To put pictures on the
/// polygons, use [`whole_face_fill`].
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_render::Wythoff;
/// use escher_scene::{default_colours, wythoff_fill};
///
/// let domain = FundamentalDomain::build(&"*732".parse()?)?;
/// let wythoff = Wythoff::new(&domain, [true, true, true])?;
/// let colours = default_colours(wythoff.face_types())?;
/// assert_eq!(colours.len(), 3);
/// assert!(wythoff_fill(wythoff, colours).is_ok());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind [`ErrorKind::PaintCount`] when the number of
/// colours is not [`Wythoff::face_types`].
pub fn wythoff_fill(wythoff: Wythoff, colours: Vec<Colour>) -> Result<Fill> {
    check_paint_count(WYTHOFF_FILL, wythoff.face_types(), colours.len())?;
    WythoffFill::new(wythoff, colours)
        .map(Fill::Wythoff)
        .map_err(|source| Error::library(WYTHOFF_FILL, source))
}

/// Prepares the polygons of a Wythoff construction on `domain`, a tiling made
/// by reflecting one point in the sides of a triangle, to take pictures.
///
/// Use this before every other function for pictures on polygons. An
/// arrangement puts one of its pictures on every polygon, turned or mirrored. `marks` turns on
/// the mirrors opposite the corners of the triangle, as in [`Wythoff::new`].
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_scene::whole_face;
///
/// let domain = FundamentalDomain::build(&"*732".parse()?)?;
/// let heptagons = whole_face(&domain, [false, true, false])?;
/// assert_eq!(heptagons.face_types()[0].sides(), 7);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind [`ErrorKind::Library`] when the domain is not
/// a triangle of mirrors, the marks give no polygon, or the polygons can take
/// no pictures.
pub fn whole_face(domain: &FundamentalDomain, marks: [bool; 3]) -> Result<WholeFace> {
    build_whole_face(domain, marks).map_err(|source| Error::library(WHOLE_FACE, source))
}

pub(crate) fn build_whole_face(
    domain: &FundamentalDomain,
    marks: [bool; 3],
) -> escher_render::Result<WholeFace> {
    Wythoff::new(domain, marks).and_then(|wythoff| WholeFace::new(domain, wythoff))
}

/// How the pictures lie on the polygons of a tiling: upright, as an
/// arrangement says, or upright on the polygons that an arrangement gives them.
///
/// Use this for the choice of a user, to count its pictures with
/// [`picture_count`] and to draw it with [`whole_face_fill`]. The
/// [`Display`](fmt::Display) text is `upright`, the id, or both, such as
/// `upright:12a`.
///
/// # Examples
///
/// ```
/// use escher_group::ColouringId;
/// use escher_scene::ArrangementChoice;
///
/// let id = ColouringId::parse_arrangement("12a")?;
/// assert_eq!(ArrangementChoice::from(id).to_string(), "12a");
/// assert_eq!(ArrangementChoice::Upright.to_string(), "upright");
/// assert_eq!(ArrangementChoice::UprightIn(id).to_string(), "upright:12a");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[expect(
    clippy::exhaustive_enums,
    reason = "a program treats upright pictures and arrangements differently, so a new choice must stop its build"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArrangementChoice {
    /// One picture for each kind of polygon, never mirrored and turned as near
    /// to upright as the polygon allows. It exists for every tiling and needs
    /// no search.
    Upright,
    /// The arrangement with this id, whose pictures match at the edges of the
    /// polygons.
    Id(ColouringId),
    /// The pictures of the arrangement with this id on the same polygons, but
    /// never mirrored and turned as near to upright as the polygon allows.
    UprightIn(ColouringId),
}

impl From<ColouringId> for ArrangementChoice {
    fn from(id: ColouringId) -> Self {
        Self::Id(id)
    }
}

impl fmt::Display for ArrangementChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Upright => formatter.write_str("upright"),
            Self::Id(id) => write!(formatter, "{id}"),
            Self::UprightIn(id) => write!(formatter, "upright:{id}"),
        }
    }
}

/// One picture of an arrangement, which [`Pictures::list`] returns.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Picture {
    name: String,
    corner: u32,
    sides: u32,
}

impl Picture {
    /// Returns the name of the picture: a letter from `A` for a tiling with
    /// one kind of polygon, and the position of the corner of its kind before
    /// the letter for several kinds, such as `1B`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the position, counted from 0, of the corner of the triangle at
    /// which the polygons of the picture are centred. It tells the kinds of
    /// polygon apart.
    #[must_use]
    pub fn corner(&self) -> u32 {
        self.corner
    }

    /// Returns the number of sides of the polygons that show the picture.
    #[must_use]
    pub fn sides(&self) -> u32 {
        self.sides
    }
}

/// The pictures of the arrangements of one index, or the upright pictures, for
/// each kind of polygon.
///
/// Use this to learn what the pictures that the user must supply are called,
/// which is known without a search. The index of an arrangement is the number
/// in its id, such as 12 in `12e`. For the number of pictures of an id that
/// the user typed, use [`picture_count`].
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_scene::{Pictures, whole_face};
///
/// let domain = FundamentalDomain::build(&"*442".parse()?)?;
/// let face = whole_face(&domain, [true, true, true])?;
/// let pictures = Pictures::of_index(&face, 8)?;
/// let list = pictures.list();
/// let names: Vec<&str> = list.iter().map(|picture| picture.name()).collect();
/// assert_eq!(names, ["0A", "1A", "2A", "2B"]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pictures {
    types: Vec<TypePictures>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TypePictures {
    corner: u32,
    sides: u32,
    count: u32,
}

impl Pictures {
    /// Returns the pictures of every arrangement of index `index`, the number
    /// in its id, such as 12 in `12e`.
    ///
    /// Every index of [`arrangement_indices`] is valid unless it is the first
    /// one and too large to search.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind [`ErrorKind::InvalidArrangementIndex`] when
    /// `index` is 0, is not a multiple of [`WholeFace::index`], or is above
    /// [`ColouringId::MAX_ARRANGEMENT_INDEX`].
    pub fn of_index(face: &WholeFace, index: u32) -> Result<Self> {
        if index.is_multiple_of(face.index()) && is_within_limit(index) {
            Ok(Self::unchecked(face, index))
        } else {
            Err(Error::new(
                LIST_PICTURES,
                ErrorKind::InvalidArrangementIndex { index },
            ))
        }
    }

    /// Returns the pictures of [`ArrangementChoice::Upright`], one for each
    /// kind of polygon.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_scene::{Pictures, whole_face};
    ///
    /// let domain = FundamentalDomain::build(&"*732".parse()?)?;
    /// let face = whole_face(&domain, [true, true, true])?;
    /// let list = Pictures::upright(&face).list();
    /// let names: Vec<&str> = list.iter().map(|picture| picture.name()).collect();
    /// assert_eq!(names, ["0A", "1A", "2A"]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn upright(face: &WholeFace) -> Self {
        Self::with_counts(face, |_| 1)
    }

    /// Returns the pictures that `choice` needs, before a search tells whether
    /// an arrangement with its id exists.
    ///
    /// Use this to name the pictures of the arrangement that a user chose.
    /// [`picture_count`] says how it counts an id that names no arrangement.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::ColouringId;
    /// use escher_scene::{ArrangementChoice, Pictures, whole_face};
    ///
    /// let domain = FundamentalDomain::build(&"*442".parse()?)?;
    /// let squares = whole_face(&domain, [false, true, false])?;
    /// let id = ColouringId::parse_arrangement("16a")?;
    /// let list = Pictures::of_choice(&squares, ArrangementChoice::UprightIn(id))?.list();
    /// let names: Vec<&str> = list.iter().map(|picture| picture.name()).collect();
    /// assert_eq!(names, ["A", "B"]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the errors of [`picture_count`].
    pub fn of_choice(face: &WholeFace, choice: ArrangementChoice) -> Result<Self> {
        match choice {
            ArrangementChoice::Upright => Ok(Self::upright(face)),
            ArrangementChoice::Id(id) | ArrangementChoice::UprightIn(id) => {
                if is_regular(face) {
                    IndexLimit::new(id.colours())
                        .map_err(|source| Error::library(COUNT_PICTURES, source))?;
                }
                Ok(Self::unchecked(face, search_index(face, id)))
            }
        }
    }

    pub(crate) fn unchecked(face: &WholeFace, index: u32) -> Self {
        Self::with_counts(face, |face_type| index / (2 * face_type.order()))
    }

    fn with_counts(face: &WholeFace, count: impl Fn(&FaceType) -> u32) -> Self {
        let pictures = |face_type: &FaceType| TypePictures {
            corner: face_type.corner(),
            sides: face_type.sides(),
            count: count(face_type),
        };
        Self {
            types: face.face_types().iter().map(pictures).collect(),
        }
    }

    /// Returns the number of pictures over all kinds of polygon.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.types.iter().map(|pictures| pictures.count).sum()
    }

    /// Returns whether the tiling has several kinds of polygon, so that the
    /// name of a picture starts with the position of a corner.
    #[must_use]
    pub fn has_several_face_types(&self) -> bool {
        self.types.len() > 1
    }

    /// Returns the pictures in their order, by corner and then by letter,
    /// which is the order of the paints of [`whole_face_fill`].
    #[must_use]
    pub fn list(&self) -> Vec<Picture> {
        self.types
            .iter()
            .flat_map(|pictures| {
                ('A'..='Z')
                    .zip(0..pictures.count)
                    .map(|(letter, _)| Picture {
                        name: if self.has_several_face_types() {
                            format!("{}{letter}", pictures.corner)
                        } else {
                            letter.to_string()
                        },
                        corner: pictures.corner,
                        sides: pictures.sides,
                    })
            })
            .collect()
    }
}

/// Returns the number of pictures that `choice` needs, before a search tells
/// whether an arrangement with its id exists.
///
/// Use this to check the pictures that the user gives. An id whose
/// number is not a multiple of [`WholeFace::index`] names no arrangement. It
/// counts as an id with that least index, which is the index that
/// [`resolve_arrangement`] searches for it.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::ColouringId;
/// use escher_scene::{ArrangementChoice, picture_count, whole_face};
///
/// let domain = FundamentalDomain::build(&"*632".parse()?)?;
/// let hexagons = whole_face(&domain, [false, true, false])?;
/// let id = ColouringId::parse_arrangement("24k")?;
/// assert_eq!(picture_count(&hexagons, id.into())?, 2);
/// assert_eq!(picture_count(&hexagons, ArrangementChoice::Upright)?, 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind [`ErrorKind::Library`] when the tiling has one
/// kind of polygon and the number of the id is above [`IndexLimit::MAX`].
pub fn picture_count(face: &WholeFace, choice: ArrangementChoice) -> Result<u32> {
    Pictures::of_choice(face, choice).map(|pictures| pictures.count())
}

/// Returns whether a program may list `arrangement` for its user: no polygon
/// meets a polygon with the same picture at an edge, or each kind of polygon
/// has one picture only, so that equal pictures cannot be kept apart.
///
/// Use this to leave the other arrangements out of a list. They stay usable by
/// their ids, which keep their meaning because no search leaves them out. The
/// edges are those that [`WholeFace::edges`] returns for the arrangement.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_scene::{arrangements_of_index, is_valid_arrangement, whole_face};
///
/// let domain = FundamentalDomain::build(&"*632".parse()?)?;
/// let hexagons = whole_face(&domain, [false, true, false])?;
/// let found = arrangements_of_index(&hexagons, 36, SearchBudget::DEFAULT)?;
/// let mut valid = Vec::new();
/// for arrangement in found.list() {
///     let edges = hexagons.edges(arrangement)?;
///     if is_valid_arrangement(&hexagons, arrangement, &edges) {
///         valid.push(arrangement.id().to_string());
///     }
/// }
/// assert_eq!((found.list().len(), valid.len()), (14, 2));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn is_valid_arrangement(
    face: &WholeFace,
    arrangement: &Colouring,
    edges: &[EdgeMeeting],
) -> bool {
    let pictures = Pictures::unchecked(face, arrangement.colours());
    if pictures.count() == Pictures::upright(face).count() {
        return true;
    }
    let owners = (0..)
        .zip(pictures.list())
        .flat_map(|(number, picture)| (0..picture.sides).map(move |_| number));
    owners
        .zip(edges)
        .all(|(picture, meeting)| meeting.picture() != picture)
}

/// Returns the indices at which a tiling can have arrangements with at most
/// `max_pictures` pictures, in increasing order.
///
/// The index of an arrangement is the number in its id, such as 12 in `12e`.
/// Use this to list arrangements: call [`arrangements_of_index`] for each
/// index in turn. The first index is always [`WholeFace::index`], also when it
/// needs more pictures than `max_pictures` or is too large to search. The
/// others stay within the index limit of the search, which is
/// [`IndexLimit::MAX`] for one kind of polygon and
/// [`ColouringId::MAX_ARRANGEMENT_INDEX`] for several.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::IndexLimit;
/// use escher_scene::{arrangement_indices, whole_face};
///
/// let domain = FundamentalDomain::build(&"*732".parse()?)?;
/// let heptagons = whole_face(&domain, [false, true, false])?;
/// assert_eq!(arrangement_indices(&heptagons, IndexLimit::new(3)?), [14, 28, 42]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn arrangement_indices(face: &WholeFace, max_pictures: IndexLimit) -> Vec<u32> {
    let least = face.index();
    let largest = if is_regular(face) {
        IndexLimit::MAX.get()
    } else {
        ColouringId::MAX_ARRANGEMENT_INDEX
    };
    core::iter::once(least)
        .chain(
            (2..=largest / least)
                .map(|multiple| multiple * least)
                .take_while(|&index| {
                    Pictures::unchecked(face, index).count() <= max_pictures.get()
                }),
        )
        .collect()
}

/// Searches the arrangements of index `index`, the number in their ids, such
/// as 12 in `12e`, with at most `budget`.
///
/// Use this to list the arrangements for the user. A search that stops at a
/// limit is not an error here: check
/// [`ColouringsOfIndex::is_complete`] before you claim that the list holds
/// every arrangement. [`WholeFace::edges`] describes each one.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_scene::{arrangements_of_index, whole_face};
///
/// let domain = FundamentalDomain::build(&"*632".parse()?)?;
/// let hexagons = whole_face(&domain, [false, true, false])?;
/// let found = arrangements_of_index(&hexagons, 12, SearchBudget::DEFAULT)?;
/// assert!(found.is_complete());
/// assert_eq!(found.list().len(), 7);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind
///
/// - [`ErrorKind::InvalidArrangementIndex`] when `index` is 0, is not a
///   multiple of [`WholeFace::index`], or is above
///   [`ColouringId::MAX_ARRANGEMENT_INDEX`],
/// - [`ErrorKind::Library`] when the tiling has one kind of polygon and
///   `index` is above [`IndexLimit::MAX`], or the search fails.
pub fn arrangements_of_index(
    face: &WholeFace,
    index: u32,
    budget: SearchBudget,
) -> Result<ColouringsOfIndex> {
    let invalid = ErrorKind::InvalidArrangementIndex { index };
    if !index.is_multiple_of(face.index()) {
        return Err(Error::new(SEARCH_ARRANGEMENTS, invalid));
    }
    let search = || {
        if is_regular(face) {
            IndexLimit::new(index)?;
        }
        free_classes_of_index(face.presentation(), face.stabilizer(), index, budget)
    };
    let kind = if is_within_limit(index) {
        ErrorKind::Library
    } else {
        invalid
    };
    search().map_err(|source| Error::with_source(SEARCH_ARRANGEMENTS, kind, source))
}

/// Finds the arrangement `id` of the polygons, with a search of at most
/// `budget`.
///
/// Use this when the program needs the arrangement itself, such as for
/// [`WholeFace::render_mask`]. To draw the polygons, use [`whole_face_fill`].
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::{ColouringId, SearchBudget};
/// use escher_scene::{resolve_arrangement, whole_face};
///
/// let domain = FundamentalDomain::build(&"*632".parse()?)?;
/// let hexagons = whole_face(&domain, [false, true, false])?;
/// let id = ColouringId::parse_arrangement("12e")?;
/// let arrangement = resolve_arrangement(&hexagons, id, SearchBudget::DEFAULT)?;
/// assert_eq!(arrangement.id(), id);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind
///
/// - [`ErrorKind::MissingArrangement`] when the tiling does not have the
///   arrangement,
/// - [`ErrorKind::ArrangementSearchStopped`] when the search stops at a limit
///   before it finds the arrangement,
/// - [`ErrorKind::InvalidArrangementIndex`] when the index to search is above
///   [`ColouringId::MAX_ARRANGEMENT_INDEX`],
/// - [`ErrorKind::Library`] when the tiling has one kind of polygon and that
///   index is above [`IndexLimit::MAX`], or the search fails.
pub fn resolve_arrangement(
    face: &WholeFace,
    id: ColouringId,
    budget: SearchBudget,
) -> Result<Colouring> {
    let index = search_index(face, id);
    let found = arrangements_of_index(face, index, budget)?;
    found_arrangement(&found, id, Pictures::unchecked(face, index).count())
}

pub(crate) type BuildFill =
    fn(WholeFace, Colouring, Vec<Paint>) -> escher_render::Result<WholeFaceFill>;

/// Returns the fill that puts a paint on every polygon as `choice` says, with
/// one paint for each picture in the order of [`Pictures::list`].
///
/// Use this to draw pictures on the polygons. The search for an arrangement
/// takes at most `budget`. Upright pictures need no search.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::{ColouringId, SearchBudget};
/// use escher_render::{Colour, Paint};
/// use escher_scene::{whole_face, whole_face_fill};
///
/// let domain = FundamentalDomain::build(&"*632".parse()?)?;
/// let hexagons = whole_face(&domain, [false, true, false])?;
/// let id = ColouringId::parse_arrangement("12a")?;
/// let paints = vec![Paint::Solid(Colour::WHITE)];
/// assert!(whole_face_fill(hexagons, id.into(), paints, SearchBudget::DEFAULT).is_ok());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind
///
/// - [`ErrorKind::PaintCount`] when the number of paints is not
///   [`picture_count`], before any search,
/// - the kinds that [`picture_count`] and [`resolve_arrangement`] return,
/// - [`ErrorKind::Library`] when [`WholeFaceFill`] rejects the arrangement.
pub fn whole_face_fill(
    face: WholeFace,
    choice: ArrangementChoice,
    paints: Vec<Paint>,
    budget: SearchBudget,
) -> Result<Fill> {
    let (id, build): (_, BuildFill) = match choice {
        ArrangementChoice::Upright => return upright_fill(WHOLE_FACE_FILL, face, paints),
        ArrangementChoice::Id(id) => (id, WholeFaceFill::new),
        ArrangementChoice::UprightIn(id) => (id, WholeFaceFill::upright_in),
    };
    check_paint_count(WHOLE_FACE_FILL, picture_count(&face, choice)?, paints.len())?;
    let arrangement = resolve_arrangement(&face, id, budget)?;
    arranged_fill(WHOLE_FACE_FILL, build, face, arrangement, paints)
}

pub(crate) fn arranged_fill(
    operation: &'static str,
    build: BuildFill,
    face: WholeFace,
    arrangement: Colouring,
    paints: Vec<Paint>,
) -> Result<Fill> {
    let pictures = Pictures::unchecked(&face, arrangement.colours()).count();
    check_paint_count(operation, pictures, paints.len())?;
    build(face, arrangement, paints)
        .map(Fill::WholeFace)
        .map_err(|source| Error::library(operation, source))
}

pub(crate) fn upright_fill(
    operation: &'static str,
    face: WholeFace,
    paints: Vec<Paint>,
) -> Result<Fill> {
    check_paint_count(operation, Pictures::upright(&face).count(), paints.len())?;
    WholeFaceFill::upright(face, paints)
        .map(Fill::WholeFace)
        .map_err(|source| Error::library(operation, source))
}

fn found_arrangement(
    found: &ColouringsOfIndex,
    id: ColouringId,
    pictures: u32,
) -> Result<Colouring> {
    found.find(id).cloned().ok_or_else(|| {
        Error::new(
            RESOLVE_ARRANGEMENT,
            if found.is_complete() {
                ErrorKind::MissingArrangement {
                    id,
                    pictures,
                    existing: found.list().len(),
                }
            } else {
                ErrorKind::ArrangementSearchStopped { id }
            },
        )
    })
}

pub(crate) fn is_regular(face: &WholeFace) -> bool {
    face.face_types().len() == 1
}

pub(crate) fn is_searchable(face: &WholeFace, index: u32) -> bool {
    is_within_limit(index) && (!is_regular(face) || IndexLimit::new(index).is_ok())
}

fn is_within_limit(index: u32) -> bool {
    (1..=ColouringId::MAX_ARRANGEMENT_INDEX).contains(&index)
}

fn search_index(face: &WholeFace, id: ColouringId) -> u32 {
    if id.colours().is_multiple_of(face.index()) {
        id.colours()
    } else {
        face.index()
    }
}

#[cfg(test)]
mod tests {
    use escher_domain::FundamentalDomain;
    use escher_group::{ColouringId, SearchBudget, Word, free_classes_of_index};
    use escher_signature::Signature;

    use super::{found_arrangement, whole_face};
    use crate::ErrorKind;

    #[test]
    fn a_complete_search_without_an_arrangement_counts_none() {
        let signature: Signature = "*632".parse().expect("the signature is valid");
        let domain = FundamentalDomain::build(&signature).expect("the signature has a domain");
        let face = whole_face(&domain, [false, true, false]).expect("the tiling is regular");
        let identity: Word = core::iter::empty().collect();
        let found = free_classes_of_index(
            face.presentation(),
            &[identity],
            face.index(),
            SearchBudget::DEFAULT,
        )
        .expect("the search runs");
        assert!(found.is_complete());
        let id = ColouringId::parse_arrangement("12a").expect("the id is valid");
        assert_eq!(
            found_arrangement(&found, id, 1)
                .map_err(|error| error.kind())
                .err(),
            Some(ErrorKind::MissingArrangement {
                id,
                pictures: 1,
                existing: 0
            })
        );
    }
}
