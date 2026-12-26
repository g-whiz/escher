use core::num::NonZeroU8;

use escher_render::{ErrorKind, HyperbolicModel, Ring as DrawnRing};

use crate::session::Request;
use crate::tiles::Tiles;

pub(crate) const AUTOMATIC: HyperbolicModel = HyperbolicModel::Ring {
    side: None,
    repeats: None,
};
const MOST_LISTED_REPEATS: u8 = 24;

pub(crate) fn is_ring(model: HyperbolicModel) -> bool {
    matches!(model, HyperbolicModel::Ring { .. })
}

pub(crate) fn disk_for_a_ring(model: HyperbolicModel) -> HyperbolicModel {
    if is_ring(model) {
        HyperbolicModel::Disk
    } else {
        model
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Unmatched,
    TooLong,
}

impl Refusal {
    pub(crate) fn of(error: &escher_render::Error) -> Option<Self> {
        match error.kind() {
            ErrorKind::RingNotClosed => Some(Self::Unmatched),
            ErrorKind::RingTooLong => Some(Self::TooLong),
            _ => None,
        }
    }

    pub(crate) fn reason(self, tiles: &Tiles) -> &'static str {
        match self {
            Self::Unmatched => self.hint(tiles),
            Self::TooLong => "This tiling repeats too rarely to close into a ring.",
        }
    }

    pub(crate) fn hint(self, tiles: &Tiles) -> &'static str {
        match (self, tiles) {
            (Self::Unmatched, Tiles::Basic(_)) => {
                "The colours do not match where the ring closes. Try another colouring."
            }
            (Self::Unmatched, Tiles::Polygons { .. }) => {
                "The pictures do not match where the ring closes. Try another arrangement."
            }
            (Self::TooLong, _) => {
                "This tiling repeats too rarely to close into a ring. Try another model."
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Layouts {
    pub(crate) number: u64,
    pub(crate) formed: u64,
    pub(crate) sides: Result<Vec<u32>, Refusal>,
}

impl Layouts {
    pub(crate) fn of(request: &Request) -> Option<Self> {
        let fill = request.fill().ok()?;
        let sides = match DrawnRing::closing_sides(&request.symmetry.domain, &fill) {
            Ok(sides) => Ok(sides),
            Err(error) => Err(Refusal::of(&error)?),
        };
        Some(Self {
            number: request.number,
            formed: request.formed,
            sides,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Choice<T> {
    pub(crate) items: Vec<(T, String)>,
    pub(crate) chosen: usize,
}

impl<T: Copy + PartialEq> Choice<T> {
    fn new(items: Vec<(T, String)>, chosen: T) -> Self {
        let place = items.iter().position(|&(item, _)| item == chosen);
        Self {
            chosen: place.unwrap_or(0),
            items,
        }
    }
}

pub(crate) fn repeats(
    chosen: Option<NonZeroU8>,
    drawn: Option<DrawnRing>,
) -> Choice<Option<NonZeroU8>> {
    let automatic = match drawn {
        Some(ring) if chosen.is_none() => format!("Automatic ({})", ring.repeats()),
        _ => "Automatic".to_owned(),
    };
    let listed = (1..=MOST_LISTED_REPEATS).filter_map(NonZeroU8::new);
    let stored = chosen.filter(|chosen| chosen.get() > MOST_LISTED_REPEATS);
    let numbers = listed.chain(stored);
    let items = numbers.map(|number| (Some(number), number.to_string()));
    Choice::new(
        [(None, automatic)].into_iter().chain(items).collect(),
        chosen,
    )
}

pub(crate) fn layouts(chosen: Option<u32>, closing: &[u32]) -> Choice<Option<u32>> {
    let items = closing
        .iter()
        .map(|&side| (Some(side), format!("Layout {}", side.saturating_add(1))));
    let automatic = (None, "Automatic".to_owned());
    Choice::new([automatic].into_iter().chain(items).collect(), chosen)
}
