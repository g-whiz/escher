use core::num::NonZeroU8;

use escher_render::{
    ErrorKind, HyperbolicModel, PictureMap, RenderOptions, Renderer, Ring as DrawnRing,
};
use escher_signature::Geometry;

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

pub(crate) fn around_any_side(model: HyperbolicModel) -> Option<HyperbolicModel> {
    match model {
        HyperbolicModel::Ring {
            side: Some(_),
            repeats,
        } => Some(HyperbolicModel::Ring {
            side: None,
            repeats,
        }),
        _ => None,
    }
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
pub(crate) struct Lines {
    pub(crate) number: u64,
    pub(crate) formed: u64,
    pub(crate) sides: Result<Vec<u32>, Refusal>,
}

impl Lines {
    pub(crate) fn of(request: &Request) -> Option<Self> {
        let domain = &request.symmetry.domain;
        if domain.geometry() != Geometry::Hyperbolic {
            return None;
        }
        let fill = request.fill().ok()?;
        let map = PictureMap::new(domain);
        let refusal = |side| {
            let model = HyperbolicModel::Ring {
                side: Some(side),
                repeats: None,
            };
            let options = RenderOptions::builder(fill.clone())
                .size(1, 1)
                .model(model)
                .build();
            let renderer =
                options.and_then(|options| Renderer::with_picture_map(domain, options, &map));
            renderer.map_or_else(|error| Refusal::of(&error), |_| None)
        };
        let count = u32::try_from(domain.sides().len()).ok()?;
        let refusals: Vec<_> = (0..count).map(|side| (side, refusal(side))).collect();
        let closing = refusals.iter().filter(|(_, refusal)| refusal.is_none());
        let closing: Vec<u32> = closing.map(|&(side, _)| side).collect();
        let is_unmatched =
            |(_, refusal): &(u32, Option<Refusal>)| *refusal == Some(Refusal::Unmatched);
        Some(Self {
            number: request.number,
            formed: request.formed,
            sides: if !closing.is_empty() {
                Ok(closing)
            } else if refusals.iter().any(is_unmatched) {
                Err(Refusal::Unmatched)
            } else {
                Err(Refusal::TooLong)
            },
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

pub(crate) fn lines(chosen: Option<u32>, closing: &[u32]) -> Choice<Option<u32>> {
    let mut sides: Vec<u32> = closing.iter().copied().chain(chosen).collect();
    sides.sort_unstable();
    sides.dedup();
    let items = sides
        .into_iter()
        .map(|side| (Some(side), format!("Along side {}", side.saturating_add(1))));
    let automatic = (None, "Automatic".to_owned());
    Choice::new([automatic].into_iter().chain(items).collect(), chosen)
}
