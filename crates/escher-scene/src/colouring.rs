use core::fmt;

use escher_domain::{FundamentalDomain, Orientation};
use escher_group::{
    Colouring, ColouringId, ColouringSet, ColouringsOfIndex, IndexLimit, SearchBudget,
    colourings_of_index,
};
use escher_render::{Colour, CosetFill, Fill, Paint};

use crate::error::{Error, ErrorKind, Result, check_paint_count};

/// The set of colourings that Escher lists, and in which it looks up a
/// [`ColouringId`]: one valid colouring for each conjugacy class of subgroups.
///
/// Use this set for every search whose ids a user can choose from. An id is a
/// rank in the results of a search, so a program that searches another set
/// can give one id to two colourings. In a valid colouring, no two
/// neighbouring tiles share a colour. Two colourings are in one conjugacy
/// class when a symmetry of the tiling carries one to the other.
pub const COLOURING_SET: ColouringSet = ColouringSet::ValidClasses;

const LIST_COLOURINGS: &str = "list colourings";
const DEFAULT_COLOURING: &str = "choose default colouring";
const RESOLVE_COLOURING: &str = "find colouring";
const FILL: &str = "build fill of tiles";

/// A colouring as a user names it, before a search finds it.
///
/// The [`Display`](fmt::Display) text is `one`, `parity`, or the text of the
/// id. The enum is `#[non_exhaustive]`, so a `match` on it needs a wildcard
/// arm.
///
/// # Examples
///
/// ```
/// use escher_scene::ColouringChoice;
///
/// let choice = ColouringChoice::Id("4a".parse()?);
/// assert_eq!((choice.colours(), choice.to_string()), (4, "4a".to_owned()));
/// assert_eq!(ColouringChoice::Parity.colours(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColouringChoice {
    /// One colour for every tile, which every signature has.
    One,
    /// The colouring with two colours in which no two neighbouring tiles share
    /// a colour. Some signatures have none.
    Parity,
    /// The colouring of [`COLOURING_SET`] with this id. The id `1a` names the
    /// same colouring as [`ColouringChoice::One`] on every signature.
    Id(ColouringId),
}

impl ColouringChoice {
    /// Returns the number of colours of the colouring, which is known without
    /// a search.
    #[must_use]
    pub fn colours(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Parity => 2,
            Self::Id(id) => id.colours(),
        }
    }

    fn is_one(self) -> bool {
        match self {
            Self::One => true,
            Self::Parity => false,
            Self::Id(id) => (id.colours(), id.ordinal()) == (1, 1),
        }
    }
}

impl fmt::Display for ColouringChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::One => formatter.write_str("one"),
            Self::Parity => formatter.write_str("parity"),
            Self::Id(id) => fmt::Display::fmt(id, formatter),
        }
    }
}

/// The colouring to draw: the choice of the user or the default of the
/// domain.
///
/// Use this to colour the tiles of a domain in two steps. The first step
/// makes this value, from a [`ColouringChoice`] of the user with `From` or
/// with [`ChosenColouring::default_for`]. The number of colours is then known,
/// so the program can check or complete the paints. The second step,
/// [`ChosenColouring::fill`] or [`ChosenColouring::resolve`], can run a long
/// search.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_scene::{ChosenColouring, ColouringChoice};
///
/// let domain = FundamentalDomain::build(&"442".parse()?)?;
/// let chosen = ChosenColouring::from(ColouringChoice::Id("2a".parse()?));
/// assert_eq!(chosen.choice().colours(), 2);
/// let colouring = chosen.resolve(&domain, SearchBudget::DEFAULT)?;
/// assert_eq!(colouring.id().to_string(), "2a");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct ChosenColouring {
    choice: ColouringChoice,
    found: Option<Colouring>,
}

impl From<ColouringChoice> for ChosenColouring {
    fn from(choice: ColouringChoice) -> Self {
        Self {
            choice,
            found: None,
        }
    }
}

impl From<Colouring> for ChosenColouring {
    /// Takes a colouring that a search of the domain has already found, such
    /// as one of [`colourings_with`], so that [`fill`](Self::fill) and
    /// [`resolve`](Self::resolve) need no search on that domain. The
    /// [`choice`](Self::choice) is the id of the colouring.
    fn from(found: Colouring) -> Self {
        Self {
            choice: ColouringChoice::Id(found.id()),
            found: Some(found),
        }
    }
}

