use core::fmt;

use escher_domain::FundamentalDomain;
use escher_group::{Colouring, ColouringId, ColouringsOfIndex, IndexLimit, SearchBudget};
use escher_render::{FaceType, Fill, Paint, WholeFace};

use crate::colour::{MOST_DEFAULT_COLOURS, default_colours};
use crate::error::{Error, ErrorKind, Result};
use crate::faces::{
    Pictures, arrangement_indices, arrangements_of_index, build_whole_face, is_regular,
    is_within_limit, picture_count, picture_fill,
};

const LIST_TILINGS: &str = "list tilings by polygons";
const SEARCH_CHOICES: &str = "search arrangements to choose from";
const TAKE_ARRANGEMENT: &str = "take arrangement of polygons";
const CHOOSE_ARRANGEMENT: &str = "choose default arrangement";
const FILL: &str = "build picture fill of polygons";

const ALL_MARKS: [bool; 3] = [true; 3];
const REGULAR_MARKS: [[bool; 3]; 2] = [[false, true, false], [true, false, false]];
const PARTIAL_MARKS: [[bool; 3]; 6] = [
    REGULAR_MARKS[0],
    REGULAR_MARKS[1],
    [false, false, true],
    [false, true, true],
    [true, false, true],
    [true, true, false],
];

/// A tiling by regular polygons, of one kind or of several, whose polygons can
/// take plain colours and, where few enough are needed, whole pictures.
///
/// Use this to offer the polygons as the shapes to fill, in place of the
/// copies of the domain that make them up. [`PolygonTiling::all`] lists the
/// tilings of a domain. The [`Display`](fmt::Display) text of a tiling with
/// one kind of polygon is its usual name `{p,q}`, such as `{7,3}` for polygons
/// with 7 sides of which 3 meet at each vertex. The dual of `{p,q}` is
/// `{q,p}`, the tiling whose polygons are centred on the vertices of the
/// first. The text of a tiling with several kinds is its
/// [`marks`](PolygonTiling::marks) as three digits, such as `011`.
///
/// The value holds no reference to the domain, so a program can move it to
/// another thread and search there.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_scene::PolygonTiling;
///
/// let domain = FundamentalDomain::build(&"*732".parse()?)?;
/// let tilings = PolygonTiling::all(&domain)?;
/// let names: Vec<String> = tilings.iter().map(ToString::to_string).collect();
/// assert_eq!(names, ["{7,3}", "{3,7}", "001", "011", "101", "110", "111"]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct PolygonTiling {
    face: WholeFace,
    marks: [bool; 3],
    orders: [u32; 3],
}

impl PolygonTiling {
    /// Returns the tilings by polygons of `domain`.
    ///
    /// Only a triangle of mirrors, the domain of a signature `*pqr`, has any.
    /// The regular tilings come first: `{p,q}` for a signature `*pq2` with
    /// `p >= q >= 3`, and after it `{q,p}` when `p` and `q` differ. The
    /// tilings with two or three kinds of polygon follow, first those with one
    /// of their [`marks`](PolygonTiling::marks) on, which say which mirrors
    /// of the triangle make the polygons, and then those with two and with
    /// three.
    ///
    /// Two sets of marks that an exchange of two corners of equal order
    /// carries into each other count as one tiling. The list holds the first,
    /// and [`PolygonTiling::stands_for`] finds it from the other. That they
    /// give the same tiling is not proved. The tests of `escher-render`
    /// compare the images of some of them.
    ///
    /// A regular tiling whose polygons have more than 32 sides is left out,
    /// because one picture on such a polygon needs a search above
    /// [`IndexLimit::MAX`]. Every other domain gives an empty list.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind [`ErrorKind::Library`] when
    /// [`Wythoff::new`](escher_render::Wythoff::new) cannot compute the
    /// polygons of a triangle of mirrors.
    pub fn all(domain: &FundamentalDomain) -> Result<Vec<Self>> {
        let Some(all_kinds) = face(domain, ALL_MARKS)? else {
            return Ok(Vec::new());
        };
        let mut orders = [0; 3];
        for (order, kind) in orders.iter_mut().zip(all_kinds.face_types()) {
            *order = kind.order();
        }
        let mut tilings: Vec<Self> = Vec::new();
        for (place, &marks) in PARTIAL_MARKS.iter().enumerate() {
            let mut earlier = PARTIAL_MARKS.iter().take(place);
            if earlier.any(|&other| differ_by_equal_corners(marks, other, orders)) {
                continue;
            }
            let Some(face) = face(domain, marks)? else {
                continue;
            };
            if !is_regular(&face) || face.index() <= IndexLimit::MAX.get() {
                tilings.push(Self {
                    face,
                    marks,
                    orders,
                });
            }
        }
        tilings.push(Self {
            face: all_kinds,
            marks: ALL_MARKS,
            orders,
        });
        Ok(tilings)
    }

