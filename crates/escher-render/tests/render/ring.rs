use core::f64::consts::{FRAC_PI_2, PI, TAU};
use core::num::NonZeroU8;

use escher_domain::FundamentalDomain;
use escher_group::Colouring;
use escher_reference::{
    Reference, Vector, add, cross, difference, div, dot, form, int, mul, normalize, num, scale,
    sqrt, squared_modulus, sub, vector,
};
use escher_render::{
    BorderUnit, Colour, ErrorKind, Fill, HyperbolicModel, Renderer, Ring, View, WythoffFill,
};
use glam::{DMat2, DVec2, DVec3};

use crate::golden_images::{
    ALLOWED_PIXELS, DUAL, REGULAR, domain_with_settings, golden_colouring, reference_walls,
    renderer, wythoff,
};
use crate::locations::{BACKGROUND, Tiling, build, centres, plain, solid};
use crate::reference::{fold_exact, from_disk_exact};

const RIM: f64 = 15.0 / 16.0;

fn ring_model(side: Option<u32>, repeats: Option<u8>) -> HyperbolicModel {
    HyperbolicModel::Ring {
        side,
        repeats: repeats.and_then(NonZeroU8::new),
    }
}

fn ring_of(renderer: &Renderer) -> Ring {
    renderer
        .ring()
        .unwrap_or_else(|| panic!("the renderer has no ring"))
}

fn hole(ring: Ring) -> f64 {
    (-2.0 * PI * PI / (f64::from(ring.repeats().get()) * ring.closing_length())).exp()
}

fn from_middle(position: DVec2, size: u32) -> DVec2 {
    let half = f64::from(size) / 2.0;
    DVec2::new(position.x - half, half - position.y) / (half * RIM)
}

fn tilings() -> Vec<Tiling> {
    vec![
        Tiling::basic("*732", "2a"),
        Tiling::basic("*732", "8a"),
        Tiling::basic("*642", "4a"),
        Tiling::basic("*433", "6c"),
        Tiling::basic("*(100)32", "2a"),
        Tiling::basic("*3333", "5c"),
        Tiling::basic("*22222", "4a"),
        Tiling::basic("732", "7a"),
        Tiling::basic("642", "5a"),
        Tiling::basic("3333", "4b"),
        Tiling::faces("*732", REGULAR, 1),
        Tiling::faces("*732", DUAL, 3),
        Tiling::faces("*642", [true, true, true], 1),
    ]
}

fn colour_paint(index: u32) -> escher_render::Paint {
    let index = u8::try_from(index % 200).unwrap_or(u8::MAX);
    solid([30 + index, 220 - index, 90])
}

const REFERENCE_SIDE: u32 = 32;

