use std::collections::BTreeSet;

use escher_domain::Orientation;
use escher_render::{Location, Paint, PicturePlacement, Renderer, Tile, View};
use glam::{DMat2, DVec2};

use crate::golden_images::{bilinear, image_of, linear_table, mask, masks};
use crate::image_fills::{pixel_at, within_one_step};
use crate::locations::{Kind, SIZE, Tiling, build, centres, plain, solid, tile_of, tilings};

const PICTURE: [u32; 2] = [200, 150];

const POINT_BOUND: f64 = 1.0e-5;

fn middle() -> DVec2 {
    DVec2::splat(f64::from(SIZE) / 2.0)
}

fn crossings(renderer: &Renderer) -> Vec<[DVec2; 2]> {
    const HALVINGS: usize = 20;
    let near = |position: DVec2| position.distance(middle()) < 0.4 * f64::from(SIZE);
    let mut found = Vec::new();
    for first in centres(SIZE, SIZE).filter(|&position| near(position)) {
        for step in [DVec2::X, DVec2::Y] {
            let tile = tile_of(renderer, first);
            let (mut inner, mut outer) = (first, first + step);
            if !near(outer) || tile_of(renderer, outer) == tile {
                continue;
            }
            for _ in 0..HALVINGS {
                let between = f64::midpoint(inner.x, outer.x);
                let between = DVec2::new(between, f64::midpoint(inner.y, outer.y));
                if tile_of(renderer, between) == tile {
                    inner = between;
                } else {
                    outer = between;
                }
            }
            found.push([inner, outer]);
        }
    }
    found
}

struct OnEdge {
    edge: usize,
    fraction: f64,
    distance: f64,
}

fn edge_ends(outline: &[DVec2], edge: usize) -> [DVec2; 2] {
    let count = outline.len();
    [outline[(edge + count - 1) % count], outline[edge]]
}

fn point_on(outline: &[DVec2], edge: usize, fraction: f64) -> DVec2 {
    let [start, end] = edge_ends(outline, edge);
    start.lerp(end, fraction)
}

