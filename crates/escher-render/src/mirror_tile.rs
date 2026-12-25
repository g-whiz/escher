use core::f64::consts::PI;

use escher_domain::{FundamentalDomain, PairingKind};
use glam::{DVec2, DVec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Extent {
    Whole,
    Half,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TileCorner {
    pub(crate) vertex: DVec3,
    pub(crate) order: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MirrorTile {
    corners: Vec<TileCorner>,
    extent: Extent,
}

impl MirrorTile {
    pub(crate) fn whole(corners: Vec<TileCorner>) -> Option<Self> {
        (corners.len() >= 3).then_some(Self {
            corners,
            extent: Extent::Whole,
        })
    }

    pub(crate) fn of(domain: &FundamentalDomain) -> Option<Self> {
        let corners = domain
            .vertices()
            .iter()
            .copied()
            .zip(domain.corner_angles());
        let is_mirror = |kind| matches!(kind, PairingKind::Mirror);
        if domain.sides().iter().all(|side| is_mirror(side.kind())) {
            return Self::whole(
                corners
                    .map(|(vertex, angle)| TileCorner {
                        vertex,
                        order: corner_order(angle),
                    })
                    .collect(),
            );
        }
        let count = corners.len();
        if count < 4 || !count.is_multiple_of(2) {
            return None;
        }
        let last = count / 2;
        Some(Self {
            corners: corners
                .enumerate()
                .filter(|&(index, _)| index == 0 || index >= last)
                .map(|(index, (vertex, angle))| {
                    let is_on_the_axis = index == 0 || index == last;
                    TileCorner {
                        vertex,
                        order: corner_order(if is_on_the_axis { angle / 2.0 } else { angle }),
                    }
                })
                .collect(),
            extent: Extent::Half,
        })
    }

    pub(crate) fn corners(&self) -> &[TileCorner] {
        &self.corners
    }

    pub(crate) fn extent(&self) -> Extent {
        self.extent
    }

    pub(crate) fn unfolded(&self, own: &[DVec2]) -> Vec<DVec2> {
        match (self.extent, own) {
            (Extent::Half, &[start, end, ref rest @ ..]) => [start]
                .into_iter()
                .chain(rest.iter().rev().map(|&corner| reflect(corner, start, end)))
                .chain([end])
                .chain(rest.iter().copied())
                .collect(),
            _ => own.to_vec(),
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the rounded quotient of pi and a corner angle is a corner order from 1 to a few hundred, and a cast saturates any other value"
)]
pub(crate) fn corner_order(angle: f64) -> u32 {
    (PI / angle).round() as u32
}

pub(crate) fn foot(point: DVec2, start: DVec2, end: DVec2) -> DVec2 {
    let direction = end - start;
    start + direction * ((point - start).dot(direction) / direction.length_squared())
}

pub(crate) fn reflect(point: DVec2, start: DVec2, end: DVec2) -> DVec2 {
    2.0 * foot(point, start, end) - point
}
