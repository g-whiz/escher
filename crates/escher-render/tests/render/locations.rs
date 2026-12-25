use escher_domain::FundamentalDomain;
use escher_group::Colouring;
use escher_render::{
    Colour, CosetFill, ErrorKind, Fill, HyperbolicModel, Location, Paint, RenderOptions,
    RenderOptionsBuilder, Renderer, Shading, Tile, View, WholeFace,
};
use escher_signature::Geometry;
use glam::{DMat2, DVec2, DVec3};

use crate::golden_images::{
    DUAL, FLATLESS, REGULAR, arrangements_with, bilinear, domain_with_settings, golden_colouring,
    image_of, least_arrangements, linear_table, renderer, signature_orders, whole_face,
    whole_face_fill, wythoff, wythoff_fill,
};
use crate::image_fills::within_one_step;

pub(crate) const SIZE: u32 = 128;

pub(crate) const BACKGROUND: [u8; 3] = [255, 255, 255];

const BORDER: [u8; 3] = [0, 0, 0];

pub(crate) enum Kind {
    Basic(Colouring),
    Faces(Box<WholeFace>, Colouring),
}

pub(crate) struct Tiling {
    pub(crate) name: String,
    pub(crate) domain: FundamentalDomain,
    pub(crate) kind: Kind,
}

impl Tiling {
    pub(crate) fn basic(signature: &str, id: &str) -> Self {
        let domain = domain_with_settings(signature, &[]);
        let colouring = golden_colouring(&domain, id);
        Self {
            name: format!("{signature} {id}"),
            domain,
            kind: Kind::Basic(colouring),
        }
    }

    pub(crate) fn faces(signature: &str, marks: [bool; 3], pictures: u32) -> Self {
        let domain = domain_with_settings(signature, &[]);
        let face = whole_face(&domain, marks);
        let found = if marks == REGULAR || marks == DUAL {
            arrangements_with(&face, pictures)
        } else {
            least_arrangements(&face)
        };
        let arrangement = found
            .first()
            .unwrap_or_else(|| panic!("{signature} has no arrangement"))
            .clone();
        Self {
            name: format!("{signature} {marks:?} {}", arrangement.id()),
            domain,
            kind: Kind::Faces(Box::new(face), arrangement),
        }
    }

    pub(crate) fn paints(&self) -> u32 {
        match &self.kind {
            Kind::Basic(colouring) => colouring.colours(),
            Kind::Faces(face, arrangement) => face
                .face_types()
                .iter()
                .map(|kind| arrangement.colours() / (2 * kind.order()))
                .sum(),
        }
    }

    pub(crate) fn fill(&self, paint: impl Fn(u32) -> Paint) -> Fill {
        let paints = (0..self.paints()).map(paint).collect();
        match &self.kind {
            Kind::Basic(colouring) => Fill::Cosets(
                CosetFill::new(&self.domain, colouring.clone(), paints)
                    .unwrap_or_else(|error| panic!("{}: {error}", self.name)),
            ),
            Kind::Faces(face, arrangement) => Fill::WholeFace(whole_face_fill(
                WholeFace::clone(face),
                arrangement.clone(),
                paints,
            )),
        }
    }
}

pub(crate) fn tilings() -> Vec<Tiling> {
    vec![
        Tiling::basic("*732", "2a"),
        Tiling::basic("*642", "4a"),
        Tiling::basic("3333", "4a"),
        Tiling::basic("*632", "4a"),
        Tiling::basic("xx", "4c"),
        Tiling::basic("*532", "5a"),
        Tiling::basic("3*2", "4a"),
        Tiling::faces("*732", REGULAR, 1),
        Tiling::faces("*732", REGULAR, 2),
        Tiling::faces("*732", DUAL, 3),
        Tiling::faces("*442", REGULAR, 2),
        Tiling::faces("*532", REGULAR, 2),
        Tiling::faces("*442", [true, true, true], 1),
        Tiling::faces("*832", [false, true, true], 1),
    ]
}

pub(crate) fn build(domain: &FundamentalDomain, builder: RenderOptionsBuilder) -> Renderer {
    let options = builder.build().unwrap_or_else(|error| panic!("{error}"));
    renderer(domain, options)
}

