use core::f64::consts::{FRAC_PI_2, PI, TAU};

use astro_float_num::BigFloat;
use escher_geometry::ErrorKind;
use escher_geometry::hyperbolic::{StarMap, StarPosition};
use escher_reference::{
    Complex, Reference, Worst, add, complex_add, complex_div, complex_mul, complex_one,
    complex_scale, complex_sub, conjugate, disk_to_hyperboloid, div, error, int, modulus, mul, num,
    squared_modulus, sub,
};
use glam::DVec2;
use proptest::collection::vec;
use proptest::prelude::{Strategy, any, prop_assert, prop_assert_eq, prop_oneof, proptest};

use crate::common::Rng;
use crate::reference::{central_jacobian, complex, epsilon, rounded};

const LENGTHS: core::ops::RangeInclusive<u32> = 5..=11;

const RESIDUAL_BOUND: f64 = 64.0;

const FORWARD_BOUND: f64 = 32.0;

const POINT_BOUND: f64 = 32.0;

const DISTANCE_BOUND: f64 = 64.0;

const JACOBIAN_BOUND: f64 = 32.0;

const SCALE_FACTOR_BOUND: f64 = 64.0;

const OUTLINE_LENGTH: f64 = 20.0;

struct Shape {
    name: String,
    directions: Vec<f64>,
    map: StarMap,
}

impl Shape {
    fn new(name: String, directions: Vec<f64>) -> Self {
        let map = StarMap::new(&directions).expect("the directions of the arms differ");
        Self {
            name,
            directions,
            map,
        }
    }

    fn star(count: u32) -> Self {
        let directions = (0..count)
            .map(|arm| FRAC_PI_2 + TAU * f64::from(arm) / f64::from(count))
            .collect();
        Self::new(format!("star of {count}"), directions)
    }

    fn bent(degrees: u32) -> Self {
        let half = f64::from(degrees).to_radians() / 2.0;
        Self::new(
            format!("band bent to {degrees} degrees"),
            vec![-FRAC_PI_2 - half, -FRAC_PI_2 + half],
        )
    }

    fn all() -> Vec<Self> {
        (3..=8)
            .map(Self::star)
            .chain((30..=180).map(Self::bent))
            .collect()
    }

    fn few() -> Vec<Self> {
        (3..=8)
            .map(Self::star)
            .chain([30, 60, 90, 120, 150, 180].map(Self::bent))
            .collect()
    }

    fn arm(&self, rng: &mut Rng) -> usize {
        let count = u64::try_from(self.directions.len()).expect("a star has few arms");
        usize::try_from(rng.choice(count)).expect("a star has few arms")
    }
}

fn gap_at(distance: f64) -> f64 {
    2.0 / (distance.exp() + 1.0)
}

fn local(distance: f64, angle: f64) -> DVec2 {
    let gap = gap_at(distance);
    let radius = 1.0 - gap;
    let sine = (angle / 2.0).sin();
    DVec2::new(gap + 2.0 * radius * sine * sine, -radius * angle.sin())
}

fn from_end(direction: &Complex, z: &Complex) -> Complex {
    complex_sub(&complex_one(), &complex_mul(&conjugate(direction), z))
}

struct ReferenceStar {
    directions: Vec<Complex>,
}

impl ReferenceStar {
    fn new(reference: &mut Reference, directions: &[f64]) -> Self {
        let unit = |&angle: &f64| [reference.cos(&num(angle)), reference.sin(&num(angle))];
        Self {
            directions: directions.iter().map(unit).collect(),
        }
    }

    fn disk(&self, arm: usize, u: DVec2) -> Complex {
        let rest = complex_sub(&complex_one(), &complex(u.to_array()));
        complex_mul(&self.directions[arm], &rest)
    }

    fn position(&self, reference: &mut Reference, z: &Complex) -> Complex {
        let mut sum = [int(0), int(0)];
        for direction in &self.directions {
            let term = complex_mul(
                direction,
                &reference.log_of_right_half(&from_end(direction, z)),
            );
            sum = complex_sub(&sum, &term);
        }
        sum
    }

