use core::f64::consts::{PI, TAU};
use std::collections::BTreeSet;

use escher_group::{SearchBudget, free_classes_of_index};
use escher_render::{ErrorKind, Fill, HyperbolicModel, Paint, Renderer, WholeFace, WholeFaceFill};
use escher_signature::Geometry;
use glam::{DMat2, DVec2};

use crate::golden_images::{
    ALLOWED_PIXELS, DUAL, REGULAR, domain_with_settings, find_colouring, gradient_pixels, image_of,
    least_arrangements, marks_text, whole_face, whole_face_fill,
};
use crate::locations::{build, centres, plain, solid};

const MASK: u32 = 512;

const WIDTH: u32 = 240;

fn upright(face: WholeFace, paints: Vec<Paint>) -> Fill {
    match WholeFaceFill::upright(face, paints) {
        Ok(fill) => Fill::WholeFace(fill),
        Err(error) => panic!("{error}"),
    }
}

fn differing(first: &[u8], second: &[u8]) -> usize {
    let pairs = first
        .as_chunks::<3>()
        .0
        .iter()
        .zip(second.as_chunks::<3>().0);
    pairs.filter(|(first, second)| first != second).count()
}

#[test]
fn upright_pictures_of_the_plane_are_those_of_the_arrangement_by_translations() {
    let picture = image_of(64, 64, &gradient_pixels(1, 64));
    for (signature, marks, id) in [
        ("*632", REGULAR, "12g"),
        ("*442", REGULAR, "8n"),
        ("*632", [true, false, true], "12f"),
        ("*442", [true, false, true], "8e"),
        ("*442", [true, true, true], "8b"),
        ("*333", [true, true, true], "6b"),
    ] {
        let domain = domain_with_settings(signature, &[]);
        let face = whole_face(&domain, marks);
        let arrangement = find_colouring(&least_arrangements(&face), id);
        let kinds = face.face_types();
        let count: u32 = kinds
            .iter()
            .map(|kind| arrangement.colours() / (2 * kind.order()))
            .sum();
        let one = Paint::Image(picture.clone());
        let expected = Fill::WholeFace(whole_face_fill(
            face.clone(),
            arrangement,
            (0..count).map(|_| one.clone()).collect(),
        ));
        let found = upright(face.clone(), vec![one; kinds.len()]);
        let [expected, found] =
            [expected, found].map(|fill| build(&domain, plain(fill)).render().0);
        let differing = differing(&expected, &found);
        println!(
            "{signature} {} {id}: {differing} differing pixels",
            marks_text(marks)
        );
        assert!(differing <= ALLOWED_PIXELS, "{signature} {id}: {differing}");
    }
}

struct Mask(Vec<[u8; 3]>);

impl Mask {
    fn of(face: &WholeFace, picture: u32) -> Self {
        let pixels = face
            .render_upright_mask(picture, MASK, MASK)
            .unwrap_or_else(|error| panic!("{error}"));
        Self(pixels.as_chunks::<3>().0.to_vec())
    }

    fn shows_the_polygon_within_a_pixel_of(&self, picture: DVec2) -> bool {
        let place = (picture + DVec2::splat(0.5)) * f64::from(MASK);
        let near = |value: f64| {
            (0..MASK).filter(move |&index| (f64::from(index) + 0.5 - value).abs() <= 1.5)
        };
        near(place.y)
            .flat_map(|row| near(place.x).map(move |column| row * MASK + column))
            .filter_map(|index| self.0.get(usize::try_from(index).ok()?))
            .any(|pixel| *pixel != [0; 3])
    }
}

fn derivative(renderer: &Renderer, position: DVec2) -> Option<DMat2> {
    const STEP: f64 = 1.0e-3;
    let picture = |by: DVec2| renderer.locate(position + by, 1, 1)?.picture();
    let across = picture(DVec2::X * STEP)? - picture(DVec2::NEG_X * STEP)?;
    let down = picture(DVec2::Y * STEP)? - picture(DVec2::NEG_Y * STEP)?;
    Some(DMat2::from_cols(across, down) / (2.0 * STEP))
}

fn centre_near(renderer: &Renderer, mut position: DVec2, centre: DVec2) -> Option<DVec2> {
    for _ in 0..4 {
        let picture = renderer.locate(position, 1, 1)?.picture()? - centre;
        position -= derivative(renderer, position)?.inverse() * picture;
    }
    Some(position)
}

fn polygon_centre(renderer: &Renderer, kind: u32) -> DVec2 {
    let corners = renderer
        .picture_outline(kind, 1, 1)
        .unwrap_or_else(|| panic!("the picture {kind} has no outline"));
    let count = u32::try_from(corners.len()).unwrap_or(u32::MAX);
    corners.iter().sum::<DVec2>() / f64::from(count)
}

