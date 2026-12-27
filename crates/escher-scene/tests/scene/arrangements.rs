use escher_group::{IndexLimit, SearchBudget};
use escher_render::{Colour, Fill, Paint, WholeFace, Wythoff};
use escher_scene::{
    ErrorKind, Pictures, arrangement_indices, arrangements_of_index, default_colours,
    picture_count, resolve_arrangement, whole_face, whole_face_fill, wythoff_fill,
};

use crate::common::{
    ALL_MIRRORS, arrangement_id, budget, domain, kind_of, regular_face, several_faces,
};

fn resolved(face: &WholeFace, id: &str, steps: u64) -> Result<String, ErrorKind> {
    kind_of(resolve_arrangement(face, arrangement_id(id), budget(steps)))
        .map(|arrangement| arrangement.id().to_string())
}

fn missing(id: &str, pictures: u32, existing: usize) -> Result<String, ErrorKind> {
    Err(ErrorKind::MissingArrangement {
        id: arrangement_id(id),
        pictures,
        existing,
    })
}

fn pictures_of(face: &WholeFace, id: &str) -> Result<u32, ErrorKind> {
    kind_of(picture_count(face, arrangement_id(id).into()))
}

fn names(face: &WholeFace, index: u32) -> Vec<String> {
    Pictures::of_index(face, index)
        .expect("the index is valid")
        .list()
        .iter()
        .map(|picture| picture.name().to_owned())
        .collect()
}

#[test]
fn resolve_arrangement_finds_the_arrangement_of_an_id() {
    let steps = SearchBudget::DEFAULT.get();
    let hexagons = regular_face("*632");
    assert_eq!(resolved(&hexagons, "12e", steps), Ok("12e".to_owned()));
    assert_eq!(resolved(&hexagons, "24k", steps), Ok("24k".to_owned()));
}

#[test]
fn resolve_arrangement_claims_nothing_when_the_search_stops_at_a_limit() {
    assert_eq!(
        resolved(&regular_face("*632"), "12a", 1),
        Err(ErrorKind::ArrangementSearchStopped {
            id: arrangement_id("12a")
        })
    );
}

#[test]
fn resolve_arrangement_counts_the_arrangements_with_the_pictures_of_a_missing_id() {
    let steps = SearchBudget::DEFAULT.get();
    for (signature, id, pictures, existing) in [
        ("*532", "10b", 1, 1),
        ("*432", "16b", 2, 1),
        ("*632", "14a", 1, 7),
        ("*632", "24l", 2, 11),
    ] {
        assert_eq!(
            resolved(&regular_face(signature), id, steps),
            missing(id, pictures, existing),
            "{signature} {id}"
        );
    }
    assert_eq!(
        resolved(&several_faces("*442"), "12a", steps),
        missing("12a", 4, 3)
    );
}

#[test]
fn an_id_whose_number_is_not_a_multiple_of_the_index_counts_as_one_with_the_least_index() {
    let hexagons = regular_face("*632");
    for (id, count) in [("14a", 1), ("12a", 1), ("24a", 2), ("60a", 5)] {
        assert_eq!(pictures_of(&hexagons, id), Ok(count), "{id}");
    }
    assert_eq!(pictures_of(&several_faces("*442"), "12a"), Ok(4));
}

#[test]
fn an_id_above_the_index_limit_is_refused_for_one_kind_of_polygon_only() {
    assert_eq!(pictures_of(&several_faces("*732"), "84a"), Ok(41));
    let heptagons = regular_face("*732");
    assert_eq!(pictures_of(&heptagons, "64a"), Ok(1));
    let error = picture_count(&heptagons, arrangement_id("70a").into())
        .expect_err("70 is above the index limit");
    assert_eq!(error.kind(), ErrorKind::Library);
    assert_eq!(
        error.into_source().map(|source| source.to_string()),
        Some("cannot search subgroups: the index limit 70 is not between 1 and 64".to_owned())
    );
}

#[test]
fn the_pictures_of_several_kinds_of_polygon_are_named_by_corner_and_then_by_letter() {
    let face = several_faces("*442");
    assert_eq!(names(&face, 8), ["0A", "1A", "2A", "2B"]);
    assert_eq!(
        names(&face, 16),
        ["0A", "0B", "1A", "1B", "2A", "2B", "2C", "2D"]
    );
    let sides: Vec<(u32, u32)> = Pictures::of_index(&face, 8)
        .expect("the index is valid")
        .list()
        .iter()
        .map(|picture| (picture.corner(), picture.sides()))
        .collect();
    assert_eq!(sides, [(0, 8), (1, 8), (2, 4), (2, 4)]);
    assert_eq!(names(&regular_face("*632"), 24), ["A", "B"]);
}

#[test]
fn a_kind_of_polygon_has_at_most_21_pictures_within_the_index_limit() {
    let names = names(&several_faces("*732"), 84);
    assert_eq!(names.len(), 41);
    assert_eq!(names.last().map(String::as_str), Some("2U"));
}

