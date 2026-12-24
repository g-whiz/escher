use std::sync::Arc;

use escher_signature::Signature;

use super::tiles::Arrangements;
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

    pub(super) fn settle(&mut self, arrangements: &Arrangements) {
        arrangements.settle(&mut self.tiles);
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
                let colours = arrangement.colours(tiling);
                match arrangement {
                    Arrangement::Awaited => self.slots.hold_back(&colours, Pictures::Awaited),
                    Arrangement::Missing(_) if !tiling.has_several_kinds() => {
                        self.slots.hold_back(&colours, Pictures::Refused);
                    }
                    Arrangement::Plain(_) | Arrangement::Missing(_) => {
                        self.slots.carry_over(&colours, Pictures::Refused);
                    }
                    Arrangement::Found { .. } => {
                        self.slots.carry_over(&colours, Pictures::Shown);
                    }
                }
            }
            (Tiles::Basic(_), None) => {}
        }
    }

    pub(super) fn settled(&self, arrangements: &Arrangements) -> Self {
        let mut settled = self.clone();
        settled.settle(arrangements);
        settled
    }
}
