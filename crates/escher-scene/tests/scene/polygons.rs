use escher_group::{ColouringId, SearchBudget};
use escher_render::{FaceType, Paint};
use escher_scene::{
    ArrangementChoice, ErrorKind, PolygonArrangement, PolygonColouring, PolygonColourings,
    PolygonTiling, arrangements_of_index, default_colours, picture_count, whole_face,
    whole_face_fill,
};

use crate::common::{budget, domain, kind_of};

fn tilings(signature: &str) -> Vec<PolygonTiling> {
    PolygonTiling::all(&domain(signature)).expect("the polygons can be computed")
}

fn names(signature: &str) -> Vec<String> {
    tilings(signature).iter().map(ToString::to_string).collect()
}

fn tiling(signature: &str, name: &str) -> PolygonTiling {
    tilings(signature)
        .into_iter()
        .find(|tiling| tiling.to_string() == name)
        .expect("the signature has the tiling")
}

fn colourings(signature: &str, name: &str, pictures: u32) -> PolygonColourings {
    let found = tiling(signature, name).colourings(pictures, SearchBudget::DEFAULT);
    let found = found.expect("the search runs");
    assert!(found.is_complete(), "{signature} {name} {pictures}");
    found
}

fn turning_ids(colouring: &PolygonColouring) -> Vec<String> {
    let turnings = colouring.turnings().iter();
    turnings.map(|turning| turning.id().to_string()).collect()
}

fn paints(count: u32) -> Vec<Paint> {
    default_colours(count)
        .expect("there are enough default colours")
        .into_iter()
        .map(Paint::Solid)
        .collect()
}

fn regular_names(signature: &str) -> Vec<String> {
    let mut names = names(signature);
    names.retain(|name| name.starts_with('{'));
    names
}

fn sides(tiling: &PolygonTiling) -> Vec<u32> {
    tiling.kinds().iter().map(|kind| kind.sides()).collect()
}

#[test]
fn all_lists_a_regular_tiling_and_its_dual_before_the_tilings_with_several_kinds() {
    let several = ["001", "011", "101", "110", "111"];
    for (signature, regular) in [
        ("*732", ["{7,3}", "{3,7}"]),
        ("*237", ["{7,3}", "{3,7}"]),
        ("*642", ["{6,4}", "{4,6}"]),
        ("*432", ["{4,3}", "{3,4}"]),
    ] {
        let expected: Vec<&str> = regular.into_iter().chain(several).collect();
        assert_eq!(names(signature), expected, "{signature}");
    }
}

#[test]
fn all_lists_one_of_the_tilings_that_an_exchange_of_equal_corners_joins() {
    for (signature, expected) in [
        ("*442", ["{4,4}", "001", "011", "110", "111"].as_slice()),
        ("*332", &["{3,3}", "001", "011", "110", "111"]),
        ("*333", &["010", "011", "111"]),
        ("*444", &["010", "011", "111"]),
        ("*433", &["010", "100", "011", "101", "111"]),
        ("*443", &["010", "001", "011", "110", "111"]),
        ("*522", &["101", "111"]),
        ("*222", &["111"]),
    ] {
        assert_eq!(names(signature), expected, "{signature}");
    }
}

#[test]
fn the_listed_tiling_stands_for_the_marks_that_an_exchange_carries_into_its_own() {
    for signature in ["*442", "*333", "*433", "*443", "*522", "*732"] {
        let domain = domain(signature);
        let tilings = tilings(signature);
        for number in 1..8_u8 {
            let marks = [4, 2, 1].map(|bit| number & bit != 0);
            let standing: Vec<_> = tilings
                .iter()
                .filter(|tiling| tiling.stands_for(marks))
                .collect();
            let Ok(face) = whole_face(&domain, marks) else {
                assert!(standing.is_empty(), "{signature} {marks:?}");
                continue;
            };
            let [tiling] = standing.as_slice() else {
                panic!("{signature} {marks:?} has {} tilings", standing.len());
            };
            let shapes = |kinds: &[FaceType]| {
                let shapes = kinds.iter().map(|kind| (kind.order(), kind.sides()));
                let mut shapes: Vec<_> = shapes.collect();
                shapes.sort_unstable();
                shapes
            };
            assert_eq!(
                shapes(tiling.kinds()),
                shapes(face.face_types()),
                "{signature} {marks:?}"
            );
        }
    }
}

