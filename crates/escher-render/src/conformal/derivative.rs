use core::f64::consts::PI;

use escher_geometry::hyperbolic;
use num_complex::Complex64;

use super::boundary::{Pole, Smooth, Solutions};
use super::complex::complex;
use super::tile::Tile;

const MOST_REFLECTIONS: usize = 400;

const OUTSIDE: f64 = 2e-13;

const STRAIGHT: f64 = 1e-13;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Arc {
    pub(crate) centre: Complex64,
    pub(crate) power: f64,
    flat: Complex64,
}

#[derive(Clone, Debug)]
pub(crate) struct Derivative<'a> {
    pub(crate) tile: &'a Tile,
    poles: &'a [Pole],
    smooth: Smooth,
    pub(crate) exponents: Vec<f64>,
    pub(crate) arcs: Vec<Arc>,
}

impl<'a> Derivative<'a> {
    pub(crate) fn new(tile: &'a Tile, solutions: &'a Solutions, turns: &[f64]) -> Self {
        let exponents = turns
            .iter()
            .zip(&tile.angles)
            .map(|(turn, angle)| (PI - turn) / angle)
            .collect();
        let directions = turns.iter().scan(0.0, |sum, turn| {
            let direction = *sum;
            *sum += turn;
            Some(direction)
        });
        let arcs = tile
            .covectors
            .iter()
            .zip(directions)
            .map(|(&covector, direction)| {
                let normal = hyperbolic::covector(covector);
                let centre = complex(normal.truncate() / normal.z);
                Arc {
                    centre,
                    power: centre.norm_sqr() - 1.0,
                    flat: Complex64::cis(2.0 * direction),
                }
            })
            .collect();
        let mut derivative = Self {
            tile,
            poles: &solutions.poles,
            smooth: solutions.combined(turns),
            exponents,
            arcs,
        };
        let scale = derivative.ln(Complex64::ZERO).re;
        derivative.smooth.powers[0].re -= scale;
        derivative
    }

    fn ln(&self, position: Complex64) -> Complex64 {
        self.exponents
            .iter()
            .enumerate()
            .filter(|(_, exponent)| (*exponent - 1.0).abs() > STRAIGHT)
            .fold(
                self.smooth.value(self.poles, position),
                |sum, (corner, exponent)| {
                    sum + self.tile.about_corner(corner, position).ln() * (exponent - 1.0)
                },
            )
    }

    pub(crate) fn at(&self, position: Complex64) -> Complex64 {
        let mut position = position;
        let mut factor = Complex64::ONE;
        let mut is_mirrored = false;
        for _ in 0..MOST_REFLECTIONS {
            let Some((side, distance)) = self.tile.farthest_side(position) else {
                break;
            };
            if distance * (1.0 - position.norm_sqr()) <= OUTSIDE {
                break;
            }
            let Arc {
                centre,
                power,
                flat,
            } = self.arcs[side];
            let offset = (position - centre).conj();
            let rate = Complex64::from(-power) / (offset * offset);
            factor *= if is_mirrored {
                flat.conj() * rate
            } else {
                flat * rate.conj()
            };
            is_mirrored = !is_mirrored;
            position = centre + Complex64::from(power) / offset;
        }
        let inside = self.ln(position).exp();
        factor * if is_mirrored { inside.conj() } else { inside }
    }
}