impl ChosenColouring {
    /// Returns the default colouring of `domain`: [`ColouringChoice::Parity`]
    /// where it exists, and [`ColouringChoice::One`] otherwise.
    ///
    /// Use this when the user has chosen no colouring. A domain whose sides
    /// all reverse orientation, such as a triangle of mirrors, needs no
    /// search. For any other domain, the search takes at most `budget`, and
    /// the value keeps the colouring that it finds, so that
    /// [`fill`](Self::fill) and [`resolve`](Self::resolve) do not search
    /// again. Call those with the same domain.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::SearchBudget;
    /// use escher_scene::{ChosenColouring, ColouringChoice};
    ///
    /// let choice = |signature: &str| -> Result<_, Box<dyn std::error::Error>> {
    ///     let domain = FundamentalDomain::build(&signature.parse()?)?;
    ///     Ok(ChosenColouring::default_for(&domain, SearchBudget::DEFAULT)?.choice())
    /// };
    /// assert_eq!(choice("*632")?, ColouringChoice::Parity);
    /// assert_eq!(choice("632")?, ColouringChoice::One);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::ColouringSearchStopped`] when the search stops at a
    ///   limit, because it is then not known whether the domain has the
    ///   colouring with two colours,
    /// - [`ErrorKind::Library`] when [`FundamentalDomain::side_presentation`] or
    ///   the search fails.
    pub fn default_for(domain: &FundamentalDomain, budget: SearchBudget) -> Result<Self> {
        let choice = ColouringChoice::Parity;
        if is_all_reversing(domain) {
            return Ok(Self::from(choice));
        }
        let found = search(DEFAULT_COLOURING, domain, COLOURING_SET, 2, budget)?;
        match found.list().first() {
            Some(colouring) => Ok(Self {
                choice,
                found: Some(colouring.clone()),
            }),
            None if found.is_complete() => Ok(Self::from(ColouringChoice::One)),
            None => Err(Error::new(
                DEFAULT_COLOURING,
                ErrorKind::ColouringSearchStopped { colouring: choice },
            )),
        }
    }

    /// Returns the choice that this value holds.
    #[must_use]
    pub fn choice(&self) -> ColouringChoice {
        self.choice
    }

    /// Finds the colouring of the tiles of `domain`.
    ///
    /// Use this when the program needs the [`Colouring`] itself, such as for
    /// [`Masks`](escher_render::Masks). To draw the tiles, use
    /// [`fill`](Self::fill), which avoids the search where it can. The search
    /// takes at most `budget`.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::MissingColouring`] when the signature does not have the
    ///   colouring,
    /// - [`ErrorKind::ColouringSearchStopped`] when the search stops at a
    ///   limit before it finds the colouring,
    /// - [`ErrorKind::Library`] when the number of colours is above
    ///   [`IndexLimit::MAX`], or [`FundamentalDomain::side_presentation`] or
    ///   the search fails.
    pub fn resolve(self, domain: &FundamentalDomain, budget: SearchBudget) -> Result<Colouring> {
        if let Some(found) = self.found {
            return Ok(found);
        }
        let choice = self.choice;
        let set = set_for(choice.is_one());
        let found = search(RESOLVE_COLOURING, domain, set, choice.colours(), budget)?;
        let colouring = match choice {
            ColouringChoice::Id(id) => found.find(id),
            ColouringChoice::One | ColouringChoice::Parity => found.list().first(),
        };
        colouring.cloned().ok_or_else(|| {
            Error::new(
                RESOLVE_COLOURING,
                if found.is_complete() {
                    ErrorKind::MissingColouring {
                        colouring: choice,
                        existing: found.list().len(),
                    }
                } else {
                    ErrorKind::ColouringSearchStopped { colouring: choice }
                },
            )
        })
    }

    /// Finds the colouring of the tiles of `domain`, and returns the same
    /// choice with that colouring in it.
    ///
    /// Use this before several calls of [`fill`](Self::fill) with different
    /// paints. A clone of the returned value needs no further search in
    /// [`fill`](Self::fill) and [`resolve`](Self::resolve). Call those with
    /// the same domain. The search takes at most `budget`.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::SearchBudget;
    /// use escher_scene::{ChosenColouring, ColouringChoice};
    ///
    /// let domain = FundamentalDomain::build(&"*732".parse()?)?;
    /// let chosen = ChosenColouring::from(ColouringChoice::Parity)
    ///     .resolved(&domain, SearchBudget::DEFAULT)?;
    /// assert_eq!(chosen.choice(), ColouringChoice::Parity);
    /// let one_step = SearchBudget::new(1)?;
    /// assert_eq!(chosen.resolve(&domain, one_step)?.id().to_string(), "2a");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of the kinds that [`resolve`](Self::resolve)
    /// returns.
    pub fn resolved(self, domain: &FundamentalDomain, budget: SearchBudget) -> Result<Self> {
        let choice = self.choice;
        self.resolve(domain, budget).map(|colouring| Self {
            choice,
            found: Some(colouring),
        })
    }

