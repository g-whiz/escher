use escher_group::{Colouring, SearchBudget};
use escher_project::{
    ErrorKind, FoundArrangement, FoundResult, Project, StoredArrangement, TileColouring, Tiles,
};
use escher_render::{CosetFill, Fill, Paint, WholeFaceFill};
use escher_scene::{arrangements_of_index, colourings_with, default_colours, find_by_table};

use crate::common::{
    Entry, TEXT, archive, coloured_project, domain, entries_of, hexagons, opened, polygon_project,
    text_of, written,
};

fn stored(project: &Project) -> &FoundResult {
    match project.tiles() {
        Tiles::Colouring(TileColouring::Found(found))
        | Tiles::Polygons {
            arrangement: StoredArrangement::Found(FoundArrangement::Arranged(found)),
            ..
        } => found,
        other => panic!("the project has no found result: {other:?}"),
    }
}

fn searched(project: &Project) -> Option<Colouring> {
    let stored = stored(project);
    let number = stored.id().colours();
    let found = match project.tiles() {
        Tiles::Colouring(_) => {
            colourings_with(&domain(project.symmetry()), number, SearchBudget::DEFAULT)
        }
        Tiles::Polygons { .. } => arrangements_of_index(&hexagons(), number, SearchBudget::DEFAULT),
    };
    let found = found.expect("the search runs");
    assert!(found.is_complete());
    find_by_table(&found, stored.table()).cloned()
}

fn fill(project: &Project, colouring: Colouring) -> Fill {
    let paints = |count| {
        let colours = default_colours(count).expect("there are enough colours");
        colours.into_iter().map(Paint::Solid).collect()
    };
    match project.tiles() {
        Tiles::Colouring(_) => {
            let paints = paints(colouring.colours());
            let fill = CosetFill::new(&domain(project.symmetry()), colouring, paints);
            Fill::Cosets(fill.expect("the colouring fits"))
        }
        Tiles::Polygons { .. } => {
            let fill = WholeFaceFill::new(hexagons(), colouring, paints(1));
            Fill::WholeFace(fill.expect("the arrangement fits"))
        }
    }
}

fn changed(project: &Project, from: &str, to: &str) -> Project {
    let file = written(project);
    let text = text_of(&file);
    assert_eq!(text.matches(from).count(), 1, "{from}");
    let mut entries: Vec<Entry> = entries_of(&file)
        .iter()
        .map(|(name, data)| Entry::new(name, data))
        .collect();
    entries[0] = Entry::new(TEXT, text.replace(from, to).as_bytes());
    opened(&archive(&entries)).expect("the project opens")
}

#[test]
fn a_found_result_comes_back_whatever_its_id_is() {
    for (project, other) in [(coloured_project(), "a"), (polygon_project(), "zz")] {
        let id = stored(&project).id();
        let before = searched(&project).expect("the result exists");
        assert_eq!(before.id(), id);
        let other = format!("\"{}{other}\"", id.colours());
        let project = changed(&project, &format!("\"{id}\""), &other);
        assert_ne!(stored(&project).id(), id);
        let after = searched(&project).expect("the result exists");
        assert_eq!(fill(&project, after), fill(&project, before));
    }
}

#[test]
fn an_unknown_table_opens_and_finds_nothing() {
    for project in [coloured_project(), polygon_project()] {
        for table in [
            "\"table\":[4294967295,",
            "\"table\":[0,0,",
            "\"table\":[1,1,1,",
        ] {
            let project = changed(&project, "\"table\":[", table);
            assert_eq!(searched(&project), None);
        }
    }
}

#[test]
fn an_id_that_no_search_can_give_is_refused() {
    for (project, id) in [(coloured_project(), "65a"), (polygon_project(), "85a")] {
        let file = written(&project);
        let own = format!("\"{}\"", stored(&project).id());
        let text = text_of(&file).replace(&own, &format!("\"{id}\""));
        let mut entries: Vec<Entry> = entries_of(&file)
            .iter()
            .map(|(name, data)| Entry::new(name, data))
            .collect();
        entries[0] = Entry::new(TEXT, text.as_bytes());
        let refused = opened(&archive(&entries)).map_err(|(kind, _)| kind);
        assert_eq!(refused, Err(ErrorKind::InvalidValue));
    }
}
