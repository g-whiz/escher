use core::f64::consts::{FRAC_2_PI, TAU};
use core::num::{NonZeroU8, NonZeroU32};
use core::ops::Range;

use escher_domain::FundamentalDomain;
use escher_geometry::hyperbolic::{ORIGIN, boost, covector, distance, form, inverse};
use escher_group::CosetTable;
use escher_signature::Geometry;
use glam::{DMat3, DVec3};

use crate::colour::Fill;
use crate::error::{Error, Result};
use crate::fold::{PointSize, Wall, fold_carrying, side_byte};
use crate::options::DEFAULT_FOLD_CAP;
use crate::renderer::check_fill;
use crate::screen::ACCURATE_DISTANCE;
use crate::upright::Line;
use crate::whole_face::Start;

const LONGEST_REPEAT: f64 = 14.0;
const PREFERRED_PERIODS: f64 = 12.0;
const EQUAL_LENGTHS: f64 = 1.0e-6;
const LARGEST_MISMATCH: f64 = 1.0e-3;
const ROUNDING: f64 = 64.0 * f64::EPSILON;
const OFFSET: f64 = 1.0e-3;
const STEPS_ALONG_SIDE: f64 = 4.0;
const HALF_TURN_SLACK: f64 = 1.0e-6;

/// The ring in which a [`Renderer`](crate::Renderer) draws a hyperbolic
/// domain: the line of the domain that runs around it, and how often the
/// picture repeats.
///
/// Get one from [`Renderer::ring`](crate::Renderer::ring), for example to show
/// the values that
/// [`HyperbolicModel::Ring`](crate::HyperbolicModel::Ring) chose for a `None`.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_render::{Colour, Fill, HyperbolicModel, RenderOptions, Renderer};
/// use escher_signature::Signature;
///
/// let domain = FundamentalDomain::build(&"*642".parse::<Signature>()?)?;
/// let model = HyperbolicModel::Ring { side: None, repeats: None };
/// let options = RenderOptions::builder(Fill::One(Colour::WHITE)).model(model).build()?;
/// let renderer = Renderer::new(&domain, options)?;
/// let ring = renderer.ring().ok_or("no ring")?;
/// assert_eq!((ring.side(), ring.repeats().get()), (2, 14));
/// assert!((ring.closing_length() - 1.317).abs() < 1.0e-3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    side: u32,
    repeats: NonZeroU8,
    length: f64,
    lengths_to_close: NonZeroU32,
    frame: DMat3,
    first_corner: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Obstacle {
    Length,
    Fill,
}

impl Ring {
    /// Returns the sides of a domain whose lines can run around the middle of
    /// a ring of the fill, as positions in the sides of the domain, counted
    /// from 0, in ascending order.
    ///
    /// Use it to offer the values of `side` in
    /// [`HyperbolicModel::Ring`](crate::HyperbolicModel::Ring) that
    /// [`Renderer::new`](crate::Renderer::new) accepts for the fill, if it
    /// accepts the fill in another model. The list is empty only for a domain that is not hyperbolic, which has no ring.
    ///
    /// # Examples
    ///
    /// ```
    /// use escher_domain::FundamentalDomain;
    /// use escher_render::{Colour, Fill, Ring};
    /// use escher_signature::Signature;
    ///
    /// let domain = FundamentalDomain::build(&"*642".parse::<Signature>()?)?;
    /// let sides = Ring::closing_sides(&domain, &Fill::One(Colour::WHITE))?;
    /// assert_eq!(sides, [0, 1, 2]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the error with which [`Renderer::new`](crate::Renderer::new)
    /// refuses the ring around any side of a hyperbolic domain, which is of
    /// kind [`ErrorKind::RingNotClosed`](crate::ErrorKind::RingNotClosed) or
    /// [`ErrorKind::RingTooLong`](crate::ErrorKind::RingTooLong). For every
    /// domain, returns an error of kind
    /// [`ErrorKind::InvalidOption`](crate::ErrorKind::InvalidOption) when the
    /// fill was built for another domain.
    pub fn closing_sides(domain: &FundamentalDomain, fill: &Fill) -> Result<Vec<u32>> {
        check_fill(domain, fill)?;
        if domain.geometry() != Geometry::Hyperbolic {
            return Ok(Vec::new());
        }
        let closings = closings(domain, fill.table(), 0..domain.sides().len())?;
        Ok(closings
            .iter()
            .map(|closing| u32::try_from(closing.side).unwrap_or(u32::MAX))
            .collect())
    }

