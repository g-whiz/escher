use escher_render::{PicturePlacement, WholeFaceFill};

use crate::tiles::Tiles;

#[derive(Clone, Debug, Default)]
pub(crate) struct Fits {
    polygons: Option<WholeFaceFill>,
}

impl Fits {
    pub(crate) fn of(tiles: &Tiles) -> Self {
        Self {
            polygons: tiles.polygons(),
        }
    }

    pub(crate) fn scale(&self, slot: usize, [width, height]: [u32; 2]) -> f64 {
        let polygons = self.polygons.as_ref();
        polygons
            .zip(u32::try_from(slot).ok())
            .and_then(|(polygons, picture)| polygons.picture_fit(picture, width, height))
            .unwrap_or(1.0)
    }
}

pub(crate) fn fitted(placement: PicturePlacement, scale: f64) -> PicturePlacement {
    PicturePlacement::nearest(
        scale * placement.offset(),
        placement.angle(),
        scale * placement.scale(),
    )
    .unwrap_or(placement)
}

pub(crate) fn within_reach(placement: PicturePlacement, scale: f64) -> PicturePlacement {
    let shown = fitted(placement, scale).scale();
    if shown > scale * placement.scale() {
        PicturePlacement::nearest(placement.offset(), placement.angle(), shown / scale)
            .unwrap_or(placement)
    } else {
        placement
    }
}
