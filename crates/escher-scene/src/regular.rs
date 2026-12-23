use core::fmt;

use escher_domain::FundamentalDomain;
use escher_group::{Colouring, ColouringId, ColouringsOfIndex, IndexLimit, SearchBudget};
use escher_render::{Fill, Paint, WholeFace};

use crate::error::{Error, ErrorKind, Result};
use crate::faces::{
    Pictures, arrangement_indices, arrangements_of_index, build_whole_face, is_regular,
    picture_fill,
};

const LIST_TILINGS: &str = "list regular tilings";
const CHOOSE_ARRANGEMENT: &str = "choose default arrangement";
const FILL: &str = "build picture fill of regular tiling";

const FACES: [bool; 3] = [false, true, false];
const DUAL_FACES: [bool; 3] = [true, false, false];

/// A tiling by equal regular polygons whose polygons can take whole pictures.
///
/// Use this to offer the polygons as the shapes to fill, in place of the
/// copies of the domain that make them up. [`RegularTiling::all`] lists the
/// tilings of a domain. The [`Display`](fmt::Display) text is the usual name
/// `{p,q}`, such as `{7,3}` for polygons with 7 sides of which 3 meet at each
/// vertex. The dual of `{p,q}` is `{q,p}`, the tiling whose polygons are
/// centred on the vertices of the first.
///
/// The value holds no reference to the domain, so a program can move it to
/// another thread and search there.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_scene::RegularTiling;
///
/// let domain = FundamentalDomain::build(&"*732".parse()?)?;
/// let tilings = RegularTiling::all(&domain)?;
/// let names: Vec<String> = tilings.iter().map(ToString::to_string).collect();
/// assert_eq!(names, ["{7,3}", "{3,7}"]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct RegularTiling {
    face: WholeFace,
    marks: [bool; 3],
    meeting: u32,
}

impl RegularTiling {
    /// Returns the regular tilings of `domain` whose polygons can take whole
    /// pictures.
    ///
    /// Only the domain of a signature `*pq2` with `p >= q >= 3`, a triangle
    /// of mirrors, has any: `{p,q}`, and after it `{q,p}` when `p` and `q`
    /// differ. A tiling whose polygons have more than 32 sides is left out,
    /// because one picture on such a polygon needs a search above
    /// [`IndexLimit::MAX`]. Every other domain gives an empty list.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind [`ErrorKind::Library`] when
    /// [`Wythoff::new`](escher_render::Wythoff::new) cannot compute the
    /// polygons of a triangle of mirrors.
    pub fn all(domain: &FundamentalDomain) -> Result<Vec<Self>> {
        let (Some(faces), Some(dual)) = (
            regular_face(domain, FACES)?,
            regular_face(domain, DUAL_FACES)?,
        ) else {
            return Ok(Vec::new());
        };
        let (p, q) = (faces.index() / 2, dual.index() / 2);
        let mut tilings = vec![Self {
            face: faces,
            marks: FACES,
            meeting: q,
        }];
        if p != q {
            tilings.push(Self {
                face: dual,
                marks: DUAL_FACES,
                meeting: p,
            });
        }
        tilings.retain(|tiling| tiling.face.index() <= IndexLimit::MAX.get());
        Ok(tilings)
    }

    /// Returns the number of sides of a polygon, from 3 to 32.
    #[must_use]
    pub fn sides(&self) -> u32 {
        self.face.index() / 2
    }

    /// Returns the marks that give the polygons in
    /// [`Wythoff::new`](escher_render::Wythoff::new), which tell the tiling
    /// `{p,q}` of a signature `*pq2` from its dual `{q,p}`, the tiling whose
    /// polygons are centred on the vertices of the first.
    ///
    /// Use this to draw the polygons in one colour with
    /// [`wythoff_fill`](crate::wythoff_fill), which needs no search, and to
    /// find the tiling with the same marks on another domain.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_render::{Colour, Wythoff};
    /// use escher_scene::{RegularTiling, wythoff_fill};
    ///
    /// let domain = FundamentalDomain::build(&"*732".parse()?)?;
    /// for tiling in RegularTiling::all(&domain)? {
    ///     let polygons = Wythoff::new(&domain, tiling.marks())?;
    ///     assert!(wythoff_fill(polygons, vec![Colour::WHITE]).is_ok());
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn marks(&self) -> [bool; 3] {
        self.marks
    }

