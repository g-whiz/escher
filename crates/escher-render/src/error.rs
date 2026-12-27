use core::fmt;

use zune_jpeg::errors::DecodeErrors;

use crate::options::{
    LARGEST_BORDER_WIDTH, LARGEST_FOLD_CAP, LARGEST_GRID, LARGEST_PIXELS, LARGEST_SIDE,
};
use crate::texture::{LARGEST_OFFSET, LARGEST_SCALE, SMALLEST_SCALE};
use crate::view::{LARGEST_ZOOM, SMALLEST_ZOOM};

/// A specialized [`Result`](core::result::Result) whose error is [`Error`].
pub type Result<T> = core::result::Result<T, Error>;

/// The reason why an operation failed. The operations are building options,
/// a view, a picture placement, a coset fill, a renderer, polygon masks, a
/// Wythoff construction, a Wythoff fill, a whole face, or a whole-face fill,
/// reading an edge pairing, rendering rows, a mask, or a face mask, finding
/// the rows of a tile, and encoding or decoding an image.
///
/// Match on [`Error::kind`] to tell the causes apart. The
/// [`Display`](fmt::Display) text starts with `cannot `, names the operation
/// that failed, states the cause, and is meant for a person, not for
/// matching.
///
/// # Examples
///
/// ```
/// use escher_render::{Colour, ErrorKind, Fill, RenderOptions};
///
/// let error = RenderOptions::builder(Fill::One(Colour::WHITE)).samples(17).build().err();
/// assert_eq!(error.as_ref().map(|error| error.kind()), Some(ErrorKind::LimitExceeded));
/// assert_eq!(
///     error.map(|error| error.to_string()).as_deref(),
///     Some("cannot build render options: the sample grid 17 is larger than 16"),
/// );
/// ```
#[derive(Debug)]
pub struct Error {
    operation: &'static str,
    detail: Detail,
}

const BUILD: &str = "build render options";
const VIEW: &str = "build view";
const PICTURE_PLACEMENT: &str = "build picture placement";
const COSET_FILL: &str = "build coset fill";
const RENDERER: &str = "build renderer";
const RENDER: &str = "render rows";
pub(crate) const PICTURE_MAP: &str = "compute picture map";
pub(crate) const TILE_ROWS: &str = "find tile rows";
const ENCODE: &str = "encode image";
pub(crate) const MASKS: &str = "build masks";
pub(crate) const RENDER_MASK: &str = "render mask";
pub(crate) const DECODE: &str = "decode image";
pub(crate) const IMAGE: &str = "build image";
const WYTHOFF: &str = "build Wythoff construction";
const WYTHOFF_FILL: &str = "build Wythoff fill";
pub(crate) const WHOLE_FACE: &str = "build whole face";
pub(crate) const EDGE_PAIRING: &str = "read edge pairing";
pub(crate) const FACE_MASK: &str = "render face mask";
pub(crate) const WHOLE_FACE_FILL: &str = "build whole-face fill";

impl Error {
    pub(crate) fn empty_size(width: u32, height: u32) -> Self {
        Self::build(Detail::EmptySize { width, height })
    }

    pub(crate) fn empty_grid() -> Self {
        Self::build(Detail::EmptyGrid)
    }

    pub(crate) fn negative_border(width: f64) -> Self {
        Self::build(Detail::NegativeBorder(width))
    }

    pub(crate) fn large_side(width: u32, height: u32) -> Self {
        Self::build(Detail::LargeSide { width, height })
    }

    pub(crate) fn many_pixels(width: u32, height: u32) -> Self {
        Self::build(Detail::ManyPixels { width, height })
    }

    pub(crate) fn large_grid(grid: u32) -> Self {
        Self::build(Detail::LargeGrid(grid))
    }

    pub(crate) fn wide_border(width: f64) -> Self {
        Self::build(Detail::WideBorder(width))
    }

    pub(crate) fn large_cap(cap: u32) -> Self {
        Self::build(Detail::LargeCap(cap))
    }

    pub(crate) fn rotation_angle(angle: f64) -> Self {
        Self::build(Detail::RotationAngle(angle))
    }

    pub(crate) fn light_direction() -> Self {
        Self::build(Detail::LightDirection)
    }

    pub(crate) fn two_views() -> Self {
        Self::build(Detail::TwoViews)
    }

    pub(crate) fn view_turn(turn: f64) -> Self {
        Self {
            operation: VIEW,
            detail: Detail::ViewTurn(turn),
        }
    }

    pub(crate) fn view_zoom(zoom: f64) -> Self {
        Self {
            operation: VIEW,
            detail: Detail::ViewZoom(zoom),
        }
    }

    pub(crate) fn picture_offset(coordinate: f64) -> Self {
        Self {
            operation: PICTURE_PLACEMENT,
            detail: Detail::PictureOffset(coordinate),
        }
    }

    pub(crate) fn picture_angle(angle: f64) -> Self {
        Self {
            operation: PICTURE_PLACEMENT,
            detail: Detail::PictureAngle(angle),
        }
    }

    pub(crate) fn picture_scale(scale: f64) -> Self {
        Self {
            operation: PICTURE_PLACEMENT,
            detail: Detail::PictureScale(scale),
        }
    }