    /// Returns the side of the domain whose line runs around the middle of the
    /// ring, as its position in the sides of the domain, counted from 0.
    #[must_use]
    pub fn side(self) -> u32 {
        self.side
    }

    /// Returns how often the picture repeats around the ring.
    #[must_use]
    pub fn repeats(self) -> NonZeroU8 {
        self.repeats
    }

    /// Returns the hyperbolic length of one repeat along the line in the
    /// middle of the ring.
    ///
    /// It is the length of the shortest translation along the line that
    /// carries the tiling with its colours and its pictures onto itself, which
    /// can be a multiple of the shortest one for the tiling alone.
    #[must_use]
    pub fn closing_length(self) -> f64 {
        f64::from(self.lengths_to_close.get()) * self.length
    }

    pub(crate) fn period(self) -> f64 {
        FRAC_2_PI * self.length
    }

    pub(crate) fn periods(self) -> NonZeroU32 {
        NonZeroU32::from(self.repeats).saturating_mul(self.lengths_to_close)
    }

    pub(crate) fn frame(self) -> DMat3 {
        self.frame
    }

    pub(crate) fn first_corner_angle(self) -> f64 {
        TAU * self.first_corner / (f64::from(self.repeats.get()) * self.closing_length())
    }

    pub(crate) fn within_one_repeat(self, point: DVec3, lengths: u32) -> DVec3 {
        let along = form(self.frame.x_axis, point) / -form(self.frame.z_axis, point);
        let own = (along.atanh() / self.length - HALF_TURN_SLACK).round();
        if !own.is_finite() {
            return point;
        }
        let to_close = f64::from(self.lengths_to_close.get());
        let whole = (own + f64::from(lengths)).rem_euclid(to_close);
        let nearest = if whole > to_close / 2.0 {
            whole - to_close
        } else {
            whole
        };
        if (own - nearest).abs() < 0.5 {
            return point;
        }
        self.frame * (boost((nearest - own) * self.length) * (inverse(self.frame) * point))
    }
}

