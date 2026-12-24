use escher_gui::MainWindow;
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{Model as _, SharedString};

use crate::common::{Fixture, PATH, has, saved, shows, texts};

fn choices(fixture: &Fixture) -> Vec<&'static str> {
    [
        "Basic tiles",
        "Heptagons {7,3}",
        "Triangles {3,7}",
        "Heptagons and triangles",
        "14-gons, hexagons, and squares",
        "Squares {4,4}",
        "Octagons of two kinds and squares",
        "Plain colours",
        "Pictures",
    ]
    .into_iter()
    .filter(|name| {
        ElementHandle::find_by_accessible_label(fixture.window(), name)
            .next()
            .is_some()
    })
    .collect()
}

#[test]
fn picture_covers_whole_polygons_and_returns_to_the_basic_tiles() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    fixture.activate("Tiles");
    fixture.enter("*732");
    fixture.wait("the polygons", |_| {
        choices(&fixture)
            == [
                "Basic tiles",
                "Heptagons {7,3}",
                "Triangles {3,7}",
                "Heptagons and triangles",
                "14-gons, hexagons, and squares",
            ]
    });
    fixture.click(fixture.middle_of("Triangles {3,7}"));
    fixture.wait("the arrangement", |window| {
        window.get_summary() == "*732, hyperbolic plane, {3,7}, 3 pictures"
    });
    let colour = [200, 30, 40];
    let path = saved("polygon.png", colour);
    fixture.activate("Close");
    fixture.click(fixture.middle_of("Tile C"));
    fixture.type_into(PATH, &path.to_string_lossy());
    fixture.wait("the picture", |window| shows(window, colour));
    fixture.click(fixture.middle_of("Tiling"));
    fixture.wait("the outline", MainWindow::get_outline_shown);
    fixture.enter("*442");
    fixture.wait("the squares", |window| {
        window.get_summary() == "*442, plane, {4,4}, 1 picture"
    });
    assert_eq!(
        texts(&fixture),
        ["Plain colour", "No place on these polygons"]
    );
    fixture.activate("Tiles");
    assert_eq!(
        choices(&fixture),
        [
            "Basic tiles",
            "Squares {4,4}",
            "Octagons of two kinds and squares"
        ]
    );
    fixture.click(fixture.middle_of("Basic tiles"));
    fixture.wait("the basic tiles", |window| {
        window.get_summary() == "*442, plane, 2 colours"
    });
    assert_eq!(
        texts(&fixture),
        ["Plain colour", "Plain colour", "No place in this symmetry"]
    );
    fixture.enter("732");
    fixture.wait("a symmetry without polygons", |window| {
        window.get_summary() == "732, hyperbolic plane, 1 colour"
    });
    assert_eq!(choices(&fixture), [""; 0]);
}

fn kinds(fixture: &Fixture) -> Vec<SharedString> {
    let rows = fixture.window().get_slots();
    rows.iter().map(|row| row.kind).collect()
}

#[test]
fn polygons_of_several_kinds_take_plain_colours_or_pictures() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    fixture.activate("Tiles");
    fixture.enter("*632");
    fixture.wait("the polygons", |_| {
        has(fixture.window(), "Dodecagons, hexagons, and squares")
    });
    let mut headings = ElementHandle::find_by_accessible_label(fixture.window(), "Tiling");
    assert!(headings.any(|element| element.accessible_role() == Some(AccessibleRole::Text)));
    assert!(!has(fixture.window(), "Pictures"));
    fixture.click(fixture.middle_of("Hexagons and triangles"));
    fixture.wait("the arrangement", |window| {
        window.get_summary() == "*632, plane, hexagons and triangles, 3 pictures"
    });
    assert_eq!(kinds(&fixture), ["Hexagons", "Triangles", "Triangles"]);
    let is_chosen = |label| fixture.element(label).accessible_checked() == Some(true);
    assert!(is_chosen("Pictures") && !is_chosen("Plain colours"));
    fixture.click(fixture.middle_of("Plain colours"));
    fixture.wait("the plain colours", |window| {
        window.get_summary() == "*632, plane, hexagons and triangles, 2 colours"
    });
    assert!(is_chosen("Plain colours") && !is_chosen("Pictures"));
    assert_eq!(kinds(&fixture), ["Hexagons", "Triangles"]);
    fixture.enter("*732");
    fixture.wait("the default arrangement", |window| {
        window.get_summary() == "*732, hyperbolic plane, heptagons and triangles, 10 pictures"
    });
    fixture.click(fixture.middle_of("14-gons, hexagons, and squares"));
    fixture.wait("the plain colours", |window| {
        window.get_summary() == "*732, hyperbolic plane, 14-gons, hexagons, and squares, 3 colours"
    });
    assert_eq!(
        fixture.element("Pictures").accessible_enabled(),
        Some(false)
    );
    assert!(has(
        fixture.window(),
        "These polygons take plain colours only. They would need at least 41 different pictures, and Escher offers up to 12."
    ));
    fixture.click(fixture.middle_of("Pictures"));
    assert!(is_chosen("Plain colours"));
}
