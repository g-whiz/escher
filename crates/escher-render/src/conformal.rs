mod angles;
mod boundary;
mod complex;
mod derivative;
mod table;
mod tile;

use escher_geometry::hyperbolic;
use glam::{DMat3, DVec2, DVec3};
use num_complex::Complex64;

use self::angles::even_turns;
use self::boundary::Solutions;
use self::complex::{complex, vector};
use self::derivative::Derivative;
use self::table::Table;
use self::tile::{Tile, disk};
use crate::error::MapFault;
use crate::mask::to_f64;
use crate::mirror_tile::{Extent, MirrorTile, foot, reflect};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Conformal {
    recentre: DMat3,
    mirror: Option<Mirror>,
    table: Table,
    turn: Complex64,
    shift: Complex64,
    polygon: Vec<DVec2>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Mirror {
    covector: DVec3,
    reflection: DMat3,
    start: DVec2,
    end: DVec2,
}

impl Conformal {
    pub(crate) fn new(own: &MirrorTile, outline: &[DVec2]) -> Result<Self, MapFault> {
        let (tile, recentre) = Tile::centred(own)?;
        let solutions = Solutions::new(&tile);
        let turns = even_turns(&tile, &solutions, own.extent()).ok_or(MapFault::NotFinite)?;
        let table = Table::new(&Derivative::new(&tile, &solutions, &turns))?;
        let mut corners: Vec<DVec2> = table.corners().into_iter().map(vector).collect();
        let mirror = match own.extent() {
            Extent::Whole => None,
            Extent::Half => Some(Mirror {
                covector: tile.covectors[1],
                reflection: hyperbolic::reflection(hyperbolic::covector(tile.covectors[1])),
                start: corners[0],
                end: corners[1],
            }),
        };
        if let Some(mirror) = mirror {
            straighten(&mut corners, &tile.orders, mirror);
        }
        let corners = own.unfolded(&corners);
        let (turn, shift) = placement(&corners, outline);
        let polygon: Vec<DVec2> = corners
            .iter()
            .map(|&corner| vector(turn * complex(corner) + shift))
            .collect();
        if !polygon.iter().all(|corner| corner.is_finite()) {
            return Err(MapFault::NotFinite);
        }
        Ok(Self {
            recentre,
            mirror,
            table,
            turn,
            shift,
            polygon,
        })
    }

    pub(crate) fn polygon(&self) -> &[DVec2] {
        &self.polygon
    }

    pub(crate) fn map(&self, point: DVec3) -> Option<DVec2> {
        if !(point.z > 0.0 && point.is_finite()) {
            return None;
        }
        let point = self.recentre * point;
        let value = |point: DVec3| self.table.value(disk(point));
        let flat = match self.mirror {
            Some(mirror) if hyperbolic::side(mirror.covector, point) > 0.0 => {
                let flat = vector(value(mirror.reflection * point)?);
                complex(reflect(flat, mirror.start, mirror.end))
            }
            _ => value(point)?,
        };
        let flat = self.turn * flat + self.shift;
        flat.is_finite().then(|| vector(flat))
    }
}

fn straighten(corners: &mut [DVec2], orders: &[u32], mirror: Mirror) {
    let last = corners.len() - 1;
    for (corner, neighbour) in [(0, last), (1, 2)] {
        if orders[corner] == 2 {
            let along = foot(corners[neighbour], mirror.start, mirror.end);
            let missing = corners[corner] - along;
            corners[neighbour] += missing;
        }
    }
}

fn placement(corners: &[DVec2], outline: &[DVec2]) -> (Complex64, Complex64) {
    let mean = |points: &[DVec2]| complex(points.iter().sum::<DVec2>() / to_f64(points.len()));
    let (own, wanted) = (mean(corners), mean(outline));
    let (mut turn, mut size) = (Complex64::ZERO, 0.0);
    for (&from, &to) in corners.iter().zip(outline) {
        let offset = complex(from) - own;
        turn += offset.conj() * (complex(to) - wanted);
        size += offset.norm_sqr();
    }
    let turn = turn / size;
    (turn, wanted - turn * own)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the count is not negative, and a cast saturates a value too large for it"
)]
fn ceiling(value: f64) -> usize {
    value.ceil() as usize
}

#[cfg(test)]
mod tests {
    use core::f64::consts::{FRAC_PI_2, PI, TAU};

    use escher_domain::{FundamentalDomain, PairingKind};
    use escher_geometry::hyperbolic;
    use escher_signature::Geometry;
    use glam::{DVec2, DVec3};

    use super::Conformal;
    use super::angles::even_turns;
    use super::boundary::Solutions;
    use super::derivative::Derivative;
    use super::tile::{Tile, disk};
    use crate::golden_images::{domain_with_settings, domain_with_values};
    use crate::mask::MaskMap;
    use crate::mirror_tile::{Extent, MirrorTile, TileCorner};
    use crate::picture_map::PictureMap;
    use crate::triangle_map::{TileMap, extent};

