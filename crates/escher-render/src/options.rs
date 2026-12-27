use core::num::NonZeroU8;

use glam::DVec3;

use crate::colour::{Colour, Fill};
use crate::error::{Error, Result};
use crate::view::View;

pub(crate) const LARGEST_SIDE: u32 = 16384;
pub(crate) const LARGEST_PIXELS: u64 = 1 << 26;
pub(crate) const LARGEST_GRID: u32 = 16;
pub(crate) const LARGEST_BORDER_WIDTH: f64 = 1024.0;
pub(crate) const LARGEST_FOLD_CAP: u32 = 100_000;

pub(crate) const SMALLEST_BEND: u32 = 30;
pub(crate) const LARGEST_BEND: u32 = 180;
pub(crate) const FEWEST_ARMS: u32 = 3;
pub(crate) const MOST_ARMS: u32 = 8;
pub(crate) const SHORTEST_ARMS: u32 = 5;
pub(crate) const LONGEST_ARMS: u32 = 11;

const DEFAULT_SIDE: u32 = 512;
const DEFAULT_GRID: u32 = 4;
const DEFAULT_BORDER_WIDTH: f64 = 1.0;
pub(crate) const DEFAULT_FOLD_CAP: u32 = 1500;
const DEFAULT_LIGHT: DVec3 = DVec3::new(-1.0, 1.0, 2.0);

/// How the renderer shades the ball of a spherical domain.
///
/// Pass it to [`RenderOptionsBuilder::shading`]. The renderer reads it only
/// for a spherical domain.
///
/// # Examples
///
/// ```
/// use escher_render::{Colour, Fill, RenderOptions, Shading};
///
/// let options = RenderOptions::builder(Fill::One(Colour::WHITE)).shading(Shading::Flat).build()?;
/// assert_eq!(options.width(), 512);
/// # Ok::<(), escher_render::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Shading {
    /// Shades the colour of each sample of the ball with the Phong reflection
    /// model, which has one white light that stays fixed to the viewer, an
    /// ambient term and a diffuse term that scale the colour, and a specular
    /// highlight, the bright spot on a glossy surface.
    Phong,
    /// Leaves the colour of each sample unchanged, so the ball looks like a
    /// flat disk.
    Flat,
}

/// The model of the hyperbolic plane in which the renderer draws a hyperbolic
/// domain.
///
/// Pass it to [`RenderOptionsBuilder::model`]. The renderer reads it only for
/// a hyperbolic domain. Every model shows the same tiling, with the centre of
/// the domain at the centre of the image, except the ring, whose centre is a
/// hole, and the bent band and the star, which show it where their arms meet.
/// The size of these two follows from their [`ArmEnds`]. The
/// Klein disk and the ring have the size of the Poincare disk. The
/// half-plane and the band fill the image, and the height of the image spans 2
/// units of the model.
///
/// # Examples
///
/// ```
/// use escher_render::{Colour, Fill, HyperbolicModel, RenderOptions};
///
/// let options = RenderOptions::builder(Fill::One(Colour::WHITE)).model(HyperbolicModel::Band).build()?;
/// assert_eq!(options.width(), 512);
/// # Ok::<(), escher_render::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HyperbolicModel {
    /// The Poincare disk, which shows the whole plane inside a circle, with
    /// the walls as arcs that meet the circle at right angles.
    Disk,
    /// The upper half-plane, which shows the whole plane above a line, the
    /// real axis, with the walls as half circles centred on that line and as
    /// vertical half lines. The image of the centre of the disk, the point
    /// `i`, lies at the centre of the image, and the real axis lies along the
    /// bottom edge of the image. A wide image shows more of the real axis.
    HalfPlane,
    /// The band, which shows the whole plane in a horizontal strip whose two
    /// edges lie along the top and bottom edges of the image, with the image
    /// of the centre of the disk at the centre of the image. A wide image
    /// shows more of the strip.
    Band,
    /// The Klein disk, which shows the whole plane inside a circle of the size
    /// of the Poincare disk, with every wall as a straight chord.
    Klein,
    /// The ring, which bends the band until its two ends meet, with the edges
    /// of the band as the outer and the inner circle. The line of one side of
    /// the domain runs around the middle of the ring, with the domain toward
    /// the outer circle and the first corner of the side at the top. The
    /// orientation of the tiling is kept, so nothing is mirrored. The outer
    /// circle has the size of the Poincare disk.
    ///
    /// The ring shows a part of the tiling that a translation along the line
    /// carries onto itself, with its colours and its pictures. Where no such
    /// translation is short enough for accurate arithmetic,
    /// [`Renderer::new`](crate::Renderer::new) returns an error, because the
    /// ring would show a seam. A ring ignores the centre of a
    /// [`View`] and a [`centre`](RenderOptionsBuilder::centre) corner.
    ///
    /// [`Renderer::ring`](crate::Renderer::ring) gives the values in use.
    Ring {
        /// The side of the domain whose line runs around the ring, as its
        /// position in the sides of the domain, counted from 0. The first
        /// corner of side `i` is vertex `i - 1`, and that of side 0 the last
        /// vertex. With [`None`], the renderer takes the side with the
        /// shortest repeat, and the first of several equal ones.
        side: Option<u32>,
        /// How often the picture repeats around the ring. The hole has
        /// `exp(-2 pi^2 / (repeats length))` times the radius of the ring,
        /// where `length` is that of
        /// [`Ring::closing_length`](crate::Ring::closing_length). With
        /// [`None`], the renderer takes the number that brings the hole
        /// nearest to about a third of the radius, and at least 1.
        repeats: Option<NonZeroU8>,
    },
    /// The bent band, a band of equal width with a bend in the middle of the
    /// shape, from which two arms run down to the left and to the right. The
    /// two arms are mirror images of each other in the vertical line.
    ///
    /// [`View::start`] gives a view in which the tiling looks symmetric in the
    /// shape.
    BentBand {
        /// The angle between the two arms in degrees, from 30 to 180. At 180
        /// degrees the band is straight.
        angle: u32,
        /// How both arms end.
        ends: ArmEnds,
    },
    /// The star, whose equal arms leave the point where they meet in equally
    /// spaced directions, the first one straight up.
    ///
    /// [`View::start`] gives a view in which the tiling looks symmetric in the
    /// shape.
    Star {
        /// The number of arms, from 3 to 8.
        arms: u32,
        /// How every arm ends.
        ends: ArmEnds,
    },
}

