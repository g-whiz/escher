use core::f64::consts::{FRAC_PI_2, LN_2, PI, TAU};
use core::ops::RangeInclusive;

use glam::{DMat2, DVec2, DVec3};
use num_complex::Complex64;

use super::holomorphic_jacobian;
use crate::error::{Error, Result};

const ARMS: RangeInclusive<usize> = 2..=8;

const SMALLEST_GAP: f64 = 1e-5;

const RESIDUAL_FACTOR: f64 = 64.0;

const POLISHED_FACTOR: f64 = 4.0;

const NEARER: f64 = 0.9;

const SMALLEST_SQUARE: f64 = 1e-290;

const LARGEST_START_RADIUS: f64 = 0.9;

const NEWTON_STEPS: usize = 40;

const LARGEST_NEWTON_STEP: f64 = 1.0;

const BOUNDARY_STEPS: usize = 40;

const LARGEST_BOUNDARY_STEP: f64 = 0.5;

const LARGEST_BOUNDARY_GROWTH: f64 = 4.0;

const PATH_STEPS: usize = 600;

const PATH_CORRECTIONS: usize = 10;

const PATH_TOLERANCE: f64 = 1e-7;

const PATH_CONTRACTION: f64 = 0.6;

const LARGEST_FIRST_CORRECTION: f64 = 0.7;

const LARGEST_LATER_CORRECTION: f64 = 0.35;

const FIRST_PATH_FACTOR: f64 = 0.25;

const SMALLEST_PATH_FACTOR: f64 = 0.05;

const LARGEST_PATH_FACTOR: f64 = 0.9999;

const NEGLIGIBLE_PULL: f64 = 1e-6;

/// The map from the hyperbolic plane to a picture with several arms that
/// meet in the middle, and its inverse.
///
/// Use it to draw the plane as a star with 3 to 8 arms, or, with 2 arms, as a
/// band with a bend. Every arm is a strip that runs to infinity. With the arms in the directions `d_i`, unit complex
/// numbers, the map sends the position `z` of the Poincare disk, the model of
/// the plane inside the unit circle, to the picture position
///
/// ```text
/// f(z) = -sum_i d_i log(1 - z / d_i)
/// ```
///
/// so the centre of the disk goes to `0`, and the point `d_i` of the unit
/// circle to the far end of arm `i`, whose width tends to pi. The formula
/// follows the star map of V. Bulatov, "Conformal Models of the Hyperbolic
/// Geometry", 2010, <https://www.bulatov.org/math/1001/index.html>, with
/// factors `d_i` that this type chooses for arms of equal width. The map is holomorphic, which means that it only
/// turns and scales a small neighbourhood of each point.
///
/// A point is given by the number `arm` of an arm, from 0 in the order of
/// the directions, and the complex number `u = 1 - z / d_arm`, as the vector
/// of its real and its imaginary part. Far along an arm, `u` is small and
/// keeps every digit of the position, while `z` rounds onto the unit circle.
/// The point lies in the plane when `2 u.x - |u|^2`, which equals
/// `1 - |z|^2`, is positive.
///
/// No proof is known that the arms have these directions and widths, that the
/// map gives different points different positions, or that the search of
/// [`StarMap::locate`] finds every point. Numerical checks support all three.
/// That function checks each result and reports what it cannot confirm.
///
/// # Examples
///
/// ```
/// use core::f64::consts::{FRAC_PI_2, TAU};
///
/// use escher_geometry::hyperbolic::{ORIGIN, StarMap, StarPosition, distance};
/// use glam::DVec2;
///
/// let directions = [0.0, 1.0, 2.0].map(|arm| FRAC_PI_2 + TAU * arm / 3.0);
/// let star = StarMap::new(&directions)?;
///
/// let StarPosition::Inside { arm, u, .. } = star.locate(DVec2::new(0.0, 5.0)) else {
///     return Err("the position lies in the first arm".into());
/// };
/// assert_eq!(arm, 0);
/// let point = star.point(arm, u).ok_or("a point of the plane")?;
/// assert!(distance(ORIGIN, point) > 4.0);
///
/// assert_eq!(star.locate(DVec2::new(0.0, -5.0)), StarPosition::Outside);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct StarMap {
    arms: Vec<Arm>,
}

