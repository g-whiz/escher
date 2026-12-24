use escher_render::Colour;
use escher_scene::{ErrorKind, colour_text, default_colours, parse_colour};

use crate::common::kind_of;

#[test]
fn parse_colour_reads_six_digits_in_either_case() {
    let expected = Ok([0xe9, 0xc4, 0x6a]);
    for text in ["#e9c46a", "#E9C46A"] {
        assert_eq!(
            kind_of(parse_colour(text)).map(Colour::to_srgb8),
            expected,
            "{text}"
        );
    }
}

#[test]
fn parse_colour_reads_three_digits_as_doubled_digits() {
    assert_eq!(
        kind_of(parse_colour("#e9c")).map(Colour::to_srgb8),
        Ok([0xee, 0x99, 0xcc])
    );
}

#[test]
fn parse_colour_rejects_other_forms() {
    for text in [
        "e9c46a",
        "#",
        "#e9c4",
        "#e9c46a0",
        "#e9c46ae9c46a",
        "#ggg",
        "",
        " #e9c46a",
        "#e9c46a ",
        "#e9c4\u{0666}a",
    ] {
        assert_eq!(
            kind_of(parse_colour(text)),
            Err(ErrorKind::InvalidColour),
            "{text:?}"
        );
    }
}

#[test]
fn colour_text_is_the_form_that_parse_colour_reads() {
    for (bytes, text) in [
        ([0xe9, 0xc4, 0x6a], "#e9c46a"),
        ([0, 0x0a, 0xff], "#000aff"),
    ] {
        let colour = Colour::from_srgb8(bytes[0], bytes[1], bytes[2]);
        assert_eq!(colour_text(colour), text);
        assert_eq!(kind_of(parse_colour(text)), Ok(colour));
    }
}

const PALETTE: [&str; 12] = [
    "#e9c46a", "#2a9d8f", "#913671", "#91ab3b", "#3b70c2", "#ffa289", "#774296", "#c29810",
    "#077da0", "#fe9cb5", "#519a47", "#4f51aa",
];

#[test]
fn default_colours_are_the_first_colours_of_the_palette() {
    let palette: Vec<Colour> = PALETTE
        .iter()
        .map(|text| parse_colour(text).expect("the colour is valid"))
        .collect();
    for count in 0..=12_u8 {
        assert_eq!(
            kind_of(default_colours(count.into())),
            Ok(palette[..usize::from(count)].to_vec()),
            "{count}"
        );
    }
}

#[test]
fn default_colours_refuse_more_than_twelve() {
    for needed in [13, u32::MAX] {
        assert_eq!(
            kind_of(default_colours(needed)),
            Err(ErrorKind::TooFewDefaultColours {
                needed,
                available: 12
            })
        );
    }
}