/// How the arms of a [`HyperbolicModel::BentBand`] or a
/// [`HyperbolicModel::Star`] end.
///
/// The length of an arm is the hyperbolic distance of its tip from the point
/// where the arms meet. The image shows only the part of the plane within this
/// distance of that point, and the background around it.
///
/// # Examples
///
/// ```
/// use escher_render::{ArmEnds, Colour, Fill, HyperbolicModel, RenderOptions};
///
/// let builder = RenderOptions::builder(Fill::One(Colour::WHITE));
/// let star = |ends| HyperbolicModel::Star { arms: 5, ends };
/// assert!(builder.clone().model(star(ArmEnds::default())).build().is_ok());
/// assert!(builder.clone().model(star(ArmEnds::Rounded { length: 8 })).build().is_ok());
/// assert!(builder.model(star(ArmEnds::Rounded { length: 12 })).build().is_err());
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ArmEnds {
    /// The arms leave the image before their tips, and meet at the centre of
    /// the image. Their length is 11. The tips come into the image when the
    /// view is zoomed out far enough, and can also show in an image much
    /// wider or taller than 16 by 9.
    #[default]
    OffTheEdge,
    /// The arms end in rounded tips, and the whole shape fits the image with
    /// the margin of the disk at the zoom 1. The point where the arms meet can
    /// then lie beside the centre of the image.
    Rounded {
        /// The length of the arms, from 5 to 11.
        length: u32,
    },
}

/// The unit of the border width.
///
/// Pass it to [`RenderOptionsBuilder::border_unit`]. The renderer reads it for
/// every geometry. The width is the full width of the band around each wall
/// in either unit.
///
/// # Examples
///
/// ```
/// use escher_render::{BorderUnit, Colour, Fill, RenderOptions};
///
/// let builder = RenderOptions::builder(Fill::One(Colour::WHITE));
/// let options = builder.border_unit(BorderUnit::Intrinsic).border_width(0.05).build()?;
/// assert_eq!(options.width(), 512);
/// # Ok::<(), escher_render::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BorderUnit {
    /// Pixels of the image. A border keeps its width in the image wherever
    /// the tiles lie and however small they are drawn.
    Pixels,
    /// The unit of length of the geometry of the domain: the hyperbolic
    /// metric of curvature -1, the unit of the coordinates of the Euclidean
    /// plane, or the radian of the unit sphere. A border keeps its width on
    /// the tiling, so it is the same on every tile and in every hyperbolic
    /// model, and it narrows in the image where the tiles do.
    Intrinsic,
}