    pub(crate) fn view_centre() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::ViewCentre,
        }
    }

    pub(crate) fn far_view(distance: f64, reach: f64) -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::FarView { distance, reach },
        }
    }

    pub(crate) fn generator_count(generators: usize, sides: usize) -> Self {
        Self {
            operation: COSET_FILL,
            detail: Detail::GeneratorCount { generators, sides },
        }
    }

    pub(crate) fn no_presentation(source: escher_domain::Error) -> Self {
        Self {
            operation: COSET_FILL,
            detail: Detail::NoPresentation(source),
        }
    }

    pub(crate) fn broken_relator(relator: usize) -> Self {
        Self {
            operation: COSET_FILL,
            detail: Detail::BrokenRelator(relator),
        }
    }

    pub(crate) fn other_presentation() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::OtherPresentation,
        }
    }

    pub(crate) fn corner_outside(corner: u32, corners: usize) -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::CornerOutside { corner, corners },
        }
    }

    pub(crate) fn no_corner() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::NoCorner,
        }
    }

    pub(crate) fn side_outside(side: u32, sides: usize) -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::SideOutside { side, sides },
        }
    }

    pub(crate) fn ring_not_closed() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::RingNotClosed,
        }
    }

    pub(crate) fn ring_too_long() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::RingTooLong,
        }
    }

    pub(crate) fn no_mask_polygon() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::NoMaskPolygon,
        }
    }

    pub(crate) fn no_picture_map(fault: MapFault) -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::NoPictureMap(fault),
        }
    }

    pub(crate) fn other_map() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::OtherMap,
        }
    }

    pub(crate) fn colour_count(needed: usize, given: usize) -> Self {
        Self {
            operation: COSET_FILL,
            detail: Detail::ColourCount { needed, given },
        }
    }

    pub(crate) fn partial_rows(length: usize, row: usize) -> Self {
        Self {
            operation: RENDER,
            detail: Detail::PartialRows { length, row },
        }
    }

    pub(crate) fn rows_outside(first: u64, last: u64, height: u32) -> Self {
        Self {
            operation: RENDER,
            detail: Detail::RowsOutside {
                first,
                last,
                height,
            },
        }
    }

    pub(crate) fn wrong_image(length: usize, width: u32, height: u32) -> Self {
        Self {
            operation: ENCODE,
            detail: Detail::WrongImage {
                length,
                width,
                height,
            },
        }
    }

    pub(crate) fn encoding(source: png::EncodingError) -> Self {
        Self {
            operation: ENCODE,
            detail: Detail::Encoding(source),
        }
    }

    pub(crate) fn mask_colour(colour: u32, count: u32) -> Self {
        Self {
            operation: RENDER_MASK,
            detail: Detail::MaskColour { colour, count },
        }
    }

    pub(crate) fn sixteen_bits() -> Self {
        Self::decode(Detail::SixteenBits)
    }

    pub(crate) fn decoder_limit(source: png::DecodingError) -> Self {
        Self::decode(Detail::DecoderLimit(source))
    }

    pub(crate) fn unreadable(source: std::io::Error) -> Self {
        Self::decode(Detail::Unreadable(source))
    }

    pub(crate) fn not_png(source: png::DecodingError) -> Self {
        Self::decode(Detail::NotPng(source))
    }

    pub(crate) fn not_jpeg(source: DecodeErrors) -> Self {
        Self::decode(Detail::NotJpeg(source))
    }

    pub(crate) fn unsupported_jpeg() -> Self {
        Self::decode(Detail::UnsupportedJpeg)
    }

    pub(crate) fn missing_height() -> Self {
        Self::decode(Detail::MissingHeight)
    }

    pub(crate) fn many_scans(limit: usize) -> Self {
        Self::decode(Detail::ManyScans(limit))
    }

    pub(crate) fn not_triangle() -> Self {
        Self {
            operation: WYTHOFF,
            detail: Detail::NotTriangle,
        }
    }

    pub(crate) fn no_face() -> Self {
        Self {
            operation: WYTHOFF,
            detail: Detail::NoFace,
        }
    }

    pub(crate) fn degenerate(source: Option<escher_geometry::Error>) -> Self {
        Self {
            operation: WYTHOFF,
            detail: Detail::Degenerate(source),
        }
    }

    pub(crate) fn face_colour_count(needed: usize, given: usize) -> Self {
        Self {
            operation: WYTHOFF_FILL,
            detail: Detail::FaceColourCount { needed, given },
        }
    }

    pub(crate) fn other_domain() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::OtherDomain,
        }
    }

    pub(crate) fn other_construction() -> Self {
        Self {
            operation: WHOLE_FACE,
            detail: Detail::OtherConstruction,
        }
    }

    pub(crate) fn not_regular() -> Self {
        Self {
            operation: WHOLE_FACE,
            detail: Detail::NotRegular,
        }
    }

    pub(crate) fn arrangement_size(cosets: usize, needed: usize) -> Self {
        Self {
            operation: EDGE_PAIRING,
            detail: Detail::ArrangementSize { cosets, needed },
        }
    }

    pub(crate) fn not_arrangement() -> Self {
        Self {
            operation: EDGE_PAIRING,
            detail: Detail::NotArrangement,
        }
    }

    pub(crate) fn paint_count(needed: usize, given: usize) -> Self {
        Self {
            operation: WHOLE_FACE_FILL,
            detail: Detail::PaintCount { needed, given },
        }
    }

    pub(crate) fn upright_paint_count(needed: usize, given: usize) -> Self {
        Self {
            operation: WHOLE_FACE_FILL,
            detail: Detail::UprightPaintCount { needed, given },
        }
    }

    pub(crate) fn upright_mask_picture(picture: u32, count: usize) -> Self {
        Self {
            operation: FACE_MASK,
            detail: Detail::UprightMaskPicture { picture, count },
        }
    }

    pub(crate) fn mask_picture(picture: u32, count: usize) -> Self {
        Self {
            operation: FACE_MASK,
            detail: Detail::MaskPicture { picture, count },
        }
    }

    pub(crate) fn other_whole_face_domain() -> Self {
        Self {
            operation: RENDERER,
            detail: Detail::OtherWholeFaceDomain,
        }
    }

    pub(crate) fn during(self, operation: &'static str) -> Self {
        Self { operation, ..self }
    }

    fn decode(detail: Detail) -> Self {
        Self {
            operation: DECODE,
            detail,
        }
    }

    fn build(detail: Detail) -> Self {
        Self {
            operation: BUILD,
            detail,
        }
    }

    /// Returns the cause of the error as an [`ErrorKind`].
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        match self.detail {
            Detail::EmptySize { .. }
            | Detail::EmptyGrid
            | Detail::NegativeBorder(_)
            | Detail::RotationAngle(_)
            | Detail::LightDirection
            | Detail::TwoViews
            | Detail::ViewTurn(_)
            | Detail::ViewZoom(_)
            | Detail::ViewCentre
            | Detail::PictureOffset(_)
            | Detail::PictureAngle(_)
            | Detail::PictureScale(_)
            | Detail::FarView { .. }
            | Detail::NoPresentation(_)
            | Detail::GeneratorCount { .. }
            | Detail::BrokenRelator(_)
            | Detail::ColourCount { .. }
            | Detail::OtherPresentation
            | Detail::CornerOutside { .. }
            | Detail::NoCorner
            | Detail::SideOutside { .. }
            | Detail::NoMaskPolygon
            | Detail::OtherMap
            | Detail::MaskColour { .. }
            | Detail::NotTriangle
            | Detail::NoFace
            | Detail::FaceColourCount { .. }
            | Detail::OtherDomain
            | Detail::OtherConstruction
            | Detail::NotRegular
            | Detail::ArrangementSize { .. }
            | Detail::NotArrangement
            | Detail::PaintCount { .. }
            | Detail::MaskPicture { .. }
            | Detail::UprightPaintCount { .. }
            | Detail::UprightMaskPicture { .. }
            | Detail::OtherWholeFaceDomain => ErrorKind::InvalidOption,
            Detail::LargeSide { .. }
            | Detail::ManyPixels { .. }
            | Detail::LargeGrid(_)
            | Detail::WideBorder(_)
            | Detail::LargeCap(_)
            | Detail::DecoderLimit(_) => ErrorKind::LimitExceeded,
            Detail::PartialRows { .. } | Detail::RowsOutside { .. } | Detail::WrongImage { .. } => {
                ErrorKind::InvalidBuffer
            }
            Detail::RingNotClosed => ErrorKind::RingNotClosed,
            Detail::RingTooLong => ErrorKind::RingTooLong,
            Detail::Encoding(_) => ErrorKind::Encoding,
            Detail::SixteenBits
            | Detail::Unreadable(_)
            | Detail::NotPng(_)
            | Detail::NotJpeg(_)
            | Detail::UnsupportedJpeg
            | Detail::MissingHeight
            | Detail::ManyScans(_) => ErrorKind::Decoding,
            Detail::Degenerate(_) | Detail::NoPictureMap(_) => ErrorKind::Numerical,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "cannot {}: {}", self.operation, self.detail)
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match &self.detail {
            Detail::Encoding(source) => Some(source),
            Detail::NoPresentation(source) => Some(source),
            Detail::Degenerate(Some(source)) | Detail::NoPictureMap(MapFault::Geometry(source)) => {
                Some(source)
            }
            Detail::Unreadable(source) => Some(source),
            Detail::DecoderLimit(source) | Detail::NotPng(source) => Some(source),
            Detail::NotJpeg(source) => Some(source),
            Detail::EmptySize { .. }
            | Detail::EmptyGrid
            | Detail::NegativeBorder(_)
            | Detail::LargeSide { .. }
            | Detail::ManyPixels { .. }
            | Detail::LargeGrid(_)
            | Detail::WideBorder(_)
            | Detail::LargeCap(_)
            | Detail::RotationAngle(_)
            | Detail::LightDirection
            | Detail::TwoViews
            | Detail::ViewTurn(_)
            | Detail::ViewZoom(_)
            | Detail::ViewCentre
            | Detail::PictureOffset(_)
            | Detail::PictureAngle(_)
            | Detail::PictureScale(_)
            | Detail::FarView { .. }
            | Detail::GeneratorCount { .. }
            | Detail::BrokenRelator(_)
            | Detail::ColourCount { .. }
            | Detail::OtherPresentation
            | Detail::CornerOutside { .. }
            | Detail::NoCorner
            | Detail::SideOutside { .. }
            | Detail::RingNotClosed
            | Detail::RingTooLong
            | Detail::NoMaskPolygon
            | Detail::NoPictureMap(MapFault::NotFinite | MapFault::Unjoined)
            | Detail::OtherMap
            | Detail::PartialRows { .. }
            | Detail::RowsOutside { .. }
            | Detail::WrongImage { .. }
            | Detail::MaskColour { .. }
            | Detail::SixteenBits
            | Detail::UnsupportedJpeg
            | Detail::MissingHeight
            | Detail::ManyScans(_)
            | Detail::NotTriangle
            | Detail::NoFace
            | Detail::Degenerate(None)
            | Detail::FaceColourCount { .. }
            | Detail::OtherDomain
            | Detail::OtherConstruction
            | Detail::NotRegular
            | Detail::ArrangementSize { .. }
            | Detail::NotArrangement
            | Detail::PaintCount { .. }
            | Detail::MaskPicture { .. }
            | Detail::UprightPaintCount { .. }
            | Detail::UprightMaskPicture { .. }
            | Detail::OtherWholeFaceDomain => None,
        }
    }
}

