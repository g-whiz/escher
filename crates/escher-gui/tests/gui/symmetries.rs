use i_slint_backend_testing::ElementHandle;

use crate::common::Fixture;

fn is_chosen(fixture: &Fixture, label: &str) -> bool {
    fixture.element(label).accessible_checked() == Some(true)
}

#[test]
fn thumbnail_applies_its_symmetry_and_its_polygons() {
    let fixture = Fixture::open();
    let window = fixture.window();
    assert!(is_chosen(&fixture, "*642"));
    fixture.enter("*6x2");
    assert_ne!(window.get_signature_error(), "");
    for (group, thumbnail, signature, summary) in [
        (
            "Hyperbolic",
            "{3,7} of *732",
            "*732",
            "*732, hyperbolic plane, {3,7}, 3 pictures",
        ),
        (
            "Hyperbolic",
            "{7,3} of *732",
            "*732",
            "*732, hyperbolic plane, {7,3}, 1 picture",
        ),
        (
            "Hyperbolic",
            "*732",
            "*732",
            "*732, hyperbolic plane, 2 colours",
        ),
        (
            "Plane",
            "{4,4} of *442",
            "*442",
            "*442, plane, {4,4}, 1 picture",
        ),
        ("Plane", "*632", "*632", "*632, plane, 2 colours"),
    ] {
        fixture.activate(group);
        fixture.activate(thumbnail);
        assert_eq!(window.get_signature().text, signature);
        assert_eq!(window.get_signature_error(), "");
        fixture.wait(summary, |window| window.get_summary() == summary);
        assert!(is_chosen(&fixture, thumbnail));
    }
    assert!(!is_chosen(&fixture, "{6,3} of *632"));
    fixture.enter("*532");
    fixture.wait("the thumbnails of the sphere", |_| {
        ElementHandle::find_by_accessible_label(window, "*532")
            .any(|thumbnail| thumbnail.accessible_checked() == Some(true))
    });
}

#[test]
fn thumbnails_mark_the_symmetries_that_take_no_pictures() {
    let fixture = Fixture::open();
    fixture.resize(1000.0, 1200.0);
    fixture.activate("Sphere");
    let refuses = |label: &str| {
        let description = fixture.element(label).accessible_description();
        description.as_deref() == Some("Takes no pictures")
    };
    fixture.wait("the marks", |_| refuses("5x"));
    assert!(refuses("*55") && refuses("55"));
    assert!(!refuses("5*") && !refuses("*532"));
}

#[test]
fn actions_of_the_mouse_and_the_keys_fit_the_smallest_window() {
    let fixture = Fixture::open();
    fixture.resize(960.0, 560.0);
    fixture.activate("Show mouse and keys");
    let last = fixture.element("Shift wheel");
    let bottom = last.absolute_position().y + last.size().height;
    assert!(bottom < 560.0, "{bottom}");
    let thumbnail = fixture.element("Hyperbolic").absolute_position().y;
    assert!(thumbnail < fixture.element("Hide mouse and keys").absolute_position().y);
    fixture.activate("Hide mouse and keys");
    fixture.element("Show mouse and keys");
}