/// The place in the hyperbolic plane that a position of a star picture shows,
/// as [`StarMap::locate`] finds it.
///
/// Match on it to draw the pattern, the background, or a sign of a failed
/// search. A picture has no other kind of position, so the enum is
/// exhaustive. The example of [`StarMap`] shows a use.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(
    clippy::exhaustive_enums,
    reason = "a position is in the shape, is not, or is undecided, and a renderer handles each case in its own way"
)]
pub enum StarPosition {
    /// The position shows a point of the plane.
    Inside {
        /// The number of the arm from which `u` is measured, the one whose far
        /// end is nearest to the point in the Poincare disk, or nearly so.
        arm: usize,
        /// The number `1 - z / d` for the disk position `z` of the point and
        /// the direction `d` of the arm. [`StarMap::point`] turns it into a
        /// point of the hyperboloid.
        u: DVec2,
        /// The Jacobian of the disk position in the picture position, the
        /// matrix of the partial derivatives. Its first column is the
        /// derivative in the first coordinate of the picture.
        jacobian: DMat2,
    },
    /// The position lies outside the shape and shows no point.
    Outside,
    /// The search confirmed neither of the two.
    Undecided,
}

#[derive(Clone, Debug, PartialEq)]
struct Arm {
    direction: Complex64,
    offset: Complex64,
    slope: Complex64,
    half_arcs: [f64; 2],
    others: Vec<OtherArm>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OtherArm {
    index: usize,
    angle: f64,
    half_angle_turn: Complex64,
    turn: Complex64,
    gap: Complex64,
}

struct Value {
    image: Complex64,
    slope: Complex64,
    curvature: Complex64,
}

struct BoundaryValue {
    image: Complex64,
    nearer: Option<(usize, f64)>,
}

enum Descent {
    Root(StarPosition),
    Left { arm: usize, s: Complex64 },
    Stalled,
}

impl StarMap {
    /// Creates the map for arms in the given directions, in radians from the
    /// first axis of the picture towards the second.
    ///
    /// Use equally spaced directions for a star, and two directions for a
    /// bent band. The order of the directions numbers the arms.
    ///
    /// # Examples
    ///
    /// ```
    /// use core::f64::consts::PI;
    ///
    /// use escher_geometry::ErrorKind;
    /// use escher_geometry::hyperbolic::StarMap;
    ///
    /// assert!(StarMap::new(&[0.0, PI]).is_ok());
    /// let error = StarMap::new(&[0.0]).map_err(|error| error.kind());
    /// assert_eq!(error, Err(ErrorKind::InvalidArms));
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error of the kind
    /// [`ErrorKind::InvalidArms`](crate::ErrorKind::InvalidArms) for fewer
    /// than 2 or more than 8 directions, for a direction that is NaN or
    /// infinite, and for two directions less than `1e-5` apart.
    pub fn new(directions: &[f64]) -> Result<Self> {
        if !ARMS.contains(&directions.len()) || !directions.iter().all(|angle| angle.is_finite()) {
            return Err(Error::invalid_arms());
        }
        let directions: Vec<f64> = directions
            .iter()
            .map(|&angle| Complex64::cis(angle).arg())
            .collect();
        let arms: Vec<Arm> = (0..directions.len())
            .map(|index| Arm::new(&directions, index))
            .collect();
        let apart = |other: &OtherArm| remainder(other.angle).abs() >= SMALLEST_GAP;
        if arms.iter().flat_map(|arm| &arm.others).all(apart) {
            Ok(Self { arms })
        } else {
            Err(Error::invalid_arms())
        }
    }

