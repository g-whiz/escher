use core::ops::Range;
use std::sync::Arc;

use escher_render::{Renderer, Tile};
use glam::DVec2;
use slint::{Rgba8Pixel, SharedPixelBuffer};

const INNER: Rgba8Pixel = Rgba8Pixel {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};
const OUTER: Rgba8Pixel = Rgba8Pixel {
    r: 0,
    g: 95,
    b: 184,
    a: 255,
};
const PIXELS_PER_REACH: usize = 400;

#[derive(Clone, Debug)]
pub(crate) struct Trace {
    pub(crate) place: u64,
    pub(crate) edit: u64,
    pub(crate) seen: Option<Seen>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Target {
    pub(crate) number: u64,
    pub(crate) tile: Tile,
}

#[derive(Clone, Debug)]
pub(crate) struct Seen {
    pub(crate) spot: Spot,
    pub(crate) outline: Outline,
}

#[derive(Clone, Debug)]
pub(crate) struct Spot {
    pub(crate) renderer: Arc<Renderer>,
    pub(crate) at: DVec2,
}

#[derive(Clone, Debug)]
pub(crate) struct Outline {
    pub(crate) pixels: SharedPixelBuffer<Rgba8Pixel>,
    pub(crate) corner: [usize; 2],
}

pub(crate) fn middle_pixel(coverage: &[u8], width: usize) -> Option<[usize; 2]> {
    let covered = || places(coverage, width).filter(|&(_, inside)| inside);
    let (mut count, mut sum) = (0, [0; 2]);
    for ([column, row], _) in covered() {
        count += 1;
        sum = [sum[0] + column, sum[1] + row];
    }
    covered()
        .map(|(place, _)| place)
        .min_by_key(|&[column, row]| {
            let across = (count * column).abs_diff(sum[0]);
            let down = (count * row).abs_diff(sum[1]);
            across
                .saturating_mul(across)
                .saturating_add(down.saturating_mul(down))
        })
}

impl Outline {
    pub(crate) fn around(coverage: &[u8], width: usize) -> Option<Self> {
        let height = coverage.len().checked_div(width)?;
        let reach = (width.min(height) / PIXELS_PER_REACH).clamp(2, 4);
        let (low, high) = extent(coverage, width)?;
        let corner = low.map(|side| side.saturating_sub(reach));
        let end = [
            (high[0] + reach + 1).min(width),
            (high[1] + reach + 1).min(height),
        ];
        let size = [end[0] - corner[0], end[1] - corner[1]];
        let near = |axis: usize, at: usize| {
            at.saturating_sub(reach - 1).max(corner[axis])..(at + reach + 1).min(end[axis])
        };
        let inside = |column: usize, row: usize| {
            column < width && coverage.get(row * width + column) == Some(&1)
        };
        let is_edge = |&[column, row]: &[usize; 2]| {
            let own = inside(column, row);
            let right = column + 1 < width && inside(column + 1, row) != own;
            let below = row + 1 < height && inside(column, row + 1) != own;
            right || below
        };
        let [columns, rows] = size.map(|side| u32::try_from(side).unwrap_or(u32::MAX));
        let mut pixels = SharedPixelBuffer::new(columns, rows);
        let line = pixels.make_mut_slice();
        for edge in cells(corner[0]..end[0], corner[1]..end[1]).filter(is_edge) {
            for [column, row] in cells(near(0, edge[0]), near(1, edge[1])) {
                let index = (row - corner[1]) * size[0] + column - corner[0];
                if let Some(pixel) = line.get_mut(index) {
                    *pixel = if inside(column, row) { INNER } else { OUTER };
                }
            }
        }
        Some(Self { pixels, corner })
    }
}

fn cells(columns: Range<usize>, rows: Range<usize>) -> impl Iterator<Item = [usize; 2]> {
    rows.flat_map(move |row| columns.clone().map(move |column| [column, row]))
}

fn extent(coverage: &[u8], width: usize) -> Option<([usize; 2], [usize; 2])> {
    places(coverage, width)
        .filter(|&(_, inside)| inside)
        .map(|(place, _)| (place, place))
        .reduce(|(low, high), (place, _)| {
            (
                [low[0].min(place[0]), low[1].min(place[1])],
                [high[0].max(place[0]), high[1].max(place[1])],
            )
        })
}

fn places(coverage: &[u8], width: usize) -> impl Iterator<Item = ([usize; 2], bool)> {
    coverage
        .chunks(width.max(1))
        .enumerate()
        .flat_map(|(row, line)| {
            line.iter()
                .enumerate()
                .map(move |(column, &inside)| ([column, row], inside == 1))
        })
}

#[cfg(test)]
mod tests {
    use super::{INNER, OUTER, Outline, middle_pixel};

    fn coverage(inside: impl Fn(usize, usize) -> bool) -> Vec<u8> {
        (0..30 * 20)
            .map(|index| u8::from(inside(index % 30, index / 30)))
            .collect()
    }

    #[test]
    fn outline_is_light_inside_the_tile_and_dark_outside_and_leaves_the_rest_clear() {
        let square = coverage(|column, row| (10..20).contains(&column) && (5..15).contains(&row));
        let outline = Outline::around(&square, 30).expect("the tile has pixels");
        assert_eq!(outline.corner, [8, 3]);
        assert_eq!((outline.pixels.width(), outline.pixels.height()), (14, 14));
        let row: Vec<_> = outline
            .pixels
            .as_slice()
            .iter()
            .skip(7 * 14)
            .take(14)
            .collect();
        for (column, pixel) in row.into_iter().enumerate() {
            match column {
                0 | 1 | 12 | 13 => assert_eq!(*pixel, OUTER),
                2 | 3 | 10 | 11 => assert_eq!(*pixel, INNER),
                _ => assert_eq!(pixel.a, 0),
            }
        }
        assert_eq!(middle_pixel(&square, 30), Some([14, 9]));
    }

    #[test]
    fn outline_has_no_line_along_the_edge_of_the_canvas_and_none_without_a_tile() {
        let all = Outline::around(&coverage(|_, _| true), 30).expect("the tile has pixels");
        assert!(all.pixels.as_slice().iter().all(|pixel| pixel.a == 0));
        let none = coverage(|_, _| false);
        assert!(Outline::around(&none, 30).is_none());
        assert_eq!(middle_pixel(&none, 30), None);
    }

    #[test]
    fn middle_pixel_lies_in_a_tile_with_a_gap_at_its_middle() {
        let ring = coverage(|column, row| column.abs_diff(15).max(row.abs_diff(10)) == 5);
        let [column, row] = middle_pixel(&ring, 30).expect("the tile has pixels");
        assert_eq!(ring.get(row * 30 + column), Some(&1));
    }
}