fn compared_with_the_unbroken_line(
    reference: &mut Reference,
    tiling: &Tiling,
    colouring: &Colouring,
    renderer: &Renderer,
) -> [usize; 2] {
    const DEEPEST: f64 = 0.9;
    const BESIDE_THE_MIRRORS: DVec2 = DVec2::new(0.137, 0.071);
    let (name, domain) = (&tiling.name, &tiling.domain);
    let ring = ring_of(renderer);
    let repeats = u32::from(ring.repeats().get());
    let side = usize::try_from(ring.side()).unwrap_or(usize::MAX);
    let vertices = domain.vertices();
    let normal = vector(domain.sides()[side].normal().to_array());
    let first = vertices[(side + vertices.len() - 1) % vertices.len()];
    let first = vector(first.to_array());
    let on_line = normalize(&difference(&first, &scale(&form(&first, &normal), &normal)));
    let mut along = cross(&normal, &on_line);
    along[2] = sub(&int(0), &along[2]);
    let walls = reference_walls(domain);
    let turn = mul(
        &int(repeats),
        &div(&num(ring.closing_length()), &reference.pi()),
    );
    let (mut compared, mut differing) = (0, 0);
    for centre in centres(REFERENCE_SIDE, REFERENCE_SIDE) {
        let position = centre + BESIDE_THE_MIRRORS;
        let at = from_middle(position, REFERENCE_SIDE);
        let across =
            -f64::from(repeats) * ring.closing_length() / (PI * PI) * at.length().ln() - 1.0;
        let Some(location) = renderer.locate(position, 1, 1) else {
            assert!(across.abs() >= 1.0 - 1.0e-9, "{name} {position}");
            continue;
        };
        assert!(across.abs() < 1.0 + 1.0e-9, "{name} {position}");
        if across.abs() > DEEPEST {
            continue;
        }
        let [x, y] = at.to_array().map(num);
        let radius = sqrt(&squared_modulus(&[x.clone(), y.clone()]));
        let half_angle = reference.atan(&div(&sub(&int(0), &x), &add(&radius, &y)));
        let unit = div(&int(2), &reference.pi());
        let band = [
            mul(&unit, &mul(&turn, &half_angle)),
            sub(
                &mul(
                    &sub(&int(0), &reference.ln(&radius)),
                    &div(&turn, &reference.pi()),
                ),
                &int(1),
            ),
        ];
        let [first, second] = reference.band_to_disk(&band);
        let local = from_disk_exact(&first, &second);
        let point: Vector = [0, 1, 2].map(|row| {
            dot(
                &[
                    along[row].clone(),
                    normal[row].clone(),
                    on_line[row].clone(),
                ],
                &local,
            )
        });
        let folded = fold_exact(&walls, point, 1500);
        assert!(folded.converged, "{name} {position}");
        let sides: Vec<u8> = folded
            .sides
            .iter()
            .map(|&side| u8::try_from(side).unwrap_or(u8::MAX))
            .collect();
        compared += 1;
        differing += usize::from(colouring.colour_of(&sides) != Some(location.colour()));
    }
    [compared, differing]
}

#[test]
fn colour_of_each_position_is_that_of_the_unbroken_line_in_the_reference_for_every_side() {
    const LONGEST: f64 = 22.0;
    let mut reference = Reference::new();
    let mut others = 0;
    for (signature, id, repeats) in [
        ("*732", "2a", 3),
        ("*732", "8a", 2),
        ("*642", "4a", 3),
        ("*433", "6c", 1),
        ("*(100)32", "2a", 2),
        ("*3333", "5c", 1),
        ("642", "5a", 3),
        ("3333", "4b", 1),
    ] {
        let tiling = Tiling::basic(signature, id);
        let colouring = golden_colouring(&tiling.domain, id);
        let options = |side| {
            plain(tiling.fill(colour_paint))
                .size(REFERENCE_SIDE, REFERENCE_SIDE)
                .model(ring_model(side, Some(repeats)))
                .build()
                .unwrap_or_else(|error| panic!("{error}"))
        };
        let automatic = ring_of(&renderer(&tiling.domain, options(None))).side();
        for side in (0..).take(tiling.domain.sides().len()) {
            let Ok(renderer) = Renderer::new(&tiling.domain, options(Some(side))) else {
                assert_ne!(side, automatic, "{signature}");
                continue;
            };
            let ring = ring_of(&renderer);
            assert_eq!(ring.side(), side, "{signature}");
            if f64::from(repeats) * ring.closing_length() > LONGEST {
                assert_ne!(side, automatic, "{signature}");
                continue;
            }
            let [compared, differing] =
                compared_with_the_unbroken_line(&mut reference, &tiling, &colouring, &renderer);
            println!(
                "{signature} {id}, side {side}, {repeats} repeats: {compared} positions, {differing} differ"
            );
            assert!(compared > 300, "{signature}: {compared}");
            assert!(differing <= 2, "{signature}: {differing}");
            others += u32::from(side != automatic);
        }
    }
    println!("{others} rings around a side that is not the automatic one");
    assert!(others >= 8, "{others}");
}

