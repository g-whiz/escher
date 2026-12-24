use core::fmt;

use escher_group::ColouringId;

use crate::ColouringChoice;

/// A specialized [`Result`](core::result::Result) whose error is [`Error`].
pub type Result<T> = core::result::Result<T, Error>;

/// The reason why a colour, a colouring, an arrangement, or a fill could not
/// be read, found, or built.
///
/// Match on [`Error::kind`] to tell the causes apart and to read the values
/// involved. The [`Display`](fmt::Display) text starts with `cannot ` and
/// names the operation that failed. It ends in the text of the kind, except
/// when an error of another crate is the
/// [`source`](core::error::Error::source) and states the cause.
///
/// # Examples
///
/// ```
/// use escher_scene::{ErrorKind, parse_colour};
///
/// let error = parse_colour("red").err();
/// assert_eq!(error.as_ref().map(|error| error.kind()), Some(ErrorKind::InvalidColour));
/// assert_eq!(
///     error.map(|error| error.to_string()).as_deref(),
///     Some("cannot read colour: the text is not of the form #rgb or #rrggbb"),
/// );
/// ```
#[derive(Debug)]
pub struct Error {
    operation: &'static str,
    kind: ErrorKind,
    source: Option<Source>,
}

type Source = Box<dyn core::error::Error + Send + Sync>;

impl Error {
    pub(crate) fn new(operation: &'static str, kind: ErrorKind) -> Self {
        Self {
            operation,
            kind,
            source: None,
        }
    }

    pub(crate) fn library(operation: &'static str, source: impl Into<Source>) -> Self {
        Self::with_source(operation, ErrorKind::Library, source)
    }

    pub(crate) fn with_source(
        operation: &'static str,
        kind: ErrorKind,
        source: impl Into<Source>,
    ) -> Self {
        Self {
            operation,
            kind,
            source: Some(source.into()),
        }
    }

    /// Returns the cause of the error as an [`ErrorKind`].
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// Returns the error of the other crate that caused this one, or `None`
    /// when this crate found the cause itself.
    ///
    /// Use this to report the cause without the operation of this crate. To
    /// look at the cause and keep the error, use
    /// [`source`](core::error::Error::source).
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_scene::whole_face;
    ///
    /// let domain = FundamentalDomain::build(&"732".parse()?)?;
    /// let source = whole_face(&domain, [false, true, false])
    ///     .err()
    ///     .and_then(|error| error.into_source());
    /// assert!(source.is_some_and(|source| source.is::<escher_render::Error>()));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn into_source(self) -> Option<Box<dyn core::error::Error + Send + Sync>> {
        self.source
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "cannot {}", self.operation)?;
        match self.source {
            None => write!(formatter, ": {}", self.kind),
            Some(_) => Ok(()),
        }
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        let source: &(dyn core::error::Error + 'static) = self.source.as_deref()?;
        Some(source)
    }
}