    /// Returns the kinds of polygon, one, two, or three, in the order of the
    /// corners of the triangle at which the polygons are centred.
    ///
    /// Use this to name the polygons for the user, and to give each kind a
    /// plain colour.
    ///
    /// Two kinds can have polygons of the same shape, such as the hexagons of
    /// `*632` with the marks `101`, which the symmetry never maps onto each
    /// other.
    #[must_use]
    pub fn kinds(&self) -> &[FaceType] {
        self.face.face_types()
    }

    /// Returns whether the tiling has two or three kinds of polygon.
    ///
    /// Use this to offer one plain colour for each kind beside the pictures,
    /// which makes no sense for a regular tiling.
    #[must_use]
    pub fn has_several_kinds(&self) -> bool {
        !is_regular(&self.face)
    }

    /// Returns the marks that give the polygons in
    /// [`Wythoff::new`](escher_render::Wythoff::new), which tell the tilings
    /// of a domain apart.
    ///
    /// Use this to draw the polygons with one colour for each kind with
    /// [`wythoff_fill`](crate::wythoff_fill), which needs no search. To find
    /// the same construction on another domain, use
    /// [`PolygonTiling::stands_for`], because that domain can list it under
    /// other marks.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_render::Wythoff;
    /// use escher_scene::{PolygonTiling, default_colours, wythoff_fill};
    ///
    /// let domain = FundamentalDomain::build(&"*732".parse()?)?;
    /// for tiling in PolygonTiling::all(&domain)? {
    ///     let polygons = Wythoff::new(&domain, tiling.marks())?;
    ///     let colours = default_colours(polygons.face_types())?;
    ///     assert_eq!(colours.len(), tiling.kinds().len());
    ///     assert!(wythoff_fill(polygons, colours).is_ok());
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn marks(&self) -> [bool; 3] {
        self.marks
    }