#[test]
fn turn_by_one_repeat_keeps_the_tiles_the_colours_and_the_pictures() {
    const SIDE: u32 = 160;
    for tiling in tilings() {
        let fills = [
            tiling.fill(colour_paint),
            tiling.fill(|index| {
                let pixels: Vec<u8> = (0..64 * 64_u32)
                    .flat_map(|at| {
                        [at % 64 * 4, at / 64 * 4, 40 * (index % 6)]
                            .map(|byte| u8::try_from(byte).unwrap_or(u8::MAX))
                    })
                    .collect();
                escher_render::Paint::Image(crate::golden_images::image_of(64, 64, &pixels))
            }),
        ];
        for (kind, fill) in ["colours", "pictures"].into_iter().zip(fills) {
            let renderer = build(
                &tiling.domain,
                plain(fill)
                    .size(SIDE, SIDE)
                    .border_width(1.0)
                    .model(ring_model(None, Some(4))),
            );
            let (pixels, stats) = renderer.render();
            assert_eq!(stats.unconverged(), 0, "{}", tiling.name);
            let side = usize::try_from(SIDE).unwrap_or(usize::MAX);
            let pixels = pixels.as_chunks::<3>().0;
            let mut differing = 0;
            for row in 0..side {
                for column in 0..side {
                    let first = pixels[row * side + column];
                    let second = pixels[(side - 1 - column) * side + row];
                    let near = first.iter().zip(second).all(|(&a, b)| a.abs_diff(b) <= 1);
                    differing += usize::from(!near);
                }
            }
            println!(
                "{} {kind}: {differing} pixels differ after a quarter turn",
                tiling.name
            );
            assert!(
                differing <= ALLOWED_PIXELS,
                "{} {kind}: {differing}",
                tiling.name
            );
        }
    }
}

#[test]
fn tile_covers_the_same_part_of_every_repeat() {
    const SIDE: u32 = 160;
    let side = usize::try_from(SIDE).unwrap_or(usize::MAX);
    for tiling in tilings() {
        let renderer = build(
            &tiling.domain,
            plain(tiling.fill(colour_paint))
                .size(SIDE, SIDE)
                .model(ring_model(None, Some(4))),
        );
        let ring = ring_of(&renderer);
        for angle in [0.1_f64, 0.7, 1.4] {
            let at = DVec2::new(angle.cos(), -angle.sin()) * hole(ring).sqrt() * RIM;
            let position = (at + DVec2::ONE) * f64::from(SIDE) / 2.0;
            let tile = renderer
                .locate(position, 1, 1)
                .and_then(escher_render::Location::tile)
                .unwrap_or_else(|| panic!("{}: no tile", tiling.name));
            let mut coverage = vec![0; side * side];
            renderer
                .tile_rows(tile, 0, &mut coverage)
                .unwrap_or_else(|error| panic!("{error}"));
            let covered = coverage.iter().copied().map(u32::from).sum::<u32>();
            let differing = (0..side * side)
                .filter(|&at| {
                    let (row, column) = (at / side, at % side);
                    coverage[at] != coverage[(side - 1 - column) * side + row]
                })
                .count();
            assert!(covered >= 4, "{}: {covered}", tiling.name);
            assert!(
                differing <= ALLOWED_PIXELS,
                "{}: {differing} of {covered}",
                tiling.name
            );
        }
    }
}

#[test]
fn tile_of_the_disk_is_the_tile_at_the_same_place_of_the_ring() {
    const SIDE: u32 = 200;
    for tiling in [
        Tiling::basic("*732", "8a"),
        Tiling::basic("*433", "6c"),
        Tiling::basic("642", "5a"),
    ] {
        let renderer_with = |model| {
            build(
                &tiling.domain,
                plain(tiling.fill(colour_paint))
                    .size(SIDE, SIDE)
                    .model(model),
            )
        };
        let disk = renderer_with(HyperbolicModel::Disk);
        let ring = renderer_with(ring_model(None, None));
        let mut found = 0;
        for offset in 0..12 {
            let angle = TAU * f64::from(offset) / 12.0 + 0.1;
            let position = DVec2::splat(100.0) + DVec2::from_angle(angle) * 25.0;
            let location = disk
                .locate(position, 1, 1)
                .unwrap_or_else(|| panic!("{}: nothing at {position}", tiling.name));
            let tile = location
                .tile()
                .unwrap_or_else(|| panic!("{}: no tile at {position}", tiling.name));
            let mut coverage = vec![0; 40_000];
            ring.tile_rows(tile, 0, &mut coverage)
                .unwrap_or_else(|error| panic!("{error}"));
            for (at, _) in centres(SIDE, SIDE)
                .zip(&coverage)
                .filter(|&(_, &inside)| inside == 1)
            {
                let shown = ring.locate(at, 1, 1).map(escher_render::Location::colour);
                assert_eq!(shown, Some(location.colour()), "{} {at}", tiling.name);
                found += 1;
            }
        }
        println!("{}: {found} pixels", tiling.name);
        assert!(found > 200, "{}: {found}", tiling.name);
    }
}