    /// Returns the picture position of a point, or [`None`] when `u` gives no
    /// point of the plane, the map has no such arm, or a coordinate is too large
    /// for an [`f64`].
    ///
    /// Use it to find the outline of a shape, or where the picture shows a
    /// known point. The type [`StarMap`] explains `arm` and `u`. The result is
    /// most accurate for the arm whose far end is nearest to the point.
    ///
    /// # Examples
    ///
    /// ```
    /// use core::f64::consts::PI;
    ///
    /// use escher_geometry::hyperbolic::StarMap;
    /// use glam::DVec2;
    ///
    /// let band = StarMap::new(&[0.0, PI])?;
    /// let centre = band.position(0, DVec2::X).ok_or("a point of the plane")?;
    /// assert!(centre.length() < 1e-15);
    /// assert_eq!(band.position(0, DVec2::ZERO), None);
    /// assert_eq!(band.position(2, DVec2::X), None);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn position(&self, arm: usize, u: DVec2) -> Option<DVec2> {
        let u = Complex64::new(u.x, u.y);
        let arm = self.arms.get(arm).filter(|_| depth(u) > 0.0)?;
        let image = arm.direction * arm.value(log(u), u).image;
        Some(DVec2::new(image.re, image.im)).filter(|position| position.is_finite())
    }