    fn margin(domain: &FundamentalDomain) -> f64 {
        let report = domain.verify();
        [
            report.isometries(),
            report.pairings(),
            report.walls(),
            report.relators(),
            report.angles(),
            report.area(),
        ]
        .iter()
        .map(|check| check.tolerance() / check.residual())
        .fold(f64::INFINITY, f64::min)
    }

    fn check_margin(name: &str, domain: &FundamentalDomain) {
        let margin = margin(domain);
        println!("{name}: built with the margin {margin:.1}");
        assert!(
            margin >= 4.0,
            "{name} is nearly refused, with the margin {margin}"
        );
    }

    fn map_of(name: &str, domain: &FundamentalDomain) -> MaskMap {
        check_margin(name, domain);
        let map = PictureMap::new(domain)
            .checked()
            .unwrap_or_else(|error| panic!("{name}: {error}"))
            .clone();
        assert!(matches!(map, MaskMap::Conformal(_)), "{name}");
        map
    }

    fn flat_of(name: &str, map: &MaskMap, point: DVec3) -> DVec2 {
        map.map(point)
            .unwrap_or_else(|| panic!("{name}: {point} has no flat point"))
    }

    #[derive(Default)]
    struct Compared {
        inside: f64,
        corners: f64,
        points: usize,
    }

    impl Compared {
        fn add(
            &mut self,
            name: &str,
            exact: &TileMap,
            polygon: &[DVec2],
            map: impl Fn(DVec3) -> Option<DVec2>,
        ) {
            let size = extent(polygon);
            for (corner, expected) in polygon.iter().zip(&exact.polygon) {
                self.corners = self.corners.max(corner.distance(*expected) / size);
            }
            let mut most = 0.0_f64;
            for (point, expected) in exact.samples() {
                let flat =
                    map(point).unwrap_or_else(|| panic!("{name}: {point} has no flat point"));
                most = most.max(flat.distance(expected) / size);
                self.points += 1;
            }
            println!("{name}: {most:e}");
            self.inside = self.inside.max(most);
        }

        fn check(&self, tolerance: f64) {
            let Self {
                inside,
                corners,
                points,
            } = self;
            println!(
                "{points} points lie {inside:e} from their places by hypergeometric functions, and the vertices {corners:e}, allowed {tolerance:e}"
            );
            assert!(inside.max(*corners) <= tolerance);
            assert!(*points >= 2000, "{points}");
        }
    }

    fn check_triangles(signatures: &[&str], tolerance: f64) {
        let mut compared = Compared::default();
        for &signature in signatures {
            let domain = domain_with_settings(signature, &[]);
            let map = map_of(signature, &domain);
            let exact = TileMap::of_triangle(&domain);
            compared.add(signature, &exact, map.polygon(), |point| map.map(point));
        }
        compared.check(tolerance);
    }

    fn mirror_tile(vertices: &[DVec3], orders: &[u32]) -> MirrorTile {
        let corners = vertices
            .iter()
            .zip(orders.iter().cycle())
            .map(|(&vertex, &order)| TileCorner { vertex, order })
            .collect();
        MirrorTile::whole(corners).expect("the tile has corners")
    }

    fn conformal(name: &str, vertices: &[DVec3], orders: &[u32], outline: &[DVec2]) -> Conformal {
        Conformal::new(&mirror_tile(vertices, orders), outline)
            .unwrap_or_else(|fault| panic!("{name}: {fault}"))
    }

    fn check_regular(tiles: &[(u32, u32)], tolerance: f64) {
        let mut compared = Compared::default();
        for &(count, order) in tiles {
            let name = format!("{count} corners of order {order}");
            let exact = TileMap::of_regular(count, order);
            let map = conformal(&name, &exact.vertices, &[order], &exact.outline);
            compared.add(&name, &exact, map.polygon(), |point| map.map(point));
        }
        compared.check(tolerance);
    }

    #[test]
    fn map_of_a_triangle_agrees_with_hypergeometric_functions() {
        check_triangles(
            &[
                "*732",
                "*542",
                "*642",
                "*444",
                "*433",
                "*(12)32",
                "*(12)(12)(12)",
                "732",
                "444",
            ],
            1.5e-6,
        );
    }

    #[test]
    fn map_of_a_sharp_triangle_agrees_with_hypergeometric_functions() {
        check_triangles(
            &[
                "*(100)32",
                "*(100)(100)(100)",
                "*(100)(30)(30)",
                "*(100)(100)2",
                "(100)32",
            ],
            1.6e-5,
        );
    }

    #[test]
    fn map_of_a_regular_tile_agrees_with_hypergeometric_functions() {
        check_regular(
            &[(4, 3), (4, 12), (5, 2), (5, 4), (6, 2), (8, 2), (8, 3)],
            2.4e-5,
        );
    }