#[test]
fn ring_shows_the_pictures_of_a_rotation_domain_without_a_mirror_image() {
    for signature in ["732", "642", "3333", "22222"] {
        let domain = domain_with_settings(signature, &[]);
        let renderer = build(
            &domain,
            plain(Fill::One(Colour::WHITE))
                .size(400, 400)
                .model(ring_model(None, None)),
        );
        let ring = ring_of(&renderer);
        let beside_middle = 1.05 * hole(ring).sqrt() * RIM * 200.0;
        let mut turned = 0;
        for step in 0..60 {
            let at = DVec2::splat(200.0)
                + DVec2::from_angle(TAU * f64::from(step) / 60.0) * beside_middle;
            let picture = |offset: DVec2| {
                renderer
                    .locate(at + offset, 1, 1)
                    .map(|location| (location.picture(), location.tile()))
            };
            let (
                Some((Some(here), tile)),
                Some((Some(right), right_tile)),
                Some((Some(down), down_tile)),
            ) = (
                picture(DVec2::ZERO),
                picture(DVec2::X * 1.0e-3),
                picture(DVec2::Y * 1.0e-3),
            )
            else {
                continue;
            };
            if tile != right_tile || tile != down_tile {
                continue;
            }
            let determinant = DMat2::from_cols(right - here, down - here).determinant();
            assert!(determinant > 0.0, "{signature} at {at}: {determinant}");
            turned += 1;
        }
        assert!(turned > 40, "{signature}: {turned}");
    }
}

#[test]
fn ring_fills_the_circle_of_the_disk_up_to_a_hole_of_the_stated_radius() {
    let domain = domain_with_settings("*732", &[]);
    for repeats in [None, Some(1), Some(3), Some(20), Some(255)] {
        for zoom in [1.0, 1.5] {
            let view = View::new(DVec3::Z, 0.3, zoom).unwrap_or_else(|error| panic!("{error}"));
            let renderer = build(
                &domain,
                plain(Fill::One(Colour::BLACK))
                    .size(400, 300)
                    .view(view)
                    .model(ring_model(None, repeats)),
            );
            let hole = hole(ring_of(&renderer));
            for step in 0..32 {
                let direction = DVec2::from_angle(TAU * f64::from(step) / 32.0);
                for (radius, inside) in [
                    (hole * (1.0 - 1.0e-6), false),
                    (hole + 1.0e-6 * (1.0 - hole), true),
                    (1.0 - 1.0e-6 * (1.0 - hole), true),
                    (1.0 + 1.0e-6, false),
                ] {
                    let at = DVec2::new(200.0, 150.0) + direction * radius * 150.0 * RIM * zoom;
                    assert_eq!(
                        renderer.shows(view, at),
                        inside,
                        "{repeats:?} {zoom} {radius}"
                    );
                    assert_eq!(
                        renderer.locate(at, 1, 1).is_some(),
                        inside,
                        "{repeats:?} {zoom} {radius}"
                    );
                }
            }
        }
    }
    let renderer = build(
        &domain,
        plain(Fill::One(Colour::BLACK))
            .size(65, 65)
            .model(ring_model(None, Some(7))),
    );
    let (pixels, stats) = renderer.render();
    let blank = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|&&pixel| pixel == BACKGROUND)
        .count();
    assert_eq!(stats.outside(), u64::try_from(blank).unwrap_or(u64::MAX));
    assert_eq!(pixels[3 * (32 * 65 + 32)], 255);
}