    /// Returns the point of the hyperboloid of a point of the picture, or
    /// [`None`] when `u` gives no point of the plane, the map has no such arm,
    /// or a coordinate is too large for an [`f64`].
    ///
    /// Use it on the result of [`StarMap::locate`]. The hyperboloid holds the
    /// points of the plane as vectors in three dimensions, as the module
    /// [`hyperbolic`](crate::hyperbolic) describes. The type [`StarMap`]
    /// explains `arm` and `u`. The function computes the size of the point
    /// from `u`, so a point far along an arm keeps its digits.
    ///
    /// # Examples
    ///
    /// ```
    /// use core::f64::consts::PI;
    ///
    /// use escher_geometry::hyperbolic::{ORIGIN, StarMap};
    /// use glam::DVec2;
    ///
    /// let band = StarMap::new(&[0.0, PI])?;
    /// assert_eq!(band.point(0, DVec2::X), Some(ORIGIN));
    /// assert_eq!(band.point(0, DVec2::new(-1.0, 0.0)), None);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn point(&self, arm: usize, u: DVec2) -> Option<DVec3> {
        let u = Complex64::new(u.x, u.y);
        let depth = depth(u);
        let arm = self.arms.get(arm).filter(|_| depth > 0.0)?;
        let plane = arm.direction * (1.0 - u) * (2.0 / depth);
        Some(DVec3::new(plane.re, plane.im, (2.0 - depth) / depth))
            .filter(|point| point.is_finite())
    }

    /// Returns the place that a position of the picture shows.
    ///
    /// Use it for each sample of an image. The function searches the point
    /// numerically and confirms what it returns, with the machine epsilon
    /// `e`, [`f64::EPSILON`], and the tolerance `t = 64 e (1 + |position|)`:
    ///
    /// - [`StarPosition::Inside`] only when the point lies in the plane and
    ///   the map sends it to within `t` of the position.
    /// - [`StarPosition::Outside`] only when a point `z` of the unit circle
    ///   exists from whose image the position lies in the direction `z`, to
    ///   within `t` sideways. Numerical checks support, but do not prove, that
    ///   such a position shows no point.
    /// - [`StarPosition::Undecided`] otherwise, for a NaN or infinite
    ///   coordinate, and for a position whose length is too large for an
    ///   [`f64`].
    ///
    /// A position within about `t` of the edge of the shape can count as
    /// inside or outside. The search takes a bounded number of steps.
    ///
    /// # Examples
    ///
    /// ```
    /// use core::f64::consts::PI;
    ///
    /// use escher_geometry::hyperbolic::{StarMap, StarPosition};
    /// use glam::DVec2;
    ///
    /// let band = StarMap::new(&[0.0, PI])?;
    /// assert!(matches!(band.locate(DVec2::new(9.0, 1.5)), StarPosition::Inside { arm: 0, .. }));
    /// assert_eq!(band.locate(DVec2::new(9.0, 1.6)), StarPosition::Outside);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn locate(&self, position: DVec2) -> StarPosition {
        let w = Complex64::new(position.x, position.y);
        if !w.norm().is_finite() {
            return StarPosition::Undecided;
        }
        let (start, s) = self.guess(w);
        match self.descend(w, start, s) {
            Descent::Root(found) => found,
            Descent::Left { arm, s }
                if self
                    .certificate(w, arm, self.boundary_guess(w, arm, s))
                    .is_some() =>
            {
                StarPosition::Outside
            }
            Descent::Left { .. } | Descent::Stalled => self.follow(w),
        }
    }

    fn count(&self) -> f64 {
        self.arms.iter().map(|_| 1.0).sum()
    }

    fn guess(&self, w: Complex64) -> (usize, Complex64) {
        let mut start = 0;
        let mut target = self.arms[0].target(w);
        for (index, arm) in self.arms.iter().enumerate().skip(1) {
            let other = arm.target(w);
            if other.re > target.re {
                (start, target) = (index, other);
            }
        }
        let arm = &self.arms[start];
        let far = arm.offset - target;
        if far.re < -LN_2 {
            let bend = arm.slope * far.exp();
            return (start, far - bend / (1.0 + bend));
        }
        let z = target / self.count();
        (
            start,
            log(1.0 - z * (LARGEST_START_RADIUS / z.norm()).min(1.0)),
        )
    }

    fn boundary_guess(&self, w: Complex64, arm: usize, s: Complex64) -> f64 {
        let [before, after] = self.arms[arm].half_arcs;
        let angle = if s.re < -LN_2 {
            let beyond = (s.im.abs() - FRAC_PI_2).max(0.0);
            let rate = self.count() / 2.0 - s.re;
            (1.0 - s.exp()).arg() - (beyond / rate).copysign(s.im)
        } else {
            self.arms[arm].target(w).arg()
        };
        angle.max(-before).min(after)
    }

    fn descend(&self, w: Complex64, start: usize, first: Complex64) -> Descent {
        let unit = f64::EPSILON * (1.0 + w.norm());
        let (mut index, mut s, mut u) = (start, first, first.exp());
        let mut last = f64::INFINITY;
        for _ in 0..NEWTON_STEPS {
            if !is_in_plane(s, u) {
                return Descent::Left { arm: index, s };
            }
            if let Some((nearer, v)) = self.arms[index].nearer(u) {
                (index, s, u) = (nearer, log(v), v);
                continue;
            }
            let arm = &self.arms[index];
            let value = arm.value(s, u);
            let rest = arm.target(w) - value.image;
            let residual = rest.norm();
            if residual <= RESIDUAL_FACTOR * unit
                && (residual <= POLISHED_FACTOR * unit || residual >= last / 2.0)
            {
                return Descent::Root(StarPosition::Inside {
                    arm: index,
                    u: DVec2::new(u.re, u.im),
                    jacobian: holomorphic_jacobian(u / value.slope),
                });
            }
            last = residual;
            let newton = -rest / value.slope;
            let halley = newton / (1.0 + newton * value.curvature / (2.0 * value.slope));
            s += halley * (LARGEST_NEWTON_STEP / halley.norm()).min(1.0);
            u = s.exp();
        }
        Descent::Stalled
    }

    fn certificate(&self, w: Complex64, start: usize, first: f64) -> Option<(usize, f64)> {
        let tolerance = RESIDUAL_FACTOR * f64::EPSILON * (1.0 + w.norm());
        let (mut index, mut angle) = (start, remainder(first));
        for _ in 0..BOUNDARY_STEPS {
            let arm = &self.arms[index];
            let value = arm.boundary_value(angle);
            if let Some(nearer) = value.nearer {
                (index, angle) = nearer;
                continue;
            }
            let rest = (arm.target(w) - value.image) * Complex64::cis(-angle);
            let (outward, sideways) = (rest.re, rest.im);
            if sideways.abs() <= tolerance {
                return (outward > 0.0).then_some((index, angle));
            }
            let step = sideways / (self.count() / 2.0 + outward.max(0.0));
            let growth = if (step > 0.0) == (angle > 0.0) {
                LARGEST_BOUNDARY_GROWTH
            } else {
                0.5
            };
            let limit = (growth * angle.abs()).min(LARGEST_BOUNDARY_STEP);
            angle = remainder(angle + step.max(-limit).min(limit));
        }
        None
    }

    fn follow(&self, w: Complex64) -> StarPosition {
        let count = self.count();
        let mut pull = 4.0 * w.norm() + count;
        let (mut confirmed, mut factor) = (4.0 * pull, FIRST_PATH_FACTOR);
        let mut index = 0;
        let mut s = log(1.0 - self.arms[0].target(w) / (pull + count));
        let mut reach = [f64::INFINITY; 2];
        for _ in 0..PATH_STEPS {
            let corrected = self.correct(w, index, s, pull, reach);
            reach = [LARGEST_FIRST_CORRECTION, LARGEST_LATER_CORRECTION];
            let inside = match corrected {
                Some((next, u)) if is_in_plane(next, u) => corrected,
                Some((_, u)) if self.certificate(w, index, (1.0 - u).arg()).is_some() => {
                    return StarPosition::Outside;
                }
                Some(_) | None => None,
            };
            let Some((next, u)) = inside else {
                if factor > LARGEST_PATH_FACTOR {
                    return StarPosition::Undecided;
                }
                factor = factor.sqrt();
                pull = confirmed * factor;
                continue;
            };
            s = next;
            if let Some((nearer, v)) = self.arms[index].nearer(u) {
                (index, s) = (nearer, log(v));
            }
            if pull <= 0.0 {
                return match self.descend(w, index, s) {
                    Descent::Root(found) => found,
                    Descent::Left { .. } | Descent::Stalled => StarPosition::Undecided,
                };
            }
            confirmed = pull;
            factor = (factor * factor).max(SMALLEST_PATH_FACTOR);
            pull *= factor;
            if pull < NEGLIGIBLE_PULL * count * u.norm() {
                pull = 0.0;
            }
        }
        StarPosition::Undecided
    }

    fn correct(
        &self,
        w: Complex64,
        index: usize,
        start: Complex64,
        pull: f64,
        reach: [f64; 2],
    ) -> Option<(Complex64, Complex64)> {
        let arm = &self.arms[index];
        let mut s = start;
        let mut limit = reach[0];
        for _ in 0..PATH_CORRECTIONS {
            let u = s.exp();
            let value = arm.value(s, u);
            let rest = arm.target(w) - value.image - pull * (1.0 - u);
            let step = -rest / (value.slope + pull * u);
            let length = step.norm();
            if length.is_nan() || length > limit {
                return None;
            }
            s += step;
            if length < PATH_TOLERANCE {
                return Some((s, s.exp()));
            }
            limit = reach[1].min(PATH_CONTRACTION * length);
        }
        None
    }
}