/// The cause of an [`Error`], for a caller to match on.
///
/// The enum is `#[non_exhaustive]`, so a `match` on it needs a wildcard arm.
///
/// # Examples
///
/// ```
/// use escher_render::{ErrorKind, encode_png};
///
/// let kind = encode_png(16, 32, &[0; 1535]).map_err(|error| error.kind());
/// assert_eq!(kind.err(), Some(ErrorKind::InvalidBuffer));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// An option has a value that means nothing, such as an empty image, an
    /// empty sample grid, a negative or non-finite border width, a rotation
    /// angle that is not finite, a light direction that is zero or not
    /// finite, a centre corner or a side of a ring that the domain does not
    /// have, a view with a
    /// turn, a zoom, or a centre outside its limits, a picture placement with
    /// a value outside its limits, a view together with a
    /// centre corner or a rotation, a coset fill or
    /// polygon masks whose colouring does not fit the domain, a coset fill
    /// whose paints do not fit the colouring, a coset
    /// fill used with a domain of another side presentation, polygon masks or
    /// an image fill for a domain without a mask polygon, a mask of a colour
    /// that the colouring does not have, a Wythoff construction on a domain
    /// that is not a reflection triangle or with marks that give no face, or
    /// a Wythoff fill with another number of colours than face types or used
    /// with another domain, a whole face of a construction that is not a
    /// regular tiling or that was built for another domain, a colouring that
    /// is not an arrangement of the faces of a whole face, a face mask of a
    /// picture that the arrangement does not have, or a whole-face fill with
    /// another number of paints than the arrangement has pictures or used
    /// with another domain.
    InvalidOption,
    /// An option or an image is larger than its limit, which bounds the
    /// memory and the time of a render, or the PNG decoder reached its memory
    /// limit.
    LimitExceeded,
    /// A [ring](crate::HyperbolicModel::Ring) would show a seam, because its
    /// colours or its pictures match only after a length that is too long for
    /// accurate arithmetic. The tiling itself repeats after a shorter length,
    /// so another colouring or arrangement can give a ring, and so can another
    /// side when the options name one.
    RingNotClosed,
    /// The tiling has no [ring](crate::HyperbolicModel::Ring), because it
    /// repeats along the side only after a length that is too long for
    /// accurate arithmetic, or along every side when the options name none.
    /// This holds for every colouring, so another one does not help.
    RingTooLong,
    /// A buffer does not fit the image: its length does not hold whole rows
    /// or the whole image, or its rows lie outside the image.
    InvalidBuffer,
    /// The PNG encoder failed, and [`source`](core::error::Error::source)
    /// returns its error.
    Encoding,
    /// An image cannot be decoded: the stream cannot be read, is not a valid
    /// PNG or JPEG image, has more than 8 bits per channel, or is a valid JPEG
    /// image of a form that is not supported. When the stream cannot be read
    /// or is not valid, [`source`](core::error::Error::source) returns the
    /// cause, which is a [`std::io::Error`] when the reader failed. It returns
    /// nothing for an image that is only not supported.
    Decoding,
    /// A computation has no usable result in floating-point arithmetic. For a
    /// Wythoff construction, two walls do not meet, two points span no wall,
    /// or a corner lies on a wall that bounds its face. For a
    /// [`PictureMap`](crate::PictureMap), a value is not finite, the parts of
    /// the map do not join, or the corners of the tile give no centre or no
    /// side. No construction or domain that the crate accepts is known to give
    /// it, so it shows a defect of the crate. When the cause is a failed
    /// computation of a point or a wall,
    /// [`source`](core::error::Error::source) returns its error.
    Numerical,
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub(crate) enum MapFault {
    #[error("a value is not finite")]
    NotFinite,
    #[error("a corner lies in no part of the map that joins the others")]
    Unjoined,
    #[error("its corners give no centre or no side")]
    Geometry(escher_geometry::Error),
}

