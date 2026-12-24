use core::fmt;

use escher_scene::MOST_DEFAULT_COLOURS;

use crate::project::PictureFormat;

pub(crate) const TEXT_ENTRY: &str = "project.json";
pub(crate) const MOST_PICTURES: u8 = MOST_DEFAULT_COLOURS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PictureEntry {
    number: u8,
    format: PictureFormat,
}

impl PictureEntry {
    pub(crate) fn new(number: u8, format: PictureFormat) -> Self {
        Self { number, format }
    }

    pub(crate) fn parse(name: &[u8]) -> Option<Self> {
        (1..=MOST_PICTURES)
            .flat_map(|number| PictureFormat::ALL.map(|format| Self { number, format }))
            .find(|entry| entry.to_string().as_bytes() == name)
    }

    pub(crate) fn format(self) -> PictureFormat {
        self.format
    }
}

impl fmt::Display for PictureEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { number, format } = self;
        write!(formatter, "pictures/{number}.{}", format.extension())
    }
}
