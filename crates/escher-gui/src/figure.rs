use escher_render::{Colour, Image, Paint, PicturePlacement, WholeFaceFill};
use glam::DVec2;

use crate::source::mean;
use crate::symmetry::explained;

const SIDE: u32 = 48;
const MIDDLE_GREY: u32 = 0x80;
const REACH: f64 = 0.95;
const BARS: [[f64; 4]; 3] = [
    [-0.55, -0.85, -0.13, 0.85],
    [-0.55, -0.85, 0.6, -0.45],
    [-0.55, -0.15, 0.4, 0.23],
];

pub(crate) fn with_figures(
    polygons: &WholeFaceFill,
    colours: &[Colour],
) -> Result<Vec<Paint>, String> {
    (0..)
        .zip(colours)
        .map(|(picture, &colour)| {
            let outline = polygons.picture_outline(picture, SIDE, SIDE);
            let placement = outline.and_then(|outline| inside(&outline));
            Ok(Paint::Placed {
                image: figure(colour)?,
                placement: placement.ok_or("A polygon has no place for the letter.")?,
                backing: Some(colour),
            })
        })
        .collect()
}

fn inside(outline: &[DVec2]) -> Option<PicturePlacement> {
    let middle = mean(outline);
    let ends = outline.iter().cycle().skip(1);
    let distances = outline
        .iter()
        .zip(ends)
        .map(|(start, end)| middle.distance((start + end) / 2.0));
    let radius = distances.fold(f64::INFINITY, f64::min);
    PicturePlacement::nearest(middle, 0.0, 2.0 * REACH * radius)
}

fn figure(colour: Colour) -> Result<Image, String> {
    let ground = colour.to_srgb8();
    let [red, green, blue] = ground.map(u32::from);
    let ink = if 3 * red + 6 * green + blue > 10 * MIDDLE_GREY {
        [0x10; 3]
    } else {
        [0xff; 3]
    };
    let at = |texel: u32| (2.0 * f64::from(texel) + 1.0) / f64::from(SIDE) - 1.0;
    let texels: Vec<u8> = (0..SIDE)
        .flat_map(|row| (0..SIDE).map(move |column| (at(column), at(row))))
        .flat_map(|(x, y)| {
            let [red, green, blue] = if is_inked(x, y) { ink } else { ground };
            [red, green, blue, u8::MAX]
        })
        .collect();
    Image::from_rgba8(SIDE, SIDE, &texels).map_err(|error| explained(&error))
}

fn is_inked(x: f64, y: f64) -> bool {
    BARS.iter()
        .any(|&[left, top, right, bottom]| (left..right).contains(&x) && (top..bottom).contains(&y))
}

#[cfg(test)]
mod tests {
    use escher_render::Colour;
    use glam::DVec2;

    use super::{SIDE, figure, inside};

    #[test]
    fn figure_differs_from_itself_turned_and_mirrored_and_stands_out() {
        let side = usize::try_from(SIDE).expect("the side is small");
        for (colour, ink) in [([240, 230, 90], 0x10), ([90, 30, 110], 0xff)] {
            let [red, green, blue] = colour;
            let image = figure(Colour::from_srgb8(red, green, blue)).expect("it is drawn");
            let texels = image.texels().as_chunks::<4>().0;
            let at = |x: usize, y: usize| texels[y * side + x] == [ink, ink, ink, 255];
            let end = side - 1;
            let differs = |other: &dyn Fn(usize, usize) -> (usize, usize)| {
                (0..side * side).any(|texel| {
                    let (x, y) = (texel % side, texel / side);
                    let (turned_x, turned_y) = other(x, y);
                    at(x, y) != at(turned_x, turned_y)
                })
            };
            assert!(differs(&|x, y| (y, end - x)));
            assert!(differs(&|x, y| (end - x, end - y)));
            assert!(differs(&|x, y| (end - x, y)));
            assert!(differs(&|x, y| (x, end - y)));
            assert!(differs(&|x, y| (y, x)));
            assert!(differs(&|x, y| (end - y, end - x)));
        }
    }

    #[test]
    fn figure_lies_in_the_circle_that_touches_the_edges() {
        let triangle = [(-0.4, 0.3), (0.4, 0.3), (0.0, -0.4)].map(DVec2::from);
        let placement = inside(&triangle).expect("the polygon has an inside");
        assert!(placement.offset().distance(DVec2::new(0.0, 0.2 / 3.0)) < 1.0e-12);
        assert!(placement.scale() < 2.0 * (0.3 - 0.2 / 3.0));
        assert!(placement.scale() > 0.4);
    }
}
