use escher_group::{ColouringsOfIndex, SearchBudget};
use escher_scene::{
    PolygonTiling, arrangements_of_index, colourings_with, find_by_table, table_entries,
};

use crate::common::{budget, domain, regular_face, several_faces};

fn assert_each_is_found_by_its_table(found: &ColouringsOfIndex) {
    assert_ne!(found.list(), []);
    for colouring in found.list() {
        let entries = table_entries(colouring);
        assert_eq!(find_by_table(found, &entries), Some(colouring));
    }
}

#[test]
fn find_by_table_tells_all_results_of_a_search_apart() {
    for (signature, colours) in [("*442", 1), ("*732", 2), ("*442", 4), ("o", 6), ("1", 1)] {
        let found = colourings_with(&domain(signature), colours, SearchBudget::DEFAULT);
        assert_each_is_found_by_its_table(&found.expect("the search runs"));
    }
    for (face, index) in [(regular_face("*632"), 24), (several_faces("*642"), 24)] {
        let found = arrangements_of_index(&face, index, SearchBudget::DEFAULT);
        assert_each_is_found_by_its_table(&found.expect("the search runs"));
    }
}

#[test]
fn find_by_table_refuses_a_table_that_no_result_has() {
    let found = colourings_with(&domain("*442"), 4, SearchBudget::DEFAULT);
    let found = found.expect("the search runs");
    let entries = table_entries(&found.list()[0]);
    let mut changed = entries.clone();
    changed.swap(0, 8);
    let longer = [entries.as_slice(), &[0]].concat();
    for wrong in [
        &changed,
        &longer,
        &entries[1..].to_vec(),
        &vec![u32::MAX; 24],
    ] {
        assert_ne!(*wrong, entries);
        assert_eq!(find_by_table(&found, wrong), None);
    }
    let stopped = colourings_with(&domain("*442"), 4, budget(1)).expect("the search runs");
    assert!(!stopped.is_complete());
    assert_eq!(find_by_table(&stopped, &entries), None);
}

#[test]
fn a_default_arrangement_is_found_again_by_its_table() {
    let domain = domain("*732");
    for tiling in PolygonTiling::all(&domain).expect("the polygons exist") {
        if !tiling.takes_pictures() {
            continue;
        }
        let arrangement = tiling.default_arrangement(SearchBudget::DEFAULT);
        let arrangement = arrangement.expect("the tiling has an arrangement");
        let face = escher_scene::whole_face(&domain, tiling.marks()).expect("the polygons exist");
        let index = arrangement.id().colours();
        let found = arrangements_of_index(&face, index, SearchBudget::DEFAULT);
        let found = found.expect("the search runs");
        let entries = table_entries(arrangement.colouring());
        assert_eq!(
            find_by_table(&found, &entries),
            Some(arrangement.colouring())
        );
    }
}

#[test]
fn an_arrangement_from_the_list_of_a_tiling_is_found_again_by_its_table() {
    let domain = domain("*632");
    for tiling in PolygonTiling::all(&domain).expect("the polygons exist") {
        let pictures = *tiling.picture_counts().first().expect("pictures can occur");
        let found = tiling.arrangements(pictures, SearchBudget::DEFAULT);
        let found = found.expect("the search runs");
        assert_each_is_found_by_its_table(&found);
        for listed in found.list() {
            let arrangement = tiling.arrangement(listed.clone());
            let arrangement = arrangement.expect("the arrangement is listed");
            let entries = table_entries(arrangement.colouring());
            assert_eq!(find_by_table(&found, &entries), Some(listed));
        }
    }
}