pub(crate) fn plain(fill: Fill) -> RenderOptionsBuilder {
    RenderOptions::builder(fill)
        .size(SIZE, SIZE)
        .samples(1)
        .border_width(0.0)
        .shading(Shading::Flat)
}

fn colour_bytes(index: u32) -> [u8; 3] {
    let index = u8::try_from(index).unwrap_or(u8::MAX);
    [30 + 7 * index, 220 - 5 * index, 90]
}

pub(crate) fn solid([red, green, blue]: [u8; 3]) -> Paint {
    Paint::Solid(Colour::from_srgb8(red, green, blue))
}

pub(crate) fn centres(width: u32, height: u32) -> impl Iterator<Item = DVec2> {
    (0..height).flat_map(move |row| {
        (0..width).map(move |column| DVec2::new(f64::from(column) + 0.5, f64::from(row) + 0.5))
    })
}

fn view(centre: DVec3, turn: f64, zoom: f64) -> View {
    View::new(centre, turn, zoom).unwrap_or_else(|error| panic!("{error}"))
}

fn moved_view(geometry: Geometry) -> View {
    match geometry {
        Geometry::Hyperbolic => {
            let distance = 2.5_f64;
            let centre = DVec3::new(
                0.6 * distance.sinh(),
                0.8 * distance.sinh(),
                distance.cosh(),
            );
            view(centre, 0.7, 1.3)
        }
        Geometry::Euclidean => view(DVec3::new(12.3, -7.1, 1.0), 0.7, 1.3),
        Geometry::Spherical => view(DVec3::new(0.48, -0.6, 0.64), 0.7, 1.3),
    }
}

fn check_colours(name: &str, renderer: &Renderer, width: u32, height: u32) -> [usize; 3] {
    let (pixels, stats) = renderer.render();
    assert_eq!(stats.unconverged(), 0, "{name}");
    let (mut compared, mut borders, mut outside) = (0, 0, 0);
    for (position, &pixel) in centres(width, height).zip(pixels.as_chunks::<3>().0) {
        let located = renderer.locate(position, 1, 1);
        assert_eq!(
            located.is_none(),
            pixel == BACKGROUND,
            "{name} at {position}"
        );
        match located {
            None => outside += 1,
            Some(_) if pixel == BORDER => borders += 1,
            Some(location) => {
                assert_eq!(
                    pixel,
                    colour_bytes(location.colour()),
                    "{name} at {position}"
                );
                compared += 1;
            }
        }
    }
    [compared, borders, outside]
}

#[test]
fn located_colour_is_the_colour_of_the_rendered_pixel_in_every_model_and_view() {
    const WIDTH: u32 = 100;
    const HEIGHT: u32 = 77;
    let mut totals = [0; 3];
    for tiling in tilings() {
        let geometry = tiling.domain.geometry();
        let models: &[HyperbolicModel] = match geometry {
            Geometry::Hyperbolic => &[
                HyperbolicModel::Disk,
                HyperbolicModel::HalfPlane,
                HyperbolicModel::Band,
                HyperbolicModel::Klein,
            ],
            Geometry::Euclidean | Geometry::Spherical => &[HyperbolicModel::Disk],
        };
        for &model in models {
            for view in [View::HOME, moved_view(geometry)] {
                let builder = plain(tiling.fill(|index| solid(colour_bytes(index))))
                    .size(WIDTH, HEIGHT)
                    .border_width(1.0)
                    .model(model)
                    .view(view);
                let name = format!("{} {model:?} {view:?}", tiling.name);
                let counts = check_colours(&name, &build(&tiling.domain, builder), WIDTH, HEIGHT);
                assert!(counts[0] > 500, "{name}: {counts:?}");
                for (total, count) in totals.iter_mut().zip(counts) {
                    *total += count;
                }
            }
        }
    }
    let [compared, borders, outside] = totals;
    println!(
        "{compared} pixels show the located colour, {borders} border pixels, {outside} outside"
    );
}