#[derive(Debug, thiserror::Error)]
enum Detail {
    #[error("the image size {width}x{height} is empty")]
    EmptySize { width: u32, height: u32 },
    #[error("the sample grid 0 is empty")]
    EmptyGrid,
    #[error("the border width {0} is negative or not finite")]
    NegativeBorder(f64),
    #[error("the image size {width}x{height} is larger than {LARGEST_SIDE} pixels on a side")]
    LargeSide { width: u32, height: u32 },
    #[error("the image size {width}x{height} has more than {LARGEST_PIXELS} pixels")]
    ManyPixels { width: u32, height: u32 },
    #[error("the sample grid {0} is larger than {LARGEST_GRID}")]
    LargeGrid(u32),
    #[error("the border width {0} is larger than {LARGEST_BORDER_WIDTH}")]
    WideBorder(f64),
    #[error("the fold cap {0} is larger than {LARGEST_FOLD_CAP}")]
    LargeCap(u32),
    #[error("the rotation angle {0} is not finite")]
    RotationAngle(f64),
    #[error("the light direction is zero or not finite")]
    LightDirection,
    #[error("a view excludes a centre corner and a rotation")]
    TwoViews,
    #[error("the turn {0} is not finite")]
    ViewTurn(f64),
    #[error("the zoom {0} is not between {SMALLEST_ZOOM} and {LARGEST_ZOOM}")]
    ViewZoom(f64),
    #[error("the offset {0} is not between -{LARGEST_OFFSET} and {LARGEST_OFFSET}")]
    PictureOffset(f64),
    #[error("the angle {0} is not finite")]
    PictureAngle(f64),
    #[error("the scale {0} is not between {SMALLEST_SCALE} and {LARGEST_SCALE}")]
    PictureScale(f64),
    #[error("the centre of the view gives no point of the geometry of the domain")]
    ViewCentre,
    #[error("the centre of the view lies {distance} from the origin, farther than {reach}")]
    FarView { distance: f64, reach: f64 },
    #[error("the domain has no side presentation")]
    NoPresentation(escher_domain::Error),
    #[error(
        "the colouring has {}, and the domain has {}",
        counted(*generators, "generator", "generators"),
        counted(*sides, "side", "sides")
    )]
    GeneratorCount { generators: usize, sides: usize },
    #[error(
        "the colouring needs {}, and {given} {} given",
        counted(*needed, "colour", "colours"),
        if *given == 1 { "was" } else { "were" }
    )]
    ColourCount { needed: usize, given: usize },
    #[error("relator {0} of the side presentation of the domain moves a coset of the colouring")]
    BrokenRelator(usize),
    #[error("the coset fill was built for a domain with another side presentation")]
    OtherPresentation,
    #[error(
        "the corner {corner} is not below the {} of the domain",
        counted(*corners, "corner", "corners")
    )]
    CornerOutside { corner: u32, corners: usize },
    #[error("the domain has no corner")]
    NoCorner,
    #[error(
        "the side {side} is not below the {} of the domain",
        counted(*sides, "side", "sides")
    )]
    SideOutside { side: u32, sides: usize },
    #[error("the colours or the pictures do not match where the ring closes")]
    RingNotClosed,
    #[error("the tiling repeats only after a length that is too long for a ring")]
    RingTooLong,
    #[error("the domain has no mask polygon")]
    NoMaskPolygon,
    #[error("the map of the pictures onto the tiles cannot be computed, because {0}")]
    NoPictureMap(MapFault),
    #[error("the picture map was built for another domain")]
    OtherMap,
    #[error("the buffer of {length} bytes does not hold whole rows of {row} bytes")]
    PartialRows { length: usize, row: usize },
    #[error("the rows {first} to {last} are outside the image of {height} rows")]
    RowsOutside { first: u64, last: u64, height: u32 },
    #[error("the buffer of {length} bytes does not hold an image of {width}x{height} pixels")]
    WrongImage {
        length: usize,
        width: u32,
        height: u32,
    },
    #[error("the PNG encoder failed")]
    Encoding(png::EncodingError),
    #[error(
        "the colour {colour} is not below the {} of the colouring",
        counted(usize::try_from(*count).unwrap_or(usize::MAX), "colour", "colours")
    )]
    MaskColour { colour: u32, count: u32 },
    #[error("the image has 16 bits per channel, and at most 8 are supported")]
    SixteenBits,
    #[error("the PNG decoder reached its memory limit")]
    DecoderLimit(png::DecodingError),
    #[error("the image cannot be read")]
    Unreadable(std::io::Error),
    #[error("the data is not a valid PNG image")]
    NotPng(png::DecodingError),
    #[error("the data is not a valid JPEG image")]
    NotJpeg(DecodeErrors),
    #[error(
        "the JPEG image has a compression method, a bit depth, or colour channels that are not supported"
    )]
    UnsupportedJpeg,
    #[error("the JPEG image does not give its height in the header, which is not supported")]
    MissingHeight,
    #[error("the JPEG image has more than {0} scans, which is not supported")]
    ManyScans(usize),
    #[error("the domain is not a reflection triangle")]
    NotTriangle,
    #[error("the marks give no face")]
    NoFace,
    #[error("the construction is numerically degenerate")]
    Degenerate(Option<escher_geometry::Error>),
    #[error(
        "the construction needs {}, and {given} {} given",
        counted(*needed, "colour", "colours"),
        if *given == 1 { "was" } else { "were" }
    )]
    FaceColourCount { needed: usize, given: usize },
    #[error("the Wythoff fill was built for another domain")]
    OtherDomain,
    #[error("the Wythoff construction was built for another domain")]
    OtherConstruction,
    #[error("the construction is not a regular tiling")]
    NotRegular,
    #[error(
        "the colouring has {}, and an arrangement of these faces has a multiple of {needed}",
        counted(*cosets, "coset", "cosets")
    )]
    ArrangementSize { cosets: usize, needed: usize },
    #[error("the colouring is not an arrangement of the faces")]
    NotArrangement,
    #[error(
        "the arrangement needs {}, and {given} {} given",
        counted(*needed, "paint", "paints"),
        if *given == 1 { "was" } else { "were" }
    )]
    PaintCount { needed: usize, given: usize },
    #[error(
        "the picture {picture} is not below the {} of the arrangement",
        counted(*count, "picture", "pictures")
    )]
    MaskPicture { picture: u32, count: usize },
    #[error("upright pictures need {}, and {given} {} given", counted(*needed, "paint", "paints"), if *given == 1 { "was" } else { "were" })]
    UprightPaintCount { needed: usize, given: usize },
    #[error(
        "the picture {picture} is not below the {}",
        counted(*count, "upright picture", "upright pictures")
    )]
    UprightMaskPicture { picture: u32, count: usize },
    #[error("the whole-face fill was built for another domain")]
    OtherWholeFaceDomain,
}