fn closings(
    domain: &FundamentalDomain,
    table: Option<&CosetTable>,
    candidates: Range<usize>,
) -> Result<Vec<Closing>> {
    let walk = Walk::new(domain);
    let mut closings = Vec::new();
    let mut refusal: fn() -> Error = Error::ring_too_long;
    for index in candidates {
        match walk.closing(index, table) {
            Ok(closing) => closings.push(closing),
            Err(Obstacle::Fill) => refusal = Error::ring_not_closed,
            Err(Obstacle::Length) => {}
        }
    }
    if closings.is_empty() {
        Err(refusal())
    } else {
        Ok(closings)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct RingPath {
    ring: Ring,
    line: Line,
    powers: Vec<Vec<u32>>,
}

impl RingPath {
    pub(crate) fn new(
        domain: &FundamentalDomain,
        table: Option<&CosetTable>,
        side: Option<u32>,
        repeats: Option<NonZeroU8>,
    ) -> Result<Self> {
        let sides = domain.sides().len();
        let candidates = match side {
            None => 0..sides,
            Some(side) => {
                let index = usize::try_from(side)
                    .ok()
                    .filter(|&index| index < sides)
                    .ok_or_else(|| Error::side_outside(side, sides))?;
                index..index + 1
            }
        };
        let closings = closings(domain, table, candidates)?;
        let shortest = closings
            .iter()
            .map(Closing::length)
            .fold(f64::INFINITY, f64::min);
        let closing = closings
            .into_iter()
            .find(|closing| closing.length() <= shortest + EQUAL_LENGTHS)
            .ok_or_else(Error::ring_too_long)?;
        let index = closing.side;
        let normal = domain.sides()[index].normal();
        let nearest = on_line(ORIGIN, normal);
        let along = direction(normal, nearest);
        let frame = DMat3::from_cols(along, normal, nearest);
        Ok(Self {
            ring: Ring {
                side: u32::try_from(index).unwrap_or(u32::MAX),
                repeats: repeats.unwrap_or_else(|| preferred_repeats(closing.length())),
                length: closing.repeat.length,
                lengths_to_close: closing.lengths,
                frame,
                first_corner: form(along, line_frame(domain, index).z_axis).asinh(),
            },
            line: Line::of_ring(frame),
            powers: closing.powers,
        })
    }

    pub(crate) fn ring(&self) -> Ring {
        self.ring
    }

    pub(crate) fn moved(&self, lengths: u32, coset: usize) -> usize {
        self.powers
            .get(self.power(lengths))
            .map_or(coset, |cosets| {
                usize::try_from(cosets[coset]).unwrap_or(usize::MAX)
            })
    }

    pub(crate) fn start(&self, lengths: u32) -> Start {
        Start {
            coset: self.first_coset(lengths),
            line: Some(self.line),
        }
    }

    fn first_coset(&self, lengths: u32) -> u32 {
        let inverse = self.powers.len() - self.power(lengths);
        self.powers
            .get(inverse % self.powers.len().max(1))
            .map_or(0, |cosets| cosets[0])
    }

    fn power(&self, lengths: u32) -> usize {
        usize::try_from(lengths % self.ring.lengths_to_close).unwrap_or(usize::MAX)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped to the range of the integer"
)]
fn preferred_repeats(closing_length: f64) -> NonZeroU8 {
    let repeats = (PREFERRED_PERIODS / (FRAC_2_PI * closing_length)).round();
    NonZeroU8::new(repeats.clamp(1.0, 255.0) as u8).unwrap_or(NonZeroU8::MIN)
}

fn line_frame(domain: &FundamentalDomain, index: usize) -> DMat3 {
    let vertices = domain.vertices();
    let first = vertices[(index + vertices.len() - 1) % vertices.len()];
    let normal = domain.sides()[index].normal();
    DMat3::from_cols(direction(normal, first), normal, first)
}

#[derive(Debug, PartialEq)]
struct Repeat {
    sides: Vec<u8>,
    length: f64,
}

#[derive(Debug, PartialEq)]
struct Closing {
    side: usize,
    repeat: Repeat,
    lengths: NonZeroU32,
    powers: Vec<Vec<u32>>,
}

impl Closing {
    fn length(&self) -> f64 {
        f64::from(self.lengths.get()) * self.repeat.length
    }
}

struct Walk<'a> {
    domain: &'a FundamentalDomain,
    walls: Vec<Wall>,
    farthest: f64,
    rounding: f64,
}

impl<'a> Walk<'a> {
    fn new(domain: &'a FundamentalDomain) -> Self {
        Self {
            domain,
            walls: Wall::all(domain),
            farthest: domain
                .vertices()
                .iter()
                .map(|&vertex| distance(ORIGIN, vertex))
                .fold(0.0, f64::max),
            rounding: ROUNDING,
        }
    }

    fn closing(
        &self,
        index: usize,
        table: Option<&CosetTable>,
    ) -> core::result::Result<Closing, Obstacle> {
        let start = distance(ORIGIN, line_frame(self.domain, index).z_axis);
        let fits = |length: f64| length / 2.0 + start <= ACCURATE_DISTANCE;
        let repeat = self
            .repeat(index)
            .filter(|repeat| fits(repeat.length))
            .ok_or(Obstacle::Length)?;
        let mut closing = Closing {
            side: index,
            repeat,
            lengths: NonZeroU32::MIN,
            powers: Vec::new(),
        };
        let Some(table) = table else {
            return Ok(closing);
        };
        let mut cosets = moved_cosets(table, &[]);
        loop {
            closing.powers.push(cosets);
            let word = closing.repeat.sides.repeat(closing.powers.len());
            cosets = moved_cosets(table, &word);
            if cosets == closing.powers[0] {
                return Ok(closing);
            }
            closing.lengths = closing.lengths.saturating_add(1);
            if !fits(closing.length()) {
                return Err(Obstacle::Fill);
            }
        }
    }

    fn repeat(&self, index: usize) -> Option<Repeat> {
        let frame = line_frame(self.domain, index);
        let vertex = self.domain.vertices()[index];
        let side_length = form(frame.x_axis, vertex).asinh();
        let start = frame * boost(side_length / 2.0);
        let step = side_length.abs() / STEPS_ALONG_SIDE;
        let offset = OFFSET * side_length.abs().min(1.0);
        let (mut normal, mut point) = (start.y_axis, start.z_axis);
        let mut handedness = 1.0;
        let mut sides = Vec::new();
        let mut walked = 0.0;
        while walked <= LONGEST_REPEAT + side_length.abs() {
            let ahead = direction(normal, point) * handedness;
            point = point * step.cosh() + ahead * step.sinh();
            walked += step;
            let (fold, [folded_normal, folded_point]) = fold_carrying(
                &self.walls,
                PointSize::LastCoordinate,
                point * offset.cosh() - normal * offset.sinh(),
                [normal, point],
                DEFAULT_FOLD_CAP,
                |side| sides.push(side_byte(side)),
            );
            if !fold.converged() {
                return None;
            }
            if !fold.reversals().is_multiple_of(2) {
                handedness = -handedness;
            }
            normal = folded_normal;
            point = on_line(folded_point, normal);
            let ahead = direction(normal, point) * handedness;
            let returned = !sides.is_empty() && handedness > 0.0 && form(start.x_axis, ahead) > 0.0;
            if !returned {
                continue;
            }
            let length = walked - form(start.x_axis, point).asinh();
            let tolerance = self.tolerance(length);
            if mismatch(start, normal) <= tolerance {
                return (length <= LONGEST_REPEAT)
                    .then(|| self.translation_length(&sides))
                    .filter(|exact| (exact - length).abs() <= tolerance)
                    .map(|length| Repeat { sides, length });
            }
        }
        None
    }

    fn tolerance(&self, length: f64) -> f64 {
        (self.rounding * (length + 2.0 * self.farthest).exp()).min(LARGEST_MISMATCH)
    }

    fn translation_length(&self, sides: &[u8]) -> f64 {
        let translation = sides.iter().fold(DMat3::IDENTITY, |product, &side| {
            self.domain.sides()[usize::from(side)].pairing() * product
        });
        let trace = translation.x_axis.x + translation.y_axis.y + translation.z_axis.z;
        ((trace - 1.0) / 2.0).acosh()
    }
}

fn on_line(point: DVec3, normal: DVec3) -> DVec3 {
    let projected = point - normal * form(point, normal);
    projected / (-form(projected, projected)).sqrt()
}

fn direction(normal: DVec3, point: DVec3) -> DVec3 {
    covector(normal.cross(point))
}

fn mismatch(start: DMat3, normal: DVec3) -> f64 {
    let local = [start.x_axis, start.y_axis, start.z_axis].map(|axis| form(axis, normal));
    (DVec3::from_array(local) - DVec3::Y).abs().max_element()
}

#[expect(
    clippy::expect_used,
    reason = "the renderer checks that the table fits the domain, so every side of the domain is a generator of the table"
)]
fn moved_cosets(table: &CosetTable, sides: &[u8]) -> Vec<u32> {
    (0..table.index())
        .map(|coset| table.image_by_sides(u32::try_from(coset).ok()?, sides))
        .collect::<Option<_>>()
        .expect("internal error: every side sequence of the domain moves each coset to a coset")
}