#[test]
fn all_lists_regular_polygons_with_any_number_of_sides() {
    assert_eq!(regular_names("*(33)32"), ["{33,3}", "{3,33}"]);
    assert_eq!(regular_names("*(33)(33)2"), ["{33,33}"]);
    assert_eq!(regular_names("*(100)32"), ["{100,3}", "{3,100}"]);
}

#[test]
fn polygons_with_too_many_sides_for_a_search_offer_the_upright_pictures_only() {
    let domain = domain("*(33)32");
    let tilings = PolygonTiling::all(&domain).expect("the tilings are listed");
    assert_eq!(tilings[0].picture_counts(), [1]);
    let found = tilings[0].colourings(1, SearchBudget::DEFAULT);
    let found = found.expect("nothing is searched");
    assert!(found.is_complete() && found.list().is_empty());
}

#[test]
fn all_is_empty_for_a_domain_that_is_no_triangle_of_mirrors() {
    for signature in ["732", "*55", "*2222", "3*3", "o", "1"] {
        assert_eq!(names(signature), [""; 0], "{signature}");
    }
}

#[test]
fn kinds_are_the_polygons_around_the_corners() {
    for (signature, expected) in [
        (
            "*632",
            [
                ("{6,3}", [6].as_slice()),
                ("{3,6}", &[3]),
                ("001", &[6, 3]),
                ("011", &[12, 3]),
                ("101", &[6, 6]),
                ("110", &[6, 3, 4]),
                ("111", &[12, 6, 4]),
            ],
        ),
        (
            "*532",
            [
                ("{5,3}", [5].as_slice()),
                ("{3,5}", &[3]),
                ("001", &[5, 3]),
                ("011", &[10, 3]),
                ("101", &[5, 6]),
                ("110", &[5, 3, 4]),
                ("111", &[10, 6, 4]),
            ],
        ),
    ] {
        let found: Vec<_> = tilings(signature)
            .iter()
            .map(|tiling| (tiling.to_string(), sides(tiling)))
            .collect();
        let expected = expected.map(|(name, sides)| (name.to_owned(), sides.to_vec()));
        assert_eq!(found, expected, "{signature}");
    }
}

#[test]
fn the_kinds_and_marks_are_those_of_the_polygons() {
    let domain = domain("*732");
    for tiling in tilings("*732") {
        let face = whole_face(&domain, tiling.marks()).expect("the polygons take pictures");
        assert_eq!(face.face_types(), tiling.kinds(), "{tiling}");
    }
}

#[test]
fn upright_pictures_need_one_paint_for_each_kind_on_every_tiling() {
    for (signature, name, expected) in [
        ("*732", "{7,3}", ["A"].as_slice()),
        ("*(100)32", "{100,3}", &["A"]),
        ("*732", "101", &["0A", "1A"]),
        ("*332", "110", &["0A", "1A", "2A"]),
        ("*(50)(50)2", "111", &["0A", "1A", "2A"]),
    ] {
        let tiling = tiling(signature, name);
        let pictures = tiling.upright_pictures();
        let list = pictures.list();
        let names: Vec<_> = list.iter().map(escher_scene::Picture::name).collect();
        assert_eq!(names, expected, "{signature} {name}");
        let count = pictures.count();
        assert_eq!(tiling.picture_counts().first(), Some(&count));
        let fill = kind_of(tiling.upright_fill(paints(count)));
        let face = whole_face(&domain(signature), tiling.marks()).expect("the polygons exist");
        let expected = whole_face_fill(face, ArrangementChoice::Upright, paints(count), budget(1));
        assert_eq!(fill, kind_of(expected), "{signature} {name}");
        assert_eq!(
            kind_of(tiling.upright_fill(paints(count + 1))),
            Err(ErrorKind::PaintCount {
                needed: count,
                given: paints(count + 1).len()
            })
        );
    }
}

