use std::sync::Arc;

use escher_render::{Colour, Location, PicturePlacement, Renderer, Tile};
use glam::{DMat2, DVec2};
use slint::Image;

use super::requests::Subject;
use super::{DragPath, Session, Shown, WHEEL_STEP};
use crate::fit::within_reach;
use crate::outline::{Seen, Spot, Target, Trace};
use crate::slots::{Picture, Slots, placement_text, typed_number};
use crate::source::{Source, mean, reshaped};
use crate::ui::PlacementField;

const HALF_STEP: f64 = 0.25;
const NUDGE: f64 = 0.01;
const GROWTH_STEP: f64 = 1.05;
const PICTURE_TURN_STEP: f64 = 5.0;

#[derive(Clone, Debug)]
pub(super) struct Edited {
    number: u64,
    tile: Tile,
    slot: usize,
    spot: Option<Spot>,
}

impl Edited {
    pub(super) fn target(&self) -> Target {
        Target {
            number: self.number,
            tile: self.tile,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Marked {
    pub(crate) image: Image,
    pub(crate) corner: [usize; 2],
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Hold {
    slot: usize,
    start: PicturePlacement,
    derivative: DMat2,
    stale: bool,
}

impl Hold {
    pub(super) fn slot(self) -> usize {
        self.slot
    }

    pub(super) fn dragged(self, movement: DVec2, path: DragPath) -> Option<PicturePlacement> {
        let Self { start, .. } = self;
        let mut shift = self.derivative * movement;
        if path == DragPath::OneAxis {
            let axes = DVec2::from_angle(start.angle());
            let along = axes * shift.dot(axes);
            let across = shift - along;
            shift = if along.length() < across.length() {
                across
            } else {
                along
            };
        }
        PicturePlacement::nearest(start.offset() + shift, start.angle(), start.scale())
    }
}

impl Session {
    pub(crate) fn slots(&self) -> &Slots {
        &self.artwork.slots
    }

    pub(crate) fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn is_editing(&self) -> bool {
        self.edited.is_some()
    }

    pub(crate) fn marked(&self) -> Option<&Marked> {
        self.marked.as_ref()
    }

    pub(crate) fn select(&mut self, slot: usize) {
        if self
            .edited
            .as_ref()
            .is_some_and(|edited| edited.slot != slot)
        {
            self.end_editing();
        }
        self.selected = slot;
        self.source_hold = None;
        self.entry_refused = false;
    }

    pub(crate) fn open_picture(&mut self, slot: usize) -> Option<u64> {
        self.artwork.slots.get(slot)?;
        self.problems.remove(&slot);
        Some(self.requests.ask(Subject::Picture(slot)))
    }

    pub(crate) fn receive_picture(
        &mut self,
        slot: usize,
        opening: u64,
        picture: Result<Picture, String>,
    ) {
        if !self.requests.take(opening) {
            return;
        }
        match picture {
            Ok(picture) => self.make_step(|session| {
                let picture = session.shared(picture);
                if let Some(target) = session.artwork.slots.get_mut(slot) {
                    target.picture = Some(picture);
                    session.end_drag(slot);
                    session.change_image();
                }
            }),
            Err(problem) => {
                if self.artwork.slots.keeps(slot) {
                    self.problems.insert(slot, problem);
                }
            }
        }
    }

    pub(crate) fn problem(&self, slot: usize) -> Option<&str> {
        self.problems.get(&slot).map(String::as_str)
    }

    pub(crate) fn remove_picture(&mut self) {
        if let Some(slot) = self.artwork.slots.get_mut(self.selected) {
            slot.picture = None;
            slot.placement = PicturePlacement::default();
            self.problems.remove(&self.selected);
            self.requests.forget(Subject::Picture(self.selected));
            self.end_drag(self.selected);
            self.change_image();
        }
        if self.selected >= self.artwork.slots.active() {
            self.selected = 0;
        }
    }

    fn end_drag(&mut self, slot: usize) {
        self.gesture
            .take_if(|gesture| gesture.hold.is_some_and(|hold| hold.slot == slot));
        if self.selected == slot {
            self.source_hold = None;
        }
    }

    pub(crate) fn paint(&mut self, colour: Colour) {
        if let Some(slot) = self.artwork.slots.get_mut(self.selected)
            && slot.colour != colour
        {
            slot.colour = colour;
            self.change_image();
        }
    }

    pub(crate) fn place_selected(&mut self, placement: Option<PicturePlacement>) {
        self.place_picture(self.selected, placement);
        self.restart_hold();
    }

    pub(super) fn place_picture(&mut self, slot: usize, placement: Option<PicturePlacement>) {
        let fit = self.fit(slot);
        if let Some(placement) = placement.map(|placement| within_reach(placement, fit))
            && let Some(slot) = self.artwork.slots.get_mut(slot)
            && slot.placement != placement
        {
            slot.placement = placement;
            self.entry_refused = false;
            self.change_image();
        }
    }

    pub(super) fn choose_tile(&mut self, at: DVec2) {
        let Some(shown) = self.present_shape() else {
            return;
        };
        let at = self.pixels(shown, at);
        let renderer = &shown.renderer;
        let Some((location, tile)) = renderer
            .locate(at, 0, 0)
            .map(|location| (location, location.tile()))
        else {
            self.end_editing();
            return;
        };
        let slot = usize::try_from(location.colour()).unwrap_or(usize::MAX);
        let place = Spot {
            renderer: Arc::clone(renderer),
            at,
        };
        self.select(slot);
        if self.edited.as_ref().map(|edited| edited.tile) != tile {
            self.marked = None;
            self.edits += 1;
            self.edited = tile.map(|tile| Edited {
                number: self.edits,
                tile,
                slot,
                spot: Some(place),
            });
            self.changed = true;
        }
    }

    pub(super) fn end_editing(&mut self) {
        self.edited = None;
        self.marked = None;
        self.gesture.take_if(|gesture| gesture.hold.is_some());
    }

    pub(crate) fn receive_trace(&mut self, trace: Trace) {
        let Some(edited) = &mut self.edited else {
            return;
        };
        if trace.place != self.place || trace.edit != edited.number {
            return;
        }
        edited.spot = None;
        if let Some(Seen { spot, outline }) = trace.seen {
            edited.spot = Some(spot);
            self.marked = Some(Marked {
                image: Image::from_rgba8(outline.pixels),
                corner: outline.corner,
            });
        }
        self.renew_hold();
    }

    pub(crate) fn is_over_picture(&self, at: DVec2) -> bool {
        self.derivative_at(at).is_some()
    }

    pub(super) fn shown_tiles(&self) -> Option<&Shown> {
        self.shown
            .as_ref()
            .filter(|shown| shown.number == self.laid)
    }

    fn present_shape(&self) -> Option<&Shown> {
        self.shown_tiles()
            .filter(|shown| self.is_of_present_shape(shown))
    }

    fn outlined(&self) -> Option<&Shown> {
        self.shown_tiles()
            .filter(|shown| shown.has_outlines())
            .or(self.outlined.as_ref())
    }

    fn present_outlined(&self) -> Option<&Shown> {
        self.outlined()
            .filter(|shown| self.is_of_present_shape(shown))
    }

    fn shows_the_place(&self) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.place == self.place)
    }

    pub(super) fn hold_picture(&self, at: DVec2) -> Option<Hold> {
        let slot = self.edited.as_ref()?.slot;
        let start = self.artwork.slots.get(slot)?.placement;
        Some(Hold {
            slot,
            start,
            derivative: self.derivative_at(at)?,
            stale: !self.shows_the_place(),
        })
    }

    pub(super) fn restart_hold(&mut self) {
        let Some(gesture) = &mut self.gesture else {
            return;
        };
        if let Some(hold) = &mut gesture.hold
            && let Some(slot) = self.artwork.slots.get(hold.slot)
        {
            gesture.from = gesture.at;
            hold.start = slot.placement;
            hold.stale = true;
        }
    }

    pub(super) fn renew_hold(&mut self) {
        let Some(gesture) = &self.gesture else {
            return;
        };
        if !self.shows_the_place() || !gesture.hold.is_some_and(|hold| hold.stale) {
            return;
        }
        let derivative = self.derivative_at(gesture.at).or_else(|| {
            self.marked.as_ref()?;
            let pixels = f64::from(self.area.height) / self.area.size.y;
            Some(self.derivative()? * pixels)
        });
        if let Some(derivative) = derivative
            && let Some(gesture) = &mut self.gesture
            && let Some(hold) = &mut gesture.hold
            && let Some(slot) = self.artwork.slots.get(hold.slot)
        {
            gesture.from = gesture.at;
            hold.start = slot.placement;
            hold.derivative = derivative;
            hold.stale = false;
        }
    }

    fn picture_size(&self) -> Option<[u32; 2]> {
        let image = &self
            .artwork
            .slots
            .shown_picture(self.edited.as_ref()?.slot)?
            .image;
        Some([image.width(), image.height()])
    }

    fn derivative_at(&self, at: DVec2) -> Option<DMat2> {
        let size = self.picture_size()?;
        let shown = self.shown.as_ref()?;
        let edited = self.edited.as_ref()?;
        let scale = self.scale(shown) * self.fit(edited.slot);
        derivative(&shown.renderer, self.pixels(shown, at), edited.tile, size)
            .map(|derivative| derivative * (1.0 / scale))
    }

    fn derivative(&self) -> Option<DMat2> {
        let edited = self.edited.as_ref()?;
        let spot = edited.spot.as_ref()?;
        let seen = derivative(&spot.renderer, spot.at, edited.tile, self.picture_size()?)?;
        Some(seen * (1.0 / self.fit(edited.slot)))
    }

    fn fit(&self, slot: usize) -> f64 {
        let picture = self.artwork.slots.shown_picture(slot);
        picture.map_or(1.0, |Picture { image, .. }| {
            self.fits.scale(slot, [image.width(), image.height()])
        })
    }

    pub(super) fn nudge(&mut self, direction: DVec2) -> bool {
        if self.picture_size().is_none() {
            return false;
        }
        let along = self
            .derivative()
            .and_then(|derivative| (derivative * direction).try_normalize())
            .unwrap_or(direction);
        self.adjust(|placement| {
            PicturePlacement::nearest(
                placement.offset() + NUDGE * along,
                placement.angle(),
                placement.scale(),
            )
        });
        true
    }

    pub(crate) fn scale_picture(&mut self, distance: f64) {
        let growth = GROWTH_STEP.powf(distance / WHEEL_STEP);
        self.reshape(|angle, scale| (angle, scale * growth));
    }

    pub(crate) fn turn_picture(&mut self, distance: f64) {
        let mirrored = self
            .derivative()
            .is_some_and(|derivative| derivative.determinant() < 0.0);
        let turn = (PICTURE_TURN_STEP * distance / WHEEL_STEP).to_radians();
        let turn = if mirrored { -turn } else { turn };
        self.reshape(|angle, scale| (angle + turn, scale));
    }

    fn reshape(&mut self, change: impl FnOnce(f64, f64) -> (f64, f64)) {
        let polygon = self
            .edited
            .as_ref()
            .zip(self.present_outlined())
            .and_then(|(edited, shown)| self.polygon(shown, edited.slot));
        let Some(middle) = polygon.map(|polygon| mean(&polygon)) else {
            return;
        };
        self.adjust(|start| {
            let (angle, scale) = change(start.angle(), start.scale());
            reshaped(start, middle, angle, scale)
        });
    }

    fn polygon(&self, shown: &Shown, slot: usize) -> Option<Vec<DVec2>> {
        let picture = &self.artwork.slots.shown_picture(slot)?.image;
        let colour = u32::try_from(slot).ok()?;
        let outline = shown
            .renderer
            .picture_outline(colour, picture.width(), picture.height())?;
        let fit = self.fit(slot);
        Some(outline.into_iter().map(|corner| corner / fit).collect())
    }

    fn adjust(&mut self, change: impl FnOnce(PicturePlacement) -> Option<PicturePlacement>) {
        if self.picture_size().is_none() {
            return;
        }
        let Some(slot) = self.edited.as_ref().map(|edited| edited.slot) else {
            return;
        };
        let placement = self
            .artwork
            .slots
            .get(slot)
            .and_then(|slot| change(slot.placement));
        self.place_picture(slot, placement);
        self.restart_hold();
    }

    pub(crate) fn entry_refused(&self) -> bool {
        self.entry_refused
    }

    pub(crate) fn enter_placement(&mut self, field: PlacementField, text: &str) {
        let Some(placement) = self
            .artwork
            .slots
            .get(self.selected)
            .map(|slot| slot.placement)
        else {
            return;
        };
        self.entry_refused = false;
        let text = text.trim();
        if text == placement_text(placement, field) {
            return;
        }
        let entered = typed_number(text).and_then(|value| {
            let (mut offset, mut angle, mut scale) =
                (placement.offset(), placement.angle(), placement.scale());
            match field {
                PlacementField::Right => offset.x = value / 100.0,
                PlacementField::Down => offset.y = value / 100.0,
                PlacementField::Angle => angle = value.to_radians(),
                PlacementField::Scale => scale = value / 100.0,
            }
            PicturePlacement::nearest(offset, angle, scale)
        });
        self.place_selected(entered);
        self.entry_refused = entered.is_none();
    }

    pub(crate) fn source(&self, size: DVec2) -> Option<Source> {
        let picture = &self.artwork.slots.shown_picture(self.selected)?.image;
        let [width, height] = [picture.width(), picture.height()];
        let outline = self.polygon(self.outlined()?, self.selected)?;
        Some(Source::new(size, [width, height], outline))
    }

    pub(crate) fn grab_source(&mut self, size: DVec2, at: DVec2) {
        self.source_hold = self
            .present_outlined()
            .and_then(|_| self.source(size))
            .zip(self.artwork.slots.get(self.selected))
            .map(|(source, slot)| source.grab(slot.placement, at));
    }

    pub(crate) fn drag_source(&mut self, size: DVec2, at: DVec2) {
        if let Some(hold) = self.source_hold
            && let Some(source) = self.source(size)
        {
            self.place_selected(source.dragged(hold, at));
        }
    }

    pub(crate) fn release_source(&mut self) {
        self.source_hold = None;
    }
}

fn derivative(
    renderer: &Renderer,
    at: DVec2,
    tile: Tile,
    [width, height]: [u32; 2],
) -> Option<DMat2> {
    if !renderer.is_picture_map_ready() {
        return None;
    }
    let value = |at: DVec2| {
        renderer
            .locate(at, width, height)
            .filter(|location| location.tile() == Some(tile))
            .and_then(Location::picture)
    };
    let middle = value(at)?;
    let along = |axis: DVec2| {
        let step = HALF_STEP * axis;
        match (value(at - step), value(at + step)) {
            (Some(before), Some(after)) => Some((after - before) / (2.0 * HALF_STEP)),
            (Some(before), None) => Some((middle - before) / HALF_STEP),
            (None, Some(after)) => Some((after - middle) / HALF_STEP),
            (None, None) => None,
        }
    };
    let derivative = DMat2::from_cols(along(DVec2::X)?, along(DVec2::Y)?);
    derivative.is_finite().then_some(derivative)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_render::{
        Colour, Fill, HyperbolicModel, Location, Paint, PictureMap, PicturePlacement,
        RenderOptions, Renderer,
    };
    use glam::{DMat2, DVec2};

    use super::{derivative, mean};
    use crate::outline::{Outline, Seen, Spot, Trace};
    use crate::panel::refusal;
    use crate::session::tests::{MIDDLE, SIZE, apply, search, session, shown};
    use crate::session::{Action, Area, DragPath, Session, Shown};
    use crate::slots::{Picture, Pictures, placement_text};
    use crate::ui::{Command, Grip, PlacementField};

    const PICTURE: [u32; 2] = [30, 20];
    const STEP: DVec2 = DVec2::new(7.0, -4.0);

    fn picture() -> Picture {
        Picture::grey("grey.png")
    }

    fn put_picture(session: &mut Session, slot: usize) {
        let opening = session.open_picture(slot).expect("the slot exists");
        session.receive_picture(slot, opening, Ok(picture()));
    }

    fn with_pictures(text: &str) -> Session {
        let mut session = session(text);
        for slot in 0..session.slots().active() {
            put_picture(&mut session, slot);
        }
        session
    }

    fn click(session: &mut Session, at: DVec2) {
        session.grab(Grip::Slide, at);
        session.release(Grip::Slide);
    }

    fn placement(session: &Session, slot: usize) -> PicturePlacement {
        session
            .slots()
            .get(slot)
            .expect("the slot exists")
            .placement
    }

    #[test]
    fn window_thread_waits_for_no_picture_map() {
        let mut session = session("*732");
        let symmetry = session.symmetry().expect("a symmetry is applied").clone();
        session.receive_symmetry(symmetry.clone());
        put_picture(&mut session, 0);
        let options = RenderOptions::builder(Fill::One(Colour::WHITE)).size(400, 300);
        let options = options.build().expect("the options are valid");
        let map = PictureMap::new(&symmetry.domain);
        let renderer = Renderer::with_picture_map(&symmetry.domain, options, &map);
        let frame = Shown {
            renderer: Arc::new(renderer.expect("the domain has a renderer")),
            ..shown(&session, session.laid, 1.0)
        };
        let renderer = Arc::clone(&frame.renderer);
        assert!(session.show(frame));
        click(&mut session, MIDDLE + STEP);
        assert!(session.is_editing());
        session.scale_picture(60.0);
        session.turn_picture(60.0);
        assert!(session.nudge(DVec2::X));
        assert!(!session.is_over_picture(MIDDLE + STEP));
        assert!(session.source(SIZE).is_none());
        assert!(!renderer.is_picture_map_ready());
        map.prepare().expect("the map is finite");
        assert!(renderer.is_picture_map_ready());
        assert!(session.is_over_picture(MIDDLE + STEP));
        assert!(session.source(SIZE).is_some());
    }

    #[test]
    fn frame_that_lost_its_pictures_refuses_them_until_the_shape_changes() {
        let mut session = with_pictures("*22222");
        let request = session.take_request().expect("a symmetry is shown");
        assert!(request.uses_the_picture_map());
        let frame = Shown {
            lost_pictures: true,
            ..shown(&session, session.laid, 1.0)
        };
        assert!(session.show(frame));
        assert_eq!(session.slots().pictures(), Pictures::Refused);
        assert!(session.slots().has_pictures());
        assert_eq!(
            refusal(&session),
            Some(
                "Escher cannot place pictures on this shape. Change the shape or the symmetry to see them again."
            )
        );
        let request = session.take_request().expect("the paints changed");
        assert!(!request.uses_the_picture_map());
        session.act(Action::Slide, |session| session.set_shape_value(0, 1.5));
        assert_eq!(session.slots().pictures(), Pictures::Shown);
        assert_eq!(refusal(&session), None);
    }

    fn on_picture(session: &Session, at: DVec2) -> Option<DVec2> {
        let [width, height] = PICTURE;
        let renderer = &session.shown.as_ref()?.renderer;
        renderer.locate(at, width, height)?.picture()
    }

    fn shown_at(placement: PicturePlacement, at: DVec2) -> DVec2 {
        placement.inverse().transform_point2(at)
    }

    fn slope(session: &Session, at: DVec2) -> Option<DMat2> {
        let renderer = &session.shown.as_ref()?.renderer;
        let tile = renderer.locate(at, 1, 1)?.tile()?;
        derivative(renderer, at, tile, PICTURE)
    }

    fn inside(session: &Session, from: DVec2, to: DVec2) -> bool {
        let renderer = &session.shown.as_ref().expect("a frame is shown").renderer;
        let tile = |at| renderer.locate(at, 1, 1).and_then(Location::tile);
        tile(from).is_some() && tile(from) == tile(to)
    }

    fn places() -> impl Iterator<Item = DVec2> {
        (0..20).flat_map(|row| {
            (0..26).map(move |column| {
                DVec2::new(15.0 * f64::from(column) + 7.3, 15.0 * f64::from(row) + 6.1)
            })
        })
    }

    #[test]
    fn dragged_picture_follows_the_pointer_on_straight_and_mirrored_tiles() {
        for (text, slack) in [
            ("*442", 1.0e-6),
            ("*632", 1.0e-6),
            ("22x", 1.0e-6),
            ("*732", 0.3),
            ("732", 0.3),
            ("*532", 0.3),
        ] {
            let mut session = with_pictures(text);
            let mut signs = [0, 0];
            for at in places().filter(|&at| at.distance(MIDDLE) < 100.0) {
                if !inside(&session, at, at + STEP) {
                    continue;
                }
                let (Some(before), Some(after), Some(slope)) = (
                    on_picture(&session, at),
                    on_picture(&session, at + STEP),
                    slope(&session, at),
                ) else {
                    panic!("{text}: no picture at {at}");
                };
                click(&mut session, at);
                session.place_selected(Some(PicturePlacement::default()));
                session.grab(Grip::Slide, at);
                session.drag(at + STEP, DragPath::Free);
                session.release(Grip::Slide);
                let offset = placement(&session, session.selected()).offset();
                let missed = offset.distance(after - before) / (after - before).length();
                assert!(missed < slack, "{text} at {at}: {missed}");
                signs[usize::from(slope.determinant() < 0.0)] += 1;
            }
            let mirrored = !matches!(text, "732");
            assert!(
                signs[0] > 0 && (signs[1] > 0) == mirrored,
                "{text}: {signs:?}"
            );
        }
    }

    #[test]
    fn wheel_and_arrow_keys_act_as_the_artist_sees_them_on_a_mirrored_tile() {
        let mut session = with_pictures("*442");
        let mut signs = [0, 0];
        for at in places()
            .filter(|&at| inside(&session, at, at + STEP))
            .collect::<Vec<_>>()
        {
            let slope = slope(&session, at).expect("the tile shows a picture");
            click(&mut session, at);
            let slot = session.selected();
            session.place_selected(Some(PicturePlacement::default()));
            session.turn_picture(60.0);
            let shown = session.shown_tiles().expect("the tiles are shown");
            let polygon = session.polygon(shown, slot);
            let middle = mean(&polygon.expect("the tile has a polygon"));
            assert!(shown_at(placement(&session, slot), middle).distance(middle) < 1.0e-6);
            session.scale_picture(-300.0);
            assert!(placement(&session, slot).scale() < 0.8);
            assert!(shown_at(placement(&session, slot), middle).distance(middle) < 1.0e-6);
            let turned = DMat2::from_angle(-placement(&session, slot).angle()) * slope;
            let seen = turned.inverse() * slope * DVec2::X;
            assert!(seen.x > 0.9 && seen.y > 0.05, "{at}: {seen}");
            for (command, direction) in [
                (Command::GoLeft, DVec2::NEG_X),
                (Command::GoRight, DVec2::X),
                (Command::GoUp, DVec2::NEG_Y),
                (Command::GoDown, DVec2::Y),
            ] {
                session.place_selected(Some(PicturePlacement::default()));
                session.command(command);
                let seen = slope.inverse() * placement(&session, slot).offset();
                assert!(
                    seen.normalize().distance(direction) < 1.0e-3,
                    "{at}: {seen}"
                );
            }
            signs[usize::from(slope.determinant() < 0.0)] += 1;
        }
        assert!(signs[0] > 0 && signs[1] > 0, "{signs:?}");
    }

    #[test]
    fn straight_drag_keeps_to_one_axis_of_the_turned_picture() {
        let mut session = with_pictures("*442");
        let at = places()
            .find(|&at| inside(&session, at, at + STEP))
            .expect("a tile is large");
        click(&mut session, at);
        let turned = PicturePlacement::nearest(DVec2::ZERO, 0.5, 1.0);
        session.place_selected(turned);
        session.grab(Grip::Slide, at);
        session.drag(at + STEP, DragPath::OneAxis);
        let offset = placement(&session, session.selected()).offset().normalize();
        let axis = DVec2::from_angle(0.5);
        let (along, across) = (offset.dot(axis).abs(), offset.perp_dot(axis).abs());
        assert!(
            along.min(across) < 1.0e-6 && along.max(across) > 0.999,
            "{offset}"
        );
    }

    #[test]
    fn change_of_the_view_during_a_drag_goes_on_from_the_pointer() {
        let mut session = with_pictures("*442");
        let at = places()
            .filter(|&at| at.distance(MIDDLE) < 60.0)
            .find(|&at| inside(&session, at, at + STEP))
            .expect("a tile is large");
        click(&mut session, at);
        let slot = session.selected();
        session.act(Action::Drag, |session| session.grab(Grip::Slide, at));
        session.drag(at + STEP, DragPath::Free);
        let dragged = placement(&session, slot);
        session.scroll(at + STEP, 120.0);
        assert_eq!(placement(&session, slot), dragged);
        let frame = shown(&session, 1, 1.0);
        assert!(session.show(frame));
        session.drag(at + STEP, DragPath::Free);
        assert_eq!(placement(&session, slot), dragged);
        let slope = slope(&session, at + STEP).expect("the tile shows a picture");
        session.drag(at + STEP + DVec2::X, DragPath::Free);
        let moved = placement(&session, slot).offset() - dragged.offset();
        assert!(moved.distance(slope * DVec2::X) < 1.0e-6, "{moved}");
        session.command(Command::Cancel);
        assert_eq!(placement(&session, slot), PicturePlacement::default());
    }

    #[test]
    fn hold_taken_on_an_older_frame_takes_the_derivative_of_the_next() {
        let mut session = with_pictures("*442");
        let at = places()
            .filter(|&at| at.distance(MIDDLE) < 60.0)
            .find(|&at| inside(&session, at, at + STEP))
            .expect("a tile is large");
        click(&mut session, at);
        let slot = session.selected();
        session.scroll(at, 300.0);
        session.grab(Grip::Slide, at);
        let frame = shown(&session, 1, 1.0);
        assert!(session.show(frame));
        let slope = slope(&session, at).expect("the tile shows a picture");
        session.drag(at + STEP, DragPath::Free);
        let moved = placement(&session, slot).offset();
        assert!(moved.distance(slope * STEP) < 1.0e-6, "{moved}");
    }

    #[test]
    fn outline_counts_only_for_the_present_place_and_tile() {
        let mut session = with_pictures("*442");
        let mut tiles = places().filter(|&at| inside(&session, at, at + STEP));
        let at = tiles.next().expect("a tile is large");
        let other = tiles
            .find(|&other| !inside(&session, at, other))
            .expect("there is another tile");
        let trace = |session: &Session, at: DVec2, seen: bool| {
            let shown = session.shown.as_ref().expect("a frame is shown");
            Trace {
                place: session.place,
                edit: session.edited.as_ref().expect("a tile is edited").number,
                seen: seen.then(|| Seen {
                    spot: Spot {
                        renderer: Arc::clone(&shown.renderer),
                        at,
                    },
                    outline: Outline::around(&[1], 1).expect("the tile has a pixel"),
                }),
            }
        };
        click(&mut session, at);
        let of_first = trace(&session, at, true);
        click(&mut session, other);
        session.receive_trace(of_first);
        assert!(session.marked().is_none());
        let of_other = trace(&session, other, true);
        session.receive_trace(of_other.clone());
        assert!(session.marked().is_some());
        session.scroll(other, 60.0);
        assert!(session.marked().is_none());
        session.receive_trace(of_other);
        assert!(session.marked().is_none());
        let frame = shown(&session, 1, 1.0);
        assert!(session.show(frame));
        let unseen = trace(&session, other, false);
        session.receive_trace(unseen);
        assert!(session.marked().is_none());
        assert!(session.derivative().is_none());
    }

    fn drawn(session: &Session) -> Shown {
        let request = session.request().expect("a symmetry is shown");
        let frame = shown(session, session.laid, f64::from(request.width) / SIZE.x);
        let fill = request.fill().expect("the fill is valid");
        let options = RenderOptions::builder(fill)
            .size(request.width, request.height)
            .view(session.view())
            .build();
        let options = options.expect("the options are valid");
        let renderer = Renderer::new(&request.symmetry.domain, options);
        Shown {
            renderer: Arc::new(renderer.expect("the domain has a renderer")),
            ..frame
        }
    }

    fn on_a_small_polygon() -> (Session, DVec2) {
        let mut session = session("*632");
        session.choose_tiles(Some(2));
        search(&mut session);
        for slot in 0..session.slots().active() {
            put_picture(&mut session, slot);
        }
        let frame = drawn(&session);
        assert!(session.show(frame));
        let renderer = Arc::clone(&session.shown.as_ref().expect("a frame is shown").renderer);
        let is_small = |at| renderer.locate(at, 1, 1).is_some_and(|at| at.colour() > 0);
        let at = places().find(|&at| is_small(at) && inside(&session, at, at + STEP));
        (session, at.expect("a triangle is large"))
    }

    #[test]
    fn drag_that_left_a_small_polygon_goes_on_at_the_speed_of_its_fit() {
        let (session, at) = on_a_small_polygon();
        drag_out_of_the_tile(session, at, 0.6);
    }

    #[test]
    fn wheel_turns_and_scales_a_small_polygon_about_its_middle() {
        let (mut session, at) = on_a_small_polygon();
        click(&mut session, at);
        let slot = session.selected();
        let picture = u32::try_from(slot).expect("there are few slots");
        let shown = session.shown.as_ref().expect("a frame is shown");
        let [width, height] = PICTURE;
        let outline = shown.renderer.picture_outline(picture, width, height);
        let middle = mean(&outline.expect("the polygon has an outline"));
        assert!(middle.length() > 0.01, "{middle}");
        let paint = |session: &Session| {
            let request = session.request().expect("a symmetry is shown");
            match request.paints[slot] {
                Paint::Placed { placement, .. } => placement,
                _ => panic!("the slot shows a picture"),
            }
        };
        let under = shown_at(paint(&session), middle);
        for change in [
            |session: &mut Session| session.turn_picture(60.0),
            |session: &mut Session| session.scale_picture(-300.0),
        ] {
            let before = paint(&session);
            change(&mut session);
            assert_ne!(paint(&session), before);
            assert!(shown_at(paint(&session), middle).distance(under) < 1.0e-9);
        }
    }

    #[test]
    fn drag_that_left_its_tile_goes_on_with_the_derivative_at_the_outline() {
        let session = with_pictures("*442");
        let at = places()
            .filter(|&at| at.distance(MIDDLE) < 60.0)
            .find(|&at| inside(&session, at, at + STEP))
            .expect("a tile is large");
        drag_out_of_the_tile(session, at, 1.0);
    }

    fn drag_out_of_the_tile(mut session: Session, at: DVec2, most: f64) {
        let slope = slope(&session, at).expect("the tile shows a picture");
        click(&mut session, at);
        let slot = session.selected();
        let fit = session.fit(slot);
        assert!(fit <= most, "{fit}");
        let far = places()
            .find(|&far| !inside(&session, at, far))
            .expect("there is another tile");
        session.grab(Grip::Slide, at);
        session.drag(far, DragPath::Free);
        let before = placement(&session, slot);
        session.resize(Area {
            size: SIZE,
            width: 800,
            height: 600,
        });
        let frame = drawn(&session);
        let renderer = Arc::clone(&frame.renderer);
        assert!(session.show(frame));
        session.drag(far + STEP, DragPath::Free);
        let trace = Trace {
            place: session.place,
            edit: session.edited.as_ref().expect("a tile is edited").number,
            seen: Some(Seen {
                spot: Spot {
                    renderer,
                    at: 2.0 * at,
                },
                outline: Outline::around(&[1], 1).expect("the tile has a pixel"),
            }),
        };
        session.receive_trace(trace);
        let start = placement(&session, slot);
        session.drag(far + STEP + DVec2::X, DragPath::Free);
        let moved = placement(&session, slot).offset() - start.offset();
        assert_ne!(start, before);
        assert!((fit * moved).distance(slope * DVec2::X) < 1.0e-6, "{moved}");
    }

    #[test]
    fn drag_beside_the_outlined_tile_moves_the_view() {
        let mut session = with_pictures("*442");
        let at = places()
            .find(|&at| inside(&session, at, at + STEP))
            .expect("a tile is large");
        click(&mut session, at);
        let slot = session.selected();
        let view = session.view();
        let beside = places().find(|&beside| !inside(&session, at, beside));
        let beside = beside.expect("there is another tile");
        assert!(session.is_over_picture(at) && !session.is_over_picture(beside));
        session.grab(Grip::Slide, beside);
        session.drag(beside + STEP, DragPath::Free);
        session.release(Grip::Slide);
        assert_ne!(session.view(), view);
        assert_eq!(placement(&session, slot), PicturePlacement::default());
        session.grab(Grip::Pan, at);
        session.drag(at + STEP, DragPath::Free);
        session.release(Grip::Pan);
        assert_eq!(placement(&session, slot), PicturePlacement::default());
    }

    #[test]
    fn pictures_and_placements_return_after_a_symmetry_without_a_place_for_them() {
        let mut session = with_pictures("*442");
        let placed = PicturePlacement::nearest(DVec2::new(0.2, 0.1), 0.4, 1.5);
        for slot in [0, 1] {
            session.select(slot);
            session.place_selected(placed);
        }
        for (text, places) in [
            ("732", [true, false]),
            ("*222", [false, false]),
            ("*642", [true, true]),
        ] {
            session.choose_model(HyperbolicModel::Disk);
            apply(&mut session, text);
            assert!(session.slots().has_place(session.selected()) || places == [false; 2]);
            for (slot, place) in [0, 1].into_iter().zip(places) {
                assert_eq!(session.slots().has_place(slot), place, "{text}");
                assert_eq!(
                    session.slots().shown_picture(slot).is_some(),
                    place,
                    "{text}"
                );
                assert_eq!(Some(placement(&session, slot)), placed, "{text}");
            }
            assert_eq!(session.slots().listed().count(), 2, "{text}");
        }
    }

    #[test]
    fn late_picture_goes_to_the_slot_that_it_was_opened_for() {
        let mut session = session("*442");
        let opening = session.open_picture(1).expect("the slot exists");
        apply(&mut session, "732");
        assert_eq!(session.slots().listed().count(), 1);
        session.receive_picture(1, opening, Ok(picture()));
        assert_eq!(session.slots().listed().count(), 2);
        assert!(session.slots().shown_picture(1).is_none());
        assert_eq!(session.selected(), 0);
        apply(&mut session, "*442");
        assert!(session.slots().shown_picture(1).is_some());
        assert!(session.slots().shown_picture(0).is_none());
    }

    #[test]
    fn replaced_picture_keeps_its_placement_and_a_removed_one_loses_it() {
        let mut session = with_pictures("*442");
        let placed = PicturePlacement::nearest(DVec2::new(0.2, 0.1), 0.4, 1.5);
        session.place_selected(placed);
        put_picture(&mut session, 0);
        assert_eq!(Some(placement(&session, 0)), placed);
        session.paint(Colour::WHITE);
        session.remove_picture();
        assert!(session.slots().shown_picture(0).is_none());
        assert_eq!(placement(&session, 0), PicturePlacement::default());
        assert_eq!(
            session.slots().get(0).map(|slot| slot.colour),
            Some(Colour::WHITE)
        );
    }

    #[test]
    fn late_picture_undoes_neither_a_removal_nor_a_newer_opening() {
        let mut session = with_pictures("*442");
        let named = |name: &str| {
            let name = name.to_owned();
            Ok(Picture { name, ..picture() })
        };
        let first = session.open_picture(0).expect("the slot exists");
        session.remove_picture();
        session.receive_picture(0, first, named("late.png"));
        assert!(session.slots().shown_picture(0).is_none());
        let second = session.open_picture(0).expect("the slot exists");
        let third = session.open_picture(0).expect("the slot exists");
        session.receive_picture(0, third, named("newer.png"));
        session.receive_picture(0, second, named("older.png"));
        session.receive_picture(0, second, Err("refused".to_owned()));
        let slot = session.slots().get(0).expect("the slot exists");
        assert_eq!(session.problem(0), None);
        assert_eq!(
            slot.picture.as_ref().map(|picture| picture.name.as_str()),
            Some("newer.png")
        );
    }

    #[test]
    fn problem_of_a_picture_stays_with_its_slot_until_the_next_opening_or_removal() {
        let mut session = with_pictures("*442");
        let problem = |session: &Session, slot| session.problem(slot).map(str::to_owned);
        let fail = |session: &mut Session| {
            let opening = session.open_picture(0).expect("the slot exists");
            session.receive_picture(0, opening, Err("refused".to_owned()));
        };
        fail(&mut session);
        put_picture(&mut session, 1);
        assert_eq!(problem(&session, 0).as_deref(), Some("refused"));
        assert_eq!(problem(&session, 1), None);
        assert!(session.slots().shown_picture(0).is_some());
        session.open_picture(0);
        assert_eq!(problem(&session, 0), None);
        fail(&mut session);
        session.remove_picture();
        assert_eq!(problem(&session, 0), None);
    }

    #[test]
    fn problem_leaves_with_a_slot_that_holds_no_picture() {
        for has_picture in [false, true] {
            let mut session = session("*442");
            if has_picture {
                put_picture(&mut session, 1);
            }
            let opening = session.open_picture(1).expect("the slot exists");
            session.receive_picture(1, opening, Err("refused".to_owned()));
            for text in ["732", "*442"] {
                apply(&mut session, text);
                assert_eq!(session.problem(1).is_some(), has_picture, "{text}");
            }
        }
    }

    #[test]
    fn refusal_for_a_slot_that_is_gone_makes_no_problem_for_a_new_one() {
        let mut session = session("*442");
        let opening = session.open_picture(1).expect("the slot exists");
        apply(&mut session, "732");
        session.receive_picture(1, opening, Err("refused".to_owned()));
        assert_eq!(session.problem(1), None);
        apply(&mut session, "*442");
        assert_eq!(session.problem(1), None);
    }

    #[test]
    fn picture_that_arrives_ends_only_a_drag_of_its_own_slot() {
        let mut session = with_pictures("*442");
        let at = places()
            .find(|&at| inside(&session, at, at + STEP))
            .expect("a tile is large");
        click(&mut session, at);
        let slot = session.selected();
        for (arriving, goes_on) in [(1 - slot, true), (slot, false)] {
            session.place_selected(Some(PicturePlacement::default()));
            session.grab(Grip::Slide, at);
            session.grab_source(SIZE, MIDDLE);
            put_picture(&mut session, arriving);
            assert_eq!(session.source_hold.is_some(), goes_on);
            session.drag(at + STEP, DragPath::Free);
            let moved = placement(&session, slot) != PicturePlacement::default();
            assert_eq!(moved, goes_on);
            session.release(Grip::Slide);
            session.release_source();
        }
    }

    #[test]
    fn slot_without_a_predecessor_starts_with_its_default_colour() {
        let mut session = session("*442");
        put_picture(&mut session, 0);
        let first = session.slots().get(1).map(|slot| slot.colour);
        for slot in [0, 1] {
            session.select(slot);
            session.paint(Colour::WHITE);
        }
        apply(&mut session, "*632");
        let colour = |session: &Session, slot| session.slots().get(slot).map(|slot| slot.colour);
        assert_eq!(colour(&session, 1), Some(Colour::WHITE));
        apply(&mut session, "732");
        apply(&mut session, "*442");
        assert_eq!(colour(&session, 0), Some(Colour::WHITE));
        assert_eq!(colour(&session, 1), first);
        put_picture(&mut session, 1);
        session.select(1);
        session.paint(Colour::WHITE);
        apply(&mut session, "732");
        apply(&mut session, "*442");
        assert_eq!(colour(&session, 1), Some(Colour::WHITE));
    }

    #[test]
    fn removal_of_a_picture_without_a_place_selects_the_first_slot() {
        let mut session = with_pictures("*442");
        apply(&mut session, "732");
        session.select(1);
        session.remove_picture();
        assert_eq!(session.selected(), 0);
        assert_eq!(session.slots().listed().count(), 1);
        assert!(session.slots().shown_picture(0).is_some());
    }

    #[test]
    fn click_outside_the_tiling_and_escape_end_the_editing() {
        let mut session = with_pictures("*732");
        for end in [
            |session: &mut Session| click(session, SIZE - DVec2::ONE),
            |session: &mut Session| session.command(Command::Cancel),
            |session: &mut Session| session.select(1 - session.selected()),
        ] {
            click(&mut session, MIDDLE + STEP);
            assert!(session.is_editing());
            end(&mut session);
            assert!(!session.is_editing());
        }
    }

    #[test]
    fn typed_placement_is_taken_to_the_nearest_accepted_one() {
        let mut session = with_pictures("*442");
        for (field, text) in [
            (PlacementField::Right, " 25,5 "),
            (PlacementField::Down, "-99999"),
            (PlacementField::Angle, "90"),
            (PlacementField::Scale, "0"),
        ] {
            session.enter_placement(field, text);
            assert!(!session.entry_refused(), "{text}");
        }
        let nearest = PicturePlacement::nearest(DVec2::new(0.255, -10.0), 90_f64.to_radians(), 0.0);
        assert_eq!(Some(placement(&session, 0)), nearest);
        for (field, text) in [
            (PlacementField::Right, "NaN"),
            (PlacementField::Angle, "inf"),
            (PlacementField::Scale, "wide"),
            (PlacementField::Down, "50%"),
        ] {
            session.enter_placement(field, text);
            assert!(session.entry_refused(), "{text}");
            assert_eq!(Some(placement(&session, 0)), nearest);
            session.enter_placement(field, &placement_text(placement(&session, 0), field));
            assert!(!session.entry_refused(), "{text}");
        }
        for (field, text) in [
            (PlacementField::Right, "1e999"),
            (PlacementField::Down, "-inf"),
            (PlacementField::Scale, "inf"),
        ] {
            session.enter_placement(field, text);
            assert!(!session.entry_refused(), "{text}");
        }
        let nearest = PicturePlacement::nearest(
            DVec2::new(f64::INFINITY, f64::NEG_INFINITY),
            90_f64.to_radians(),
            f64::INFINITY,
        );
        assert_eq!(Some(placement(&session, 0)), nearest);
        session.enter_placement(PlacementField::Scale, "wide");
        session.place_selected(Some(PicturePlacement::default()));
        assert!(!session.entry_refused());
    }

    #[test]
    fn entry_of_the_shown_text_keeps_the_exact_placement() {
        let mut session = with_pictures("*442");
        let exact = PicturePlacement::nearest(DVec2::new(0.333_37, -0.126_66), 7.123_45, 1.234_56);
        session.place_selected(exact);
        for field in [
            PlacementField::Right,
            PlacementField::Down,
            PlacementField::Angle,
            PlacementField::Scale,
        ] {
            let text = placement_text(placement(&session, 0), field);
            session.enter_placement(field, &format!(" {text} "));
            assert_eq!(Some(placement(&session, 0)), exact, "{text}");
        }
    }
}
