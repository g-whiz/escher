//! High-precision reference arithmetic for the accuracy tests of the Escher
//! crates, the signature strategies of their property tests, and helpers for
//! files and names that each system makes in its own way.
//!
//! This is a test support crate. The crates of the workspace use it only as a
//! development dependency, to compute the exact value that a test compares a
//! floating-point result with, and to record and assert the largest error over
//! the inputs of a test. It depends on no Escher crate, so a reference value
//! shares no code with the code that it checks. Each operation works on
//! [`BigFloat`] values with 256 bits of mantissa and rounds to the nearest
//! value, with ties to even.
//!
//! The strategies [`order`] and [`structured_text`] draw the texts of
//! signatures for the property tests of several crates, so a change to a
//! bound reaches each of those tests.
//!
//! The function [`link_file`] makes a symbolic link, and [`not_unicode`] makes
//! a name that is not valid Unicode, each with the interface of the system that
//! runs the test.
//!
//! This example checks the double nearest to the square root of 2 against the
//! reference value:
//!
//! ```
//! use escher_reference::{Reference, Worst, error, int, sqrt};
//!
//! let mut reference = Reference::new();
//! let mut worst = Worst::new("square root of 2", 1);
//! let exact = sqrt(&int(2));
//! worst.record(&error(2.0_f64.sqrt(), &exact), &int(1), || "2".to_owned());
//! worst.assert_at_most(&mut reference, 1e-15);
//! ```
//!
//! # Features
//!
//! The crate has no Cargo features.
//!
//! # Platform support
//!
//! The crate runs on every Unix system and on Windows, where `astro-float-num`
//! and `proptest` support them. It does not compile for other systems, which
//! have no common interface for symbolic links.

use std::ffi::OsString;
use std::path::Path;

use astro_float_num::{BigFloat, Consts, Radix, RoundingMode};
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop_oneof};

const PRECISION: usize = 256;
const ROUNDING: RoundingMode = RoundingMode::ToEven;

/// A vector of three reference values.
pub type Vector = [BigFloat; 3];

/// A 3 by 3 matrix of reference values, indexed by row and then by column.
pub type Matrix = [[BigFloat; 3]; 3];

/// Returns the reference value of a double, which holds it exactly.
#[must_use]
pub fn num(value: f64) -> BigFloat {
    BigFloat::from_f64(value, PRECISION)
}

/// Returns the reference value of a whole number.
#[must_use]
pub fn int(value: u32) -> BigFloat {
    num(f64::from(value))
}

/// Returns the sum of two values, rounded to the reference precision.
#[must_use]
pub fn add(left: &BigFloat, right: &BigFloat) -> BigFloat {
    left.add(right, PRECISION, ROUNDING)
}

/// Returns the difference of two values, rounded to the reference precision.
#[must_use]
pub fn sub(left: &BigFloat, right: &BigFloat) -> BigFloat {
    left.sub(right, PRECISION, ROUNDING)
}

/// Returns the product of two values, rounded to the reference precision.
#[must_use]
pub fn mul(left: &BigFloat, right: &BigFloat) -> BigFloat {
    left.mul(right, PRECISION, ROUNDING)
}

/// Returns the quotient of two values, rounded to the reference precision.
#[must_use]
pub fn div(left: &BigFloat, right: &BigFloat) -> BigFloat {
    left.div(right, PRECISION, ROUNDING)
}

/// Returns the square root of a value, rounded to the reference precision.
#[must_use]
pub fn sqrt(value: &BigFloat) -> BigFloat {
    value.sqrt(PRECISION, ROUNDING)
}

/// Returns the larger of two values, or the left one when they are equal.
#[must_use]
pub fn max(left: &BigFloat, right: &BigFloat) -> BigFloat {
    if left >= right {
        left.clone()
    } else {
        right.clone()
    }
}

/// Returns the absolute difference between a double and a reference value.
#[must_use]
pub fn error(value: f64, reference: &BigFloat) -> BigFloat {
    sub(&num(value), reference).abs()
}

/// Returns the reference vector of three doubles.
#[must_use]
pub fn vector(values: [f64; 3]) -> Vector {
    values.map(num)
}

/// Returns the reference matrix of nine doubles given column by column.
#[must_use]
pub fn matrix(columns: [f64; 9]) -> Matrix {
    let entry = |row: usize, column: usize| num(columns[3 * column + row]);
    [0, 1, 2].map(|row| [0, 1, 2].map(|column| entry(row, column)))
}