fn counted(count: usize, one: &str, many: &str) -> String {
    let word = if count == 1 { one } else { many };
    format!("{count} {word}")
}

#[cfg(test)]
mod tests {
    use zune_jpeg::errors::DecodeErrors;

    use super::{
        DECODE, EDGE_PAIRING, Error, ErrorKind, FACE_MASK, IMAGE, MASKS, MapFault, RENDER_MASK,
        TILE_ROWS, WHOLE_FACE_FILL,
    };

    fn png_error() -> png::EncodingError {
        png::EncodingError::LimitsExceeded
    }

    fn errors() -> Vec<(Error, ErrorKind, &'static str)> {
        let mut errors = option_errors();
        errors.extend(centre_errors());
        errors.extend(ring_errors());
        errors.extend(view_errors());
        errors.extend(picture_placement_errors());
        errors.extend(coset_errors());
        errors.extend(buffer_errors());
        errors.extend(mask_errors());
        errors.extend(decode_errors());
        errors.extend(wythoff_errors());
        errors.extend(whole_face_errors());
        errors
    }

    fn ring_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::side_outside(3, 3),
                ErrorKind::InvalidOption,
                "cannot build renderer: the side 3 is not below the 3 sides of the domain",
            ),
            (
                Error::ring_not_closed(),
                ErrorKind::RingNotClosed,
                "cannot build renderer: the colours or the pictures do not match where the ring closes",
            ),
            (
                Error::ring_too_long(),
                ErrorKind::RingTooLong,
                "cannot build renderer: the tiling repeats only after a length that is too long for a ring",
            ),
        ]
    }

    fn whole_face_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::other_construction(),
                ErrorKind::InvalidOption,
                "cannot build whole face: the Wythoff construction was built for another domain",
            ),
            (
                Error::not_regular(),
                ErrorKind::InvalidOption,
                "cannot build whole face: the construction is not a regular tiling",
            ),
            (
                Error::generator_count(3, 4).during(EDGE_PAIRING),
                ErrorKind::InvalidOption,
                "cannot read edge pairing: the colouring has 3 generators, and the domain has 4 sides",
            ),
            (
                Error::broken_relator(3).during(FACE_MASK),
                ErrorKind::InvalidOption,
                "cannot render face mask: relator 3 of the side presentation of the domain moves a coset of the colouring",
            ),
            (
                Error::arrangement_size(8, 12),
                ErrorKind::InvalidOption,
                "cannot read edge pairing: the colouring has 8 cosets, and an arrangement of these faces has a multiple of 12",
            ),
            (
                Error::arrangement_size(1, 14).during(WHOLE_FACE_FILL),
                ErrorKind::InvalidOption,
                "cannot build whole-face fill: the colouring has 1 coset, and an arrangement of these faces has a multiple of 14",
            ),
            (
                Error::not_arrangement().during(FACE_MASK),
                ErrorKind::InvalidOption,
                "cannot render face mask: the colouring is not an arrangement of the faces",
            ),
            (
                Error::empty_size(0, 512).during(FACE_MASK),
                ErrorKind::InvalidOption,
                "cannot render face mask: the image size 0x512 is empty",
            ),
            (
                Error::paint_count(1, 2),
                ErrorKind::InvalidOption,
                "cannot build whole-face fill: the arrangement needs 1 paint, and 2 were given",
            ),
            (
                Error::paint_count(2, 1),
                ErrorKind::InvalidOption,
                "cannot build whole-face fill: the arrangement needs 2 paints, and 1 was given",
            ),
            (
                Error::mask_picture(2, 2),
                ErrorKind::InvalidOption,
                "cannot render face mask: the picture 2 is not below the 2 pictures of the arrangement",
            ),
            (
                Error::mask_picture(1, 1),
                ErrorKind::InvalidOption,
                "cannot render face mask: the picture 1 is not below the 1 picture of the arrangement",
            ),
            (
                Error::upright_paint_count(2, 1),
                ErrorKind::InvalidOption,
                "cannot build whole-face fill: upright pictures need 2 paints, and 1 was given",
            ),
            (
                Error::upright_paint_count(1, 3),
                ErrorKind::InvalidOption,
                "cannot build whole-face fill: upright pictures need 1 paint, and 3 were given",
            ),
            (
                Error::upright_mask_picture(1, 1),
                ErrorKind::InvalidOption,
                "cannot render face mask: the picture 1 is not below the 1 upright picture",
            ),
            (
                Error::upright_mask_picture(2, 2),
                ErrorKind::InvalidOption,
                "cannot render face mask: the picture 2 is not below the 2 upright pictures",
            ),
            (
                Error::other_whole_face_domain(),
                ErrorKind::InvalidOption,
                "cannot build renderer: the whole-face fill was built for another domain",
            ),
        ]
    }

    fn geometry_error() -> escher_geometry::Error {
        match escher_geometry::euclidean::wall_meet(glam::DVec3::X, glam::DVec3::X) {
            Ok(point) => panic!("two equal lines meet at {point:?}"),
            Err(error) => error,
        }
    }

    fn wythoff_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::not_triangle(),
                ErrorKind::InvalidOption,
                "cannot build Wythoff construction: the domain is not a reflection triangle",
            ),
            (
                Error::no_face(),
                ErrorKind::InvalidOption,
                "cannot build Wythoff construction: the marks give no face",
            ),
            (
                Error::degenerate(None),
                ErrorKind::Numerical,
                "cannot build Wythoff construction: the construction is numerically degenerate",
            ),
            (
                Error::degenerate(Some(geometry_error())),
                ErrorKind::Numerical,
                "cannot build Wythoff construction: the construction is numerically degenerate",
            ),
            (
                Error::face_colour_count(3, 2),
                ErrorKind::InvalidOption,
                "cannot build Wythoff fill: the construction needs 3 colours, and 2 were given",
            ),
            (
                Error::face_colour_count(1, 1),
                ErrorKind::InvalidOption,
                "cannot build Wythoff fill: the construction needs 1 colour, and 1 was given",
            ),
            (
                Error::other_domain(),
                ErrorKind::InvalidOption,
                "cannot build renderer: the Wythoff fill was built for another domain",
            ),
        ]
    }

    fn mask_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::generator_count(3, 4).during(MASKS),
                ErrorKind::InvalidOption,
                "cannot build masks: the colouring has 3 generators, and the domain has 4 sides",
            ),
            (
                Error::broken_relator(3).during(MASKS),
                ErrorKind::InvalidOption,
                "cannot build masks: relator 3 of the side presentation of the domain moves a coset of the colouring",
            ),
            (
                Error::no_mask_polygon().during(MASKS),
                ErrorKind::InvalidOption,
                "cannot build masks: the domain has no mask polygon",
            ),
            (
                Error::no_picture_map(MapFault::NotFinite),
                ErrorKind::Numerical,
                "cannot build renderer: the map of the pictures onto the tiles cannot be computed, because a value is not finite",
            ),
            (
                Error::no_picture_map(MapFault::Unjoined),
                ErrorKind::Numerical,
                "cannot build renderer: the map of the pictures onto the tiles cannot be computed, because a corner lies in no part of the map that joins the others",
            ),
            (
                Error::no_picture_map(MapFault::Geometry(geometry_error())),
                ErrorKind::Numerical,
                "cannot build renderer: the map of the pictures onto the tiles cannot be computed, because its corners give no centre or no side",
            ),
            (
                Error::other_map(),
                ErrorKind::InvalidOption,
                "cannot build renderer: the picture map was built for another domain",
            ),
            (
                Error::mask_colour(4, 4),
                ErrorKind::InvalidOption,
                "cannot render mask: the colour 4 is not below the 4 colours of the colouring",
            ),
            (
                Error::mask_colour(1, 1),
                ErrorKind::InvalidOption,
                "cannot render mask: the colour 1 is not below the 1 colour of the colouring",
            ),
            (
                Error::empty_size(0, 512).during(RENDER_MASK),
                ErrorKind::InvalidOption,
                "cannot render mask: the image size 0x512 is empty",
            ),
            (
                Error::large_side(16385, 512).during(RENDER_MASK),
                ErrorKind::LimitExceeded,
                "cannot render mask: the image size 16385x512 is larger than 16384 pixels on a side",
            ),
        ]
    }

    fn decoding_error() -> png::DecodingError {
        png::DecodingError::IoError(std::io::ErrorKind::UnexpectedEof.into())
    }

    fn decode_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::large_side(16385, 512).during(DECODE),
                ErrorKind::LimitExceeded,
                "cannot decode image: the image size 16385x512 is larger than 16384 pixels on a side",
            ),
            (
                Error::many_pixels(16384, 8192).during(DECODE),
                ErrorKind::LimitExceeded,
                "cannot decode image: the image size 16384x8192 has more than 67108864 pixels",
            ),
            (
                Error::sixteen_bits(),
                ErrorKind::Decoding,
                "cannot decode image: the image has 16 bits per channel, and at most 8 are supported",
            ),
            (
                Error::decoder_limit(decoding_error()),
                ErrorKind::LimitExceeded,
                "cannot decode image: the PNG decoder reached its memory limit",
            ),
            (
                Error::unreadable(std::io::Error::other("the disk is gone")),
                ErrorKind::Decoding,
                "cannot decode image: the image cannot be read",
            ),
            (
                Error::not_png(decoding_error()),
                ErrorKind::Decoding,
                "cannot decode image: the data is not a valid PNG image",
            ),
            (
                Error::not_jpeg(DecodeErrors::ExhaustedData),
                ErrorKind::Decoding,
                "cannot decode image: the data is not a valid JPEG image",
            ),
            (
                Error::unsupported_jpeg(),
                ErrorKind::Decoding,
                "cannot decode image: the JPEG image has a compression method, a bit depth, or colour channels that are not supported",
            ),
            (
                Error::missing_height(),
                ErrorKind::Decoding,
                "cannot decode image: the JPEG image does not give its height in the header, which is not supported",
            ),
            (
                Error::many_scans(100),
                ErrorKind::Decoding,
                "cannot decode image: the JPEG image has more than 100 scans, which is not supported",
            ),
        ]
    }

    fn coset_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::generator_count(3, 4),
                ErrorKind::InvalidOption,
                "cannot build coset fill: the colouring has 3 generators, and the domain has 4 sides",
            ),
            (
                Error::generator_count(1, 2),
                ErrorKind::InvalidOption,
                "cannot build coset fill: the colouring has 1 generator, and the domain has 2 sides",
            ),
            (
                Error::colour_count(3, 2),
                ErrorKind::InvalidOption,
                "cannot build coset fill: the colouring needs 3 colours, and 2 were given",
            ),
            (
                Error::colour_count(1, 1),
                ErrorKind::InvalidOption,
                "cannot build coset fill: the colouring needs 1 colour, and 1 was given",
            ),
            (
                Error::broken_relator(3),
                ErrorKind::InvalidOption,
                "cannot build coset fill: relator 3 of the side presentation of the domain moves a coset of the colouring",
            ),
            (
                Error::other_presentation(),
                ErrorKind::InvalidOption,
                "cannot build renderer: the coset fill was built for a domain with another side presentation",
            ),
            (
                Error::no_mask_polygon(),
                ErrorKind::InvalidOption,
                "cannot build renderer: the domain has no mask polygon",
            ),
        ]
    }

    fn option_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::empty_size(0, 512),
                ErrorKind::InvalidOption,
                "cannot build render options: the image size 0x512 is empty",
            ),
            (
                Error::empty_grid(),
                ErrorKind::InvalidOption,
                "cannot build render options: the sample grid 0 is empty",
            ),
            (
                Error::negative_border(-1.0),
                ErrorKind::InvalidOption,
                "cannot build render options: the border width -1 is negative or not finite",
            ),
            (
                Error::large_side(16385, 512),
                ErrorKind::LimitExceeded,
                "cannot build render options: the image size 16385x512 is larger than 16384 pixels on a side",
            ),
            (
                Error::many_pixels(16384, 8192),
                ErrorKind::LimitExceeded,
                "cannot build render options: the image size 16384x8192 has more than 67108864 pixels",
            ),
            (
                Error::large_grid(17),
                ErrorKind::LimitExceeded,
                "cannot build render options: the sample grid 17 is larger than 16",
            ),
            (
                Error::wide_border(1025.0),
                ErrorKind::LimitExceeded,
                "cannot build render options: the border width 1025 is larger than 1024",
            ),
            (
                Error::large_cap(100_001),
                ErrorKind::LimitExceeded,
                "cannot build render options: the fold cap 100001 is larger than 100000",
            ),
            (
                Error::rotation_angle(f64::INFINITY),
                ErrorKind::InvalidOption,
                "cannot build render options: the rotation angle inf is not finite",
            ),
            (
                Error::rotation_angle(f64::NEG_INFINITY),
                ErrorKind::InvalidOption,
                "cannot build render options: the rotation angle -inf is not finite",
            ),
            (
                Error::light_direction(),
                ErrorKind::InvalidOption,
                "cannot build render options: the light direction is zero or not finite",
            ),
        ]
    }

    fn centre_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::corner_outside(3, 3),
                ErrorKind::InvalidOption,
                "cannot build renderer: the corner 3 is not below the 3 corners of the domain",
            ),
            (
                Error::corner_outside(4_294_967_295, 1),
                ErrorKind::InvalidOption,
                "cannot build renderer: the corner 4294967295 is not below the 1 corner of the domain",
            ),
            (
                Error::no_corner(),
                ErrorKind::InvalidOption,
                "cannot build renderer: the domain has no corner",
            ),
        ]
    }

    fn view_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::two_views(),
                ErrorKind::InvalidOption,
                "cannot build render options: a view excludes a centre corner and a rotation",
            ),
            (
                Error::view_turn(f64::INFINITY),
                ErrorKind::InvalidOption,
                "cannot build view: the turn inf is not finite",
            ),
            (
                Error::view_zoom(64.5),
                ErrorKind::InvalidOption,
                "cannot build view: the zoom 64.5 is not between 0.25 and 64",
            ),
            (
                Error::view_centre(),
                ErrorKind::InvalidOption,
                "cannot build renderer: the centre of the view gives no point of the geometry of the domain",
            ),
            (
                Error::far_view(7.5, 7.0),
                ErrorKind::InvalidOption,
                "cannot build renderer: the centre of the view lies 7.5 from the origin, farther than 7",
            ),
        ]
    }

    fn picture_placement_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::picture_offset(-10.5),
                ErrorKind::InvalidOption,
                "cannot build picture placement: the offset -10.5 is not between -10 and 10",
            ),
            (
                Error::picture_angle(f64::INFINITY),
                ErrorKind::InvalidOption,
                "cannot build picture placement: the angle inf is not finite",
            ),
            (
                Error::picture_scale(0.0),
                ErrorKind::InvalidOption,
                "cannot build picture placement: the scale 0 is not between 0.05 and 20",
            ),
        ]
    }

    fn buffer_errors() -> Vec<(Error, ErrorKind, &'static str)> {
        vec![
            (
                Error::partial_rows(1535, 1536),
                ErrorKind::InvalidBuffer,
                "cannot render rows: the buffer of 1535 bytes does not hold whole rows of 1536 bytes",
            ),
            (
                Error::rows_outside(510, 513, 512),
                ErrorKind::InvalidBuffer,
                "cannot render rows: the rows 510 to 513 are outside the image of 512 rows",
            ),
            (
                Error::partial_rows(511, 512).during(TILE_ROWS),
                ErrorKind::InvalidBuffer,
                "cannot find tile rows: the buffer of 511 bytes does not hold whole rows of 512 bytes",
            ),
            (
                Error::wrong_image(1535, 16, 32),
                ErrorKind::InvalidBuffer,
                "cannot encode image: the buffer of 1535 bytes does not hold an image of 16x32 pixels",
            ),
            (
                Error::wrong_image(7, 1, 2).during(IMAGE),
                ErrorKind::InvalidBuffer,
                "cannot build image: the buffer of 7 bytes does not hold an image of 1x2 pixels",
            ),
            (
                Error::encoding(png_error()),
                ErrorKind::Encoding,
                "cannot encode image: the PNG encoder failed",
            ),
        ]
    }

    #[test]
    fn display_of_each_cause_is_the_documented_text() {
        for (error, _, text) in errors() {
            assert_eq!(error.to_string(), text);
        }
    }

    #[test]
    fn display_of_each_cause_is_lower_case_apart_from_the_formats_and_wythoff_without_trailing_punctuation()
     {
        for (error, _, _) in errors() {
            let text = error.to_string();
            let rest = ["PNG", "JPEG", "Wythoff"]
                .iter()
                .fold(text.clone(), |rest, name| rest.replace(name, ""));
            assert_eq!(rest, rest.to_lowercase(), "{text}");
            assert!(!text.ends_with('.'), "{text}");
        }
    }

    #[test]
    fn kind_matches_each_cause() {
        for (error, kind, text) in errors() {
            assert_eq!(error.kind(), kind, "{text}");
        }
    }

    #[test]
    fn source_is_the_error_of_the_reader_or_of_a_decoder_only_where_one_caused_it() {
        for (error, kind, text) in errors() {
            let source = core::error::Error::source(&error).map(ToString::to_string);
            if kind == ErrorKind::Encoding {
                assert_eq!(source, Some(png_error().to_string()), "{text}");
            } else if text.contains("cannot be read") {
                assert_eq!(source.as_deref(), Some("the disk is gone"), "{text}");
            } else if text.contains("valid JPEG") {
                let cause = DecodeErrors::ExhaustedData.to_string();
                assert_eq!(source, Some(cause), "{text}");
            } else if text.contains("PNG") {
                assert_eq!(source, Some(decoding_error().to_string()), "{text}");
            } else if kind != ErrorKind::Numerical {
                assert_eq!(source, None, "{text}");
            }
        }
    }

    #[test]
    fn a_numerical_failure_keeps_the_geometry_error_as_its_source_when_one_caused_it() {
        let caused = Error::degenerate(Some(geometry_error()));
        let source = core::error::Error::source(&caused).map(ToString::to_string);
        assert_eq!(source, Some(geometry_error().to_string()));
        assert!(core::error::Error::source(&Error::degenerate(None)).is_none());
    }

    #[test]
    fn a_domain_without_a_side_presentation_keeps_the_domain_error_as_its_source() {
        let signature: escher_signature::Signature = match "4*3".parse() {
            Ok(signature) => signature,
            Err(error) => panic!("{error}"),
        };
        let Err(cause) = escher_domain::FundamentalDomain::build(&signature) else {
            panic!("4*3 has a domain");
        };
        let cause_text = cause.to_string();
        let error = Error::no_presentation(cause);
        assert_eq!(error.kind(), ErrorKind::InvalidOption);
        assert_eq!(
            error.to_string(),
            "cannot build coset fill: the domain has no side presentation"
        );
        let source = core::error::Error::source(&error).map(ToString::to_string);
        assert_eq!(source, Some(cause_text));
    }
}