    fn edge(&self, reference: &mut Reference, arm: usize, angle: f64) -> (Complex, Complex) {
        let angle = num(angle);
        let turn = [reference.cos(&angle), reference.sin(&angle)];
        let z = complex_mul(&self.directions[arm], &turn);
        let position = self.position(reference, &z);
        let mut derivative = [int(0), int(0)];
        for direction in &self.directions {
            let term = complex_div(&complex_one(), &from_end(direction, &z));
            derivative = complex_add(&derivative, &term);
        }
        let outward = complex_mul(&z, &derivative);
        let size = modulus(&outward);
        (position, complex_scale(&div(&int(1), &size), &outward))
    }
}

fn depth(z: &Complex) -> BigFloat {
    sub(&int(1), &squared_modulus(z))
}

struct Bounds {
    forward: Worst,
    residual: Worst,
    point: Worst,
    distance: Worst,
    jacobian: Worst,
    scale: Worst,
    by_length: Vec<(u32, f64, f64)>,
}

impl Bounds {
    fn new(samples: usize) -> Self {
        let worst = |name: &str| Worst::of_the_scale(format!("star map, {name}"), samples);
        Self {
            forward: worst("position"),
            residual: worst("residual of the inverse"),
            point: worst("point of the hyperboloid"),
            distance: worst("distance after a round trip"),
            jacobian: worst("Jacobian"),
            scale: worst("scale factor"),
            by_length: LENGTHS.map(|length| (length, 0.0, 0.0)).collect(),
        }
    }

    fn measure(
        &mut self,
        reference: &mut Reference,
        shape: &Shape,
        exact: &ReferenceStar,
        (arm, u): (usize, DVec2),
        length: Option<u32>,
    ) {
        let input = || format!("{}, arm {arm}, u = {u:?}", shape.name);
        let z = exact.disk(arm, u);
        let position = exact.position(reference, &z);
        let size = add(&int(1), &modulus(&position));
        let unit = mul(&epsilon(), &size);

        let w = rounded(reference, &position);
        let StarPosition::Inside {
            arm: found_arm,
            u: found,
            jacobian,
        } = shape.map.locate(w)
        else {
            panic!("{} is not inside at {}", w, input());
        };
        let back = exact.disk(found_arm, found);
        let image = exact.position(reference, &back);
        let gap = complex_sub(&image, &complex(w.to_array()));
        self.residual.record(&modulus(&gap), &unit, input);
        let forward = shape
            .map
            .position(found_arm, found)
            .expect("the point is in the plane");
        let gap = complex_sub(&complex(forward.to_array()), &image);
        self.forward.record(&modulus(&gap), &unit, input);

        let columns = central_jacobian(&mut |z| exact.position(reference, z), &z);
        let derivative = &columns[0];
        let density = div(&int(2), &mul(&depth(&z), &modulus(derivative)));
        let (expected, computed) = (disk_to_hyperboloid(&z), disk_to_hyperboloid(&back));
        let distance = reference.distance(&expected, &computed);
        let scale = mul(&unit, &density);
        self.distance.record(&distance, &scale, input);
        if let Some(length) = length {
            let error = reference.approximate(&distance);
            let ratio = reference.approximate(&div(&distance, &scale));
            for row in self.by_length.iter_mut().filter(|row| row.0 == length) {
                *row = (length, row.1.max(error), row.2.max(ratio));
            }
        }

        let point = shape
            .map
            .point(found_arm, found)
            .expect("the point is in the plane");
        let scale = div(&mul(&epsilon(), &computed[2]), &depth(&back));
        let scale = mul(&scale, &modulus(&complex(found.to_array())));
        for (value, exact) in point.to_array().into_iter().zip(&computed) {
            self.point.record(&error(value, exact), &scale, input);
        }

        let inverse = Complex::from([jacobian.x_axis.x, jacobian.x_axis.y].map(num));
        assert_eq!(
            jacobian.y_axis.to_array().map(f64::to_bits),
            [-jacobian.x_axis.y, jacobian.x_axis.x].map(f64::to_bits)
        );
        let product = complex_mul(&inverse, derivative);
        let relative = mul(&epsilon(), &add(&int(1), &mul(&size, &density)));
        self.jacobian.record(
            &modulus(&complex_sub(&product, &complex_one())),
            &relative,
            input,
        );
        let computed_density = div(&mul(&int(2), &modulus(&inverse)), &depth(&back));
        let change = sub(&div(&computed_density, &density), &int(1)).abs();
        self.scale.record(&change, &relative, input);
    }

