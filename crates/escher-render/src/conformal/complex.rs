use glam::DVec2;
use num_complex::Complex64;

pub(crate) fn complex(point: DVec2) -> Complex64 {
    Complex64::new(point.x, point.y)
}

pub(crate) fn vector(value: Complex64) -> DVec2 {
    DVec2::new(value.re, value.im)
}

pub(crate) fn polynomial(coefficients: &[Complex64], at: Complex64) -> Complex64 {
    coefficients
        .iter()
        .rev()
        .fold(Complex64::ZERO, |sum, &coefficient| sum * at + coefficient)
}