#[test]
fn turned_and_magnified_ring_shows_the_home_ring_at_the_moved_position() {
    const TURN: f64 = 0.4;
    const ZOOM: f64 = 1.7;
    let tiling = Tiling::basic("*732", "8a");
    let builder = || {
        plain(tiling.fill(colour_paint))
            .size(400, 400)
            .model(ring_model(None, None))
    };
    let view = View::new(DVec3::Z, TURN, ZOOM).unwrap_or_else(|error| panic!("{error}"));
    let home = build(&tiling.domain, builder());
    let moved = build(&tiling.domain, builder().view(view));
    let middle = DVec2::splat(200.0);
    let mut shown = 0;
    for position in centres(40, 40).map(|at| at * 10.0) {
        let turned = DVec2::from_angle(-TURN).rotate(position - middle) * ZOOM + middle;
        let [first, second] = [home.locate(position, 1, 1), moved.locate(turned, 1, 1)];
        assert_eq!(first.is_some(), second.is_some(), "{position}");
        let (Some(first), Some(second)) = (first, second) else {
            continue;
        };
        assert_eq!(first.colour(), second.colour(), "{position}");
        assert_eq!(first.tile(), second.tile(), "{position}");
        shown += 1;
    }
    assert!(shown > 800, "{shown}");
}

#[test]
fn colours_and_pictures_repeat_first_after_the_closing_length() {
    for (tiling, side, repeats, lengths) in [
        (Tiling::basic("*732", "8a"), 0, 2, 3),
        (Tiling::basic("*642", "4a"), 2, 7, 2),
        (Tiling::basic("*3333", "5c"), 0, 1, 3),
        (Tiling::basic("642", "5a"), 2, 5, 3),
        (Tiling::faces("*732", DUAL, 3), 0, 3, 2),
    ] {
        let name = &tiling.name;
        let with = |fill, side| {
            build(
                &tiling.domain,
                plain(fill).size(400, 400).model(ring_model(side, None)),
            )
        };
        let renderer = with(tiling.fill(colour_paint), None);
        let ring = ring_of(&renderer);
        assert_eq!(
            (ring.side(), ring.repeats().get()),
            (side, repeats),
            "{name}"
        );
        let one = ring_of(&with(Fill::One(Colour::WHITE), Some(side)));
        let ratio = ring.closing_length() / one.closing_length();
        assert!(
            (ratio - f64::from(lengths)).abs() < 1.0e-9,
            "{name}: {ratio}"
        );
        let middle = DVec2::splat(200.0);
        for shorter in 1..=lengths {
            let turn = TAU * f64::from(shorter) / f64::from(lengths * u32::from(repeats));
            let mut differing = 0;
            for at in centres(40, 40).map(|at| at * 10.0) {
                let turned = DVec2::from_angle(turn).rotate(at - middle) + middle;
                let [first, second] = [at, turned].map(|at| renderer.locate(at, 1, 1));
                let (Some(first), Some(second)) = (first, second) else {
                    continue;
                };
                let same = first
                    .picture()
                    .zip(second.picture())
                    .is_some_and(|(one, other)| {
                        (one - other).length() < 1.0e-3 && first.colour() == second.colour()
                    });
                differing += usize::from(!same);
            }
            println!("{name}: {differing} positions differ after {shorter} of {lengths} lengths");
            assert_eq!(differing > 100, shorter < lengths, "{name}: {differing}");
            assert!(shorter < lengths || differing <= 2, "{name}: {differing}");
        }
    }
}

