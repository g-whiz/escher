use std::io::{self, BufWriter, Write};
use std::sync::{Arc, LazyLock};

use escher_domain::parameters;
use escher_group::SearchBudget;
use escher_project::{
    ErrorKind, FoundArrangement, FoundResult, Look, Page, PageShape, Picture, Project, Slot,
    StoredArrangement, Symmetry, TileColouring, Tiles, write,
};
use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
use escher_scene::{arrangements_of_index, whole_face};
use glam::DVec3;
use proptest::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
use proptest::prelude::*;
use proptest::sample::select;

use crate::common::{
    HEXAGONS, JPEG, PNG, arrangements, coloured_project, colourings, domain, entries_of, opened,
    picture, placement, plain_project, polygon_project, ring, symmetry, written,
};

static TILES: LazyLock<Vec<Tiles>> = LazyLock::new(|| {
    let found = colourings(&symmetry("*442", &[]), 4);
    let arranged = arrangements(24);
    let mut tiles = vec![
        Tiles::Colouring(TileColouring::One),
        Tiles::Colouring(TileColouring::Parity),
    ];
    let found = found.iter().map(FoundResult::new);
    tiles.extend(found.map(|found| Tiles::Colouring(TileColouring::Found(found))));
    let arrangements = arranged
        .iter()
        .map(FoundResult::new)
        .flat_map(|found| {
            [
                FoundArrangement::Arranged(found.clone()),
                FoundArrangement::Upright(found),
            ]
        })
        .map(StoredArrangement::Found)
        .chain([
            StoredArrangement::Plain { kept: None },
            StoredArrangement::Plain {
                kept: arranged
                    .last()
                    .map(|found| FoundArrangement::Arranged(FoundResult::new(found))),
            },
            StoredArrangement::Plain {
                kept: arranged
                    .last()
                    .map(|found| FoundArrangement::Upright(FoundResult::new(found))),
            },
            StoredArrangement::Upright,
        ]);
    for (place, arrangement) in arrangements.enumerate() {
        let marks = [1, 2, 4].map(|digit| (place % 7 + 1) & digit != 0);
        tiles.push(Tiles::Polygons { marks, arrangement });
    }
    tiles
});

fn number() -> impl Strategy<Value = f64> {
    POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO
}

fn symmetries() -> impl Strategy<Value = Symmetry> {
    let texts = ["*732", "*2222", "o", "*3333", "*22222222", "532", "4*3"];
    select(texts.to_vec()).prop_flat_map(|text| {
        let specs = parameters(&text.parse().expect("the signature is valid"));
        let values: Vec<_> = specs
            .iter()
            .map(|spec| spec.minimum()..=spec.maximum())
            .collect();
        values.prop_map(move |values| symmetry(text, &values))
    })
}

fn colours() -> impl Strategy<Value = Colour> {
    any::<[u8; 3]>().prop_map(|[red, green, blue]| Colour::from_srgb8(red, green, blue))
}

fn pictures() -> impl Strategy<Value = Picture> {
    let bytes = proptest::collection::vec(any::<u8>(), 0..3);
    (select(&[PNG, JPEG][..]), bytes, any::<String>())
        .prop_map(|(start, end, name)| picture(&name, &[start, &end].concat()))
}

fn slots() -> impl Strategy<Value = Vec<Slot>> {
    let placements = ([-10.0..=10.0, -10.0..=10.0], number(), 0.05..=20.0)
        .prop_map(|(offset, angle, scale)| placement(offset, angle, scale));
    let slot = (colours(), proptest::option::of(pictures()), placements);
    let slot = slot.prop_map(|(colour, picture, placement)| Slot::new(colour, picture, placement));
    proptest::collection::vec(slot, 0..=12)
}

fn looks() -> impl Strategy<Value = Look> {
    let shading = select(&[Shading::Phong, Shading::Flat][..]);
    (number(), colours(), colours(), shading)
        .prop_map(|(border, line, back, shading)| Look::new(border, line, back, shading))
}