/// Returns the dot product of two vectors, `x0 y0 + x1 y1 + x2 y2`.
#[must_use]
pub fn dot(x: &Vector, y: &Vector) -> BigFloat {
    add(
        &add(&mul(&x[0], &y[0]), &mul(&x[1], &y[1])),
        &mul(&x[2], &y[2]),
    )
}

/// Returns the Lorentzian form of two vectors, `x0 y0 + x1 y1 - x2 y2`.
///
/// The hyperboloid model of the hyperbolic plane measures lengths and angles
/// with this form instead of the dot product.
#[must_use]
pub fn form(x: &Vector, y: &Vector) -> BigFloat {
    sub(
        &add(&mul(&x[0], &y[0]), &mul(&x[1], &y[1])),
        &mul(&x[2], &y[2]),
    )
}

/// Returns the cross product of two vectors, which is perpendicular to both
/// under the dot product.
///
/// Its coordinates are `x1 y2 - x2 y1`, `x2 y0 - x0 y2`, and `x0 y1 - x1 y0`.
#[must_use]
pub fn cross(x: &Vector, y: &Vector) -> Vector {
    [
        sub(&mul(&x[1], &y[2]), &mul(&x[2], &y[1])),
        sub(&mul(&x[2], &y[0]), &mul(&x[0], &y[2])),
        sub(&mul(&x[0], &y[1]), &mul(&x[1], &y[0])),
    ]
}

/// Returns a vector multiplied by a value.
#[must_use]
pub fn scale(factor: &BigFloat, x: &Vector) -> Vector {
    [mul(factor, &x[0]), mul(factor, &x[1]), mul(factor, &x[2])]
}

/// Returns the difference of two vectors.
#[must_use]
pub fn difference(x: &Vector, y: &Vector) -> Vector {
    [sub(&x[0], &y[0]), sub(&x[1], &y[1]), sub(&x[2], &y[2])]
}

/// Returns the largest absolute value of the coordinates of a vector.
#[must_use]
pub fn largest_magnitude(x: &Vector) -> BigFloat {
    max(&max(&x[0].abs(), &x[1].abs()), &x[2].abs())
}

/// Returns the point of the hyperboloid on the ray of a vector, the vector
/// divided by the square root of `-form(x, x)`.
///
/// The hyperboloid is the set of vectors with `form(x, x) = -1` and a positive
/// last coordinate, which models the hyperbolic plane. The vector must have a
/// negative [`form`] with itself and a positive last coordinate.
#[must_use]
pub fn normalize(x: &Vector) -> Vector {
    scale(&div(&int(1), &sqrt(&form(x, x).neg())), x)
}

/// Returns the vector divided by its Euclidean length, the square root of
/// [`dot`]`(x, x)`.
///
/// The result lies on the unit sphere. The vector must not be the zero
/// vector.
#[must_use]
pub fn unit(x: &Vector) -> Vector {
    scale(&div(&int(1), &sqrt(&dot(x, x))), x)
}

/// Returns a column of a matrix as a vector.
///
/// # Panics
///
/// Panics if `index` is greater than 2.
#[must_use]
pub fn column(matrix: &Matrix, index: usize) -> Vector {
    [0, 1, 2].map(|row| matrix[row][index].clone())
}

/// Returns the matrix of the rotation about the third axis by the angle with
/// the given cosine and sine.
///
/// Its rows are `(cos, -sin, 0)`, `(sin, cos, 0)`, and `(0, 0, 1)`, so a
/// positive sine turns the first axis towards the second.
#[must_use]
pub fn rotation_matrix(cos: &BigFloat, sin: &BigFloat) -> Matrix {
    [
        [cos.clone(), sin.neg(), int(0)],
        [sin.clone(), cos.clone(), int(0)],
        [int(0), int(0), int(1)],
    ]
}

/// Returns the product of two matrices.
#[must_use]
pub fn product(left: &Matrix, right: &Matrix) -> Matrix {
    [0, 1, 2].map(|row| {
        [0, 1, 2].map(|column| {
            let first = mul(&left[row][0], &right[0][column]);
            let second = mul(&left[row][1], &right[1][column]);
            let third = mul(&left[row][2], &right[2][column]);
            add(&add(&first, &second), &third)
        })
    })
}

