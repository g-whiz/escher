use core::f64::consts::{FRAC_PI_2, PI};

use escher_render::{Colour, ErrorKind, Image, Paint, PicturePlacement};
use glam::DVec2;

use crate::golden_images::{REGULAR, image_of, renderer};
use crate::image_fills::pixel_at;
use crate::locations::{BACKGROUND, SIZE, Tiling, centres, plain, tilings};

const BACKING: [u8; 3] = [90, 60, 200];

const GROUND: [u8; 3] = [240, 220, 120];

fn colour([red, green, blue]: [u8; 3]) -> Colour {
    Colour::from_srgb8(red, green, blue)
}

fn test_image(size: [u32; 2], pixel: impl Fn(DVec2) -> [u8; 3]) -> Image {
    let pixels: Vec<u8> = centres(size[0], size[1]).flat_map(pixel).collect();
    image_of(size[0], size[1], &pixels)
}

fn placement(offset: DVec2, angle: f64, scale: f64) -> PicturePlacement {
    PicturePlacement::new(offset, angle, scale).unwrap_or_else(|error| panic!("{error}"))
}

fn placed(image: &Image, placement: PicturePlacement) -> Paint {
    Paint::Placed {
        image: image.clone(),
        placement,
        backing: Some(colour(BACKING)),
    }
}

fn render(tiling: &Tiling, paint: &Paint, background: [u8; 3]) -> Vec<u8> {
    let options = plain(tiling.fill(|_| paint.clone()))
        .background(colour(background))
        .build()
        .unwrap_or_else(|error| panic!("{}: {error}", tiling.name));
    renderer(&tiling.domain, options).render().0
}

fn assert_same(name: &str, first: &[u8], second: &[u8]) -> usize {
    let mut differing = 0;
    for (one, other) in first.iter().zip(second) {
        assert!(one.abs_diff(*other) <= 1, "{name}: {one} and {other}");
        differing += usize::from(one != other);
    }
    assert_eq!(first.len(), second.len(), "{name}");
    differing
}

fn pattern(position: DVec2) -> [u8; 3] {
    let centre = position - DVec2::new(128.0, 128.0);
    if centre.abs().max_element() > 108.0 {
        BACKING
    } else if centre.distance(DVec2::new(35.0, -40.0)) < 25.0 {
        [200, 30, 40]
    } else if centre.x + centre.y > 20.0 {
        [20, 120, 60]
    } else {
        GROUND
    }
}

const TEXELS: u32 = 256;

#[test]
fn default_placement_shows_the_picture_where_an_image_paint_shows_it() {
    let image = test_image([TEXELS, TEXELS], pattern);
    let wide = test_image([300, 180], |at| pattern(at * 0.8));
    let (mut bytes, mut differing) = (0, 0);
    for tiling in tilings() {
        for picture in [&image, &wide] {
            let moved = render(
                &tiling,
                &placed(picture, PicturePlacement::default()),
                BACKGROUND,
            );
            let fixed = render(&tiling, &Paint::Image(picture.clone()), BACKGROUND);
            differing += assert_same(&tiling.name, &moved, &fixed);
            bytes += moved.len();
        }
    }
    println!("{differing} of {bytes} bytes differ, each by one step");
}

#[test]
fn quarter_turns_and_shifts_by_whole_texels_equal_a_picture_whose_texels_were_moved() {
    let image = test_image([TEXELS, TEXELS], pattern);
    let half = DVec2::splat(f64::from(TEXELS) / 2.0);
    let clockwise = |at: DVec2| DVec2::new(-at.y, at.x);
    let back = |at: DVec2, turns: u32| (0..4 - turns).fold(at, |at, _| clockwise(at));
    let shift = DVec2::new(13.0, -7.0);
    let moves: Vec<(u32, DVec2, Image)> = [(1, DVec2::ZERO), (0, shift), (2, shift), (3, shift)]
        .into_iter()
        .map(|(turns, shift)| {
            let moved = test_image([TEXELS, TEXELS], |at| {
                pattern(half + back(at - half - shift, turns))
            });
            (turns, shift, moved)
        })
        .collect();
    let (mut compared, mut differing) = (0, 0);
    for tiling in tilings() {
        for (turns, shift, moved) in &moves {
            let placement = placement(
                *shift / f64::from(TEXELS),
                f64::from(*turns) * FRAC_PI_2,
                1.0,
            );
            let first = render(&tiling, &placed(&image, placement), BACKGROUND);
            let second = render(&tiling, &Paint::Image(moved.clone()), BACKGROUND);
            let name = format!(
                "{} turned {turns} times and shifted by {shift}",
                tiling.name
            );
            differing += assert_same(&name, &first, &second);
            compared += 1;
        }
    }
    println!("{compared} pairs of images, {differing} bytes differ by one step");
}

