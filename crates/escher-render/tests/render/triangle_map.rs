use core::f64::consts::{FRAC_PI_2, PI};

use escher_domain::{FundamentalDomain, PairingKind};
use glam::{DVec2, DVec3};

use crate::golden_images::{corner_order, domain_with_settings};

const TERMS: u32 = 45;

const NEAR: f64 = 0.5;

const STEP: f64 = 0.4;

const STEPS: usize = 1000;

const NEWTON_STEPS: usize = 100;

const CONVERGED: f64 = 1e-12;

const HALVINGS: usize = 40;

#[derive(Clone, Copy)]
struct Equation {
    first: f64,
    second: f64,
    third: f64,
}

fn times(left: DVec2, right: DVec2) -> DVec2 {
    DVec2::new(
        left.x * right.x - left.y * right.y,
        left.x * right.y + left.y * right.x,
    )
}

fn divide(left: DVec2, right: DVec2) -> DVec2 {
    times(left, DVec2::new(right.x, -right.y)) / right.length_squared()
}

fn power(base: DVec2, exponent: f64) -> DVec2 {
    let angle = if base.y == 0.0 && base.x < 0.0 {
        PI
    } else {
        base.y.atan2(base.x)
    };
    DVec2::from_angle(exponent * angle) * base.length().powf(exponent)
}

impl Equation {
    fn series(self, at: DVec2) -> [DVec2; 2] {
        let Self {
            first,
            second,
            third,
        } = self;
        let mut term = DVec2::X;
        let mut value = [DVec2::X, DVec2::ZERO];
        for index in 0..TERMS {
            let index = f64::from(index);
            let ratio = (first + index) * (second + index) / ((third + index) * (index + 1.0));
            value[1] += ratio * (index + 1.0) * term;
            term = ratio * times(term, at);
            value[0] += term;
        }
        value
    }

    fn step(self, from: DVec2, offset: DVec2, [value, slope]: [DVec2; 2]) -> [DVec2; 2] {
        let Self {
            first,
            second,
            third,
        } = self;
        let one = DVec2::X;
        let leading = times(from, one - from);
        let middle = one - 2.0 * from;
        let drift = third * one - (first + second + 1.0) * from;
        let square = times(offset, offset);
        let (mut current, mut next) = (value, times(slope, offset));
        let mut sum = value;
        let mut rate = DVec2::ZERO;
        for index in 0..TERMS {
            let index = f64::from(index);
            let known = index * (index - 1.0) + (first + second + 1.0) * index + first * second;
            sum += next;
            rate += (index + 1.0) * next;
            let right = known * times(current, square)
                - (index + 1.0) * times(times(index * middle + drift, next), offset);
            let after = divide(right, leading) / ((index + 1.0) * (index + 2.0));
            (current, next) = (next, after);
        }
        [sum, divide(rate, offset)]
    }

    fn solution(self, exponent: f64, at: DVec2) -> [DVec2; 2] {
        let start = if at.length() <= NEAR {
            at
        } else {
            DVec2::new(0.0, STEP)
        };
        let near = if exponent == 0.0 {
            self
        } else {
            Self {
                first: self.first + exponent,
                second: self.second + exponent,
                third: 1.0 + exponent,
            }
        };
        let [value, slope] = near.series(start);
        let factor = power(start, exponent);
        let result = [
            times(factor, value),
            times(factor, slope + exponent * divide(value, start)),
        ];
        self.moved(result, start, at)
    }

    fn moved(self, mut result: [DVec2; 2], from: DVec2, at: DVec2) -> [DVec2; 2] {
        let mut place = from;
        for _ in 0..STEPS {
            if place == at {
                return result;
            }
            let reach = STEP * place.length().min((place - DVec2::X).length());
            let rest = at - place;
            let offset = rest.clamp_length_max(reach);
            result = self.step(place, offset, result);
            place = if rest.length() <= reach {
                at
            } else {
                place + offset
            };
        }
        panic!("the way from {from} to {at} is too long")
    }
}

type Solutions = [[DVec2; 2]; 2];

fn ratio([[below, below_slope], [above, above_slope]]: Solutions) -> [DVec2; 2] {
    let slope = times(above_slope, below) - times(above, below_slope);
    [divide(above, below), divide(slope, times(below, below))]
}

#[derive(Clone, Copy)]
struct Guess {
    place: DVec2,
    curved: Solutions,
    flat: Solutions,
}