    #[test]
    fn map_of_a_sharp_regular_tile_agrees_with_hypergeometric_functions() {
        check_regular(&[(4, 100), (6, 100), (8, 100)], 1.4e-4);
    }

    #[test]
    fn map_of_a_rhombic_tile_agrees_with_hypergeometric_functions_at_the_evenest_angles() {
        let mut compared = Compared::default();
        for orders in [[3, 2], [5, 3], [7, 2], [12, 4], [30, 3]] {
            let name = format!("rhombus with the orders {orders:?}");
            let exact = TileMap::evenest_rhombus(orders, &TileMap::rhombus(orders));
            let map = conformal(&name, &exact.vertices, &orders, &exact.outline);
            compared.add(&name, &exact, map.polygon(), |point| map.map(point));
        }
        compared.check(1.7e-5);
    }

    #[derive(Clone, Copy, Debug)]
    struct Limits {
        edge: f64,
        outside: f64,
        seam: f64,
    }

    #[derive(Debug, Default)]
    struct Worst {
        edge: f64,
        outside: f64,
        seam: f64,
        shear: f64,
        points: usize,
    }

    struct Fan {
        centre: DVec3,
        vertices: Vec<DVec3>,
    }

    impl Fan {
        fn of(domain: &FundamentalDomain) -> Self {
            let vertices = domain.vertices().to_vec();
            let centre =
                hyperbolic::normalize_point(vertices.iter().sum()).expect("the domain is bounded");
            Self { centre, vertices }
        }

        fn side(&self, side: usize, fraction: f64) -> DVec3 {
            let count = self.vertices.len();
            let (start, end) = (
                self.vertices[(side + count - 1) % count],
                self.vertices[side],
            );
            let length = hyperbolic::distance(start, end);
            if fraction <= 0.0 {
                return start;
            }
            if fraction >= 1.0 {
                return end;
            }
            (((1.0 - fraction) * length).sinh() * start + (fraction * length).sinh() * end)
                / length.sinh()
        }

        fn point(&self, side: usize, fraction: f64, ring: f64) -> DVec3 {
            let chart = |point: DVec3| point / point.z;
            let end = chart(self.side(side, fraction));
            hyperbolic::normalize_point(chart(self.centre).lerp(end, ring))
                .expect("the point lies in the domain")
        }

        fn clearance(&self, point: DVec3) -> f64 {
            self.vertices
                .iter()
                .map(|&vertex| hyperbolic::distance(vertex, point))
                .fold(1.0, f64::min)
        }
    }

    fn fractions() -> Vec<f64> {
        let near = (0..24).map(|index| 0.5 * 0.5_f64.powi(index));
        let mut all: Vec<f64> = near.flat_map(|step| [step, 1.0 - step]).collect();
        all.extend((0..=20).map(|index| f64::from(index) / 20.0));
        all.sort_by(f64::total_cmp);
        all.dedup();
        all
    }

    fn check_edges(name: &str, domain: &FundamentalDomain, map: &MaskMap, worst: &mut Worst) {
        let fan = Fan::of(domain);
        let polygon = map.polygon();
        let size = extent(polygon);
        let count = polygon.len();
        let mut runs: Vec<Vec<f64>> = Vec::new();
        for side in 0..count {
            let (start, end) = (polygon[(side + count - 1) % count], polygon[side]);
            let edge = end - start;
            let mut run = Vec::new();
            for fraction in fractions() {
                let flat = flat_of(name, map, fan.side(side, fraction));
                let place = (flat - start).dot(edge) / edge.length_squared();
                let mut gap = (flat - start).perp_dot(edge).abs() / edge.length();
                if fraction <= 0.0 || fraction >= 1.0 {
                    gap = flat.distance(start + fraction * edge);
                }
                worst.edge = worst.edge.max(gap / size);
                run.push(place * edge.length() / size);
                worst.points += 1;
            }
            for pair in run.windows(2) {
                worst.edge = worst.edge.max(pair[0] - pair[1]);
            }
            runs.push(run);
        }
        for (side, data) in domain.sides().iter().enumerate() {
            if matches!(data.kind(), PairingKind::Mirror) {
                continue;
            }
            let length = |run: &[f64]| run.last().copied().unwrap_or_default();
            let (run, other) = (&runs[side], &runs[data.partner()]);
            for (place, across) in run.iter().zip(other.iter().rev()) {
                let gap = (place - (length(other) - across)).abs();
                worst.seam = worst.seam.max(gap);
            }
        }
    }

