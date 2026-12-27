use core::f64::consts::{FRAC_PI_2, PI, TAU};

use escher_domain::{FundamentalDomain, Orientation};
use escher_geometry::hyperbolic::{self, StarMap, StarPosition, distance};
use escher_signature::Geometry;
use glam::{DMat2, DVec2, DVec3};

use crate::options::{ArmEnds, HyperbolicModel, LONGEST_ARMS, RenderOptions};
use crate::screen::{ACCURATE_DISTANCE, MARGIN};
use crate::view::{HYPERBOLIC_REACH, View};

const OUTLINE_STEP: f64 = 0.01;

const DISTANCE_AT_THE_BORDER: f64 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Arm {
    direction: f64,
    half_gaps: [f64; 2],
}

#[derive(Clone, Debug, PartialEq)]
struct Arms {
    each: Vec<Arm>,
    ends: ArmEnds,
    axis: f64,
}

impl Arms {
    fn of(model: HyperbolicModel) -> Option<Self> {
        match model {
            HyperbolicModel::BentBand { angle, ends } => {
                let half = f64::from(angle).to_radians() / 2.0;
                Some(Self {
                    each: vec![
                        Arm {
                            direction: -FRAC_PI_2 - half,
                            half_gaps: [PI - half, half],
                        },
                        Arm {
                            direction: -FRAC_PI_2 + half,
                            half_gaps: [half, PI - half],
                        },
                    ],
                    ends,
                    axis: -FRAC_PI_2,
                })
            }
            HyperbolicModel::Star { arms, ends } => {
                let half = PI / f64::from(arms);
                Some(Self {
                    each: (0..arms)
                        .map(|arm| Arm {
                            direction: FRAC_PI_2 + TAU * f64::from(arm) / f64::from(arms),
                            half_gaps: [half; 2],
                        })
                        .collect(),
                    ends,
                    axis: FRAC_PI_2,
                })
            }
            HyperbolicModel::Disk
            | HyperbolicModel::HalfPlane
            | HyperbolicModel::Band
            | HyperbolicModel::Klein
            | HyperbolicModel::Ring { .. } => None,
        }
    }

    #[expect(
        clippy::expect_used,
        reason = "the options hold 2 to 8 arms at least 30 degrees apart, which the map accepts"
    )]
    fn map(&self) -> StarMap {
        let directions: Vec<f64> = self.each.iter().map(|arm| arm.direction).collect();
        StarMap::new(&directions).expect("internal error: the arms of a model make a star map")
    }

    fn length(&self) -> f64 {
        f64::from(match self.ends {
            ArmEnds::OffTheEdge => LONGEST_ARMS,
            ArmEnds::Rounded { length } => length,
        })
    }

    fn extent(&self) -> f64 {
        let gap = 1.0 - (self.length() / 2.0).tanh();
        self.each.iter().map(|_| gap.ln().abs() + FRAC_PI_2).sum()
    }

    fn bounding_box(&self, map: &StarMap) -> (DVec2, DVec2) {
        let radius = (self.length() / 2.0).tanh();
        let gap = 1.0 - radius;
        let mut corners = (DVec2::INFINITY, DVec2::NEG_INFINITY);
        for (index, arm) in self.each.iter().enumerate() {
            for (half_gap, sign) in arm.half_gaps.into_iter().zip([-1.0, 1.0]) {
                let last = (half_gap / gap).asinh();
                let steps = (last / OUTLINE_STEP).ceil();
                let numbers = (0_u32..).map(f64::from).take_while(|&step| step <= steps);
                for step in numbers {
                    let angle = gap * (last * step / steps).sinh();
                    let half_sine = (angle / 2.0).sin();
                    let u = DVec2::new(
                        gap + 2.0 * radius * half_sine * half_sine,
                        -sign * radius * angle.sin(),
                    );
                    if let Some(position) = map.position(index, u) {
                        corners = (corners.0.min(position), corners.1.max(position));
                    }
                }
            }
        }
        corners
    }
}

fn on_the_middle(distance: f64) -> DVec2 {
    DVec2::new(1.0 - (distance / 2.0).tanh(), 0.0)
}