#[derive(Clone, Copy)]
struct Schwarz {
    equation: Equation,
    exponent: f64,
}

impl Schwarz {
    fn new([first, second, third]: [f64; 3]) -> Self {
        let rest = 1.0 - first - second;
        Self {
            equation: Equation {
                first: f64::midpoint(rest, -third),
                second: f64::midpoint(rest, third),
                third: 1.0 - first,
            },
            exponent: first,
        }
    }

    fn solutions(self, half_plane: DVec2) -> Solutions {
        [0.0, self.exponent].map(|exponent| self.equation.solution(exponent, half_plane))
    }

    fn moved(self, solutions: Solutions, from: DVec2, to: DVec2) -> Solutions {
        solutions.map(|solution| self.equation.moved(solution, from, to))
    }

    fn at(self, half_plane: DVec2) -> [DVec2; 2] {
        ratio(self.solutions(half_plane))
    }

    fn far_side(self) -> [DVec2; 3] {
        [1.5, 3.0, 8.0].map(|place| self.at(DVec2::new(place, 0.0))[0])
    }
}

pub(crate) struct TriangleMap {
    curved: Schwarz,
    curved_scale: f64,
    flat: Schwarz,
    flat_scale: f64,
    guesses: Vec<(DVec2, Guess)>,
}

impl TriangleMap {
    pub(crate) fn new(curved: [f64; 3], flat: [f64; 3]) -> Self {
        let (curved, flat) = (Schwarz::new(curved), Schwarz::new(flat));
        let [first, second, third] = curved.far_side();
        let (left, right) = (second - first, third - first);
        let square = 2.0 * left.perp_dot(right);
        let centre = first
            + DVec2::new(
                right.y * left.length_squared() - left.y * right.length_squared(),
                left.x * right.length_squared() - right.x * left.length_squared(),
            ) / square;
        let power = centre.length_squared() - centre.distance_squared(first);
        let [first, _, third] = flat.far_side();
        let corner = first.x - first.y * (third.x - first.x) / (third.y - first.y);
        let mut map = Self {
            curved,
            curved_scale: 1.0 / power.sqrt(),
            flat,
            flat_scale: 1.0 / corner,
            guesses: Vec::new(),
        };
        map.guesses = half_plane_points(24, 40)
            .map(|place| {
                let guess = Guess {
                    place,
                    curved: map.curved.solutions(place),
                    flat: map.flat.solutions(place),
                };
                (map.curved_scale * ratio(guess.curved)[0], guess)
            })
            .collect();
        map
    }

    pub(crate) fn curved_position(&self, half_plane: DVec2) -> DVec2 {
        self.curved_scale * self.curved.at(half_plane)[0]
    }

    pub(crate) fn flat_position(&self, half_plane: DVec2) -> DVec2 {
        self.flat_scale * self.flat.at(half_plane)[0]
    }

    pub(crate) fn map(&self, position: DVec2) -> DVec2 {
        self.flat_scale * self.found(position)[1][0]
    }

    pub(crate) fn slope(&self, position: DVec2) -> DVec2 {
        let [curved, flat] = self.found(position);
        divide(self.flat_scale * flat[1], self.curved_scale * curved[1])
    }

    fn found(&self, position: DVec2) -> [[DVec2; 2]; 2] {
        let gap = |guess: DVec2| guess.distance_squared(position);
        let (_, guess) = self
            .guesses
            .iter()
            .copied()
            .min_by(|left, right| gap(left.0).total_cmp(&gap(right.0)))
            .expect("there are guesses");
        let (mut place, mut curved) = (guess.place, guess.curved);
        for _ in 0..NEWTON_STEPS {
            let [value, slope] = ratio(curved);
            let error = self.curved_scale * value - position;
            if error.length() < CONVERGED {
                let flat = self.flat.moved(guess.flat, guess.place, place);
                return [[value, slope], ratio(flat)];
            }
            let reach = 0.5 * place.length().min((place - DVec2::X).length());
            let step = divide(error, self.curved_scale * slope);
            let mut step = step.clamp_length_max(reach);
            for _ in 0..HALVINGS {
                let mut next = place - step;
                next.y = next.y.max(0.0);
                let moved = self.curved.moved(curved, place, next);
                if (self.curved_scale * ratio(moved)[0]).distance(position) < error.length() {
                    (place, curved) = (next, moved);
                    break;
                }
                step *= 0.5;
            }
        }
        panic!("the inverse at {position} does not converge")
    }
}