    /// Returns whether the tiling is the one that [`PolygonTiling::all`] lists
    /// for `marks`: it has these [`marks`](PolygonTiling::marks), or an
    /// exchange of two corners of equal order carries its own into them.
    ///
    /// Use this to keep the choice of a construction when the domain changes.
    /// At most one tiling of a domain stands for a set of marks. None does
    /// when the marks give no tiling in the list.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_scene::PolygonTiling;
    ///
    /// let triangles = [true, false, false];
    /// let domain = FundamentalDomain::build(&"*442".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let squares = tilings.iter().find(|tiling| tiling.stands_for(triangles));
    /// let squares = squares.ok_or("no tiling")?;
    /// assert_eq!(squares.to_string(), "{4,4}");
    /// assert_eq!(squares.marks(), [false, true, false]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn stands_for(&self, marks: [bool; 3]) -> bool {
        self.marks == marks || differ_by_equal_corners(self.marks, marks, self.orders)
    }

    /// Returns why the tiling takes no pictures, or `None` when
    /// [`PolygonTiling::default_arrangement`] has a number of pictures to
    /// search.
    ///
    /// Use this to tell the user why the polygons take plain colours only. It
    /// needs no search. A tiling with one kind of polygon always gives `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_scene::{PictureRefusal, PolygonTiling};
    ///
    /// let domain = FundamentalDomain::build(&"*732".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let polygons = tilings.last().ok_or("no tiling")?;
    /// let refusal = PictureRefusal::TooManyPictures { fewest: 41, most: 12 };
    /// assert_eq!(polygons.picture_refusal(), Some(refusal));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn picture_refusal(&self) -> Option<PictureRefusal> {
        if self.indices().next().is_some() {
            return None;
        }
        let fewest = Pictures::unchecked(&self.face, self.face.index()).count();
        let most = MOST_DEFAULT_COLOURS.into();
        Some(if fewest > most {
            PictureRefusal::TooManyPictures { fewest, most }
        } else {
            PictureRefusal::TooManySides
        })
    }

    /// Returns whether [`PolygonTiling::default_arrangement`] has any number of
    /// pictures to search.
    ///
    /// Use this to decide whether to offer pictures and to start a search.
    /// [`PolygonTiling::picture_refusal`] gives the reason when it is false.
    #[must_use]
    pub fn takes_pictures(&self) -> bool {
        self.picture_refusal().is_none()
    }

    fn indices(&self) -> impl Iterator<Item = u32> {
        let indices = arrangement_indices(&self.face, IndexLimit::MAX).into_iter();
        indices.filter(|&index| {
            is_within_limit(index)
                && Pictures::unchecked(&self.face, index).count() <= MOST_DEFAULT_COLOURS.into()
        })
    }

    /// Returns the number of pictures that the arrangement with the given id
    /// needs on the tiling.
    ///
    /// Use this to find a stored arrangement again: search the arrangements
    /// with this number through [`PolygonTiling::arrangements`], and give the
    /// result to [`find_by_table`](crate::find_by_table). The id only counts
    /// here, so it can come from an untrusted file, and an arrangement with
    /// this id need not exist.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::{ColouringId, SearchBudget};
    /// use escher_scene::{PolygonTiling, find_by_table, table_entries};
    ///
    /// let domain = FundamentalDomain::build(&"*632".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let hexagons = tilings.first().ok_or("no tiling")?;
    /// let chosen = hexagons.default_arrangement(SearchBudget::DEFAULT)?;
    /// let stored = (chosen.id(), table_entries(chosen.colouring()));
    ///
    /// let pictures = hexagons.pictures_with(stored.0)?;
    /// let found = hexagons.arrangements(pictures, SearchBudget::DEFAULT)?;
    /// assert_eq!(find_by_table(&found, &stored.1), Some(chosen.colouring()));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::TooFewDefaultColours`] when the number is above
    ///   [`MOST_DEFAULT_COLOURS`],
    /// - [`ErrorKind::Library`] when the tiling has one kind of polygon and the
    ///   number in the id is above [`IndexLimit::MAX`].
    pub fn pictures_with(&self, id: ColouringId) -> Result<u32> {
        let pictures = picture_count(&self.face, id)?;
        default_colours(pictures).map(|_| pictures)
    }

    /// Returns the numbers of pictures that the arrangements of the tiling can
    /// need, in increasing order and at most [`MOST_DEFAULT_COLOURS`].
    ///
    /// Use this to offer the numbers to the user before any search. A number
    /// in the list can still have no arrangement, which only
    /// [`PolygonTiling::arrangements`] tells. The list is empty when
    /// [`PolygonTiling::takes_pictures`] is false.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_scene::PolygonTiling;
    ///
    /// let domain = FundamentalDomain::build(&"*632".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let polygons = tilings.iter().find(|tiling| tiling.to_string() == "001");
    /// let polygons = polygons.ok_or("no tiling")?;
    /// assert_eq!(polygons.picture_counts(), [3, 6, 9, 12]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn picture_counts(&self) -> Vec<u32> {
        self.indices()
            .map(|index| Pictures::unchecked(&self.face, index).count())
            .collect()
    }

    /// Searches the arrangements with `pictures` pictures, with at most
    /// `budget`.
    ///
    /// Use this to list the arrangements for the user, and
    /// [`PolygonTiling::arrangement`] to draw one of them. A search that stops
    /// at a limit is not an error here: check
    /// [`ColouringsOfIndex::is_complete`] before you claim that the list holds
    /// every arrangement. With [`SearchBudget::DEFAULT`], a search can take
    /// seconds.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::SearchBudget;
    /// use escher_render::{Colour, Paint};
    /// use escher_scene::PolygonTiling;
    ///
    /// let domain = FundamentalDomain::build(&"*632".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let hexagons = tilings.first().ok_or("no tiling")?;
    /// let found = hexagons.arrangements(1, SearchBudget::DEFAULT)?;
    /// assert!(found.is_complete());
    /// assert_eq!(found.list().len(), 7);
    /// for arrangement in found.list() {
    ///     let arrangement = hexagons.arrangement(arrangement.clone())?;
    ///     assert!(arrangement.fill(vec![Paint::Solid(Colour::WHITE)]).is_ok());
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::InvalidPictureCount`] when `pictures` is not in
    ///   [`PolygonTiling::picture_counts`],
    /// - [`ErrorKind::Library`] when the search fails.
    pub fn arrangements(&self, pictures: u32, budget: SearchBudget) -> Result<ColouringsOfIndex> {
        let index = self
            .indices()
            .find(|&index| Pictures::unchecked(&self.face, index).count() == pictures)
            .ok_or_else(|| {
                Error::new(SEARCH_CHOICES, ErrorKind::InvalidPictureCount { pictures })
            })?;
        arrangements_of_index(&self.face, index, budget)
    }

    /// Returns the arrangement that [`PolygonTiling::arrangements`] found, ready
    /// to put pictures on the polygons.
    ///
    /// Use it after the user has picked one entry of that list. An arrangement
    /// puts one of its pictures on every polygon, turned or mirrored. Use
    /// [`PolygonTiling::default_arrangement`] when the user has picked none.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind [`ErrorKind::Library`] when
    /// [`WholeFace::edges`] rejects `found`, because it is no arrangement of
    /// this tiling.
    pub fn arrangement(&self, found: Colouring) -> Result<PolygonArrangement> {
        PolygonArrangement::new(TAKE_ARRANGEMENT, &self.face, found)
    }

    /// Finds the arrangement to use when the user has chosen none.
    ///
    /// An arrangement puts one of its pictures on every polygon, turned or
    /// mirrored, and gives each kind of polygon its own pictures. The default
    /// needs as few pictures as possible, and at most
    /// [`MOST_DEFAULT_COLOURS`]. Among the arrangements with that number, it is
    /// the first by id in which every neighbour of a picture is turned and none
    /// is mirrored, or the first by id when each has a mirrored neighbour.
    ///
    /// The function searches the arrangements with the smallest number of
    /// pictures, then with the next, and so on, and each of these searches
    /// takes at most `budget`. With [`SearchBudget::DEFAULT`], a search can
    /// take seconds, so call this on a background thread in a program with a
    /// window. It runs no search when [`PolygonTiling::takes_pictures`] is
    /// false.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::NoArrangement`] when every search is complete and none
    ///   finds an arrangement, or when there is no number of pictures to
    ///   search,
    /// - [`ErrorKind::DefaultArrangementSearchStopped`] when a search stops at
    ///   a limit, because it is then not known how many pictures the default
    ///   needs,
    /// - [`ErrorKind::Library`] when the search fails or [`WholeFace::edges`]
    ///   rejects an arrangement.
    pub fn default_arrangement(&self, budget: SearchBudget) -> Result<PolygonArrangement> {
        let search = |index| arrangements_of_index(&self.face, index, budget);
        let found = first_arrangement(&self.face, self.indices(), search)?;
        PolygonArrangement::new(CHOOSE_ARRANGEMENT, &self.face, found)
    }
}