#[cfg(test)]
impl RingPath {
    pub(crate) fn with_cut_moved(mut self, by: f64) -> Self {
        self.ring.frame *= boost(by);
        self.ring.first_corner -= by;
        self
    }
}

#[cfg(test)]
mod tests {
    use core::f64::consts::TAU;
    use core::num::NonZeroU8;

    use escher_domain::{FundamentalDomain, Orientation};
    use escher_reference::{
        Matrix, Reference, Vector, add, apply, difference, div, int, largest_magnitude, matrix,
        product, sub, vector,
    };
    use glam::{DMat3, DVec2};

    use super::{LARGEST_MISMATCH, ROUNDING, Ring, RingPath, Walk, line_frame, mismatch};
    use crate::colour::{Colour, CosetFill, Fill, Paint};
    use crate::golden_images::{
        ALLOWED_PIXELS, DUAL, GOLDEN_COSET_FILL, POLYGON_DOMAINS, REGULAR, arrangements_with,
        domain_with_settings, face_picture, golden_colouring, gradient_pixels, image_of,
        image_paints, least_arrangements, reference_walls, rotation_text, several_firsts, text,
        whole_face, whole_face_fill, wythoff, wythoff_fill,
    };
    use crate::options::{HyperbolicModel, RenderOptions};
    use crate::renderer::Renderer;
    use crate::whole_face::WholeFaceFill;

