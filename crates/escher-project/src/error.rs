use core::fmt;
use std::borrow::Cow;

/// A specialized [`Result`](core::result::Result) whose error is [`Error`].
pub type Result<T> = core::result::Result<T, Error>;

/// The reason why a project could not be read, written, or described.
///
/// Match on [`Error::kind`] to tell the causes apart. The
/// [`Display`](fmt::Display) text starts with `cannot ` and names the operation
/// and the cause. When something else caused the error, such as the disk, the
/// [`source`](core::error::Error::source) says more. Both texts can quote a
/// name from the file, with control characters written as escapes. When a name
/// is long, the text leaves out its middle.
///
/// # Examples
///
/// ```
/// use std::io::Cursor;
///
/// use escher_project::{ErrorKind, read};
///
/// let error = read(Cursor::new(b"a letter")).err();
/// assert_eq!(error.as_ref().map(|error| error.kind()), Some(ErrorKind::NotProject));
/// assert_eq!(
///     error.map(|error| error.to_string()).as_deref(),
///     Some("cannot read project: the file is not a project of Escher"),
/// );
/// ```
#[derive(Debug)]
pub struct Error {
    operation: &'static str,
    kind: ErrorKind,
    reason: Cow<'static, str>,
    source: Option<Source>,
}

type Source = Box<dyn core::error::Error + Send + Sync>;

impl Error {
    pub(crate) fn new(kind: ErrorKind, reason: impl Into<Cow<'static, str>>) -> Self {
        Self {
            operation: "describe project",
            kind,
            reason: reason.into(),
            source: None,
        }
    }

    pub(crate) fn not_project() -> Self {
        Self::new(ErrorKind::NotProject, "the file is not a project of Escher")
    }

    pub(crate) fn damaged(reason: impl Into<Cow<'static, str>>) -> Self {
        Self::new(ErrorKind::Damaged, reason)
    }

    pub(crate) fn invalid(reason: impl Into<Cow<'static, str>>) -> Self {
        Self::new(ErrorKind::InvalidValue, reason)
    }

    pub(crate) fn because(self, source: impl Into<Source>) -> Self {
        Self {
            source: Some(source.into()),
            ..self
        }
    }

    pub(crate) fn during(self, operation: &'static str) -> Self {
        Self { operation, ..self }
    }

    /// Returns the cause of the error as an [`ErrorKind`].
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "cannot {}: {}", self.operation, self.reason)
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        let source: &(dyn core::error::Error + 'static) = self.source.as_deref()?;
        Some(source)
    }
}

/// The cause of an [`Error`], for a caller to match on.
///
/// The enum is `#[non_exhaustive]`, so a `match` on it needs a wildcard arm.
///
/// # Examples
///
/// ```
/// use escher_project::{ErrorKind, Picture};
///
/// let kind = Picture::new("notes.txt", *b"no picture").map_err(|error| error.kind());
/// assert_eq!(kind.err(), Some(ErrorKind::InvalidValue));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The file is something other than a project.
    NotProject,
    /// A newer Escher made the file, in a version of the format that this
    /// crate does not know.
    NewerVersion {
        /// The version that the file states.
        version: u64,
    },
    /// The file is a project, but a part of it is missing, repeated, unknown,
    /// or changed. This includes text that is not valid JSON, and a JSON value
    /// of the wrong type, such as text or a fraction in place of a whole
    /// number.
    Damaged,
    /// A value of the project has the right JSON type, but the constructor or
    /// the parser of its own type refuses it, such as a zoom outside its range.
    InvalidValue,
    /// The source of the project cannot be read. The
    /// [`source`](core::error::Error::source) of the [`Error`] is the
    /// [`std::io::Error`].
    Read,
    /// The project cannot be written. The
    /// [`source`](core::error::Error::source) of the [`Error`] is the
    /// [`std::io::Error`].
    Write,
}
