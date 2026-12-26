use std::sync::Arc;

use super::artwork::Artwork;
use super::{Action, Session, Shown};
use crate::shape::TileShape;
use crate::slots::{Pictures, typed_number};
use crate::symmetry::Symmetry;

const NOT_A_NUMBER: &str = "Type a number, such as 1.5.";

impl Session {
    pub(crate) fn shape(&self) -> Option<&TileShape> {
        self.symmetry().map(|symmetry| &symmetry.shape)
    }

    pub(crate) fn shape_problem(&self) -> Option<&str> {
        self.shape_problem.as_deref()
    }

    pub(crate) fn is_sliding(&self) -> bool {
        self.history.is_running(Action::Slide)
    }

    pub(crate) fn set_shape_value(&mut self, index: usize, value: f64) {
        if let Some(shape) = self.shape().and_then(|shape| shape.with(index, value)) {
            self.change_shape(shape);
        }
    }

    pub(crate) fn enter_shape_value(&mut self, index: usize, text: &str) {
        match typed_number(text) {
            Some(value) => self.set_shape_value(index, value),
            None => self.shape_problem = Some(NOT_A_NUMBER.to_owned()),
        }
    }

    pub(crate) fn reset_shape(&mut self) {
        if let Some(shape) = self.shape().map(TileShape::reset) {
            self.change_shape(shape);
        }
    }

    fn change_shape(&mut self, shape: TileShape) {
        self.shape_problem = None;
        let Some(symmetry) = &self.artwork.symmetry else {
            return;
        };
        if symmetry.shape == shape {
            return;
        }
        match symmetry.reshaped(shape) {
            Ok(symmetry) => {
                self.artwork.symmetry = Some(Arc::new(symmetry));
                self.artwork.settle(&self.arrangements);
                self.start_shape();
            }
            Err(problem) => self.shape_problem = Some(problem),
        }
    }

    pub(super) fn refuse_pictures(&mut self) {
        let Some(symmetry) = &self.artwork.symmetry else {
            return;
        };
        self.artwork.symmetry = Some(Arc::new(Symmetry {
            pictures: Pictures::Refused,
            has_lost_pictures: true,
            ..Symmetry::clone(symmetry)
        }));
        self.outlined = None;
        self.artwork.settle(&self.arrangements);
        self.source_hold = None;
        self.end_editing();
        self.change_image();
    }

    pub(super) fn follow_shape(&mut self, left: &Artwork) {
        if left.symmetry != self.artwork.symmetry {
            self.start_shape();
        }
    }

    fn start_shape(&mut self) {
        self.formed += 1;
        self.ring.is_wanted = false;
        self.source_hold = None;
        self.end_editing();
        self.change_image();
    }