    const ORDERS: [u32; 11] = [2, 3, 4, 5, 6, 7, 8, 12, 20, 99, 100];

    fn domains() -> Vec<(String, FundamentalDomain)> {
        let mut found = Vec::new();
        for first in ORDERS {
            for second in ORDERS.into_iter().filter(|&order| order <= first) {
                for third in ORDERS.into_iter().filter(|&order| order <= second) {
                    let orders = [first, second, third];
                    let sum: f64 = orders.iter().map(|&order| f64::from(order).recip()).sum();
                    if sum > 1.0 - 1.0e-9 {
                        continue;
                    }
                    let starred = text(orders);
                    for name in [starred.as_str(), rotation_text(&starred)] {
                        found.push((name.to_owned(), domain_with_settings(name, &[])));
                    }
                }
            }
        }
        found.extend(
            POLYGON_DOMAINS
                .iter()
                .map(|shape| (shape.name(), shape.domain())),
        );
        found
    }

    fn identity() -> Matrix {
        matrix(DMat3::IDENTITY.to_cols_array())
    }

    #[test]
    fn repeat_of_each_side_is_a_translation_along_its_line_in_the_reference() {
        const NORMAL_BOUND: f64 = 1.0e-5;
        const LENGTH_BOUND: f64 = 1.0e-7;
        let mut reference = Reference::new();
        let (mut found, mut none) = (0, 0);
        let mut worst = [0.0_f64; 2];
        for (name, domain) in domains() {
            let walls = reference_walls(&domain);
            let walk = Walk::new(&domain);
            for (index, side) in domain.sides().iter().enumerate() {
                let Some(repeat) = walk.repeat(index) else {
                    none += 1;
                    continue;
                };
                found += 1;
                let word = repeat.sides.iter().fold(identity(), |word, &side| {
                    product(&walls[usize::from(side)].pairing, &word)
                });
                let reversing = repeat.sides.iter().filter(|&&side| {
                    domain.sides()[usize::from(side)].orientation() == Orientation::Reversing
                });
                assert!(reversing.count().is_multiple_of(2), "{name} side {index}");
                let normal: Vector = vector(side.normal().to_array());
                let gap = largest_magnitude(&difference(&apply(&word, &normal), &normal));
                let relative = div(&gap, &largest_magnitude(&normal));
                let trace = add(&add(&word[0][0], &word[1][1]), &word[2][2]);
                let length = reference.acosh(&div(&sub(&trace, &int(1)), &int(2)));
                let errors = [
                    reference.approximate(&relative),
                    (reference.approximate(&length) - repeat.length).abs(),
                ];
                for (worst, error) in worst.iter_mut().zip(errors) {
                    *worst = worst.max(error);
                }
                assert!(
                    errors[0] <= NORMAL_BOUND && errors[1] <= LENGTH_BOUND,
                    "{name} side {index}: {errors:?}"
                );
            }
        }
        println!(
            "{found} sides repeat within the longest length and {none} do not, largest relative error of the normal {:e}, bound {NORMAL_BOUND:e}, largest error of the length {:e}, bound {LENGTH_BOUND:e}",
            worst[0], worst[1]
        );
        assert!(found > 500);
    }