fn views() -> impl Strategy<Value = (View, HyperbolicModel)> {
    let plain = [
        HyperbolicModel::Disk,
        HyperbolicModel::Klein,
        HyperbolicModel::HalfPlane,
        HyperbolicModel::Band,
    ];
    let rings = any::<(Option<u32>, Option<u8>)>().prop_map(|(side, repeats)| ring(side, repeats));
    let models = prop_oneof![4 => select(plain.to_vec()), 1 => rings];
    let centre = [number(), number(), number()];
    (centre, number(), 0.25..=64.0, models).prop_map(|(centre, turn, zoom, model)| {
        let view = View::new(DVec3::from_array(centre), turn, zoom);
        (view.expect("the view is valid"), model)
    })
}

fn pages() -> impl Strategy<Value = Page> {
    let shape = prop_oneof![
        Just(PageShape::Window),
        Just(PageShape::Typed),
        any::<[u32; 2]>().prop_map(|[width, height]| PageShape::Ratio { width, height }),
    ];
    (shape, any::<u32>(), any::<[u32; 2]>(), any::<u32>())
        .prop_map(|(shape, longer, typed, samples)| Page::new(shape, longer, typed, samples))
}

pub(crate) fn projects() -> impl Strategy<Value = Project> {
    let tiles = select(TILES.as_slice());
    (symmetries(), tiles, slots(), looks(), views(), pages()).prop_map(
        |(symmetry, tiles, slots, look, (view, model), page)| {
            Project::new(symmetry, tiles, slots, look, view, model, page)
                .expect("the project is valid")
        },
    )
}

proptest! {
    #[test]
    fn a_written_project_opens_with_the_same_contents(project in projects()) {
        let file = written(&project);
        let again = opened(&file);
        prop_assert_eq!(again.as_ref(), Ok(&project));
        prop_assert_eq!(again.map(|project| written(&project)), Ok(file));
    }
}

#[test]
fn every_kind_of_tiles_comes_back() {
    let base = coloured_project();
    for tiles in TILES.iter() {
        let project = Project::new(
            base.symmetry().clone(),
            tiles.clone(),
            Vec::new(),
            base.look(),
            base.view(),
            base.model(),
            base.page(),
        );
        let project = project.expect("the project is valid");
        assert_eq!(project.tiles(), tiles);
        assert_eq!(opened(&written(&project)), Ok(project));
    }
}

#[test]
fn a_picture_that_several_slots_show_is_stored_and_loaded_once() {
    let project = polygon_project();
    let entries = entries_of(&written(&project));
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["project.json", "pictures/1.png", "pictures/2.jpg"]);
    assert_eq!((&entries[1].1[..], &entries[2].1[..]), (PNG, JPEG));

    let again = opened(&written(&project)).expect("the project opens");
    let bytes = |index: usize| {
        let picture = again.slots()[index].picture();
        picture.expect("the slot has a picture").bytes()
    };
    assert!(Arc::ptr_eq(bytes(0), bytes(3)));
    assert_eq!(again, project);
}

#[test]
fn equal_pictures_with_different_names_share_an_entry_and_keep_their_names() {
    let slot = |name| {
        let picture = Some(picture(name, PNG));
        Slot::new(Colour::WHITE, picture, PicturePlacement::default())
    };
    let base = coloured_project();
    let project = Project::new(
        base.symmetry().clone(),
        base.tiles().clone(),
        vec![slot("one.png"), slot("other.png")],
        base.look(),
        base.view(),
        base.model(),
        base.page(),
    );
    let file = written(&project.expect("the project is valid"));
    assert_eq!(entries_of(&file).len(), 2);
    let again = opened(&file).expect("the project opens");
    let names = again.slots().iter().filter_map(Slot::picture);
    let names: Vec<&str> = names.map(Picture::name).collect();
    assert_eq!(names, ["one.png", "other.png"]);
}

