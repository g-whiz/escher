use std::sync::Arc;

use escher_signature::Signature;

use crate::look::Look;
use crate::setup::Setup;
use crate::slots::{Pictures, Slots};
use crate::symmetry::Symmetry;
use crate::tiles::{Arrangement, Tiles};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Artwork {
    pub(super) symmetry: Option<Arc<Symmetry>>,
    pub(super) tiles: Tiles,
    pub(super) slots: Slots,
    pub(super) look: Look,
}

impl Artwork {
    pub(super) fn new() -> Self {
        Self {
            symmetry: None,
            tiles: Tiles::Basic(None),
            slots: Slots::default(),
            look: Setup::default().look,
        }
    }

    pub(super) fn signature(&self) -> Option<&Signature> {
        self.symmetry.as_ref().map(|symmetry| &symmetry.signature)
    }

    pub(super) fn settle(&mut self) {
        match (&self.tiles, &self.symmetry) {
            (Tiles::Basic(chosen), Some(symmetry)) => {
                let coloured = symmetry.colouring_or(chosen.as_ref());
                self.slots.carry_over(&coloured.colours, symmetry.pictures);
            }
            (
                Tiles::Polygons {
                    tiling,
                    arrangement,
                },
                _,
            ) => {
                let pictures = match arrangement {
                    Arrangement::Upright | Arrangement::Found(_) => Pictures::Shown,
                    Arrangement::Plain { .. } => Pictures::Refused,
                };
                self.slots
                    .carry_over(&arrangement.colours(tiling), pictures);
            }
            (Tiles::Basic(_), None) => {}
        }
    }
}
