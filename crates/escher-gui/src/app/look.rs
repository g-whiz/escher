use core::cell::Cell;
use std::rc::Rc;

use escher_render::{Colour, Shading};
use escher_scene::{colour_text, parse_colour};
use escher_signature::Geometry;
use slint::{ComponentHandle as _, Model as _, ModelRc, SharedString, VecModel};

use super::{Controller, choice};
use crate::look::Look;
use crate::panel::{picked_colour, shown_colour, shown_text};
use crate::session::{Action, Session};
use crate::ui::{LookState, MainWindow};

const PLAIN_COLOURS: [[u8; 3]; 6] = [
    [0; 3],
    [0x40; 3],
    [0x80; 3],
    [0xc0; 3],
    [0xf4, 0xec, 0xd8],
    [0xff; 3],
];

#[derive(Debug, Default)]
pub(super) struct LookPanel {
    shown: Cell<Option<Look>>,
}

pub(super) fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let state = window.global::<LookState<'_>>();
    let swatches: Vec<_> = PLAIN_COLOURS
        .into_iter()
        .map(|[red, green, blue]| Colour::from_srgb8(red, green, blue))
        .map(shown_colour)
        .chain(window.get_swatches().iter().take(6))
        .collect();
    state.set_swatches(ModelRc::new(VecModel::from(swatches)));
    let handler = Rc::clone(controller);
    state.on_width_chosen(move |thousandths| {
        handler.change_look(Action::Slide, |look| {
            look.with_border(f64::from(thousandths) / 1000.0)
        });
    });
    let handler = Rc::clone(controller);
    state.on_border_chosen(move |colour, slides| {
        handler.change_look(choice(slides), |look| Look {
            border_colour: picked_colour(colour),
            ..look
        });
    });
    let handler = Rc::clone(controller);
    state.on_border_entered(move |text| {
        handler.enter_look(&text, |look, border_colour| Look {
            border_colour,
            ..look
        });
    });
    let handler = Rc::clone(controller);
    state.on_background_chosen(move |colour, slides| {
        handler.change_look(choice(slides), |look| Look {
            background: picked_colour(colour),
            ..look
        });
    });
    let handler = Rc::clone(controller);
    state.on_background_entered(move |text| {
        handler.enter_look(&text, |look, background| Look { background, ..look });
    });
    let handler = Rc::clone(controller);
    state.on_shading_chosen(move |shaded| {
        let shading = if shaded {
            Shading::Phong
        } else {
            Shading::Flat
        };
        handler.change_look(Action::Single, |look| Look { shading, ..look });
    });
}

impl Controller {
    fn change_look(&self, action: Action, change: impl FnOnce(Look) -> Look) {
        self.act(action, |session| session.set_look(change(session.look())));
    }

    fn enter_look(&self, text: &SharedString, change: impl FnOnce(Look, Colour) -> Look) {
        self.look_panel.forget();
        let colour = parse_colour(text.trim());
        self.change_look(Action::Single, |look| {
            colour.map_or(look, |colour| change(look, colour))
        });
    }
}

impl LookPanel {
    pub(super) fn forget(&self) {
        self.shown.set(None);
    }

    pub(super) fn show(&self, session: &Session, window: &MainWindow) {
        let state = window.global::<LookState<'_>>();
        let geometry = session
            .symmetry()
            .map(|symmetry| symmetry.domain.geometry());
        state.set_ball(geometry == Some(Geometry::Spherical));
        let look = session.look();
        if self.shown.replace(Some(look)) == Some(look) {
            return;
        }
        state.set_border_width(look.thousandths());
        state.set_border_colour(shown_colour(look.border_colour));
        state.set_border_text(shown_text(colour_text(look.border_colour)));
        state.set_background(shown_colour(look.background));
        state.set_background_text(shown_text(colour_text(look.background)));
        state.set_shaded(look.shading == Shading::Phong);
    }
}