fn nearest_edge(outline: &[DVec2], point: DVec2) -> OnEdge {
    (0..outline.len())
        .map(|edge| {
            let [start, end] = edge_ends(outline, edge);
            let along = end - start;
            let fraction = ((point - start).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            OnEdge {
                edge,
                fraction,
                distance: point.distance(start.lerp(end, fraction)),
            }
        })
        .min_by(|first, second| first.distance.total_cmp(&second.distance))
        .unwrap_or_else(|| panic!("an outline has no edge"))
}

struct Seen {
    paint: usize,
    at: DVec2,
    tile: Tile,
}

fn located(renderer: &Renderer, position: DVec2) -> Seen {
    let location = renderer
        .locate(position, PICTURE[0], PICTURE[1])
        .unwrap_or_else(|| panic!("nothing at {position}"));
    match (location.picture(), location.tile()) {
        (Some(at), Some(tile)) => Seen {
            paint: index(location.colour()),
            at,
            tile,
        },
        (at, tile) => panic!("{at:?} and {tile:?} at {position}"),
    }
}

fn index(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn outlines(tiling: &Tiling, renderer: &Renderer) -> Vec<Vec<DVec2>> {
    let outline = |paint| renderer.picture_outline(paint, PICTURE[0], PICTURE[1]);
    assert_eq!(outline(tiling.paints()), None, "{}", tiling.name);
    (0..tiling.paints())
        .map(|paint| outline(paint).unwrap_or_else(|| panic!("{} has no outline", tiling.name)))
        .collect()
}

#[test]
fn located_points_on_the_border_of_a_tile_lie_on_the_outline_of_its_picture() {
    for tiling in tilings() {
        let name = &tiling.name;
        let renderer = build(&tiling.domain, plain(tiling.fill(|_| solid([9, 9, 9]))));
        let outlines = outlines(&tiling, &renderer);
        let mut worst = 0.0_f64;
        let mut reached = BTreeSet::new();
        let central = located(&renderer, middle() + DVec2::new(0.3, -0.2));
        let crossings = crossings(&renderer);
        for &position in crossings.iter().flatten() {
            let seen = located(&renderer, position);
            let nearest = nearest_edge(&outlines[seen.paint], seen.at);
            worst = worst.max(nearest.distance);
            if seen.tile == central.tile {
                reached.insert(nearest.edge);
            }
        }
        println!(
            "{name}: {} crossings, largest distance from the outline {worst:e}",
            crossings.len()
        );
        assert!(worst <= POINT_BOUND, "{name}: {worst:e}");
        assert_eq!(reached.len(), outlines[central.paint].len(), "{name}");
    }
}

#[test]
fn an_outline_is_empty_for_a_picture_without_a_side_and_keeps_its_shape_with_the_picture() {
    for tiling in tilings() {
        let renderer = build(&tiling.domain, plain(tiling.fill(|_| solid([9, 9, 9]))));
        for [width, height] in [[0, 5], [5, 0], [0, 0]] {
            assert_eq!(renderer.picture_outline(0, width, height), None);
        }
        let [small, large] = [[4, 3], [4000, 3000]].map(|[width, height]| {
            renderer
                .picture_outline(0, width, height)
                .unwrap_or_else(|| panic!("{} has no outline", tiling.name))
        });
        for (one, other) in small.iter().zip(&large) {
            assert!(one.distance(*other) < 1e-9, "{one} and {other}");
            assert!(one.x.abs() < 2.0 / 3.0 && one.y.abs() < 0.5, "{one}");
        }
    }
}

struct Meeting {
    partner: usize,
    mirrored: bool,
    paint: Option<usize>,
}

fn meeting(tiling: &Tiling, outlines: &[Vec<DVec2>], paint: usize, edge: usize) -> Meeting {
    match &tiling.kind {
        Kind::Basic(_) => {
            let side = &tiling.domain.sides()[edge];
            Meeting {
                partner: side.partner(),
                mirrored: side.orientation() == Orientation::Reversing,
                paint: None,
            }
        }
        Kind::Faces(face, arrangement) => {
            let edges = face
                .edges(arrangement)
                .unwrap_or_else(|error| panic!("{error}"));
            let first: usize = outlines[..paint].iter().map(Vec::len).sum();
            let meeting = edges[first + edge];
            Meeting {
                partner: index(meeting.partner()),
                mirrored: meeting.mirrored(),
                paint: Some(index(meeting.picture())),
            }
        }
    }
}

fn mirrored(renderer: &Renderer, position: DVec2, tile: Tile) -> Option<bool> {
    const STEP: f64 = 0.01;
    let picture = |at| {
        renderer
            .locate(at, PICTURE[0], PICTURE[1])
            .filter(|location| location.tile() == Some(tile))
            .and_then(Location::picture)
    };
    let slope = |step: DVec2| Some(picture(position + step)? - picture(position - step)?);
    let slopes = DMat2::from_cols(slope(DVec2::X * STEP)?, slope(DVec2::Y * STEP)?);
    Some(slopes.determinant() < 0.0)
}

const MASK_SIZE: u32 = 384;

fn mask_pixel(pixels: &[u8], outline: &[DVec2], edge: usize, fraction: f64) -> [u8; 3] {
    let [start, end] = edge_ends(outline, edge);
    let across = (end - start).perp().normalize();
    let inward = across
        * across
            .dot(outline[(edge + 1) % outline.len()] - end)
            .signum();
    let at = point_on(outline, edge, fraction) + inward / 128.0;
    let [column, row] = [at.x, at.y].map(|value| {
        (0..MASK_SIZE)
            .find(|&pixel| f64::from(pixel + 1) > (value + 0.5) * f64::from(MASK_SIZE))
            .unwrap_or_else(|| panic!("{at} is outside the mask"))
    });
    match *pixel_at(pixels, MASK_SIZE, column, row) {
        [red, green, blue] => [red, green, blue],
        _ => panic!("a pixel has another length"),
    }
}

fn mask_images(tiling: &Tiling) -> Vec<Vec<u8>> {
    (0..tiling.paints())
        .map(|paint| match &tiling.kind {
            Kind::Basic(colouring) => mask(
                &masks(&tiling.domain, colouring),
                paint,
                MASK_SIZE,
                MASK_SIZE,
            ),
            Kind::Faces(face, arrangement) => face
                .render_mask(arrangement, paint, MASK_SIZE, MASK_SIZE)
                .unwrap_or_else(|error| panic!("{error}")),
        })
        .collect()
}

fn away_from_mark_ends(fraction: f64) -> bool {
    [0.1..0.18, 0.32..0.42, 0.58..0.68, 0.82..0.9]
        .iter()
        .any(|range| range.contains(&fraction))
}

fn smooth_pixels() -> Vec<u8> {
    let byte = |value: u32, last: u32| u8::try_from(value * 255 / last).unwrap_or(u8::MAX);
    (0..PICTURE[1])
        .flat_map(|row| {
            (0..PICTURE[0]).flat_map(move |column| {
                [
                    byte(column, PICTURE[0] - 1),
                    byte(row, PICTURE[1] - 1),
                    byte(column + row, PICTURE[0] + PICTURE[1]),
                ]
            })
        })
        .collect()
}

struct Seam {
    sides: [DVec2; 2],
    paints: [usize; 2],
    edges: [usize; 2],
    fractions: [f64; 2],
    mirrored: bool,
}

fn seams(tiling: &Tiling, renderer: &Renderer, outlines: &[Vec<DVec2>]) -> Vec<Seam> {
    let name = &tiling.name;
    let mut worst = 0.0_f64;
    let mut seams = Vec::new();
    for [inner, outer] in crossings(renderer) {
        let [first, second] = [inner, outer].map(|position| located(renderer, position));
        let here = nearest_edge(&outlines[first.paint], first.at);
        if !away_from_mark_ends(here.fraction) {
            continue;
        }
        let expected = meeting(tiling, outlines, first.paint, here.edge);
        if let Some(expected) = expected.paint {
            assert_eq!(second.paint, expected, "{name} at {inner}");
        }
        let fraction = if expected.mirrored {
            here.fraction
        } else {
            1.0 - here.fraction
        };
        let across = point_on(&outlines[second.paint], expected.partner, fraction);
        worst = worst.max(across.distance(second.at));
        let deeper = 0.05 * (inner - outer).normalize();
        let handedness = mirrored(renderer, inner + deeper, first.tile).zip(mirrored(
            renderer,
            outer - deeper,
            second.tile,
        ));
        if let Some((one, other)) = handedness {
            assert_eq!(one != other, expected.mirrored, "{name} at {inner}");
        }
        seams.push(Seam {
            sides: [inner, outer],
            paints: [first.paint, second.paint],
            edges: [here.edge, expected.partner],
            fractions: [here.fraction, fraction],
            mirrored: expected.mirrored,
        });
    }
    println!(
        "{name}: {} crossings, largest gap to the partner edge {worst:e}",
        seams.len()
    );
    assert!(worst <= POINT_BOUND, "{name}: {worst:e}");
    assert!(seams.len() >= 20, "{name}: {}", seams.len());
    seams
}

#[test]
fn located_points_on_two_sides_of_an_edge_lie_where_the_masks_join() {
    let mut kinds = [0; 2];
    for tiling in tilings() {
        let renderer = build(&tiling.domain, plain(tiling.fill(|_| solid([9, 9, 9]))));
        let masks = mask_images(&tiling);
        let square: Vec<Vec<DVec2>> = (0..tiling.paints())
            .map(|paint| {
                renderer
                    .picture_outline(paint, 1, 1)
                    .unwrap_or_else(|| panic!("{} has no outline", tiling.name))
            })
            .collect();
        for seam in seams(&tiling, &renderer, &outlines(&tiling, &renderer)) {
            let [first, second] = [0, 1].map(|side| {
                let paint = seam.paints[side];
                mask_pixel(
                    &masks[paint],
                    &square[paint],
                    seam.edges[side],
                    seam.fractions[side],
                )
            });
            assert_eq!(first, second, "{} at {}", tiling.name, seam.sides[0]);
            assert_ne!(first, [255; 3], "{} at {}", tiling.name, seam.sides[0]);
            kinds[usize::from(seam.mirrored)] += 1;
        }
    }
    println!("{kinds:?} crossings to turned and mirrored neighbours");
    assert!(kinds.iter().all(|&count| count >= 100), "{kinds:?}");
}

#[test]
fn a_placed_picture_shows_the_colours_of_the_joined_edges_on_both_sides() {
    const OFFSET: DVec2 = DVec2::new(0.13, -0.07);
    const ANGLE: f64 = 0.5;
    const SCALE: f64 = 2.5;
    const RENDERED: usize = 16;
    let table = linear_table();
    let pixels = smooth_pixels();
    let image = image_of(PICTURE[0], PICTURE[1], &pixels);
    let placement =
        PicturePlacement::new(OFFSET, ANGLE, SCALE).unwrap_or_else(|error| panic!("{error}"));
    let half = DVec2::new(f64::from(PICTURE[0]), f64::from(PICTURE[1])) / 2.0;
    let painted = |point: DVec2| {
        let moved = (point - OFFSET) / SCALE;
        let (sin, cos) = ANGLE.sin_cos();
        let source = DVec2::new(cos * moved.x + sin * moved.y, cos * moved.y - sin * moved.x);
        let source = half + 2.0 * half.min_element() * source;
        bilinear(&pixels, PICTURE[0], PICTURE[1], source, &table)
    };
    for tiling in tilings() {
        let name = &tiling.name;
        let fill = tiling.fill(|_| Paint::Placed {
            image: image.clone(),
            placement,
            backing: None,
        });
        let renderer = build(&tiling.domain, plain(fill.clone()));
        let shown = |position: DVec2| {
            let target = middle() + DVec2::splat(0.5);
            let view = renderer
                .dragged(View::HOME, position, target)
                .unwrap_or_else(|| panic!("{name}: the view does not move to {position}"));
            let mut row = vec![0; 3 * index(SIZE)];
            build(&tiling.domain, plain(fill.clone()).view(view))
                .render_rows(SIZE / 2, &mut row)
                .unwrap_or_else(|error| panic!("{error}"));
            pixel_at(&row, SIZE, SIZE / 2, 0).to_vec()
        };
        let outlines = outlines(&tiling, &renderer);
        let seams = seams(&tiling, &renderer, &outlines);
        for seam in seams.iter().step_by(seams.len().div_ceil(RENDERED)) {
            for side in [0, 1] {
                let outline = &outlines[seam.paints[side]];
                let colour = painted(point_on(outline, seam.edges[side], seam.fractions[side]));
                let pixel = shown(seam.sides[side]);
                assert!(
                    within_one_step(&pixel, colour, &table),
                    "{name} at {}: {pixel:?} is not {colour:?}",
                    seam.sides[side]
                );
            }
        }
    }
}