    pub(super) fn is_of_present_shape(&self, shown: &Shown) -> bool {
        shown.formed == self.formed
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_domain::{FundamentalDomain, ShapeParameters};
    use escher_render::{Colour, Fill, PictureMap, RenderOptions, Renderer, View};
    use glam::DVec2;

    use super::NOT_A_NUMBER;
    use crate::session::artwork::Artwork;
    use crate::session::history::History;
    use crate::session::tests::{MIDDLE, SIZE, apply, session, shown, symmetry};
    use crate::session::{Action, NextTiles, Session, Shown};
    use crate::slots::{Picture, Pictures};
    use crate::ui::{Command, Grip, PlacementField};

    type Act = fn(&mut Session);

    const EXTREME: [f64; 4] = [3.5, 3.5, 0.5, 3.5];
    const WIDTH: usize = 4;
    const REFUSED: f64 = 0.5;
    const STEP: DVec2 = DVec2::new(7.0, -4.0);

    fn slide(session: &mut Session, index: usize, value: f64) {
        session.act(Action::Slide, |session| {
            session.set_shape_value(index, value);
        });
    }

    fn end_slide(session: &mut Session) {
        session.act(Action::Single, |_| {});
    }

    fn enter(session: &mut Session, index: usize, text: &str) {
        session.act(Action::Single, |session| {
            session.enter_shape_value(index, text);
        });
    }

    fn paint(session: &mut Session, colour: Colour) {
        session.act(Action::Single, |session| session.paint(colour));
    }

    fn values(session: &Session) -> Vec<f64> {
        let shape = session.shape().expect("a symmetry is applied");
        shape.values().to_vec()
    }

    fn draw(session: &mut Session) {
        let frame = shown(session, session.laid, 1.0);
        assert!(session.show(frame));
    }

    fn click(session: &mut Session) {
        session.act(Action::Drag, |session| {
            session.grab(Grip::Slide, MIDDLE + STEP);
        });
        session.act(Action::Drag, |session| session.release(Grip::Slide));
    }

    fn with_pictures(text: &str) -> Session {
        let mut session = session(text);
        for slot in 0..session.slots().active() {
            let opening = session.open_picture(slot).expect("the slot exists");
            let picture = Picture::grey("grey.png");
            session.receive_picture(slot, opening, Ok(picture));
        }
        session
    }

    fn undo_all(session: &mut Session) -> Vec<Artwork> {
        let mut states = vec![session.artwork.clone()];
        while session.undo() {
            states.push(session.artwork.clone());
        }
        states
    }

    fn extreme() -> Session {
        let mut session = session("*22222222");
        for (index, value) in EXTREME.into_iter().enumerate() {
            slide(&mut session, index, value);
            assert_eq!(session.shape_problem(), None);
        }
        end_slide(&mut session);
        session
    }

    #[test]
    fn slide_is_one_step_and_keeps_everything_but_the_domain() {
        for text in ["o", "*2222", "*22222", "*3333", "2222"] {
            let mut session = with_pictures(text);
            session.enter_placement(PlacementField::Right, "20");
            session.command(Command::ZoomIn);
            session.history = History::default();
            let (before, view) = (session.artwork.clone(), session.view());
            for value in [1.1, 1.3, 1.6] {
                slide(&mut session, 0, value);
            }
            end_slide(&mut session);
            let after = session.artwork.clone();
            assert_eq!(values(&session)[0].to_string(), "1.6", "{text}");
            assert_eq!(session.view(), view, "{text}");
            assert_eq!(after.slots, before.slots, "{text}");
            assert_eq!((&after.tiles, after.look), (&before.tiles, before.look));
            let pictures = |artwork: &Artwork| artwork.symmetry.as_ref().map(|one| one.pictures);
            assert_eq!(pictures(&after), Some(Pictures::Shown), "{text}");
            session.command(Command::ZoomIn);
            let view = session.view();
            assert!(session.undo(), "{text}");
            assert_eq!(session.artwork, before, "{text}");
            assert_eq!(session.view(), view, "{text}");
            assert!(!session.can_undo(), "{text}");
            assert!(session.redo(), "{text}");
            assert_eq!(session.artwork, after, "{text}");
        }
    }

    #[test]
    fn image_shows_the_domain_of_the_values_in_the_colouring_of_the_default_shape() {
        for (text, settings) in [
            ("o", [("aspect", 1.7), ("skew", 0.3)].as_slice()),
            ("*22222", &[("cornerpair1.length", 1.5)]),
            ("*3333", &[("slice1.length", 0.9)]),
        ] {
            let mut session = session(text);
            let mut parameters = ShapeParameters::new();
            for (index, &(name, value)) in settings.iter().enumerate() {
                parameters.set(name, value);
                enter(&mut session, index, &value.to_string());
            }
            let first = symmetry(text);
            let expected = FundamentalDomain::build_with(&first.signature, &parameters);
            let expected = expected.expect("the domain is built");
            let request = session.take_request().expect("the shape changed");
            let image = |domain: &FundamentalDomain, fill| {
                let options = RenderOptions::builder(fill).size(60, 45).build();
                let renderer = Renderer::new(domain, options.expect("the options are valid"));
                renderer.expect("the domain has a renderer").render().0
            };
            let fill = || {
                first
                    .colouring
                    .fill(&first.domain, request.paints.clone())
                    .expect("the fill is valid")
            };
            let shown = request.fill().expect("the fill is valid");
            let shown = image(&request.symmetry.domain, shown);
            assert!(shown == image(&expected, fill()), "{text}");
            assert!(shown != image(&first.domain, fill()), "{text}");
        }
    }

    #[test]
    fn slide_there_and_back_makes_no_step_and_reset_makes_one() {
        let mut session = session("o");
        slide(&mut session, 0, 2.0);
        slide(&mut session, 0, 1.0);
        end_slide(&mut session);
        assert!(!session.can_undo());
        enter(&mut session, 0, "2,5");
        enter(&mut session, 1, " 0.25 ");
        assert_eq!(values(&session), [2.5, 0.25]);
        session.act(Action::Single, Session::reset_shape);
        assert_eq!(values(&session), [1.0, 0.0]);
        session.act(Action::Single, Session::reset_shape);
        assert_eq!(undo_all(&mut session).len(), 4);
        assert_eq!(values(&session), [1.0, 0.0]);
    }

    #[test]
    fn action_between_two_shapes_has_its_own_step() {
        let mut session = session("*22222");
        let first = values(&session);
        slide(&mut session, 0, 1.5);
        paint(&mut session, Colour::BLACK);
        slide(&mut session, 0, 2.0);
        slide(&mut session, 1, 2.0);
        end_slide(&mut session);
        let states = undo_all(&mut session);
        assert_eq!(states.len(), 4);
        let sides = states.iter().map(|artwork| {
            let symmetry = artwork.symmetry.as_ref().expect("a symmetry is applied");
            symmetry.shape.values()[0].to_string()
        });
        let first = first[0].to_string();
        assert_eq!(sides.collect::<Vec<_>>(), ["2", "1.5", "1.5", &first]);
    }

    #[test]
    fn refused_shape_leaves_the_last_one_and_a_message() {
        let clear: [(&str, Act); 3] = [
            ("another shape", |session| slide(session, WIDTH, 2.0)),
            ("undo", |session| assert!(session.undo())),
            ("symmetry", |session| apply(session, "o")),
        ];
        for (name, clear) in clear {
            let mut session = extreme();
            let before = session.artwork.clone();
            slide(&mut session, WIDTH, REFUSED);
            end_slide(&mut session);
            assert_eq!(session.artwork, before, "{name}");
            enter(&mut session, WIDTH, "0.5");
            assert_eq!(session.artwork, before, "{name}");
            assert_eq!(
                session.shape_problem(),
                Some("The shape is too extreme to build accurately."),
            );
            paint(&mut session, Colour::WHITE);
            assert!(session.shape_problem().is_some(), "{name}");
            clear(&mut session);
            assert_eq!(session.shape_problem(), None, "{name}");
        }
    }

    #[test]
    fn refused_text_changes_nothing_and_leaves_a_message() {
        let mut session = session("o");
        for text in ["", "wide", "1.5x", "NaN"] {
            let before = session.artwork.clone();
            enter(&mut session, 0, text);
            assert_eq!(session.artwork, before, "{text}");
            assert_eq!(session.shape_problem(), Some(NOT_A_NUMBER), "{text}");
            enter(&mut session, 0, "1.5");
            assert_eq!(session.shape_problem(), None, "{text}");
        }
        for (text, value) in [("100", "8"), ("-inf", "0.125"), ("1e999", "8")] {
            enter(&mut session, 0, text);
            assert_eq!(session.shape_problem(), None, "{text}");
            assert_eq!(values(&session)[0].to_string(), value, "{text}");
        }
    }

    #[test]
    fn present_signature_again_starts_with_the_default_shape_in_one_step() {
        let mut session = session("o");
        enter(&mut session, 0, "2");
        let shaped = session.artwork.clone();
        session.act(Action::Single, |session| session.command(Command::ZoomIn));
        session.history = History::default();
        let mut number = 0;
        session.act(Action::Single, |session| {
            number = session.ask_symmetry(NextTiles::Same);
        });
        assert!(session.accept_answer(number));
        session.receive_symmetry(symmetry("o"));
        assert_eq!(values(&session), [1.0, 0.0]);
        assert_eq!(session.view(), View::HOME);
        assert!(session.undo());
        assert_eq!(session.artwork, shaped);
        assert_eq!(session.view(), View::HOME);
        assert!(!session.can_undo());
    }

    #[test]
    fn click_waits_for_the_frame_of_the_present_shape() {
        let mut session = with_pictures("*22222");
        click(&mut session);
        assert!(session.is_editing());
        let old = shown(&session, session.laid, 1.0);
        let size = SIZE;
        slide(&mut session, 0, 1.5);
        end_slide(&mut session);
        assert!(!session.is_editing());
        let before = session.artwork.clone();
        assert!(session.show(old));
        assert!(session.source(size).is_some());
        click(&mut session);
        assert!(!session.is_editing());
        session.act(Action::Drag, |session| session.grab_source(size, MIDDLE));
        session.act(Action::Drag, |session| {
            session.drag_source(size, MIDDLE + STEP);
        });
        session.act(Action::Drag, Session::release_source);
        assert_eq!(session.artwork, before);
        session.act(Action::Single, |session| {
            session.enter_placement(PlacementField::Right, "20");
        });
        assert_ne!(session.artwork, before);
        draw(&mut session);
        click(&mut session);
        assert!(session.is_editing());
        assert!(session.undo());
        assert!(session.is_editing());
        assert!(session.undo());
        assert!(!session.is_editing());
        click(&mut session);
        assert!(!session.is_editing());
        draw(&mut session);
        click(&mut session);
        assert!(session.is_editing());
    }

    #[test]
    fn source_stays_but_holds_nothing_until_the_outlines_of_the_shape_are_known() {
        let mut session = with_pictures("*22222");
        draw(&mut session);
        let old = session.source(SIZE).expect("the outline is known");
        slide(&mut session, 0, 1.5);
        end_slide(&mut session);
        let symmetry = session.symmetry().expect("a symmetry is applied").clone();
        let map = PictureMap::new(&symmetry.domain);
        let options = RenderOptions::builder(Fill::One(Colour::WHITE)).size(400, 300);
        let options = options.build().expect("the options are valid");
        let renderer = Renderer::with_picture_map(&symmetry.domain, options, &map);
        let renderer = Arc::new(renderer.expect("the domain has a renderer"));
        for _ in 0..2 {
            let frame = Shown {
                renderer: Arc::clone(&renderer),
                ..shown(&session, session.laid, 1.0)
            };
            assert!(session.show(frame));
            assert_eq!(session.source(SIZE).as_ref(), Some(&old));
        }
        click(&mut session);
        assert!(session.is_editing());
        let before = session.artwork.clone();
        let change = |session: &mut Session| {
            session.scale_picture(60.0);
            session.act(Action::Drag, |session| session.grab_source(SIZE, MIDDLE));
            session.act(Action::Drag, |session| {
                session.drag_source(SIZE, MIDDLE + STEP);
            });
            session.act(Action::Drag, Session::release_source);
        };
        change(&mut session);
        assert_eq!(session.artwork, before);
        map.prepare().expect("the map is finite");
        assert_ne!(session.source(SIZE), Some(old));
        change(&mut session);
        assert_ne!(session.artwork, before);
    }

    #[test]
    fn frame_that_lost_its_pictures_hides_the_source_only_for_the_present_shape() {
        let mut session = with_pictures("*22222");
        draw(&mut session);
        let known = session.source(SIZE);
        assert!(known.is_some());
        let lost = |session: &Session| Shown {
            lost_pictures: true,
            ..shown(session, session.laid, 1.0)
        };
        slide(&mut session, 0, 1.5);
        let late = lost(&session);
        slide(&mut session, 0, 2.0);
        assert!(session.show(late));
        assert_eq!(session.source(SIZE), known);
        let present = lost(&session);
        assert!(session.show(present));
        assert_eq!(session.source(SIZE), None);
        slide(&mut session, 0, 1.2);
        assert_eq!(session.slots().pictures(), Pictures::Shown);
        assert_eq!(session.source(SIZE), None);
        draw(&mut session);
        assert!(session.source(SIZE).is_some());
    }

    #[test]
    fn escape_in_a_drag_takes_a_shape_back_and_a_click_waits_for_its_frame() {
        let mut session = with_pictures("*22222");
        let before = session.artwork.clone();
        session.act(Action::Drag, |session| {
            session.grab(Grip::Pan, MIDDLE + STEP);
        });
        slide(&mut session, 0, 1.5);
        draw(&mut session);
        assert_ne!(session.artwork, before);
        session.act(Action::Drag, |session| session.command(Command::Cancel));
        assert_eq!(session.artwork, before);
        click(&mut session);
        assert!(!session.is_editing());
        draw(&mut session);
        click(&mut session);
        assert!(session.is_editing());
    }

    #[test]
    fn corrected_view_is_taken_only_from_a_frame_of_the_present_shape() {
        let mut session = session("*22222");
        let corrected = |session: &Session| Shown {
            view: View::new(session.view().centre(), 0.0, 2.0).expect("the view is valid"),
            ..shown(session, session.laid, 1.0)
        };
        let view = session.view();
        let old = corrected(&session);
        slide(&mut session, 0, 1.5);
        assert!(session.show(old));
        assert_eq!(session.view(), view);
        let present = corrected(&session);
        assert!(session.show(present));
        assert_ne!(session.view(), view);
    }

    #[test]
    fn image_for_the_file_keeps_the_shape_from_its_start() {
        let mut session = session("o");
        session.measure_canvas(400, 300);
        slide(&mut session, 0, 2.0);
        let request = session.image_request().expect("the size is accepted");
        slide(&mut session, 0, 3.0);
        assert_eq!(request.symmetry.shape.values()[0].to_string(), "2");
        assert_eq!(values(&session)[0].to_string(), "3");
    }

    #[test]
    fn symmetry_without_parameters_has_no_shape_to_change() {
        let mut session = session("*642");
        let before = session.artwork.clone();
        assert_eq!(session.shape().map(|shape| shape.values().len()), Some(0));
        slide(&mut session, 0, 2.0);
        enter(&mut session, 0, "2");
        session.act(Action::Single, Session::reset_shape);
        assert_eq!(session.artwork, before);
        assert!(!session.can_undo());
    }
}