impl fmt::Display for PolygonTiling {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let [kind] = self.kinds() {
            let [first, second, _] = self.orders;
            let meeting = if kind.corner() == 0 { second } else { first };
            return write!(formatter, "{{{},{meeting}}}", kind.sides());
        }
        for mark in self.marks {
            write!(formatter, "{}", u8::from(mark))?;
        }
        Ok(())
    }
}

/// The reason why the polygons of a tiling take no pictures, which
/// [`PolygonTiling::picture_refusal`] returns.
///
/// Use this to explain to the user, in the terms of the program, why the
/// polygons take plain colours only.
#[expect(
    clippy::exhaustive_enums,
    reason = "a program that explains the refusal needs a text for each reason, so a new reason must stop its build"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PictureRefusal {
    /// Every arrangement needs more pictures than there are default colours.
    TooManyPictures {
        /// The smallest number of pictures that an arrangement can have.
        fewest: u32,
        /// The largest number of pictures that the search accepts, which is
        /// [`MOST_DEFAULT_COLOURS`].
        most: u32,
    },
    /// The polygons have so many sides that the index of every arrangement is
    /// above [`ColouringId::MAX_ARRANGEMENT_INDEX`].
    TooManySides,
}

/// An arrangement of pictures on the polygons of a tiling, which
/// [`PolygonTiling::default_arrangement`] or [`PolygonTiling::arrangement`]
/// returns.
///
/// Use this to put pictures on the polygons. It keeps the result of the
/// search, so a program can build a new fill after each change of a picture
/// without another search.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_render::Paint;
/// use escher_scene::{PolygonTiling, default_colours};
///
/// let domain = FundamentalDomain::build(&"*732".parse()?)?;
/// let tilings = PolygonTiling::all(&domain)?;
/// let triangles = tilings.get(1).ok_or("no tiling")?;
/// let arrangement = triangles.default_arrangement(SearchBudget::DEFAULT)?;
/// assert_eq!(arrangement.id().to_string(), "18a");
/// let pictures = arrangement.pictures();
/// let list = pictures.list();
/// let names: Vec<&str> = list.iter().map(|picture| picture.name()).collect();
/// assert_eq!(names, ["A", "B", "C"]);
/// let paints = default_colours(pictures.count())?
///     .into_iter()
///     .map(Paint::Solid)
///     .collect();
/// assert!(arrangement.fill(paints).is_ok());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct PolygonArrangement {
    face: WholeFace,
    arrangement: Colouring,
    is_mirrored: bool,
}