    fn check_inside(name: &str, domain: &FundamentalDomain, map: &MaskMap, worst: &mut Worst) {
        let fan = Fan::of(domain);
        let polygon = map.polygon();
        let size = extent(polygon);
        let count = polygon.len();
        let inside = |flat: DVec2| {
            (0..count)
                .map(|side| {
                    let start = polygon[(side + count - 1) % count];
                    let edge = polygon[side] - start;
                    edge.perp_dot(flat - start) / edge.length()
                })
                .fold(f64::INFINITY, f64::min)
        };
        let rings = || (0..=16).map(|ring| f64::from(ring) / 16.0);
        let deep = || (5..30).map(|step| 1.0 - 0.5_f64.powi(step));
        for side in 0..count {
            for spoke in 0..=16 {
                let fraction = f64::from(spoke) / 16.0;
                let is_corner = spoke == 0 || spoke == 16;
                for ring in rings()
                    .chain(deep())
                    .filter(|&ring| ring < 1.0 || !is_corner)
                {
                    let point = fan.point(side, fraction, ring);
                    let flat = flat_of(name, map, point);
                    worst.outside = worst.outside.max(-inside(flat) / size);
                    worst.points += 1;
                    if ring < 1.0 {
                        worst.shear = worst.shear.max(shear(name, map, &fan, point));
                    }
                }
            }
        }
    }

    const RESOLVED: f64 = 1e-4;

    fn shear(name: &str, map: &MaskMap, fan: &Fan, point: DVec3) -> f64 {
        let step = 0.01 * fan.clearance(point);
        let place = hyperbolic::translation(point);
        let value = |x: f64, y: f64| {
            let near = hyperbolic::from_disk(DVec2::new(x, y)).expect("the step is small");
            map.map(place * near)
        };
        let (Some(right), Some(left), Some(up), Some(down)) = (
            value(step, 0.0),
            value(-step, 0.0),
            value(0.0, step),
            value(0.0, -step),
        ) else {
            assert!(
                map.map(point).is_some(),
                "{name}: {point} has no flat point"
            );
            return 0.0;
        };
        let (along, across) = (right - left, up - down);
        if along.length().max(across.length()) < RESOLVED * extent(map.polygon()) {
            return 0.0;
        }
        assert!(
            along.perp_dot(across) > 0.0,
            "{name}: the map folds or reflects at {point}"
        );
        let turned = DVec2::new(-across.y, across.x);
        (along + turned).length() / (along - turned).length()
    }

    fn check_shapes(shapes: &[(&str, &[f64], f64)], limits: Limits) {
        let mut worst = Worst::default();
        for (signature, settings, shear) in shapes {
            let domain = domain_with_values(signature, settings);
            let name = format!("{signature} {settings:?}");
            let map = map_of(&name, &domain);
            let mut own = Worst::default();
            check_edges(&name, &domain, &map, &mut own);
            check_inside(&name, &domain, &map, &mut own);
            println!("{name}: {own:?}, allowed shear {shear:e}");
            assert!(own.shear <= *shear, "{name}: {}", own.shear);
            worst.edge = worst.edge.max(own.edge);
            worst.outside = worst.outside.max(own.outside);
            worst.seam = worst.seam.max(own.seam);
            worst.points += own.points;
        }
        println!("largest: {worst:?}, allowed {limits:?}");
        assert!(worst.edge <= limits.edge);
        assert!(worst.outside <= limits.outside);
        assert!(worst.seam <= limits.seam);
    }

    #[test]
    fn map_keeps_angles_and_edges_on_the_common_tiles() {
        check_shapes(
            &[
                ("*732", &[], 1.5e-3),
                ("732", &[], 1.5e-3),
                ("*3333", &[], 1.5e-3),
                ("3333", &[], 1.5e-3),
                ("*22222", &[], 1.5e-3),
                ("22222", &[], 1.5e-3),
                ("*5432", &[], 1.5e-3),
                ("3222", &[], 1.5e-3),
                ("*(12)532", &[1.3], 1.5e-3),
                ("222222", &[], 1.5e-3),
            ],
            Limits {
                edge: 8e-6,
                outside: 7e-6,
                seam: 7e-7,
            },
        );
    }

    #[test]
    fn map_keeps_angles_and_edges_at_the_ends_of_the_shapes() {
        check_shapes(
            &[
                ("*3333", &[0.5], 1.3e-3),
                ("*3333", &[3.5], 1.3e-3),
                ("*3222", &[0.5], 1.3e-3),
                ("*3222", &[3.5], 3.6e-3),
                ("*22222", &[0.5, 0.5], 1.3e-3),
                ("*22222", &[3.5, 3.5], 1.3e-3),
                ("*22222", &[0.5, 3.5], 1.3e-3),
                ("*22222", &[3.5, 0.5], 1.3e-3),
            ],
            Limits {
                edge: 1.4e-5,
                outside: 1.3e-5,
                seam: 0.0,
            },
        );
    }

    #[test]
    fn map_keeps_angles_and_edges_on_tiles_with_eight_corners() {
        check_shapes(
            &[
                ("*22222222", &[], 1.5e-3),
                ("*22222222", &[0.5], 1.5e-3),
                ("*22222222", &[3.5], 1.5e-3),
            ],
            Limits {
                edge: 1.3e-5,
                outside: 6.3e-6,
                seam: 0.0,
            },
        );
    }

