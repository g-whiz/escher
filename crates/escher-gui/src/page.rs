use escher_project::PageShape;
use escher_render::{Colour, Fill, RenderOptions};

use crate::symmetry::{reason, sentence};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Window,
    Ratio(u32, u32),
    Typed,
}

pub(crate) const SHAPES: [(Shape, &str); 9] = [
    (Shape::Window, "As the window"),
    (Shape::Ratio(1, 1), "Square"),
    (Shape::Ratio(4, 3), "4:3"),
    (Shape::Ratio(3, 2), "3:2"),
    (Shape::Ratio(16, 9), "16:9"),
    (Shape::Ratio(3, 4), "3:4 upright"),
    (Shape::Ratio(2, 3), "2:3 upright"),
    (Shape::Ratio(9, 16), "9:16 upright"),
    (Shape::Typed, "Width and height"),
];

pub(crate) const SAMPLES: [(u32, &str); 5] = [
    (1, "1"),
    (2, "2 x 2"),
    (4, "4 x 4"),
    (8, "8 x 8"),
    (16, "16 x 16"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Page {
    pub(crate) shape: Shape,
    pub(crate) longer: u32,
    pub(crate) typed: Size,
    pub(crate) samples: u32,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            shape: Shape::Window,
            longer: 4096,
            typed: Size {
                width: 4096,
                height: 4096,
            },
            samples: 4,
        }
    }
}

impl Page {
    pub(crate) fn size(self, canvas: Size) -> Result<Size, String> {
        match self.shape {
            Shape::Window => canvas.scaled(self.longer),
            Shape::Ratio(width, height) => Size { width, height }.scaled(self.longer),
            Shape::Typed => self.typed.accepted(),
        }
    }

    pub(crate) fn picture_area(self) -> Option<Size> {
        match self.shape {
            Shape::Window => None,
            Shape::Ratio(width, height) => Some(Size { width, height }),
            Shape::Typed => Some(self.typed),
        }
    }
}

impl From<Page> for escher_project::Page {
    fn from(page: Page) -> Self {
        let Page {
            shape,
            longer,
            typed: Size { width, height },
            samples,
        } = page;
        let shape = match shape {
            Shape::Window => PageShape::Window,
            Shape::Ratio(width, height) => PageShape::Ratio { width, height },
            Shape::Typed => PageShape::Typed,
        };
        Self::new(shape, longer, [width, height], samples)
    }
}

impl TryFrom<escher_project::Page> for Page {
    type Error = &'static str;

