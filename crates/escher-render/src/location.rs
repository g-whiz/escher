use escher_domain::FundamentalDomain;
use escher_geometry::hyperbolic;
use escher_signature::Geometry;
use glam::{DMat3, DVec2, DVec3};

use crate::ring::Ring;

const SAME_TILE: f64 = 1.0e-3;

/// What an image shows at one position: the paint, the point of the picture,
/// and the tile.
///
/// Get one from [`Renderer::locate`](crate::Renderer::locate).
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_render::{Colour, Fill, RenderOptions, Renderer};
/// use escher_signature::Signature;
/// use glam::DVec2;
///
/// let domain = FundamentalDomain::build(&"*442".parse::<Signature>()?)?;
/// let fill = Fill::Parity([Colour::WHITE, Colour::BLACK]);
/// let options = RenderOptions::builder(fill).size(80, 80).build()?;
/// let renderer = Renderer::new(&domain, options)?;
/// let middle = renderer.locate(DVec2::new(40.0, 40.0), 1, 1).ok_or("no tile")?;
/// let corner = renderer.locate(DVec2::ZERO, 1, 1).ok_or("no tile")?;
/// assert_eq!(middle.colour(), 0);
/// assert!(middle.picture().is_some());
/// assert_ne!(middle.tile(), corner.tile());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Location {
    colour: u32,
    picture: Option<DVec2>,
    tile: Option<Tile>,
}

impl Location {
    pub(crate) fn new(colour: u32, picture: Option<DVec2>, tile: Option<Tile>) -> Self {
        Self {
            colour,
            picture,
            tile,
        }
    }

    /// Returns the index of the paint or colour of the tile in the fill,
    /// counted from 0.
    ///
    /// It is the coset for [`Fill::Cosets`](crate::Fill::Cosets), the picture
    /// for [`Fill::WholeFace`](crate::Fill::WholeFace), the face type for
    /// [`Fill::Wythoff`](crate::Fill::Wythoff), 0 or 1 for
    /// [`Fill::Parity`](crate::Fill::Parity), and 0 for
    /// [`Fill::One`](crate::Fill::One).
    #[must_use]
    pub fn colour(self) -> u32 {
        self.colour
    }

    /// Returns the point of the picture that the position shows under a
    /// [`Paint::Image`](crate::Paint::Image).
    ///
    /// It is relative to the centre of the picture, to the right and down, in
    /// units of the shorter side of the picture, as is the offset of a
    /// [`PicturePlacement`](crate::PicturePlacement). It does not depend on
    /// the paint, so for a [`Paint::Placed`](crate::Paint::Placed) it is the
    /// point before the placement of the picture, and a solid paint has one
    /// too.
    ///
    /// It is `None` when the tile has no flat polygon, which is the case for
    /// [`Fill::Wythoff`](crate::Fill::Wythoff) and for the domains that
    /// [`Masks::new`](crate::Masks::new) refuses for that reason, when the map
    /// onto the polygon gives no point, and when the given width or height of
    /// the picture is 0.
    #[must_use]
    pub fn picture(self) -> Option<DVec2> {
        self.picture
    }

    /// Returns the tile, which is a copy of the domain, or a face of the
    /// tiling for [`Fill::Wythoff`](crate::Fill::Wythoff) and
    /// [`Fill::WholeFace`](crate::Fill::WholeFace).
    ///
    /// It is `None` for a copy of a domain without a flat polygon, such as the
    /// domain of `*55`.
    #[must_use]
    pub fn tile(self) -> Option<Tile> {
        self.tile
    }
}

/// One tile of the tiling, which is a copy of the domain or a face.
///
/// Get one from [`Location::tile`], compare it with another one, and pass it
/// to [`Renderer::tile_rows`](crate::Renderer::tile_rows) to find its pixels.
/// It holds the place of one marked point of the tile in the tiling and not
/// its place in an image, so it stays valid when the view, the size of the
/// image, the hyperbolic model, or the colours change. All parts of one face
/// give the same tile.
///
/// In a ring, the tiles that show the same part of the picture in different
/// repeats are one tile.
///
/// Two tiles are equal when their marked points are less than 0.001 apart,
/// which allows for rounding. The comparison means something only for two
/// tiles of the same domain that are both copies of the domain or both faces
/// of the same construction, and within the range in which the fold of the
/// domain is accurate, which the documentation of [`fold`](crate::fold)
/// states.
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    geometry: Geometry,
    point: DVec3,
}

