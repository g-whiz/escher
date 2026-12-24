use core::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};

use super::Controller;
use crate::panel::{shown_text, to_f32};
use crate::session::{Action, Session};
use crate::shape::{TileShape, labels, position, value_at};
use crate::ui::{MainWindow, Panel, PanelState, ShapeRow, ShapeState};

pub(super) struct ShapePanel {
    rows: Rc<VecModel<ShapeRow>>,
    layouts: Cell<i32>,
    shown: RefCell<Option<TileShape>>,
}

pub(super) fn connect(window: &MainWindow, controller: &Rc<Controller>) {
    let state = window.global::<ShapeState<'_>>();
    let handler = Rc::clone(controller);
    state.on_slid(move |index, position| {
        if let Ok(index) = usize::try_from(index) {
            handler.act(Action::Slide, |session| {
                let value = session.shape().and_then(|shape| {
                    let parameter = shape.parameters().get(index)?;
                    Some(value_at(parameter, f64::from(position)))
                });
                if let Some(value) = value {
                    session.set_shape_value(index, value);
                }
            });
        }
    });
    let handler = Rc::clone(controller);
    state.on_entered(move |index, text| {
        if let Ok(index) = usize::try_from(index) {
            handler.act(Action::Single, |session| {
                session.enter_shape_value(index, &text);
                if session.shape_problem().is_none() {
                    handler.shape_panel.forget();
                }
            });
        }
    });
    let handler = Rc::clone(controller);
    state.on_reset(move || {
        handler.shape_panel.forget();
        handler.act(Action::Single, Session::reset_shape);
    });
}

impl ShapePanel {
    pub(super) fn new(window: &MainWindow) -> Self {
        let rows = Rc::new(VecModel::default());
        let state = window.global::<ShapeState<'_>>();
        state.set_rows(ModelRc::from(Rc::clone(&rows)));
        Self {
            rows,
            layouts: Cell::default(),
            shown: RefCell::default(),
        }
    }

    pub(super) fn forget(&self) {
        self.shown.replace(None);
    }

    pub(super) fn show(&self, session: &Session, window: &MainWindow) {
        let Some(shape) = session.shape() else {
            return;
        };
        let state = window.global::<ShapeState<'_>>();
        let panels = window.global::<PanelState<'_>>();
        if shape.parameters().is_empty() && panels.get_open() == Panel::Shape {
            panels.set_open(Panel::None);
        }
        state.set_problem(session.shape_problem().unwrap_or_default().into());
        let is_new = self.shown.replace(Some(shape.clone())).as_ref() != Some(shape);
        let parameters = shape.parameters();
        let mut rows = Vec::new();
        let described = parameters
            .iter()
            .zip(shape.values())
            .zip(labels(parameters));
        for (index, ((parameter, &value), label)) in described.enumerate() {
            let mut row = ShapeRow {
                label: label.into(),
                parameter: parameter.name().into(),
                minimum: to_f32(position(parameter, parameter.minimum())),
                maximum: to_f32(position(parameter, parameter.maximum())),
                position: to_f32(position(parameter, value)),
                text: shown_text(value.to_string()),
            };
            if let Some(present) = self.rows.row_data(index)
                && present.parameter == row.parameter
            {
                if session.is_sliding() {
                    row.position = present.position;
                }
                if !is_new {
                    row.text = present.text;
                }
            }
            rows.push(row);
        }
        self.set_rows(rows, window);
    }

    fn set_rows(&self, rows: Vec<ShapeRow>, window: &MainWindow) {
        let names = |row: &ShapeRow| (row.label.clone(), row.parameter.clone());
        if !self
            .rows
            .iter()
            .map(|row| names(&row))
            .eq(rows.iter().map(names))
        {
            self.rows.set_vec(rows);
            self.layouts.set(self.layouts.get().wrapping_add(1));
            let state = window.global::<ShapeState<'_>>();
            state.set_layouts(self.layouts.get());
            return;
        }
        for (index, row) in rows.into_iter().enumerate() {
            if self.rows.row_data(index).as_ref() != Some(&row) {
                self.rows.set_row_data(index, row);
            }
        }
    }
}
