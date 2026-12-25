use core::cell::{Cell, RefCell};
use std::rc::Rc;

use escher_signature::Signature;
use slint::{ComponentHandle as _, Image, Model as _, ModelRc, SharedString, VecModel};

use super::{Controller, index};
use crate::gallery::{Entry, GROUPS};
use crate::panel::shown_text;
use crate::session::{Action, NextTiles, Session};
use crate::slots::Pictures;
use crate::thumbnail::Thumbnail;
use crate::ui::{MainWindow, SymmetryState, ThumbnailGroup, ThumbnailItem};

pub(super) struct SymmetryPanel {
    groups: Rc<VecModel<ThumbnailGroup>>,
    listed: Vec<Listed>,
    shown: RefCell<Option<Signature>>,
    side: Cell<Option<u32>>,
}

struct Listed {
    entry: Entry,
    signature: Signature,
    group: usize,
    items: ModelRc<ThumbnailItem>,
    row: usize,
}

pub(super) fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let handler = Rc::clone(controller);
    let state = window.global::<SymmetryState<'_>>();
    state.on_choose(move |index| {
        let panel = &handler.symmetry_panel;
        let chosen = usize::try_from(index)
            .ok()
            .and_then(|index| panel.listed.get(index));
        if let Some(chosen) = chosen {
            handler.choose_entry(chosen.entry, &chosen.signature);
        }
    });
}

impl Controller {
    fn choose_entry(&self, entry: Entry, signature: &Signature) {
        if let Some(window) = self.window.upgrade() {
            window.set_signature(shown_text(entry.signature));
            window.set_signature_error(SharedString::new());
        }
        let is_shown = {
            let session = self.session.borrow();
            let shown = session.symmetry();
            shown.is_some_and(|symmetry| symmetry.signature == *signature)
        };
        if is_shown {
            self.act(Action::Single, |session| {
                session.forget_symmetry();
                session.choose_entry(entry);
            });
        } else {
            self.ask(NextTiles::Of(entry), signature.clone());
        }
    }

    pub(super) fn measure_thumbnails(&self, window: &MainWindow) {
        if let Some(side) = self.symmetry_panel.new_side(window.get_thumbnail_pixels()) {
            self.painter.give(|work| work.thumbnail_side = Some(side));
        }
    }
}

impl SymmetryPanel {
    pub(super) fn new(window: &MainWindow) -> Self {
        let mut listed = Vec::new();
        let mut groups = Vec::new();
        for (row, group) in GROUPS.iter().enumerate() {
            groups.push(ThumbnailGroup {
                name: group.name.into(),
                tilings: list(&mut listed, row, group.tilings()),
                signatures: list(&mut listed, row, group.signatures()),
                has_refusal: false,
            });
        }
        let groups = Rc::new(VecModel::from(groups));
        let state = window.global::<SymmetryState<'_>>();
        state.set_groups(ModelRc::from(Rc::clone(&groups)));
        Self {
            groups,
            listed,
            shown: RefCell::default(),
            side: Cell::default(),
        }
    }

    pub(super) fn new_side(&self, pixels: i32) -> Option<u32> {
        let side = u32::try_from(pixels).ok()?;
        (self.side.replace(Some(side)) != Some(side)).then_some(side)
    }

    pub(super) fn receive(&self, thumbnail: Thumbnail) {
        let mut listed = self.listed.iter();
        let Some(listed) = listed.find(|listed| listed.entry == thumbnail.entry) else {
            return;
        };
        let Some(mut item) = listed.items.row_data(listed.row) else {
            return;
        };
        item.picture = Image::from_rgb8(thumbnail.pixels);
        item.refuses_pictures = thumbnail.pictures == Pictures::Refused;
        listed.items.set_row_data(listed.row, item);
        if thumbnail.pictures == Pictures::Refused
            && let Some(mut group) = self.groups.row_data(listed.group)
            && !group.has_refusal
        {
            group.has_refusal = true;
            self.groups.set_row_data(listed.group, group);
        }
    }

    pub(super) fn forget(&self) {
        self.shown.replace(None);
    }

    pub(super) fn show(&self, session: &Session, window: &MainWindow) {
        let Some(symmetry) = session.symmetry() else {
            return;
        };
        let state = window.global::<SymmetryState<'_>>();
        let tiling = session.tiles().tiling().map(ToString::to_string);
        let chosen = self.listed.iter().position(|listed| {
            listed.signature == symmetry.signature && listed.entry.polygons == tiling.as_deref()
        });
        state.set_chosen(index(chosen));
        let mut shown = self.shown.borrow_mut();
        if shown.as_ref() != Some(&symmetry.signature) {
            *shown = Some(symmetry.signature.clone());
            let geometry = symmetry.domain.geometry();
            state.set_group(index(
                GROUPS.iter().position(|group| group.geometry == geometry),
            ));
        }
    }
}

fn list(
    listed: &mut Vec<Listed>,
    group: usize,
    entries: impl Iterator<Item = Entry>,
) -> ModelRc<ThumbnailItem> {
    let items = Rc::new(VecModel::default());
    for (row, entry) in entries.enumerate() {
        items.push(ThumbnailItem {
            index: index(Some(listed.len())),
            name: entry.name().into(),
            signature: entry.signature.into(),
            ..ThumbnailItem::default()
        });
        #[expect(
            clippy::expect_used,
            reason = "the signatures of the thumbnails are constants, and a test parses each one"
        )]
        let signature = entry
            .signature
            .parse()
            .expect("internal error: the signature of a thumbnail is valid");
        listed.push(Listed {
            entry,
            signature,
            group,
            items: ModelRc::from(Rc::clone(&items)),
            row,
        });
    }
    ModelRc::from(items)
}
