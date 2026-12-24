use escher_render::Colour;

use crate::error::{Error, ErrorKind, Result};

/// The number of default colours, the most that [`default_colours`] gives.
///
/// Use this to offer only numbers of colours for which defaults exist.
///
/// # Examples
///
/// ```
/// use escher_scene::{MOST_DEFAULT_COLOURS, default_colours};
///
/// assert!(default_colours(MOST_DEFAULT_COLOURS.into()).is_ok());
/// assert!(default_colours(u32::from(MOST_DEFAULT_COLOURS) + 1).is_err());
/// ```
pub const MOST_DEFAULT_COLOURS: u8 = 12;

const DEFAULT_COLOURS: [[u8; 3]; MOST_DEFAULT_COLOURS as usize] = [
    [0xe9, 0xc4, 0x6a],
    [0x2a, 0x9d, 0x8f],
    [0x91, 0x36, 0x71],
    [0x91, 0xab, 0x3b],
    [0x3b, 0x70, 0xc2],
    [0xff, 0xa2, 0x89],
    [0x77, 0x42, 0x96],
    [0xc2, 0x98, 0x10],
    [0x07, 0x7d, 0xa0],
    [0xfe, 0x9c, 0xb5],
    [0x51, 0x9a, 0x47],
    [0x4f, 0x51, 0xaa],
];

const LONGEST_COLOUR: usize = 6;

/// Returns the first `needed` default colours, for a tiling whose colours the
/// user has not chosen.
///
/// The list holds [`MOST_DEFAULT_COLOURS`] colours and does not repeat, because two parts of a
/// tiling with the same colour would look like one colour of its colouring.
///
/// # Examples
///
/// ```
/// use escher_scene::default_colours;
///
/// let colours = default_colours(2)?;
/// assert_eq!(colours[0].to_srgb8(), [0xe9, 0xc4, 0x6a]);
/// assert_eq!(colours[1].to_srgb8(), [0x2a, 0x9d, 0x8f]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind [`ErrorKind::TooFewDefaultColours`] when
/// `needed` is above [`MOST_DEFAULT_COLOURS`].
pub fn default_colours(needed: u32) -> Result<Vec<Colour>> {
    usize::try_from(needed)
        .ok()
        .and_then(|count| DEFAULT_COLOURS.get(..count))
        .map(|entries| {
            entries
                .iter()
                .map(|&[red, green, blue]| Colour::from_srgb8(red, green, blue))
                .collect()
        })
        .ok_or_else(|| {
            Error::new(
                "take default colours",
                ErrorKind::TooFewDefaultColours {
                    needed,
                    available: DEFAULT_COLOURS.len(),
                },
            )
        })
}

/// Reads an opaque colour written as `#rrggbb` or `#rgb`, with hexadecimal
/// digits in either case.
///
/// Use this for a colour that the user types. In `#rrggbb`, each pair of
/// digits is one 8-bit channel in sRGB, the colour space of most screens and
/// image files. In `#rgb`, each digit stands for a pair of the same digit, so
/// `#e9c` is `#ee99cc`. The function ignores no character, not even a space
/// around the colour.
///
/// # Examples
///
/// ```
/// use escher_scene::parse_colour;
///
/// assert_eq!(parse_colour("#e9c46a")?.to_srgb8(), [0xe9, 0xc4, 0x6a]);
/// assert_eq!(parse_colour("#E9C")?, parse_colour("#ee99cc")?);
/// assert!(parse_colour("e9c46a").is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns an [`Error`] of kind [`ErrorKind::InvalidColour`] for every other
/// text. The error does not hold the text.
pub fn parse_colour(text: &str) -> Result<Colour> {
    read_colour(text).ok_or_else(|| Error::new("read colour", ErrorKind::InvalidColour))
}

/// Returns a colour as text in the form `#rrggbb`, with lower-case digits.
///
/// Use this to show a colour that the user can edit, or to store it. It is the
/// inverse of [`parse_colour`]: each channel is rounded to its 8-bit value in
/// sRGB, and the text gives the rounded colour back.
///
/// # Examples
///
/// ```
/// use escher_render::Colour;
/// use escher_scene::{colour_text, parse_colour};
///
/// let colour = Colour::from_srgb8(233, 196, 106);
/// assert_eq!(colour_text(colour), "#e9c46a");
/// assert_eq!(parse_colour(&colour_text(colour))?, colour);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn colour_text(colour: Colour) -> String {
    let [red, green, blue] = colour.to_srgb8();
    format!("#{red:02x}{green:02x}{blue:02x}")
}

fn read_colour(text: &str) -> Option<Colour> {
    let digits = text
        .strip_prefix('#')
        .filter(|digits| digits.len() <= LONGEST_COLOUR)?
        .bytes()
        .map(hex_digit)
        .collect::<Option<Vec<u8>>>()?;
    match *digits.as_slice() {
        [red, green, blue] => Some(Colour::from_srgb8(red * 17, green * 17, blue * 17)),
        [
            red_high,
            red_low,
            green_high,
            green_low,
            blue_high,
            blue_low,
        ] => Some(Colour::from_srgb8(
            red_high * 16 + red_low,
            green_high * 16 + green_low,
            blue_high * 16 + blue_low,
        )),
        _ => None,
    }
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