impl PolygonArrangement {
    fn new(operation: &'static str, face: &WholeFace, arrangement: Colouring) -> Result<Self> {
        let is_mirrored = has_mirrored_neighbour(operation, face, &arrangement)?;
        Ok(Self {
            face: face.clone(),
            arrangement,
            is_mirrored,
        })
    }

    /// Returns whether some picture of the arrangement has a mirrored picture
    /// across one of its edges.
    ///
    /// Use this to mark such arrangements for the user, because lettering and
    /// figures look wrong in a mirror image.
    #[must_use]
    pub fn has_mirrored_neighbour(&self) -> bool {
        self.is_mirrored
    }

    /// Returns the id of the arrangement, such as `18a`.
    #[must_use]
    pub fn id(&self) -> ColouringId {
        self.arrangement.id()
    }

    /// Returns the pictures that the arrangement needs.
    #[must_use]
    pub fn pictures(&self) -> Pictures {
        Pictures::unchecked(&self.face, self.arrangement.colours())
    }

    /// Returns the colouring of the group of the tiling that says which
    /// picture each polygon shows.
    ///
    /// Use this with [`table_entries`](crate::table_entries) to store the
    /// arrangement.
    #[must_use]
    pub fn colouring(&self) -> &Colouring {
        &self.arrangement
    }

    /// Returns the fill that puts a paint on every polygon, with one paint for
    /// each picture in the order of [`Pictures::list`].
    ///
    /// Use this to draw the pictures on the domain of the tiling. It runs no
    /// search.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::PaintCount`] when the number of paints is not the number
    ///   of pictures,
    /// - [`ErrorKind::Library`] when
    ///   [`WholeFaceFill::new`](escher_render::WholeFaceFill::new) rejects the
    ///   paints.
    pub fn fill(&self, paints: Vec<Paint>) -> Result<Fill> {
        let pictures = self.pictures().count();
        picture_fill(FILL, self.face.clone(), pictures, paints, |_| {
            Ok(self.arrangement.clone())
        })
    }
}

fn differ_by_equal_corners(one: [bool; 3], other: [bool; 3], orders: [u32; 3]) -> bool {
    [(0, 1), (0, 2), (1, 2)].into_iter().any(|(first, second)| {
        let mut exchanged = one;
        exchanged.swap(first, second);
        exchanged == other && orders[first] == orders[second]
    })
}