    #[test]
    fn repeat_is_the_same_with_an_eighth_of_the_rounding_allowance() {
        for (name, domain) in domains() {
            let walk = Walk::new(&domain);
            let strict = Walk {
                rounding: ROUNDING / 8.0,
                ..Walk::new(&domain)
            };
            for index in 0..domain.sides().len() {
                assert_eq!(walk.repeat(index), strict.repeat(index), "{name} {index}");
            }
        }
    }

    #[test]
    fn lines_of_two_sides_differ_by_far_more_than_the_largest_accepted_mismatch() {
        const SAME_LINE: f64 = 1.0e-9;
        let mut least = (f64::INFINITY, String::new());
        let mut shared = 0;
        for (name, domain) in domains() {
            for index in 0..domain.sides().len() {
                let frame = line_frame(&domain, index);
                for (other, side) in domain.sides().iter().enumerate() {
                    let gap = mismatch(frame, side.normal());
                    if other == index {
                        continue;
                    }
                    if gap < SAME_LINE {
                        shared += 1;
                    } else if gap < least.0 {
                        least = (gap, format!("{name}, sides {index} and {other}"));
                    }
                }
            }
        }
        println!(
            "{shared} pairs of sides on one line, least other mismatch {least:?}, largest accepted {LARGEST_MISMATCH:e}"
        );
        assert!(least.0 >= 8.0 * LARGEST_MISMATCH, "{least:?}");
    }

    fn solid(index: usize) -> Paint {
        let [red, green, blue] = GOLDEN_COSET_FILL[index % GOLDEN_COSET_FILL.len()];
        Paint::Solid(Colour::from_srgb8(red, green, blue))
    }

    fn colouring_fill(domain: &FundamentalDomain, id: &str, pictures: bool) -> Fill {
        let colouring = golden_colouring(domain, id);
        let paints = if pictures {
            image_paints(domain, &colouring, 96, &[])
        } else {
            (0..colouring.table().index()).map(solid).collect()
        };
        match CosetFill::new(domain, colouring, paints) {
            Ok(fill) => Fill::Cosets(fill),
            Err(error) => panic!("{error}"),
        }
    }

    fn arrangement_fill(domain: &FundamentalDomain, marks: [bool; 3], pictures: u32) -> Fill {
        let face = whole_face(domain, marks);
        let found = if marks == REGULAR || marks == DUAL {
            arrangements_with(&face, pictures)
        } else {
            least_arrangements(&face)
        };
        let arrangement = found[0].clone();
        let count = u32::try_from(several_firsts(&face, &arrangement).len()).unwrap_or(u32::MAX);
        let paints = (0..count)
            .map(|picture| Paint::Image(face_picture(&face, &arrangement, picture, 96).1))
            .collect();
        Fill::WholeFace(whole_face_fill(face, arrangement, paints))
    }

    fn upright_fill(domain: &FundamentalDomain, marks: [bool; 3]) -> Fill {
        let face = whole_face(domain, marks);
        let picture = image_of(96, 96, &gradient_pixels(1, 96));
        let paints = vec![Paint::Image(picture); face.face_types().len()];
        match WholeFaceFill::upright(face, paints) {
            Ok(fill) => Fill::WholeFace(fill),
            Err(error) => panic!("{error}"),
        }
    }

