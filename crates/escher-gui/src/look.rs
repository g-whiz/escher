use escher_render::{Colour, Shading};

const WIDEST_BORDER: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) border: f64,
    pub(crate) border_colour: Colour,
    pub(crate) background: Colour,
    pub(crate) shading: Shading,
}

impl Look {
    pub(crate) const DEFAULT: Self = Self {
        border: 0.002,
        border_colour: Colour::BLACK,
        background: Colour::WHITE,
        shading: Shading::Phong,
    };

    pub(crate) fn with_border(self, share: f64) -> Self {
        Self {
            border: share.clamp(0.0, WIDEST_BORDER),
            ..self
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "a slider in the window needs no more digits than an f32 has"
    )]
    pub(crate) fn thousandths(self) -> f32 {
        (1000.0 * self.border) as f32
    }

    pub(crate) fn border_width(self, width: u32, height: u32) -> f64 {
        self.border * f64::from(width.min(height))
    }
}