pub(crate) fn half_plane_points(turns: u32, radii: i32) -> impl Iterator<Item = DVec2> {
    (-radii..=radii).flat_map(move |radius| {
        (0..=turns).map(move |turn| {
            let angle = PI * f64::from(turn) / f64::from(turns);
            let length = 2.0_f64.powf(0.5 * f64::from(radius) + 0.13);
            let direction = match turn {
                0 => DVec2::X,
                turn if turn == turns => DVec2::NEG_X,
                _ => DVec2::from_angle(angle),
            };
            length * direction
        })
    })
}

fn to_disk(point: DVec3) -> DVec2 {
    point.truncate() / (1.0 + point.z)
}

fn from_disk(position: DVec2) -> DVec3 {
    let square = position.length_squared();
    DVec3::from((2.0 * position, 1.0 + square)) / (1.0 - square)
}

fn conjugate(position: DVec2) -> DVec2 {
    DVec2::new(position.x, -position.y)
}

fn middle_of(points: &[DVec3]) -> DVec3 {
    let sum: DVec3 = points.iter().sum();
    sum / (sum.z * sum.z - sum.truncate().length_squared()).sqrt()
}

#[derive(Clone, Copy)]
struct Frame {
    origin: DVec2,
    turn: DVec2,
}

impl Frame {
    fn new(origin: DVec3, toward: DVec3) -> Self {
        let mut frame = Self {
            origin: to_disk(origin),
            turn: DVec2::X,
        };
        frame.turn = conjugate(frame.position(toward).normalize());
        frame
    }

    fn position(self, point: DVec3) -> DVec2 {
        let place = to_disk(point);
        let below = DVec2::X - times(conjugate(self.origin), place);
        times(self.turn, divide(place - self.origin, below))
    }

    fn point(self, position: DVec2) -> DVec3 {
        let place = times(conjugate(self.turn), position);
        let below = DVec2::X + times(conjugate(self.origin), place);
        from_disk(divide(place + self.origin, below))
    }
}

pub(crate) struct TileMap {
    triangle: TriangleMap,
    copies: Option<u32>,
    frame: Frame,
    is_double: bool,
    corners: Vec<DVec2>,
    turn: DVec2,
    shift: DVec2,
    pub(crate) vertices: Vec<DVec3>,
    pub(crate) outline: Vec<DVec2>,
    pub(crate) polygon: Vec<DVec2>,
}

pub(crate) fn flat_angles(orders: [u32; 3]) -> [f64; 3] {
    let [first, second, third] = orders.map(|order| 1.0 / f64::from(order));
    match orders {
        [_, 3..=u32::MAX, 2] => [1.0 - second - third, second, third],
        [_, 2, 2] => [first, 1.0 - first - third, third],
        _ => [first, second, 1.0 - first - second],
    }
}

fn to_real(value: usize) -> f64 {
    f64::from(u32::try_from(value).expect("the count is small"))
}

pub(crate) fn extent(polygon: &[DVec2]) -> f64 {
    let (low, high) = polygon.iter().fold(
        (DVec2::INFINITY, DVec2::NEG_INFINITY),
        |(low, high), &vertex| (low.min(vertex), high.max(vertex)),
    );
    (high - low).max_element()
}

fn corners_around(radii: &[f64]) -> Vec<DVec3> {
    let place = Frame {
        origin: DVec2::new(-0.13, -0.06),
        turn: DVec2::X,
    };
    let step = 2.0 * PI / to_real(radii.len());
    radii
        .iter()
        .enumerate()
        .map(|(index, radius)| {
            let angle = 0.7 + step * to_real(index);
            place.point((radius / 2.0).tanh() * DVec2::from_angle(angle))
        })
        .collect()
}

const EVENNESS: f64 = 1e-3;