impl Arm {
    fn new(directions: &[f64], index: usize) -> Self {
        let direction = directions[index];
        let others: Vec<OtherArm> = directions
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != index)
            .map(|(other, &towards)| {
                let angle = direction - towards;
                let half_angle_turn = Complex64::cis(angle / 2.0);
                OtherArm {
                    index: other,
                    angle,
                    half_angle_turn,
                    turn: Complex64::cis(angle),
                    gap: Complex64::new(0.0, -2.0 * half_angle_turn.im) * half_angle_turn,
                }
            })
            .collect();
        Self {
            direction: Complex64::cis(direction),
            half_arcs: [1.0, -1.0].map(|sign: f64| {
                others
                    .iter()
                    .map(|other| (sign * other.angle).rem_euclid(TAU) / 2.0)
                    .fold(PI, f64::min)
            }),
            offset: others
                .iter()
                .map(|other| -other.turn.conj() * log(other.gap))
                .sum(),
            slope: others.iter().map(|other| other.gap.inv()).sum(),
            others,
        }
    }

    fn target(&self, w: Complex64) -> Complex64 {
        self.direction.conj() * w
    }

    fn nearer(&self, u: Complex64) -> Option<(usize, Complex64)> {
        let mut least = NEARER * u.norm_sqr();
        let mut nearer = None;
        for other in &self.others {
            let v = other.convert(u);
            let size = v.norm_sqr();
            if size < least {
                least = size;
                nearer = Some((other.index, v));
            }
        }
        nearer
    }

    fn value(&self, s: Complex64, u: Complex64) -> Value {
        let mut image = -s;
        let (mut inverses, mut squares) = (Complex64::ZERO, Complex64::ZERO);
        for other in &self.others {
            let v = other.convert(u);
            let size = v.norm_sqr();
            let inverse = v.conj() / size;
            image -= other.turn.conj() * Complex64::new(size.ln() / 2.0, v.im.atan2(v.re));
            inverses += inverse;
            squares += other.turn * inverse * inverse;
        }
        let bend = inverses * u;
        Value {
            image,
            slope: 1.0 + bend,
            curvature: bend - squares * u * u,
        }
    }

    fn boundary_value(&self, angle: f64) -> BoundaryValue {
        let half_angle_turn = Complex64::cis(angle / 2.0);
        let mut image = -boundary_log(half_angle_turn.im, angle);
        let mut least = NEARER * half_angle_turn.im.abs();
        let mut nearer = None;
        for other in &self.others {
            let sine = half_angle_turn.re * other.half_angle_turn.im
                + half_angle_turn.im * other.half_angle_turn.re;
            let from_other = remainder(angle + other.angle);
            image -= other.turn.conj() * boundary_log(sine, from_other);
            if sine.abs() < least {
                least = sine.abs();
                nearer = Some((other.index, from_other));
            }
        }
        BoundaryValue { image, nearer }
    }
}