    /// Finds the arrangement to use when the user has chosen none.
    ///
    /// An arrangement puts one of its pictures on every polygon, turned or
    /// mirrored. The default needs as few pictures as possible. Among the
    /// arrangements with that number, it is the first by id in which every
    /// neighbour of a picture is turned and none is mirrored, or the first by
    /// id when each has a mirrored neighbour.
    ///
    /// The function searches the arrangements with 1 picture, then with 2, and
    /// so on, and each of these searches takes at most `budget`. With
    /// [`SearchBudget::DEFAULT`], a search can take seconds, so call this on a
    /// background thread in a program with a window.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::NoArrangement`] when every search is complete and none
    ///   finds an arrangement,
    /// - [`ErrorKind::DefaultArrangementSearchStopped`] when a search stops at
    ///   a limit, because it is then not known how many pictures the default
    ///   needs,
    /// - [`ErrorKind::Library`] when the search fails or [`WholeFace::edges`]
    ///   rejects an arrangement.
    pub fn default_arrangement(&self, budget: SearchBudget) -> Result<DefaultArrangement> {
        let search = |index| arrangements_of_index(&self.face, index, budget);
        Ok(DefaultArrangement {
            arrangement: first_arrangement(&self.face, search)?,
            face: self.face.clone(),
        })
    }
}

impl fmt::Display for RegularTiling {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{{{},{}}}", self.sides(), self.meeting)
    }
}

/// The arrangement of pictures to use when the user has chosen none, which
/// [`RegularTiling::default_arrangement`] finds.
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
/// use escher_scene::{RegularTiling, default_colours};
///
/// let domain = FundamentalDomain::build(&"*732".parse()?)?;
/// let tilings = RegularTiling::all(&domain)?;
/// let triangles = tilings.last().ok_or("no tiling")?;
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
pub struct DefaultArrangement {
    face: WholeFace,
    arrangement: Colouring,
}

impl DefaultArrangement {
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

fn regular_face(domain: &FundamentalDomain, marks: [bool; 3]) -> Result<Option<WholeFace>> {
    match build_whole_face(domain, marks) {
        Ok(face) => Ok(Some(face).filter(is_regular)),
        Err(error) if error.kind() == escher_render::ErrorKind::InvalidOption => Ok(None),
        Err(error) => Err(Error::library(LIST_TILINGS, error)),
    }
}

fn first_arrangement(
    face: &WholeFace,
    search: impl Fn(u32) -> Result<ColouringsOfIndex>,
) -> Result<Colouring> {
    let mut max_pictures = 0;
    for index in arrangement_indices(face, IndexLimit::MAX) {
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

fn preferred<'found>(
    face: &WholeFace,
    arrangements: &'found [Colouring],
) -> Result<Option<&'found Colouring>> {
    for arrangement in arrangements {
        let edges = face
            .edges(arrangement)
            .map_err(|source| Error::library(CHOOSE_ARRANGEMENT, source))?;
        if !edges.iter().any(|meeting| meeting.mirrored()) {
            return Ok(Some(arrangement));
        }
    }
    Ok(arrangements.first())
}

#[cfg(test)]
mod tests {
    use escher_domain::FundamentalDomain;
    use escher_group::{SearchBudget, Word, free_classes_of_index};
    use escher_render::WholeFace;
    use escher_signature::Signature;

    use super::{first_arrangement, preferred};
    use crate::{ErrorKind, arrangements_of_index, whole_face};

    fn hexagons() -> WholeFace {
        let signature: Signature = "*632".parse().expect("the signature is valid");
        let domain = FundamentalDomain::build(&signature).expect("the signature has a domain");
        whole_face(&domain, [false, true, false]).expect("the tiling is regular")
    }

    #[test]
    fn first_arrangement_tries_every_number_of_pictures_before_it_claims_that_none_exists() {
        let face = hexagons();
        let identity: Word = core::iter::empty().collect();
        let result = first_arrangement(&face, |index| {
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