/// The validated options of a render: the image size, the sample grid, the
/// border, the colours, the fold cap, the model of a hyperbolic domain, and
/// the viewing rotation, the light, and the shading of the ball of a spherical
/// domain, and the part of the tiling that the image shows.
///
/// Build it with [`RenderOptions::builder`], which starts from the defaults
/// and checks every limit, so a value of this type always holds options that
/// the renderer accepts.
///
/// # Examples
///
/// ```
/// use escher_render::{Colour, Fill, RenderOptions};
///
/// let options = RenderOptions::builder(Fill::One(Colour::WHITE)).size(640, 480).build()?;
/// assert_eq!((options.width(), options.height()), (640, 480));
/// # Ok::<(), escher_render::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct RenderOptions {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) samples: u32,
    pub(crate) border_width: f64,
    pub(crate) border_unit: BorderUnit,
    pub(crate) border_colour: Colour,
    pub(crate) background: Colour,
    pub(crate) max_folds: u32,
    pub(crate) rotation: [f64; 3],
    pub(crate) light: DVec3,
    pub(crate) shading: Shading,
    pub(crate) model: HyperbolicModel,
    pub(crate) centre: Option<u32>,
    pub(crate) view: Option<View>,
    pub(crate) fill: Fill,
}

impl RenderOptions {
    /// Returns a builder that starts from the default options with the
    /// given fill.
    ///
    /// The defaults are an image of 512 by 512 pixels, a grid of 4 by 4
    /// samples in each pixel, a border 1 wide in [`BorderUnit::Pixels`] in
    /// [`Colour::BLACK`], a [`Colour::WHITE`] background, a fold cap of 1500
    /// steps, no viewing rotation, a light in the direction `(-1, 1, 2)`,
    /// [`Shading::Phong`], [`HyperbolicModel::Disk`], no centre corner, and
    /// no view.
    pub fn builder(fill: Fill) -> RenderOptionsBuilder {
        RenderOptionsBuilder {
            options: Self {
                width: DEFAULT_SIDE,
                height: DEFAULT_SIDE,
                samples: DEFAULT_GRID,
                border_width: DEFAULT_BORDER_WIDTH,
                border_unit: BorderUnit::Pixels,
                border_colour: Colour::BLACK,
                background: Colour::WHITE,
                max_folds: DEFAULT_FOLD_CAP,
                rotation: [0.0; 3],
                light: DEFAULT_LIGHT,
                shading: Shading::Phong,
                model: HyperbolicModel::Disk,
                centre: None,
                view: None,
                fill,
            },
        }
    }

    /// Returns the width of the image in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the height of the image in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }
}

/// Sets the options of a render one at a time and checks them together.
///
/// Get one from [`RenderOptions::builder`]. Each setter takes any value, and
/// [`build`](RenderOptionsBuilder::build) reports the first value outside its
/// accepted range.
///
/// # Examples
///
/// ```
/// use escher_render::{Colour, ErrorKind, Fill, RenderOptions};
///
/// let builder = RenderOptions::builder(Fill::One(Colour::WHITE)).border_width(2.5).samples(2);
/// assert!(builder.clone().build().is_ok());
/// let kind = builder.size(0, 512).build().map_err(|error| error.kind());
/// assert_eq!(kind.err(), Some(ErrorKind::InvalidOption));
/// ```
#[must_use]
#[derive(Clone, Debug)]
pub struct RenderOptionsBuilder {
    options: RenderOptions,
}

