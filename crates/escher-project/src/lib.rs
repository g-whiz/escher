//! Reads and writes project files, in which an artist keeps the work and opens
//! it again later.
//!
//! The crate sits between the programs of Escher and the crates that find and
//! draw a tiling. A project holds the choices of the artist: the symmetry, the
//! colouring or the polygons, the colours and pictures, the look, the view,
//! and the settings of the export. Use this crate to save and open them. Use
//! `escher-scene` to turn an opened project into the fill that draws it.
//!
//! [`Project`] holds the contents, [`write()`] writes them, and [`read`] reads
//! them. A project file can come from anybody, so [`read`] checks every part
//! of it and says what is left for the program to check. The crate opens no
//! files, starts no threads, and runs no search.
//!
//! ```
//! use std::io::Cursor;
//!
//! use escher_project::{
//!     Look, Page, PageShape, Picture, Project, Slot, Symmetry, TileColouring, Tiles, read, write,
//! };
//! use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
//!
//! let picture = Picture::new("fish.png", *b"\x89PNG\r\n\x1a\n and the rest of the file")?;
//! let slots = vec![
//!     Slot::new(Colour::WHITE, Some(picture), PicturePlacement::default()),
//!     Slot::new(Colour::BLACK, None, PicturePlacement::default()),
//! ];
//! let project = Project::new(
//!     Symmetry::new("*732".parse()?, Vec::new())?,
//!     Tiles::Colouring(TileColouring::Parity),
//!     slots,
//!     Look::new(0.002, Colour::BLACK, Colour::WHITE, Shading::Phong),
//!     View::HOME,
//!     HyperbolicModel::Disk,
//!     Page::new(PageShape::Window, 4096, [4096, 4096], 4),
//! )?;
//!
//! let mut file = Vec::new();
//! write(&project, &mut file)?;
//! let opened = read(Cursor::new(file))?;
//! assert_eq!(opened, project);
//! assert_eq!(opened.slots()[0].picture().map(|picture| picture.name()), Some("fish.png"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The file
//!
//! A project file is a ZIP archive that stores its entries without
//! compression. The entry `project.json` holds the values, in the form that
//! the JSON Schema `project.schema.json` in the package of this crate defines.
//! The entries `pictures/1.png`, `pictures/2.jpg`, and so on are the picture
//! files, so any archive program can get them out.
//!
//! # Features
//!
//! This crate has no Cargo features.
//!
//! # Platform support
//!
//! The crate is pure Rust with no platform-specific code.

mod entry;
mod error;
mod json;
mod project;
mod read;
mod text;
mod write;

pub use error::{Error, ErrorKind, Result};
pub use project::{
    FoundArrangement, FoundResult, Look, Page, PageShape, Picture, Project, Slot,
    StoredArrangement, Symmetry, TileColouring, Tiles,
};
pub use read::read;
pub use write::write;

#[cfg(test)]
mod tests {
    use super::{Error, ErrorKind, Project};

    fn assert_auto_traits<T: Send + Sync + 'static>() {}

    #[test]
    fn public_types_are_send_sync_and_static() {
        assert_auto_traits::<Error>();
        assert_auto_traits::<ErrorKind>();
        assert_auto_traits::<Project>();
    }
}