    fn assert(&self, reference: &mut Reference) {
        self.forward.assert_at_most(reference, FORWARD_BOUND);
        self.residual.assert_at_most(reference, RESIDUAL_BOUND);
        self.point.assert_at_most(reference, POINT_BOUND);
        self.distance.assert_at_most(reference, DISTANCE_BOUND);
        self.jacobian.assert_at_most(reference, JACOBIAN_BOUND);
        self.scale.assert_at_most(reference, SCALE_FACTOR_BOUND);
        for (length, error, ratio) in &self.by_length {
            println!("distance {length}: largest error {error:.2e}, {ratio:.2} of the scale");
        }
    }
}

#[test]
fn star_map_and_its_inverse_are_within_their_bounds_of_the_reference() {
    let mut reference = Reference::new();
    let mut rng = Rng::new(61);
    let mut bounds = Bounds::new(2_000);
    for shape in Shape::few() {
        let exact = ReferenceStar::new(&mut reference, &shape.directions);
        for length in LENGTHS {
            let distance = f64::from(length);
            let tip = gap_at(distance);
            for case in 0..24 {
                let (distance, angle) = match case % 4 {
                    0 => (distance, rng.angle()),
                    1 => (distance, tip * rng.uniform(-9.0, 9.0).sinh()),
                    2 => (distance, rng.signed_log_uniform(1e-9, 1.0)),
                    _ => (rng.uniform(0.0, distance), rng.angle()),
                };
                let start = (shape.arm(&mut rng), local(distance, angle));
                let on_circle = (case % 4 != 3).then_some(length);
                bounds.measure(&mut reference, &shape, &exact, start, on_circle);
            }
        }
    }
    for shape in Shape::all() {
        let exact = ReferenceStar::new(&mut reference, &shape.directions);
        for _ in 0..2 {
            let distance = rng.uniform(5.0, 11.0);
            let start = (shape.arm(&mut rng), local(distance, rng.angle()));
            bounds.measure(&mut reference, &shape, &exact, start, None);
        }
    }
    bounds.assert(&mut reference);
}

#[test]
fn locate_tells_the_two_sides_of_the_edge_apart() {
    let mut reference = Reference::new();
    let mut rng = Rng::new(62);
    for shape in Shape::all() {
        let exact = ReferenceStar::new(&mut reference, &shape.directions);
        for _ in 0..12 {
            let angle = rng.signed_log_uniform(1e-5, PI);
            let arm = shape.arm(&mut rng);
            let (edge, outward) = exact.edge(&mut reference, arm, angle);
            let step = rng.log_uniform(1e-11, 1e-3);
            let shift = complex_scale(&num(step), &outward);
            let outside = rounded(&mut reference, &complex_add(&edge, &shift));
            let inside = rounded(&mut reference, &complex_sub(&edge, &shift));
            let input = format!("{}, arm {arm}, angle {angle:e}, step {step:e}", shape.name);
            assert_eq!(shape.map.locate(outside), StarPosition::Outside, "{input}");
            assert!(
                matches!(shape.map.locate(inside), StarPosition::Inside { .. }),
                "{input}"
            );
        }
    }
}