impl RenderOptionsBuilder {
    /// Sets the width and the height of the image in pixels.
    ///
    /// The width and the height must each be from 1 to 16384, and the image
    /// must have at most 67108864 pixels, which is 2 to the power 26.
    ///
    /// For a hyperbolic domain, the disk is centred in the image and spans the
    /// shorter side of the image apart from a margin of 1/32 of that side at
    /// each end, and the Klein disk has the same size. The half-plane and the
    /// band fill the image, and the height of the image spans 2 units of the
    /// model. For a Euclidean domain, the tiling fills the image with no
    /// margin, and the shorter side spans 8 units of the plane. For a
    /// spherical domain, the ball has the size and the place of the disk.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.options.width = width;
        self.options.height = height;
        self
    }

    /// Sets the number of samples along each axis of a pixel.
    ///
    /// Each pixel takes the mean colour, in linear light, of a regular grid
    /// of `grid` by `grid` samples. The grid must be from 1 to 16.
    pub fn samples(mut self, grid: u32) -> Self {
        self.options.samples = grid;
        self
    }

    /// Sets the width of the border of each tile, in the unit that
    /// [`border_unit`](RenderOptionsBuilder::border_unit) sets.
    ///
    /// With [`BorderUnit::Pixels`], a sample takes the border colour when its
    /// estimated distance in pixels to a side of its tile is less than half
    /// this width, and a sample whose side value is NaN, or whose rate of
    /// change across the image is not finite, also takes the border colour.
    /// With [`BorderUnit::Intrinsic`], a sample takes the border colour when
    /// its distance in the geometry of the domain to the wall of a side of its
    /// tile is less than half this width or is NaN. The width must be a finite
    /// number from 0 to 1024 in either unit. A width of 0 draws no border.
    pub fn border_width(mut self, width: f64) -> Self {
        self.options.border_width = width;
        self
    }

    /// Sets the unit of the border width.
    ///
    /// Every unit is accepted, and the default is [`BorderUnit::Pixels`]. The
    /// unit does not change the accepted widths or the default width of 1, so
    /// a caller that chooses [`BorderUnit::Intrinsic`] usually sets a width
    /// well below 1 too, such as 0.05, because a band 1 wide around each wall
    /// can cover the whole of a small tile.
    pub fn border_unit(mut self, unit: BorderUnit) -> Self {
        self.options.border_unit = unit;
        self
    }

    /// Sets the colour of the borders.
    ///
    /// The samples that
    /// [`RenderStats::unconverged`](crate::RenderStats::unconverged) counts
    /// take this colour too.
    pub fn border_colour(mut self, colour: Colour) -> Self {
        self.options.border_colour = colour;
        self
    }

    /// Sets the colour of the samples outside the view.
    ///
    /// For a hyperbolic domain these are the samples outside the region of its
    /// model, such as those outside the disk or beyond the ends of the arms of
    /// a star, and for a spherical domain those on or outside the rim of the ball. The
    /// background is never shaded. A Euclidean domain has no such sample.
    pub fn background(mut self, colour: Colour) -> Self {
        self.options.background = colour;
        self
    }

    /// Sets the fold cap, the largest number of steps that the fold of one
    /// sample may take.
    ///
    /// A sample that still lies outside the fundamental domain after that many
    /// steps counts as unconverged. The cap must be at most 100000. A cap of 0
    /// leaves every sample outside the fundamental domain unconverged.
    pub fn max_folds(mut self, cap: u32) -> Self {
        self.options.max_folds = cap;
        self
    }

    /// Sets the viewing rotation of the ball of a spherical domain, as three
    /// angles in radians.
    ///
    /// The rotation turns the ball, while the viewer and the light stay fixed.
    /// The yaw turns the front of the ball to the right, then the pitch turns
    /// it up, and then the roll turns the image counterclockwise, each about a
    /// fixed axis of the screen. Each angle must be finite. The rotation has no
    /// effect on a hyperbolic or Euclidean domain. A rotation other than zero is
    /// refused together with a [`view`](RenderOptionsBuilder::view), for every
    /// domain.
    pub fn rotation(mut self, yaw: f64, pitch: f64, roll: f64) -> Self {
        self.options.rotation = [yaw, pitch, roll];
        self
    }

    /// Sets the direction from the ball of a spherical domain to the light.
    ///
    /// The direction is in the coordinates of the screen, with the first axis
    /// to the right, the second axis up, and the third axis toward the viewer.
    /// Its length has no effect. Each component must be finite, and at least
    /// one must be other than zero. The light has no effect on a hyperbolic or
    /// Euclidean domain.
    pub fn light(mut self, direction: DVec3) -> Self {
        self.options.light = direction;
        self
    }

    /// Sets the shading of the ball of a spherical domain.
    ///
    /// The shading applies to every sample of the ball, including the border
    /// samples, and never to the background. It has no effect on a hyperbolic
    /// or Euclidean domain.
    pub fn shading(mut self, shading: Shading) -> Self {
        self.options.shading = shading;
        self
    }

    /// Sets the model of the hyperbolic plane in which a hyperbolic domain is
    /// drawn.
    ///
    /// Every model is accepted, apart from an angle, a number of arms, or a
    /// length of the arms outside the range that [`HyperbolicModel`] states.
    /// Samples outside the region of the model, such
    /// as those outside the Klein disk, take the background colour, and so do
    /// samples far along a wide band or next to the real axis far from `i`,
    /// whose position in the Poincare disk rounds onto its edge. The model has
    /// no effect on a Euclidean or spherical domain.
    pub fn model(mut self, model: HyperbolicModel) -> Self {
        self.options.model = model;
        self
    }

    /// Sets the centre corner, a vertex of the domain that the image shows at
    /// its centre in place of the centre of the domain.
    ///
    /// The corner is the entry at position `corner`, counted from 0, of the
    /// vertices of the domain, which is also the position of its angle among
    /// the corner angles of the domain. The view moves the tiling so that the
    /// corner shows where the view without a centre corner shows the centre of
    /// the domain: at the centre of the image in every geometry and hyperbolic
    /// model, and on the ball the viewing rotation then turns the centred ball.
    /// The view adds no turn about the corner, and the tiling, its fill, and
    /// its borders stay the same.
    ///
    /// Every position is accepted here, because the builder has no domain.
    /// [`Renderer::new`](crate::Renderer::new) refuses a position that the
    /// domain does not have. A centre corner is refused together with a
    /// [`view`](RenderOptionsBuilder::view).
    pub fn centre(mut self, corner: u32) -> Self {
        self.options.centre = Some(corner);
        self
    }

    /// Sets the view, the part of the tiling that the image shows.
    ///
    /// The view gives the point of the tiling at the middle of the image, the
    /// turn of the picture about it, and the magnification, so it takes the
    /// place of a centre corner and of the viewing rotation of the ball. It
    /// moves only the tiling. The light, the size of the image, and the
    /// hyperbolic model stay as the other options set them. A border in
    /// [`BorderUnit::Pixels`] keeps its width in the image at every zoom.
    ///
    /// A view together with a [`centre`](RenderOptionsBuilder::centre) or with
    /// a [`rotation`](RenderOptionsBuilder::rotation) other than zero is
    /// refused, for every domain. [`Renderer::new`](crate::Renderer::new)
    /// checks the centre of the view, because the builder has no domain.
    pub fn view(mut self, view: View) -> Self {
        self.options.view = Some(view);
        self
    }

    /// Checks the options and returns them.
    ///
    /// The options are checked in the order size, sample grid, border width,
    /// fold cap, rotation, light, model, and view, and the first value outside
    /// its accepted range is reported. The rotation, the light, and the model
    /// are checked for every domain, although not every domain reads them.
    ///
    /// # Errors
    ///
    /// Returns an error of kind
    /// [`ErrorKind::InvalidOption`](crate::ErrorKind::InvalidOption) for a
    /// width or height of 0, a sample grid of 0, a negative or non-finite
    /// border width, a rotation angle that is not finite, a light direction
    /// that is the zero vector or has a component that is not finite, an angle,
    /// a number, or a length of the arms of the model outside its range, or a view
    /// together with a centre corner or a rotation other than zero, and of kind
    /// [`ErrorKind::LimitExceeded`](crate::ErrorKind::LimitExceeded) for a
    /// value above its limit.
    pub fn build(self) -> Result<RenderOptions> {
        let options = self.options;
        check_size(options.width, options.height)?;
        if options.samples == 0 {
            return Err(Error::empty_grid());
        }
        if options.samples > LARGEST_GRID {
            return Err(Error::large_grid(options.samples));
        }
        let border = options.border_width;
        if !border.is_finite() || border < 0.0 {
            return Err(Error::negative_border(border));
        }
        if border > LARGEST_BORDER_WIDTH {
            return Err(Error::wide_border(border));
        }
        if options.max_folds > LARGEST_FOLD_CAP {
            return Err(Error::large_cap(options.max_folds));
        }
        if let Some(&angle) = options.rotation.iter().find(|angle| !angle.is_finite()) {
            return Err(Error::rotation_angle(angle));
        }
        let light = options.light;
        let largest = light.abs().max_element();
        if !light.is_finite() || largest == 0.0 {
            return Err(Error::light_direction());
        }
        check_model(options.model)?;
        let turned = options.rotation.iter().any(|&angle| angle != 0.0);
        if options.view.is_some() && (options.centre.is_some() || turned) {
            return Err(Error::two_views());
        }
        let scaled = light / largest;
        Ok(RenderOptions {
            light: scaled / scaled.length(),
            ..options
        })
    }
}