#[test]
fn located_colour_of_the_fills_without_a_choice_of_colouring_is_the_index_of_the_colour() {
    for signature in ["*732", "732", "*632", "*532", "*55"] {
        let domain = domain_with_settings(signature, &[]);
        let colour = |index: u32| {
            let [red, green, blue] = colour_bytes(index);
            Colour::from_srgb8(red, green, blue)
        };
        let mut fills = vec![Fill::One(colour(0)), Fill::Parity([colour(0), colour(1)])];
        if signature.starts_with('*') && domain.sides().len() == 3 {
            fills.push(Fill::Wythoff(wythoff_fill(
                wythoff(&domain, [true, true, true]),
                &[colour_bytes(0), colour_bytes(1), colour_bytes(2)],
            )));
        }
        for fill in fills {
            let name = format!("{signature} {fill:?}");
            let renderer = build(&domain, plain(fill).border_width(1.0));
            let [compared, _, _] = check_colours(&name, &renderer, SIZE, SIZE);
            assert!(compared > 1000, "{name}: {compared}");
        }
    }
}

const PICTURE: [u32; 2] = [200, 150];

fn position_pixels() -> Vec<u8> {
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

#[test]
fn located_point_of_the_picture_is_the_one_that_the_pixel_shows() {
    let table = linear_table();
    let pixels = position_pixels();
    let image = image_of(PICTURE[0], PICTURE[1], &pixels);
    let half = DVec2::new(f64::from(PICTURE[0]), f64::from(PICTURE[1])) / 2.0;
    let shorter = 2.0 * half.min_element();
    let mut compared = 0;
    for tiling in tilings() {
        for view in [View::HOME, moved_view(tiling.domain.geometry())] {
            let fill = tiling.fill(|_| Paint::Image(image.clone()));
            let renderer = build(&tiling.domain, plain(fill).view(view));
            let (shown_pixels, _) = renderer.render();
            for (position, pixel) in centres(SIZE, SIZE).zip(shown_pixels.as_chunks::<3>().0) {
                let Some(location) = renderer.locate(position, PICTURE[0], PICTURE[1]) else {
                    continue;
                };
                let Some(point) = location.picture() else {
                    panic!("{} has no picture point at {position}", tiling.name);
                };
                let shown = bilinear(
                    &pixels,
                    PICTURE[0],
                    PICTURE[1],
                    half + shorter * point,
                    &table,
                );
                assert!(
                    within_one_step(pixel, shown, &table),
                    "{} at {position}: {pixel:?} is not {shown:?}",
                    tiling.name
                );
                compared += 1;
            }
        }
    }
    println!("{compared} pixels show the located point of a picture");
}

struct Regions {
    of_pixel: Vec<Option<usize>>,
    sizes: Vec<usize>,
}

fn regions(pixels: &[u8], width: usize) -> Regions {
    let open: Vec<bool> = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&pixel| pixel != BORDER && pixel != BACKGROUND)
        .collect();
    let mut of_pixel = vec![None; open.len()];
    let mut sizes = Vec::new();
    for start in 0..open.len() {
        if !open[start] || of_pixel[start].is_some() {
            continue;
        }
        let region = sizes.len();
        let mut waiting = vec![start];
        of_pixel[start] = Some(region);
        let mut size = 0;
        while let Some(pixel) = waiting.pop() {
            size += 1;
            let column = pixel % width;
            let beside = [
                (column > 0).then(|| pixel - 1),
                (column + 1 < width).then_some(pixel + 1),
                pixel.checked_sub(width),
                (pixel + width < open.len()).then_some(pixel + width),
            ];
            for next in beside.into_iter().flatten() {
                if open[next] && of_pixel[next].is_none() {
                    of_pixel[next] = Some(region);
                    waiting.push(next);
                }
            }
        }
        sizes.push(size);
    }
    Regions { of_pixel, sizes }
}

pub(crate) fn tile_of(renderer: &Renderer, position: DVec2) -> Option<Tile> {
    renderer.locate(position, 1, 1).and_then(Location::tile)
}

fn covered(renderer: &Renderer, tile: Tile, pixels: usize) -> Vec<u8> {
    let mut coverage = vec![7; pixels];
    renderer
        .tile_rows(tile, 0, &mut coverage)
        .unwrap_or_else(|error| panic!("{error}"));
    coverage
}

