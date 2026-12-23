use core::fmt;

use slint::PlatformError;

/// An error that keeps the window from opening or ends it.
///
/// # Examples
///
/// ```no_run
/// use escher_gui::{App, ErrorKind};
///
/// if let Err(error) = App::new() {
///     assert_ne!(error.kind(), ErrorKind::Threads, "{error}");
/// }
/// ```
#[derive(Debug)]
pub struct Error {
    operation: &'static str,
    kind: ErrorKind,
    source: Box<dyn core::error::Error + Send + Sync>,
}

impl Error {
    pub(crate) fn window(source: PlatformError) -> Self {
        Self::platform("open the window", ErrorKind::Window, source)
    }

    pub(crate) fn event_loop(source: PlatformError) -> Self {
        Self::platform("keep the window open", ErrorKind::EventLoop, source)
    }

    fn platform(operation: &'static str, kind: ErrorKind, source: PlatformError) -> Self {
        Self {
            operation,
            kind,
            source: match source {
                PlatformError::OtherError(source) => source,
                source => Box::new(source),
            },
        }
    }

    pub(crate) fn threads(source: impl core::error::Error + Send + Sync + 'static) -> Self {
        Self {
            operation: "start the threads that draw the tiling",
            kind: ErrorKind::Threads,
            source: Box::new(source),
        }
    }

    /// Returns the cause of the error as an [`ErrorKind`].
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "cannot {}", self.operation)
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        Some(self.source.as_ref())
    }
}

/// The cause of an [`Error`], for a caller to match on.
///
/// The enum is `#[non_exhaustive]`, so a `match` on it needs a wildcard arm.
///
/// # Examples
///
/// ```
/// use escher_gui::ErrorKind;
///
/// assert_ne!(ErrorKind::Window, ErrorKind::Threads);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The desktop gave no window, such as when no display is reachable.
    Window,
    /// The event loop stopped while the window was open, such as when the
    /// connection to the display was lost.
    EventLoop,
    /// The operating system refused to start a thread.
    Threads,
}

/// The result of an operation of this crate that can fail with an [`Error`].
pub type Result<T> = core::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use core::error::Error as _;

    use slint::PlatformError;

    use super::{Error, ErrorKind};

    #[test]
    fn error_names_the_operation_and_keeps_the_typed_cause() {
        let opening = Error::window(PlatformError::NoPlatform);
        assert_eq!(opening.kind(), ErrorKind::Window);
        assert_eq!(opening.to_string(), "cannot open the window");
        assert!(
            opening
                .source()
                .is_some_and(<dyn std::error::Error>::is::<PlatformError>)
        );
        let running = Error::event_loop(PlatformError::OtherError(Box::new(std::fmt::Error)));
        assert_eq!(running.kind(), ErrorKind::EventLoop);
        assert_eq!(running.to_string(), "cannot keep the window open");
        assert!(
            running
                .source()
                .is_some_and(<dyn std::error::Error>::is::<std::fmt::Error>)
        );
    }
}