fn check_model(model: HyperbolicModel) -> Result<()> {
    let ends = match model {
        HyperbolicModel::BentBand { angle, ends } => {
            if !(SMALLEST_BEND..=LARGEST_BEND).contains(&angle) {
                return Err(Error::bend_angle(angle));
            }
            ends
        }
        HyperbolicModel::Star { arms, ends } => {
            if !(FEWEST_ARMS..=MOST_ARMS).contains(&arms) {
                return Err(Error::arm_count(arms));
            }
            ends
        }
        HyperbolicModel::Disk
        | HyperbolicModel::HalfPlane
        | HyperbolicModel::Band
        | HyperbolicModel::Klein
        | HyperbolicModel::Ring { .. } => return Ok(()),
    };
    match ends {
        ArmEnds::Rounded { length } if !(SHORTEST_ARMS..=LONGEST_ARMS).contains(&length) => {
            Err(Error::arm_length(length))
        }
        ArmEnds::OffTheEdge | ArmEnds::Rounded { .. } => Ok(()),
    }
}

pub(crate) fn check_size(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 {
        return Err(Error::empty_size(width, height));
    }
    if width > LARGEST_SIDE || height > LARGEST_SIDE {
        return Err(Error::large_side(width, height));
    }
    if u64::from(width) * u64::from(height) > LARGEST_PIXELS {
        return Err(Error::many_pixels(width, height));
    }
    Ok(())
}