fn face(domain: &FundamentalDomain, marks: [bool; 3]) -> Result<Option<WholeFace>> {
    match build_whole_face(domain, marks) {
        Ok(face) => Ok(Some(face)),
        Err(error) if error.kind() == escher_render::ErrorKind::InvalidOption => Ok(None),
        Err(error) => Err(Error::library(LIST_TILINGS, error)),
    }
}

fn first_arrangement(
    face: &WholeFace,
    indices: impl Iterator<Item = u32>,
    search: impl Fn(u32) -> Result<ColouringsOfIndex>,
) -> Result<Colouring> {
    let mut max_pictures = 0;
    for index in indices {
        let found = search(index)?;
        let pictures = Pictures::unchecked(face, index).count();
        if !found.is_complete() {
            return Err(Error::new(
                CHOOSE_ARRANGEMENT,
                ErrorKind::DefaultArrangementSearchStopped { pictures },
            ));
        }
        if let Some(arrangement) = preferred(face, found.list())? {
            return Ok(arrangement.clone());
        }
        max_pictures = pictures;
    }
    Err(Error::new(
        CHOOSE_ARRANGEMENT,
        ErrorKind::NoArrangement { max_pictures },
    ))
}

fn has_mirrored_neighbour(
    operation: &'static str,
    face: &WholeFace,
    arrangement: &Colouring,
) -> Result<bool> {
    let edges = face
        .edges(arrangement)
        .map_err(|source| Error::library(operation, source))?;
    Ok(edges.iter().any(|meeting| meeting.mirrored()))
}

fn preferred<'found>(
    face: &WholeFace,
    arrangements: &'found [Colouring],
) -> Result<Option<&'found Colouring>> {
    for arrangement in arrangements {
        if !has_mirrored_neighbour(CHOOSE_ARRANGEMENT, face, arrangement)? {
            return Ok(Some(arrangement));
        }
    }
    Ok(arrangements.first())
}

#[cfg(test)]
mod tests {
    use escher_domain::FundamentalDomain;
    use escher_group::{IndexLimit, SearchBudget, Word, free_classes_of_index};
    use escher_render::WholeFace;
    use escher_signature::Signature;

    use super::{first_arrangement, preferred};
    use crate::{ErrorKind, arrangement_indices, arrangements_of_index, whole_face};

    fn hexagons() -> WholeFace {
        let signature: Signature = "*632".parse().expect("the signature is valid");
        let domain = FundamentalDomain::build(&signature).expect("the signature has a domain");
        whole_face(&domain, [false, true, false]).expect("the tiling is regular")
    }

    #[test]
    fn first_arrangement_tries_every_number_of_pictures_before_it_claims_that_none_exists() {
        let face = hexagons();
        let identity: Word = core::iter::empty().collect();
        let indices = arrangement_indices(&face, IndexLimit::MAX).into_iter();
        let result = first_arrangement(&face, indices, |index| {
            Ok(free_classes_of_index(
                face.presentation(),
                core::slice::from_ref(&identity),
                index,
                SearchBudget::DEFAULT,
            )
            .expect("the search runs"))
        });
        assert_eq!(
            result.map_err(|error| error.kind()).err(),
            Some(ErrorKind::NoArrangement { max_pictures: 5 })
        );
    }

    #[test]
    fn preferred_takes_the_lowest_id_when_every_arrangement_has_a_mirrored_neighbour() {
        let face = hexagons();
        let found = arrangements_of_index(&face, 12, SearchBudget::DEFAULT).expect("it runs");
        let id_from = |start: &str, end: &str| {
            let some: Vec<_> = found
                .list()
                .iter()
                .filter(|arrangement| (start..=end).contains(&&*arrangement.id().to_string()))
                .cloned()
                .collect();
            preferred(&face, &some)
                .expect("the arrangements fit")
                .map(|arrangement| arrangement.id().to_string())
        };
        assert_eq!(id_from("12b", "12c").as_deref(), Some("12b"));
        assert_eq!(id_from("12b", "12g").as_deref(), Some("12d"));
        assert_eq!(id_from("12x", "12y"), None);
    }
}
