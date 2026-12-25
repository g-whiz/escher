use core::array;
use core::f64::consts::{PI, TAU};
use core::ops::Range;

use escher_geometry::hyperbolic;
use glam::DVec3;
use num_complex::Complex64;

use super::ceiling;
use super::complex::{complex, polynomial};
use super::tile::{Tile, disk};
use crate::mask::to_f64;

const POLYNOMIAL_TERMS: usize = 5;

const POLE_DISTANCE: f64 = 1.2;

const POLE_SPACING: f64 = 0.8;

const SIDE_POLES: f64 = 0.75;

const SAMPLES_PER_LENGTH: f64 = 7.0;

const SIDE_SAMPLES: usize = 14;

const DAMPING: f64 = 1e-10;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pole {
    position: Complex64,
    weight: f64,
}

impl Pole {
    fn at(point: DVec3) -> Self {
        let position = disk(point);
        Self {
            position,
            weight: 1.0 - position.norm_sqr(),
        }
    }

    fn value(self, position: Complex64) -> Complex64 {
        let offset = position - self.position;
        offset.conj() * (self.weight / offset.norm_sqr())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Basis {
    values: Vec<Complex64>,
}

impl Basis {
    pub(crate) fn at(poles: &[Pole], position: Complex64) -> Self {
        let powers = core::iter::successors(Some(Complex64::ONE), |power| Some(power * position));
        Self {
            values: powers
                .take(POLYNOMIAL_TERMS)
                .chain(poles.iter().map(|pole| pole.value(position)))
                .collect(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Smooth {
    pub(crate) powers: [Complex64; POLYNOMIAL_TERMS],
    residues: Vec<Complex64>,
}

impl Smooth {
    pub(crate) fn value(&self, poles: &[Pole], position: Complex64) -> Complex64 {
        poles.iter().zip(&self.residues).fold(
            polynomial(&self.powers, position),
            |sum, (pole, residue)| sum + residue * pole.value(position),
        )
    }

    pub(crate) fn real_value(&self, basis: &Basis) -> f64 {
        let own = self.powers.iter().chain(&self.residues);
        own.zip(&basis.values)
            .map(|(coefficient, value)| coefficient.re * value.re - coefficient.im * value.im)
            .sum()
    }

    fn add(&mut self, other: &Self, factor: f64) {
        let own = self.powers.iter_mut().chain(&mut self.residues);
        for (total, &coefficient) in own.zip(other.powers.iter().chain(&other.residues)) {
            *total += coefficient * factor;
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Solutions {
    pub(crate) poles: Vec<Pole>,
    pub(crate) constant: Smooth,
    pub(crate) per_turn: Vec<Smooth>,
}

impl Solutions {
    pub(crate) fn new(tile: &Tile) -> Self {
        let sides: Vec<Side> = (0..tile.count())
            .map(|side| Side::new(tile, side))
            .collect();
        let poles = poles_around(tile, &sides);
        let system = System::new(tile, &sides, &poles).reduced();
        Self {
            constant: system.solution(0),
            per_turn: (1..=tile.count())
                .map(|target| system.solution(target))
                .collect(),
            poles,
        }
    }

    pub(crate) fn combined(&self, turns: &[f64]) -> Smooth {
        let mut sum = self.constant.clone();
        for (part, &turn) in self.per_turn.iter().zip(turns) {
            sum.add(part, turn);
        }
        sum
    }
}

struct Side {
    start: DVec3,
    end: DVec3,
    normal: DVec3,
    length: f64,
}

impl Side {
    fn new(tile: &Tile, side: usize) -> Self {
        let (start, end) = (tile.vertices[tile.before(side)], tile.vertices[side]);
        Self {
            start,
            end,
            normal: hyperbolic::covector(tile.covectors[side]),
            length: hyperbolic::distance(start, end),
        }
    }

    fn point(&self, fraction: f64) -> DVec3 {
        let [near, far] = [(1.0 - fraction) * self.length, fraction * self.length];
        (near.sinh() * self.start + far.sinh() * self.end) / self.length.sinh()
    }

    fn direction(&self, fraction: f64) -> f64 {
        let [near, far] = [(1.0 - fraction) * self.length, fraction * self.length];
        let speed = (far.cosh() * self.end - near.cosh() * self.start) / self.length.sinh();
        let position = disk(self.point(fraction));
        (complex(speed.truncate()) - position * speed.z).arg()
    }

    fn samples(&self) -> usize {
        ceiling(SAMPLES_PER_LENGTH * self.length) + SIDE_SAMPLES
    }
}

fn poles_around(tile: &Tile, sides: &[Side]) -> Vec<Pole> {
    let (sinh, cosh) = (POLE_DISTANCE.sinh(), POLE_DISTANCE.cosh());
    let mut poles = Vec::new();
    for (corner, side) in sides.iter().enumerate() {
        let along = ceiling(side.length * cosh * SIDE_POLES / POLE_SPACING).max(1);
        poles.extend(
            middles(along)
                .map(|fraction| Pole::at(cosh * side.point(fraction) + sinh * side.normal)),
        );
        let next = &sides[tile.after(corner)];
        let turn = PI - tile.angles[corner];
        let around = ceiling(turn * sinh / POLE_SPACING).max(1);
        poles.extend(middles(around).map(|fraction| {
            let direction = (((1.0 - fraction) * turn).sin() * side.normal
                + (fraction * turn).sin() * next.normal)
                / turn.sin();
            Pole::at(cosh * side.end + sinh * direction)
        }));
    }
    poles
}

fn middles(count: usize) -> impl Iterator<Item = f64> {
    (0..count).map(move |index| (to_f64(index) + 0.5) / to_f64(count))
}

struct System {
    height: usize,
    rows: usize,
    unknowns: usize,
    columns: Vec<f64>,
}

impl System {
    fn new(tile: &Tile, sides: &[Side], poles: &[Pole]) -> Self {
        let count = tile.count();
        let rows: usize = sides.iter().map(Side::samples).sum();
        let unknowns = 2 * (POLYNOMIAL_TERMS + poles.len()) - 1;
        let height = rows + unknowns;
        let mut system = Self {
            height,
            rows,
            unknowns,
            columns: vec![0.0; height * (unknowns + 1 + count)],
        };
        let mut row = 0;
        let mut before = 0.0;
        for (number, side) in sides.iter().enumerate() {
            let mut last = None;
            let mut shift = None;
            for fraction in middles(side.samples()) {
                let fraction = 0.5 * fraction + 0.25 * (1.0 - (PI * fraction).cos());
                let position = disk(side.point(fraction));
                system.set_unknowns(row, position, poles);
                let angle = side.direction(fraction);
                let angle = angle - last.map_or(0.0, |last| whole_turns(angle - last));
                last = Some(angle);
                let mut constant = -angle;
                let mut even = 0.0;
                for corner in 0..count {
                    let seen = tile.about_corner(corner, position).arg();
                    let passed = if corner < number { 1.0 } else { 0.0 };
                    let per_turn = seen / tile.angles[corner] + passed;
                    system.set(unknowns + 1 + corner, row, per_turn);
                    constant -= (f64::from(tile.orders[corner]) - 1.0) * seen;
                    even += per_turn * TAU / to_f64(count);
                }
                let first = if row == 0 { constant + even } else { before };
                constant -= *shift.get_or_insert_with(|| whole_turns(constant + even - first));
                system.set(unknowns, row, constant);
                before = constant + even;
                row += 1;
            }
        }
        system
    }

    fn set(&mut self, column: usize, row: usize, value: f64) {
        self.columns[column * self.height + row] = value;
    }

    fn set_unknowns(&mut self, row: usize, position: Complex64, poles: &[Pole]) {
        self.set(0, row, 1.0);
        let basis = Basis::at(poles, position);
        for (term, value) in basis.values.into_iter().skip(1).enumerate() {
            self.set(2 * term + 1, row, value.im);
            self.set(2 * term + 2, row, value.re);
        }
    }

    fn reduced(mut self) -> Reduced {
        let Self {
            height,
            rows,
            unknowns,
            ..
        } = self;
        let mut scales = Vec::with_capacity(unknowns);
        for (index, column) in self
            .columns
            .chunks_exact_mut(height)
            .take(unknowns)
            .enumerate()
        {
            let scale = 1.0 / dot(column, column).sqrt();
            for value in &mut *column {
                *value *= scale;
            }
            column[rows + index] = DAMPING;
            scales.push(scale);
        }
        let mut mirrors = Vec::with_capacity(unknowns);
        for index in 0..unknowns {
            let (left, right) = self.columns.split_at_mut((index + 1) * height);
            let column = &mut left[index * height..];
            let mirror = Mirror::of(column, index..rows + index + 1);
            for other in right.chunks_exact_mut(height) {
                mirror.apply(column, other);
            }
            mirrors.push(mirror);
        }
        Reduced {
            system: self,
            scales,
            diagonal: mirrors.iter().map(|mirror| mirror.entry).collect(),
        }
    }
}

struct Mirror {
    used: Range<usize>,
    entry: f64,
    square: f64,
}

impl Mirror {
    fn of(column: &mut [f64], used: Range<usize>) -> Self {
        let own = &mut column[used.clone()];
        let norm = dot(own, own).sqrt();
        let entry = if own[0] > 0.0 { -norm } else { norm };
        own[0] -= entry;
        Self {
            used,
            entry,
            square: dot(own, own),
        }
    }

    fn apply(&self, column: &[f64], other: &mut [f64]) {
        if self.square <= 0.0 {
            return;
        }
        let (own, other) = (&column[self.used.clone()], &mut other[self.used.clone()]);
        let factor = 2.0 * dot(own, other) / self.square;
        for (value, part) in other.iter_mut().zip(own) {
            *value -= factor * part;
        }
    }
}

struct Reduced {
    system: System,
    scales: Vec<f64>,
    diagonal: Vec<f64>,
}

impl Reduced {
    fn solution(&self, target: usize) -> Smooth {
        let System {
            height,
            unknowns,
            ref columns,
            ..
        } = self.system;
        let mut solution = columns[(unknowns + target) * height..][..unknowns].to_vec();
        for index in (0..unknowns).rev() {
            let value = solution[index] / self.diagonal[index];
            solution[index] = value;
            for (entry, factor) in solution[..index].iter_mut().zip(&columns[index * height..]) {
                *entry -= factor * value;
            }
        }
        for (entry, scale) in solution.iter_mut().zip(&self.scales) {
            *entry *= scale;
        }
        let powers = array::from_fn(|power| match power.checked_sub(1) {
            Some(before) => Complex64::new(solution[2 * before + 1], solution[2 * before + 2]),
            None => Complex64::new(0.0, solution[0]),
        });
        let residues = solution[2 * POLYNOMIAL_TERMS - 1..].as_chunks::<2>().0;
        Smooth {
            powers,
            residues: residues
                .iter()
                .map(|&[re, im]| Complex64::new(re, im))
                .collect(),
        }
    }
}

fn whole_turns(angle: f64) -> f64 {
    (angle / TAU).round() * TAU
}

fn dot(first: &[f64], second: &[f64]) -> f64 {
    let (first, first_rest) = first.as_chunks::<8>();
    let (second, second_rest) = second.as_chunks::<8>();
    let mut sums = [0.0; 8];
    for (left, right) in first.iter().zip(second) {
        for ((sum, left), right) in sums.iter_mut().zip(left).zip(right) {
            *sum += left * right;
        }
    }
    let rest = first_rest.iter().zip(second_rest);
    sums.iter().sum::<f64>() + rest.map(|(left, right)| left * right).sum::<f64>()
}