pub(crate) fn check_rows(
    first_row: u32,
    length: usize,
    row_bytes: usize,
    height: u32,
) -> Result<()> {
    if length == 0 || !length.is_multiple_of(row_bytes) {
        return Err(Error::partial_rows(length, row_bytes));
    }
    let rows = u64::try_from(length / row_bytes).unwrap_or(u64::MAX);
    let last = u64::from(first_row).saturating_add(rows - 1);
    if last >= u64::from(height) {
        return Err(Error::rows_outside(u64::from(first_row), last, height));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::{
        ArmEnds, BorderUnit, HyperbolicModel, RenderOptions, RenderOptionsBuilder, Shading,
    };
    use crate::colour::{Colour, Fill};
    use crate::error::ErrorKind;
    use crate::view::View;

    fn builder() -> RenderOptionsBuilder {
        RenderOptions::builder(Fill::One(Colour::WHITE))
    }

    fn accepted(builder: RenderOptionsBuilder) -> RenderOptions {
        match builder.build() {
            Ok(options) => options,
            Err(error) => panic!("rejected: {error}"),
        }
    }

    fn rejected(builder: RenderOptionsBuilder, kind: ErrorKind, text: &str) {
        match builder.build() {
            Ok(options) => panic!("accepted {options:?}, expected {text}"),
            Err(error) => {
                assert_eq!(error.kind(), kind, "{error}");
                assert_eq!(error.to_string(), text);
            }
        }
    }

    #[test]
    fn builder_starts_from_the_defaults() {
        let options = accepted(builder());
        assert_eq!((options.width(), options.height()), (512, 512));
        assert_eq!(options.samples, 4);
        assert_eq!(options.border_width.to_bits(), 1.0_f64.to_bits());
        assert_eq!(options.border_unit, BorderUnit::Pixels);
        assert_eq!(options.border_colour, Colour::BLACK);
        assert_eq!(options.background, Colour::WHITE);
        assert_eq!(options.max_folds, 1500);
        assert_eq!(options.rotation, [0.0; 3]);
        let length = 6.0_f64.sqrt() / 2.0;
        assert_eq!(options.light, DVec3::new(-0.5, 0.5, 1.0) / length);
        assert_eq!(options.shading, Shading::Phong);
        assert_eq!(options.model, HyperbolicModel::Disk);
        assert_eq!(options.centre, None);
        assert_eq!(options.view, None);
        assert_eq!(options.fill, Fill::One(Colour::WHITE));
    }

    #[test]
    fn rotation_accepts_finite_angles_and_rejects_the_first_angle_that_is_not_finite() {
        let options = accepted(builder().rotation(-1.0e300, 0.5, 7.0));
        assert_eq!(options.rotation, [-1.0e300, 0.5, 7.0]);
        for (value, shown) in [
            (f64::NAN, "NaN"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
        ] {
            for slot in 0..3 {
                let mut angles = [0.25; 3];
                angles[slot] = value;
                let [yaw, pitch, roll] = angles;
                rejected(
                    builder().rotation(yaw, pitch, roll),
                    ErrorKind::InvalidOption,
                    &format!(
                        "cannot build render options: the rotation angle {shown} is not finite"
                    ),
                );
            }
        }
        rejected(
            builder().rotation(1.0, f64::INFINITY, f64::NAN),
            ErrorKind::InvalidOption,
            "cannot build render options: the rotation angle inf is not finite",
        );
    }

    #[test]
    fn light_rejects_a_component_that_is_not_finite_and_the_zero_direction() {
        let text = "cannot build render options: the light direction is zero or not finite";
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for slot in 0..3 {
                let mut components = [1.0; 3];
                components[slot] = value;
                rejected(
                    builder().light(DVec3::from_array(components)),
                    ErrorKind::InvalidOption,
                    text,
                );
            }
        }
        rejected(builder().light(DVec3::ZERO), ErrorKind::InvalidOption, text);
        rejected(
            builder().light(-DVec3::ZERO),
            ErrorKind::InvalidOption,
            text,
        );
    }

    #[test]
    fn light_is_normalized_without_overflow_or_underflow() {
        const LENGTH_BOUND: f64 = 9e-16;
        let pairs = [
            (DVec3::new(1.0e300, 1.0e300, 0.0), DVec3::new(1.0, 1.0, 0.0)),
            (DVec3::new(1.0e-310, 0.0, 0.0), DVec3::X),
            (DVec3::new(-4.0, 4.0, 8.0), DVec3::new(-1.0, 1.0, 2.0)),
        ];
        let mut largest = (0.0_f64, DVec3::ZERO);
        for (direction, plain) in pairs {
            let found = accepted(builder().light(direction)).light;
            let expected = accepted(builder().light(plain)).light;
            assert_eq!(
                found.to_array().map(f64::to_bits),
                expected.to_array().map(f64::to_bits)
            );
            let error = (found.length() - 1.0).abs();
            if error >= largest.0 {
                largest = (error, direction);
            }
        }
        println!(
            "normalized light: largest distance of the length from 1 {:e} for {:?}, bound {LENGTH_BOUND:e}, margin {:.1}",
            largest.0,
            largest.1,
            LENGTH_BOUND / largest.0
        );
        assert!(largest.0 <= LENGTH_BOUND, "{largest:?}");
        assert_eq!(
            accepted(builder().light(DVec3::new(1.0e-310, 0.0, 0.0))).light,
            DVec3::X
        );
    }

    #[test]
    fn shading_is_kept() {
        assert_eq!(
            accepted(builder().shading(Shading::Flat)).shading,
            Shading::Flat
        );
        assert_eq!(
            accepted(builder().shading(Shading::Phong)).shading,
            Shading::Phong
        );
    }

    #[test]
    fn model_is_kept() {
        for model in [
            HyperbolicModel::Disk,
            HyperbolicModel::HalfPlane,
            HyperbolicModel::Band,
            HyperbolicModel::Klein,
        ] {
            assert_eq!(accepted(builder().model(model)).model, model);
        }
    }

    #[test]
    fn arms_accept_their_ranges_and_reject_one_past_them() {
        let rounded = |length| ArmEnds::Rounded { length };
        let bent_band = |angle, ends| HyperbolicModel::BentBand { angle, ends };
        let star = |arms, ends| HyperbolicModel::Star { arms, ends };
        assert_eq!(ArmEnds::default(), ArmEnds::OffTheEdge);
        for model in [
            bent_band(30, ArmEnds::OffTheEdge),
            bent_band(180, rounded(5)),
            star(3, rounded(11)),
            star(8, ArmEnds::OffTheEdge),
        ] {
            assert_eq!(accepted(builder().model(model)).model, model);
        }
        let bend = "between the arms is not between 30 and 180 degrees";
        let count = "of arms is not between 3 and 8";
        let length = "of the arms is not between 5 and 11";
        for (model, detail) in [
            (bent_band(29, rounded(4)), format!("the angle 29 {bend}")),
            (
                bent_band(181, ArmEnds::OffTheEdge),
                format!("the angle 181 {bend}"),
            ),
            (
                star(2, ArmEnds::OffTheEdge),
                format!("the number 2 {count}"),
            ),
            (star(9, rounded(12)), format!("the number 9 {count}")),
            (star(5, rounded(4)), format!("the length 4 {length}")),
            (
                bent_band(90, rounded(12)),
                format!("the length 12 {length}"),
            ),
        ] {
            rejected(
                builder().model(model),
                ErrorKind::InvalidOption,
                &format!("cannot build render options: {detail}"),
            );
        }
    }

    #[test]
    fn centre_is_kept_for_every_position() {
        for corner in [0, 1, 3, u32::MAX] {
            assert_eq!(accepted(builder().centre(corner)).centre, Some(corner));
        }
    }

    #[test]
    fn view_is_kept_and_refused_beside_a_centre_corner_or_a_rotation() {
        let view = View::HOME;
        assert_eq!(accepted(builder().view(view)).view, Some(view));
        assert_eq!(
            accepted(builder().view(view).rotation(0.0, -0.0, 0.0)).view,
            Some(view)
        );
        for other in [
            builder().centre(0),
            builder().rotation(0.0, 0.0, 1.0e-300),
            builder().rotation(0.5, 0.0, 0.0),
        ] {
            rejected(
                other.view(view),
                ErrorKind::InvalidOption,
                "cannot build render options: a view excludes a centre corner and a rotation",
            );
        }
    }

    #[test]
    fn size_accepts_its_limits_and_rejects_one_past_them() {
        for (width, height) in [(1, 1), (16384, 4096), (4096, 16384), (8192, 8192)] {
            let options = accepted(builder().size(width, height));
            assert_eq!((options.width(), options.height()), (width, height));
        }
        rejected(
            builder().size(0, 512),
            ErrorKind::InvalidOption,
            "cannot build render options: the image size 0x512 is empty",
        );
        rejected(
            builder().size(512, 0),
            ErrorKind::InvalidOption,
            "cannot build render options: the image size 512x0 is empty",
        );
        rejected(
            builder().size(16385, 512),
            ErrorKind::LimitExceeded,
            "cannot build render options: the image size 16385x512 is larger than 16384 pixels on a side",
        );
        rejected(
            builder().size(512, 16385),
            ErrorKind::LimitExceeded,
            "cannot build render options: the image size 512x16385 is larger than 16384 pixels on a side",
        );
        rejected(
            builder().size(16384, 4097),
            ErrorKind::LimitExceeded,
            "cannot build render options: the image size 16384x4097 has more than 67108864 pixels",
        );
        rejected(
            builder().size(16384, 8192),
            ErrorKind::LimitExceeded,
            "cannot build render options: the image size 16384x8192 has more than 67108864 pixels",
        );
    }

    #[test]
    fn samples_accept_their_limits_and_reject_one_past_them() {
        assert_eq!(accepted(builder().samples(1)).samples, 1);
        assert_eq!(accepted(builder().samples(16)).samples, 16);
        rejected(
            builder().samples(0),
            ErrorKind::InvalidOption,
            "cannot build render options: the sample grid 0 is empty",
        );
        rejected(
            builder().samples(17),
            ErrorKind::LimitExceeded,
            "cannot build render options: the sample grid 17 is larger than 16",
        );
    }

    #[test]
    fn border_unit_is_kept() {
        for unit in [BorderUnit::Pixels, BorderUnit::Intrinsic] {
            assert_eq!(accepted(builder().border_unit(unit)).border_unit, unit);
        }
    }

    #[test]
    fn border_width_accepts_its_limits_and_rejects_values_past_them_in_either_unit() {
        for unit in [BorderUnit::Pixels, BorderUnit::Intrinsic] {
            let builder = || builder().border_unit(unit);
            assert_eq!(accepted(builder().border_width(0.0)).border_width, 0.0);
            assert_eq!(
                accepted(builder().border_width(1024.0)).border_width,
                1024.0
            );
            rejected(
                builder().border_width(-1.0),
                ErrorKind::InvalidOption,
                "cannot build render options: the border width -1 is negative or not finite",
            );
            rejected(
                builder().border_width(f64::NAN),
                ErrorKind::InvalidOption,
                "cannot build render options: the border width NaN is negative or not finite",
            );
            rejected(
                builder().border_width(f64::INFINITY),
                ErrorKind::InvalidOption,
                "cannot build render options: the border width inf is negative or not finite",
            );
            rejected(
                builder().border_width(1025.0),
                ErrorKind::LimitExceeded,
                "cannot build render options: the border width 1025 is larger than 1024",
            );
            rejected(
                builder().border_width(1024.5),
                ErrorKind::LimitExceeded,
                "cannot build render options: the border width 1024.5 is larger than 1024",
            );
        }
    }

    #[test]
    fn max_folds_accepts_its_limits_and_rejects_one_past_them() {
        assert_eq!(accepted(builder().max_folds(0)).max_folds, 0);
        assert_eq!(accepted(builder().max_folds(100_000)).max_folds, 100_000);
        rejected(
            builder().max_folds(100_001),
            ErrorKind::LimitExceeded,
            "cannot build render options: the fold cap 100001 is larger than 100000",
        );
    }

    #[test]
    fn colours_and_fill_are_kept() {
        let red = Colour::from_srgb8(255, 0, 0);
        let fill = Fill::Parity([red, Colour::BLACK]);
        let options = accepted(
            RenderOptions::builder(fill.clone())
                .border_colour(red)
                .background(Colour::BLACK),
        );
        assert_eq!(options.fill, fill);
        assert_eq!(options.border_colour, red);
        assert_eq!(options.background, Colour::BLACK);
    }

    #[test]
    fn build_reports_the_first_failing_option_in_table_order() {
        rejected(
            builder()
                .size(0, 0)
                .samples(0)
                .border_width(f64::NAN)
                .max_folds(u32::MAX),
            ErrorKind::InvalidOption,
            "cannot build render options: the image size 0x0 is empty",
        );
        rejected(
            builder().samples(17).border_width(-1.0).max_folds(u32::MAX),
            ErrorKind::LimitExceeded,
            "cannot build render options: the sample grid 17 is larger than 16",
        );
        rejected(
            builder().border_width(2000.0).max_folds(u32::MAX),
            ErrorKind::LimitExceeded,
            "cannot build render options: the border width 2000 is larger than 1024",
        );
        rejected(
            builder()
                .max_folds(u32::MAX)
                .rotation(f64::NAN, 0.0, 0.0)
                .light(DVec3::ZERO),
            ErrorKind::LimitExceeded,
            "cannot build render options: the fold cap 4294967295 is larger than 100000",
        );
        rejected(
            builder().rotation(0.0, 0.0, f64::NAN).light(DVec3::ZERO),
            ErrorKind::InvalidOption,
            "cannot build render options: the rotation angle NaN is not finite",
        );
    }
}