fn fan(vertices: &[DVec3]) -> Vec<(DVec3, f64)> {
    const STEPS: u32 = 7;
    let klein = Frame {
        origin: to_disk(middle_of(vertices)),
        turn: DVec2::X,
    };
    let corners: Vec<DVec2> = vertices
        .iter()
        .map(|&vertex| {
            let place = klein.position(vertex);
            2.0 * place / (1.0 + place.length_squared())
        })
        .collect();
    let step = |index: u32| (f64::from(index) + 0.5) / f64::from(STEPS);
    let mut points = Vec::new();
    for (start, end) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        for ring in 0..STEPS {
            for spoke in 0..STEPS {
                let place = step(ring) * start.lerp(*end, step(spoke));
                let root = (1.0 - place.length_squared()).sqrt();
                let weight = step(ring) * start.perp_dot(*end) / root.powi(3);
                points.push((klein.point(place / (1.0 + root)), weight));
            }
        }
    }
    let total: f64 = points.iter().map(|(_, weight)| weight).sum();
    for (_, weight) in &mut points {
        *weight /= total;
    }
    points
}

fn least_place(cost: impl Fn([f64; 2]) -> f64) -> [f64; 2] {
    const START: f64 = 0.25;
    const STEP: f64 = 0.1;
    let at = |x: f64, y: f64| cost([START + STEP * x, START + STEP * y]);
    let middle = at(0.0, 0.0);
    let along = |low: f64, high: f64| (0.5 * (high - low), low - 2.0 * middle + high);
    let (slope_x, curve_x) = along(at(-1.0, 0.0), at(1.0, 0.0));
    let (slope_y, curve_y) = along(at(0.0, -1.0), at(0.0, 1.0));
    let mixed = 0.25 * (at(1.0, 1.0) - at(1.0, -1.0) - at(-1.0, 1.0) + at(-1.0, -1.0));
    let square = curve_x * curve_y - mixed * mixed;
    [
        START - STEP * (curve_y * slope_x - mixed * slope_y) / square,
        START - STEP * (curve_x * slope_y - mixed * slope_x) / square,
    ]
}

impl TileMap {
    pub(crate) fn of_triangle(domain: &FundamentalDomain) -> Self {
        let is_double = domain
            .sides()
            .iter()
            .any(|side| !matches!(side.kind(), PairingKind::Mirror));
        let (vertices, angles) = (domain.vertices(), domain.corner_angles());
        let (own, shares) = match (vertices.len(), is_double) {
            (3, false) => ([0, 1, 2], [1.0; 3]),
            (4, true) => ([0, 2, 3], [0.5, 0.5, 1.0]),
            (count, _) => panic!("a domain with {count} sides is no triangle and no double of one"),
        };
        let orders = [0, 1, 2].map(|place| corner_order(shares[place] * angles[own[place]]));
        let shape = |[first, second, third]: [f64; 3]| {
            let [across, along] = [second, third].map(|angle| (PI * angle).sin());
            let mut corners = vec![
                DVec2::ZERO,
                DVec2::X,
                across / along * DVec2::from_angle(PI * first),
            ];
            if is_double {
                corners.insert(1, conjugate(corners[2]));
            }
            corners
        };
        let mut outline = shape(flat_angles(orders));
        let [first, last] = [outline[own[0]], outline[own[2]]];
        for corner in &mut outline {
            *corner = divide(*corner - last, first - last);
        }
        let at = |[first, second]: [f64; 2]| {
            let flat = [first, second, 1.0 - first - second];
            Self {
                triangle: TriangleMap::new(orders.map(|order| 1.0 / f64::from(order)), flat),
                copies: None,
                frame: Frame::new(vertices[own[0]], vertices[own[1]]),
                is_double,
                outline: outline.clone(),
                corners: shape(flat),
                turn: DVec2::X,
                shift: DVec2::ZERO,
                vertices: vertices.to_vec(),
                polygon: Vec::new(),
            }
            .laid_on_the_outline()
        };
        let points = fan(&own.map(|index| vertices[index]));
        let cost = |place: [f64; 2]| {
            let angles = [place[0], place[1], 1.0 - place[0] - place[1]];
            let turns: f64 = if is_double {
                let along: f64 = angles[..2]
                    .iter()
                    .map(|angle| (PI - 2.0 * PI * angle).powi(2))
                    .sum();
                along + 2.0 * (PI - PI * angles[2]).powi(2)
            } else {
                angles.iter().map(|angle| (PI - PI * angle).powi(2)).sum()
            };
            at(place).unevenness(&points) + EVENNESS * turns
        };
        assert!(
            !(is_double && orders[..2].contains(&2)),
            "{orders:?}: a corner on the axis is straight"
        );
        let place = least_place(cost);
        for (corner, angle) in [place[0], place[1], 1.0 - place[0] - place[1]]
            .into_iter()
            .enumerate()
        {
            let largest = if is_double && corner < 2 {
                FRAC_PI_2 - 0.05
            } else {
                PI - 0.1
            };
            assert!(
                (0.0..largest).contains(&(PI * angle)),
                "{orders:?}: {place:?}"
            );
        }
        at(place)
    }