    #[test]
    fn map_keeps_angles_and_edges_on_a_double_with_many_sides() {
        check_shapes(
            &[("22222222", &[], 9e-4), ("5222222", &[], 9e-4)],
            Limits {
                edge: 6.1e-7,
                outside: 5.3e-7,
                seam: 4.8e-8,
            },
        );
    }

    #[test]
    fn map_keeps_angles_and_edges_at_the_sharpest_corners() {
        check_shapes(
            &[
                ("*(100)(100)(100)", &[], 2.9e-2),
                ("*(100)(30)(30)", &[], 2.9e-2),
                ("(100)(30)(30)", &[], 2.9e-2),
                ("*(100)2222", &[], 2.9e-2),
                ("222(100)", &[], 2.9e-2),
                ("*(100)(100)(100)(100)", &[], 2.9e-2),
                ("*(100)(100)(100)(100)", &[3.5], 2.9e-2),
            ],
            Limits {
                edge: 1.3e-4,
                outside: 1.5e-4,
                seam: 1.7e-6,
            },
        );
    }

    #[test]
    fn map_keeps_angles_and_edges_on_seven_sharpest_corners() {
        check_shapes(
            &[(
                "*(100)(100)(100)(100)(100)(100)(100)",
                &[2.93, 3.26, 1.92, 1.14],
                2e-2,
            )],
            Limits {
                edge: 2.6e-5,
                outside: 2.9e-5,
                seam: 0.0,
            },
        );
    }

    type Orders = [u32; 3];

    const EVERY_PATTERN: &[Orders] = &[
        [2, 2, 3],
        [3, 7, 2],
        [12, 3, 5],
        [100, 2, 3],
        [2, 100, 100],
        [100, 100, 100],
    ];

    fn check_range(count: usize, shapes: &[(&[f64], &[Orders])], expected: usize) {
        let mirrored = shapes.iter().flat_map(|&(values, patterns)| {
            patterns.iter().map(move |orders| ("*", orders, values))
        });
        let turned = EVERY_PATTERN.iter().map(|orders| ("", orders, &[][..]));
        let (mut built, mut worst) = (0, Worst::default());
        for (star, orders, values) in mirrored.chain(turned) {
            let orders: Vec<String> = orders
                .iter()
                .cycle()
                .take(count)
                .map(|order| format!("({order})"))
                .collect();
            let text = format!("{star}{}", orders.concat());
            let domain = domain_with_values(&text, values);
            if domain.geometry() != Geometry::Hyperbolic {
                continue;
            }
            let name = format!("{text} {values:?}");
            let map = map_of(&name, &domain);
            check_edges(&name, &domain, &map, &mut worst);
            let fan = Fan::of(&domain);
            for side in 0..fan.vertices.len() {
                for fraction in [1e-9, 1e-3, 0.1, 0.5, 0.97, 1.0 - 1e-6] {
                    for ring in [0.0, 0.4, 0.8, 0.99, 1.0 - 1e-6, 1.0] {
                        flat_of(&name, &map, fan.point(side, fraction, ring));
                    }
                }
            }
            built += 1;
        }
        println!("{built} tiles have a map: {worst:?}");
        assert_eq!(built, expected);
        assert!(worst.edge <= 1.3e-4 && worst.seam <= 2e-5, "{worst:?}");
    }

    #[test]
    fn every_tile_with_three_corners_has_a_map_without_gaps() {
        check_range(3, &[(&[], EVERY_PATTERN)], 10);
    }

    #[test]
    fn every_tile_with_four_corners_has_a_map_without_gaps() {
        check_range(
            4,
            &[
                (&[], EVERY_PATTERN),
                (&[0.5], EVERY_PATTERN),
                (&[3.5], EVERY_PATTERN),
            ],
            24,
        );
    }

    #[test]
    fn every_tile_with_five_corners_has_a_map_without_gaps() {
        check_range(
            5,
            &[
                (&[], EVERY_PATTERN),
                (&[0.55], EVERY_PATTERN),
                (&[3.5], EVERY_PATTERN),
                (&[0.5, 3.5], EVERY_PATTERN),
                (&[3.5, 0.5], EVERY_PATTERN),
                (&[0.5], &[[2, 2, 3], [3, 7, 2], [100, 2, 3], [2, 100, 100]]),
            ],
            40,
        );
    }