fn with(tiles: Tiles, slots: usize, border: f64, centre: DVec3) -> Result<Project, String> {
    let base = coloured_project();
    let look = base.look();
    Project::new(
        base.symmetry().clone(),
        tiles,
        vec![Slot::new(Colour::WHITE, None, PicturePlacement::default()); slots],
        Look::new(
            border,
            look.border_colour(),
            look.background(),
            look.shading(),
        ),
        View::new(centre, 0.0, 1.0).expect("the view is valid"),
        base.model(),
        base.page(),
    )
    .map_err(|error| {
        assert_eq!(error.kind(), ErrorKind::InvalidValue);
        error.to_string()
    })
}

#[test]
fn a_project_refuses_what_a_file_cannot_hold() {
    let one = || Tiles::Colouring(TileColouring::One);
    let refused = |reason: &str| Err(format!("cannot describe project: {reason}"));
    assert!(with(one(), 12, 0.0, DVec3::Z).is_ok());
    assert_eq!(
        with(one(), 13, 0.0, DVec3::Z),
        refused("there are 13 slots, more than 12")
    );
    for border in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            with(one(), 1, border, DVec3::Z),
            refused("the width of the border is not finite")
        );
    }
    assert_eq!(
        with(one(), 1, 0.0, DVec3::new(0.0, f64::NAN, 1.0)),
        refused("the centre of the view is not finite")
    );
    let domain = domain(&symmetry("*632", &[]));
    let face = whole_face(&domain, [true; 3]).expect("the polygons exist");
    let found = arrangements_of_index(&face, 72, SearchBudget::DEFAULT);
    let found = FoundResult::new(&found.expect("the search runs").list()[0]);
    assert_eq!(
        with(
            Tiles::Colouring(TileColouring::Found(found)),
            1,
            0.0,
            DVec3::Z
        ),
        refused("the colouring has too many colours")
    );
}

#[test]
fn a_found_colouring_with_one_or_two_colours_has_its_name() {
    let symmetry = symmetry("*442", &[]);
    for (colours, expected) in [(1, TileColouring::One), (2, TileColouring::Parity)] {
        let found = FoundResult::new(&colourings(&symmetry, colours)[0]);
        let tiles = Tiles::Colouring(TileColouring::Found(found));
        let project = with(tiles, 0, 0.0, DVec3::Z).expect("the project is valid");
        assert_eq!(project.tiles(), &Tiles::Colouring(expected));
    }
}

#[test]
fn a_symmetry_needs_one_value_in_range_for_each_shape_parameter() {
    for (text, shape, expected) in [
        (
            "*2222",
            [].as_slice(),
            "the signature *2222 has 1 shape parameters, not 0",
        ),
        (
            "*732",
            &[1.0],
            "the signature *732 has 0 shape parameters, not 1",
        ),
        (
            "o",
            &[9.0, 0.0],
            "the shape parameter aspect is not between 0.125 and 8",
        ),
        (
            "o",
            &[1.0, f64::NAN],
            "the shape parameter skew is not between -0.5 and 0.5",
        ),
    ] {
        let signature = text.parse().expect("the signature is valid");
        let refused = Symmetry::new(signature, shape.to_vec());
        let refused = refused.map_err(|error| error.to_string());
        assert_eq!(refused, Err(format!("cannot describe project: {expected}")));
    }
}

#[derive(Debug)]
struct Full(usize);

impl Write for Full {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if buffer.len() > self.0 {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.0 -= buffer.len();
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn write_reports_the_error_of_the_writer_wherever_it_fails() {
    let project = polygon_project();
    let length = written(&project).len();
    assert!(write(&project, Full(length)).is_ok());
    for space in 0..length {
        let error = write(&project, Full(space)).expect_err("the writer is full");
        assert_eq!(error.kind(), ErrorKind::Write);
        assert_eq!(
            error.to_string(),
            "cannot write project: the file cannot be written"
        );
        let source = core::error::Error::source(&error);
        let source = source.and_then(|source| source.downcast_ref::<io::Error>());
        assert_eq!(
            source.map(io::Error::kind),
            Some(io::ErrorKind::StorageFull)
        );
    }
}

#[derive(Debug)]
struct FullAtTheEnd(Vec<u8>);

impl Write for FullAtTheEnd {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::ErrorKind::StorageFull.into())
    }
}

