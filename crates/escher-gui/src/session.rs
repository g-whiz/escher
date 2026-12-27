mod artwork;
mod choices;
mod document;
mod history;
mod pictures;
mod requests;
mod ring;
mod shape;
mod tiles;

use std::collections::BTreeMap;
use std::sync::Arc;

use escher_render::{Fill, HyperbolicModel, Paint, Renderer, View};
use glam::DVec2;

use crate::choices::ChoiceSearch;
use crate::fit::Fits;
use crate::gallery::Entry;
use crate::look::Look;
use crate::masks::MaskRequest;
use crate::outline::Target;
use crate::page::{Page, Shape, Size};
use crate::project::Missing;
use crate::ring::Refusal;
use crate::setup::Setup;
use crate::slots::Pictures;
use crate::source;
use crate::symmetry::Symmetry;
use crate::tiles::Tiles;
use crate::ui::{Command, Grip};

use artwork::Artwork;
use choices::ChoicePanel;
pub(crate) use choices::{Known, Turning};
use document::Saved;
pub(crate) use document::{Document, Standing};
pub(crate) use history::Action;
use history::History;
pub(crate) use pictures::Marked;
use pictures::{Edited, Hold};
use requests::{Requests, Subject};
use ring::RingMemory;

const CLICK_REACH: f64 = 4.0;
const WHEEL_STEP: f64 = 60.0;
const ZOOM_STEP: f64 = 1.1;
const TURN_STEP: f64 = 5.0;
const PAN_STEP: f64 = 0.1;

