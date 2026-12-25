use core::array;
use core::f64::consts::{PI, SQRT_2, TAU};

use num_complex::Complex64;

use super::complex::polynomial;
use super::derivative::Derivative;
use super::tile::{Tile, about};
use crate::error::MapFault;
use crate::mask::to_f64;

const CELL_TERMS: usize = 8;

const CORNER_TERMS: usize = 8;

const CORNER_ACCURACY: f64 = 1e-6;

const CORNER_REACH: f64 = 0.9;

const CORNER_SAMPLES: usize = 32;

const CELL_REACH: f64 = 0.3;

const LARGEST_CELL: f64 = 1.0 / 14.0;

const LARGEST_CORNER_CELL: f64 = 1.0 / 30.0;

const SMALLEST_CELL: f64 = 1e-6;

const MARGIN: f64 = 0.01;

const KEPT: f64 = 1e-7;

const EDGE_PROBES: u8 = 8;

const ACROSS: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    Outside,
    Split,
    Cell,
    Corner(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Cell(usize),
    Corner(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Node {
    Outside,
    Split(usize),
    Part(Part),
}

#[derive(Clone, Copy, Debug)]
struct Leaf {
    part: Part,
    square: Square,
}

#[derive(Clone, Debug, PartialEq)]
struct Cell {
    centre: Complex64,
    rate: f64,
    coefficients: [Complex64; CELL_TERMS],
}

impl Cell {
    fn new(derivative: &Derivative<'_>, centre: Complex64, radius: f64) -> Self {
        let turns: [Complex64; CELL_TERMS] =
            array::from_fn(|index| Complex64::cis(TAU * to_f64(index) / to_f64(CELL_TERMS)));
        let values = turns.map(|turn| derivative.at(centre + turn * radius));
        let coefficients = array::from_fn(|power| {
            let Some(order) = power.checked_sub(1) else {
                return Complex64::ZERO;
            };
            let sum = values
                .iter()
                .enumerate()
                .fold(Complex64::ZERO, |sum, (index, &value)| {
                    sum + value * turns[index * order % CELL_TERMS].conj()
                });
            sum * (radius / to_f64(CELL_TERMS * power))
        });
        Self {
            centre,
            rate: 1.0 / radius,
            coefficients,
        }
    }

    fn value(&self, position: Complex64) -> Complex64 {
        polynomial(&self.coefficients, (position - self.centre) * self.rate)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Corner {
    position: Complex64,
    flat: Complex64,
    exponent: f64,
    order: f64,
    reach: f64,
    coefficients: [Complex64; CORNER_TERMS],
}

impl Corner {
    fn new(derivative: &Derivative<'_>, corner: usize) -> Self {
        let tile = derivative.tile;
        let position = tile.corners[corner];
        let order = f64::from(tile.orders[corner]);
        let exponent = derivative.exponents[corner];
        let nearest = (0..tile.count())
            .filter(|&other| other != corner)
            .map(|other| tile.about_corner(corner, tile.corners[other]).norm())
            .fold(1.0 / position.norm(), f64::min);
        let share = CORNER_ACCURACY.powf(1.0 / (to_f64(CORNER_TERMS) * order));
        let reach = nearest * share.min(CORNER_REACH);
        let edges = [tile.before(corner), tile.after(corner)]
            .map(|other| tile.about_corner(corner, tile.corners[other]).arg());
        let start = edges[0].min(edges[1]);
        let sample = |angle: f64| {
            let ln = Complex64::new(reach.ln(), start + angle / order);
            let turned = position * ln.exp();
            let place = (position - turned) / (Complex64::ONE - position.conj() * turned);
            let below = Complex64::ONE - position.conj() * place;
            let rate = Complex64::from(position.norm_sqr() - 1.0) / (below * below * position);
            derivative.at(place) / rate * (ln * (1.0 - exponent)).exp()
        };
        let first = sample(0.0);
        let direction = first / first.norm();
        let samples: Vec<(f64, Complex64)> = (0..CORNER_SAMPLES)
            .map(|index| PI * (to_f64(index) + 0.5) / to_f64(CORNER_SAMPLES))
            .map(|angle| (angle, sample(angle) * direction.conj()))
            .collect();
        let coefficients = array::from_fn(|term| {
            let term = to_f64(term);
            let sum: f64 = samples
                .iter()
                .map(|&(angle, value)| (value * Complex64::cis(-term * angle)).re)
                .sum();
            let scale = reach.powf(-term * order) / (exponent + term * order);
            direction
                * Complex64::cis(-term * order * start)
                * (sum / to_f64(CORNER_SAMPLES) * scale)
        });
        Self {
            position,
            flat: Complex64::ZERO,
            exponent,
            order,
            reach,
            coefficients,
        }
    }

    fn holds(&self, position: Complex64) -> bool {
        about(self.position, position).norm() < self.reach
    }

    fn offset(&self, position: Complex64) -> Complex64 {
        let offset = about(self.position, position);
        if offset == Complex64::ZERO {
            return Complex64::ZERO;
        }
        let ln = offset.ln();
        polynomial(&self.coefficients, (ln * self.order).exp()) * (ln * self.exponent).exp()
    }

    fn value(&self, position: Complex64) -> Complex64 {
        self.flat + self.offset(position)
    }
}

#[derive(Clone, Copy, Debug)]
struct Square {
    centre: Complex64,
    half: f64,
}

impl Square {
    fn around(tile: &Tile) -> Self {
        let bounds = |part: fn(&Complex64) -> f64| {
            tile.corners
                .iter()
                .map(part)
                .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], value| {
                    [low.min(value), high.max(value)]
                })
        };
        let [left, right] = bounds(|corner| corner.re);
        let [low, high] = bounds(|corner| corner.im);
        Self {
            centre: Complex64::new(f64::midpoint(left, right), f64::midpoint(low, high)),
            half: (right - left).max(high - low) / 2.0 + MARGIN,
        }
    }

    fn quarters(self) -> [Self; 4] {
        let half = self.half / 2.0;
        [(-half, -half), (half, -half), (-half, half), (half, half)].map(|(re, im)| Self {
            centre: self.centre + Complex64::new(re, im),
            half,
        })
    }

    fn radius(self) -> f64 {
        self.half * SQRT_2
    }

    fn corners(self) -> [Complex64; 4] {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(re, im)| self.centre + Complex64::new(re, im) * self.half)
    }

    fn is_beyond_the_unit_circle(self) -> bool {
        let nearest = |middle: f64| (middle.abs() - self.half).max(0.0);
        nearest(self.centre.re).hypot(nearest(self.centre.im)) >= 1.0
    }

    fn touches(self, derivative: &Derivative<'_>) -> bool {
        let corners = self.corners();
        !self.is_beyond_the_unit_circle()
            && !derivative.arcs.iter().any(|arc| {
                let reach = arc.power.sqrt() - KEPT;
                corners
                    .iter()
                    .all(|&corner| (corner - arc.centre).norm_sqr() < reach * reach)
            })
    }

    fn edge_probes(self) -> impl Iterator<Item = (Complex64, Complex64)> {
        (0..EDGE_PROBES).flat_map(move |index| {
            let along = (2.0 * f64::from(index) + 1.0) / f64::from(EDGE_PROBES) - 1.0;
            [Complex64::ONE, Complex64::I, -Complex64::ONE, -Complex64::I].map(|out| {
                let place =
                    |depth: f64| self.centre + out * Complex64::new(depth, along) * self.half;
                (place(1.0), place(1.0 + ACROSS))
            })
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Table {
    low: Complex64,
    side: f64,
    nodes: Vec<Node>,
    cells: Vec<Cell>,
    corners: Vec<Corner>,
}

impl Table {
    pub(crate) fn new(derivative: &Derivative<'_>) -> Result<Self, MapFault> {
        let tile = derivative.tile;
        let whole = Square::around(tile);
        let mut table = Self {
            low: whole.centre - Complex64::new(whole.half, whole.half),
            side: 2.0 * whole.half,
            nodes: vec![Node::Outside],
            cells: Vec::new(),
            corners: (0..tile.count())
                .map(|corner| Corner::new(derivative, corner))
                .collect(),
        };
        let leaves = table.divide(derivative, whole);
        table.cells = leaves
            .iter()
            .filter(|leaf| matches!(leaf.part, Part::Cell(_)))
            .map(|leaf| Cell::new(derivative, leaf.square.centre, leaf.square.radius()))
            .collect();
        table.join(tile, &leaves)?;
        if table.is_finite() {
            Ok(table)
        } else {
            Err(MapFault::NotFinite)
        }
    }

    pub(crate) fn corners(&self) -> Vec<Complex64> {
        self.corners.iter().map(|corner| corner.flat).collect()
    }

    pub(crate) fn value(&self, position: Complex64) -> Option<Complex64> {
        match self.find(position) {
            Node::Part(part) => Some(self.part_value(part, position)),
            Node::Outside | Node::Split(_) => None,
        }
    }

    fn is_finite(&self) -> bool {
        let cells = self.cells.iter().flat_map(|cell| cell.coefficients);
        let corners = self.corners.iter().flat_map(|corner| corner.coefficients);
        cells
            .chain(corners)
            .chain(self.corners())
            .all(Complex64::is_finite)
    }

    fn find(&self, position: Complex64) -> Node {
        let offset = (position - self.low) / self.side;
        let (mut across, mut up) = (offset.re, offset.im);
        if !((0.0..1.0).contains(&across) && (0.0..1.0).contains(&up)) {
            return Node::Outside;
        }
        let mut node = self.nodes[0];
        while let Node::Split(first) = node {
            across *= 2.0;
            up *= 2.0;
            let (right, upper) = (across >= 1.0, up >= 1.0);
            if right {
                across -= 1.0;
            }
            if upper {
                up -= 1.0;
            }
            node = self.nodes[first + usize::from(right) + 2 * usize::from(upper)];
        }
        node
    }

    fn divide(&mut self, derivative: &Derivative<'_>, whole: Square) -> Vec<Leaf> {
        let mut leaves = Vec::new();
        let mut cells = 0;
        let mut open = vec![(0, whole)];
        while let Some((index, square)) = open.pop() {
            self.nodes[index] = match self.form(derivative, square) {
                Form::Outside => Node::Outside,
                Form::Corner(corner) => {
                    let part = Part::Corner(corner);
                    leaves.push(Leaf { part, square });
                    Node::Part(part)
                }
                Form::Cell => {
                    let part = Part::Cell(cells);
                    cells += 1;
                    leaves.push(Leaf { part, square });
                    Node::Part(part)
                }
                Form::Split => {
                    let first = self.nodes.len();
                    self.nodes.extend([Node::Outside; 4]);
                    open.extend((first..).zip(square.quarters()));
                    Node::Split(first)
                }
            };
        }
        leaves
    }

    fn form(&self, derivative: &Derivative<'_>, square: Square) -> Form {
        let tile = derivative.tile;
        if !square.touches(derivative) {
            return Form::Outside;
        }
        if square.half <= LARGEST_CELL * self.side
            && square.radius() <= CELL_REACH * clearance(tile, square.centre)
        {
            return Form::Cell;
        }
        if square.half <= LARGEST_CORNER_CELL * self.side {
            let corners = square.corners();
            let holding = self
                .corners
                .iter()
                .position(|corner| corners.iter().all(|&place| corner.holds(place)));
            if let Some(corner) = holding {
                return Form::Corner(corner);
            }
        }
        if square.half > SMALLEST_CELL {
            Form::Split
        } else {
            Form::Outside
        }
    }

    fn join(&mut self, tile: &Tile, leaves: &[Leaf]) -> Result<(), MapFault> {
        let mut seams = self.seams(tile, leaves);
        seams.sort_by(|left, right| left.outside.total_cmp(&right.outside));
        let Node::Part(first) = self.find(Complex64::ZERO) else {
            return Err(MapFault::Unjoined);
        };
        let cells = self.cells.len();
        let place = |part: Part| match part {
            Part::Cell(cell) => cell,
            Part::Corner(corner) => cells + corner,
        };
        let mut joined = vec![false; cells + self.corners.len()];
        joined[place(first)] = true;
        while let Some((known, part, position)) = seams.iter().find_map(|seam| {
            let [own, other] = seam.parts;
            match (joined[place(own)], joined[place(other)]) {
                (true, false) => Some((own, other, seam.position)),
                (false, true) => Some((other, own, seam.position)),
                (true, true) | (false, false) => None,
            }
        }) {
            let missing = self.part_value(known, position) - self.part_value(part, position);
            match part {
                Part::Cell(cell) => self.cells[cell].coefficients[0] += missing,
                Part::Corner(corner) => self.corners[corner].flat += missing,
            }
            joined[place(part)] = true;
        }
        for node in &mut self.nodes {
            if matches!(node, Node::Part(part) if !joined[place(*part)]) {
                *node = Node::Outside;
            }
        }
        if joined[cells..].iter().all(|&is_joined| is_joined) {
            Ok(())
        } else {
            Err(MapFault::Unjoined)
        }
    }

    fn seams(&self, tile: &Tile, leaves: &[Leaf]) -> Vec<Seam> {
        let mut seams: Vec<Seam> = Vec::new();
        for leaf in leaves {
            let own = seams.len();
            for (position, across) in leaf.square.edge_probes() {
                let Node::Part(other) = self.find(across) else {
                    continue;
                };
                if other == leaf.part {
                    continue;
                }
                let outside = tile
                    .farthest_side(position)
                    .map_or(f64::INFINITY, |(_, distance)| distance);
                let seam = Seam {
                    parts: [leaf.part, other],
                    position,
                    outside,
                };
                match seams[own..].iter_mut().find(|seam| seam.parts[1] == other) {
                    Some(known) if known.outside <= outside => {}
                    Some(known) => *known = seam,
                    None => seams.push(seam),
                }
            }
        }
        seams
    }

    fn part_value(&self, part: Part, position: Complex64) -> Complex64 {
        match part {
            Part::Cell(cell) => self.cells[cell].value(position),
            Part::Corner(corner) => self.corners[corner].value(position),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Seam {
    parts: [Part; 2],
    position: Complex64,
    outside: f64,
}

fn clearance(tile: &Tile, position: Complex64) -> f64 {
    let square = position.norm_sqr();
    if square >= 1.0 - 1e-6 {
        return 0.0;
    }
    let near = tile
        .corners
        .iter()
        .map(|&corner| ((position - corner) / (Complex64::ONE - corner.conj() * position)).norm())
        .fold(1.0, f64::min);
    near * (1.0 - square) / (1.0 + position.norm() * near)
}
