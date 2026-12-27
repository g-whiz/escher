use core::f64::consts::{FRAC_PI_2, PI, TAU};

use escher_signature::Geometry;
use glam::{DMat2, DMat3, DVec2, DVec3};

use crate::view::inverse_translation;

const TIE_MARGIN: f64 = 1.0e-6;
const ON_AXIS: f64 = 1.0e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UprightFace {
    pub(crate) centre: DVec3,
    pub(crate) foot: DVec3,
    pub(crate) flat_angle: f64,
    pub(crate) sides: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Upright {
    pairings: Vec<DMat3>,
    first_centre: DVec3,
    from_first: DMat3,
    faces: Vec<Turnable>,
    angles: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Turnable {
    face: UprightFace,
    from_centre: DMat3,
    foot_angle: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Line {
    outward: DVec3,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LastTurn {
    face: Option<usize>,
    sides: Vec<u8>,
    turn: DMat2,
}

impl Line {
    pub(crate) fn of_ring(frame: DMat3) -> Self {
        Self {
            outward: -frame.y_axis,
        }
    }
}

impl Upright {
    pub(crate) fn new(geometry: Geometry, pairings: Vec<DMat3>, faces: &[UprightFace]) -> Self {
        let first_centre = faces.first().map_or(DVec3::Z, |face| face.centre);
        let turnable = |&face: &UprightFace| {
            let from_centre = inverse_translation(geometry, face.centre);
            Turnable {
                face,
                from_centre,
                foot_angle: bearing(from_centre * face.foot),
            }
        };
        let mut upright = Self {
            pairings,
            first_centre,
            from_first: inverse_translation(geometry, first_centre),
            faces: faces.iter().map(turnable).collect(),
            angles: Vec::new(),
        };
        upright.angles = (0..faces.len())
            .map(|face| upright.angle(face, &[]))
            .collect();
        upright
    }

    pub(crate) fn angles(&self) -> &[f64] {
        &self.angles
    }

    pub(crate) fn turn(
        &self,
        face: usize,
        sides: &[u8],
        line: Option<Line>,
        last: &mut LastTurn,
    ) -> DMat2 {
        if last.face != Some(face) || last.sides != sides {
            last.face = Some(face);
            last.sides.clear();
            last.sides.extend_from_slice(sides);
            last.turn = self.nearest_turn(face, sides, line);
        }
        last.turn
    }

    fn nearest_turn(&self, face: usize, sides: &[u8], line: Option<Line>) -> DMat2 {
        let angle = match line {
            Some(line) => self.angle_from_line(face, sides, line),
            None => self.angle(face, sides),
        };
        let own = self.angles[face];
        let UprightFace {
            flat_angle,
            sides: count,
            ..
        } = self.faces[face].face;
        let step = TAU / f64::from(count);
        let turns = ((angle - own) / step - 0.5 - TIE_MARGIN).ceil();
        DMat2::from_angle(own + step * turns)
            * DMat2::from_diagonal(DVec2::new(1.0, orientation(sides)))
            * DMat2::from_angle(-flat_angle)
    }

    fn angle(&self, face: usize, sides: &[u8]) -> f64 {
        let Turnable {
            face: UprightFace { centre, foot, .. },
            from_centre,
            foot_angle,
        } = self.faces[face];
        let carried = |point| self.from_first * self.carried_out(point, sides);
        let centre = carried(centre);
        if centre.truncate().length() < ON_AXIS {
            let foot = carried(foot);
            return DVec2::new(foot.x, foot.y * centre.z.signum()).to_angle();
        }
        let back = bearing(from_centre * self.carried_home(self.first_centre, sides));
        bearing(centre) + orientation(sides) * (foot_angle - back - PI)
    }

    fn angle_from_line(&self, face: usize, sides: &[u8], line: Line) -> f64 {
        let Turnable {
            from_centre,
            foot_angle,
            ..
        } = self.faces[face];
        let outward = bearing(from_centre * self.carried_home(line.outward, sides));
        FRAC_PI_2 + orientation(sides) * (foot_angle - outward)
    }

    fn carried_out(&self, vector: DVec3, sides: &[u8]) -> DVec3 {
        let reversed = sides.iter().rev();
        reversed.fold(vector, |vector, &side| {
            self.pairings[usize::from(side)] * vector
        })
    }

    fn carried_home(&self, vector: DVec3, sides: &[u8]) -> DVec3 {
        let sides = sides.iter();
        sides.fold(vector, |vector, &side| {
            self.pairings[usize::from(side)] * vector
        })
    }
}

fn bearing(vector: DVec3) -> f64 {
    vector.truncate().to_angle()
}

const fn orientation(sides: &[u8]) -> f64 {
    if sides.len().is_multiple_of(2) {
        1.0
    } else {
        -1.0
    }
}

#[cfg(test)]
mod tests {
    use core::f64::consts::{PI, TAU};

    use astro_float_num::BigFloat;
    use escher_domain::FundamentalDomain;
    use escher_geometry::{euclidean, hyperbolic, spherical};
    use escher_reference::{
        Reference, Vector, add, cross, difference, div, dot, form, int, mul, num, scale, vector,
    };
    use escher_signature::Geometry;
    use glam::{DMat2, DMat3, DVec2, DVec3};

    use super::{LastTurn, Line, TIE_MARGIN, Upright, orientation};
    use crate::colour::{Colour, Paint};
    use crate::fold::{fold, side_byte};
    use crate::golden_images::{domain_with_settings, marks_text, whole_face};
    use crate::whole_face::{FacePoint, WholeFaceFill};

    const FOLD_CAP: u32 = 5000;
    const LARGEST_ANGLE_ERROR: f64 = 1.0e-9;

    const TILINGS: [(&str, [bool; 3]); 14] = [
        ("*732", [false, true, false]),
        ("*732", [true, false, false]),
        ("*732", [true, false, true]),
        ("*832", [true, true, true]),
        ("*642", [true, true, false]),
        ("*433", [true, true, true]),
        ("*632", [false, true, false]),
        ("*632", [true, false, false]),
        ("*632", [true, true, true]),
        ("*442", [true, false, true]),
        ("*532", [false, true, false]),
        ("*532", [true, true, true]),
        ("*432", [false, true, false]),
        ("*222", [true, true, true]),
    ];

    struct Scene {
        name: String,
        domain: FundamentalDomain,
        fill: WholeFaceFill,
        upright: Upright,
        distances: Vec<f64>,
    }

    fn scenes() -> impl Iterator<Item = Scene> {
        TILINGS.iter().map(|&(signature, marks)| {
            let domain = domain_with_settings(signature, &[]);
            let face = whole_face(&domain, marks);
            let upright = face.upright();
            let paints = vec![Paint::Solid(Colour::WHITE); face.face_types().len()];
            let distances = match domain.geometry() {
                Geometry::Hyperbolic => (1..=14).map(f64::from).chain([14.4]).collect(),
                Geometry::Euclidean => (0..13).map(|step| f64::from(5 * step) + 1.0).collect(),
                Geometry::Spherical => (0..=12).map(|step| PI * f64::from(step) / 12.0).collect(),
            };
            Scene {
                name: format!("{signature} {}", marks_text(marks)),
                domain,
                fill: WholeFaceFill::upright(face, paints)
                    .unwrap_or_else(|error| panic!("{error}")),
                upright,
                distances,
            }
        })
    }

    fn at(geometry: Geometry, distance: f64, angle: f64) -> DVec3 {
        let (sin, cos) = angle.sin_cos();
        let (across, last) = match geometry {
            Geometry::Hyperbolic => (distance.sinh(), distance.cosh()),
            Geometry::Euclidean => (distance, 1.0),
            Geometry::Spherical => distance.sin_cos(),
        };
        DVec3::new(across * cos, across * sin, last)
    }

    fn translation(geometry: Geometry, point: DVec3) -> DMat3 {
        match geometry {
            Geometry::Hyperbolic => hyperbolic::translation(point),
            Geometry::Euclidean => euclidean::translation(point),
            Geometry::Spherical => spherical::translation(point),
        }
    }

    fn folded(domain: &FundamentalDomain, point: DVec3) -> Option<(Vec<u8>, DVec3)> {
        let mut sides = Vec::new();
        let result = fold(domain, point, FOLD_CAP, |side| sides.push(side_byte(side)));
        result.converged().then_some((sides, result.point()))
    }

    fn turned_by(angle: f64) -> f64 {
        (angle + PI).rem_euclid(TAU) - PI
    }

    fn directions(count: u32) -> impl Iterator<Item = f64> {
        (0..count).map(move |index| TAU * (f64::from(index) + 0.37) / f64::from(count))
    }

    #[test]
    fn all_samples_of_one_face_show_the_picture_in_one_turn_and_unmirrored() {
        const REACH: f64 = 0.06;
        const SAMPLES: u32 = 16;
        const FACES: u32 = 300;
        const WRONG_TURN: f64 = 0.5;
        for scene in scenes() {
            let geometry = scene.domain.geometry();
            for &distance in &scene.distances {
                let (mut faces, mut worst) = (0, 0.0_f64);
                for direction in directions(FACES) {
                    let point = at(geometry, distance, direction);
                    let Some((sides, home)) = folded(&scene.domain, point) else {
                        panic!("{} {distance}: a point does not fold", scene.name);
                    };
                    let face = scene.fill.wythoff().face_of(home);
                    let centre = scene
                        .upright
                        .carried_out(scene.upright.faces[face].face.centre, &sides);
                    let step = TAU / f64::from(scene.upright.faces[face].face.sides);
                    let mut first = None;
                    for around in directions(SAMPLES) {
                        let point = translation(geometry, centre) * at(geometry, REACH, around);
                        let Some((sides, home)) = folded(&scene.domain, point) else {
                            continue;
                        };
                        if scene.fill.wythoff().face_of(home) != face {
                            continue;
                        }
                        let place = FacePoint::of(face, &sides, home);
                        let (_, shown) = scene.fill.picture(place, &mut LastTurn::default());
                        let Some(shown) = shown else {
                            panic!("{} {distance}: a sample has no picture point", scene.name);
                        };
                        let turn = shown.to_angle() - around;
                        let spread = turned_by(turn - *first.get_or_insert(turn)).abs() / step;
                        worst = worst.max(spread);
                    }
                    faces += u32::from(first.is_some());
                }
                println!(
                    "{} at {distance:.1}: {faces} faces, largest spread {worst:.1e} steps",
                    scene.name
                );
                assert!(faces > FACES * 9 / 10, "{} {distance}: {faces}", scene.name);
                assert!(worst < WRONG_TURN, "{} {distance}: {worst}", scene.name);
            }
        }
    }

    struct ExactMirror {
        covector: Vector,
        normal: Vector,
        squared: BigFloat,
    }

    impl ExactMirror {
        fn reflected(&self, point: &Vector) -> Vector {
            let value = dot(&self.covector, point);
            let factor = div(&mul(&int(2), &value), &self.squared);
            difference(point, &scale(&factor, &self.normal))
        }
    }

    struct Exact {
        geometry: Geometry,
        mirrors: Vec<ExactMirror>,
    }

    impl Exact {
        fn new(domain: &FundamentalDomain) -> Self {
            let geometry = domain.geometry();
            let last = match geometry {
                Geometry::Hyperbolic => -1.0,
                Geometry::Euclidean => 0.0,
                Geometry::Spherical => 1.0,
            };
            let mirror = |covector: DVec3| {
                let normal = covector * DVec3::new(1.0, 1.0, last);
                let (covector, normal) = (vector(covector.to_array()), vector(normal.to_array()));
                ExactMirror {
                    squared: dot(&covector, &normal),
                    covector,
                    normal,
                }
            };
            Self {
                geometry,
                mirrors: domain
                    .sides()
                    .iter()
                    .map(|side| mirror(side.covector()))
                    .collect(),
            }
        }

        fn carried(&self, point: DVec3, sides: &[u8]) -> Vector {
            let start = vector(point.to_array());
            sides.iter().rev().fold(start, |point, &side| {
                self.mirrors[usize::from(side)].reflected(&point)
            })
        }

        fn product(&self, first: &Vector, second: &Vector) -> BigFloat {
            match self.geometry {
                Geometry::Hyperbolic => form(first, second),
                Geometry::Euclidean => {
                    add(&mul(&first[0], &second[0]), &mul(&first[1], &second[1]))
                }
                Geometry::Spherical => dot(first, second),
            }
        }

        fn transported(&self, direction: &Vector, from: &Vector, to: &Vector) -> Vector {
            let curvature = match self.geometry {
                Geometry::Hyperbolic => -1.0,
                Geometry::Euclidean => return direction.clone(),
                Geometry::Spherical => 1.0,
            };
            let curvature = num(curvature);
            let along = mul(&curvature, &self.product(direction, to));
            let least = add(&int(1), &mul(&curvature, &self.product(from, to)));
            let sum = [0, 1, 2].map(|index| add(&from[index], &to[index]));
            difference(direction, &scale(&div(&along, &least), &sum))
        }

        fn angle(
            &self,
            reference: &mut Reference,
            (centre, start, foot): (&Vector, &Vector, &Vector),
        ) -> f64 {
            let toward = match self.geometry {
                Geometry::Euclidean => difference(foot, centre),
                Geometry::Hyperbolic | Geometry::Spherical => foot.clone(),
            };
            let sine = dot(centre, &cross(start, &toward));
            let cosine = self.product(start, &toward);
            let larger = escher_reference::max(&sine.abs(), &cosine.abs());
            let [sine, cosine] =
                [sine, cosine].map(|value| reference.approximate(&div(&value, &larger)));
            sine.atan2(cosine)
        }
    }

    struct Checked {
        faces: u32,
        error: f64,
        farthest: f64,
    }

    fn assert_nearest(
        scene: &Scene,
        (face, sides): (usize, &[u8]),
        line: Option<Line>,
        exact: f64,
        checked: &mut Checked,
    ) {
        let own = scene.upright.faces[face];
        let step = TAU / f64::from(own.face.sides);
        let found = match line {
            Some(line) => scene.upright.angle_from_line(face, sides, line),
            None => scene.upright.angle(face, sides),
        };
        let turn = scene
            .upright
            .turn(face, sides, line, &mut LastTurn::default());
        let foot = turn * DVec2::from_angle(own.face.flat_angle);
        let turns = (foot.to_angle() - scene.upright.angles[face]) / step;
        assert!((turns - turns.round()).abs() < 1.0e-9, "{}", scene.name);
        assert!(
            (turn.determinant() - orientation(sides)).abs() < 1.0e-12,
            "{}: a mirrored picture",
            scene.name
        );
        checked.faces += 1;
        checked.error = checked.error.max(turned_by(found - exact).abs());
        checked.farthest = checked
            .farthest
            .max(turned_by(foot.to_angle() - exact).abs() / step);
    }

    fn assert_checked(name: &str, checked: &Checked) {
        println!(
            "{name}: {} faces, largest error of an angle {:.1e}, farthest from upright {:.7} steps",
            checked.faces, checked.error, checked.farthest
        );
        assert!(checked.faces > 100, "{name}");
        assert!(checked.error <= LARGEST_ANGLE_ERROR, "{name}");
        assert!(checked.farthest <= 0.5 + 2.0 * TIE_MARGIN, "{name}");
    }

    #[test]
    fn a_picture_takes_the_turn_nearest_to_the_direction_carried_in_the_reference() {
        let mut reference = Reference::new();
        for scene in scenes() {
            let geometry = scene.domain.geometry();
            let exact = Exact::new(&scene.domain);
            let origin = vector([0.0, 0.0, 1.0]);
            let start = exact.carried(scene.upright.first_centre, &[]);
            let right = exact.transported(&vector([1.0, 0.0, 0.0]), &origin, &start);
            let mut checked = Checked {
                faces: 0,
                error: 0.0,
                farthest: 0.0,
            };
            for &distance in &scene.distances {
                for direction in directions(24) {
                    let point = at(geometry, distance, direction);
                    let Some((sides, home)) = folded(&scene.domain, point) else {
                        panic!("{} {distance}: a point does not fold", scene.name);
                    };
                    let face = scene.fill.wythoff().face_of(home);
                    let own = scene.upright.faces[face].face;
                    let [centre, foot] =
                        [own.centre, own.foot].map(|point| exact.carried(point, &sides));
                    if geometry == Geometry::Spherical {
                        let opposite = add(&int(1), &exact.product(&start, &centre));
                        if reference.approximate(&opposite) < 1.0e-9 {
                            continue;
                        }
                    }
                    let carried = exact.transported(&right, &start, &centre);
                    let angle = exact.angle(&mut reference, (&centre, &carried, &foot));
                    assert_nearest(&scene, (face, &sides), None, angle, &mut checked);
                }
            }
            assert_checked(&scene.name, &checked);
        }
    }

    #[test]
    fn a_picture_in_a_ring_takes_the_turn_nearest_to_the_direction_away_from_its_line() {
        let mut reference = Reference::new();
        for scene in scenes().filter(|scene| scene.domain.geometry() == Geometry::Hyperbolic) {
            let exact = Exact::new(&scene.domain);
            for (index, side) in scene.domain.sides().iter().enumerate() {
                let normal = side.normal();
                let line = Line { outward: -normal };
                let outward = vector((-normal).to_array());
                let mut checked = Checked {
                    faces: 0,
                    error: 0.0,
                    farthest: 0.0,
                };
                for &distance in &scene.distances {
                    for direction in directions(12) {
                        let point = at(Geometry::Hyperbolic, distance, direction);
                        let Some((sides, home)) = folded(&scene.domain, point) else {
                            panic!("{} {distance}: a point does not fold", scene.name);
                        };
                        let face = scene.fill.wythoff().face_of(home);
                        let own = scene.upright.faces[face].face;
                        let [centre, foot] =
                            [own.centre, own.foot].map(|point| exact.carried(point, &sides));
                        let height = form(&outward, &centre);
                        let level = form(&centre, &centre);
                        let up = difference(&outward, &scale(&div(&height, &level), &centre));
                        let from_up = exact.angle(&mut reference, (&centre, &up, &foot));
                        let angle = from_up + PI / 2.0;
                        assert_nearest(&scene, (face, &sides), Some(line), angle, &mut checked);
                    }
                }
                assert_checked(&format!("{} side {index}", scene.name), &checked);
            }
        }
    }

    #[test]
    fn the_last_turn_is_kept_only_for_the_same_face_and_sides() {
        let domain = domain_with_settings("*632", &[]);
        let upright = whole_face(&domain, [true, true, true]).upright();
        let places: [(usize, &[u8]); 6] = [
            (0, &[]),
            (1, &[]),
            (1, &[2, 1]),
            (1, &[2]),
            (2, &[2]),
            (0, &[2]),
        ];
        let mut last = LastTurn::default();
        let kept: Vec<DMat2> = places
            .iter()
            .flat_map(|&(face, sides)| [upright.turn(face, sides, None, &mut last); 2])
            .collect();
        let fresh: Vec<DMat2> = places
            .iter()
            .flat_map(|&(face, sides)| {
                [upright.turn(face, sides, None, &mut LastTurn::default()); 2]
            })
            .collect();
        assert_eq!(kept, fresh);
    }
}