    #[test]
    fn every_tile_with_six_corners_has_a_map_without_gaps() {
        check_range(
            6,
            &[
                (&[], EVERY_PATTERN),
                (&[0.65], EVERY_PATTERN),
                (&[3.5], EVERY_PATTERN),
                (&[0.8, 3.0], EVERY_PATTERN),
                (&[3.5, 0.7], EVERY_PATTERN),
                (&[0.5], &[[2, 2, 3], [3, 7, 2], [100, 2, 3], [2, 100, 100]]),
                (
                    &[3.5, 0.5],
                    &[[2, 2, 3], [3, 7, 2], [12, 3, 5], [100, 2, 3], [2, 100, 100]],
                ),
            ],
            45,
        );
    }

    #[test]
    fn every_tile_with_seven_corners_has_a_map_without_gaps() {
        check_range(
            7,
            &[
                (&[], EVERY_PATTERN),
                (&[1.0], EVERY_PATTERN),
                (&[3.5], EVERY_PATTERN),
                (&[1.5, 3.5], EVERY_PATTERN),
                (&[2.5, 1.2], EVERY_PATTERN),
            ],
            36,
        );
    }

    #[test]
    fn every_tile_with_eight_corners_has_a_map_without_gaps() {
        check_range(
            8,
            &[
                (&[], EVERY_PATTERN),
                (&[1.0], EVERY_PATTERN),
                (&[3.5], EVERY_PATTERN),
                (&[1.5, 3.0], EVERY_PATTERN),
                (&[3.5, 1.4], EVERY_PATTERN),
            ],
            36,
        );
    }

    const EVENNESS: f64 = 1e-3;

    fn unevenness(tile: &Tile, solutions: &Solutions, extent: Extent, turns: &[f64]) -> f64 {
        const STEPS: u32 = 7;
        let derivative = Derivative::new(tile, solutions, turns);
        let klein = |vertex: DVec3| vertex.truncate() / vertex.z;
        let (mut total, mut mean, mut square) = (0.0, 0.0, 0.0);
        let step = |index: u32| (f64::from(index) + 0.5) / f64::from(STEPS);
        for side in 0..tile.count() {
            let [start, end] = [tile.before(side), side].map(|index| klein(tile.vertices[index]));
            for ring in 0..STEPS {
                for spoke in 0..STEPS {
                    let place = step(ring) * start.lerp(end, step(spoke));
                    let lapse = 1.0 - place.length_squared();
                    let point = DVec3::from((place, 1.0)) / lapse.sqrt();
                    let position = disk(point);
                    let scale = derivative.at(position).norm() * (1.0 - position.norm_sqr());
                    let weight = step(ring) * start.perp_dot(end) / lapse.powf(1.5);
                    total += weight;
                    mean += weight * scale.ln();
                    square += weight * scale.ln().powi(2);
                }
            }
        }
        let of_the_polygon: f64 = turns
            .iter()
            .enumerate()
            .map(|(corner, turn)| match (extent, corner) {
                (Extent::Half, 0 | 1) => (2.0 * turn - PI).powi(2),
                (Extent::Half, _) => 2.0 * turn.powi(2),
                (Extent::Whole, _) => turn.powi(2),
            })
            .sum();
        square / total - (mean / total).powi(2) + EVENNESS * of_the_polygon
    }

    fn check_least(name: &str, tile: &Tile, solutions: &Solutions, extent: Extent) -> usize {
        const CHANGE: f64 = 1e-3;
        let turns = even_turns(tile, solutions, extent).expect("the turns are finite");
        let sum: f64 = turns.iter().sum();
        assert!((sum - TAU).abs() < 1e-12, "{name}: {sum}");
        let least = unevenness(tile, solutions, extent, &turns);
        let is_axis = |corner: usize| extent == Extent::Half && corner < 2;
        let is_fixed = |corner: usize| is_axis(corner) && tile.orders[corner] == 2;
        let floor = |corner: usize| {
            if is_axis(corner) {
                FRAC_PI_2 + 0.05
            } else {
                0.1
            }
        };
        let mut held = 0;
        for (corner, &turn) in turns.iter().enumerate() {
            if is_fixed(corner) {
                assert_eq!(turn, FRAC_PI_2, "{name}: corner {corner}");
            } else {
                assert!(turn >= floor(corner) - 1e-12, "{name}: {turns:?}");
                held += usize::from(turn < floor(corner) + CHANGE);
            }
        }
        for more in 0..tile.count() {
            for less in 0..tile.count() {
                if more == less || is_fixed(more) || is_fixed(less) {
                    continue;
                }
                let mut other = turns.clone();
                other[more] += CHANGE;
                other[less] -= CHANGE;
                if other[less] >= floor(less) {
                    let changed = unevenness(tile, solutions, extent, &other);
                    assert!(least < changed, "{name}: {turns:?} {other:?}");
                }
            }
        }
        held
    }

