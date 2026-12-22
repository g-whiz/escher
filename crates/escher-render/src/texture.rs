use glam::{DMat2, DVec2};

use crate::colour::{Colour, Paint};
use crate::error::{Error, Result};
use crate::image::{Frame, Image, Placement, sample};

pub(crate) const LARGEST_OFFSET: f64 = 10.0;
pub(crate) const SMALLEST_SCALE: f64 = 0.05;
pub(crate) const LARGEST_SCALE: f64 = 20.0;

/// The offset, the angle, and the scale of a picture relative to the tile
/// that shows it.
///
/// A [`Paint::Placed`] moves its picture by one. Each tile has a flat polygon,
/// which [`Masks`](crate::Masks) or
/// [`WholeFace::render_mask`](crate::WholeFace::render_mask) draws. The
/// placement moves the picture under that polygon and leaves the polygon where
/// it is, so every copy of the tile shows the picture moved in the same way,
/// and a mirrored copy shows it mirrored. The picture is scaled and turned
/// about its centre and then shifted.
///
/// # Examples
///
/// ```
/// use escher_render::PicturePlacement;
/// use glam::DVec2;
///
/// let placement = PicturePlacement::new(DVec2::new(0.25, 0.0), 0.5, 1.5)?;
/// assert_eq!(placement.scale(), 1.5);
/// assert_eq!(PicturePlacement::default(), PicturePlacement::new(DVec2::ZERO, 0.0, 1.0)?);
/// # Ok::<(), escher_render::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PicturePlacement {
    offset: DVec2,
    angle: f64,
    scale: f64,
}

impl PicturePlacement {
    /// Returns the placement with the given offset, angle, and scale.
    ///
    /// The offset is the shift of the picture to the right and down, as the
    /// mask of the tile shows it, in units of the shorter side of the picture,
    /// so it stays the same for a picture of another size. Each coordinate
    /// lies between -10 and 10. The angle is the clockwise turn on the mask, in
    /// radians. The scale is the magnification, from 0.05 to 20.
    ///
    /// # Errors
    ///
    /// Returns an error of kind
    /// [`ErrorKind::InvalidOption`](crate::ErrorKind::InvalidOption) for the
    /// first of these causes: a coordinate of the offset is NaN or outside its
    /// range, the angle is not finite, or the scale is NaN or outside its
    /// range.
    pub fn new(offset: DVec2, angle: f64, scale: f64) -> Result<Self> {
        let accepted = -LARGEST_OFFSET..=LARGEST_OFFSET;
        if let Some(coordinate) = offset
            .to_array()
            .into_iter()
            .find(|coordinate| !accepted.contains(coordinate))
        {
            return Err(Error::picture_offset(coordinate));
        }
        if !angle.is_finite() {
            return Err(Error::picture_angle(angle));
        }
        if !(SMALLEST_SCALE..=LARGEST_SCALE).contains(&scale) {
            return Err(Error::picture_scale(scale));
        }
        Ok(Self {
            offset,
            angle,
            scale,
        })
    }

    /// Returns the shift to the right and down, in units of the shorter side
    /// of the picture.
    #[must_use]
    pub fn offset(self) -> DVec2 {
        self.offset
    }

    /// Returns the clockwise turn on the mask, in radians.
    #[must_use]
    pub fn angle(self) -> f64 {
        self.angle
    }

    /// Returns the magnification.
    #[must_use]
    pub fn scale(self) -> f64 {
        self.scale
    }
}

impl Default for PicturePlacement {
    /// Returns the placement that leaves the picture where
    /// [`Paint::Image`] shows it: no offset, no turn, and the scale 1.
    fn default() -> Self {
        Self {
            offset: DVec2::ZERO,
            angle: 0.0,
            scale: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Transform {
    frame: Frame,
    offset: DVec2,
    inverse: DMat2,
}

impl Transform {
    fn new(placement: PicturePlacement, frame: Frame) -> Self {
        Self {
            frame,
            offset: placement.offset,
            inverse: DMat2::from_angle(-placement.angle) * (1.0 / placement.scale),
        }
    }

    fn apply(&self, position: DVec2) -> DVec2 {
        let relative = self.frame.relative(position) - self.offset;
        self.frame.position(self.inverse * relative)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shown {
    Solid(Colour),
    Texture(Texture),
}

impl Shown {
    pub(crate) fn of(
        paint: Paint,
        placement: impl FnOnce(&Image) -> Result<Placement>,
    ) -> Result<Self> {
        Ok(match paint {
            Paint::Solid(colour) => Self::Solid(colour),
            Paint::Image(image) => Self::Texture(Texture {
                placement: placement(&image)?,
                image,
                transform: None,
                backing: None,
            }),
            Paint::Placed {
                image,
                placement: moved,
                backing,
            } => {
                let placement = placement(&image)?;
                Self::Texture(Texture {
                    image,
                    placement,
                    transform: Some(Transform::new(moved, placement.frame())),
                    backing,
                })
            }
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Texture {
    image: Image,
    placement: Placement,
    transform: Option<Transform>,
    backing: Option<Colour>,
}

impl Texture {
    pub(crate) fn value(
        &self,
        flat: Option<DVec2>,
        background: Colour,
        linear: &[f64; 256],
    ) -> Colour {
        let behind = self.backing.unwrap_or(background);
        flat.map(|flat| self.placement.position(flat))
            .map(|position| {
                self.transform
                    .map_or(position, |transform| transform.apply(position))
            })
            .and_then(|position| self.placement.inside(position))
            .map_or(behind, |position| {
                Colour::from_linear(sample(&self.image, position, behind.linear(), linear))
            })
    }
}

#[cfg(test)]
impl Texture {
    pub(crate) fn placement(&self) -> Placement {
        self.placement
    }
}
