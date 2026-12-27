use core::fmt;

use escher_domain::FundamentalDomain;
use escher_group::{Colouring, ColouringId, ColouringsOfIndex, IndexLimit, SearchBudget};
use escher_render::{EdgeMeeting, FaceType, Fill, Paint, WholeFace, WholeFaceFill};

use crate::colour::{MOST_DEFAULT_COLOURS, default_colours};
use crate::error::{Error, ErrorKind, Result};
use crate::faces::{
    BuildFill, Pictures, arranged_fill, arrangement_indices, arrangements_of_index,
    build_whole_face, is_regular, is_searchable, is_valid_arrangement, picture_count, upright_fill,
};
use crate::polygon_colourings::PolygonColourings;

const LIST_TILINGS: &str = "list tilings by polygons";
const SEARCH_CHOICES: &str = "search arrangements to choose from";
const TAKE_ARRANGEMENT: &str = "take arrangement of polygons";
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
/// take plain colours and whole pictures.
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
    /// Every other domain gives an empty list.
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
            tilings.push(Self {
                face,
                marks,
                orders,
            });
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

    /// Returns the upright pictures, one for each kind of polygon.
    ///
    /// Use this for the pictures to offer when the user has chosen no
    /// arrangement, and [`PolygonTiling::upright_fill`] to draw them. Every
    /// tiling takes them.
    #[must_use]
    pub fn upright_pictures(&self) -> Pictures {
        Pictures::upright(&self.face)
    }

    /// Returns the fill that shows one picture on all polygons of a kind,
    /// never mirrored and turned as near to upright as the polygons allow.
    ///
    /// Use this when the user has chosen no arrangement. It runs no search. The
    /// paints follow the order of [`Pictures::list`] of
    /// [`PolygonTiling::upright_pictures`].
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_render::{Colour, Paint};
    /// use escher_scene::PolygonTiling;
    ///
    /// let domain = FundamentalDomain::build(&"*732".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let heptagons = tilings.first().ok_or("no tiling")?;
    /// assert_eq!(heptagons.upright_pictures().count(), 1);
    /// assert!(heptagons.upright_fill(vec![Paint::Solid(Colour::WHITE)]).is_ok());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind [`ErrorKind::PaintCount`] when the number
    /// of paints is not the number of kinds.
    pub fn upright_fill(&self, paints: Vec<Paint>) -> Result<Fill> {
        upright_fill(FILL, self.face.clone(), paints)
    }

    fn indices(&self) -> impl Iterator<Item = u32> {
        let indices = arrangement_indices(&self.face, IndexLimit::MAX).into_iter();
        indices.filter(|&index| {
            is_searchable(&self.face, index)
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
    /// let colourings = hexagons.colourings(3, SearchBudget::DEFAULT)?;
    /// let chosen = colourings.list().first().ok_or("no colouring")?;
    /// let chosen = &chosen.turnings()[0];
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
        let pictures = picture_count(&self.face, id.into())?;
        default_colours(pictures).map(|_| pictures)
    }

    /// Returns the numbers of pictures that a user can choose for the tiling,
    /// in increasing order.
    ///
    /// Use this to offer the numbers before any search. The first is the
    /// number of kinds of polygon, which the
    /// [upright pictures](PolygonTiling::upright_pictures) need. The others
    /// are at most [`MOST_DEFAULT_COLOURS`], and each can turn out to have no
    /// colouring, which only [`PolygonTiling::colourings`] tells.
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
    /// assert_eq!(polygons.picture_counts(), [2, 3, 6, 9, 12]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn picture_counts(&self) -> Vec<u32> {
        let kinds = self.upright_pictures().count();
        let further = self
            .indices()
            .map(|index| Pictures::unchecked(&self.face, index).count())
            .filter(|&count| count > kinds);
        core::iter::once(kinds).chain(further).collect()
    }

    /// Searches the colourings of the polygons with `pictures` pictures, with
    /// at most `budget`.
    ///
    /// Use this to list the choices for the user. The colourings come from the
    /// [valid](crate::is_valid_arrangement) arrangements, and those that differ
    /// only in how the pictures are turned or mirrored count as one. The list
    /// is empty when there is none. For as many pictures as there are kinds of
    /// polygon, it holds at most one colouring, which looks like that of the
    /// [upright pictures](PolygonTiling::upright_pictures). With
    /// [`SearchBudget::DEFAULT`], a search can take seconds.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::SearchBudget;
    /// use escher_scene::PolygonTiling;
    ///
    /// let domain = FundamentalDomain::build(&"*632".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let hexagons = tilings.first().ok_or("no tiling")?;
    /// let found = hexagons.colourings(3, SearchBudget::DEFAULT)?;
    /// assert!(found.is_complete());
    /// assert_eq!(found.list().len(), 1);
    /// assert_eq!(found.list()[0].turnings().len(), 2);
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
    pub fn colourings(&self, pictures: u32, budget: SearchBudget) -> Result<PolygonColourings> {
        let is_upright = pictures == self.upright_pictures().count();
        if is_upright && self.index_with(pictures).is_none() {
            return Ok(PolygonColourings::none());
        }
        self.colourings_among(&self.arrangements(pictures, budget)?)
    }

    /// Returns the colourings that the arrangements of a finished search give
    /// the polygons, as [`PolygonTiling::colourings`] does.
    ///
    /// Use this when the program also needs the arrangements themselves, such
    /// as to find a stored one that is not valid, so that one search serves
    /// both.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::SearchBudget;
    /// use escher_scene::PolygonTiling;
    ///
    /// let domain = FundamentalDomain::build(&"*632".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let hexagons = tilings.first().ok_or("no tiling")?;
    /// let found = hexagons.arrangements(3, SearchBudget::DEFAULT)?;
    /// let colourings = hexagons.colourings_among(&found)?;
    /// assert_eq!((found.list().len(), colourings.list().len()), (14, 1));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind [`ErrorKind::Library`] when
    /// [`WholeFace::edges`] rejects an arrangement, because it is none of this
    /// tiling.
    pub fn colourings_among(&self, found: &ColouringsOfIndex) -> Result<PolygonColourings> {
        let mut valid = Vec::new();
        for arrangement in found.list() {
            let arrangement = self.arrangement(arrangement.clone())?;
            if arrangement.is_valid() {
                valid.push(arrangement);
            }
        }
        Ok(PolygonColourings::of(valid, found.is_complete()))
    }

    /// Searches the arrangements with `pictures` pictures, with at most
    /// `budget`.
    ///
    /// Use this to find a stored arrangement again, valid or not, and
    /// [`PolygonTiling::arrangement`] to draw it. To list choices for the user,
    /// use [`PolygonTiling::colourings`]. A search that stops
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
    /// - [`ErrorKind::InvalidPictureCount`] when no index that can be searched
    ///   gives `pictures` pictures, which are more than
    ///   [`MOST_DEFAULT_COLOURS`] or not in [`PolygonTiling::picture_counts`],
    ///   or which only the upright pictures have,
    /// - [`ErrorKind::Library`] when the search fails.
    pub fn arrangements(&self, pictures: u32, budget: SearchBudget) -> Result<ColouringsOfIndex> {
        let index = self.index_with(pictures).ok_or_else(|| {
            Error::new(SEARCH_CHOICES, ErrorKind::InvalidPictureCount { pictures })
        })?;
        arrangements_of_index(&self.face, index, budget)
    }

    fn index_with(&self, pictures: u32) -> Option<u32> {
        self.indices()
            .find(|&index| Pictures::unchecked(&self.face, index).count() == pictures)
    }

    /// Returns the arrangement that [`PolygonTiling::arrangements`] found, ready
    /// to put pictures on the polygons.
    ///
    /// Use it for a stored arrangement that
    /// [`find_by_table`](crate::find_by_table) found in that list. An
    /// arrangement puts one of its pictures on every polygon, turned or
    /// mirrored.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind [`ErrorKind::Library`] when
    /// [`WholeFace::edges`] rejects `found`, because it is no arrangement of
    /// this tiling.
    pub fn arrangement(&self, found: Colouring) -> Result<PolygonArrangement> {
        PolygonArrangement::new(&self.face, found)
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

/// An arrangement of pictures on the polygons of a tiling, which
/// [`PolygonTiling::colourings`] or [`PolygonTiling::arrangement`] returns.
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
/// let found = triangles.arrangements(3, SearchBudget::DEFAULT)?;
/// let arrangement = triangles.arrangement(found.list()[0].clone())?;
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
    edges: Vec<EdgeMeeting>,
}

impl PolygonArrangement {
    fn new(face: &WholeFace, arrangement: Colouring) -> Result<Self> {
        let edges = face
            .edges(&arrangement)
            .map_err(|source| Error::library(TAKE_ARRANGEMENT, source))?;
        Ok(Self {
            face: face.clone(),
            arrangement,
            edges,
        })
    }

    /// Returns whether a program may list the arrangement for its user, as
    /// [`is_valid_arrangement`](crate::is_valid_arrangement) says.
    ///
    /// Use this to tell the user that a stored arrangement is not in the list
    /// of choices.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        is_valid_arrangement(&self.face, &self.arrangement, &self.edges)
    }

    pub(crate) const fn face(&self) -> &WholeFace {
        &self.face
    }

    /// Returns whether some picture of the arrangement has a mirrored picture
    /// across one of its edges.
    ///
    /// Use this to mark such arrangements for the user, because lettering and
    /// figures look wrong in a mirror image.
    #[must_use]
    pub fn has_mirrored_neighbour(&self) -> bool {
        self.edges.iter().any(|meeting| meeting.mirrored())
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
        self.built(WholeFaceFill::new, paints)
    }

    /// Returns the fill that puts the same paints on the same polygons as
    /// [`PolygonArrangement::fill`], but never mirrored and turned as near to
    /// upright as the polygons allow.
    ///
    /// Use this for pictures that are easy to read. It runs no search. The
    /// edges of neighbouring pictures do not match in general.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::SearchBudget;
    /// use escher_render::{Colour, Paint};
    /// use escher_scene::PolygonTiling;
    ///
    /// let domain = FundamentalDomain::build(&"*442".parse()?)?;
    /// let tilings = PolygonTiling::all(&domain)?;
    /// let squares = tilings.first().ok_or("no tiling")?;
    /// let found = squares.colourings(2, SearchBudget::DEFAULT)?;
    /// let chessboard = &found.list().first().ok_or("no colouring")?.turnings()[0];
    /// let paints = vec![Paint::Solid(Colour::BLACK), Paint::Solid(Colour::WHITE)];
    /// assert!(chessboard.upright_fill(paints).is_ok());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the errors of [`PolygonArrangement::fill`].
    pub fn upright_fill(&self, paints: Vec<Paint>) -> Result<Fill> {
        self.built(WholeFaceFill::upright_in, paints)
    }

    fn built(&self, build: BuildFill, paints: Vec<Paint>) -> Result<Fill> {
        let (face, arrangement) = (self.face.clone(), self.arrangement.clone());
        arranged_fill(FILL, build, face, arrangement, paints)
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