fn pan_limit(length: f64) -> f64 {
    HYPERBOLIC_REACH.min(ACCURATE_DISTANCE - length).max(0.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Missing {
    Outside,
    Undecided,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StarShape {
    map: StarMap,
    centre: DVec2,
    pixel: f64,
    length: f64,
    depth_at_tips: f64,
    extent: f64,
}

impl StarShape {
    pub(crate) fn of(options: &RenderOptions) -> Option<Self> {
        let arms = Arms::of(options.model)?;
        let map = arms.map();
        let image = DVec2::new(f64::from(options.width), f64::from(options.height));
        let (centre, pixel) = match arms.ends {
            ArmEnds::OffTheEdge => {
                let at_the_border = (0..arms.each.len())
                    .filter_map(|arm| map.position(arm, on_the_middle(DISTANCE_AT_THE_BORDER)))
                    .map(|position| (2.0 * position.abs() / image).max_element());
                (DVec2::ZERO, at_the_border.fold(f64::INFINITY, f64::min))
            }
            ArmEnds::Rounded { .. } => {
                let (lowest, highest) = arms.bounding_box(&map);
                let room = image - 2.0 * MARGIN * image.min_element();
                (
                    (lowest + highest) / 2.0,
                    ((highest - lowest) / room).max_element(),
                )
            }
        };
        let length = arms.length();
        Some(Self {
            map,
            centre,
            pixel,
            length,
            depth_at_tips: (length / 2.0).cosh().powi(-2),
            extent: arms.extent(),
        })
    }

    pub(crate) fn pixel(&self) -> f64 {
        self.pixel
    }

    pub(crate) fn pan_limit(&self) -> f64 {
        pan_limit(self.length)
    }

    pub(crate) fn locate(&self, position: DVec2) -> Result<(DVec3, DMat2), Missing> {
        let position = position + self.centre;
        if position.length() > self.extent {
            return Err(Missing::Outside);
        }
        match self.map.locate(position) {
            StarPosition::Inside { arm, u, jacobian } => {
                if 2.0 * u.x - u.length_squared() < self.depth_at_tips {
                    return Err(Missing::Outside);
                }
                let point = self.map.point(arm, u).ok_or(Missing::Outside)?;
                Ok((point, jacobian))
            }
            StarPosition::Outside => Err(Missing::Outside),
            StarPosition::Undecided => Err(Missing::Undecided),
        }
    }
}

pub(crate) fn start_view(
    domain: &FundamentalDomain,
    model: HyperbolicModel,
    corner: Option<u32>,
) -> Option<View> {
    let Some(arms) = Arms::of(model).filter(|_| domain.geometry() == Geometry::Hyperbolic) else {
        return Some(View::HOME);
    };
    let vertices = domain.vertices();
    let index = match corner {
        Some(position) => {
            let index = usize::try_from(position).ok()?;
            let distance = from_origin(*vertices.get(index)?);
            (distance <= pan_limit(arms.length())).then_some(index)?
        }
        None => match best_corner(domain, arms.each.len()) {
            Some(index) => index,
            None => return Some(View::HOME),
        },
    };
    let centre = vertices[index];
    let next = vertices[(index + 1) % vertices.len()];
    let toward = hyperbolic::inverse(hyperbolic::translation(centre)) * next;
    View::new(centre, arms.axis - toward.y.atan2(toward.x), 1.0).ok()
}

fn from_origin(vertex: DVec3) -> f64 {
    distance(hyperbolic::ORIGIN, vertex)
}

fn best_corner(domain: &FundamentalDomain, arms: usize) -> Option<usize> {
    let count = f64::from(u32::try_from(arms).ok()?);
    let row = |order: f64| {
        if order % count == 0.0 {
            0
        } else if (2.0 * order) % count == 0.0 {
            1
        } else {
            2
        }
    };
    corner_orders(domain)
        .into_iter()
        .zip(domain.vertices())
        .enumerate()
        .filter(|(_, (_, vertex))| from_origin(**vertex) <= pan_limit(f64::from(LONGEST_ARMS)))
        .map(|(index, (order, _))| (index, order))
        .min_by(|&(first, one), &(second, other)| {
            row(one)
                .cmp(&row(other))
                .then(other.total_cmp(&one))
                .then(first.cmp(&second))
        })
        .map(|(index, _)| index)
}

fn corner_orders(domain: &FundamentalDomain) -> Vec<f64> {
    let sides = domain.sides();
    let count = sides.len();
    let mut cycles: Vec<usize> = (0..count).collect();
    for (index, side) in sides.iter().enumerate() {
        let [start, end] = [(index + count - 1) % count, index];
        let partner = side.partner();
        let [first, last] = [(partner + count - 1) % count, partner];
        let images = match side.orientation() {
            Orientation::Reversing => [first, last],
            Orientation::Preserving => [last, first],
        };
        for (vertex, image) in [start, end].into_iter().zip(images) {
            let (kept, replaced) = (cycles[vertex], cycles[image]);
            for cycle in cycles.iter_mut().filter(|cycle| **cycle == replaced) {
                *cycle = kept;
            }
        }
    }
    let angles = domain.corner_angles();
    let whole = if domain.reverses_orientation() {
        PI
    } else {
        TAU
    };
    cycles
        .iter()
        .map(|&cycle| {
            let around: f64 = cycles
                .iter()
                .zip(&angles)
                .filter(|&(&other, _)| other == cycle)
                .map(|(_, angle)| angle)
                .sum();
            (whole / around).round()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{ArmEnds, Arms, DISTANCE_AT_THE_BORDER, HyperbolicModel, StarShape, corner_orders};
    use crate::colour::{Colour, Fill};
    use crate::golden_images::domain_with_aspect;
    use crate::options::RenderOptions;

    #[test]
    fn arms_off_the_edge_leave_the_image_by_the_chosen_distance() {
        let ends = ArmEnds::OffTheEdge;
        let models = (3..=8)
            .map(|arms| HyperbolicModel::Star { arms, ends })
            .chain((30..=180).map(|angle| HyperbolicModel::BentBand { angle, ends }));
        for model in models {
            for (width, height) in [(1600, 900), (900, 1600), (500, 500)] {
                let options = RenderOptions::builder(Fill::One(Colour::WHITE))
                    .size(width, height)
                    .model(model)
                    .build();
                let shape = options.ok().and_then(|options| StarShape::of(&options));
                let Some((shape, arms)) = shape.zip(Arms::of(model)) else {
                    panic!("{model:?} has no shape");
                };
                assert_eq!(shape.centre, DVec2::ZERO);
                let half = DVec2::new(f64::from(width), f64::from(height)) / 2.0;
                let radius = (DISTANCE_AT_THE_BORDER / 2.0).tanh();
                let places: Vec<f64> = (0..arms.each.len())
                    .filter_map(|arm| shape.map.position(arm, DVec2::X * (1.0 - radius)))
                    .map(|position| (position.abs() / shape.pixel / half).max_element())
                    .collect();
                assert_eq!(places.len(), arms.each.len());
                let nearest = places.iter().copied().fold(f64::INFINITY, f64::min);
                assert!((nearest - 1.0).abs() < 1.0e-12, "{model:?}: {places:?}");
            }
        }
    }

    #[test]
    fn extent_holds_the_whole_shape_of_every_length() {
        for length in 5..=11 {
            let ends = ArmEnds::Rounded { length };
            let models = (3..=8)
                .map(|arms| HyperbolicModel::Star { arms, ends })
                .chain((30..=180).map(|angle| HyperbolicModel::BentBand { angle, ends }));
            for model in models {
                let Some(arms) = Arms::of(model) else {
                    panic!("{model:?} has no arms");
                };
                let (lowest, highest) = arms.bounding_box(&arms.map());
                let farthest = lowest.abs().max(highest.abs()).length();
                let extent = arms.extent();
                assert!(farthest < extent, "{model:?}: {farthest} and {extent}");
                assert!(extent < 100.0, "{model:?}: {extent}");
            }
        }
    }

    #[test]
    fn corner_orders_count_the_turns_of_the_tiling_about_each_corner() {
        for (text, orders) in [
            ("*732", &[7.0, 3.0, 2.0][..]),
            ("*642", &[6.0, 4.0, 2.0]),
            ("*22222", &[2.0; 5]),
            ("732", &[7.0, 2.0, 3.0, 2.0]),
            ("642", &[6.0, 2.0, 4.0, 2.0]),
            ("3333", &[3.0; 6]),
        ] {
            assert_eq!(
                corner_orders(&domain_with_aspect(text, None)),
                orders,
                "{text}"
            );
        }
    }
}
