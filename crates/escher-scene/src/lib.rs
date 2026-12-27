//! Decides how a tiling is coloured when the user leaves the choice open, and
//! builds the fill that draws it.
//!
//! The crate sits between the programs of Escher and the crates that they
//! draw with. `escher-domain` builds the fundamental domain of a symmetry
//! group, a region whose copies, the tiles, cover the surface. `escher-group`
//! searches for the colourings of those tiles, and `escher-render` draws them.
//! Use this crate in a program that lets a user pick colours, a colouring, or
//! an arrangement of pictures, so that every program has the same defaults and
//! reads an id in the same way. Use `escher-render` directly when the program
//! already has a [`Fill`](escher_render::Fill).
//!
//! [`parse_colour`] and [`default_colours`] give colours, and [`colour_text`]
//! writes one.
//! [`ChosenColouring`] picks a colouring and turns it into a fill, and
//! [`colourings_with`] lists the colourings to pick from. For the polygons of
//! a Wythoff construction, a tiling made by reflecting one point in the sides
//! of a triangle, [`wythoff_fill`] gives each kind of polygon a colour.
//! [`whole_face`], [`picture_count`], and [`whole_face_fill`] put pictures on
//! the polygons, and [`arrangement_indices`] and [`arrangements_of_index`]
//! list the ways to do so, of which [`is_valid_arrangement`] tells the ones to
//! offer. An [`ArrangementChoice`] names one, or upright pictures.
//! [`PolygonTiling`] lists the tilings by polygons that a domain offers. For
//! each, [`PolygonTiling::upright_fill`] draws the pictures of a user who has
//! chosen no arrangement, and [`PolygonTiling::colourings`] lists the
//! [colourings](PolygonColouring) to choose from. [`table_entries`] and
//! [`find_by_table`] store a found colouring or arrangement and find it again.
//!
//! The crate starts no threads and opens no files. Its [`Error`] holds the
//! values involved and names no control of a program, so each program can tell
//! its user in its own terms what to change.
//!
//! ```
//! use escher_domain::FundamentalDomain;
//! use escher_group::SearchBudget;
//! use escher_render::{Paint, RenderOptions, Renderer};
//! use escher_scene::{ChosenColouring, default_colours};
//!
//! let domain = FundamentalDomain::build(&"442".parse()?)?;
//! let colouring = ChosenColouring::default_for(&domain, SearchBudget::DEFAULT)?;
//! let paints = default_colours(colouring.choice().colours())?
//!     .into_iter()
//!     .map(Paint::Solid)
//!     .collect();
//! let fill = colouring.fill(&domain, paints, SearchBudget::DEFAULT)?;
//! let options = RenderOptions::builder(fill).size(16, 16).build()?;
//! let (pixels, _) = Renderer::new(&domain, options)?.render();
//! assert_eq!(pixels.len(), 16 * 16 * 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Features
//!
//! This crate has no Cargo features.
//!
//! # Platform support
//!
//! The crate is pure Rust with no platform-specific code.

mod colour;
mod colouring;
mod error;
mod faces;
mod polygon_colourings;
mod polygons;
mod table;

pub use colour::{MOST_DEFAULT_COLOURS, colour_text, default_colours, parse_colour};
pub use colouring::{COLOURING_SET, ChosenColouring, ColouringChoice, colourings_with};
pub use error::{Error, ErrorKind, Result};
pub use faces::{
    ArrangementChoice, Picture, Pictures, arrangement_indices, arrangements_of_index,
    is_valid_arrangement, picture_count, resolve_arrangement, whole_face, whole_face_fill,
    wythoff_fill,
};
pub use polygon_colourings::{PolygonColouring, PolygonColourings};
pub use polygons::{PolygonArrangement, PolygonTiling};
pub use table::{find_by_table, table_entries};

#[cfg(test)]
mod tests {
    use super::{
        ArrangementChoice, ChosenColouring, ColouringChoice, Error, ErrorKind, Picture, Pictures,
        PolygonArrangement, PolygonColouring, PolygonColourings, PolygonTiling,
    };

    fn assert_auto_traits<T: Send + Sync + 'static>() {}

    #[test]
    fn public_types_are_send_sync_and_static() {
        assert_auto_traits::<ArrangementChoice>();
        assert_auto_traits::<ChosenColouring>();
        assert_auto_traits::<ColouringChoice>();
        assert_auto_traits::<PolygonArrangement>();
        assert_auto_traits::<Error>();
        assert_auto_traits::<ErrorKind>();
        assert_auto_traits::<Picture>();
        assert_auto_traits::<PolygonColouring>();
        assert_auto_traits::<PolygonColourings>();
        assert_auto_traits::<Pictures>();
        assert_auto_traits::<PolygonTiling>();
    }
}
