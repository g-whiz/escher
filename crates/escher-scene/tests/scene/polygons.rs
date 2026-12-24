use escher_group::SearchBudget;
use escher_render::{FaceType, Paint};
use escher_scene::{
    ErrorKind, PictureRefusal, PolygonArrangement, PolygonTiling, arrangements_of_index,
    default_colours, whole_face, whole_face_fill,
};

use crate::common::{budget, domain, kind_of};

fn tilings(signature: &str) -> Vec<PolygonTiling> {
    PolygonTiling::all(&domain(signature)).expect("the polygons can be computed")
}

fn names(signature: &str) -> Vec<String> {
    tilings(signature).iter().map(ToString::to_string).collect()
}

fn default_of(
    signature: &str,
    name: &str,
    budget: SearchBudget,
) -> Result<PolygonArrangement, ErrorKind> {
    let tiling = tilings(signature)
        .into_iter()
        .find(|tiling| tiling.to_string() == name)
        .expect("the signature has the tiling");
    kind_of(tiling.default_arrangement(budget))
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
fn all_leaves_out_regular_polygons_with_more_than_32_sides() {
    assert_eq!(regular_names("*(32)32"), ["{32,3}", "{3,32}"]);
    assert_eq!(regular_names("*(33)32"), ["{3,33}"]);
    assert_eq!(regular_names("*(33)(33)2"), [""; 0]);
    assert_eq!(names("*(33)(33)2"), ["001", "011", "110", "111"]);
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
fn a_tiling_takes_pictures_when_few_enough_can_cover_it() {
    let too_many = |fewest| Some(PictureRefusal::TooManyPictures { fewest, most: 12 });
    for (signature, name, refusal) in [
        ("*732", "{7,3}", None),
        ("*632", "001", None),
        ("*632", "111", None),
        ("*642", "111", None),
        ("*732", "111", too_many(41)),
        ("*532", "111", too_many(31)),
        ("*(50)(50)2", "001", Some(PictureRefusal::TooManySides)),
        ("*(50)(50)2", "110", too_many(27)),
    ] {
        let tilings = tilings(signature);
        let tiling = tilings.iter().find(|tiling| tiling.to_string() == name);
        let tiling = tiling.expect("the signature has the tiling");
        assert_eq!(
            (tiling.picture_refusal(), tiling.takes_pictures()),
            (refusal, refusal.is_none()),
            "{signature} {name}"
        );
        let refused = Some(ErrorKind::NoArrangement { max_pictures: 0 });
        assert!(refusal.is_none() || default_of(signature, name, budget(1)).err() == refused);
    }
}

#[test]
fn default_arrangement_needs_few_pictures_and_turns_every_neighbour_where_it_can() {
    for (signature, name, pictures, id) in [
        ("*442", "{4,4}", 1, "8h"),
        ("*632", "{6,3}", 1, "12a"),
        ("*632", "{3,6}", 1, "6d"),
        ("*332", "{3,3}", 1, "6a"),
        ("*432", "{4,3}", 1, "8a"),
        ("*432", "{3,4}", 1, "6d"),
        ("*532", "{5,3}", 1, "10a"),
        ("*532", "{3,5}", 2, "12a"),
        ("*732", "{7,3}", 1, "14a"),
        ("*732", "{3,7}", 3, "18a"),
        ("*832", "{8,3}", 1, "16a"),
        ("*542", "{5,4}", 1, "10j"),
        ("*542", "{4,5}", 3, "24a"),
        ("*642", "{6,4}", 1, "12x"),
        ("*642", "{4,6}", 1, "8e"),
        ("*632", "001", 3, "12a"),
        ("*632", "111", 6, "12c"),
        ("*442", "001", 2, "8a"),
        ("*442", "111", 4, "8b"),
        ("*532", "101", 8, "30a"),
        ("*732", "001", 10, "42a"),
    ] {
        let found = default_of(signature, name, SearchBudget::DEFAULT)
            .expect("the tiling has an arrangement");
        assert_eq!(
            (found.pictures().count(), found.id().to_string().as_str()),
            (pictures, id),
            "{name}"
        );
    }
}

#[test]
fn default_arrangement_names_the_number_of_pictures_at_which_a_search_stops() {
    for (signature, name, steps, pictures) in [
        ("*(20)32", "{20,3}", 1 << 16, 1),
        ("*(31)32", "{31,3}", 1 << 16, 1),
        ("*(31)32", "{3,31}", 1 << 16, 2),
        ("*732", "{7,3}", 1, 1),
    ] {
        assert_eq!(
            default_of(signature, name, budget(steps)).err(),
            Some(ErrorKind::DefaultArrangementSearchStopped { pictures }),
            "{name}"
        );
    }
}

#[test]
fn default_arrangement_tells_that_none_exists_among_the_numbers_of_default_colours() {
    let found = default_of("*332", "110", SearchBudget::DEFAULT);
    assert_eq!(
        found.err(),
        Some(ErrorKind::NoArrangement { max_pictures: 7 })
    );
}

#[test]
fn fill_is_the_picture_fill_of_the_id_and_checks_the_number_of_paints() {
    let domain = domain("*732");
    let mut tilings = tilings("*732");
    tilings.retain(PolygonTiling::takes_pictures);
    assert_eq!(tilings.len(), 5);
    for tiling in tilings {
        let found = tiling
            .default_arrangement(SearchBudget::DEFAULT)
            .expect("the tiling has an arrangement");
        let count = found.pictures().count();
        let face = whole_face(&domain, tiling.marks()).expect("the tiling is regular");
        let expected = whole_face_fill(face, found.id(), paints(count), SearchBudget::DEFAULT);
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
        let tiling = tilings(signature)
            .into_iter()
            .find(|tiling| tiling.to_string() == name)
            .expect("the signature has the tiling");
        let face = whole_face(&domain(signature), tiling.marks()).expect("the polygons exist");
        let counts = tiling.picture_counts();
        assert_eq!(
            counts[..numbers.len()],
            numbers
                .iter()
                .map(|&(number, _)| number)
                .collect::<Vec<_>>()
        );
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
    let hexagons = tilings("*632").remove(0);
    let polygons = tilings("*732");
    let heptagons = &polygons[0];
    for (tiling, pictures) in [(&hexagons, 0), (&hexagons, 13), (&polygons[6], 41)] {
        let refused = kind_of(tiling.arrangements(pictures, SearchBudget::DEFAULT));
        let expected = ErrorKind::InvalidPictureCount { pictures };
        assert_eq!(refused.err(), Some(expected), "{tiling}");
    }
    assert_eq!(polygons[6].picture_counts(), [0_u32; 0]);
    let found = heptagons.arrangements(1, SearchBudget::DEFAULT);
    let found = found.expect("the search runs").list()[0].clone();
    let refused = kind_of(hexagons.arrangement(found));
    assert_eq!(refused.err(), Some(ErrorKind::Library));
}