#[test]
fn borders_around_the_ring_have_the_same_width_everywhere() {
    const SIDE: u32 = 700;
    const TOLERANCE: f64 = 0.35;
    const DIRECTIONS: u32 = 48;
    for (signature, unit, width) in [
        ("*732", BorderUnit::Pixels, 5.0),
        ("*642", BorderUnit::Pixels, 5.0),
        ("*642", BorderUnit::Intrinsic, 0.1),
    ] {
        let domain = domain_with_settings(signature, &[]);
        let fill = Fill::Parity([Colour::WHITE, Colour::from_srgb8(200, 200, 200)]);
        let renderer = build(
            &domain,
            plain(fill)
                .size(SIDE, SIDE)
                .border_width(width)
                .border_unit(unit)
                .model(ring_model(None, None)),
        );
        let ring = ring_of(&renderer);
        let turn = f64::from(ring.repeats().get()) * ring.closing_length() / TAU;
        let radius = f64::from(SIDE) / 2.0 * RIM;
        let (pixels, _) = renderer.render();
        let (mut borders, mut inner) = (0, 0);
        for (position, &pixel) in centres(SIDE, SIDE).zip(pixels.as_chunks::<3>().0) {
            let at = from_middle(position, SIDE).length();
            if at <= hole(ring) {
                continue;
            }
            let across = -2.0 * turn / PI * at.ln() - 1.0;
            if across.abs() > 0.4 {
                continue;
            }
            let half = match unit {
                BorderUnit::Pixels => width / 2.0,
                _ => width / 2.0 * at * radius * (FRAC_PI_2 * across).cos() / turn,
            };
            let parity = |at| {
                renderer
                    .locate(at, 1, 1)
                    .map(escher_render::Location::colour)
            };
            let here = parity(position);
            let changes = |reach: f64| {
                (0..DIRECTIONS).any(|step| {
                    let angle = TAU * f64::from(step) / f64::from(DIRECTIONS);
                    parity(position + DVec2::from_angle(angle) * reach) != here
                })
            };
            let border = pixel == [0, 0, 0];
            if border {
                assert!(changes(half + TOLERANCE), "{signature} {unit:?} {position}");
                borders += 1;
            } else {
                assert!(
                    !changes(half - TOLERANCE),
                    "{signature} {unit:?} {position}"
                );
                inner += 1;
            }
        }
        println!("{signature} {unit:?}: {borders} border pixels, {inner} other pixels");
        assert!(borders > 5_000 && inner > 20_000, "{borders} {inner}");
    }
}

fn refusal(domain: &FundamentalDomain, fill: Fill, model: HyperbolicModel) -> (ErrorKind, String) {
    let options = plain(fill)
        .model(model)
        .build()
        .unwrap_or_else(|error| panic!("{error}"));
    match Renderer::new(domain, options) {
        Ok(renderer) => panic!("a ring is accepted: {:?}", renderer.ring()),
        Err(error) => (error.kind(), error.to_string()),
    }
}

#[test]
fn ring_that_cannot_close_is_refused_with_its_reason() {
    const LENGTH: &str =
        "cannot build renderer: the tiling repeats only after a length that is too long for a ring";
    const FILL: &str =
        "cannot build renderer: the colours or the pictures do not match where the ring closes";
    let long = domain_with_settings("*(100)(100)(100)", &[]);
    for side in [None, Some(0), Some(1), Some(2)] {
        let found = refusal(&long, Fill::One(Colour::WHITE), ring_model(side, None));
        assert_eq!(found, (ErrorKind::RingTooLong, LENGTH.to_owned()));
    }
    let tiling = Tiling::faces("*732", [true, true, true], 1);
    let found = refusal(
        &tiling.domain,
        tiling.fill(colour_paint),
        ring_model(None, None),
    );
    assert_eq!(found, (ErrorKind::RingNotClosed, FILL.to_owned()));
    let short = domain_with_settings("*732", &[]);
    for side in [3, u32::MAX] {
        let found = refusal(
            &short,
            Fill::One(Colour::WHITE),
            ring_model(Some(side), None),
        );
        let text = format!(
            "cannot build renderer: the side {side} is not below the 3 sides of the domain"
        );
        assert_eq!(found, (ErrorKind::InvalidOption, text));
    }
}

#[test]
fn closing_sides_are_those_that_the_renderer_accepts() {
    let mut cases = tilings();
    cases.extend([
        Tiling::basic("*433", "10a"),
        Tiling::basic("*642", "11a"),
        Tiling::faces("*732", [true, true, true], 1),
    ]);
    let (mut partial, mut refused) = (0, 0);
    for tiling in cases {
        let domain = &tiling.domain;
        let fill = tiling.fill(colour_paint);
        let result = |side| {
            let options = plain(fill.clone()).model(ring_model(side, None)).build();
            Renderer::new(domain, options.unwrap_or_else(|error| panic!("{error}")))
        };
        let count = u32::try_from(domain.sides().len()).unwrap_or(u32::MAX);
        let accepted: Vec<u32> = (0..count)
            .filter(|&side| result(Some(side)).is_ok())
            .collect();
        partial += usize::from(!accepted.is_empty() && accepted.len() < domain.sides().len());
        match (Ring::closing_sides(domain, &fill), result(None)) {
            (Ok(sides), Ok(_)) => assert_eq!(sides, accepted),
            (Err(found), Err(expected)) => {
                assert_eq!(accepted, [0_u32; 0]);
                assert_eq!(
                    (found.kind(), found.to_string()),
                    (expected.kind(), expected.to_string())
                );
                refused += 1;
            }
            (found, _) => panic!("the two disagree: {found:?}"),
        }
    }
    assert!(partial > 0 && refused > 1, "{partial} {refused}");
}