/// Returns a matrix applied to a vector.
#[must_use]
pub fn apply(matrix: &Matrix, x: &Vector) -> Vector {
    [0, 1, 2].map(|row| {
        let first = mul(&matrix[row][0], &x[0]);
        let second = mul(&matrix[row][1], &x[1]);
        let third = mul(&matrix[row][2], &x[2]);
        add(&add(&first, &second), &third)
    })
}

/// A complex number of two reference values, the real part first.
pub type Complex = [BigFloat; 2];

/// Returns the sum of two complex numbers.
#[must_use]
pub fn complex_add(left: &Complex, right: &Complex) -> Complex {
    [add(&left[0], &right[0]), add(&left[1], &right[1])]
}

/// Returns the difference of two complex numbers.
#[must_use]
pub fn complex_sub(left: &Complex, right: &Complex) -> Complex {
    [sub(&left[0], &right[0]), sub(&left[1], &right[1])]
}

/// Returns the product of two complex numbers.
#[must_use]
pub fn complex_mul(left: &Complex, right: &Complex) -> Complex {
    [
        sub(&mul(&left[0], &right[0]), &mul(&left[1], &right[1])),
        add(&mul(&left[0], &right[1]), &mul(&left[1], &right[0])),
    ]
}

/// Returns the quotient of two complex numbers, the left one times the
/// conjugate of the right one, divided by the squared modulus of the right one.
#[must_use]
pub fn complex_div(left: &Complex, right: &Complex) -> Complex {
    let norm = squared_modulus(right);
    [
        div(
            &add(&mul(&left[0], &right[0]), &mul(&left[1], &right[1])),
            &norm,
        ),
        div(
            &sub(&mul(&left[1], &right[0]), &mul(&left[0], &right[1])),
            &norm,
        ),
    ]
}

/// Returns a complex number multiplied by a real value.
#[must_use]
pub fn complex_scale(factor: &BigFloat, value: &Complex) -> Complex {
    [mul(factor, &value[0]), mul(factor, &value[1])]
}

/// Returns the conjugate of a complex number, with the opposite imaginary part.
#[must_use]
pub fn conjugate(value: &Complex) -> Complex {
    [value[0].clone(), value[1].neg()]
}

/// Returns the modulus of a complex number, the square root of
/// [`squared_modulus`].
#[must_use]
pub fn modulus(value: &Complex) -> BigFloat {
    sqrt(&squared_modulus(value))
}

/// Returns the squared modulus of a complex number, the sum of the squares of
/// its two parts.
#[must_use]
pub fn squared_modulus(value: &Complex) -> BigFloat {
    add(&mul(&value[0], &value[0]), &mul(&value[1], &value[1]))
}

/// Returns the complex number 1.
#[must_use]
pub fn complex_one() -> Complex {
    [int(1), int(0)]
}

fn complex_i() -> Complex {
    [int(0), int(1)]
}

/// Returns the point `(2x, 2y, 1 + |z|^2) / (1 - |z|^2)` of the hyperboloid
/// that represents the point `z = x + i y` of the Poincare disk.
///
/// The point must lie inside the unit circle. The result has the [`form`]
/// `-1` with itself.
#[must_use]
pub fn disk_to_hyperboloid(z: &Complex) -> Vector {
    let squared = squared_modulus(z);
    let denominator = sub(&int(1), &squared);
    [
        div(&mul(&int(2), &z[0]), &denominator),
        div(&mul(&int(2), &z[1]), &denominator),
        div(&add(&int(1), &squared), &denominator),
    ]
}

/// Returns the point `(i w + 1) / (w + i)` of the Poincare disk that
/// represents the point `w` of the upper half-plane.
///
/// The map sends `i` to the centre of the disk. It is the inverse of
/// [`disk_to_half_plane`].
#[must_use]
pub fn half_plane_to_disk(w: &Complex) -> Complex {
    complex_div(
        &complex_add(&complex_mul(&complex_i(), w), &complex_one()),
        &complex_add(w, &complex_i()),
    )
}

/// Returns the point `(z + i) / (i z + 1)` of the upper half-plane that
/// represents the point `z` of the Poincare disk.
///
/// It is the inverse of [`half_plane_to_disk`].
#[must_use]
pub fn disk_to_half_plane(z: &Complex) -> Complex {
    complex_div(
        &complex_add(z, &complex_i()),
        &complex_add(&complex_mul(&complex_i(), z), &complex_one()),
    )
}