#[test]
fn a_tile_is_the_region_that_its_drawn_borders_enclose() {
    const SIDE: u32 = 181;
    const LARGE: usize = 40;
    let width = usize::try_from(SIDE).unwrap_or(usize::MAX);
    let (mut large, mut small, mut outlines) = (0, 0, 0);
    for tiling in tilings() {
        let name = &tiling.name;
        let fill = tiling.fill(|index| solid(colour_bytes(index)));
        let renderer = build(
            &tiling.domain,
            plain(fill).size(SIDE, SIDE).border_width(2.5),
        );
        let (pixels, _) = renderer.render();
        let regions = regions(&pixels, width);
        let mut tiles: Vec<Option<Tile>> = vec![None; regions.sizes.len()];
        for (position, region) in centres(SIDE, SIDE).zip(&regions.of_pixel) {
            let Some(region) = *region else {
                continue;
            };
            let tile = tile_of(&renderer, position);
            assert!(tile.is_some(), "{name} at {position}");
            if tiles[region].is_none() {
                tiles[region] = tile;
            }
            assert_eq!(tiles[region], tile, "{name} at {position}");
        }
        let shown: Vec<(usize, Tile)> = tiles
            .iter()
            .enumerate()
            .filter(|&(region, _)| regions.sizes[region] >= LARGE)
            .filter_map(|(region, tile)| Some((region, (*tile)?)))
            .collect();
        for (index, (region, tile)) in shown.iter().enumerate() {
            for (other, second) in &shown[index + 1..] {
                assert_ne!(tile, second, "{name}: regions {region} and {other}");
            }
        }
        for &(region, tile) in shown.iter().take(3) {
            let coverage = covered(&renderer, tile, pixels.len() / 3);
            for (inside, found) in coverage.iter().zip(&regions.of_pixel) {
                match found {
                    Some(found) if *found == region => assert_eq!(*inside, 1, "{name}"),
                    Some(found) if regions.sizes[*found] >= LARGE => {
                        assert_eq!(*inside, 0, "{name}");
                    }
                    Some(_) | None => {}
                }
            }
            outlines += 1;
        }
        assert!(shown.len() >= 2, "{name}: {} regions", shown.len());
        large += shown.len();
        small += regions.sizes.len() - shown.len();
    }
    println!(
        "{large} regions of at least {LARGE} pixels are one tile each, {small} are smaller, {outlines} outlines compared"
    );
}

struct Polygon {
    tile: Tile,
    colour: u32,
    parts: Vec<(Tile, usize)>,
    cut: bool,
}

#[test]
fn every_basic_tile_of_a_polygon_gives_the_tile_of_the_polygon() {
    const SIDE: u32 = 240;
    const RESOLVED: usize = 8;
    for (signature, marks, reach) in [
        ("*732", REGULAR, 0.4),
        ("*732", DUAL, 0.4),
        ("*642", REGULAR, 0.4),
        ("*442", REGULAR, 0.4),
        ("*632", DUAL, 0.4),
        ("*532", REGULAR, 0.45),
        ("*532", DUAL, 0.45),
        ("*442", [true, true, true], 0.4),
        ("*732", [true, false, true], 0.4),
    ] {
        let domain = domain_with_settings(signature, &[]);
        let orders = signature_orders(signature);
        let construction = wythoff(&domain, marks);
        let corners: Vec<usize> = if marks == REGULAR {
            vec![0]
        } else if marks == DUAL {
            vec![1]
        } else if marks == [true, true, true] {
            vec![0, 1, 2]
        } else {
            vec![0, 1]
        };
        let faces = build(
            &domain,
            plain(Fill::Wythoff(wythoff_fill(
                construction,
                &[colour_bytes(0), colour_bytes(1), colour_bytes(2)],
            )))
            .size(SIDE, SIDE),
        );
        let basic = build(&domain, plain(Fill::One(Colour::BLACK)).size(SIDE, SIDE));
        let mut polygons: Vec<Polygon> = Vec::new();
        let from_middle =
            |position: DVec2| (position / f64::from(SIDE) - DVec2::splat(0.5)).length();
        for position in centres(SIDE, SIDE).filter(|&position| from_middle(position) < reach) {
            let (Some(face), Some(tile)) =
                (faces.locate(position, 1, 1), tile_of(&basic, position))
            else {
                continue;
            };
            let Some(polygon) = face.tile() else {
                panic!("{signature} has no polygon at {position}");
            };
            let index = polygons
                .iter()
                .position(|known| known.tile == polygon)
                .unwrap_or_else(|| {
                    polygons.push(Polygon {
                        tile: polygon,
                        colour: face.colour(),
                        parts: Vec::new(),
                        cut: false,
                    });
                    polygons.len() - 1
                });
            let Polygon {
                colour, parts, cut, ..
            } = &mut polygons[index];
            assert_eq!(*colour, face.colour(), "{signature} at {position}");
            *cut |= from_middle(position) > reach - 0.01;
            match parts.iter_mut().find(|(known, _)| *known == tile) {
                Some((_, count)) => *count += 1,
                None => parts.push((tile, 1)),
            }
        }
        let mut whole = 0;
        for Polygon {
            colour, parts, cut, ..
        } in &polygons
        {
            let resolved = parts.iter().all(|&(_, count)| count >= RESOLVED);
            if *cut || !resolved {
                continue;
            }
            let corner = corners[usize::try_from(*colour).unwrap_or(usize::MAX)];
            let expected = usize::try_from(2 * orders[corner]).unwrap_or(usize::MAX);
            assert_eq!(
                parts.len(),
                expected,
                "{signature} {marks:?} corner {corner}"
            );
            whole += 1;
        }
        println!("{signature} {marks:?}: {whole} whole polygons");
        assert!(whole >= 1, "{signature} {marks:?}");
    }
}

