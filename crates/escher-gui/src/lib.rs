//! Opens the window of Escher, in which an artist chooses a symmetry and
//! the shape and the colouring of its tiles, fills the tiles or the polygons
//! that they form with pictures, moves about the tiling, undoes and redoes
//! changes, saves the work as a project file and opens it again, and exports
//! the tiling and the masks of its pictures as PNG files. Unsaved work is
//! copied to a recovery folder after about a minute, and the next start offers
//! a copy that a crash left behind.
//!
//! The crate sits on top of the others. `escher-domain` builds the
//! fundamental domain of the typed signature, `escher-scene` picks its
//! colours, and `escher-render` draws it on threads of this crate, so that
//! the window never waits for a drawing, a search, or a file. Use the program
//! `escher` of `escher-cli` instead for images without a window.
//!
//! [`run`] is the whole program. [`App`] is the window with its state, for a
//! caller that starts the event loop itself.
//!
//! ```no_run
//! use slint::ComponentHandle as _;
//!
//! let app = escher_gui::App::new(escher_gui::recovery_folder())?;
//! app.window().run()?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Features
//!
//! This crate has no Cargo features.
//!
//! # Platform support
//!
//! The crate runs on Linux, on Wayland and on X11. It draws on the CPU and
//! needs no GPU.

mod app;
mod choices;
mod error;
mod export;
mod figure;
mod files;
mod fit;
mod gallery;
mod look;
mod mailbox;
mod masks;
mod news;
mod outline;
mod page;
mod painter;
mod panel;
mod preview;
mod project;
mod recovery;
mod ring;
mod save;
mod search;
mod session;
mod setup;
mod shape;
mod slots;
mod source;
mod symmetry;
mod threads;
mod thumbnail;
mod tiles;
#[expect(
    clippy::let_underscore_must_use,
    clippy::panic,
    clippy::todo,
    clippy::unwrap_used,
    let_underscore_drop,
    missing_debug_implementations,
    missing_docs,
    trivial_casts,
    trivial_numeric_casts,
    unnameable_types,
    unreachable_pub,
    unused_qualifications,
    reason = "the Slint compiler writes this code, so nothing in it can be changed here"
)]
mod ui {
    slint::include_modules!();
}

pub use app::{App, run};
pub use error::{Error, ErrorKind, Result};
pub use recovery::recovery_folder;
pub use ui::MainWindow;

#[cfg(test)]
mod tests {
    use super::{Error, ErrorKind};

    fn assert_auto_traits<T: Send + Sync + 'static>() {}

    #[test]
    fn error_types_are_send_sync_and_static() {
        assert_auto_traits::<Error>();
        assert_auto_traits::<ErrorKind>();
    }
}