    /// Returns the fill that draws the tiles of `domain` in this colouring,
    /// with one paint for each colour in the order of the colours.
    ///
    /// Use this to draw the tiles. When every paint is a solid colour, one
    /// colour needs no search on any domain, and
    /// [`ColouringChoice::Parity`] needs none on a domain whose sides all
    /// reverse orientation. Every other case resolves the colouring as
    /// [`resolve`](Self::resolve) does, with a search of at most `budget`.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_group::SearchBudget;
    /// use escher_render::{Colour, Fill, Paint};
    /// use escher_scene::{ChosenColouring, ColouringChoice};
    ///
    /// let domain = FundamentalDomain::build(&"*732".parse()?)?;
    /// let paints = vec![Paint::Solid(Colour::BLACK), Paint::Solid(Colour::WHITE)];
    /// let fill = ChosenColouring::from(ColouringChoice::Parity)
    ///     .fill(&domain, paints, SearchBudget::DEFAULT)?;
    /// assert_eq!(fill, Fill::Parity([Colour::BLACK, Colour::WHITE]));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] of kind
    ///
    /// - [`ErrorKind::PaintCount`] when the number of paints is not the number
    ///   of colours, before any search,
    /// - the kinds that [`resolve`](Self::resolve) returns,
    /// - [`ErrorKind::Library`] when [`CosetFill::new`] rejects the colouring,
    ///   such as one that [`default_for`](Self::default_for) found on another
    ///   domain.
    pub fn fill(
        self,
        domain: &FundamentalDomain,
        paints: Vec<Paint>,
        budget: SearchBudget,
    ) -> Result<Fill> {
        check_paint_count(FILL, self.choice.colours(), paints.len())?;
        match solid_colours(&paints).as_deref() {
            Some(&[colour]) if self.choice.is_one() => return Ok(Fill::One(colour)),
            Some(&[first, second])
                if self.choice == ColouringChoice::Parity && is_all_reversing(domain) =>
            {
                return Ok(Fill::Parity([first, second]));
            }
            _ => {}
        }
        let colouring = self.resolve(domain, budget)?;
        CosetFill::new(domain, colouring, paints)
            .map(Fill::Cosets)
            .map_err(|source| Error::library(FILL, source))
    }
}

fn solid_colours(paints: &[Paint]) -> Option<Vec<Colour>> {
    paints
        .iter()
        .map(|paint| match paint {
            Paint::Solid(colour) => Some(*colour),
            _ => None,
        })
        .collect()
}

fn is_all_reversing(domain: &FundamentalDomain) -> bool {
    let sides = domain.sides();
    !sides.is_empty()
        && sides
            .iter()
            .all(|side| side.orientation() == Orientation::Reversing)
}

/// Returns the colourings of the tiles of `domain` with exactly `colours`
/// colours, in the order of their ids.
///
/// Use this to let a user pick one of all colourings. [`ChosenColouring`]
/// then takes the picked one with `From` and draws it without another search.
/// The result lists the colourings of [`COLOURING_SET`]. With one colour, it
/// lists the colouring that gives every tile that colour, which is
/// [`ColouringChoice::One`]. The search takes at most `budget`. When it stops
/// there, the result is not complete and lists nothing.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_scene::colourings_with;
///
/// let domain = FundamentalDomain::build(&"*442".parse()?)?;
/// let count = |colours| -> escher_scene::Result<usize> {
///     Ok(colourings_with(&domain, colours, SearchBudget::DEFAULT)?.list().len())
/// };
/// assert_eq!([count(1)?, count(2)?, count(3)?, count(4)?], [1, 1, 0, 11]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind [`ErrorKind::Library`] when `colours` is not
/// an [`IndexLimit`], or [`FundamentalDomain::side_presentation`] or the
/// search fails.
pub fn colourings_with(
    domain: &FundamentalDomain,
    colours: u32,
    budget: SearchBudget,
) -> Result<ColouringsOfIndex> {
    search(
        LIST_COLOURINGS,
        domain,
        set_for(colours == 1),
        colours,
        budget,
    )
}

fn set_for(is_one: bool) -> ColouringSet {
    if is_one {
        ColouringSet::All
    } else {
        COLOURING_SET
    }
}

fn search(
    operation: &'static str,
    domain: &FundamentalDomain,
    set: ColouringSet,
    colours: u32,
    budget: SearchBudget,
) -> Result<ColouringsOfIndex> {
    let presentation = domain
        .side_presentation()
        .map_err(|source| Error::library(operation, source))?;
    let colours = IndexLimit::new(colours).map_err(|source| Error::library(operation, source))?;
    colourings_of_index(&presentation, set, colours, budget)
        .map_err(|source| Error::library(operation, source))
}