#[test]
fn tile_rows_mark_the_pixels_whose_centre_locates_the_tile_for_every_split_into_bands() {
    const WIDTH: u32 = 150;
    const HEIGHT: u32 = 101;
    const ROW: usize = 150;
    for tiling in tilings() {
        let builder = |view| {
            plain(tiling.fill(|index| solid(colour_bytes(index))))
                .size(WIDTH, HEIGHT)
                .samples(4)
                .border_width(6.0)
                .view(view)
        };
        let home = build(&tiling.domain, builder(View::HOME));
        let tile = tile_of(&home, DVec2::new(80.2, 47.9))
            .unwrap_or_else(|| panic!("{} has no tile", tiling.name));
        let shifted = home
            .dragged(View::HOME, DVec2::new(75.0, 50.0), DVec2::new(61.0, 57.0))
            .and_then(|view| home.zoomed(view, DVec2::new(75.0, 50.0), 1.4))
            .unwrap_or_else(|| panic!("{}: the view does not move", tiling.name));
        let moved = build(&tiling.domain, builder(shifted));
        for renderer in [&home, &moved] {
            let whole = covered(renderer, tile, ROW * 101);
            for (position, &inside) in centres(WIDTH, HEIGHT).zip(&whole) {
                assert_eq!(
                    inside,
                    u8::from(tile_of(renderer, position) == Some(tile)),
                    "{} at {position}",
                    tiling.name
                );
            }
            let count = whole
                .iter()
                .map(|&inside| usize::from(inside))
                .sum::<usize>();
            assert!(count > 20, "{}: {count} pixels", tiling.name);
            for rows in [1, 7, 64] {
                let mut banded = vec![7; whole.len()];
                for (first, band) in (0..).step_by(rows).zip(banded.chunks_mut(rows * ROW)) {
                    renderer
                        .tile_rows(tile, first, band)
                        .unwrap_or_else(|error| panic!("{error}"));
                }
                assert_eq!(banded, whole, "{} in bands of {rows}", tiling.name);
            }
        }
    }
}