#[test]
fn of_index_and_arrangements_of_index_refuse_an_index_that_no_arrangement_has() {
    for (face, indices) in [
        (regular_face("*632"), [0, 6, 14, 96, u32::MAX]),
        (several_faces("*442"), [0, 4, 12, 88, u32::MAX]),
        (several_faces("*752"), [0, 70, 84, 140, 280]),
    ] {
        for index in indices {
            let refused = Some(ErrorKind::InvalidArrangementIndex { index });
            let pictures = kind_of(Pictures::of_index(&face, index));
            assert_eq!(pictures.err(), refused, "{index}");
            let found = kind_of(arrangements_of_index(&face, index, budget(1)));
            assert_eq!(found.err(), refused, "{index}");
        }
    }
}

#[test]
fn arrangement_indices_of_one_kind_of_polygon_stay_within_both_limits() {
    for (signature, max_pictures, expected) in [
        ("*632", 12, vec![12, 24, 36, 48, 60]),
        ("*632", 2, vec![12, 24]),
        ("*632", 1, vec![12]),
        ("*732", 12, vec![14, 28, 42, 56]),
        ("*(17)32", 12, vec![34]),
        ("*(40)32", 12, vec![80]),
    ] {
        let limit = IndexLimit::new(max_pictures).expect("the limit is valid");
        assert_eq!(
            arrangement_indices(&regular_face(signature), limit),
            expected,
            "{signature} {max_pictures}"
        );
    }
}

#[test]
fn arrangement_indices_of_several_kinds_of_polygon_are_multiples_of_the_least_index() {
    let indices = |signature, max_pictures| {
        let limit = IndexLimit::new(max_pictures).expect("the limit is valid");
        arrangement_indices(&several_faces(signature), limit)
    };
    assert_eq!(indices("*442", 12), [8, 16, 24]);
    assert_eq!(indices("*442", 11), [8, 16]);
    assert_eq!(indices("*442", 1), [8]);
    assert_eq!(indices("*442", 64), [8, 16, 24, 32, 40, 48, 56, 64, 72, 80]);
    assert_eq!(indices("*732", 64), [84]);
    assert_eq!(indices("*752", 64), [140]);
}

#[test]
fn arrangements_of_index_keeps_the_error_of_the_search_for_an_index_above_the_limit() {
    for (face, index, kind, text) in [
        (
            regular_face("*632"),
            72,
            ErrorKind::Library,
            "cannot search subgroups: the index limit 72 is not between 1 and 64",
        ),
        (
            regular_face("*(50)32"),
            100,
            ErrorKind::InvalidArrangementIndex { index: 100 },
            "cannot search subgroups: the index limit 100 is not between 1 and 64",
        ),
        (
            several_faces("*752"),
            140,
            ErrorKind::InvalidArrangementIndex { index: 140 },
            "cannot search subgroups: the arrangement index 140 is not between 1 and 84",
        ),
    ] {
        let error = arrangements_of_index(&face, index, SearchBudget::DEFAULT)
            .expect_err("the index is above the limit");
        assert_eq!(error.kind(), kind);
        assert_eq!(
            error.into_source().map(|source| source.to_string()),
            Some(text.to_owned())
        );
    }
}

#[test]
fn arrangements_of_index_returns_an_incomplete_list_when_it_stops_at_a_limit() {
    let found = arrangements_of_index(&regular_face("*632"), 12, budget(1));
    assert_eq!(kind_of(found).map(|found| found.is_complete()), Ok(false));
}

#[test]
fn whole_face_refuses_a_domain_that_is_no_triangle_of_mirrors() {
    let error = whole_face(&domain("732"), [false, true, false])
        .expect_err("the domain of 732 is no triangle of mirrors");
    assert_eq!(error.kind(), ErrorKind::Library);
}

fn colours(count: u32) -> Vec<Colour> {
    default_colours(count).expect("there are enough default colours")
}

#[test]
fn whole_face_fill_compares_the_number_of_paints_before_the_search() {
    let fill = |count, budget| {
        kind_of(whole_face_fill(
            regular_face("*632"),
            arrangement_id("24a").into(),
            colours(count).into_iter().map(Paint::Solid).collect(),
            budget,
        ))
    };
    assert!(matches!(
        fill(2, SearchBudget::DEFAULT),
        Ok(Fill::WholeFace(_))
    ));
    for given in [1, 3] {
        assert_eq!(
            fill(given, budget(1)),
            Err(ErrorKind::PaintCount {
                needed: 2,
                given: colours(given).len()
            })
        );
    }
}

#[test]
fn wythoff_fill_needs_one_colour_for_each_kind_of_polygon() {
    let fill = |count| {
        let wythoff = Wythoff::new(&domain("*732"), ALL_MIRRORS).expect("the marks give faces");
        kind_of(wythoff_fill(wythoff, colours(count)))
    };
    assert!(matches!(fill(3), Ok(Fill::Wythoff(_))));
    assert_eq!(
        fill(2),
        Err(ErrorKind::PaintCount {
            needed: 3,
            given: 2
        })
    );
}