    #[test]
    fn flat_angles_of_a_double_make_the_scale_the_most_even() {
        for (signature, orders) in [
            ("5432", [5, 4, 3, 2]),
            ("(12)532", [12, 5, 3, 2]),
            ("3222", [3, 2, 2, 2]),
            ("3322", [3, 3, 2, 2]),
        ] {
            let domain = domain_with_settings(signature, &[]);
            let own = MirrorTile::of(&domain).expect("the domain is a double");
            assert_eq!(own.extent(), Extent::Half, "{signature}");
            let (tile, _) = Tile::centred(&own).expect("the tile has walls");
            assert_eq!(tile.orders, orders, "{signature}");
            let solutions = Solutions::new(&tile);
            for extent in [Extent::Whole, Extent::Half] {
                check_least(signature, &tile, &solutions, extent);
            }
        }
    }

    #[test]
    fn flat_angles_make_the_scale_the_most_even_where_corners_are_held_at_the_least_angle() {
        let mut held = 0;
        for (signature, values) in [
            ("*262642", &[1.465, 1.833, 0.51][..]),
            ("*262642", &[2.96, 0.78, 1.54]),
            ("*22763", &[1.757, 0.51]),
            ("*6333264", &[0.69, 2.69, 1.36, 3.44]),
            ("*22222222", &[1.529, 1.529, 1.529, 1.529, 0.51]),
            ("*22222222", &[2.96, 3.09, 1.34, 3.04, 1.58]),
            ("*3222", &[3.5]),
            ("*(24)(23)(10)(7)", &[]),
        ] {
            let name = format!("{signature} {values:?}");
            let domain = domain_with_values(signature, values);
            check_margin(&name, &domain);
            let own = MirrorTile::of(&domain).expect("the domain is a tile of mirrors");
            let (tile, _) = Tile::centred(&own).expect("the tile has walls");
            let solutions = Solutions::new(&tile);
            held += check_least(&name, &tile, &solutions, Extent::Whole);
        }
        println!("{held} corners are held");
        assert!(held >= 1);
    }