#[test]
fn as_many_pictures_as_kinds_have_one_colouring_with_every_arrangement_as_a_turning() {
    for (signature, name, expected) in [
        (
            "*632",
            "{6,3}",
            ["12a", "12b", "12c", "12d", "12e", "12f", "12g"].as_slice(),
        ),
        ("*732", "{7,3}", &["14a", "14b", "14c"]),
        ("*532", "{5,3}", &["10a"]),
        ("*532", "{3,5}", &[]),
        ("*632", "101", &[]),
        ("*732", "111", &[]),
        ("*(100)32", "{100,3}", &[]),
    ] {
        let kinds = tiling(signature, name).upright_pictures().count();
        let found = colourings(signature, name, kinds);
        let ids: Vec<_> = found.list().iter().map(turning_ids).collect();
        if expected.is_empty() {
            assert_eq!(ids, [[""; 0]; 0], "{signature} {name}");
        } else {
            assert_eq!(ids, [expected], "{signature} {name}");
        }
    }
}

#[test]
fn colourings_keep_equal_pictures_apart_and_count_the_turnings_as_one() {
    let counts = |signature, name, numbers: &[u32]| -> Vec<(usize, usize)> {
        numbers
            .iter()
            .map(|&pictures| {
                let found = colourings(signature, name, pictures);
                let turnings = found.list().iter().map(|one| one.turnings().len());
                (turnings.sum(), found.list().len())
            })
            .collect()
    };
    assert_eq!(
        counts("*442", "{4,4}", &[2, 3, 4, 5, 6, 7, 8]),
        [(6, 1), (2, 1), (13, 8), (3, 2), (16, 11), (3, 2), (22, 17)]
    );
    assert_eq!(counts("*632", "{6,3}", &[2, 3]), [(0, 0), (2, 1)]);
    assert_eq!(counts("*632", "{3,6}", &[2]), [(3, 1)]);
    assert_eq!(counts("*732", "{7,3}", &[2, 3, 4]), [(0, 0); 3]);
}

#[test]
fn turnings_are_valid_and_in_the_order_of_their_ids() {
    for (signature, name, pictures) in [
        ("*632", "{6,3}", 1),
        ("*442", "{4,4}", 2),
        ("*442", "{4,4}", 4),
        ("*632", "{3,6}", 6),
    ] {
        for colouring in colourings(signature, name, pictures).list() {
            let turnings = colouring.turnings();
            let ids: Vec<ColouringId> = turnings.iter().map(PolygonArrangement::id).collect();
            assert!(ids.is_sorted(), "{signature} {name} {ids:?}");
            assert!(turnings.iter().all(PolygonArrangement::is_valid));
        }
    }
}

#[test]
fn several_upright_pictures_keep_the_pictures_of_the_id_and_check_the_number_of_paints() {
    for (signature, name, count) in [
        ("*442", "{4,4}", 2),
        ("*732", "{3,7}", 3),
        ("*632", "001", 3),
    ] {
        let tiling = tiling(signature, name);
        let found = tiling.arrangements(count, SearchBudget::DEFAULT);
        let found = found.expect("the search runs").list()[0].clone();
        let found = tiling.arrangement(found).expect("the arrangement fits");
        let face = whole_face(&domain(signature), tiling.marks()).expect("the polygons exist");
        let choice = ArrangementChoice::UprightIn(found.id());
        assert_eq!(picture_count(&face, choice).ok(), Some(count));
        let fill = |given, budget| {
            let face = face.clone();
            kind_of(whole_face_fill(face, choice, paints(given), budget))
        };
        let upright = kind_of(found.upright_fill(paints(count)));
        assert_eq!(upright, fill(count, SearchBudget::DEFAULT));
        assert_ne!(upright, kind_of(found.fill(paints(count))));
        let refused = Err(ErrorKind::PaintCount {
            needed: count,
            given: paints(count + 1).len(),
        });
        assert_eq!(kind_of(found.upright_fill(paints(count + 1))), refused);
        assert_eq!(fill(count + 1, budget(1)), refused);
    }
}

#[test]
fn a_stopped_search_gives_an_incomplete_list_of_colourings() {
    let found = tiling("*732", "{7,3}").colourings(1, budget(1));
    let found = found.expect("a stopped search is no error");
    assert_eq!((found.list().len(), found.is_complete()), (0, false));
}