fn outline(shape: &Shape) -> Vec<DVec2> {
    let count = shape.directions.len();
    let mut order: Vec<usize> = (0..count).collect();
    let turn = |arm: usize| shape.directions[arm].rem_euclid(TAU);
    order.sort_by(|&first, &second| turn(first).total_cmp(&turn(second)));
    let gap = gap_at(OUTLINE_LENGTH);
    let mut points = Vec::new();
    for (place, &arm) in order.iter().enumerate() {
        let before = (turn(arm) - turn(order[(place + count - 1) % count])).rem_euclid(TAU) / 2.0;
        let after = (turn(order[(place + 1) % count]) - turn(arm)).rem_euclid(TAU) / 2.0;
        for step in -2_200..=2_200 {
            let angle = gap * (f64::from(step) / 100.0).sinh();
            if angle > -before && angle < after {
                let u = local(OUTLINE_LENGTH, angle);
                points.push(
                    shape
                        .map
                        .position(arm, u)
                        .expect("the outline is in the plane"),
                );
            }
        }
    }
    points
}

fn winding(outline: &[DVec2], position: DVec2) -> Option<f64> {
    let mut angle = 0.0;
    for (index, &point) in outline.iter().enumerate() {
        let (from, to) = (
            point - position,
            outline[(index + 1) % outline.len()] - position,
        );
        if from.length() < 0.05 {
            return None;
        }
        angle += from.perp_dot(to).atan2(from.dot(to));
    }
    Some((angle / TAU).round() + 0.0)
}

#[test]
fn locate_agrees_with_the_winding_number_of_the_outline() {
    let mut rng = Rng::new(63);
    let mut met = [0_u32; 2];
    for shape in Shape::few() {
        let outline = outline(&shape);
        for _ in 0..400 {
            let position = DVec2::new(rng.uniform(-12.0, 12.0), rng.uniform(-12.0, 12.0));
            let Some(turns) = winding(&outline, position) else {
                continue;
            };
            let (expected, side) = match shape.map.locate(position) {
                StarPosition::Outside => (0.0_f64, 0),
                StarPosition::Inside { .. } => (1.0, 1),
                StarPosition::Undecided => panic!("{}: {position} is undecided", shape.name),
            };
            assert_eq!(
                turns.to_bits(),
                expected.to_bits(),
                "{}: {position}, {turns} turns",
                shape.name
            );
            met[side] += 1;
        }
    }
    println!("outside {}, inside {}", met[0], met[1]);
    assert!(met.iter().all(|&count| count > 1_000), "{met:?}");
}

#[test]
fn locate_decides_every_position_of_a_picture() {
    for shape in Shape::all() {
        for row in -20..=20 {
            for column in -36..=36 {
                let position = 0.45 * DVec2::new(f64::from(column), f64::from(row));
                let found = shape.map.locate(position);
                assert_ne!(found, StarPosition::Undecided, "{}: {position}", shape.name);
            }
        }
    }
}

#[test]
fn locate_decides_positions_far_from_the_centre() {
    for shape in Shape::all() {
        for turn in 0..90 {
            for step in 1..=20 {
                let angle = f64::from(4 * turn).to_radians();
                let position = DVec2::from_angle(angle) * 5.0 * f64::from(step);
                let found = shape.map.locate(position);
                assert_ne!(found, StarPosition::Undecided, "{}: {position}", shape.name);
            }
        }
    }
}

#[test]
fn locate_decides_the_positions_on_the_axes_of_symmetry() {
    for shape in Shape::all() {
        let centre = shape.map.locate(DVec2::ZERO);
        let StarPosition::Inside { arm, u, .. } = centre else {
            panic!("{}: {centre:?}", shape.name);
        };
        let point = shape.map.point(arm, u).expect("the centre is in the plane");
        assert!(point.truncate().length() < 1e-14, "{}: {point}", shape.name);
        for (index, first) in shape.directions.iter().enumerate() {
            for second in &shape.directions[index..] {
                let middle = f64::midpoint(*first, *second);
                for angle in [middle, middle + PI] {
                    for step in 1..=60 {
                        let position = DVec2::from_angle(angle) * 0.2 * f64::from(step);
                        let found = shape.map.locate(position);
                        let along_arm =
                            index < shape.directions.len() && (angle - first).abs() < f64::EPSILON;
                        let decided = match found {
                            StarPosition::Inside { .. } => true,
                            StarPosition::Outside => !along_arm,
                            StarPosition::Undecided => false,
                        };
                        assert!(decided, "{}: {position}: {found:?}", shape.name);
                    }
                }
            }
        }
    }
}