    fn largest_step(outlines: &[Vec<DVec2>]) -> f64 {
        outlines
            .windows(2)
            .flat_map(|pair| {
                let size = extent(&pair[0]);
                pair[0]
                    .iter()
                    .zip(&pair[1])
                    .map(move |(before, after)| before.distance(*after) / size)
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn outline_does_not_leap_while_a_slider_moves() {
        const STEPS: u32 = 12;
        for (signature, values, slider, middle) in [
            ("*262642", &[1.465, 1.833, 0.744][..], 2, 0.744),
            ("*262642", &[2.964, 0.782, 1.54], 2, 1.54),
            ("*22763", &[1.34, 0.565], 1, 0.565),
            ("*22763", &[1.757, 0.565], 1, 0.565),
            ("*3222", &[3.39], 0, 3.39),
            ("*22222", &[0.746, 3.33], 1, 3.33),
            ("*6333264", &[0.69, 2.688, 1.364, 3.44], 0, 0.69),
            ("*22222222", &[2.958, 3.092, 1.335, 3.04, 1.576], 3, 3.04),
        ] {
            let outline = |value: f64| {
                let mut values = values.to_vec();
                values[slider] = value;
                let name = format!("{signature} {values:?}");
                map_of(&name, &domain_with_values(signature, &values))
                    .polygon()
                    .to_vec()
            };
            for step in [0.01, 1e-4] {
                let outlines: Vec<_> = (0..=STEPS)
                    .map(|index| middle + step * (f64::from(index) - 0.5 * f64::from(STEPS)))
                    .map(outline)
                    .collect();
                let most = largest_step(&outlines);
                println!("{signature} {values:?}: {most:e} in steps of {step}");
                assert!(most <= 1.5 * step, "{signature} {values:?}: {most}");
            }
        }
    }

    #[test]
    fn rounding_of_the_vertices_hardly_moves_the_outline() {
        for (signature, values) in [
            ("*22222", &[3.5, 3.5][..]),
            ("*3222", &[3.3905]),
            ("*262642", &[1.465, 1.833, 0.744]),
            ("*22763", &[1.34, 0.547]),
            ("*22222222", &[2.96, 3.09, 1.34, 3.04, 1.58]),
        ] {
            let domain = domain_with_values(signature, values);
            let name = format!("{signature} {values:?}");
            let plain = map_of(&name, &domain);
            let orders: Vec<u32> = MirrorTile::of(&domain)
                .expect("the domain is a tile of mirrors")
                .corners()
                .iter()
                .map(|corner| corner.order)
                .collect();
            let moved: Vec<DVec3> = domain
                .vertices()
                .iter()
                .zip([4e-16, -4e-16, 0.0].iter().cycle())
                .map(|(&vertex, change)| vertex * (1.0 + change))
                .collect();
            let map = conformal(&name, &moved, &orders, plain.polygon());
            let gap = largest_step(&[plain.polygon().to_vec(), map.polygon().to_vec()]);
            println!("{name}: {gap:e}");
            assert!(gap <= 1e-6, "{name}: {gap:e}");
        }
    }

    #[test]
    fn outline_of_a_symmetric_tile_is_symmetric() {
        let domain = domain_with_values("*22222", &[3.5, 3.5]);
        let map = map_of("*22222", &domain);
        let curved: Vec<f64> = (0..5)
            .map(|side| {
                hyperbolic::distance(domain.vertices()[(side + 4) % 5], domain.vertices()[side])
            })
            .collect();
        let flat: Vec<f64> = (0..5)
            .map(|side| map.polygon()[(side + 4) % 5].distance(map.polygon()[side]))
            .collect();
        let size = extent(map.polygon());
        let mirrored = |lengths: &[f64], axis: usize| {
            (0..5)
                .map(|side| (lengths[side] - lengths[(axis + 5 - side) % 5]).abs())
                .fold(0.0, f64::max)
        };
        let axes: Vec<usize> = (0..5)
            .filter(|&axis| mirrored(&curved, axis) < 1e-9)
            .collect();
        assert!(!axes.is_empty(), "{curved:?}");
        for axis in axes {
            let gap = mirrored(&flat, axis) / size;
            println!("{gap:e} across the axis {axis}");
            assert!(gap <= 3.5e-6, "{flat:?}");
        }
    }

    fn corner_angles(polygon: &[DVec2]) -> Vec<f64> {
        let count = polygon.len();
        (0..count)
            .map(|corner| {
                let after = polygon[(corner + 1) % count] - polygon[corner];
                let before = polygon[(corner + count - 1) % count] - polygon[corner];
                after.angle_to(before)
            })
            .collect()
    }

    #[test]
    fn triangles_with_equal_corners_have_equal_flat_angles() {
        for (signature, equal, tolerance) in [
            ("*555", &[[0, 1], [1, 2]][..], 1.2e-5),
            ("*777", &[[0, 1], [1, 2]], 1.2e-5),
            ("*(12)(12)(12)", &[[0, 1], [1, 2]], 1.2e-5),
            ("*(12)(12)2", &[[0, 1]], 1.2e-5),
            ("*662", &[[0, 1]], 1.2e-5),
            ("*(100)(30)(30)", &[[1, 2]], 1.6e-4),
            ("*(100)(100)(100)", &[[0, 1], [1, 2]], 1.6e-4),
            ("732", &[[1, 3]], 1e-14),
            ("555", &[[0, 2]], 1.2e-5),
            ("555", &[[1, 3]], 1e-14),
        ] {
            let map = map_of(signature, &domain_with_settings(signature, &[]));
            let angles = corner_angles(map.polygon());
            for &[first, second] in equal {
                let gap = (angles[first] - angles[second]).abs();
                println!("{signature}: {gap:e}, allowed {tolerance:e}");
                assert!(gap <= tolerance, "{signature}: {angles:?}");
            }
        }
    }

    #[test]
    fn map_does_not_depend_on_the_order_of_the_corners() {
        for (signature, values) in [
            ("*262642", &[1.465, 1.833, 0.744][..]),
            ("*22763", &[1.34, 0.547]),
            ("*(12)(40)(3)(3)(4)", &[]),
        ] {
            let domain = domain_with_values(signature, values);
            let own = MirrorTile::of(&domain).expect("the domain is a tile of mirrors");
            let plain = map_of(signature, &domain);
            let count = own.corners().len();
            let place = |index: usize| (own.corners()[index], plain.polygon()[index]);
            let turned: Vec<_> = (0..count).map(|index| place((index + 2) % count)).collect();
            let reversed: Vec<_> = (0..count)
                .rev()
                .map(place)
                .map(|(corner, flat)| {
                    let vertex = corner.vertex * DVec3::new(1.0, -1.0, 1.0);
                    let corner = TileCorner { vertex, ..corner };
                    (corner, flat * DVec2::new(1.0, -1.0))
                })
                .collect();
            for corners in [turned, reversed] {
                let (tile, outline): (Vec<_>, Vec<_>) = corners.into_iter().unzip();
                let tile = MirrorTile::whole(tile).expect("the tile has corners");
                let map = Conformal::new(&tile, &outline).expect("the map is finite");
                let gap = largest_step(&[outline, map.polygon().to_vec()]);
                println!("{signature}: {gap:e}");
                assert!(gap <= 2.5e-8, "{signature}: {gap:e}");
            }
        }
    }

    #[test]
    fn parts_of_the_map_join_on_tiles_whose_corners_differ_much() {
        check_shapes(
            &[
                ("(12)(40)(3)(3)(4)(100)(5)", &[], 2.5e-2),
                ("(66)(24)(97)(98)", &[], 2.5e-2),
                ("(99)(100)(100)", &[], 2.5e-2),
                ("*(24)(23)(10)(7)", &[], 2.5e-2),
                ("*2223", &[3.5], 3.6e-3),
            ],
            Limits {
                edge: 6e-5,
                outside: 6e-5,
                seam: 1.5e-5,
            },
        );
    }
}