#[test]
fn tile_rows_refuse_a_buffer_without_whole_rows_of_the_image_and_leave_it_unchanged() {
    let domain = domain_with_settings("*732", &[]);
    let renderer = build(&domain, plain(Fill::One(Colour::WHITE)).size(20, 10));
    let Some(tile) = tile_of(&renderer, DVec2::new(10.0, 5.0)) else {
        panic!("the middle has no tile");
    };
    for (first, length, text) in [
        (
            0,
            0,
            "the buffer of 0 bytes does not hold whole rows of 20 bytes",
        ),
        (
            0,
            21,
            "the buffer of 21 bytes does not hold whole rows of 20 bytes",
        ),
        (9, 40, "the rows 9 to 10 are outside the image of 10 rows"),
        (
            u32::MAX,
            20,
            "the rows 4294967295 to 4294967295 are outside the image of 10 rows",
        ),
    ] {
        let mut coverage = vec![7; length];
        match renderer.tile_rows(tile, first, &mut coverage) {
            Ok(()) => panic!("{length} bytes from row {first} are accepted"),
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::InvalidBuffer);
                assert_eq!(error.to_string(), format!("cannot find tile rows: {text}"));
            }
        }
        assert!(coverage.iter().all(|&byte| byte == 7));
    }
}

fn fraction(index: u32, axis: i32) -> f64 {
    (0.5 + f64::from(index) * 1.115_554_355_390_534_f64.powi(-axis)).fract()
}

#[test]
fn a_dragged_view_shows_the_same_tile_and_picture_point_under_the_pointer() {
    const WIDTH: u32 = 900;
    const HEIGHT: u32 = 600;
    const POINT_BOUND: f64 = 1.0e-6;
    let at = |index, axis| {
        DVec2::new(
            250.0 + 400.0 * fraction(index, axis),
            100.0 + 400.0 * fraction(index, axis + 1),
        )
    };
    for tiling in tilings() {
        let name = &tiling.name;
        let fill = tiling.fill(|index| solid(colour_bytes(index)));
        let builder = |view| plain(fill.clone()).size(WIDTH, HEIGHT).view(view);
        let (mut compared, mut worst) = (0, 0.0_f64);
        let mut start = View::HOME;
        for index in 0..300 {
            let before = build(&tiling.domain, builder(start));
            let (from, to) = (at(index, 1), at(index, 3));
            let Some(end) = before.dragged(start, from, to) else {
                continue;
            };
            let after = build(&tiling.domain, builder(end));
            let clear = [DVec2::X, DVec2::NEG_X, DVec2::Y, DVec2::NEG_Y]
                .iter()
                .all(|step| tile_of(&before, from + *step) == tile_of(&before, from));
            if clear {
                let [first, second] =
                    [(&before, from), (&after, to)].map(|(renderer, position)| {
                        renderer
                            .locate(position, 1, 1)
                            .unwrap_or_else(|| panic!("{name} shows nothing at {position}"))
                    });
                assert_eq!(first.colour(), second.colour(), "{name} drag {index}");
                assert_eq!(first.tile(), second.tile(), "{name} drag {index}");
                let gap = first
                    .picture()
                    .zip(second.picture())
                    .map_or(f64::INFINITY, |(one, other)| one.distance(other));
                worst = worst.max(gap);
                compared += 1;
            }
            start = end;
        }
        println!("{name}: {compared} drags, largest change of the picture point {worst:e}");
        assert!(compared >= 50, "{name}: {compared}");
        assert!(worst <= POINT_BOUND, "{name}: {worst:e}");
    }
}

#[test]
fn the_derivative_of_the_picture_point_has_a_negative_determinant_on_mirrored_tiles_only() {
    const STEP: f64 = 0.5;
    for (signature, expected) in [
        ("*732", true),
        ("*442", true),
        ("*532", true),
        ("732", false),
    ] {
        let domain = domain_with_settings(signature, &[]);
        let fill = Fill::Parity([Colour::WHITE, Colour::BLACK]);
        let renderer = build(&domain, plain(fill).size(SIZE, SIZE));
        let (mut kept, mut mirrored) = (0, 0);
        for position in centres(SIZE, SIZE) {
            let Some(here) = renderer.locate(position, 4, 3) else {
                continue;
            };
            let beside = |step: DVec2| {
                let [ahead, behind] = [position + step, position - step].map(|at| {
                    renderer
                        .locate(at, 4, 3)
                        .filter(|location| location.tile() == here.tile())
                        .and_then(Location::picture)
                });
                Some((ahead? - behind?) / (2.0 * STEP))
            };
            let (Some(across), Some(down)) = (beside(DVec2::X * STEP), beside(DVec2::Y * STEP))
            else {
                continue;
            };
            let determinant = DMat2::from_cols(across, down).determinant();
            assert_eq!(
                determinant > 0.0,
                here.colour() == 0,
                "{signature} at {position}: {determinant}"
            );
            if here.colour() == 0 {
                kept += 1;
            } else {
                mirrored += 1;
            }
        }
        println!("{signature}: {kept} pixels of tiles as painted, {mirrored} of mirrored tiles");
        assert!(kept > 1000 && (mirrored > 1000) == expected);
    }
}