#[derive(Debug)]
pub(crate) struct Session {
    artwork: Artwork,
    history: History,
    requests: Requests,
    choices: ChoicePanel,
    fits: Fits,
    search: Option<ChoiceSearch>,
    model: HyperbolicModel,
    ring: RingMemory,
    view: View,
    page: Page,
    canvas: Size,
    area: Area,
    shown: Option<Shown>,
    outlined: Option<Shown>,
    gesture: Option<Gesture>,
    at_pan_limit: bool,
    frame_problem: Option<FrameProblem>,
    pictured: Option<u64>,
    next_tiles: NextTiles,
    laid: u64,
    changed: bool,
    version: u64,
    place: u64,
    problems: BTreeMap<usize, String>,
    selected: usize,
    edited: Option<Edited>,
    edits: u64,
    marked: Option<Marked>,
    source_hold: Option<source::Hold>,
    entry_refused: bool,
    formed: u64,
    shape_problem: Option<String>,
    missing: Option<Missing>,
    saved: Saved,
    document_number: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Area {
    pub(crate) size: DVec2,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct Shown {
    pub(crate) number: u64,
    pub(crate) formed: u64,
    pub(crate) place: u64,
    pub(crate) asked: View,
    pub(crate) view: View,
    pub(crate) renderer: Arc<Renderer>,
    pub(crate) size: DVec2,
    pub(crate) lost_pictures: bool,
}

impl Shown {
    fn has_outlines(&self) -> bool {
        !self.lost_pictures && self.renderer.is_picture_map_ready()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    pub(crate) number: u64,
    pub(crate) problem: FrameProblem,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FrameProblem {
    OpenRing(Refusal),
    Other(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub(crate) number: u64,
    pub(crate) formed: u64,
    pub(crate) version: u64,
    pub(crate) place: u64,
    pub(crate) symmetry: Arc<Symmetry>,
    pub(crate) tiles: Tiles,
    pub(crate) paints: Vec<Paint>,
    pub(crate) edited: Option<Target>,
    pub(crate) look: Look,
    pub(crate) model: HyperbolicModel,
    pub(crate) view: View,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl Request {
    pub(crate) fn fill(&self) -> Result<Fill, String> {
        self.tiles.fill(&self.symmetry, self.paints.clone())
    }

    pub(crate) fn uses_the_picture_map(&self) -> bool {
        let is_picture = |paint: &Paint| !matches!(paint, Paint::Solid(_));
        matches!(self.tiles, Tiles::Basic(_)) && self.paints.iter().any(is_picture)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DragPath {
    Free,
    OneAxis,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Message {
    None,
    PanLimit,
    Problem(String),
    Missing(Missing),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NextTiles {
    Same,
    Of(Entry),
}

#[derive(Clone, Copy, Debug)]
struct Gesture {
    grip: Grip,
    from: DVec2,
    at: DVec2,
    view: View,
    moving: bool,
    hold: Option<Hold>,
}

impl Session {
    pub(crate) fn new() -> Self {
        let Setup {
            look: _,
            view,
            model,
            page,
        } = Setup::default();
        Self {
            artwork: Artwork::new(),
            history: History::default(),
            requests: Requests::default(),
            choices: ChoicePanel::default(),
            fits: Fits::default(),
            search: None,
            model,
            ring: RingMemory::default(),
            view,
            page,
            canvas: Size {
                width: 1,
                height: 1,
            },
            area: Area::default(),
            shown: None,
            outlined: None,
            gesture: None,
            at_pan_limit: false,
            frame_problem: None,
            pictured: None,
            next_tiles: NextTiles::Same,
            laid: 0,
            changed: false,
            version: 0,
            place: 0,
            problems: BTreeMap::new(),
            selected: 0,
            edited: None,
            edits: 0,
            marked: None,
            source_hold: None,
            entry_refused: false,
            formed: 0,
            shape_problem: None,
            missing: None,
            saved: Saved::default(),
            document_number: 0,
        }
    }

    pub(crate) fn symmetry(&self) -> Option<&Symmetry> {
        self.artwork.symmetry.as_deref()
    }

    pub(crate) fn view(&self) -> View {
        self.view
    }

    pub(crate) fn message(&self) -> Message {
        if self.at_pan_limit {
            return Message::PanLimit;
        }
        if let Some(FrameProblem::Other(problem)) = &self.frame_problem {
            return Message::Problem(problem.clone());
        }
        if let Some(hint) = self.ring_hint() {
            return Message::Problem(hint.to_owned());
        }
        if let Some(missing) = self.missing {
            return Message::Missing(missing);
        }
        match &self.artwork.tiles {
            Tiles::Basic(chosen) => {
                let is_default = chosen.is_none() && !self.choices.has_chosen_default;
                let symmetry = self.artwork.symmetry.as_ref();
                symmetry
                    .and_then(|symmetry| {
                        let uncoloured = symmetry.uncoloured.as_ref().filter(|_| is_default);
                        uncoloured.or(symmetry.problem.as_ref()).cloned()
                    })
                    .map_or(Message::None, Message::Problem)
            }
            Tiles::Polygons { .. } => Message::None,
        }
    }

    pub(crate) fn ask_symmetry(&mut self, tiles: NextTiles) -> u64 {
        self.next_tiles = tiles;
        self.requests.ask(Subject::Symmetry)
    }

    pub(crate) fn forget_symmetry(&mut self) {
        self.requests.forget(Subject::Symmetry);
    }

    pub(crate) fn awaits_symmetry(&self) -> bool {
        let latest = self.requests.latest(|subject| subject == Subject::Symmetry);
        latest.is_some()
    }

    pub(crate) fn awaits_picture(&self) -> bool {
        let picture = |subject| matches!(subject, Subject::Picture(_));
        self.requests.latest(picture).is_some()
    }

    pub(crate) fn awaits_artwork(&self) -> bool {
        self.awaits_picture() || (self.symmetry().is_some() && self.awaits_symmetry())
    }

    pub(crate) fn waits_for(&self, number: u64) -> bool {
        self.requests.waits_for(number)
    }

    pub(crate) fn accept_answer(&mut self, number: u64) -> bool {
        self.requests.take(number)
    }

    pub(crate) fn receive_symmetry(&mut self, symmetry: Symmetry) {
        self.make_step(|session| session.apply(symmetry));
    }

    fn apply(&mut self, symmetry: Symmetry) {
        if self.artwork.signature() != Some(&symmetry.signature) {
            self.artwork.slots.start_symmetry();
        }
        let is_first = self.artwork.symmetry.is_none();
        self.artwork.symmetry = Some(Arc::new(symmetry));
        let polygons = match self.next_tiles {
            NextTiles::Same => self.same_polygons(),
            NextTiles::Of(entry) => self.polygons_of(entry),
        };
        self.artwork.tiles = Tiles::of(polygons);
        self.start_symmetry(View::HOME);
        if is_first {
            self.start_document();
        }
    }

    fn start_symmetry(&mut self, view: View) {
        self.view = view;
        self.shown = None;
        self.gesture = None;
        self.shape_problem = None;
        self.choices.start(self.artwork.signature());
        self.start_tiles();
        self.change_place();
    }

    pub(crate) fn show(&mut self, shown: Shown) -> bool {
        let current = shown.number == self.laid;
        if current {
            self.frame_problem = None;
            self.pictured = Some(self.document_number);
            self.follow_layout(&shown);
            if self.is_of_present_shape(&shown)
                && self.view == shown.asked
                && self.view != shown.view
            {
                self.view = shown.view;
                self.at_pan_limit = false;
                self.restart_gesture();
            }
            let loses_pictures = shown.lost_pictures && self.is_of_present_shape(&shown);
            let last = self.shown.replace(shown);
            let is_kept = |last: &Shown| last.number == self.laid && last.has_outlines();
            if last.as_ref().is_some_and(is_kept) {
                self.outlined = last;
            }
            self.renew_hold();
            if loses_pictures {
                self.refuse_pictures();
            }
        }
        current
    }

    pub(crate) fn report(&mut self, Failure { number, problem }: Failure) {
        if number == self.laid {
            self.frame_problem = Some(problem);
        }
    }

    pub(crate) fn has_picture(&self) -> bool {
        self.pictured == Some(self.document_number)
    }

    pub(crate) fn take_request(&mut self) -> Option<Request> {
        let Area { width, height, .. } = self.area;
        if !self.changed || width == 0 || height == 0 {
            return None;
        }
        let request = self.request()?;
        self.changed = false;
        Some(request)
    }

    fn request(&self) -> Option<Request> {
        let Area { width, height, .. } = self.area;
        Some(Request {
            number: self.laid,
            formed: self.formed,
            version: self.version,
            place: self.place,
            symmetry: self.artwork.symmetry.clone()?,
            tiles: self.artwork.tiles.clone(),
            paints: self.artwork.slots.paints(&self.fits),
            edited: self.edited.as_ref().map(Edited::target),
            look: self.artwork.look,
            model: self.model,
            view: self.view,
            width,
            height,
        })
    }

    pub(crate) fn look(&self) -> Look {
        self.artwork.look
    }

    pub(crate) fn set_look(&mut self, look: Look) {
        if self.artwork.look != look {
            self.artwork.look = look;
            self.change_image();
        }
    }

    pub(crate) fn page(&self) -> Page {
        self.page
    }

    pub(crate) fn set_page(&mut self, page: Page) {
        self.page = page;
    }

    pub(crate) fn choose_shape(&mut self, shape: Shape) {
        if shape == Shape::Typed
            && let Ok(size) = self.image_size(self.page)
        {
            self.page.typed = size;
        }
        self.page.shape = shape;
    }

    pub(crate) fn image_size(&self, page: Page) -> Result<Size, String> {
        page.size(self.canvas)
    }

    pub(crate) fn image_request(&self) -> Option<Request> {
        if self.open_ring().is_some() {
            return None;
        }
        let Size { width, height } = self.image_size(self.page).ok()?;
        Some(Request {
            width,
            height,
            ..self.request()?
        })
    }

    pub(crate) fn mask_request(&self) -> Option<MaskRequest> {
        let slots = &self.artwork.slots;
        if slots.pictures() != Pictures::Shown {
            return None;
        }
        Some(MaskRequest {
            symmetry: self.artwork.symmetry.clone()?,
            tiles: self.artwork.tiles.clone(),
            count: slots.active(),
            displaced: slots.displaced(),
        })
    }

    pub(crate) fn measure_canvas(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.canvas = Size { width, height };
        }
    }

    pub(crate) fn resize(&mut self, area: Area) {
        if self.area != area {
            self.area = area;
            self.change_place();
            self.restart_gesture();
        }
    }

    pub(crate) fn model(&self) -> HyperbolicModel {
        self.model
    }

    pub(crate) fn command(&mut self, command: Command) {
        match command {
            Command::Home => {
                self.at_pan_limit = false;
                self.replace_view(View::HOME);
            }
            Command::Cancel => {
                if self.is_dragging() {
                    self.take_drag_back();
                } else {
                    self.end_editing();
                }
            }
            Command::ZoomIn => self.zoom(self.middle(), 1.0),
            Command::ZoomOut => self.zoom(self.middle(), -1.0),
            Command::TurnLeft => self.turn(TURN_STEP.to_radians()),
            Command::TurnRight => self.turn(-TURN_STEP.to_radians()),
            Command::GoLeft => self.go(DVec2::NEG_X),
            Command::GoRight => self.go(DVec2::X),
            Command::GoUp => self.go(DVec2::NEG_Y),
            Command::GoDown => self.go(DVec2::Y),
        }
    }

    pub(crate) fn scroll(&mut self, at: DVec2, distance: f64) {
        if let Some(gesture) = &mut self.gesture {
            gesture.at = at;
        }
        self.zoom(at, distance / WHEEL_STEP);
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.gesture.is_some() || self.source_hold.is_some()
    }

    fn is_moving(&self) -> bool {
        self.source_hold.is_some() || self.gesture.is_some_and(|gesture| gesture.moving)
    }

    pub(crate) fn grab(&mut self, grip: Grip, at: DVec2) {
        if self.gesture.is_none() {
            let hold = (grip == Grip::Slide)
                .then(|| self.hold_picture(at))
                .flatten();
            self.gesture = Some(Gesture {
                grip,
                from: at,
                at,
                view: self.view,
                moving: false,
                hold,
            });
        }
    }

    pub(crate) fn drag(&mut self, at: DVec2, path: DragPath) {
        let Some(gesture) = &mut self.gesture else {
            return;
        };
        if !gesture.moving && gesture.from.distance(at) < CLICK_REACH {
            return;
        }
        gesture.moving = true;
        let last = core::mem::replace(&mut gesture.at, at);
        let Gesture {
            grip,
            from,
            view,
            hold,
            ..
        } = *gesture;
        if let Some(hold) = hold {
            self.place_picture(hold.slot(), hold.dragged(at - from, path));
            return;
        }
        if self.shows_ring() {
            self.drag_ring(last, at);
            return;
        }
        match grip {
            Grip::Slide | Grip::Pan => self.slide(view, from, at),
            Grip::Turn => {
                let middle = self.middle();
                self.turn(-(last - middle).angle_to(at - middle));
            }
        }
    }

    pub(crate) fn release(&mut self, grip: Grip) {
        if let Some(gesture) = self.gesture.take()
            && !gesture.moving
            && gesture.grip == grip
            && grip == Grip::Slide
        {
            self.choose_tile(gesture.from);
        }
    }

    fn slide(&mut self, view: View, from: DVec2, to: DVec2) {
        let Some(shown) = &self.shown else {
            return;
        };
        let (from, to) = (self.pixels(shown, from), self.pixels(shown, to));
        let renderer = &shown.renderer;
        if let Some(view) = renderer.dragged(view, from, to) {
            self.set_view(view);
        } else if renderer.shows(view, from) && renderer.shows(view, to) {
            self.at_pan_limit = true;
        }
    }

    fn go(&mut self, direction: DVec2) {
        if self.nudge(direction) {
            return;
        }
        if self.shows_ring() {
            self.step_around(direction);
        } else {
            self.pan(direction);
        }
    }

    fn pan(&mut self, direction: DVec2) {
        let middle = self.middle();
        let step = direction * PAN_STEP * self.area.size.min_element();
        self.slide(self.view, middle, middle - step);
        self.restart_gesture();
    }

    fn zoom(&mut self, at: DVec2, steps: f64) {
        let zoomed = self.shown.as_ref().and_then(|shown| {
            let at = self.pixels(shown, at);
            shown.renderer.zoomed(self.view, at, ZOOM_STEP.powf(steps))
        });
        if let Some(view) = zoomed
            && view.zoom().total_cmp(&self.view.zoom()).is_ne()
        {
            self.replace_view(view);
        }
    }

    fn turn(&mut self, angle: f64) {
        let turned = self
            .shown
            .as_ref()
            .and_then(|shown| shown.renderer.turned(self.view, angle));
        if let Some(view) = turned {
            self.replace_view(view);
        }
    }

    fn replace_view(&mut self, view: View) {
        self.set_view(view);
        self.restart_gesture();
    }

    fn set_view(&mut self, view: View) {
        if self.view != view {
            self.at_pan_limit = false;
            self.view = view;
            self.change_place();
        }
    }

    fn change_place(&mut self) {
        self.place += 1;
        self.marked = None;
        self.change_image();
    }

    fn change_image(&mut self) {
        self.version += 1;
        self.changed = true;
    }

    fn restart_gesture(&mut self) {
        if let Some(gesture) = &mut self.gesture {
            gesture.from = gesture.at;
            gesture.view = self.view;
        }
        self.restart_hold();
    }

    fn middle(&self) -> DVec2 {
        self.area.size / 2.0
    }

    fn pixels(&self, shown: &Shown, at: DVec2) -> DVec2 {
        (at - self.middle()) / self.scale(shown) + shown.size / 2.0
    }

    fn scale(&self, shown: &Shown) -> f64 {
        (self.area.size / shown.size).min_element()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_render::{
        Colour, Fill, HyperbolicModel, PicturePlacement, RenderOptions, Renderer, Shading, View,
    };
    use escher_scene::PolygonArrangement;
    use escher_signature::Geometry;
    use glam::DVec2;

    use super::{Action, Area, DragPath, Failure, FrameProblem, Message, Session, Shown};
    use crate::look::Look;
    use crate::page::{Page, Shape, Size};
    use crate::search::Finding;
    use crate::slots::Picture;
    use crate::symmetry::Symmetry;
    use crate::tiles::{Arrangement, FoundArrangement, Tiles};
    use crate::ui::{Command, Grip};

    pub(super) const SIZE: DVec2 = DVec2::new(400.0, 300.0);
    pub(super) const MIDDLE: DVec2 = DVec2::new(200.0, 150.0);

    pub(super) fn symmetry(text: &str) -> Symmetry {
        Symmetry::build(text.parse().expect("the signature is valid"))
            .expect("the signature is supported")
    }

    pub(super) fn shown(session: &Session, number: u64, scale: f64) -> Shown {
        let symmetry = session.symmetry().expect("a symmetry is applied");
        let map = &symmetry.picture_map;
        let has_map = map.prepare().is_ok();
        assert_eq!(has_map, map.has_polygon());
        let options = RenderOptions::builder(Fill::One(Colour::WHITE))
            .size(count(SIZE.x * scale), count(SIZE.y * scale))
            .model(session.model)
            .view(session.view())
            .build()
            .expect("the options are valid");
        let renderer = Renderer::with_picture_map(&symmetry.domain, options, map);
        Shown {
            number,
            formed: session.formed,
            place: session.place,
            asked: session.view(),
            view: session.view(),
            renderer: Arc::new(renderer.expect("the domain has a renderer")),
            size: SIZE * scale,
            lost_pictures: false,
        }
    }

    fn count(size: f64) -> u32 {
        (0..10_000)
            .find(|&count| f64::from(count) >= size)
            .expect("the size is small")
    }

    pub(super) fn search(session: &mut Session) {
        let search = session.take_search().expect("a search is needed");
        session.receive_finding(Finding::of(search, SearchBudget::DEFAULT));
    }

    pub(super) fn put_picture(session: &mut Session, slot: usize) {
        let opening = session.open_picture(slot).expect("the slot exists");
        let picture = Picture::grey("grey.png");
        session.receive_picture(slot, opening, Ok(picture));
    }

    pub(super) fn arrange(session: &mut Session, polygons: usize, pictures: u32) {
        let symmetry = session.symmetry().expect("a symmetry is applied");
        let tiling = symmetry.tilings.get(polygons).expect("the tiling exists");
        let found = tiling.arrangements(pictures, SearchBudget::DEFAULT);
        let found = found.expect("the search runs");
        let arrangements = found.list().iter();
        let arrangements: Vec<_> = arrangements
            .map(|found| tiling.arrangement(found.clone()).expect("it is valid"))
            .collect();
        let straight = |found: &&PolygonArrangement| !found.has_mirrored_neighbour();
        let chosen = arrangements.iter().find(straight).or(arrangements.first());
        let chosen = chosen.expect("an arrangement exists").clone();
        session.artwork.tiles = Tiles::Polygons {
            tiling: Arc::new(tiling.clone()),
            arrangement: Arrangement::Found(FoundArrangement::Arranged(Arc::new(chosen))),
        };
        session.start_tiles();
    }

    pub(super) fn failure(number: u64) -> Failure {
        Failure {
            number,
            problem: FrameProblem::Other("no frame".to_owned()),
        }
    }

    pub(super) fn session(text: &str) -> Session {
        let mut session = Session::new();
        session.resize(Area {
            size: SIZE,
            width: 400,
            height: 300,
        });
        apply(&mut session, text);
        session
    }

    pub(super) fn apply(session: &mut Session, text: &str) {
        session.receive_symmetry(symmetry(text));
        let shown = shown(session, session.laid, 1.0);
        assert!(session.show(shown));
        assert!(session.take_request().is_some());
    }

    fn centre(session: &Session) -> DVec2 {
        session.view().centre().truncate()
    }

    fn masks(session: &Session) -> Vec<Vec<u8>> {
        let request = session.mask_request().expect("the tiles take pictures");
        let set = request.tiles.masks(&request.symmetry);
        let set = set.expect("the tiles have masks");
        (0..)
            .zip(0..request.count)
            .map(|(slot, _)| {
                let mut pixels = vec![0; 3 * 24 * 24];
                let mask = set.mask(slot, 24).expect("the slot has a mask");
                mask.render_rows(0, &mut pixels)
                    .expect("the band is the mask");
                pixels
            })
            .collect()
    }

    #[test]
    fn masks_follow_the_tiles_and_neither_the_look_nor_the_view_nor_the_pictures() {
        let mut session = session("*642");
        let basic = masks(&session);
        assert_eq!(basic.len(), 2);
        session.choose_tiles(Some(1));
        let before = masks(&session);
        assert_eq!(before.len(), session.slots().active());
        assert_ne!(before, basic);
        put_picture(&mut session, 0);
        session.set_look(Look::DEFAULT.with_border(0.0));
        session.choose_model(HyperbolicModel::Klein);
        session.set_page(Page {
            shape: Shape::Typed,
            ..session.page()
        });
        session.set_view(View::new(View::HOME.centre(), 1.0, 2.0).expect("the view is valid"));
        assert_eq!(masks(&session), before);
        let displaced = |session: &Session| {
            let request = session.mask_request();
            request.expect("the tiles take pictures").displaced
        };
        assert_eq!(displaced(&session), [0; 0]);
        session.select(0);
        let moved = PicturePlacement::new(DVec2::new(0.1, 0.0), 0.0, 1.0);
        session.place_selected(moved.ok());
        assert_eq!(displaced(&session), [0]);
        assert_eq!(masks(&session), before);
        session.place_selected(Some(PicturePlacement::default()));
        assert_eq!(displaced(&session), [0; 0]);
        session.receive_symmetry(symmetry("*22"));
        assert!(session.mask_request().is_none());
    }

    #[test]
    fn drag_moves_the_plane_with_the_pointer_after_four_pixels() {
        for scale in [0.5, 1.0, 2.0] {
            let mut session = session("*442");
            let shown = shown(&session, 1, scale);
            assert!(session.show(shown));
            session.grab(Grip::Slide, MIDDLE);
            session.drag(MIDDLE + DVec2::new(3.0, 0.0), DragPath::Free);
            assert_eq!(session.view(), View::HOME);
            assert!(session.take_request().is_none());
            session.drag(MIDDLE + DVec2::new(75.0, -37.5), DragPath::Free);
            let moved = centre(&session);
            assert!(
                moved.distance(DVec2::new(-2.0, -1.0)) < 1.0e-12,
                "{scale}: {moved}"
            );
            assert!(session.take_request().is_some());
            session.drag(MIDDLE, DragPath::Free);
            assert_eq!(centre(&session), DVec2::ZERO);
            session.release(Grip::Slide);
            session.drag(MIDDLE + DVec2::new(75.0, 0.0), DragPath::Free);
            assert_eq!(centre(&session), DVec2::ZERO);
        }
    }

    #[test]
    fn drag_and_wheel_move_the_view_alike_at_full_and_at_half_size() {
        for text in ["*642", "*442", "*532"] {
            let [full, half] = [1.0, 0.5].map(|scale| {
                let mut session = session(text);
                let shown = shown(&session, 1, scale);
                assert!(session.show(shown));
                session.scroll(MIDDLE + DVec2::new(40.0, 30.0), 120.0);
                session.grab(Grip::Slide, MIDDLE + DVec2::new(-20.0, 10.0));
                session.drag(MIDDLE + DVec2::new(50.0, -30.0), DragPath::Free);
                session.view()
            });
            assert_ne!(full.centre(), View::HOME.centre(), "{text}");
            let error = full.centre().distance(half.centre()) + (full.turn() - half.turn()).abs();
            assert!(error < 1.0e-12, "{text}: {error:e}");
            assert_eq!(full.zoom(), half.zoom());
        }
    }

    #[test]
    fn wheel_steps_add_up_before_a_frame_and_restart_a_drag() {
        let mut session = session("*442");
        for _ in 0..3 {
            session.scroll(MIDDLE, 60.0);
        }
        assert!((session.view().zoom() - 1.331).abs() < 1.0e-12);
        session.command(Command::Home);
        session.act(Action::Drag, |session| session.grab(Grip::Slide, MIDDLE));
        session.drag(MIDDLE + DVec2::new(75.0, 0.0), DragPath::Free);
        let pointer = MIDDLE + DVec2::new(75.0, 0.0);
        session.scroll(pointer, 60.0);
        let before = session.view();
        session.drag(pointer, DragPath::Free);
        assert_eq!(session.view().zoom(), before.zoom());
        assert!(centre(&session).distance(before.centre().truncate()) < 1.0e-12);
        session.command(Command::Cancel);
        assert_eq!(session.view(), View::HOME);
    }

    #[test]
    fn right_drag_turns_by_the_angle_about_the_middle() {
        let mut session = session("*532");
        session.grab(Grip::Turn, MIDDLE + DVec2::new(100.0, 0.0));
        session.drag(MIDDLE + DVec2::new(70.0, -70.0), DragPath::Free);
        session.drag(MIDDLE + DVec2::new(0.0, -50.0), DragPath::Free);
        let turn = session.view().turn();
        assert!((turn - 90.0_f64.to_radians()).abs() < 1.0e-12, "{turn}");
        session.drag(MIDDLE, DragPath::Free);
        assert!((session.view().turn() - turn).abs() < 1.0e-12);
        session.command(Command::TurnRight);
        assert!((session.view().turn() - 85.0_f64.to_radians()).abs() < 1.0e-12);
    }

    #[test]
    fn pan_limit_is_reported_and_a_pointer_outside_the_disk_is_not() {
        let mut session = session("*642");
        session.grab(Grip::Slide, MIDDLE);
        session.drag(MIDDLE + DVec2::new(100.0, 0.0), DragPath::Free);
        let view = session.view();
        session.drag(MIDDLE + DVec2::new(190.0, 0.0), DragPath::Free);
        assert_eq!(session.view(), view);
        assert_eq!(session.message(), Message::None);
        session.release(Grip::Slide);
        for _ in 0..100 {
            session.command(Command::GoLeft);
        }
        assert_eq!(session.message(), Message::PanLimit);
        session.command(Command::GoRight);
        assert_eq!(session.message(), Message::None);
    }

    #[test]
    fn pan_limit_message_stays_until_the_view_changes() {
        let at_limit = || {
            let mut session = session("*642");
            for _ in 0..40 {
                session.command(Command::ZoomOut);
            }
            let least = session.view().zoom();
            for _ in 0..100 {
                session.command(Command::GoLeft);
            }
            assert_eq!(session.message(), Message::PanLimit);
            session.command(Command::ZoomOut);
            assert_eq!(session.view().zoom(), least);
            assert_eq!(session.message(), Message::PanLimit);
            session
        };
        let mut session = at_limit();
        session.command(Command::ZoomIn);
        assert_eq!(session.message(), Message::None);
        let mut session = at_limit();
        session.choose_model(HyperbolicModel::Band);
        assert_eq!(session.message(), Message::PanLimit);
        let mut moved = shown(&session, 1, 1.0);
        assert!(session.show(moved.clone()));
        assert_eq!(session.message(), Message::PanLimit);
        moved.view = View::HOME;
        assert!(session.show(moved));
        assert_eq!(session.message(), Message::None);
        let mut session = at_limit();
        session.command(Command::Home);
        assert_eq!(session.message(), Message::None);
    }

    #[test]
    fn release_of_any_button_ends_the_drag() {
        let mut session = session("*442");
        session.grab(Grip::Slide, MIDDLE);
        session.drag(MIDDLE + DVec2::new(20.0, 0.0), DragPath::Free);
        session.grab(Grip::Turn, MIDDLE + DVec2::new(20.0, 0.0));
        session.release(Grip::Turn);
        let view = session.view();
        session.drag(MIDDLE + DVec2::new(90.0, 40.0), DragPath::Free);
        assert_eq!(session.view(), view);
        session.grab(Grip::Slide, MIDDLE);
        session.drag(MIDDLE + DVec2::new(0.0, 50.0), DragPath::Free);
        assert_ne!(session.view(), view);
    }

    #[test]
    fn keys_move_and_turn_the_view_in_their_own_direction() {
        for (command, expected) in [
            (Command::GoLeft, DVec2::NEG_X),
            (Command::GoRight, DVec2::X),
            (Command::GoUp, DVec2::Y),
            (Command::GoDown, DVec2::NEG_Y),
        ] {
            let mut session = session("*442");
            session.command(command);
            let moved = centre(&session);
            assert!(moved.length() > 0.01, "{command:?}: {moved}");
            assert!(
                moved.normalize().distance(expected) < 1.0e-6,
                "{command:?}: {moved}"
            );
        }
        for (command, degrees) in [(Command::TurnLeft, 5.0_f64), (Command::TurnRight, -5.0)] {
            let mut session = session("*442");
            session.command(command);
            let turn = session.view().turn().to_degrees();
            assert!((turn - degrees).abs() < 1.0e-6, "{command:?}: {turn}");
        }
    }

    #[test]
    fn problems_stay_until_they_are_solved() {
        let mut session = session("*442");
        let mut stopped = symmetry("*442");
        stopped.uncoloured = Some("the search stopped".to_owned());
        let stopped_message = Message::Problem("the search stopped".to_owned());
        let failed_message = Message::Problem("no frame".to_owned());
        session.receive_symmetry(stopped);
        let number = session.laid;
        assert_eq!(session.message(), stopped_message);
        session.report(failure(1));
        assert_eq!(session.message(), stopped_message);
        session.report(failure(number));
        assert_eq!(session.message(), failed_message);
        session.command(Command::Home);
        assert_eq!(session.message(), failed_message);
        let good = shown(&session, number, 1.0);
        assert!(session.show(good));
        assert_eq!(session.message(), stopped_message);
        session.command(Command::ZoomIn);
        assert_eq!(session.message(), stopped_message);
        session.receive_symmetry(symmetry("*442"));
        assert_eq!(session.message(), Message::None);
    }

    #[test]
    fn frame_inside_the_pan_limit_replaces_only_the_view_that_was_asked_for() {
        let mut session = session("*442");
        session.command(Command::GoRight);
        let asked = session.view();
        let mut kept = shown(&session, 1, 1.0);
        kept.view = View::HOME;
        assert!(session.show(kept.clone()));
        assert_eq!(session.view(), View::HOME);
        session.command(Command::GoUp);
        let newer = session.view();
        kept.asked = asked;
        assert!(session.show(kept));
        assert_eq!(session.view(), newer);
    }

    #[test]
    fn change_of_symmetry_returns_home_and_keeps_the_model() {
        let mut session = session("*642");
        session.choose_model(HyperbolicModel::Band);
        session.command(Command::ZoomIn);
        session.grab(Grip::Slide, MIDDLE);
        let old = shown(&session, 1, 1.0);
        session.receive_symmetry(symmetry("*442"));
        assert_eq!(session.view(), View::HOME);
        assert!(!session.show(old));
        session.command(Command::ZoomIn);
        session.drag(MIDDLE + DVec2::new(50.0, 0.0), DragPath::Free);
        assert_eq!(session.view(), View::HOME);
        let request = session.take_request().expect("the symmetry changed");
        assert_eq!(request.symmetry.domain.geometry(), Geometry::Euclidean);
        assert_eq!(request.model, HyperbolicModel::Band);
    }

    #[test]
    fn image_request_takes_the_document_at_the_size_of_the_page() {
        let mut session = session("*642");
        session.measure_canvas(400, 300);
        session.measure_canvas(0, 300);
        session.choose_model(HyperbolicModel::Klein);
        session.command(Command::ZoomIn);
        let request = session.image_request().expect("the size is accepted");
        assert_eq!((request.width, request.height), (4096, 3072));
        assert_eq!(request.model, HyperbolicModel::Klein);
        assert_eq!(request.view, session.view());
        session.set_page(Page {
            longer: 80,
            ..session.page()
        });
        session.choose_shape(Shape::Typed);
        assert_eq!(
            session.page().typed,
            Size {
                width: 80,
                height: 60
            }
        );
        session.choose_shape(Shape::Ratio(1, 2));
        apply(&mut session, "*442");
        let request = session.image_request().expect("the size is accepted");
        assert_eq!((request.width, request.height), (40, 80));
        session.set_page(Page {
            longer: 0,
            ..session.page()
        });
        assert!(session.image_request().is_none());
    }

    #[test]
    fn look_applies_to_the_canvas_and_the_image_and_stays() {
        let mut session = session("*532");
        session.set_look(session.look());
        assert!(session.take_request().is_none());
        let look = Look {
            background: Colour::BLACK,
            shading: Shading::Flat,
            ..session.look().with_border(0.5)
        };
        assert!((look.border_width(300, 100) - 2.0).abs() < 1.0e-12);
        let place = session.place;
        session.set_look(look);
        let request = session.take_request().expect("the look changed");
        assert_eq!((request.look, request.place), (look, place));
        apply(&mut session, "*442");
        let image = session.image_request().expect("the size is accepted");
        assert_eq!(image.look, look);
    }

    #[test]
    fn take_request_waits_for_a_symmetry_and_an_area() {
        let mut session = Session::new();
        session.receive_symmetry(symmetry("*442"));
        assert!(session.take_request().is_none());
        for (width, height) in [(0, 10), (10, 0)] {
            session.resize(Area {
                size: SIZE,
                width,
                height,
            });
            assert!(session.take_request().is_none());
        }
        session.resize(Area {
            size: SIZE,
            width: 10,
            height: 10,
        });
        let request = session.take_request().expect("the area has pixels");
        assert_eq!((request.width, request.height), (10, 10));
        assert!(session.take_request().is_none());
    }
}