fn turned_by(angle: f64) -> f64 {
    ((angle + PI).rem_euclid(TAU) - PI).abs()
}

#[test]
fn a_picture_painted_on_its_mask_covers_its_polygon_and_stands_upright_in_every_model() {
    const NEAR_CENTRE: f64 = 0.03;
    const HOME_TURN: f64 = 1.0e-5;
    const HOME_TURN_ON_THE_BALL: f64 = 0.17;
    const HALF_A_TURN: f64 = 0.5001;
    let ring = |side| HyperbolicModel::Ring {
        side,
        repeats: None,
    };
    let disk = HyperbolicModel::Disk;
    for (signature, marks, model) in [
        ("*732", REGULAR, disk),
        ("*732", REGULAR, ring(None)),
        ("*732", DUAL, ring(None)),
        ("*642", [true, true, true], disk),
        ("*642", [true, true, true], ring(None)),
        ("*433", [true, true, false], ring(None)),
        ("*632", [true, true, true], disk),
        ("*532", REGULAR, disk),
    ] {
        let name = format!("{signature} {} {model:?}", marks_text(marks));
        let is_ring = model != disk;
        let domain = domain_with_settings(signature, &[]);
        let home_turn = match domain.geometry() {
            Geometry::Spherical => HOME_TURN_ON_THE_BALL,
            Geometry::Hyperbolic | Geometry::Euclidean => HOME_TURN,
        };
        let face = whole_face(&domain, marks);
        let kinds = face.face_types().to_vec();
        let masks: Vec<Mask> = (0..)
            .take(kinds.len())
            .map(|kind| Mask::of(&face, kind))
            .collect();
        let fill = upright(face, vec![solid([90; 3]); kinds.len()]);
        let options = plain(fill).model(model).size(WIDTH, WIDTH);
        let renderer = build(&domain, options);
        let polygons: Vec<DVec2> = (0..)
            .take(kinds.len())
            .map(|kind| polygon_centre(&renderer, kind))
            .collect();
        let middle = DVec2::splat(f64::from(WIDTH) / 2.0);
        let (mut covered, mut centred, mut farthest) = (0, 0, 0.0_f64);
        let mut home = (f64::INFINITY, 0.0);
        for position in centres(WIDTH, WIDTH) {
            let Some(location) = renderer.locate(position, 1, 1) else {
                continue;
            };
            let kind = usize::try_from(location.colour()).unwrap_or(usize::MAX);
            let picture = location
                .picture()
                .unwrap_or_else(|| panic!("{name}: {position} has no picture point"));
            assert!(
                masks[kind].shows_the_polygon_within_a_pixel_of(picture),
                "{name}: {position} shows {picture}"
            );
            covered += 1;
            if picture.distance(polygons[kind]) > NEAR_CENTRE {
                continue;
            }
            let Some((centre, derivative)) = centre_near(&renderer, position, polygons[kind])
                .and_then(|centre| Some((centre, derivative(&renderer, centre)?)))
            else {
                continue;
            };
            assert!(
                derivative.determinant() > 0.0,
                "{name}: {centre} is mirrored"
            );
            let up = (derivative.inverse() * DVec2::NEG_Y).to_angle();
            centred += 1;
            let outward = centre - middle;
            if is_ring {
                let step = TAU / f64::from(kinds[kind].sides());
                farthest = farthest.max(turned_by(up - outward.to_angle()) / step);
            } else if kind == 0 && outward.length() < home.0 {
                home = (outward.length(), turned_by(up + PI / 2.0));
            }
        }
        println!(
            "{name}: {covered} pixels on the masks, {centred} near a centre, farthest from outward {farthest:.6} steps, turn at home {:.1e}",
            home.1
        );
        assert!(centred > 10, "{name}: {centred}");
        if is_ring {
            assert!(farthest <= HALF_A_TURN, "{name}: {farthest}");
        } else {
            assert!(
                home.0.is_finite() && home.1 <= home_turn,
                "{name}: {home:?}"
            );
        }
    }
}