#[test]
fn locate_gives_no_picture_or_tile_where_the_domain_has_no_flat_polygon() {
    for signature in ["*55", "55", "5x", "*", "x", "1"].iter().chain(&FLATLESS) {
        let domain = domain_with_settings(signature, &[]);
        let renderer = build(&domain, plain(Fill::One(Colour::WHITE)));
        assert_eq!(renderer.picture_outline(0, 1, 1), None, "{signature}");
        let mut located = 0;
        for location in centres(SIZE, SIZE).filter_map(|at| renderer.locate(at, 1, 1)) {
            assert_eq!(location.colour(), 0, "{signature}");
            assert_eq!(location.picture(), None, "{signature}");
            assert_eq!(location.tile(), None, "{signature}");
            located += 1;
        }
        assert!(located > 8000, "{signature}: {located}");
    }
}

#[test]
fn locate_gives_a_tile_and_no_picture_for_a_wythoff_fill() {
    let domain = domain_with_settings("*732", &[]);
    let fill = Fill::Wythoff(wythoff_fill(
        wythoff(&domain, [true, true, true]),
        &[colour_bytes(0), colour_bytes(1), colour_bytes(2)],
    ));
    let renderer = build(&domain, plain(fill));
    let mut located = [0; 3];
    for location in centres(SIZE, SIZE).filter_map(|at| renderer.locate(at, 4, 3)) {
        assert_eq!(location.picture(), None);
        assert!(location.tile().is_some());
        located[usize::try_from(location.colour()).unwrap_or(usize::MAX)] += 1;
    }
    assert!(located.iter().all(|&count| count > 100), "{located:?}");
    assert_eq!(renderer.picture_outline(0, 4, 3), None);
}

#[test]
fn locate_gives_nothing_outside_the_model_and_where_the_fold_does_not_converge() {
    let domain = domain_with_settings("*732", &[]);
    let one = || plain(Fill::One(Colour::WHITE));
    let renderer = build(&domain, one());
    for position in [
        DVec2::ZERO,
        DVec2::new(-50.0, 64.0),
        DVec2::new(f64::NAN, 64.0),
        DVec2::new(64.0, f64::INFINITY),
    ] {
        assert!(renderer.locate(position, 1, 1).is_none(), "{position}");
    }
    let stopped = build(&domain, one().max_folds(0));
    let [middle, side] = [DVec2::new(64.0, 64.0), DVec2::new(20.0, 64.0)];
    assert!(stopped.locate(middle, 1, 1).is_some());
    assert!(stopped.locate(side, 1, 1).is_none());
    assert!(renderer.locate(side, 1, 1).is_some());
}

#[test]
fn located_point_of_the_picture_depends_on_the_shape_of_the_picture_and_not_on_its_resolution() {
    for tiling in [
        Tiling::basic("*732", "2a"),
        Tiling::faces("*732", REGULAR, 2),
    ] {
        let renderer = build(
            &tiling.domain,
            plain(tiling.fill(|index| solid(colour_bytes(index)))),
        );
        let at = DVec2::new(53.5, 67.9);
        let point = |width, height| {
            renderer
                .locate(at, width, height)
                .unwrap_or_else(|| panic!("{} shows nothing", tiling.name))
                .picture()
        };
        let (Some(small), Some(large)) = (point(4, 3), point(4000, 3000)) else {
            panic!("{} has no picture point", tiling.name);
        };
        assert!(small.distance(large) < 1e-12, "{small} {large}");
        let tall = point(3, 4).unwrap_or(small);
        assert!(small.distance(tall) > 1e-3, "{small} {tall}");
        for (width, height) in [(0, 5), (5, 0), (0, 0)] {
            assert_eq!(point(width, height), None, "{width}x{height}");
        }
    }
}