impl OtherArm {
    fn convert(&self, u: Complex64) -> Complex64 {
        self.gap + self.turn * u
    }
}

fn boundary_log(half_sine: f64, angle: f64) -> Complex64 {
    Complex64::new(
        (2.0 * half_sine.abs()).ln(),
        (angle - PI.copysign(angle)) / 2.0,
    )
}

fn remainder(angle: f64) -> f64 {
    if angle.abs() <= PI {
        angle
    } else {
        angle - TAU * (angle / TAU).round()
    }
}

fn depth(u: Complex64) -> f64 {
    2.0 * u.re - u.norm_sqr()
}

fn is_in_plane(s: Complex64, u: Complex64) -> bool {
    s.im.abs() < FRAC_PI_2 && depth(u) > 0.0
}

fn log(value: Complex64) -> Complex64 {
    let square = value.norm_sqr();
    let modulus = if square > SMALLEST_SQUARE {
        square.ln() / 2.0
    } else {
        value.norm().ln()
    };
    Complex64::new(modulus, value.im.atan2(value.re))
}

#[cfg(test)]
mod tests {
    use core::f64::consts::{FRAC_PI_2, PI, TAU};

    use glam::DVec2;
    use num_complex::Complex64;

    use super::{Descent, StarMap, StarPosition};
    use crate::ErrorKind;

    fn star(count: u32) -> StarMap {
        let directions: Vec<f64> = (0..count)
            .map(|arm| FRAC_PI_2 + TAU * f64::from(arm) / f64::from(count))
            .collect();
        StarMap::new(&directions).expect("equally spaced directions differ")
    }

