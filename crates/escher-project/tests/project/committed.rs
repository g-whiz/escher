use escher_group::SearchBudget;
use escher_project::{
    FoundArrangement, FoundResult, PageShape, Project, Slot, StoredArrangement, TileColouring,
    Tiles,
};
use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
use escher_scene::{arrangements_of_index, colourings_with, find_by_table};
use glam::DVec3;

use crate::common::{
    Entry, HEXAGONS, JPEG, PNG, TEXT, archive, domain, entries_of, hexagons, kept_upright_project,
    opened, placement, ring, ring_project, several_upright_project, symmetry, text_of,
    upright_project, written,
};

const COLOURING: &[u8] = include_bytes!("files/colouring-1.escher");
const POLYGONS: &[u8] = include_bytes!("files/polygons-1.escher");
const PLAIN: &[u8] = include_bytes!("files/plain-1.escher");
const RING: &[u8] = include_bytes!("files/ring-2.escher");

const UPRIGHT: &[u8] = include_bytes!("files/upright-2.escher");
const PLAIN_UPRIGHT: &[u8] = include_bytes!("files/plain-upright-2.escher");
const SEVERAL_UPRIGHT: &[u8] = include_bytes!("files/several-upright-2.escher");

const COLOURING_TABLE: [u32; 36] = [
    1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 1, 0, 0, 0, 0, 2, 0, 1, 1, 1, 1, 0, 2, 2, 2, 2, 2, 0, 1, 0, 0,
    0, 0, 1, 0,
];
const POLYGONS_TABLE: [u32; 72] = [
    1, 1, 2, 2, 1, 1, 0, 0, 3, 3, 0, 0, 4, 4, 0, 0, 5, 5, 6, 6, 1, 1, 7, 7, 2, 2, 8, 8, 9, 9, 9, 9,
    7, 7, 2, 2, 3, 3, 9, 9, 10, 10, 10, 10, 5, 5, 3, 3, 11, 11, 4, 4, 11, 11, 5, 5, 6, 6, 4, 4, 7,
    7, 11, 11, 6, 6, 8, 8, 10, 10, 8, 8,
];

fn assert_found(found: &FoundResult, id: &str, table: &[u32]) {
    assert_eq!(found.id().to_string(), id);
    assert_eq!(found.table(), table);
}

fn assert_written_alike(file: &[u8], project: &Project) {
    assert_eq!(text_of(&written(project)), in_version_2(&text_of(file)));
}

fn in_version_2(text: &str) -> String {
    text.replacen("\"version\":1,", "\"version\":2,", 1)
        .replacen("\"default\"", "\"upright\"", 1)
}

#[test]
fn the_committed_project_with_a_colouring_opens() {
    let project = opened(COLOURING).expect("the project opens");
    assert_eq!(project.symmetry(), &symmetry("2222", &[1.25, -0.125]));
    let Tiles::Colouring(TileColouring::Found(found)) = project.tiles() else {
        panic!("the project has a found colouring");
    };
    assert_found(found, "3b", &COLOURING_TABLE);
    let slots = [
        Slot::new(
            Colour::from_srgb8(0xe9, 0xc4, 0x6a),
            None,
            PicturePlacement::default(),
        ),
        Slot::new(Colour::WHITE, None, placement([-2.5, 10.0], 0.0, 0.05)),
    ];
    assert_eq!(project.slots(), slots);
    let look = project.look();
    assert_eq!(look.border().to_bits(), 0.0_f64.to_bits());
    assert_eq!(look.border_colour(), Colour::BLACK);
    assert_eq!(look.background(), Colour::from_srgb8(1, 2, 3));
    assert_eq!(look.shading(), Shading::Flat);
    let view = View::new(DVec3::new(1.5, -0.1, 1.0), -7.0, 64.0);
    assert_eq!(project.view(), view.expect("the view is valid"));
    assert_eq!(project.model(), HyperbolicModel::HalfPlane);
    let page = project.page();
    let shape = PageShape::Ratio {
        width: 16,
        height: 9,
    };
    assert_eq!((page.shape(), page.longer()), (shape, 4096));
    assert_eq!((page.typed(), page.samples()), ([300, 200], 4));
    assert_written_alike(COLOURING, &project);
}