    fn several_upright_fill(domain: &FundamentalDomain, marks: [bool; 3], pictures: u32) -> Fill {
        let face = whole_face(domain, marks);
        let arrangement = arrangements_with(&face, pictures)[0].clone();
        let picture = |seed| Paint::Image(image_of(96, 96, &gradient_pixels(seed, 96)));
        let paints = (0..).take(several_firsts(&face, &arrangement).len());
        let paints = paints.map(picture).collect();
        match WholeFaceFill::upright_in(face, arrangement, paints) {
            Ok(fill) => Fill::WholeFace(fill),
            Err(error) => panic!("{error}"),
        }
    }

    fn scenes() -> Vec<(String, FundamentalDomain, Fill)> {
        let mut scenes = Vec::new();
        for (signature, id, pictures) in [
            ("*732", "8a", false),
            ("*732", "2a", true),
            ("*642", "4a", true),
            ("*642", "6b", false),
            ("*433", "6c", false),
            ("*3333", "5c", false),
            ("*(50)43", "4a", false),
            ("*(100)32", "4a", false),
            ("*22222", "4a", true),
            ("*(20)(20)(20)", "2a", false),
            ("732", "7a", true),
            ("642", "5a", true),
            ("3333", "4b", false),
        ] {
            let domain = domain_with_settings(signature, &[]);
            let fill = colouring_fill(&domain, id, pictures);
            scenes.push((format!("{signature} {id}"), domain, fill));
        }
        for (signature, marks, pictures) in [
            ("*732", REGULAR, 1),
            ("*732", DUAL, 3),
            ("*642", REGULAR, 2),
            ("*642", [true, true, true], 1),
        ] {
            let domain = domain_with_settings(signature, &[]);
            let fill = arrangement_fill(&domain, marks, pictures);
            scenes.push((format!("{signature} {marks:?} {pictures}"), domain, fill));
        }
        for (signature, marks) in [
            ("*732", REGULAR),
            ("*732", DUAL),
            ("*732", [true, false, true]),
            ("*832", REGULAR),
            ("*642", [true, true, true]),
            ("*433", [true, true, false]),
            ("*444", [true, true, true]),
        ] {
            let domain = domain_with_settings(signature, &[]);
            let fill = upright_fill(&domain, marks);
            scenes.push((format!("{signature} {marks:?} upright"), domain, fill));
        }
        for (signature, marks, pictures) in [
            ("*732", DUAL, 3),
            ("*642", REGULAR, 2),
            ("*642", REGULAR, 3),
            ("*542", REGULAR, 2),
        ] {
            let domain = domain_with_settings(signature, &[]);
            let fill = several_upright_fill(&domain, marks, pictures);
            let name = format!("{signature} {marks:?} {pictures} upright");
            scenes.push((name, domain, fill));
        }
        let domain = domain_with_settings("*732", &[]);
        let construction = wythoff(&domain, [true, true, true]);
        let fill = Fill::Wythoff(wythoff_fill(construction, &GOLDEN_COSET_FILL[..3]));
        scenes.push(("*732 Wythoff".to_owned(), domain, fill));
        scenes
    }

    fn ring_renderer(
        domain: &FundamentalDomain,
        fill: Fill,
        side: Option<u32>,
        repeats: Option<u8>,
    ) -> Option<Renderer> {
        let options = RenderOptions::builder(fill)
            .size(240, 240)
            .samples(1)
            .model(HyperbolicModel::Ring {
                side,
                repeats: repeats.and_then(NonZeroU8::new),
            })
            .build();
        match options {
            Ok(options) => Renderer::new(domain, options).ok(),
            Err(error) => panic!("{error}"),
        }
    }