#[test]
fn write_reports_an_error_that_shows_only_in_the_flush() {
    let project = polygon_project();
    let length = written(&project).len();
    let buffered = BufWriter::with_capacity(2 * length, Full(length - 1));
    let errors = [
        write(&project, buffered),
        write(&project, FullAtTheEnd(Vec::new())),
    ];
    for error in errors {
        let error = error.expect_err("the flush fails");
        assert_eq!(error.kind(), ErrorKind::Write);
        let source = core::error::Error::source(&error);
        let source = source.and_then(|source| source.downcast_ref::<io::Error>());
        let kind = source.map(io::Error::kind);
        assert_eq!(kind, Some(io::ErrorKind::StorageFull));
    }
}

#[test]
fn twelve_different_pictures_come_back() {
    let slots = (1..=12_u8).map(|number| {
        let (start, end) = if number % 2 == 0 {
            (PNG, "png")
        } else {
            (JPEG, "jpg")
        };
        let bytes = [start, &[number]].concat();
        let shown = picture(&format!("{number}.{end}"), &bytes);
        Slot::new(Colour::WHITE, Some(shown), PicturePlacement::default())
    });
    let first = polygon_project();
    let project = Project::new(
        first.symmetry().clone(),
        first.tiles().clone(),
        slots.collect(),
        first.look(),
        first.view(),
        first.model(),
        first.page(),
    );
    let project = project.expect("the project is valid");
    let file = written(&project);
    let names: Vec<String> = entries_of(&file)
        .into_iter()
        .skip(1)
        .map(|(name, _)| name)
        .collect();
    let expected: Vec<String> = (1..=12)
        .map(|number| {
            let end = if number % 2 == 0 { "png" } else { "jpg" };
            format!("pictures/{number}.{end}")
        })
        .collect();
    assert_eq!(names, expected);
    assert_eq!(opened(&file), Ok(project));
}

#[test]
fn only_a_change_of_the_view_is_no_work() {
    let first = polygon_project();
    let other = coloured_project();
    let picks = |picked: usize| {
        let pick = |place| if place == picked { &other } else { &first };
        Project::new(
            first.symmetry().clone(),
            pick(0).tiles().clone(),
            pick(1).slots().to_vec(),
            pick(2).look(),
            pick(3).view(),
            pick(4).model(),
            pick(5).page(),
        )
        .expect("the project is valid")
    };
    for picked in 0..6 {
        let changed = picks(picked);
        assert_ne!(changed, first);
        assert_eq!(changed.has_same_work_as(&first), picked == 3, "{picked}");
    }
    let turned = Project::new(
        symmetry("*442", &[]),
        first.tiles().clone(),
        first.slots().to_vec(),
        first.look(),
        first.view(),
        first.model(),
        first.page(),
    );
    let turned = turned.expect("the project is valid");
    assert!(!turned.has_same_work_as(&first));
    let plain = plain_project();
    let forgotten = Tiles::Polygons {
        marks: HEXAGONS,
        arrangement: StoredArrangement::Plain { kept: None },
    };
    let forgotten = Project::new(
        plain.symmetry().clone(),
        forgotten,
        plain.slots().to_vec(),
        plain.look(),
        plain.view(),
        plain.model(),
        plain.page(),
    );
    let forgotten = forgotten.expect("the project is valid");
    assert!(!forgotten.has_same_work_as(&plain));
}

#[test]
fn a_picture_shows_its_length_and_not_its_bytes_in_debug_text() {
    let text = format!("{:?}", picture("a.png", PNG));
    assert_eq!(text, "Picture { name: \"a.png\", length: 17, format: Png }");
}