    pub(crate) fn of_regular(count: u32, order: u32) -> Self {
        let part = 1.0 / f64::from(count);
        let half = 0.5 / f64::from(order);
        let radius = (1.0 / ((PI * part).tan() * (PI * half).tan())).acosh();
        let radii = vec![radius; usize::try_from(count).expect("the count is small")];
        let vertices = corners_around(&radii);
        let middle = middle_of(&[vertices[0], vertices[vertices.len() - 1]]);
        let corners = (0..count)
            .map(|index| {
                let angle = PI * part * (2.0 * f64::from(index) + 1.0);
                DVec2::from_angle(angle) / (PI * part).cos()
            })
            .collect();
        let triangle = TriangleMap::new([part, 0.5, half], [part, 0.5, 0.5 - part]);
        Self::around_the_centre(triangle, count, vertices, middle, corners)
    }

    pub(crate) fn rhombus(orders: [u32; 2]) -> Vec<DVec3> {
        let [first, second] = orders.map(|order| PI / (2.0 * f64::from(order)));
        let radii = [
            (second.cos() / first.sin()).acosh(),
            (first.cos() / second.sin()).acosh(),
        ];
        corners_around(&[radii[0], radii[1], radii[0], radii[1]])
    }

    pub(crate) fn of_rhombus(orders: [u32; 2], vertices: Vec<DVec3>, first_angle: f64) -> Self {
        let halves = orders.map(|order| 0.5 / f64::from(order));
        let flat = [0.5 * first_angle / PI, 0.5 - 0.5 * first_angle / PI];
        let height = (0.5 * first_angle).tan();
        let corners = vec![
            DVec2::X,
            DVec2::new(0.0, height),
            DVec2::NEG_X,
            DVec2::new(0.0, -height),
        ];
        let toward = vertices[0];
        let triangle = TriangleMap::new([0.5, halves[0], halves[1]], [0.5, flat[0], flat[1]]);
        Self::around_the_centre(triangle, 2, vertices, toward, corners)
    }

    pub(crate) fn evenest_rhombus(orders: [u32; 2], vertices: &[DVec3]) -> Self {
        let points = fan(vertices);
        let variance = |angle: f64| {
            let map = Self::of_rhombus(orders, vertices.to_vec(), angle);
            let turns = 2.0 * (angle * angle + (PI - angle).powi(2));
            map.unevenness(&points) + EVENNESS * turns
        };
        let [low, middle, high] = [1.0, 1.5, 2.0].map(variance);
        let angle = 1.5 - 0.25 * (high - low) / (low - 2.0 * middle + high);
        for nearby in [angle - 0.01, angle + 0.01] {
            assert!(variance(angle) < variance(nearby), "{orders:?}: {angle}");
        }
        Self::of_rhombus(orders, vertices.to_vec(), angle)
    }

    fn unevenness(&self, points: &[(DVec3, f64)]) -> f64 {
        let (mut mean, mut square) = (0.0, 0.0);
        for &(point, weight) in points {
            let value = self.ln_scale(point);
            mean += weight * value;
            square += weight * value * value;
        }
        square - mean * mean
    }

    fn around_the_centre(
        triangle: TriangleMap,
        copies: u32,
        vertices: Vec<DVec3>,
        toward: DVec3,
        corners: Vec<DVec2>,
    ) -> Self {
        let centre = middle_of(&vertices);
        let klein = Frame {
            origin: to_disk(centre),
            turn: DVec2::X,
        };
        Self {
            triangle,
            copies: Some(copies),
            frame: Frame::new(centre, toward),
            is_double: false,
            corners,
            turn: DVec2::X,
            shift: DVec2::ZERO,
            outline: vertices
                .iter()
                .map(|&vertex| {
                    let place = klein.position(vertex);
                    2.0 * place / (1.0 + place.length_squared())
                })
                .collect(),
            vertices,
            polygon: Vec::new(),
        }
        .laid_on_the_outline()
    }

