use core::f64::consts::{FRAC_PI_2, TAU};

use glam::DVec2;

use num_complex::Complex64;

use super::boundary::{Basis, Solutions};
use super::complex::complex;
use super::tile::Tile;
use crate::mask::to_f64;
use crate::mirror_tile::Extent;

const FAN_STEPS: usize = 7;

const LEAST_TURN: f64 = 0.1;

const LEAST_HALF_TURN: f64 = 0.05;

const EVENNESS: f64 = 1e-3;

const NEGLIGIBLE: f64 = 1e-12;

pub(crate) fn even_turns(tile: &Tile, solutions: &Solutions, extent: Extent) -> Option<Vec<f64>> {
    let mut gram = gram_matrix(tile, solutions);
    even_out(&mut gram, extent);
    let bounds: Vec<Bound> = tile
        .orders
        .iter()
        .enumerate()
        .map(|(corner, &order)| match (extent, corner, order) {
            (Extent::Half, 0 | 1, 2) => Bound::Exactly(FRAC_PI_2),
            (Extent::Half, 0 | 1, _) => Bound::AtLeast(FRAC_PI_2 + LEAST_HALF_TURN),
            (Extent::Half | Extent::Whole, ..) => Bound::AtLeast(LEAST_TURN),
        })
        .collect();
    let mut best: Option<(f64, Vec<f64>)> = None;
    for held in 0..1_u32 << tile.count() {
        let Some(turns) = stationary(&gram, &bounds, held) else {
            continue;
        };
        let is_allowed = bounds.iter().zip(&turns).all(|(bound, turn)| match bound {
            Bound::Exactly(_) => true,
            Bound::AtLeast(least) => *turn >= least - NEGLIGIBLE,
        });
        if !is_allowed {
            continue;
        }
        if held == 0 {
            return Some(turns);
        }
        let cost = cost(&gram, &turns);
        if best.as_ref().is_none_or(|(least, _)| cost < *least) {
            best = Some((cost, turns));
        }
    }
    best.map(|(_, turns)| turns)
}

fn even_out(gram: &mut [Vec<f64>], extent: Extent) {
    for place in 1..gram.len() {
        let (weight, toward) = match (extent, place) {
            (Extent::Half, 1 | 2) => (4.0 * EVENNESS, FRAC_PI_2),
            (Extent::Half, _) => (2.0 * EVENNESS, 0.0),
            (Extent::Whole, _) => (EVENNESS, 0.0),
        };
        gram[0][0] += weight * toward * toward;
        gram[0][place] -= weight * toward;
        gram[place][0] -= weight * toward;
        gram[place][place] += weight;
    }
}

#[derive(Clone, Copy, Debug)]
enum Bound {
    Exactly(f64),
    AtLeast(f64),
}

fn cost(gram: &[Vec<f64>], turns: &[f64]) -> f64 {
    let with_one: Vec<f64> = [1.0].into_iter().chain(turns.iter().copied()).collect();
    let square = |line: &Vec<f64>| -> f64 {
        line.iter()
            .zip(&with_one)
            .map(|(value, turn)| value * turn)
            .sum()
    };
    gram.iter()
        .zip(&with_one)
        .map(|(line, turn)| turn * square(line))
        .sum()
}

fn gram_matrix(tile: &Tile, solutions: &Solutions) -> Vec<Vec<f64>> {
    let (points, weights) = fan(tile);
    let bases: Vec<Basis> = points
        .iter()
        .map(|&position| Basis::at(&solutions.poles, position))
        .collect();
    let near = |corner, position| tile.about_corner(corner, position).norm().ln();
    let constant = points
        .iter()
        .zip(&bases)
        .map(|(&position, basis)| {
            let corners = tile.orders.iter().enumerate();
            solutions.constant.real_value(basis)
                + ((1.0 - position.norm_sqr()) / 2.0).ln()
                + corners
                    .map(|(corner, &order)| (f64::from(order) - 1.0) * near(corner, position))
                    .sum::<f64>()
        })
        .collect();
    let mut parts: Vec<Vec<f64>> = vec![constant];
    for (corner, smooth) in solutions.per_turn.iter().enumerate() {
        let part = |(&position, basis): (&Complex64, &Basis)| {
            smooth.real_value(basis) - near(corner, position) / tile.angles[corner]
        };
        parts.push(points.iter().zip(&bases).map(part).collect());
    }
    for part in &mut parts {
        let mean: f64 = part
            .iter()
            .zip(&weights)
            .map(|(value, weight)| value * weight)
            .sum();
        for value in part {
            *value -= mean;
        }
    }
    let inner = |left: &[f64], right: &[f64]| {
        left.iter()
            .zip(right)
            .zip(&weights)
            .map(|((left, right), weight)| left * right * weight)
            .sum()
    };
    parts
        .iter()
        .map(|left| parts.iter().map(|right| inner(left, right)).collect())
        .collect()
}