#[test]
fn the_committed_project_with_polygons_opens() {
    let project = opened(POLYGONS).expect("the project opens");
    assert_eq!(project.symmetry(), &symmetry("*632", &[]));
    let Tiles::Polygons {
        marks,
        arrangement: StoredArrangement::Found(FoundArrangement::Arranged(found)),
    } = project.tiles()
    else {
        panic!("the project has a found arrangement");
    };
    assert_eq!(*marks, HEXAGONS);
    assert_found(found, "12c", &POLYGONS_TABLE);
    let pictures = project.slots().iter().map(|slot| {
        let picture = slot.picture();
        picture.map(|picture| (picture.name(), &picture.bytes()[..]))
    });
    let fish = Some(("fish \u{1f41f}.png", PNG));
    assert_eq!(
        pictures.collect::<Vec<_>>(),
        [fish, Some(("../bird.jpg", JPEG)), None, fish]
    );
    let first = project.slots().first().map(Slot::placement);
    assert_eq!(first, Some(placement([0.1, 0.0], 0.5, 1.2)));
    let colours = [[42, 157, 143], [0; 3], [255; 3], [0; 3]];
    let found = project.slots().iter().map(|slot| slot.colour().to_srgb8());
    assert_eq!(found.collect::<Vec<_>>(), colours);
    assert_eq!(project.view(), View::HOME);
    assert_eq!(project.model(), HyperbolicModel::Disk);
    assert_eq!(project.page().shape(), PageShape::Window);
    assert_eq!(project.look().border().to_string(), "0.002");
    assert_eq!(project.look().shading(), Shading::Phong);
    assert_written_alike(POLYGONS, &project);
}

#[test]
fn the_committed_project_with_plain_colours_keeps_its_arrangement() {
    let project = opened(PLAIN).expect("the project opens");
    let Tiles::Polygons {
        marks: HEXAGONS,
        arrangement:
            StoredArrangement::Plain {
                kept: Some(FoundArrangement::Arranged(kept)),
            },
    } = project.tiles()
    else {
        panic!("the project has plain colours and an arrangement");
    };
    assert_found(kept, "12c", &POLYGONS_TABLE);
    let polygons = opened(POLYGONS).expect("the project opens");
    assert_eq!(project.slots(), polygons.slots());
    assert_written_alike(PLAIN, &project);
}

#[test]
fn the_committed_project_with_a_ring_opens() {
    assert_eq!(opened(RING), Ok(ring_project()));
    assert_written_alike(RING, &ring_project());
}

#[test]
fn the_committed_projects_with_upright_pictures_open() {
    for (file, project) in [
        (UPRIGHT, upright_project()),
        (SEVERAL_UPRIGHT, several_upright_project()),
    ] {
        assert_eq!(opened(file), Ok(project.clone()));
        assert_written_alike(file, &project);
    }
    assert!(text_of(UPRIGHT).contains("\"arrangement\":\"upright\""));
    let several = text_of(SEVERAL_UPRIGHT);
    assert!(several.contains("\"arrangement\":{\"upright\":{\"id\":\"36"));
}

#[test]
fn the_committed_project_with_plain_colours_keeps_its_upright_pictures() {
    let project = opened(PLAIN_UPRIGHT).expect("the project opens");
    let Tiles::Polygons {
        arrangement:
            StoredArrangement::Plain {
                kept: Some(FoundArrangement::Upright(kept)),
            },
        ..
    } = project.tiles()
    else {
        panic!("the project has plain colours and upright pictures");
    };
    assert_eq!(kept.id().colours(), 36);
    assert_eq!(project, kept_upright_project());
    let several = opened(SEVERAL_UPRIGHT).expect("the project opens");
    assert_eq!(project.slots(), several.slots());
    assert_written_alike(PLAIN_UPRIGHT, &project);
}