/// The cause of an [`Error`] with the values involved, for a caller to match
/// on.
///
/// The [`Display`](fmt::Display) text states the cause for a person. The enum
/// is `#[non_exhaustive]`, so a `match` on it needs a wildcard arm.
///
/// # Examples
///
/// ```
/// use escher_scene::{ErrorKind, default_colours};
///
/// let kind = default_colours(13).map_err(|error| error.kind());
/// assert_eq!(kind.err(), Some(ErrorKind::TooFewDefaultColours { needed: 13, available: 12 }));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The text is not a colour of the form `#rgb` or `#rrggbb`.
    InvalidColour,
    /// The tiling needs more colours than the list of default colours has.
    TooFewDefaultColours {
        /// The number of colours that the tiling needs.
        needed: u32,
        /// The number of default colours.
        available: usize,
    },
    /// The number of paints or colours given for a fill differs from the
    /// number that the fill needs.
    PaintCount {
        /// The number of colours of the colouring, of kinds of polygon, or of
        /// pictures of the arrangement.
        needed: u32,
        /// The number of paints or colours given.
        given: usize,
    },
    /// The search was complete and the signature does not have the colouring.
    MissingColouring {
        /// The colouring that does not exist.
        colouring: ColouringChoice,
        /// How many colourings the signature has with that number of colours.
        existing: usize,
    },
    /// The search stopped at a limit before it found the colouring, so it is
    /// not known whether the colouring exists.
    ColouringSearchStopped {
        /// The colouring that the search looked for.
        colouring: ColouringChoice,
    },
    /// The search was complete and the tiling does not have the arrangement.
    MissingArrangement {
        /// The id of the arrangement that does not exist.
        id: ColouringId,
        /// The number of pictures of the arrangements that were searched.
        pictures: u32,
        /// How many arrangements the tiling has with that number of pictures.
        existing: usize,
    },
    /// The search stopped at a limit before it found the arrangement, so it is
    /// not known whether the arrangement exists.
    ArrangementSearchStopped {
        /// The id of the arrangement that the search looked for.
        id: ColouringId,
    },
    /// Every search was complete and found no arrangement, or there was no
    /// number of pictures to search.
    NoArrangement {
        /// The largest number of pictures that was searched, which is 0 when
        /// there was none to search.
        max_pictures: u32,
    },
    /// The search for the default arrangement stopped at a limit, so it is not
    /// known whether an arrangement with that number of pictures exists.
    DefaultArrangementSearchStopped {
        /// The number of pictures of the arrangements that were searched last.
        /// The tiling has no arrangement with fewer.
        pictures: u32,
    },
    /// The number of pictures is not among those that
    /// [`PolygonTiling::picture_counts`](crate::PolygonTiling::picture_counts)
    /// lists for the tiling.
    InvalidPictureCount {
        /// The number of pictures that was given.
        pictures: u32,
    },
    /// No arrangement of the tiling can have the index: it is 0, not a multiple
    /// of [`WholeFace::index`](escher_render::WholeFace::index), or above
    /// [`ColouringId::MAX_ARRANGEMENT_INDEX`].
    InvalidArrangementIndex {
        /// The index that was given.
        index: u32,
    },
    /// Another crate of Escher reported an error, which is the
    /// [`source`](core::error::Error::source) of the [`Error`].
    Library,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidColour => {
                formatter.write_str("the text is not of the form #rgb or #rrggbb")
            }
            Self::TooFewDefaultColours { needed, available } => write!(
                formatter,
                "the tiling needs {needed} colours, more than the {available} default colours"
            ),
            Self::PaintCount { needed, given } => write!(
                formatter,
                "the number of paints is {given}, and the fill needs {needed}"
            ),
            Self::MissingColouring {
                colouring,
                existing,
            } => write!(
                formatter,
                "the colouring {colouring} does not exist, because the signature has {} with {}",
                counted(&existing, "colouring"),
                counted(&colouring.colours(), "colour")
            ),
            Self::ColouringSearchStopped { colouring } => write!(
                formatter,
                "the search for the colouring {colouring} stopped at a limit before it found it"
            ),
            Self::MissingArrangement {
                existing: 0,
                pictures: 1,
                ..
            } => formatter
                .write_str("the tiling has no arrangement that puts one picture on every polygon"),
            Self::MissingArrangement {
                existing: 0,
                pictures,
                ..
            } => write!(
                formatter,
                "the tiling has no arrangement with {pictures} pictures"
            ),
            Self::MissingArrangement {
                id,
                pictures,
                existing,
            } => write!(
                formatter,
                "the arrangement {id} does not exist, because the tiling has {} with {}",
                counted(&existing, "arrangement"),
                counted(&pictures, "picture")
            ),
            Self::ArrangementSearchStopped { id } => write!(
                formatter,
                "the search for the arrangement {id} stopped at a limit before it found it"
            ),
            Self::NoArrangement { max_pictures } => write!(
                formatter,
                "the tiling has no arrangement with at most {}",
                counted(&max_pictures, "picture")
            ),
            Self::DefaultArrangementSearchStopped { pictures } => write!(
                formatter,
                "the search for the arrangements with {} stopped at a limit",
                counted(&pictures, "picture")
            ),
            Self::InvalidPictureCount { pictures } => write!(
                formatter,
                "the arrangements with {} cannot be searched",
                counted(&pictures, "picture")
            ),
            Self::InvalidArrangementIndex { index } => write!(
                formatter,
                "no arrangement of the tiling can have the index {index}"
            ),
            Self::Library => formatter.write_str("another crate of Escher reported an error"),
        }
    }
}

pub(crate) fn check_paint_count(operation: &'static str, needed: u32, given: usize) -> Result<()> {
    if u32::try_from(given).ok() == Some(needed) {
        Ok(())
    } else {
        Err(Error::new(
            operation,
            ErrorKind::PaintCount { needed, given },
        ))
    }
}

fn counted<N: From<u8> + PartialEq + fmt::Display>(count: &N, noun: &str) -> String {
    if *count == N::from(0) {
        format!("no {noun}")
    } else if *count == N::from(1) {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}