const DISCS: [(DVec2, f64, [u8; 3]); 2] = [
    (DVec2::new(0.21, -0.13), 0.12, [200, 30, 40]),
    (DVec2::new(-0.16, 0.22), 0.09, [20, 120, 60]),
];

#[test]
fn a_placed_picture_lies_where_its_placement_scales_turns_and_shifts_it() {
    const PICTURE: [u32; 2] = [320, 240];
    const CLEARANCE: f64 = 2.0 / 240.0;
    let size = DVec2::new(320.0, 240.0);
    let image = test_image(PICTURE, |at| {
        let at = (at - size / 2.0) / size.min_element();
        DISCS
            .iter()
            .find(|(centre, radius, _)| at.distance(*centre) < *radius)
            .map_or(GROUND, |&(_, _, colour)| colour)
    });
    let half = size / 2.0 / size.min_element();
    let mut totals = [0_usize; 4];
    for tiling in tilings() {
        for (offset, angle, scale) in [
            (DVec2::new(0.11, 0.06), 0.4, 0.7),
            (DVec2::new(-0.2, 0.15), 2.5, 1.6),
            (DVec2::new(0.05, -0.3), -1.1 - 6.0 * PI, 0.35),
            (DVec2::new(1.4, -2.2), 0.9, 7.0),
        ] {
            let paint = placed(&image, placement(offset, angle, scale));
            let options = plain(tiling.fill(|_| paint.clone()))
                .build()
                .unwrap_or_else(|error| panic!("{error}"));
            let renderer = renderer(&tiling.domain, options);
            let (pixels, _) = renderer.render();
            let (sin, cos) = angle.sin_cos();
            let right = DVec2::new(cos, sin);
            let down = DVec2::new(-sin, cos);
            let forward = |at: DVec2| offset + scale * (at.x * right + at.y * down);
            for (position, pixel) in centres(SIZE, SIZE).zip(pixels.as_chunks::<3>().0) {
                let Some(shown) = renderer
                    .locate(position, PICTURE[0], PICTURE[1])
                    .and_then(escher_render::Location::picture)
                else {
                    continue;
                };
                let from_edge = |axis: DVec2, reach: f64| {
                    let along = (shown - forward(DVec2::ZERO)).dot(axis) / scale;
                    reach - along.abs()
                };
                let inside = from_edge(right, half.x).min(from_edge(down, half.y));
                let mut margin = inside.abs();
                let mut expected = if inside > 0.0 {
                    (0, GROUND)
                } else {
                    (3, BACKING)
                };
                for (kind, (centre, radius, colour)) in (1..).zip(DISCS) {
                    let within = radius - shown.distance(forward(centre)) / scale;
                    margin = margin.min(within.abs());
                    if inside > 0.0 && within > 0.0 {
                        expected = (kind, colour);
                    }
                }
                if margin < CLEARANCE {
                    continue;
                }
                assert_eq!(
                    *pixel, expected.1,
                    "{} at {position} with {offset}, {angle}, {scale}",
                    tiling.name
                );
                totals[expected.0] += 1;
            }
        }
    }
    println!("pixels of the ground, the discs, and the backing: {totals:?}");
    assert!(totals.iter().all(|&count| count > 4000), "{totals:?}");
}