#[test]
fn upright_pictures_need_one_paint_and_have_one_mask_for_each_kind_of_polygon() {
    let domain = domain_with_settings("*732", &[]);
    let face = whole_face(&domain, [true, true, true]);
    for given in [0, 2, 4] {
        let refused = WholeFaceFill::upright(face.clone(), vec![solid([90; 3]); given]);
        let kind = refused.map_err(|error| error.kind()).err();
        assert_eq!(kind, Some(ErrorKind::InvalidOption), "{given}");
    }
    let fill = match WholeFaceFill::upright(face.clone(), vec![solid([90; 3]); 3]) {
        Ok(fill) => fill,
        Err(error) => panic!("{error}"),
    };
    let kind = |result: escher_render::Result<()>| result.map_err(|error| error.kind()).err();
    for (picture, width, expected) in [
        (0, 64, None),
        (2, 64, None),
        (3, 64, Some(ErrorKind::InvalidOption)),
        (3, 0, Some(ErrorKind::InvalidOption)),
        (0, 0, Some(ErrorKind::InvalidOption)),
        (0, 16385, Some(ErrorKind::LimitExceeded)),
    ] {
        let mask = face.render_upright_mask(picture, width, 64).map(drop);
        assert_eq!(kind(mask), expected, "{picture} {width}");
        let fitted = fill.picture_mask(picture, width, 64).map(drop);
        assert_eq!(kind(fitted), expected, "{picture} {width}");
    }
    let mask = Mask::of(&face, 1);
    let mut colours = mask.0;
    colours.sort_unstable();
    colours.dedup();
    assert!(
        colours
            .iter()
            .all(|[red, green, blue]| red == green && green == blue),
        "a mark is coloured"
    );
    assert!(colours.contains(&[128; 3]));
}

#[test]
fn several_upright_pictures_lie_where_the_arrangement_says_and_turn_like_one() {
    for (signature, marks, multiple) in [
        ("*442", REGULAR, 2),
        ("*632", [true, false, true], 1),
        ("*732", DUAL, 3),
        ("*642", REGULAR, 2),
        ("*432", REGULAR, 3),
    ] {
        let name = format!("{signature} {}", marks_text(marks));
        let domain = domain_with_settings(signature, &[]);
        let face = whole_face(&domain, marks);
        let found = free_classes_of_index(
            face.presentation(),
            face.stabilizer(),
            multiple * face.index(),
            SearchBudget::DEFAULT,
        );
        let arrangement = found.unwrap_or_else(|error| panic!("{error}")).list()[0].clone();
        let kinds = face.face_types();
        let owners: Vec<u32> = (0..)
            .zip(kinds)
            .flat_map(|(position, kind)| {
                let count = arrangement.colours() / (2 * kind.order());
                (0..count).map(move |_| position)
            })
            .collect();
        let several = |count| {
            let paints = vec![solid([90; 3]); count];
            WholeFaceFill::upright_in(face.clone(), arrangement.clone(), paints)
        };
        for given in [0, owners.len() + 1] {
            let refused = several(given).map_err(|error| error.kind()).err();
            assert_eq!(refused, Some(ErrorKind::InvalidOption), "{name} {given}");
        }
        let one_scale = |picture| {
            let mask = face.render_upright_mask_in(&arrangement, picture, 64, 64);
            mask.map_err(|error| error.kind())
        };
        for (picture, &kind) in (0..).zip(&owners) {
            let expected = face.render_upright_mask(kind, 64, 64);
            let expected = expected.map_err(|error| error.kind());
            assert!(expected.is_ok(), "{name} {picture}");
            assert_eq!(one_scale(picture), expected, "{name} {picture}");
        }
        let above = u32::try_from(owners.len()).unwrap_or(u32::MAX);
        assert_eq!(one_scale(above), Err(ErrorKind::InvalidOption), "{name}");
        let one = upright(face.clone(), vec![solid([90; 3]); kinds.len()]);
        let fill = several(owners.len()).unwrap_or_else(|error| panic!("{error}"));
        let paints = vec![solid([90; 3]); owners.len()];
        let arranged = whole_face_fill(face.clone(), arrangement.clone(), paints);
        let [several, arranged, one] = [Fill::WholeFace(fill), Fill::WholeFace(arranged), one]
            .map(|fill| build(&domain, plain(fill).size(WIDTH, WIDTH)));
        let (mut seen, mut compared) = (BTreeSet::new(), 0);
        for position in centres(WIDTH, WIDTH) {
            let located = [&several, &arranged, &one].map(|image| image.locate(position, 1, 1));
            let [Some(several), Some(arranged), Some(one)] = located else {
                continue;
            };
            let picture = several.colour();
            assert_eq!(picture, arranged.colour(), "{name} {position}");
            let owner = usize::try_from(picture).unwrap_or(usize::MAX);
            assert_eq!(owners[owner], one.colour(), "{name} {position}");
            assert_eq!(several.picture(), one.picture(), "{name} {position}");
            seen.insert(picture);
            compared += 1;
        }
        println!(
            "{name}: {} pictures, {compared} pixels compared",
            seen.len()
        );
        assert!(compared > 1000, "{name}: {compared}");
        assert_eq!(seen.len(), owners.len(), "{name}");
    }
}