    #[test]
    fn image_does_not_depend_on_the_place_of_the_cut() {
        for (name, domain, fill) in scenes() {
            for repeats in [None, Some(1)] {
                let Some((original, ring)) = ring_renderer(&domain, fill.clone(), None, repeats)
                    .and_then(|original| Some((original.clone(), original.ring()?)))
                else {
                    panic!("{name} has no ring");
                };
                let (expected, stats) = original.render();
                assert_eq!(stats.unconverged(), 0, "{name}");
                for fraction in [-0.37, 0.21, 0.5] {
                    let by = fraction * ring.period() * core::f64::consts::FRAC_PI_2;
                    let moved = original
                        .clone()
                        .with_ring_path(|path: RingPath| path.with_cut_moved(by));
                    let (found, _) = moved.render();
                    let differing = expected
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .zip(found.as_chunks::<3>().0)
                        .filter(|(first, second)| first != second)
                        .count();
                    println!(
                        "{name}, {} repeats of length {:.2}, cut moved by {by:.2}: {differing} differing pixels, allowed {ALLOWED_PIXELS}",
                        ring.repeats(),
                        ring.closing_length()
                    );
                    assert!(differing <= ALLOWED_PIXELS, "{name}: {differing}");
                }
            }
        }
    }

    fn largest_step_of_a_picture(name: &str, original: &Renderer, ring: Ring) -> (u32, f64) {
        const BESIDE: f64 = 1.0e-9;
        let by = 0.13 * ring.closing_length();
        let shifted = original
            .clone()
            .with_ring_path(|path: RingPath| path.with_cut_moved(by));
        let screen = shifted.home_screen();
        let periods = ring.periods().get();
        let hole = (-2.0 * TAU / (f64::from(periods) * ring.period())).exp();
        let (mut compared, mut worst) = (0, 0.0_f64);
        for cut in 0..periods {
            let turns = (f64::from(cut) + 0.5) / f64::from(periods);
            for step in 1..40 {
                let radius = hole + (1.0 - hole) * f64::from(step) / 40.0;
                let [before, after] = [-BESIDE, BESIDE].map(|beside| {
                    let direction = DVec2::from_angle(TAU * turns + beside);
                    shifted.locate(screen.ring_position(direction * radius), 3, 2)
                });
                let (Some(before), Some(after)) = (before, after) else {
                    panic!("{name}: no tile beside the cut {cut} at {radius}");
                };
                assert_eq!(before.colour(), after.colour(), "{name} {cut} {radius}");
                assert_eq!(before.tile(), after.tile(), "{name} {cut} {radius}");
                match (before.picture(), after.picture()) {
                    (Some(first), Some(second)) => {
                        worst = worst.max((first - second).length());
                        compared += 1;
                    }
                    (None, None) => {}
                    one => panic!("{name} {cut} {radius}: one side has no picture: {one:?}"),
                }
            }
        }
        (compared, worst)
    }

    #[test]
    fn tiles_and_pictures_agree_on_both_sides_of_every_cut_for_every_side() {
        let mut others = 0;
        for (name, domain, fill) in scenes() {
            let has_pictures = !matches!(fill, Fill::Wythoff(_));
            let automatic = ring_renderer(&domain, fill.clone(), None, None)
                .and_then(|renderer| renderer.ring())
                .map(Ring::side);
            assert!(automatic.is_some(), "{name} has no ring");
            for side in (0..).take(domain.sides().len()) {
                let Some(original) = ring_renderer(&domain, fill.clone(), Some(side), None) else {
                    assert_ne!(Some(side), automatic, "{name}");
                    continue;
                };
                let Some(ring) = original.ring() else {
                    panic!("{name} has no ring");
                };
                assert_eq!(ring.side(), side, "{name}");
                let (compared, worst) = largest_step_of_a_picture(&name, &original, ring);
                println!("{name}, side {side}: {compared} pictures, largest difference {worst:e}");
                assert!(worst <= 1.0e-4, "{name}: {worst:e}");
                assert_eq!(compared > 0, has_pictures, "{name}: {compared}");
                others += u32::from(Some(side) != automatic);
            }
        }
        println!("{others} rings around a side that is not the automatic one");
        assert!(others > 20, "{others}");
    }
}