fn translucent(size: u32) -> Image {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = (0..size * size)
        .flat_map(|index| {
            let alpha = u8::try_from(index % size * 255 / (size - 1)).unwrap_or(u8::MAX);
            [220, 40, 90, alpha]
        })
        .collect();
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer
                .write_image_data(&data)
                .and_then(|()| writer.finish())
        })
        .unwrap_or_else(|error| panic!("{error}"));
    Image::decode_png(file.as_slice()).unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn backing_shows_through_the_picture_on_the_tiles_and_leaves_the_background_outside_them() {
    let image = translucent(64);
    let small = PicturePlacement::new(DVec2::new(0.1, 0.0), 0.3, 0.6)
        .unwrap_or_else(|error| panic!("{error}"));
    for tiling in [
        Tiling::basic("*732", "2a"),
        Tiling::basic("*632", "4a"),
        Tiling::faces("*732", REGULAR, 1),
    ] {
        let middle = f64::from(SIZE) / 2.0;
        for placement in [PicturePlacement::default(), small] {
            let paint = |backing| Paint::Placed {
                image: image.clone(),
                placement,
                backing,
            };
            let backed = render(&tiling, &paint(Some(colour(BACKING))), BACKGROUND);
            let over = render(&tiling, &paint(None), BACKING);
            let white = render(&tiling, &paint(None), BACKGROUND);
            assert_ne!(backed, white, "{}", tiling.name);
            let mut outside = 0;
            for row in 0..SIZE {
                for column in 0..SIZE {
                    let [backed, over] =
                        [&backed, &over].map(|pixels| pixel_at(pixels, SIZE, column, row));
                    let [across, down] = [column, row].map(|at| f64::from(at) + 0.5 - middle);
                    let radius = across.hypot(down) / (0.9375 * middle);
                    if tiling.name.starts_with("*732") && radius > 1.02 {
                        assert_eq!(backed, BACKGROUND, "{}", tiling.name);
                        assert_eq!(over, BACKING, "{}", tiling.name);
                        outside += 1;
                    } else if radius < 0.98 {
                        assert_eq!(backed, over, "{}", tiling.name);
                    }
                }
            }
            assert_eq!(outside > 0, tiling.name.starts_with("*732"));
        }
    }
}

#[test]
fn placement_accepts_its_limits_and_refuses_the_first_value_beyond_them() {
    let (low, high) = (0.05_f64, 20.0_f64);
    for (offset, angle, scale) in [
        (DVec2::new(-10.0, 10.0), -1.0e300, low),
        (DVec2::new(10.0, -10.0), 7.0, high),
    ] {
        let accepted = placement(offset, angle, scale);
        assert_eq!(accepted.offset(), offset);
        assert_eq!(accepted.angle().to_bits(), angle.to_bits());
        assert_eq!(accepted.scale().to_bits(), scale.to_bits());
    }
    let beyond = 10.0_f64.next_up();
    for (offset, angle, scale, text) in [
        (
            DVec2::new(beyond, f64::NAN),
            f64::NAN,
            0.0,
            "the offset 10.000000000000002 is not between -10 and 10",
        ),
        (
            DVec2::new(0.0, -beyond),
            0.0,
            1.0,
            "the offset -10.000000000000002 is not between -10 and 10",
        ),
        (
            DVec2::new(0.0, f64::NAN),
            0.0,
            1.0,
            "the offset NaN is not between -10 and 10",
        ),
        (DVec2::ZERO, f64::NAN, 0.0, "the angle NaN is not finite"),
        (
            DVec2::ZERO,
            f64::INFINITY,
            1.0,
            "the angle inf is not finite",
        ),
        (
            DVec2::ZERO,
            0.0,
            low.next_down(),
            "the scale 0.049999999999999996 is not between 0.05 and 20",
        ),
        (
            DVec2::ZERO,
            0.0,
            high.next_up(),
            "the scale 20.000000000000004 is not between 0.05 and 20",
        ),
        (
            DVec2::ZERO,
            0.0,
            f64::NAN,
            "the scale NaN is not between 0.05 and 20",
        ),
    ] {
        match PicturePlacement::new(offset, angle, scale) {
            Ok(accepted) => panic!("{accepted:?} is accepted"),
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::InvalidOption);
                assert_eq!(
                    error.to_string(),
                    format!("cannot build picture placement: {text}")
                );
            }
        }
    }
}
