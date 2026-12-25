use core::f64::consts::PI;

use escher_geometry::hyperbolic;
use glam::{DMat3, DVec3};
use num_complex::Complex64;

use super::complex::{complex, vector};
use crate::error::MapFault;
use crate::mirror_tile::MirrorTile;

#[derive(Clone, Debug)]
pub(crate) struct Tile {
    pub(crate) vertices: Vec<DVec3>,
    pub(crate) corners: Vec<Complex64>,
    pub(crate) orders: Vec<u32>,
    pub(crate) angles: Vec<f64>,
    pub(crate) covectors: Vec<DVec3>,
}

pub(crate) fn disk(point: DVec3) -> Complex64 {
    complex(hyperbolic::to_disk(point))
}

pub(crate) fn about(corner: Complex64, position: Complex64) -> Complex64 {
    (corner - position) / ((Complex64::ONE - corner.conj() * position) * corner)
}

impl Tile {
    pub(crate) fn centred(tile: &MirrorTile) -> Result<(Self, DMat3), MapFault> {
        let own = tile.corners();
        let centre = own.iter().map(|corner| corner.vertex).sum();
        let centre = hyperbolic::normalize_point(centre).map_err(MapFault::Geometry)?;
        let recentre = hyperbolic::inverse(hyperbolic::translation(centre));
        let vertices: Vec<DVec3> = own.iter().map(|corner| recentre * corner.vertex).collect();
        let count = vertices.len();
        let covectors = (0..count)
            .map(|side| {
                let before = vertices[(side + count - 1) % count];
                let normal = hyperbolic::wall_through(before, vertices[side])?;
                let wall = hyperbolic::covector(normal);
                let is_outward = hyperbolic::side(wall, hyperbolic::ORIGIN) < 0.0;
                Ok(if is_outward { wall } else { -wall })
            })
            .collect::<Result<_, _>>()
            .map_err(MapFault::Geometry)?;
        let centred = Self {
            corners: vertices.iter().map(|&vertex| disk(vertex)).collect(),
            orders: own.iter().map(|corner| corner.order).collect(),
            angles: own
                .iter()
                .map(|corner| PI / f64::from(corner.order))
                .collect(),
            vertices,
            covectors,
        };
        Ok((centred, recentre))
    }

    pub(crate) fn count(&self) -> usize {
        self.vertices.len()
    }

    pub(crate) fn before(&self, corner: usize) -> usize {
        (corner + self.count() - 1) % self.count()
    }

    pub(crate) fn after(&self, corner: usize) -> usize {
        (corner + 1) % self.count()
    }

    pub(crate) fn about_corner(&self, corner: usize, position: Complex64) -> Complex64 {
        about(self.corners[corner], position)
    }

    pub(crate) fn farthest_side(&self, position: Complex64) -> Option<(usize, f64)> {
        let point = hyperbolic::from_disk(vector(position))?;
        self.covectors
            .iter()
            .map(|&covector| hyperbolic::side(covector, point))
            .enumerate()
            .reduce(|most, next| if next.1 > most.1 { next } else { most })
    }
}