/// Returns the point `s / (1 + sqrt(1 - |s|^2))` of the Poincare disk that
/// represents the point `s` of the Klein disk.
///
/// The point must lie inside the unit circle. The map is the inverse of
/// [`disk_to_klein`].
#[must_use]
pub fn klein_to_disk(s: &Complex) -> Complex {
    let root = sqrt(&sub(&int(1), &squared_modulus(s)));
    complex_scale(&div(&int(1), &add(&int(1), &root)), s)
}

/// Returns the point `2 z / (1 + |z|^2)` of the Klein disk that represents
/// the point `z` of the Poincare disk.
///
/// It is the inverse of [`klein_to_disk`].
#[must_use]
pub fn disk_to_klein(z: &Complex) -> Complex {
    complex_scale(&div(&int(2), &add(&int(1), &squared_modulus(z))), z)
}

/// Computes the transcendental functions and constants at the reference
/// precision.
///
/// Create one for each test, because it caches the constants that the
/// functions need, such as pi.
#[derive(Debug)]
pub struct Reference {
    consts: Consts,
}

impl Reference {
    /// Creates a reference with an empty cache of constants.
    ///
    /// # Panics
    ///
    /// Panics when the cache cannot be allocated.
    #[expect(
        clippy::new_without_default,
        reason = "creating the cache can panic, which a default value should not do"
    )]
    #[expect(
        clippy::expect_used,
        reason = "a test cannot go on without the cache of constants"
    )]
    #[must_use]
    pub fn new() -> Self {
        Self {
            consts: Consts::new().expect("the constant cache of the reference allocates"),
        }
    }

    /// Returns pi.
    pub fn pi(&mut self) -> BigFloat {
        self.consts.pi(PRECISION, ROUNDING)
    }

    /// Returns the cosine of an angle in radians.
    pub fn cos(&mut self, value: &BigFloat) -> BigFloat {
        value.cos(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the sine of an angle in radians.
    pub fn sin(&mut self, value: &BigFloat) -> BigFloat {
        value.sin(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the hyperbolic cosine of a value.
    pub fn cosh(&mut self, value: &BigFloat) -> BigFloat {
        value.cosh(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the hyperbolic sine of a value.
    pub fn sinh(&mut self, value: &BigFloat) -> BigFloat {
        value.sinh(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the inverse hyperbolic sine of a value.
    pub fn asinh(&mut self, value: &BigFloat) -> BigFloat {
        value.asinh(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the inverse hyperbolic cosine of a value of at least 1.
    pub fn acosh(&mut self, value: &BigFloat) -> BigFloat {
        value.acosh(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the arc cosine, in radians, of a value from -1 to 1.
    pub fn acos(&mut self, value: &BigFloat) -> BigFloat {
        value.acos(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the arc sine, in radians, of a value from -1 to 1.
    pub fn asin(&mut self, value: &BigFloat) -> BigFloat {
        value.asin(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the arc tangent of a value, in radians.
    pub fn atan(&mut self, value: &BigFloat) -> BigFloat {
        value.atan(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the natural logarithm of a positive value.
    pub fn ln(&mut self, value: &BigFloat) -> BigFloat {
        value.ln(PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns a base raised to a power.
    pub fn pow(&mut self, base: &BigFloat, exponent: &BigFloat) -> BigFloat {
        base.pow(exponent, PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the hyperbolic distance between two points of the hyperboloid,
    /// the inverse hyperbolic cosine of `-form(x, y)`.
    ///
    /// Use it for points that lie on the hyperboloid, such as the results of
    /// [`normalize`]. A value of `-form(x, y)` below 1, which rounding can
    /// produce for two equal points, counts as 1, so the distance is then 0.
    pub fn distance(&mut self, x: &Vector, y: &Vector) -> BigFloat {
        let c = form(x, y).neg();
        self.acosh(&max(&int(1), &c))
    }

    /// Returns the value of a decimal number written as text, such as `"0.25"`.
    ///
    /// Use it for a constant that a double cannot hold exactly.
    pub fn parse(&mut self, text: &str) -> BigFloat {
        BigFloat::parse(text, Radix::Dec, PRECISION, ROUNDING, &mut self.consts)
    }

    /// Returns the double nearest to a value, or NaN when the value has no
    /// decimal form.
    ///
    /// # Panics
    ///
    /// Panics when the value cannot be formatted as decimal text.
    #[expect(
        clippy::expect_used,
        reason = "a value that cannot be formatted leaves the test nothing to report"
    )]
    pub fn approximate(&mut self, value: &BigFloat) -> f64 {
        let text = value
            .format(Radix::Dec, ROUNDING, &mut self.consts)
            .expect("the reference formats a number");
        text.parse().unwrap_or(f64::NAN)
    }

    /// Returns the hyperbolic tangent of a complex number, the quotient of
    /// `sinh x cos y + i cosh x sin y` and `cosh x cos y + i sinh x sin y` for
    /// the number `x + i y`.
    pub fn complex_tanh(&mut self, value: &Complex) -> Complex {
        let [x, y] = value;
        let (sinh, cosh) = (self.sinh(x), self.cosh(x));
        let (sin, cos) = (self.sin(y), self.cos(y));
        let numerator = [mul(&sinh, &cos), mul(&cosh, &sin)];
        let denominator = [mul(&cosh, &cos), mul(&sinh, &sin)];
        complex_div(&numerator, &denominator)
    }

    /// Returns the principal natural logarithm of a complex number with a
    /// positive real part, `ln |v| + i atan(y / x)` for the number
    /// `v = x + i y`.
    ///
    /// # Panics
    ///
    /// Panics when the real part is not positive, where the arc tangent of
    /// `y / x` is not the argument of the number.
    pub fn log_of_right_half(&mut self, value: &Complex) -> Complex {
        let [x, y] = value;
        assert!(
            *x > int(0),
            "internal error: the logarithm of a value with no positive real part"
        );
        let modulus = div(&self.ln(&squared_modulus(value)), &int(2));
        [modulus, self.atan(&div(y, x))]
    }

    /// Returns the point `tanh(pi w / 4)` of the Poincare disk that
    /// represents the point `w` of the band, the strip of points whose
    /// imaginary part lies between -1 and 1.
    ///
    /// The map sends 0 to the centre of the disk and the real axis to the
    /// diameter on the real axis. It is the inverse of
    /// [`Reference::disk_to_band`].
    pub fn band_to_disk(&mut self, w: &Complex) -> Complex {
        let quarter_pi = div(&self.pi(), &int(4));
        self.complex_tanh(&complex_scale(&quarter_pi, w))
    }

    /// Returns the point `(2 / pi) (log(1 + z) - log(1 - z))` of the band that
    /// represents the point `z` of the Poincare disk.
    ///
    /// It is the inverse of [`Reference::band_to_disk`].
    ///
    /// # Panics
    ///
    /// Panics when the real part of `1 + z` or of `1 - z` is not positive,
    /// which happens only for a point on or outside the unit circle.
    pub fn disk_to_band(&mut self, z: &Complex) -> Complex {
        let ahead = self.log_of_right_half(&complex_add(&complex_one(), z));
        let behind = self.log_of_right_half(&complex_sub(&complex_one(), z));
        let factor = div(&int(2), &self.pi());
        complex_scale(&factor, &complex_sub(&ahead, &behind))
    }
}

/// Records the largest error of a bound over the inputs of a test, with its
/// input, and asserts the bound.
///
/// Use it in an accuracy test that measures the error of a result against a
/// reference value for each input. The test records each error with
/// [`Worst::record`], then calls [`Worst::assert_at_most`] once, which prints
/// the largest error with its input and the margin of the bound.
#[derive(Debug)]
pub struct Worst {
    name: String,
    unit: &'static str,
    minimum: usize,
    count: usize,
    ratio: BigFloat,
    input: String,
}

impl Worst {
    /// Creates a record named for the bound, which asserts that the test
    /// measures at least `minimum` inputs.
    #[must_use]
    pub fn new(name: impl Into<String>, minimum: usize) -> Self {
        Self::with_unit(name.into(), "", minimum)
    }

    /// Creates a record like [`Worst::new`] whose printed errors say that
    /// they are fractions of the scale passed to [`Worst::record`].
    #[must_use]
    pub fn of_the_scale(name: impl Into<String>, minimum: usize) -> Self {
        Self::with_unit(name.into(), " of the scale", minimum)
    }

    fn with_unit(name: String, unit: &'static str, minimum: usize) -> Self {
        Self {
            name,
            unit,
            minimum,
            count: 0,
            ratio: int(0),
            input: String::new(),
        }
    }

    /// Records the error of one input divided by its scale, and keeps it with
    /// the description of the input when it is the largest so far.
    ///
    /// The description is built only when it is needed.
    ///
    /// # Panics
    ///
    /// Panics when the error divided by the scale is NaN.
    pub fn record(&mut self, error: &BigFloat, scale: &BigFloat, input: impl FnOnce() -> String) {
        self.count += 1;
        let ratio = if error.is_zero() {
            int(0)
        } else {
            div(error, scale)
        };
        assert!(
            !ratio.is_nan(),
            "{}: the error is NaN for {}",
            self.name,
            input()
        );
        if ratio > self.ratio {
            self.ratio = ratio;
            self.input = input();
        }
    }

    /// Returns the number of recorded inputs.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// Prints the largest error with its bound, margin, number of inputs, and
    /// input, then asserts the number of inputs and the bound.
    ///
    /// The margin is the bound divided by the largest error.
    ///
    /// # Panics
    ///
    /// Panics when fewer inputs than the minimum were recorded, or when the
    /// largest error exceeds the bound.
    #[expect(
        clippy::print_stdout,
        reason = "the test prints its largest error so that a reviewer can check each bound on every run"
    )]
    pub fn assert_at_most(&self, reference: &mut Reference, bound: f64) {
        let ratio = reference.approximate(&self.ratio);
        println!(
            "{}: largest error {ratio:.3e}{}, bound {bound:e}, margin {:.1}, {} samples, at {}",
            self.name,
            self.unit,
            bound / ratio,
            self.count,
            self.input
        );
        assert!(
            self.count >= self.minimum,
            "{}: measured {} samples, fewer than {}",
            self.name,
            self.count,
            self.minimum
        );
        assert!(
            self.ratio <= num(bound),
            "{}: largest error {ratio}{} exceeds {bound} at {}",
            self.name,
            self.unit,
            self.input
        );
    }
}

/// Returns the text of an order as a signature writes it.
///
/// A test uses it to build the text of a signature, the name of a symmetry
/// group in orbifold notation. An order is the number of turns about a
/// rotation centre, or of mirrors through a corner. An order from 2 to 9 is
/// written as its digit and any other order in parentheses, because a
/// signature reads neither `1` before another digit nor a bare number of
/// several digits.
///
/// # Examples
///
/// ```
/// assert_eq!(escher_reference::order_text(1), "(1)");
/// assert_eq!(escher_reference::order_text(7), "7");
/// assert_eq!(escher_reference::order_text(12), "(12)");
/// ```
#[must_use]
pub fn order_text(order: u32) -> String {
    if (2..=9).contains(&order) {
        order.to_string()
    } else {
        format!("({order})")
    }
}

/// Returns a strategy that draws the text of one order of a signature.
///
/// A test uses it to build signatures of a form of its own, and
/// [`structured_text`] to draw whole signatures. A signature names a symmetry
/// group in orbifold notation, and an order is the number of turns about a
/// rotation centre, or of mirrors through a corner. The strategy draws an
/// order from 2 to 9 with weight 4, from 10 to 110 with weight 2, and the
/// infinite order `(inf)` with weight 1.
pub fn order() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => (2_u32..=9).prop_map(order_text),
        2 => (10_u32..=110).prop_map(order_text),
        1 => Just("(inf)".to_owned()),
    ]
}

/// Returns a strategy that draws the text of a whole signature.
///
/// A test uses it to cover signatures of every form. A signature names a
/// symmetry group in orbifold notation, by the features of the surface that
/// remains when equivalent points are identified. The strategy draws these
/// features, in this order, with each order from [`order`]:
///
/// - Up to 1 handle, written `o`, as on a torus.
/// - Up to 4 cone points, which are rotation centres, each written as its
///   order, the number of turns about it.
/// - Up to 2 boundaries, which are formed by mirrors, each written `*` and
///   then the orders of up to 4 corners, the number of mirrors through each.
/// - Up to 1 crosscap, written `x`, as on a projective plane.
///
/// A drawn text need not be a valid signature, so a test parses it first.
pub fn structured_text() -> impl Strategy<Value = String> {
    (
        0_usize..=1,
        0_usize..=1,
        vec(order(), 0..=4),
        vec(vec(order(), 0..=4), 0..=2),
    )
        .prop_map(|(handles, crosscaps, cones, boundaries)| {
            let mut text = "o".repeat(handles);
            text.push_str(&cones.concat());
            for corners in boundaries {
                text.push('*');
                text.push_str(&corners.concat());
            }
            text.push_str(&"x".repeat(crosscaps));
            text
        })
}

/// Makes the symbolic link `link`, which leads to the file `file`.
///
/// Windows needs the developer mode or an administrator for it. The file need
/// not exist.
///
/// # Panics
///
/// Panics when the system does not make the link.
pub fn link_file(file: &Path, link: &Path) {
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(file, link);
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(file, link);
    assert!(made.is_ok(), "{}: {made:?}", link.display());
}

/// Returns `start` and `end` with a unit between them that makes the whole
/// invalid as Unicode.
///
/// The unit is the byte `0xFF` on Unix and the lone surrogate `0xD800` on
/// Windows.
#[must_use]
pub fn not_unicode(start: &str, end: &str) -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;

        OsString::from_vec([start.as_bytes(), b"\xff", end.as_bytes()].concat())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;

        let units = start.encode_utf16().chain([0xD800]);
        OsString::from_wide(&units.chain(end.encode_utf16()).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Reference, Vector, Worst, apply, column, complex_mul, complex_one, conjugate, cross,
        difference, disk_to_hyperboloid, div, dot, error, form, int, largest_magnitude, matrix,
        modulus, mul, normalize, not_unicode, num, product, rotation_matrix, sqrt, sub, unit,
        vector,
    };

    fn vector_error(x: &Vector, y: &Vector) -> astro_float_num::BigFloat {
        largest_magnitude(&difference(x, y))
    }

    #[test]
    fn not_unicode_keeps_both_ends_around_an_invalid_unit() {
        let name = not_unicode("a", "b.png");
        assert_eq!(name.to_str(), None);
        let shown = name.to_string_lossy();
        assert!(shown.starts_with("a\u{fffd}"), "{shown}");
        assert!(shown.ends_with("\u{fffd}b.png"), "{shown}");
    }

    #[test]
    fn complex_helpers_and_disk_to_hyperboloid_give_exact_values() {
        let z = [num(0.375), num(-0.5)];
        assert_eq!(conjugate(&z), [num(0.375), num(0.5)]);
        assert_eq!(modulus(&z), num(0.625));
        assert_eq!(complex_mul(&complex_one(), &z), z);
        let half = [num(0.5), num(-0.5)];
        assert_eq!(disk_to_hyperboloid(&half), vector([2.0, -2.0, 3.0]));
    }

    #[test]
    fn reference_arithmetic_reproduces_known_values() {
        let mut reference = Reference::new();
        let tolerance = reference.parse("1e-70");
        let pi = reference.pi();
        let literal = reference.parse(
            "3.14159265358979323846264338327950288419716939937510582097494459230781640628620899",
        );
        let third = div(&pi, &int(3));
        let sixth = div(&pi, &int(6));
        let root = sqrt(&int(2));
        let one = int(1);
        let half = div(&one, &int(2));
        let quarter = div(&one, &int(4));
        let inner = reference.acosh(&int(2));
        let asinh_one = reference.parse(
            "0.88137358701954302523260932497979230902816032826163541075329560865337718422202608",
        );
        let power = reference.pow(&int(2), &half);
        let e = reference.parse(
            "2.71828182845904523536028747135266249775724709369995957496696762772407663035354759",
        );
        let cosh_one = div(&add_inverse(&e), &int(2));
        let boosted = [reference.sinh(&one), int(0), reference.cosh(&one)];
        let origin = vector([0.0, 0.0, 1.0]);
        let shear = matrix([1.0, 0.0, 0.0, 2.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let scaling = matrix([1.0, 3.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0]);
        let composed = product(&shear, &scaling);
        let expected = matrix([7.0, 3.0, 0.0, 2.0, 1.0, 0.0, 0.0, 0.0, 2.0]);
        let composed_error = (0..3)
            .map(|row| vector_error(&composed[row], &expected[row]))
            .fold(int(0), |largest, row| super::max(&largest, &row));
        let checks = [
            ("pi", sub(&pi, &literal)),
            ("cos(pi / 3)", sub(&reference.cos(&third), &half)),
            ("sin(pi / 6)", sub(&reference.sin(&sixth), &half)),
            ("cosh(acosh(2))", sub(&reference.cosh(&inner), &int(2))),
            ("sqrt(2)^2", sub(&mul(&root, &root), &int(2))),
            ("asinh(1)", sub(&reference.asinh(&one), &asinh_one)),
            ("sinh(asinh(1))", sub(&reference.sinh(&asinh_one), &one)),
            ("acosh(cosh(1))", sub(&reference.acosh(&cosh_one), &one)),
            ("2^(1/2)", sub(&power, &root)),
            ("ln(e)", sub(&reference.ln(&e), &one)),
            ("acos(1 / 2)", sub(&reference.acos(&half), &third)),
            ("asin(1 / 2)", sub(&reference.asin(&half), &sixth)),
            ("atan(1)", sub(&reference.atan(&one), &div(&pi, &int(4)))),
            (
                "distance of a boost by 1",
                sub(&reference.distance(&origin, &boosted), &one),
            ),
            ("error(0.75, 1 / 2)", sub(&error(0.75, &half), &quarter)),
            ("error(0.25, 1 / 2)", sub(&error(0.25, &half), &quarter)),
            (
                "approximate(1 / 4)",
                sub(&num(reference.approximate(&quarter)), &quarter),
            ),
            (
                "cross",
                vector_error(
                    &cross(&vector([1.0, 2.0, 3.0]), &vector([4.0, 5.0, 6.0])),
                    &vector([-3.0, 6.0, -3.0]),
                ),
            ),
            (
                "dot",
                sub(
                    &dot(&vector([1.0, 2.0, 3.0]), &vector([4.0, 5.0, 6.0])),
                    &int(32),
                ),
            ),
            (
                "form",
                sub(
                    &form(&vector([1.0, 2.0, 3.0]), &vector([4.0, 5.0, 6.0])),
                    &int(4).neg(),
                ),
            ),
            (
                "normalize",
                vector_error(&normalize(&vector([0.0, 0.0, 2.0])), &origin),
            ),
            ("matrix product", composed_error),
            (
                "apply",
                vector_error(
                    &apply(&shear, &vector([1.0, 1.0, 1.0])),
                    &vector([3.0, 1.0, 1.0]),
                ),
            ),
            (
                "largest magnitude",
                sub(&largest_magnitude(&vector([-5.0, 3.0, 4.0])), &int(5)),
            ),
        ];
        for (name, difference) in checks {
            let size = difference.abs();
            let shown = reference.approximate(&size);
            println!("{name}: error {shown:e}");
            assert!(size <= tolerance, "{name}: error {shown:e}");
        }
    }

    #[test]
    fn unit_column_and_rotation_matrix_reproduce_known_values() {
        let mut reference = Reference::new();
        let tolerance = reference.parse("1e-70");
        let half = div(&int(1), &int(2));
        let sin_third = div(&sqrt(&int(3)), &int(2));
        let shear = matrix([1.0, 0.0, 0.0, 2.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let rotated = apply(
            &rotation_matrix(&half, &sin_third),
            &vector([1.0, 0.0, 1.0]),
        );
        let checks = [
            (
                "unit",
                vector_error(
                    &unit(&vector([3.0, 0.0, 4.0])),
                    &[div(&int(3), &int(5)), int(0), div(&int(4), &int(5))],
                ),
            ),
            (
                "column",
                vector_error(&column(&shear, 1), &vector([2.0, 1.0, 0.0])),
            ),
            (
                "rotation matrix",
                vector_error(&rotated, &[half.clone(), sin_third.clone(), int(1)]),
            ),
        ];
        for (name, difference) in checks {
            let size = difference.abs();
            let shown = reference.approximate(&size);
            assert!(size <= tolerance, "{name}: error {shown:e}");
        }
    }

    #[test]
    fn worst_passes_a_largest_error_within_the_bound() {
        let mut reference = Reference::new();
        let mut worst = Worst::new("within", 2);
        worst.record(&num(1.0), &int(4), || "first".to_owned());
        worst.record(&num(3.0), &int(4), || "second".to_owned());
        worst.assert_at_most(&mut reference, 0.75);
        assert_eq!(worst.count(), 2);
    }

    #[test]
    #[should_panic(expected = "above: largest error 0.75 exceeds 0.5 at second")]
    fn worst_rejects_a_largest_error_above_the_bound() {
        let mut reference = Reference::new();
        let mut worst = Worst::new("above", 1);
        worst.record(&num(1.0), &int(4), || "first".to_owned());
        worst.record(&num(3.0), &int(4), || "second".to_owned());
        worst.assert_at_most(&mut reference, 0.5);
    }

    #[test]
    #[should_panic(expected = "few: measured 1 samples, fewer than 2")]
    fn worst_rejects_fewer_samples_than_the_minimum() {
        let mut reference = Reference::new();
        let mut worst = Worst::new("few", 2);
        worst.record(&num(1.0), &int(4), || "first".to_owned());
        worst.assert_at_most(&mut reference, 1.0);
    }

    fn add_inverse(value: &astro_float_num::BigFloat) -> astro_float_num::BigFloat {
        super::add(value, &div(&int(1), value))
    }
}