impl Tile {
    pub(crate) fn within_one_repeat(self, ring: Ring, lengths: i32) -> Self {
        Self {
            point: ring.within_one_repeat(self.point, lengths),
            ..self
        }
    }

    fn distance(self, other: Self) -> f64 {
        let chord = self.point - other.point;
        match self.geometry {
            Geometry::Hyperbolic => {
                2.0 * (hyperbolic::form(chord, chord).max(0.0).sqrt() / 2.0).asinh()
            }
            Geometry::Euclidean | Geometry::Spherical => chord.length(),
        }
    }
}

impl PartialEq for Tile {
    fn eq(&self, other: &Self) -> bool {
        self.geometry == other.geometry && self.distance(*other) < SAME_TILE
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Tiles {
    geometry: Geometry,
    inverses: Vec<DMat3>,
}

impl Tiles {
    pub(crate) fn none(geometry: Geometry) -> Self {
        Self {
            geometry,
            inverses: Vec::new(),
        }
    }

    pub(crate) fn new(domain: &FundamentalDomain) -> Self {
        let sides = domain.sides();
        Self {
            geometry: domain.geometry(),
            inverses: sides
                .iter()
                .map(|side| sides[side.partner()].pairing())
                .collect(),
        }
    }

    pub(crate) fn tile(&self, mark: DVec3, sides: &[u8]) -> Tile {
        let point = sides.iter().rev().fold(mark, |point, &side| {
            self.inverses[usize::from(side)] * point
        });
        Tile {
            geometry: self.geometry,
            point,
        }
    }
}

#[cfg(test)]
mod tests {
    use core::f64::consts::TAU;

    use escher_domain::{FundamentalDomain, ShapeParameters, parameters};
    use escher_geometry::hyperbolic;
    use escher_signature::{Geometry, Signature};
    use glam::{DMat3, DVec3};

    use super::{SAME_TILE, Tile, Tiles};
    use crate::fold::fold;
    use crate::golden_images::{
        MARKINGS, WYTHOFF_DOMAINS, domain_with_settings, marks_text, mask_domains,
    };
    use crate::picture_map::PictureMap;
    use crate::wythoff::Wythoff;
    use escher_reference::{Reference, error, normalize, vector};

    const STEPS: usize = 4;
    const SEPARATION: f64 = 8.0;
    const SAME_ELEMENT: f64 = 5.0e-3;

    fn marked(domain: &FundamentalDomain) -> DVec3 {
        PictureMap::new(domain)
            .centre()
            .unwrap_or_else(|| panic!("the domain has no mask polygon"))
    }

    fn elements(domain: &FundamentalDomain) -> Vec<DMat3> {
        let places = |matrix: DMat3| domain.vertices().iter().map(move |&at| matrix * at);
        let mut found = vec![DMat3::IDENTITY];
        let mut start = 0;
        for _ in 0..STEPS {
            let end = found.len();
            for index in start..end {
                for side in domain.sides() {
                    let next = found[index] * side.pairing();
                    let known = found.iter().any(|&other| {
                        places(next)
                            .zip(places(other))
                            .all(|(first, second)| (first - second).length() < SAME_ELEMENT)
                    });
                    if !known {
                        found.push(next);
                    }
                }
            }
            start = end;
        }
        found
    }

    #[derive(Debug)]
    struct Gaps {
        fixed: f64,
        moved: f64,
        nearest: String,
    }

    impl Gaps {
        fn new() -> Self {
            Self {
                fixed: 0.0,
                moved: f64::INFINITY,
                nearest: String::new(),
            }
        }

        fn record(&mut self, name: &str, geometry: Geometry, mark: DVec3, elements: &[DMat3]) {
            let home = Tile {
                geometry,
                point: mark,
            };
            for &element in elements {
                let gap = home.distance(Tile {
                    geometry,
                    point: element * mark,
                });
                if gap < SAME_TILE {
                    self.fixed = self.fixed.max(gap);
                } else if gap < self.moved {
                    self.moved = gap;
                    name.clone_into(&mut self.nearest);
                }
            }
        }

        fn check(&self) {
            assert!(self.fixed < SAME_TILE / SEPARATION, "{self:?}");
            assert!(self.moved > SAME_TILE * SEPARATION, "{self:?}");
        }
    }

    #[test]
    fn neighbouring_copies_of_every_domain_have_marked_points_far_beyond_the_tolerance() {
        let mut domains = mask_domains();
        for signature in ["*2222", "2222", "o", "**", "xx", "*x", "22*", "22x", "2*22"] {
            for aspect in [0.125, 8.0] {
                domains.push((
                    format!("{signature} aspect {aspect}"),
                    domain_with_settings(signature, &[("aspect", aspect)]),
                ));
            }
        }
        for signature in ["o", "2222"] {
            for aspect in [0.125, 8.0] {
                for skew in [-0.5, 0.5] {
                    let settings = [("aspect", aspect), ("skew", skew)];
                    domains.push((
                        format!("{signature} aspect {aspect} skew {skew}"),
                        domain_with_settings(signature, &settings),
                    ));
                }
            }
        }
        let mut refused = 0;
        for signature in [
            "*2223",
            "*3333",
            "*22222",
            "*2(10)44",
            "*222222",
            "*22222222",
        ] {
            let parsed: Signature = signature
                .parse()
                .unwrap_or_else(|error| panic!("{signature}: {error}"));
            let specs = parameters(&parsed);
            for pattern in 0..4 {
                let mut settings = ShapeParameters::new();
                for (index, spec) in specs.iter().enumerate() {
                    let long = pattern == 1 || (pattern > 1 && index % 2 == pattern - 2);
                    let value = if long { spec.maximum() } else { spec.minimum() };
                    settings.set(spec.name(), value);
                }
                match FundamentalDomain::build_with(&parsed, &settings) {
                    Ok(domain) => domains.push((format!("{signature} shape {pattern}"), domain)),
                    Err(_) => refused += 1,
                }
            }
        }
        println!("{refused} extreme shapes have no domain");
        let mut gaps = Gaps::new();
        for (name, domain) in &domains {
            let mark = marked(domain);
            let elements = elements(domain);
            let home = elements
                .iter()
                .filter(|&&element| {
                    let copy = Tile {
                        geometry: domain.geometry(),
                        point: element * mark,
                    };
                    copy.distance(Tile {
                        geometry: domain.geometry(),
                        point: mark,
                    }) < SAME_TILE
                })
                .count();
            assert_eq!(
                home, 1,
                "{name}: another copy has the marked point of the domain"
            );
            gaps.record(name, domain.geometry(), mark, &elements);
        }
        println!("{} domains: {gaps:?}", domains.len());
        gaps.check();
    }

    #[test]
    fn neighbouring_faces_of_every_construction_have_centres_far_beyond_the_tolerance() {
        let mut gaps = Gaps::new();
        let mut faces = 0;
        for signature in WYTHOFF_DOMAINS {
            let domain = domain_with_settings(signature, &[]);
            let elements = elements(&domain);
            for marks in MARKINGS {
                let Ok(wythoff) = Wythoff::new(&domain, marks) else {
                    continue;
                };
                let centres: Vec<DVec3> = wythoff
                    .faces()
                    .iter()
                    .map(|face| domain.vertices()[face.corner])
                    .collect();
                let name = format!("{signature} {}", marks_text(marks));
                for (index, &centre) in centres.iter().enumerate() {
                    gaps.record(&name, domain.geometry(), centre, &elements);
                    for &other in &centres[index + 1..] {
                        let tile = |point| Tile {
                            geometry: domain.geometry(),
                            point,
                        };
                        let gap = tile(centre).distance(tile(other));
                        assert!(gap > SAME_TILE * SEPARATION, "{name}: {gap}");
                    }
                    faces += 1;
                }
            }
        }
        println!("{faces} face types: {gaps:?}");
        gaps.check();
    }

    #[test]
    fn two_points_of_one_copy_give_equal_tiles_over_the_range_of_accuracy() {
        const POINTS: u32 = 4000;
        const LARGEST: f64 = SAME_TILE / 1024.0;
        for signature in ["*732", "732", "*642", "*3333", "3333", "*22222"] {
            let domain = domain_with_settings(signature, &[]);
            let mark = marked(&domain);
            let tiles = Tiles::new(&domain);
            let sides_of = |point: DVec3| {
                let mut sides = Vec::new();
                let result = fold(&domain, point, 1500, |side| {
                    sides.push(u8::try_from(side).unwrap_or(u8::MAX));
                });
                assert!(result.converged(), "{signature}: {point}");
                sides
            };
            let mut worst = 0.0_f64;
            for index in 0..POINTS {
                let share = f64::from(index) / f64::from(POINTS);
                let distance = 1.0 + 13.0 * share;
                let angle = TAU * (f64::from(index) * 0.618_033_988_749_894_9).fract();
                let point = DVec3::new(
                    distance.sinh() * angle.cos(),
                    distance.sinh() * angle.sin(),
                    distance.cosh(),
                );
                let sides = sides_of(point);
                let weights = (1_u32..).map(|order| f64::from(1 + index * order % 7));
                let inner: DVec3 = domain
                    .vertices()
                    .iter()
                    .zip(weights)
                    .map(|(&vertex, weight)| vertex * weight)
                    .sum();
                let inner =
                    hyperbolic::normalize_point(inner).unwrap_or_else(|error| panic!("{error}"));
                let beside = sides
                    .iter()
                    .rev()
                    .fold(inner, |at, &side| tiles.inverses[usize::from(side)] * at);
                let first = tiles.tile(mark, &sides);
                let second = tiles.tile(mark, &sides_of(beside));
                assert_eq!(first, second, "{signature} at distance {distance}");
                worst = worst.max(first.distance(second));
            }
            println!("{signature}: {POINTS} pairs, largest distance of equal tiles {worst:e}");
            assert!(worst <= LARGEST, "{signature}: {worst:e}");
        }
    }

    #[test]
    fn hyperbolic_distance_of_two_tiles_agrees_with_the_reference() {
        let mut reference = Reference::new();
        let mut worst = 0.0_f64;
        for index in 0..256_u32 {
            let along = 7.0 * f64::from(index) / 256.0;
            let apart = 10.0_f64.powf(-4.0 + 4.0 * f64::from(index % 16) / 15.0);
            let first = hyperbolic::boost(along) * hyperbolic::ORIGIN;
            let second = hyperbolic::boost(along)
                * hyperbolic::rotation(f64::from(index))
                * hyperbolic::boost(apart)
                * hyperbolic::ORIGIN;
            let tile = |point| Tile {
                geometry: Geometry::Hyperbolic,
                point,
            };
            let [exact_first, exact_second] =
                [first, second].map(|point| normalize(&vector(point.to_array())));
            let exact = reference.distance(&exact_first, &exact_second);
            let gap = tile(first).distance(tile(second));
            worst = worst.max(reference.approximate(&error(gap, &exact)).abs());
        }
        println!("largest error of the distance of two tiles {worst:e}");
        assert!(worst <= SAME_TILE / SEPARATION, "{worst:e}");
    }

    #[test]
    fn tiles_of_two_geometries_differ() {
        let tile = |geometry| Tile {
            geometry,
            point: DVec3::Z,
        };
        assert_eq!(tile(Geometry::Euclidean), tile(Geometry::Euclidean));
        assert_ne!(tile(Geometry::Euclidean), tile(Geometry::Spherical));
    }
}