    fn try_from(stored: escher_project::Page) -> Result<Self, Self::Error> {
        let shape = match stored.shape() {
            PageShape::Window => Shape::Window,
            PageShape::Ratio { width, height } => Shape::Ratio(width, height),
            PageShape::Typed => Shape::Typed,
        };
        let [width, height] = stored.typed();
        let typed = Size { width, height }.accepted();
        let is_known = SHAPES.iter().any(|&(known, _)| known == shape)
            && SAMPLES.iter().any(|&(known, _)| known == stored.samples());
        match typed {
            Ok(typed) if is_known => Ok(Self {
                shape,
                longer: stored.longer(),
                typed,
                samples: stored.samples(),
            }),
            _ => Err("a setting of its export is out of range"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Size {
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl Size {
    pub(crate) fn typed(width: &str, height: &str) -> Result<Self, String> {
        Self {
            width: pixels(width)?,
            height: pixels(height)?,
        }
        .accepted()
    }

    fn scaled(self, longer: u32) -> Result<Self, String> {
        let side = |own: u32| {
            let whole = u64::from(self.width.max(self.height)).max(1);
            let scaled = (2 * u64::from(longer) * u64::from(own) + whole) / (2 * whole);
            u32::try_from(scaled).unwrap_or(u32::MAX)
        };
        let least = longer.min(1);
        Self {
            width: side(self.width).max(least),
            height: side(self.height).max(least),
        }
        .accepted()
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the window needs no more digits of a ratio than an f32 has"
    )]
    pub(crate) fn ratio(self) -> f32 {
        (f64::from(self.width) / f64::from(self.height)) as f32
    }

    fn accepted(self) -> Result<Self, String> {
        RenderOptions::builder(Fill::One(Colour::BLACK))
            .size(self.width, self.height)
            .build()
            .map(|_| self)
            .map_err(|error| sentence(&reason(&error, "cannot build render options: ")))
    }
}

pub(crate) fn pixels(text: &str) -> Result<u32, String> {
    text.trim()
        .parse()
        .ok()
        .ok_or_else(|| "Type a whole number of pixels, such as 4096.".to_owned())
}

#[cfg(test)]
mod tests {
    use escher_project::PageShape;

    use super::{Page, SAMPLES, SHAPES, Shape, Size, pixels};

    #[test]
    fn wider_range_of_the_export_needs_a_new_version_of_the_project_file() {
        let stored = |shape, longer, typed, samples| {
            let stored = escher_project::Page::new(shape, longer, typed, samples);
            let page = Page::try_from(stored);
            assert!(page.is_err() || page.map(escher_project::Page::from) == Ok(stored));
            page.is_ok()
        };
        let typed = |width, height| stored(PageShape::Typed, 1, [width, height], 1);
        for (width, height, accepted) in [
            (1, 1, true),
            (0, 1, false),
            (1, 0, false),
            (16384, 4096, true),
            (16385, 1, false),
            (16384, 4097, false),
            (u32::MAX, u32::MAX, false),
        ] {
            assert_eq!(typed(width, height), accepted, "{width} x {height}");
        }
        let samples = (0..=300).chain([u32::MAX]);
        let samples = samples.filter(|&samples| stored(PageShape::Window, 0, [1, 1], samples));
        assert_eq!(samples.collect::<Vec<_>>(), [1, 2, 4, 8, 16]);
        assert!(stored(PageShape::Window, u32::MAX, [1, 1], 1));
        let ratios = (0..=100).flat_map(|width| (0..=100).map(move |height| (width, height)));
        let ratios = ratios
            .filter(|&(width, height)| stored(PageShape::Ratio { width, height }, 1, [1, 1], 1));
        let known = [(1, 1), (2, 3), (3, 2), (3, 4), (4, 3), (9, 16), (16, 9)];
        assert_eq!(ratios.collect::<Vec<_>>(), known);
    }

    fn size(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    fn shaped(shape: Shape, longer: u32) -> Page {
        Page {
            shape,
            longer,
            ..Page::default()
        }
    }

    #[test]
    fn size_gives_the_longer_side_to_the_longer_side_of_the_shape() {
        let canvas = size(699, 543);
        for (shape, longer, expected) in [
            (Shape::Window, 4096, size(4096, 3182)),
            (Shape::Ratio(1, 1), 300, size(300, 300)),
            (Shape::Ratio(16, 9), 4096, size(4096, 2304)),
            (Shape::Ratio(9, 16), 4096, size(2304, 4096)),
            (Shape::Ratio(3000, 1), 100, size(100, 1)),
        ] {
            assert_eq!(shaped(shape, longer).size(canvas), Ok(expected));
        }
        let page = Page {
            typed: size(30, 70),
            ..shaped(Shape::Typed, 5)
        };
        assert_eq!(page.size(canvas), Ok(size(30, 70)));
    }

    #[test]
    fn size_explains_what_the_renderer_refuses() {
        let canvas = size(2, 1);
        for (shape, longer, expected) in [
            (
                Shape::Ratio(4, 3),
                16384,
                "The image size 16384x12288 has more than 67108864 pixels.",
            ),
            (
                Shape::Window,
                16385,
                "The image size 16385x8193 is larger than 16384 pixels on a side.",
            ),
        ] {
            let found = shaped(shape, longer).size(canvas);
            assert_eq!(found, Err(expected.to_owned()));
        }
        assert!(shaped(Shape::Window, 0).size(canvas).is_err());
        assert!(Size::typed("0", "5").is_err());
        assert_eq!(Size::typed("16384", " 4096 "), Ok(size(16384, 4096)));
    }

    #[test]
    fn pixels_takes_whole_numbers_only() {
        assert_eq!(pixels(" 0300 "), Ok(300));
        for text in ["", "12.5", "-3", "wide", "99999999999"] {
            let expected = "Type a whole number of pixels, such as 4096.";
            assert_eq!(pixels(text), Err(expected.to_owned()));
        }
    }

    #[test]
    fn lists_name_their_entries_and_hold_the_defaults() {
        for (shape, name) in SHAPES {
            if let Shape::Ratio(width, height) = shape
                && width != height
            {
                let ratio = format!("{width}:{height}");
                assert_eq!(name.split(' ').next(), Some(ratio.as_str()));
                assert_eq!(name.ends_with(" upright"), width < height, "{name}");
            }
        }
        let Page { shape, samples, .. } = Page::default();
        assert!(SHAPES.iter().any(|&(listed, _)| listed == shape));
        assert!(SAMPLES.iter().any(|&(listed, _)| listed == samples));
    }
}