#[test]
fn closing_sides_are_refused_for_another_domain_and_absent_without_a_ring() {
    let long = domain_with_settings("*(100)(100)(100)", &[]);
    let found = Ring::closing_sides(&long, &Fill::One(Colour::WHITE));
    assert_eq!(
        found.map_err(|error| error.kind()),
        Err(ErrorKind::RingTooLong)
    );
    let plane = domain_with_settings("*632", &[]);
    let found = Ring::closing_sides(&plane, &Fill::One(Colour::WHITE));
    assert_eq!(found.map_err(|error| error.kind()), Ok(Vec::new()));
    for tiling in [
        Tiling::basic("*732", "2a"),
        Tiling::faces("*732", REGULAR, 1),
    ] {
        for signature in ["*642", "*632"] {
            let other = domain_with_settings(signature, &[]);
            let found = Ring::closing_sides(&other, &tiling.fill(colour_paint));
            let kind = found.map_err(|error| error.kind());
            assert_eq!(kind, Err(ErrorKind::InvalidOption), "{signature}");
        }
    }
}

#[test]
fn ring_has_no_effect_on_a_euclidean_or_spherical_domain() {
    for signature in ["*632", "*532"] {
        let domain = domain_with_settings(signature, &[]);
        let [ring, disk] = [ring_model(Some(99), Some(3)), HyperbolicModel::Disk].map(|model| {
            build(
                &domain,
                plain(Fill::Parity([Colour::WHITE, Colour::BLACK])).model(model),
            )
        });
        assert_eq!(ring.ring(), None);
        assert_eq!(ring.render().0, disk.render().0, "{signature}");
    }
}

#[test]
fn automatic_ring_takes_the_first_side_with_the_shortest_repeat() {
    for (signature, side, repeats, length) in [
        ("*732", 0, 7, 2.898_1),
        ("*642", 2, 14, 1.317_0),
        ("*3333", 0, 3, 7.051_0),
        ("*(100)32", 0, 3, 6.919_2),
    ] {
        let domain = domain_with_settings(signature, &[]);
        let renderer = build(
            &domain,
            plain(Fill::One(Colour::WHITE)).model(ring_model(None, None)),
        );
        let ring = ring_of(&renderer);
        println!("{signature}: {ring:?}");
        assert_eq!(
            (ring.side(), ring.repeats().get()),
            (side, repeats),
            "{signature}"
        );
        assert!(
            (ring.closing_length() - length).abs() < 1.0e-3,
            "{signature}"
        );
    }
}

#[test]
fn wythoff_ring_shows_every_kind_of_polygon() {
    let domain = domain_with_settings("*642", &[]);
    let colours = [Colour::WHITE, Colour::BLACK, Colour::from_srgb8(200, 0, 0)];
    let fill = WythoffFill::new(wythoff(&domain, [true, true, true]), colours.to_vec())
        .unwrap_or_else(|error| panic!("{error}"));
    let renderer = renderer(
        &domain,
        plain(Fill::Wythoff(fill))
            .model(ring_model(None, None))
            .build()
            .unwrap_or_else(|error| panic!("{error}")),
    );
    let mut shown = [0; 3];
    for position in centres(128, 128) {
        if let Some(location) = renderer.locate(position, 1, 1) {
            shown[usize::try_from(location.colour()).unwrap_or(usize::MAX)] += 1;
        }
    }
    assert!(shown.iter().all(|&count| count > 500), "{shown:?}");
}