#[test]
fn fill_is_the_picture_fill_of_the_id_and_checks_the_number_of_paints() {
    for (signature, name, count) in [
        ("*732", "{7,3}", 1),
        ("*732", "{3,7}", 3),
        ("*632", "001", 3),
    ] {
        let tiling = tiling(signature, name);
        let found = tiling.arrangements(count, SearchBudget::DEFAULT);
        let found = found.expect("the search runs").list()[0].clone();
        let found = tiling.arrangement(found).expect("the arrangement fits");
        let face = whole_face(&domain(signature), tiling.marks()).expect("the polygons exist");
        let choice = found.id().into();
        let expected = whole_face_fill(face, choice, paints(count), SearchBudget::DEFAULT);
        assert_eq!(kind_of(found.fill(paints(count))), kind_of(expected));
        assert_eq!(
            kind_of(found.fill(paints(count + 1))),
            Err(ErrorKind::PaintCount {
                needed: count,
                given: paints(count + 1).len()
            })
        );
    }
}

#[test]
fn arrangements_lists_those_of_the_index_with_that_number_of_pictures() {
    for (signature, name, numbers) in [
        ("*632", "{6,3}", [(1, 12), (2, 24), (3, 36)].as_slice()),
        ("*632", "001", &[(3, 12), (6, 24), (9, 36), (12, 48)]),
        ("*732", "001", &[(10, 42)]),
    ] {
        let tiling = tiling(signature, name);
        let face = whole_face(&domain(signature), tiling.marks()).expect("the polygons exist");
        let counts = tiling.picture_counts();
        let kinds = tiling.upright_pictures().count();
        let further = numbers.iter().map(|&(number, _)| number);
        let further = further.filter(|&number| number > kinds);
        let expected: Vec<_> = core::iter::once(kinds).chain(further).collect();
        assert_eq!(counts[..expected.len()], expected, "{signature} {name}");
        for &(number, index) in numbers {
            let found = tiling.arrangements(number, SearchBudget::DEFAULT);
            let found = found.expect("the search runs");
            let expected = arrangements_of_index(&face, index, SearchBudget::DEFAULT);
            assert_eq!(found, expected.expect("the search runs"), "{signature}");
            for arrangement in found.list() {
                let edges = face.edges(arrangement).expect("the arrangement fits");
                let taken = tiling.arrangement(arrangement.clone());
                let taken = taken.expect("the arrangement fits");
                assert_eq!(taken.id(), arrangement.id());
                assert_eq!(taken.pictures().count(), number);
                assert_eq!(
                    taken.has_mirrored_neighbour(),
                    edges.iter().any(|meeting| meeting.mirrored())
                );
            }
        }
    }
}

#[test]
fn a_number_without_arrangements_and_the_arrangement_of_another_tiling_are_refused() {
    let hexagons = tiling("*632", "{6,3}");
    let heptagons = tiling("*732", "{7,3}");
    let polygons = tiling("*732", "111");
    for (tiling, pictures) in [(&hexagons, 0), (&hexagons, 13), (&polygons, 41)] {
        let expected = Some(ErrorKind::InvalidPictureCount { pictures });
        let refused = kind_of(tiling.arrangements(pictures, SearchBudget::DEFAULT));
        assert_eq!(refused.err(), expected, "{tiling}");
        let refused = kind_of(tiling.colourings(pictures, SearchBudget::DEFAULT));
        assert_eq!(refused.err(), expected, "{tiling}");
    }
    assert_eq!(polygons.picture_counts(), [3]);
    let refused = kind_of(polygons.arrangements(3, SearchBudget::DEFAULT));
    assert_eq!(
        refused.err(),
        Some(ErrorKind::InvalidPictureCount { pictures: 3 })
    );
    let found = heptagons.arrangements(1, SearchBudget::DEFAULT);
    let found = found.expect("the search runs").list()[0].clone();
    let refused = kind_of(hexagons.arrangement(found));
    assert_eq!(refused.err(), Some(ErrorKind::Library));
}
