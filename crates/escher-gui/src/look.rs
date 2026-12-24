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

impl From<Look> for escher_project::Look {
    fn from(look: Look) -> Self {
        let Look {
            border,
            border_colour,
            background,
            shading,
        } = look;
        Self::new(border, border_colour, background, shading)
    }
}

impl TryFrom<escher_project::Look> for Look {
    type Error = &'static str;

    fn try_from(stored: escher_project::Look) -> Result<Self, Self::Error> {
        if !(0.0..=WIDEST_BORDER).contains(&stored.border()) {
            return Err("the width of its border is out of range");
        }
        Ok(Self {
            border: stored.border(),
            border_colour: stored.border_colour(),
            background: stored.background(),
            shading: stored.shading(),
        })
    }
}

#[cfg(test)]
mod tests {
    use escher_render::{Colour, Shading};

    use super::Look;

    #[test]
    fn wider_range_of_the_border_needs_a_new_version_of_the_project_file() {
        let accepted = |border| {
            let stored =
                escher_project::Look::new(border, Colour::BLACK, Colour::WHITE, Shading::Flat);
            Look::try_from(stored).is_ok()
        };
        for border in [0.0, 0.02] {
            assert!(accepted(border), "{border}");
        }
        for border in [-f64::MIN_POSITIVE, 0.02_f64.next_up(), f64::MAX, f64::MIN] {
            assert!(!accepted(border), "{border}");
        }
    }
}