#[test]
fn a_ring_keeps_the_values_that_are_left_to_the_program() {
    for (text, model) in [
        ("{}", ring(None, None)),
        ("{\"side\":0}", ring(Some(0), None)),
        ("{\"repeats\":255}", ring(None, Some(255))),
    ] {
        let project = opened_with(RING, &[("{\"side\":1,\"repeats\":9}", text)]);
        assert_eq!(project.model(), model);
    }
}

fn opened_with(file: &[u8], changes: &[(&str, &str)]) -> Project {
    let mut entries: Vec<Entry> = entries_of(file)
        .iter()
        .map(|(name, data)| Entry::new(name, data))
        .collect();
    let mut text = text_of(file);
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    entries[0] = Entry::new(TEXT, text.as_bytes());
    let project = opened(&archive(&entries)).expect("the project opens");
    assert_eq!(text_of(&written(&project)), in_version_2(&text));
    project
}

fn found_text(file: &[u8]) -> String {
    let text = text_of(file);
    let (_, rest) = text.split_once("{\"id\"").expect("the text has an id");
    let (found, _) = rest.split_once('}').expect("the id has an end");
    format!("{{\"id\"{found}}}")
}

#[test]
fn every_name_in_the_text_has_its_value() {
    let found = found_text(COLOURING);
    for (name, colouring) in [
        ("\"one\"", TileColouring::One),
        ("\"parity\"", TileColouring::Parity),
    ] {
        let project = opened_with(COLOURING, &[(&found, name)]);
        assert_eq!(project.tiles(), &Tiles::Colouring(colouring));
    }
    let found = found_text(POLYGONS);
    for (name, arrangement) in [
        ("\"plain\"", StoredArrangement::Plain { kept: None }),
        ("\"default\"", StoredArrangement::Upright),
    ] {
        for (digits, marks) in [
            ("\"100\"", [true, false, false]),
            ("\"001\"", [false, false, true]),
            ("\"110\"", [true, true, false]),
        ] {
            let project = opened_with(POLYGONS, &[(&found, name), ("\"010\"", digits)]);
            let arrangement = arrangement.clone();
            assert_eq!(project.tiles(), &Tiles::Polygons { marks, arrangement });
        }
    }
    for (name, model) in [
        ("\"disk\"", HyperbolicModel::Disk),
        ("\"klein\"", HyperbolicModel::Klein),
        ("\"half-plane\"", HyperbolicModel::HalfPlane),
        ("\"band\"", HyperbolicModel::Band),
    ] {
        let project = opened_with(POLYGONS, &[("\"disk\"", name)]);
        assert_eq!(project.model(), model);
    }
    for (name, shading) in [("\"phong\"", Shading::Phong), ("\"flat\"", Shading::Flat)] {
        let project = opened_with(POLYGONS, &[("\"phong\"", name)]);
        assert_eq!(project.look().shading(), shading);
    }
    let ratio = PageShape::Ratio {
        width: 3,
        height: 2,
    };
    for (name, shape) in [
        ("\"window\"", PageShape::Window),
        ("\"typed\"", PageShape::Typed),
        ("{\"width\":3,\"height\":2}", ratio),
    ] {
        let project = opened_with(POLYGONS, &[("\"window\"", name)]);
        assert_eq!(project.page().shape(), shape);
    }
}

#[test]
fn the_tables_of_the_committed_projects_still_name_a_result() {
    let torus = domain(&symmetry("2222", &[1.25, -0.125]));
    let colourings = colourings_with(&torus, 3, SearchBudget::DEFAULT);
    let colourings = colourings.expect("the search runs");
    assert!(find_by_table(&colourings, &COLOURING_TABLE).is_some());
    let arrangements = arrangements_of_index(&hexagons(), 12, SearchBudget::DEFAULT);
    let arrangements = arrangements.expect("the search runs");
    assert!(find_by_table(&arrangements, &POLYGONS_TABLE).is_some());
}
