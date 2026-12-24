use escher_gui::MainWindow;
use i_slint_backend_testing::ElementHandle;

use crate::common::{Fixture, PATH, saved, shows, texts};

fn choices(fixture: &Fixture) -> Vec<&'static str> {
    [
        "Basic tiles",
        "Heptagons {7,3}",
        "Triangles {3,7}",
        "Squares {4,4}",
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
        choices(&fixture) == ["Basic tiles", "Heptagons {7,3}", "Triangles {3,7}"]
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
    fixture.wait("the basic tiles", |window| {
        window.get_summary() == "*442, plane, 2 colours"
    });
    assert_eq!(
        texts(&fixture),
        ["Plain colour", "Plain colour", "No place in this symmetry"]
    );
    fixture.activate("Tiles");
    assert_eq!(choices(&fixture), ["Basic tiles", "Squares {4,4}"]);
    fixture.click(fixture.middle_of("Squares {4,4}"));
    fixture.wait("the squares", |_| {
        texts(&fixture) == ["Plain colour", "No place on these polygons"]
    });
    fixture.enter("732");
    fixture.wait("a symmetry without polygons", |window| {
        window.get_summary() == "732, hyperbolic plane, 1 colour"
    });
    assert_eq!(choices(&fixture), [""; 0]);
}