    fn laid_on_the_outline(mut self) -> Self {
        let outline = &self.outline;
        let count = to_real(outline.len());
        let own = self.corners.iter().sum::<DVec2>() / count;
        let wanted = outline.iter().sum::<DVec2>() / count;
        let (mut same, mut across, mut size) = (0.0, 0.0, 0.0);
        for (&from, &to) in self.corners.iter().zip(outline) {
            same += (from - own).dot(to - wanted);
            across += (from - own).perp_dot(to - wanted);
            size += from.distance_squared(own);
        }
        self.turn = DVec2::new(same, across) / size;
        self.shift = wanted - times(self.turn, own);
        self.polygon = self
            .corners
            .iter()
            .map(|&corner| self.placed(corner))
            .collect();
        self
    }

    fn placed(&self, flat: DVec2) -> DVec2 {
        times(self.turn, flat) + self.shift
    }

    pub(crate) fn is_resolved(&self, point: DVec3) -> bool {
        const NEAR_A_CORNER: f64 = 0.06;
        self.copies.is_none()
            || self.vertices.iter().all(|&vertex| {
                let frame = Frame {
                    origin: to_disk(vertex),
                    turn: DVec2::X,
                };
                frame.position(point).length() > NEAR_A_CORNER
            })
    }

    pub(crate) fn map(&self, point: DVec3) -> DVec2 {
        let position = self.frame.position(point);
        if self.is_double {
            let inside = DVec2::new(position.x, position.y.abs());
            let flat = self.triangle.map(inside);
            return self.placed(DVec2::new(flat.x, flat.y.copysign(position.y)));
        }
        self.placed(self.own_flat(position))
    }

    pub(crate) fn ln_scale(&self, point: DVec3) -> f64 {
        let position = self.frame.position(point);
        let slope = self.triangle.slope(self.folded(position).0).length();
        (slope * (1.0 - position.length_squared())).ln()
    }

    pub(crate) fn samples(&self) -> Vec<(DVec3, DVec2)> {
        let mut samples = Vec::new();
        for place in half_plane_points(12, 16) {
            let own = [
                self.triangle.curved_position(place),
                self.triangle.flat_position(place),
            ];
            let across = own.map(conjugate);
            let images = match self.copies {
                None if self.is_double => vec![own, across],
                None => vec![own],
                Some(count) => (0..count)
                    .flat_map(|sector| {
                        let angle = 2.0 * PI * f64::from(sector) / f64::from(count);
                        let turn = DVec2::from_angle(angle);
                        [own, across].map(|image| image.map(|place| times(turn, place)))
                    })
                    .collect(),
            };
            for [curved, flat] in images {
                if curved.length_squared() < 1.0 {
                    samples.push((self.frame.point(curved), self.placed(flat)));
                }
            }
        }
        samples
    }

    fn folded(&self, position: DVec2) -> (DVec2, DVec2, bool) {
        let Some(count) = self.copies else {
            return (position, DVec2::X, false);
        };
        let sector = 2.0 * PI / f64::from(count);
        let turn = DVec2::from_angle(sector * (position.to_angle() / sector).round());
        let back = times(conjugate(turn), position);
        (DVec2::new(back.x, back.y.abs()), turn, back.y < 0.0)
    }

    fn own_flat(&self, position: DVec2) -> DVec2 {
        let (folded, turn, is_mirrored) = self.folded(position);
        let flat = self.triangle.map(folded);
        times(turn, if is_mirrored { conjugate(flat) } else { flat })
    }
}

#[test]
fn inverse_of_the_triangle_map_gives_back_its_samples() {
    const TOLERANCE: f64 = 3.6e-12;
    let mut worst = 0.0_f64;
    let triangles = ["*642", "732"].map(|text| {
        let domain = domain_with_settings(text, &[]);
        TileMap::of_triangle(&domain)
    });
    let regular = TileMap::of_regular(4, 3);
    let rhombus = TileMap::of_rhombus([5, 3], TileMap::rhombus([5, 3]), 1.2);
    assert!(!rhombus.is_resolved(rhombus.vertices[0]));
    for map in triangles.iter().chain([&regular, &rhombus]) {
        for (point, flat) in map.samples().into_iter().step_by(7) {
            worst = worst.max(map.map(point).distance(flat) / extent(&map.polygon));
        }
    }
    println!("the samples return within {worst:e}, allowed {TOLERANCE:e}");
    assert!(worst <= TOLERANCE);
}
