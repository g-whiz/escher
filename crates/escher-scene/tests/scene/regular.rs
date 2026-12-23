use escher_group::SearchBudget;
use escher_render::Paint;
use escher_scene::{
    DefaultArrangement, ErrorKind, RegularTiling, default_colours, whole_face, whole_face_fill,
};

use crate::common::{budget, domain, kind_of};

fn tilings(signature: &str) -> Vec<RegularTiling> {
    RegularTiling::all(&domain(signature)).expect("the polygons can be computed")
}

fn names(signature: &str) -> Vec<String> {
    tilings(signature).iter().map(ToString::to_string).collect()
}

fn default_of(
    signature: &str,
    name: &str,
    budget: SearchBudget,
) -> Result<DefaultArrangement, ErrorKind> {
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

#[test]
fn all_lists_a_tiling_and_then_its_dual() {
    assert_eq!(names("*732"), ["{7,3}", "{3,7}"]);
    assert_eq!(names("*237"), ["{7,3}", "{3,7}"]);
    assert_eq!(names("*642"), ["{6,4}", "{4,6}"]);
    assert_eq!(names("*432"), ["{4,3}", "{3,4}"]);
    assert_eq!(names("*442"), ["{4,4}"]);
    assert_eq!(names("*332"), ["{3,3}"]);
}

#[test]
fn all_leaves_out_polygons_with_more_than_32_sides() {
    assert_eq!(names("*(32)32"), ["{32,3}", "{3,32}"]);
    assert_eq!(names("*(33)32"), ["{3,33}"]);
    assert_eq!(names("*(33)(33)2"), [""; 0]);
}

#[test]
fn all_is_empty_for_a_domain_without_regular_tilings() {
    for signature in [
        "732", "*433", "*333", "*522", "*222", "*55", "*2222", "3*3", "o", "1",
    ] {
        assert_eq!(names(signature), [""; 0], "{signature}");
    }
}

#[test]
fn the_sides_and_marks_are_those_of_the_polygons() {
    let domain = domain("*732");
    let found: Vec<_> = tilings("*732")
        .iter()
        .map(|tiling| (tiling.sides(), tiling.marks()))
        .collect();
    assert_eq!(
        found,
        [(7, [false, true, false]), (3, [true, false, false])]
    );
    for (sides, marks) in found {
        let face = whole_face(&domain, marks).expect("the tiling is regular");
        assert_eq!(face.face_types()[0].sides(), sides);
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
fn fill_is_the_picture_fill_of_the_id_and_checks_the_number_of_paints() {
    let domain = domain("*732");
    for tiling in tilings("*732") {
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