    fn assert_auto_traits<T: Send + Sync + 'static>() {}

    #[test]
    fn star_map_and_star_position_are_send_sync_and_static() {
        assert_auto_traits::<StarMap>();
        assert_auto_traits::<StarPosition>();
    }

    #[test]
    fn new_rejects_a_wrong_number_of_arms_and_equal_or_infinite_directions() {
        let nine: Vec<f64> = (0..9).map(f64::from).map(|arm| arm / 2.0).collect();
        for directions in [
            [].as_slice(),
            &[1.0],
            &nine,
            &[0.0, f64::NAN],
            &[f64::INFINITY, 0.0],
            &[1.0, 1.0],
            &[0.0, 1.0, TAU],
            &[0.0, 0.9e-5],
            &[0.9e-5, TAU],
        ] {
            let kind = StarMap::new(directions).map_err(|error| error.kind());
            assert_eq!(kind, Err(ErrorKind::InvalidArms), "{directions:?}");
        }
        assert!(StarMap::new(&nine[..8]).is_ok());
        assert!(StarMap::new(&[0.0, 1.1e-5]).is_ok());
    }

    #[test]
    fn new_keeps_the_direction_of_a_large_angle() {
        for angle in [1e15, -1e300] {
            let map = StarMap::new(&[angle, angle.sin().atan2(angle.cos()) + 1.0])
                .expect("the directions differ");
            let gap = map.arms[0].direction - Complex64::cis(angle);
            assert!(gap.norm() < 1e-15, "{angle}: {gap}");
        }
    }

    #[test]
    fn position_and_point_return_none_outside_the_plane_and_for_a_missing_arm() {
        let map = star(3);
        for u in [DVec2::ZERO, DVec2::new(2.0, 0.0), DVec2::Y, DVec2::NAN] {
            assert_eq!(map.position(0, u), None, "{u}");
            assert_eq!(map.point(0, u), None, "{u}");
        }
        assert_eq!(map.position(3, DVec2::X), None);
        assert_eq!(map.point(3, DVec2::X), None);
    }

    #[test]
    fn follow_alone_finds_the_same_places_as_locate() {
        let bent = StarMap::new(&[0.0, PI / 6.0]).expect("the directions differ");
        let mut met = [0_u32; 2];
        for map in [star(3), star(5), star(8), bent] {
            for row in -12..=12 {
                for column in -12..=12 {
                    let position = 0.83 * DVec2::new(f64::from(column), f64::from(row));
                    let found = map.follow(Complex64::new(position.x, position.y));
                    match (found, map.locate(position)) {
                        (StarPosition::Outside, StarPosition::Outside) => met[0] += 1,
                        (
                            StarPosition::Inside { arm, u, .. },
                            StarPosition::Inside {
                                arm: expected_arm,
                                u: expected,
                                ..
                            },
                        ) => {
                            let (z, expected_z) = (
                                map.arms[arm].direction * (1.0 - Complex64::new(u.x, u.y)),
                                map.arms[expected_arm].direction
                                    * (1.0 - Complex64::new(expected.x, expected.y)),
                            );
                            assert!((z - expected_z).norm() < 1e-12, "{position}");
                            met[1] += 1;
                        }
                        (found, expected) => panic!("{position}: {found:?} {expected:?}"),
                    }
                }
            }
        }
        assert!(met.iter().all(|&count| count > 500), "{met:?}");
    }

    fn certificate_rest(map: &StarMap, w: Complex64, arm: usize, angle: f64) -> Complex64 {
        let z = map.arms[arm].direction * Complex64::cis(angle);
        let image: Complex64 = map
            .arms
            .iter()
            .map(|arm| -arm.direction * (1.0 - arm.direction.conj() * z).ln())
            .sum();
        (w - image) * z.conj()
    }

