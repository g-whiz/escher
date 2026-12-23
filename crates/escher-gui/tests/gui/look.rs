use escher_gui::MainWindow;

use crate::common::{Fixture, has};

const BALL: &str = "Shaded ball";

fn share(window: &MainWindow, colour: [u8; 3]) -> f64 {
    let canvas = window.get_canvas().to_rgb8();
    let canvas = canvas.expect("the canvas has pixels");
    let pixels = canvas.as_slice();
    let found = pixels
        .iter()
        .filter(|pixel| [pixel.r, pixel.g, pixel.b] == colour)
        .count();
    let count = |count| f64::from(u32::try_from(count).unwrap_or(u32::MAX));
    count(found) / count(pixels.len())
}

#[test]
fn look_panel_changes_the_canvas_and_stays_for_the_next_symmetry() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 820.0);
    fixture.activate("Look");
    let [border, background] = [[0x10, 0x20, 0x30], [0x40, 0x50, 0x60]];
    fixture.activate("Background 2");
    fixture.wait("the background", |window| share(window, [0x40; 3]) > 0.2);
    fixture.activate("More");
    let field = "Border as #rrggbb";
    fixture.type_into(field, "red");
    let shown = fixture.element(field).accessible_value();
    assert_eq!(shown.as_deref(), Some("#000000"));
    fixture.activate("Border 9");
    fixture.wait("the colour of the swatch", |window| {
        share(window, [0x91, 0x36, 0x71]) > 0.01 && share(window, [0x40; 3]) > 0.2
    });
    fixture.type_into(field, "#102030");
    fixture.wait("the border", |window| share(window, border) > 0.01);
    fixture.activate("More");
    fixture.type_into("Background as #rrggbb", "#405060");
    fixture.wait("the typed background", |window| {
        share(window, background) > 0.2 && share(window, border) > 0.01
    });
    let thin = share(fixture.window(), border);
    fixture.element("Border").set_accessible_value("20");
    fixture.wait("the wide border", |window| {
        share(window, border) > 2.0 * thin
    });
    fixture.element("Border").set_accessible_value("0");
    fixture.wait("no border", |window| share(window, border) < 0.01);
    assert!(!has(fixture.window(), BALL));
    fixture.enter("*532");
    fixture.wait("the shading of the ball", |_| has(fixture.window(), BALL));
    let orange = [0xe9, 0xc4, 0x6a];
    fixture.wait("the shaded ball", |window| {
        share(window, background) > 0.2 && share(window, orange) < 0.05
    });
    fixture.activate(BALL);
    fixture.wait("the flat ball", |window| share(window, orange) > 0.2);
}

#[test]
fn one_panel_is_open_at_a_time() {
    let fixture = Fixture::open();
    let open = || {
        (
            has(fixture.window(), "Border 1"),
            has(fixture.window(), "Export image"),
        )
    };
    assert_eq!(open(), (false, false));
    fixture.activate("Look");
    assert_eq!(open(), (true, false));
    fixture.activate("Export");
    assert_eq!(open(), (false, true));
    fixture.activate("Look");
    assert_eq!(open(), (true, false));
    fixture.activate("Close");
    assert_eq!(open(), (false, false));
}