fn fan(tile: &Tile) -> (Vec<Complex64>, Vec<f64>) {
    let klein: Vec<DVec2> = tile
        .vertices
        .iter()
        .map(|vertex| vertex.truncate() / vertex.z)
        .collect();
    let step = |index: usize| (to_f64(index) + 0.5) / to_f64(FAN_STEPS);
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for side in 0..tile.count() {
        let (start, end) = (klein[tile.before(side)], klein[side]);
        for ring in 0..FAN_STEPS {
            for spoke in 0..FAN_STEPS {
                let point = step(ring) * start.lerp(end, step(spoke));
                let height = 1.0 / (1.0 - point.length_squared()).sqrt();
                points.push(complex(point * height / (1.0 + height)));
                weights.push(step(ring) * start.perp_dot(end) * height.powi(3));
            }
        }
    }
    let total: f64 = weights.iter().sum();
    for weight in &mut weights {
        *weight /= total;
    }
    (points, weights)
}

fn stationary(gram: &[Vec<f64>], bounds: &[Bound], held: u32) -> Option<Vec<f64>> {
    let mut turns = Vec::with_capacity(bounds.len());
    for (corner, bound) in bounds.iter().enumerate() {
        let is_held = held >> corner & 1 == 1;
        turns.push(match bound {
            Bound::Exactly(_) if is_held => return None,
            Bound::Exactly(turn) => Some(*turn),
            Bound::AtLeast(turn) => is_held.then_some(*turn),
        });
    }
    let free: Vec<usize> = (0..turns.len())
        .filter(|&corner| turns[corner].is_none())
        .collect();
    if free.is_empty() {
        return None;
    }
    let size = free.len();
    let fixed = || {
        turns
            .iter()
            .enumerate()
            .filter_map(|(corner, turn)| turn.map(|turn| (corner, turn)))
    };
    let mut matrix = Vec::with_capacity(size + 1);
    for &corner in &free {
        let line = &gram[corner + 1];
        let mut row: Vec<f64> = free.iter().map(|&other| line[other + 1]).collect();
        let known: f64 = fixed().map(|(other, turn)| line[other + 1] * turn).sum();
        row.extend([1.0, -line[0] - known]);
        matrix.push(row);
    }
    let mut sum = vec![1.0; size];
    sum.extend([0.0, TAU - fixed().map(|(_, turn)| turn).sum::<f64>()]);
    matrix.push(sum);
    for column in 0..=size {
        let pivot = (column..=size).max_by(|&first, &second| {
            let [first, second] = [first, second].map(|row| matrix[row][column].abs());
            first.total_cmp(&second)
        })?;
        matrix.swap(column, pivot);
        let row = matrix[column].clone();
        for (number, other) in matrix.iter_mut().enumerate() {
            if number != column {
                let factor = other[column] / row[column];
                for (value, part) in other.iter_mut().zip(&row).skip(column) {
                    *value -= factor * part;
                }
            }
        }
    }
    for (row, &corner) in free.iter().enumerate() {
        turns[corner] = Some(matrix[row][size + 1] / matrix[row][row]);
    }
    let turns: Vec<f64> = turns.into_iter().collect::<Option<_>>()?;
    turns.iter().all(|turn| turn.is_finite()).then_some(turns)
}