    #[test]
    fn certificate_holds_for_positions_that_the_first_angle_must_not_overshoot() {
        for (directions, w) in [
            (
                [0.0, 1.175_231_117_165_727_7],
                Complex64::new(-14.491_573_073_153_397, 8.013_288_371_587_878),
            ),
            ([0.0, PI], Complex64::new(-1.75, -7.9167)),
            (
                [-FRAC_PI_2 - PI / 12.0, -FRAC_PI_2 + PI / 12.0],
                Complex64::new(-1.864, 37.4466),
            ),
        ] {
            let map = StarMap::new(&directions).expect("the directions differ");
            let (start, s) = map.guess(w);
            let Descent::Left { arm, s } = map.descend(w, start, s) else {
                panic!("the search for {w} leaves the disk");
            };
            let first = map.boundary_guess(w, arm, s);
            let (arm, angle) = map
                .certificate(w, arm, first)
                .expect("a certificate without the path");
            let rest = certificate_rest(&map, w, arm, angle);
            assert!(
                rest.re > 0.0 && rest.im.abs() < 1e-12,
                "{w}, first {first}, angle {angle}: {rest}"
            );
        }
    }

    #[test]
    fn certificate_reduces_a_first_angle_of_more_than_a_turn() {
        let map = StarMap::new(&[0.0, 1.175_231_117_165_727_7]).expect("the directions differ");
        let w = Complex64::new(-14.491_573_073_153_397, 8.013_288_371_587_878);
        for turns in [-1.0, 0.0, 1.0, 2.0] {
            if let Some((arm, angle)) = map.certificate(w, 1, 2.015 + TAU * turns) {
                let rest = certificate_rest(&map, w, arm, angle);
                assert!(
                    rest.re > 0.0 && rest.im.abs() < 1e-12,
                    "{turns} turns, angle {angle}: {rest}"
                );
            } else {
                panic!("no certificate after {turns} turns");
            }
        }
    }

    #[test]
    fn position_returns_far_points_that_locate_finds() {
        let map = StarMap::new(&[0.0, PI]).expect("the directions differ");
        for x in [100.0, 340.0, 400.0, 700.0] {
            let position = DVec2::new(x, 0.75);
            let StarPosition::Inside { arm, u, .. } = map.locate(position) else {
                panic!("{position} lies in the first arm");
            };
            let back = map.position(arm, u).expect("the point is in the plane");
            assert!((back - position).length() < 1e-12, "{position}: {back}");
            assert!(map.point(arm, u).is_some(), "{position}");
        }
    }

    #[test]
    fn point_returns_none_when_a_coordinate_overflows() {
        let map = StarMap::new(&[0.0, PI]).expect("the directions differ");
        assert_eq!(map.point(0, DVec2::new(1e-309, 0.0)), None);
        assert!(map.position(0, DVec2::new(1e-309, 0.0)).is_some());
    }

    #[test]
    fn locate_leaves_a_position_without_a_finite_length_undecided() {
        let map = StarMap::new(&[0.0, 0.5]).expect("the directions differ");
        for position in [
            DVec2::new(f64::NAN, 0.0),
            DVec2::new(0.0, f64::NEG_INFINITY),
            DVec2::new(-1.5e308, -1.5e308),
        ] {
            assert_eq!(map.locate(position), StarPosition::Undecided, "{position}");
        }
    }

    #[test]
    fn locate_leaves_a_position_undecided_when_the_path_fails_or_takes_too_many_steps() {
        let beyond_the_smallest_u = DVec2::new(0.0, 1_700.0);
        assert_eq!(
            star(3).locate(beyond_the_smallest_u),
            StarPosition::Undecided
        );
        let narrow = StarMap::new(&[0.0025, 0.0095, 0.0047]).expect("the directions differ");
        let too_many_steps = DVec2::new(300.0, 0.8);
        assert_eq!(narrow.locate(too_many_steps), StarPosition::Undecided);
    }
}
