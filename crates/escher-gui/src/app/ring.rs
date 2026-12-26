use core::num::NonZeroU8;
use std::rc::Rc;

use escher_render::HyperbolicModel;
use slint::{Model as _, ModelRc, SharedString, VecModel};

use super::{Controller, MODELS, index};
use crate::ring::{Choice, is_ring, lines, repeats};
use crate::session::{Action, Session};
use crate::ui::MainWindow;

const NO_RING: &str = "Ring (not possible)";

pub(super) fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let handler = Rc::clone(controller);
    window.on_model_chosen(move |index| {
        let place = usize::try_from(index).ok();
        if let Some(&(model, _)) = place.and_then(|place| MODELS.get(place)) {
            handler.act(Action::Single, |session| {
                if is_ring(model) {
                    session.choose_ring();
                } else {
                    session.choose_model(model);
                }
            });
        }
    });
    let handler = Rc::clone(controller);
    window.on_line_chosen(move |index| {
        let line = item(&present_lines(&handler.session.borrow()), index);
        if let Some(line) = line {
            handler.act(Action::Single, |session| session.choose_line(line));
        }
    });
    let handler = Rc::clone(controller);
    window.on_repeats_chosen(move |index| {
        let number = item(&present_repeats(&handler.session.borrow()), index);
        if let Some(number) = number {
            handler.act(Action::Single, |session| session.choose_repeats(number));
        }
    });
}

fn item<T: Copy>(choice: &Choice<T>, index: i32) -> Option<T> {
    let place = usize::try_from(index).ok()?;
    choice.items.get(place).map(|&(item, _)| item)
}

fn ring_values(session: &Session) -> (Option<u32>, Option<NonZeroU8>) {
    match session.model() {
        HyperbolicModel::Ring { side, repeats } => (side, repeats),
        _ => (None, None),
    }
}

fn present_lines(session: &Session) -> Choice<Option<u32>> {
    lines(ring_values(session).0, session.closing_lines())
}

fn present_repeats(session: &Session) -> Choice<Option<NonZeroU8>> {
    repeats(ring_values(session).1, session.drawn_ring())
}

pub(super) fn show(session: &Session, window: &MainWindow) {
    let has_ring = session.refused_ring().is_none();
    let labels = MODELS.iter().map(|&(model, label)| {
        if is_ring(model) && !has_ring {
            NO_RING
        } else {
            label
        }
    });
    show_list(labels, &window.get_models(), |list| window.set_models(list));
    let kind = |model| core::mem::discriminant(&model);
    let mut models = MODELS.iter();
    let model = models.position(|&(model, _)| kind(model) == kind(session.model()));
    window.set_model(index(model));
    window.set_ring(is_ring(session.model()));
    let hint = session.open_ring().and(session.ring_hint());
    window.set_ring_hint(hint.unwrap_or_default().into());
    let choice = present_lines(session);
    show_list(texts(&choice), &window.get_lines(), |list| {
        window.set_lines(list);
    });
    window.set_line(index(Some(choice.chosen)));
    let choice = present_repeats(session);
    show_list(texts(&choice), &window.get_repeats(), |list| {
        window.set_repeats(list);
    });
    window.set_repeat(index(Some(choice.chosen)));
}

fn texts<T>(choice: &Choice<T>) -> impl Iterator<Item = &str> {
    choice.items.iter().map(|(_, text)| text.as_str())
}

fn show_list<'a>(
    texts: impl Iterator<Item = &'a str>,
    shown: &ModelRc<SharedString>,
    show: impl FnOnce(ModelRc<SharedString>),
) {
    let texts: Vec<SharedString> = texts.map(SharedString::from).collect();
    if !Iterator::eq(shown.iter(), texts.iter().cloned()) {
        show(ModelRc::new(VecModel::from(texts)));
    }
}