fn are_apart(directions: &[f64]) -> bool {
    let unit: Vec<DVec2> = directions.iter().copied().map(DVec2::from_angle).collect();
    let near = |(index, first): (usize, &DVec2)| {
        unit[index + 1..]
            .iter()
            .any(|second| first.distance(*second) < 1.01e-5)
    };
    (2..=8).contains(&directions.len())
        && directions.iter().all(|angle| angle.is_finite())
        && !unit.iter().enumerate().any(near)
}

fn any_f64() -> impl Strategy<Value = f64> {
    prop_oneof![
        any::<u64>().prop_map(f64::from_bits),
        -100.0..100.0,
        -20.0..20.0
    ]
}

proptest! {
    #[test]
    fn star_map_never_panics_and_confirms_what_it_returns(
        directions in vec(prop_oneof![1 => any_f64(), 8 => -PI..PI], 0..=9),
        x in any_f64(),
        y in any_f64(),
        arm in any::<usize>(),
    ) {
        let map = match StarMap::new(&directions) {
            Ok(map) => map,
            Err(error) => {
                prop_assert_eq!(error.kind(), ErrorKind::InvalidArms);
                prop_assert!(!are_apart(&directions), "{directions:?}");
                return Ok(());
            }
        };
        let position = DVec2::new(x, y);
        for arm in [arm, arm % 9] {
            if let Some(point) = map.point(arm, position) {
                prop_assert!(arm < directions.len());
                prop_assert!(point.z >= 1.0 - 1e-12, "{point}");
            }
            let known = map.position(arm, position).is_some();
            prop_assert_eq!(known, map.point(arm, position).is_some());
        }
        match map.locate(position) {
            StarPosition::Inside { arm, u, jacobian } => {
                prop_assert!(jacobian.is_finite(), "{jacobian}");
                let back = map.position(arm, u);
                let allowed = 2.0 * RESIDUAL_BOUND * f64::EPSILON * (1.0 + position.length());
                prop_assert!(
                    back.is_some_and(|back| (back - position).length() <= allowed),
                    "{position} {back:?}"
                );
            }
            StarPosition::Outside => prop_assert!(position.is_finite()),
            StarPosition::Undecided => {
                prop_assert!(!position.is_finite() || position.abs().max_element() > 100.0, "{position}");
            }
        }
    }

    #[test]
    fn locate_finds_the_point_of_a_known_position(
        degrees in vec(5.0_f64..60.0, 2..=8),
        distance in 0.0_f64..11.0,
        angle in -PI..PI,
    ) {
        let directions: Vec<f64> = degrees
            .iter()
            .scan(0.0_f64, |sum, step| {
                *sum += step.to_radians();
                Some(*sum)
            })
            .take_while(|&sum| sum < TAU - 0.1)
            .collect();
        let map = StarMap::new(&directions).expect("the directions are at least 5 degrees apart");
        let start = local(distance, angle);
        let position = map.position(0, start).expect("the start is in the plane");
        let point = map.point(0, start).expect("the start is in the plane");
        let found = map.locate(position);
        let StarPosition::Inside { arm, u, .. } = found else {
            prop_assert!(false, "{position}: {found:?}");
            return Ok(());
        };
        let back = map.point(arm, u);
        prop_assert!(
            back.is_some_and(|back| (back - point).length() <= 1e-9 * point.z * point.z),
            "{point} {back:?}"
        );
    }
}
