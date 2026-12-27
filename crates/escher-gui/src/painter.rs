use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use escher_render::{Fill, HyperbolicModel, Paint, RenderOptions, Renderer, View};
use glam::DVec2;
use rayon::iter::{IndexedParallelIterator as _, IntoParallelIterator as _, ParallelIterator as _};
use rayon::slice::ParallelSliceMut as _;
use rayon::{ThreadPool, ThreadPoolBuilder};
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::choices::{PreviewOrder, Previews};
use crate::error::{Error, Result};
use crate::gallery::{Entry, entries};
use crate::mailbox::{Delivery, Mailbox};
use crate::news::NewsSender;
use crate::outline::{Outline, Seen, Spot, Target, Trace, middle_pixel};
use crate::preview::{self, Event, Outcome, Pass, Stage};
use crate::ring::{Layouts, Refusal};
use crate::session::{Failure, FrameProblem, Request, Shown};
use crate::symmetry::{Symmetry, explained};
use crate::threads::spawn;
use crate::thumbnail;
use crate::tiles::Tiles;

const THINNEST_FAST_BORDER: f64 = 1.1;
const FULL_SAMPLES: u32 = 4;

#[derive(Debug, Default)]
pub(crate) struct Work {
    pub(crate) signature: Option<(u64, escher_signature::Signature)>,
    pub(crate) request: Option<Request>,
    pub(crate) thumbnail_side: Option<u32>,
    pub(crate) previews: Option<PreviewOrder>,
}

impl Work {
    fn replaces_the_canvas(&self) -> bool {
        self.request.is_some() || self.signature.is_some()
    }
}

#[derive(Debug)]
struct Gallery {
    side: u32,
    left: VecDeque<Entry>,
}

#[derive(Debug)]
pub(crate) struct Frame {
    pub(crate) pixels: SharedPixelBuffer<Rgb8Pixel>,
    pub(crate) shown: Shown,
}

#[derive(Debug)]
pub(crate) struct Painter {
    work: Arc<Mailbox<Work>>,
}

impl Painter {
    pub(crate) fn start(sender: NewsSender) -> Result<Self> {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let pool = ThreadPoolBuilder::new()
            .num_threads(threads.saturating_sub(1).max(1))
            .thread_name(|index| format!("paint-{index}"))
            .build()
            .map_err(Error::threads)?;
        let work = Arc::new(Mailbox::default());
        let mut worker = RenderWorker {
            work: Arc::clone(&work),
            sender,
            pool,
            drawn: None,
            traced: None,
            laid_out: None,
            gallery: None,
            previews: None,
        };
        spawn("render", move || preview::run(&mut worker))?;
        Ok(Self { work })
    }

    pub(crate) fn give(&self, change: impl FnOnce(&mut Work)) {
        self.work.put(change);
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        self.work.close();
    }
}

struct RenderWorker {
    work: Arc<Mailbox<Work>>,
    sender: NewsSender,
    pool: ThreadPool,
    drawn: Option<Drawn>,
    traced: Option<(u64, u64)>,
    laid_out: Option<(u64, u64)>,
    gallery: Option<Gallery>,
    previews: Option<Previews>,
}

#[derive(Clone, Copy, Debug)]
struct Drawn {
    version: u64,
    place: u64,
    pass: Pass,
}

impl RenderWorker {
    fn has_time_for_a_thumbnail(&self) -> bool {
        let thumbnails = self.gallery.as_ref().map_or(0, |all| all.left.len());
        let previews = self.previews.as_ref().map_or(0, |all| all.left.len());
        self.drawn.is_some() && thumbnails + previews > 0
    }

    fn draw_preview(&mut self) -> bool {
        let Some(previews) = &mut self.previews else {
            return false;
        };
        let Some(place) = previews.left.pop_front() else {
            return false;
        };
        match previews.draw(&self.pool, place, || self.work.has_news()) {
            Some(preview) => self.sender.tell(|news| news.previews.push(preview)),
            None => previews.left.push_front(place),
        }
        true
    }

    fn canvas_is_outdated(&self) -> bool {
        self.work.has_news_that(Work::replaces_the_canvas)
    }

    fn draw_thumbnail(&mut self) {
        if self.draw_preview() {
            return;
        }
        let Some(Gallery { side, left }) = &mut self.gallery else {
            return;
        };
        let Some(entry) = left.pop_front() else {
            return;
        };
        match thumbnail::draw(&self.pool, entry, *side, || self.work.has_news()) {
            Ok(Some(thumbnail)) => self.sender.tell(|news| news.thumbnails.push(thumbnail)),
            Ok(None) => left.push_front(entry),
            Err(_) => {}
        }
    }

    fn trace(&mut self, request: &Request) -> bool {
        let Some(Target { number, tile }) = request.edited else {
            return true;
        };
        if self.traced == Some((request.place, number)) {
            return true;
        }
        let Ok(fill) = request.fill() else {
            return true;
        };
        let Ok((renderer, _)) = renderer(
            request,
            &fill,
            Pass::Fast.into(),
            request.width,
            request.height,
        ) else {
            return true;
        };
        let [width, height] =
            [request.width, request.height].map(|side| usize::try_from(side).unwrap_or(usize::MAX));
        let mut coverage = vec![0; width * height];
        let finished = self.pool.install(|| {
            (0..request.height)
                .into_par_iter()
                .zip(coverage.par_chunks_mut(width))
                .all(|(row, band)| {
                    !self.canvas_is_outdated() && renderer.tile_rows(tile, row, band).is_ok()
                })
        });
        if !finished {
            return false;
        }
        let at = middle_pixel(&coverage, width);
        let seen = at
            .zip(Outline::around(&coverage, width))
            .map(|(at, outline)| {
                let [x, y] =
                    at.map(|side| f64::from(u32::try_from(side).unwrap_or(u32::MAX)) + 0.5);
                Seen {
                    spot: Spot {
                        renderer: Arc::new(renderer),
                        at: DVec2::new(x, y),
                    },
                    outline,
                }
            });
        let place = request.place;
        let trace = Trace {
            place,
            edit: number,
            seen,
        };
        self.sender.tell(|news| news.trace = Some(trace));
        self.traced = Some((place, number));
        true
    }

    fn tell_layouts(&mut self, request: &Request) {
        let place = (request.number, request.formed);
        if self.laid_out != Some(place) {
            self.laid_out = Some(place);
            if let Some(layouts) = Layouts::of(request) {
                self.sender.tell(|news| news.layouts = Some(layouts));
            }
        }
    }

    fn frame(
        &self,
        request: &Request,
        pass: Pass,
    ) -> core::result::Result<Option<Frame>, FrameProblem> {
        let (width, height) = match pass {
            Pass::Fast | Pass::Full => (request.width, request.height),
            Pass::FastHalfSize => (request.width.div_ceil(2), request.height.div_ceil(2)),
        };
        let failed =
            |reason| FrameProblem::Other(format!("Escher cannot draw the tiling: {reason}."));
        let fill = request.fill().map_err(failed)?;
        let (renderer, view) = renderer(request, &fill, pass.into(), width, height).map_err(
            |error| match Refusal::of(&error) {
                Some(refusal) => FrameProblem::OpenRing(refusal),
                None => failed(explained(&error)),
            },
        )?;
        let mut pixels = SharedPixelBuffer::new(width, height);
        let bytes = pixels.make_mut_bytes();
        let stops = || pass == Pass::Full && self.canvas_is_outdated();
        match draw_rows(&self.pool, rows_of(&renderer), height, bytes, stops, || {}) {
            Ok(()) => Ok(Some(Frame {
                pixels,
                shown: Shown {
                    number: request.number,
                    formed: request.formed,
                    place: request.place,
                    asked: request.view,
                    view,
                    renderer: Arc::new(renderer),
                    size: DVec2::new(f64::from(width), f64::from(height)),
                    lost_pictures: false,
                },
            })),
            Err(None) => Ok(None),
            Err(Some(error)) => Err(failed(explained(&error))),
        }
    }

    fn show(&mut self, request: &Request, pass: Pass) -> Outcome {
        let ready = self.drawn.is_some_and(|drawn| {
            drawn.version == request.version && (drawn.pass == Pass::Full || drawn.pass == pass)
        });
        if ready {
            return Outcome::Unneeded;
        }
        let lost_pictures =
            request.uses_the_picture_map() && request.symmetry.picture_map.prepare().is_err();
        let plain = lost_pictures.then(|| without_pictures(request));
        let start = Instant::now();
        let drawn = self.frame(plain.as_ref().unwrap_or(request), pass);
        let Some(mut frame) = drawn.transpose() else {
            return Outcome::Interrupted;
        };
        if let Ok(frame) = &mut frame {
            frame.shown.lost_pictures = lost_pictures;
        }
        let number = request.number;
        let frame = frame.map_err(|problem| Failure { number, problem });
        self.sender.tell(|news| news.frame = Some(frame));
        self.drawn = Some(Drawn {
            version: request.version,
            place: request.place,
            pass,
        });
        Outcome::Finished(start.elapsed())
    }
}

impl Stage for RenderWorker {
    type Request = Request;

    fn next(&mut self, limit: Option<Duration>) -> Event<Request> {
        let end = limit.map(|limit| Instant::now() + limit);
        loop {
            let rests = end.is_none() && self.has_time_for_a_thumbnail();
            let limit = if rests {
                Some(Duration::ZERO)
            } else {
                end.map(|end| end.saturating_duration_since(Instant::now()))
            };
            let work = match self.work.wait(limit) {
                Delivery::Content(work) => work,
                Delivery::Quiet if rests => {
                    self.draw_thumbnail();
                    continue;
                }
                Delivery::Quiet => return Event::Quiet,
                Delivery::Closed => return Event::Closed,
            };
            if let Some(side) = work.thumbnail_side {
                self.gallery = Some(Gallery {
                    side,
                    left: entries().collect(),
                });
            }
            match work.previews {
                Some(PreviewOrder::Draw(previews)) => self.previews = Some(previews),
                Some(PreviewOrder::Stop) => self.previews = None,
                None => {}
            }
            if let Some((number, signature)) = work.signature {
                let built = Symmetry::build(signature);
                self.sender.tell(|news| news.built = Some((number, built)));
            }
            if let Some(request) = work.request {
                return Event::Request(request);
            }
        }
    }

    fn draw(&mut self, request: &Request, pass: Pass) -> Outcome {
        if pass == Pass::Full {
            if !self.trace(request) {
                return Outcome::Interrupted;
            }
            let outcome = self.show(request, pass);
            let is_basic = matches!(request.tiles, Tiles::Basic(_));
            if is_basic && outcome != Outcome::Interrupted && !self.canvas_is_outdated() {
                drop(request.symmetry.picture_map.prepare());
            }
            return outcome;
        }
        self.tell_layouts(request);
        let settled = self.drawn.is_some_and(|drawn| drawn.place == request.place);
        let outcome = self.show(request, pass);
        if settled {
            self.trace(request);
        }
        outcome
    }
}

fn without_pictures(request: &Request) -> Request {
    let plain = |paint: &Paint| match paint {
        Paint::Placed {
            backing: Some(colour),
            ..
        }
        | Paint::Solid(colour) => Paint::Solid(*colour),
        _ => Paint::Solid(request.look.background),
    };
    Request {
        paints: request.paints.iter().map(plain).collect(),
        ..request.clone()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Quality {
    samples: u32,
    thinnest_border: f64,
}

impl Quality {
    pub(crate) fn exact(samples: u32) -> Self {
        Self {
            samples,
            thinnest_border: 0.0,
        }
    }
}

impl From<Pass> for Quality {
    fn from(pass: Pass) -> Self {
        match pass {
            Pass::Fast | Pass::FastHalfSize => Self {
                samples: 1,
                thinnest_border: THINNEST_FAST_BORDER,
            },
            Pass::Full => Self::exact(FULL_SAMPLES),
        }
    }
}

pub(crate) fn rows_of(
    renderer: &Renderer,
) -> impl Fn(u32, &mut [u8]) -> escher_render::Result<()> + Sync {
    |row, band| renderer.render_rows(row, band).map(drop)
}

pub(crate) fn draw_rows(
    pool: &ThreadPool,
    draw: impl Fn(u32, &mut [u8]) -> escher_render::Result<()> + Sync,
    height: u32,
    pixels: &mut [u8],
    stops: impl Fn() -> bool + Sync,
    row_drawn: impl Fn() + Sync,
) -> core::result::Result<(), Option<escher_render::Error>> {
    let row_bytes = pixels.len() / usize::try_from(height).unwrap_or(usize::MAX);
    pool.install(|| {
        (0..height)
            .into_par_iter()
            .zip(pixels.par_chunks_mut(row_bytes))
            .try_for_each(|(row, band)| {
                if stops() {
                    return Err(None);
                }
                draw(row, band).map_err(Some)?;
                row_drawn();
                Ok(())
            })
    })
}

pub(crate) fn renderer(
    request: &Request,
    fill: &Fill,
    quality: Quality,
    width: u32,
    height: u32,
) -> escher_render::Result<(Renderer, View)> {
    let look = request.look;
    let border = match look.border_width(width, height) {
        border if border > 0.0 => border.max(quality.thinnest_border),
        none => none,
    };
    let build = |view, model| {
        let options = RenderOptions::builder(fill.clone())
            .size(width, height)
            .samples(quality.samples)
            .border_width(border)
            .border_colour(look.border_colour)
            .background(look.background)
            .shading(look.shading)
            .model(model)
            .view(view)
            .build()?;
        let symmetry = &request.symmetry;
        Renderer::with_picture_map(&symmetry.domain, options, &symmetry.picture_map)
    };
    let (renderer, model) = match (build(request.view, request.model), request.model) {
        (
            Err(_),
            HyperbolicModel::Ring {
                side: Some(_),
                repeats,
            },
        ) => {
            let model = HyperbolicModel::Ring {
                side: None,
                repeats,
            };
            (build(request.view, model)?, model)
        }
        (renderer, model) => (renderer?, model),
    };
    match renderer.within_pan_limit(request.view) {
        Some(view) if view != request.view => Ok((build(view, model)?, view)),
        _ => Ok((renderer, request.view)),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, VecDeque};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use escher_group::SearchBudget;
    use escher_render::{
        Colour, HyperbolicModel, Image, Location, Paint, PicturePlacement, RenderOptions, Renderer,
        Shading, View,
    };
    use escher_scene::{ChosenColouring, ColouringChoice, default_colours};
    use glam::{DVec2, DVec3};
    use rayon::ThreadPoolBuilder;

    use super::{Drawn, RenderWorker, Work};
    use crate::choices::{Choice, ChoiceSearch, Choices, Place, PreviewOrder, Previewed, Previews};
    use crate::gallery::{Entry, entries};
    use crate::look::Look;
    use crate::mailbox::Mailbox;
    use crate::news::NewsSender;
    use crate::outline::Target;
    use crate::preview::{Event, Outcome, Pass, Stage as _};
    use crate::session::{FrameProblem, Request};
    use crate::symmetry::Symmetry;
    use crate::thumbnail::{self, Thumbnail};
    use crate::tiles::Tiles;

    fn worker() -> RenderWorker {
        RenderWorker {
            work: Arc::new(Mailbox::default()),
            sender: NewsSender::new(|| {}),
            pool: ThreadPoolBuilder::new()
                .num_threads(2)
                .build()
                .expect("the threads start"),
            drawn: None,
            traced: None,
            laid_out: None,
            gallery: None,
            previews: None,
        }
    }

    fn request(text: &str, width: u32, height: u32) -> Request {
        let signature = text.parse().expect("the signature is valid");
        let symmetry = Symmetry::build(signature).expect("the signature is supported");
        let paints = symmetry
            .colouring
            .colours
            .iter()
            .copied()
            .map(Paint::Solid)
            .collect();
        Request {
            number: 1,
            formed: 1,
            version: 1,
            place: 1,
            symmetry: Arc::new(symmetry),
            tiles: Tiles::Basic(None),
            paints,
            edited: None,
            look: Look::DEFAULT,
            model: HyperbolicModel::Disk,
            view: View::HOME,
            width,
            height,
        }
    }

    fn names(drawn: &[Thumbnail]) -> Vec<&'static str> {
        drawn.iter().map(|drawn| drawn.entry.name()).collect()
    }

    fn names_of_the_first(count: usize) -> Vec<&'static str> {
        entries().take(count).map(Entry::name).collect()
    }

    fn drawn(request: &Request, pass: Pass) -> Vec<[u8; 3]> {
        let mut worker = worker();
        assert!(matches!(worker.draw(request, pass), Outcome::Finished(_)));
        let frame = worker.sender.take().frame.expect("a frame is sent");
        let pixels = frame.expect("the frame is drawn").pixels;
        pixels
            .as_slice()
            .iter()
            .map(|pixel| [pixel.r, pixel.g, pixel.b])
            .collect()
    }

    #[test]
    fn frame_carries_the_numbers_of_its_request() {
        let mut worker = worker();
        let request = Request {
            number: 3,
            formed: 5,
            ..request("o", 40, 30)
        };
        worker.draw(&request, Pass::Fast);
        let frame = worker.sender.take().frame.expect("a frame is sent");
        let shown = frame.expect("the frame is drawn").shown;
        assert_eq!((shown.number, shown.formed), (3, 5));
    }

    #[test]
    fn draw_reports_a_picture_that_is_too_large() {
        let mut worker = worker();
        worker.draw(&request("*442", 16385, 1), Pass::Fast);
        let failure = worker.sender.take().frame.and_then(Result::err);
        let start = "Escher cannot draw the tiling: ";
        assert!(
            failure
                .as_ref()
                .is_some_and(|failure| failure.number == 1
                    && matches!(&failure.problem, FrameProblem::Other(problem) if problem.starts_with(start))),
            "{failure:?}"
        );
    }

    fn placed(request: &Request, backing: Option<Colour>) -> Vec<Paint> {
        let image = Image::from_rgba8(1, 1, &[250, 10, 10, 255]).expect("the picture has a pixel");
        let paint = Paint::Placed {
            image,
            placement: PicturePlacement::default(),
            backing,
        };
        vec![paint; request.paints.len()]
    }

    #[test]
    fn full_pass_prepares_the_pictures_of_basic_tiles_unless_work_waits() {
        let is_prepared = |request: &Request, waits: bool| {
            let mut worker = worker();
            let options = RenderOptions::builder(request.fill().expect("the fill is valid"))
                .build()
                .expect("the options are valid");
            let Symmetry {
                domain,
                picture_map,
                ..
            } = &*request.symmetry;
            let renderer = Renderer::with_picture_map(domain, options, picture_map)
                .expect("the domain has a renderer");
            assert!(!renderer.is_picture_map_ready());
            worker.draw(request, Pass::Fast);
            assert!(!renderer.is_picture_map_ready());
            if waits {
                worker.work.put(|work| work.request = Some(request.clone()));
            }
            worker.draw(request, Pass::Full);
            renderer.is_picture_map_ready()
        };
        assert!(is_prepared(&request("*22222", 40, 30), false));
        assert!(!is_prepared(&request("*22222", 40, 30), true));
    }

    #[test]
    fn pictures_whose_map_fails_give_way_to_the_colours_behind_them() {
        let plain = request("*222", 40, 30);
        let colour = Colour::from_srgb8(20, 90, 200);
        let mut lost = plain.clone();
        lost.paints = placed(&plain, Some(colour));
        let mut expected = plain.clone();
        expected.paints = vec![Paint::Solid(colour); plain.paints.len()];
        for pass in [Pass::Fast, Pass::Full] {
            assert_eq!(drawn(&lost, pass), drawn(&expected, pass));
            let mut worker = worker();
            for (request, is_lost) in [(&lost, true), (&plain, false)] {
                worker.drawn = None;
                worker.draw(request, pass);
                let frame = worker.sender.take().frame.expect("a frame is sent");
                let shown = frame.expect("the frame is drawn").shown;
                assert_eq!(shown.lost_pictures, is_lost);
            }
        }
    }

    #[test]
    fn waiting_work_stops_the_full_pass_and_no_fast_one() {
        let mut worker = worker();
        let request = request("*442", 40, 30);
        worker.work.put(|work| work.request = Some(request.clone()));
        assert_eq!(worker.draw(&request, Pass::Full), Outcome::Interrupted);
        worker.work.take();
        let signature = request.symmetry.signature.clone();
        worker
            .work
            .put(|work| work.signature = Some((2, signature)));
        assert_eq!(worker.draw(&request, Pass::Full), Outcome::Interrupted);
        assert!(worker.sender.take().frame.is_none());
        for pass in [Pass::Fast, Pass::FastHalfSize] {
            assert!(matches!(worker.draw(&request, pass), Outcome::Finished(_)));
            assert!(worker.sender.take().frame.is_some());
        }
    }

    #[test]
    fn waiting_work_stops_the_outline_and_not_the_fast_pass_before_it() {
        let mut worker = worker();
        let mut request = request("*442", 40, 30);
        assert!(matches!(
            worker.draw(&request, Pass::Fast),
            Outcome::Finished(_)
        ));
        let frame = worker.sender.take().frame.expect("a frame is sent");
        let renderer = frame.expect("the frame is drawn").shown.renderer;
        let tile = renderer
            .locate(DVec2::new(22.0, 16.0), 1, 1)
            .and_then(Location::tile)
            .expect("the tiling fills the plane");
        request.edited = Some(Target { number: 1, tile });
        worker.work.put(|work| work.request = Some(request.clone()));
        for (version, pass) in [(2, Pass::Fast), (3, Pass::FastHalfSize)] {
            request.version = version;
            assert!(matches!(worker.draw(&request, pass), Outcome::Finished(_)));
            let news = worker.sender.take();
            assert!(news.frame.is_some() && news.trace.is_none());
        }
        worker.work.take();
        assert_eq!(worker.draw(&request, Pass::FastHalfSize), Outcome::Unneeded);
        let news = worker.sender.take();
        assert!(news.frame.is_none());
        let trace = news.trace.expect("the outline is sent");
        assert_eq!((trace.place, trace.edit), (1, 1));
        assert!(trace.seen.is_some());
        request.version = 4;
        assert!(matches!(
            worker.draw(&request, Pass::Full),
            Outcome::Finished(_)
        ));
        assert!(worker.sender.take().trace.is_none());
    }

    #[test]
    fn thumbnails_wait_for_the_canvas_and_give_way_to_work() {
        let work = Arc::new(Mailbox::<Work>::default());
        let mut worker = worker();
        let closing = Arc::clone(&work);
        worker.sender = NewsSender::new(move || closing.close());
        worker.work = Arc::clone(&work);
        let request = request("*442", 40, 30);
        work.put(|work| {
            work.thumbnail_side = Some(20);
            work.request = Some(request.clone());
        });
        assert!(matches!(worker.next(None), Event::Request(_)));
        assert!(!worker.has_time_for_a_thumbnail());
        worker.drawn = Some(Drawn {
            version: 1,
            place: 1,
            pass: Pass::Fast,
        });
        assert!(worker.has_time_for_a_thumbnail());
        work.put(|work| work.request = Some(request));
        assert!(matches!(worker.next(None), Event::Request(_)));
        let pause = Duration::from_millis(1);
        assert!(matches!(worker.next(Some(pause)), Event::Quiet));
        assert!(worker.sender.take().thumbnails.is_empty());
        assert!(matches!(worker.next(None), Event::Closed));
        let drawn = worker.sender.take().thumbnails;
        assert_eq!(names(&drawn), names_of_the_first(1));
    }

    #[test]
    fn stopped_thumbnail_is_drawn_again_and_a_new_size_starts_from_the_first() {
        let mut worker = worker();
        let work = Arc::clone(&worker.work);
        let pause = Some(Duration::from_millis(1));
        let resize = |worker: &mut RenderWorker, side| {
            work.put(|work| work.thumbnail_side = Some(side));
            assert!(matches!(worker.next(pause), Event::Quiet));
        };
        resize(&mut worker, 20);
        worker.draw_thumbnail();
        work.put(|work| work.request = Some(request("*442", 40, 30)));
        worker.draw_thumbnail();
        assert_eq!(
            names(&worker.sender.take().thumbnails),
            names_of_the_first(1)
        );
        assert!(matches!(worker.next(pause), Event::Request(_)));
        worker.draw_thumbnail();
        let drawn = worker.sender.take().thumbnails;
        assert_eq!(names(&drawn), &names_of_the_first(2)[1..]);
        assert_eq!(drawn[0].pixels.width(), 20);
        resize(&mut worker, 30);
        worker.draw_thumbnail();
        let drawn = worker.sender.take().thumbnails;
        assert_eq!(names(&drawn), names_of_the_first(1));
        assert_eq!(drawn[0].pixels.width(), 30);
    }

    fn previews(set: u64, left: impl IntoIterator<Item = usize>) -> Previews {
        let symmetry = request("*442", 1, 1).symmetry;
        let list = choices(&symmetry, None, 4);
        Previews {
            set,
            of: Previewed {
                symmetry,
                model: HyperbolicModel::Disk,
                list,
            },
            left: left.into_iter().map(place).collect(),
        }
    }

    fn place(index: usize) -> Place {
        Place { index, side: 24 }
    }

    fn ask(worker: &RenderWorker, previews: Previews) {
        worker
            .work
            .put(|work| work.previews = Some(PreviewOrder::Draw(previews)));
    }

    #[test]
    fn previews_come_before_the_thumbnails_and_only_the_latest_ones_that_are_asked_for() {
        let mut worker = worker();
        let work = Arc::clone(&worker.work);
        let pause = Some(Duration::from_millis(1));
        work.put(|work| {
            work.thumbnail_side = Some(20);
            work.previews = Some(PreviewOrder::Draw(previews(1, [0, 5])));
        });
        assert!(matches!(worker.next(pause), Event::Quiet));
        assert!(!worker.has_time_for_a_thumbnail());
        worker.drawn = Some(Drawn {
            version: 1,
            place: 1,
            pass: Pass::Full,
        });
        assert!(worker.has_time_for_a_thumbnail());
        worker.draw_thumbnail();
        ask(&worker, previews(2, [7]));
        worker.draw_thumbnail();
        assert!(matches!(worker.next(pause), Event::Quiet));
        worker.draw_thumbnail();
        let news = worker.sender.take();
        let drawn: Vec<_> = news
            .previews
            .iter()
            .map(|drawn| (drawn.set, drawn.place.index))
            .collect();
        assert_eq!(drawn, [(1, 0), (2, 7)]);
        assert!(news.thumbnails.is_empty());
        worker.draw_thumbnail();
        let news = worker.sender.take();
        assert!(news.previews.is_empty());
        assert_eq!(names(&news.thumbnails), names_of_the_first(1));
    }

    #[test]
    fn waiting_previews_stop_neither_the_full_pass_nor_the_outline() {
        let mut worker = worker();
        let mut request = request("*442", 40, 30);
        assert!(matches!(
            worker.draw(&request, Pass::Fast),
            Outcome::Finished(_)
        ));
        let frame = worker.sender.take().frame.expect("a frame is sent");
        let renderer = frame.expect("the frame is drawn").shown.renderer;
        let tile = renderer
            .locate(DVec2::new(22.0, 16.0), 1, 1)
            .and_then(Location::tile)
            .expect("the tiling fills the plane");
        request.edited = Some(Target { number: 1, tile });
        ask(&worker, previews(1, [0]));
        assert!(matches!(
            worker.draw(&request, Pass::Full),
            Outcome::Finished(_)
        ));
        let news = worker.sender.take();
        assert!(news.frame.is_some() && news.trace.is_some());
    }

    #[test]
    fn previews_that_keep_arriving_do_not_delay_the_full_pass() {
        let mut worker = worker();
        let order = previews(1, []);
        let work = Arc::clone(&worker.work);
        let is_done = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&is_done);
        let scrolling = std::thread::spawn(move || {
            for set in 0..2000 {
                if done.load(Ordering::Relaxed) {
                    return true;
                }
                let of = order.of.clone();
                let left = VecDeque::new();
                work.put(|work| {
                    work.previews = Some(PreviewOrder::Draw(Previews { set, of, left }));
                });
                std::thread::sleep(Duration::from_millis(1));
            }
            false
        });
        let pause = Some(Duration::from_millis(100));
        assert!(matches!(worker.next(pause), Event::Quiet));
        is_done.store(true, Ordering::Relaxed);
        assert!(scrolling.join().expect("the thread ends"));
    }

    #[test]
    fn stopped_preview_is_drawn_again_and_a_stopped_list_is_not() {
        let mut worker = worker();
        let work = Arc::clone(&worker.work);
        let pause = Some(Duration::from_millis(1));
        ask(&worker, previews(1, [5, 7]));
        assert!(matches!(worker.next(pause), Event::Quiet));
        work.put(|work| work.request = Some(request("*442", 40, 30)));
        worker.draw_thumbnail();
        assert!(worker.sender.take().previews.is_empty());
        assert!(matches!(worker.next(pause), Event::Request(_)));
        worker.draw_thumbnail();
        let drawn = worker.sender.take().previews;
        let drawn: Vec<_> = drawn
            .iter()
            .map(|preview| (preview.set, preview.place.index))
            .collect();
        assert_eq!(drawn, [(1, 5)]);
        work.put(|work| work.previews = Some(PreviewOrder::Stop));
        assert!(matches!(worker.next(pause), Event::Quiet));
        worker.draw_thumbnail();
        assert!(worker.sender.take().previews.is_empty());
    }

    #[test]
    fn preview_without_a_colouring_does_not_hold_up_the_next() {
        let mut worker = worker();
        worker.previews = Some(previews(1, [99, 0]));
        worker.draw_thumbnail();
        worker.draw_thumbnail();
        let drawn = worker.sender.take().previews;
        let drawn: Vec<_> = drawn
            .iter()
            .map(|preview| (preview.place.index, preview.picture.is_ok()))
            .collect();
        assert_eq!(drawn, [(99, false), (0, true)]);
    }

    #[test]
    fn preview_shows_its_colouring_in_the_default_colours_and_the_present_model() {
        let worker = worker();
        let mut previews = previews(1, []);
        let draw = |previews: &Previews, index| {
            let preview = previews.draw(&worker.pool, place(index), || false);
            let preview = preview.expect("nothing stops the drawing");
            let pixels = preview.picture.expect("the preview is drawn");
            assert_eq!((pixels.width(), pixels.height()), (24, 24));
            pixels.as_bytes().to_vec()
        };
        let domain = &previews.of.symmetry.domain;
        let paints = default_colours(4).expect("there are enough colours");
        let choice = ColouringChoice::Id("4f".parse().expect("the id is valid"));
        let fill = ChosenColouring::from(choice)
            .fill(
                domain,
                paints.into_iter().map(Paint::Solid).collect(),
                SearchBudget::DEFAULT,
            )
            .expect("the colouring exists");
        let options = RenderOptions::builder(fill)
            .size(24, 24)
            .samples(4)
            .border_width(0.0)
            .build()
            .expect("the options are valid");
        let renderer = Renderer::new(domain, options).expect("the domain has a renderer");
        assert_eq!(draw(&previews, 5), renderer.render().0);
        assert!(previews.draw(&worker.pool, place(5), || true).is_none());

        previews.of.symmetry = request("*642", 1, 1).symmetry;
        previews.of.list = choices(&previews.of.symmetry, None, 4);
        let disk = draw(&previews, 0);
        previews.of.model = HyperbolicModel::Band;
        assert_ne!(draw(&previews, 0), disk);
    }

    #[test]
    fn large_preview_shows_the_small_one_and_stops_for_the_canvas() {
        let mut worker = worker();
        let work = Arc::clone(&worker.work);
        let large = Place { index: 5, side: 96 };
        let mut order = previews(1, [5]);
        order.left.push_front(large);
        worker.previews = Some(order);
        work.put(|work| work.request = Some(request("*442", 40, 30)));
        worker.draw_thumbnail();
        assert!(worker.sender.take().previews.is_empty());
        assert!(matches!(
            worker.next(Some(Duration::from_millis(1))),
            Event::Request(_)
        ));
        worker.draw_thumbnail();
        worker.draw_thumbnail();
        let drawn = worker.sender.take().previews;
        assert_eq!(drawn.len(), 2);
        assert_eq!((drawn[0].place, drawn[1].place), (large, place(5)));
        let [large, small] = [&drawn[0], &drawn[1]].map(|preview| {
            let pixels = preview.picture.as_ref().expect("the preview is drawn");
            (pixels.width(), pixels.as_bytes().to_vec())
        });
        assert_eq!((large.0, small.0), (96, 24));
        let at = |(side, bytes): &(u32, Vec<u8>), row: u32, column: u32| {
            let scale = side / 24;
            let pixel = (row * scale + scale / 2) * side + column * scale + scale / 2;
            let start = usize::try_from(3 * pixel).expect("the image is small");
            [bytes[start], bytes[start + 1], bytes[start + 2]]
        };
        let places = (0..24).flat_map(|row| (0..24).map(move |column| (row, column)));
        let alike =
            places.filter(|&(row, column)| at(&large, row, column) == at(&small, row, column));
        assert!(alike.count() > 24 * 24 / 2);
    }

    fn choices(symmetry: &Symmetry, tiling: Option<usize>, number: u8) -> Arc<[Choice]> {
        let tiling = tiling.map(|place| Arc::new(symmetry.tilings[place].clone()));
        let search = ChoiceSearch {
            signature: symmetry.signature.clone(),
            domain: Arc::clone(&symmetry.domain),
            tiling,
            number,
        };
        match search.run(SearchBudget::DEFAULT).0 {
            Choices::Listed(list) => list,
            other => panic!("the search ends: {other:?}"),
        }
    }

    #[test]
    fn previews_of_arrangements_differ_and_show_only_their_colours() {
        let worker = worker();
        let mut previews = previews(1, []);
        for (tiling, number) in [(0, 1), (0, 2), (0, 4), (4, 8)] {
            previews.of.list = choices(&previews.of.symmetry, Some(tiling), number);
            let colours = default_colours(number.into()).expect("there are enough colours");
            let colours: BTreeSet<_> = colours.into_iter().map(Colour::to_srgb8).collect();
            let mut shown = BTreeSet::new();
            for index in 0..previews.of.list.len() {
                let preview = previews.draw(&worker.pool, Place { index, side: 110 }, || false);
                let preview = preview.expect("nothing stops the drawing");
                let pixels = preview.picture.expect("the preview is drawn");
                let pixels = pixels.as_bytes().as_chunks::<3>().0;
                let plain = pixels.iter().filter(|pixel| colours.contains(*pixel));
                let found: BTreeSet<_> = plain.clone().copied().collect();
                assert_eq!(found, colours, "{tiling} {number}");
                let share = 100 * plain.count() / pixels.len();
                println!("{tiling} {number}: {share} percent in plain colours");
                assert!(share > 70, "{tiling} {number}: {share}");
                shown.insert(pixels.to_vec());
            }
            assert!(!shown.is_empty() && shown.len() == previews.of.list.len());
        }
    }

    #[test]
    fn previews_of_polygons_show_more_of_the_plane_and_the_whole_disk() {
        let worker = worker();
        for (text, tiling, zoom) in [
            ("*442", Some(0), 0.5),
            ("*442", None, 1.0),
            ("*732", Some(0), 1.0),
        ] {
            let symmetry = request(text, 1, 1).symmetry;
            let mut previews = previews(1, []);
            previews.of.list = choices(&symmetry, tiling, 1);
            previews.of.symmetry = Arc::clone(&symmetry);
            let preview = previews.draw(&worker.pool, Place { index: 0, side: 60 }, || false);
            let preview = preview.expect("nothing stops the drawing");
            let pixels = preview.picture.expect("the preview is drawn");
            let tiles = previews.of.list[0].tiles.clone();
            let colours = tiles.default_colours(&symmetry);
            let view = View::new(View::HOME.centre(), 0.0, zoom).expect("the view is valid");
            let expected = thumbnail::plain_request(
                symmetry,
                tiles,
                &colours,
                HyperbolicModel::Disk,
                view,
                60,
                thumbnail::THIN_BORDER,
            );
            let expected = thumbnail::pixels(&worker.pool, &expected, || false);
            let expected = expected
                .expect("the view is drawn")
                .expect("nothing stops it");
            assert!(pixels.as_bytes() == expected.as_bytes(), "{text}");
        }
    }

    #[test]
    fn preview_has_a_border_unless_the_colours_of_a_flat_tiling_show_its_tiles() {
        let worker = worker();
        let mut previews = previews(1, []);
        let darkest = |previews: &Previews| {
            let preview = previews.draw(&worker.pool, place(0), || false);
            let preview = preview.expect("nothing stops the drawing");
            let pixels = preview.picture.expect("the preview is drawn");
            let bytes = pixels.as_bytes().as_chunks::<3>().0;
            let brightness = |pixel: &[u8; 3]| pixel.iter().copied().map(u32::from).sum::<u32>();
            bytes.iter().map(brightness).min().expect("it has pixels")
        };
        let colours = |count| default_colours(count).expect("there are enough colours");
        let darkest_colour = |count| {
            let sums = colours(count)
                .into_iter()
                .map(|colour| colour.to_srgb8().map(u32::from).iter().sum::<u32>());
            sums.min().expect("there is a colour")
        };
        assert_eq!(darkest(&previews), darkest_colour(4));
        previews.of.list = choices(&previews.of.symmetry, None, 1);
        assert!(darkest(&previews) < darkest_colour(1));
    }

    #[test]
    fn full_pass_smooths_the_edges_that_a_fast_pass_leaves_hard() {
        let request = request("*632", 120, 90);
        let colours = |pass| {
            drawn(&request, pass)
                .into_iter()
                .collect::<BTreeSet<_>>()
                .len()
        };
        assert_eq!(colours(Pass::Fast), 3);
        assert!(colours(Pass::Full) > 10);
        assert_eq!(drawn(&request, Pass::FastHalfSize).len(), 60 * 45);
    }

    #[test]
    fn border_of_the_half_size_pass_is_whole_and_hardly_wider_than_a_pixel() {
        let request = request("*632", 600, 600);
        assert!(request.look.border_width(300, 300) < 1.0);
        let border = |pixels: &[[u8; 3]]| {
            let count = pixels.iter().filter(|&&pixel| pixel == [0; 3]).count();
            f64::from(u32::try_from(count).unwrap_or(u32::MAX))
        };
        let fill = request.fill().expect("the fill is valid");
        let options = RenderOptions::builder(fill)
            .size(300, 300)
            .samples(1)
            .border_width(1.0)
            .build()
            .expect("the options are valid");
        let (bytes, _) = Renderer::new(&request.symmetry.domain, options)
            .expect("the domain has a renderer")
            .render();
        let one_pixel = border(bytes.as_chunks::<3>().0);
        let ratio = border(&drawn(&request, Pass::FastHalfSize)) / one_pixel;
        assert!(ratio > 1.0 && ratio < 1.25, "{ratio}");
    }

    #[test]
    fn look_sets_the_border_the_background_and_the_shading() {
        let mut request = request("*532", 120, 90);
        let [border, background] = [[9, 200, 40], [30, 20, 60]];
        let count = |request: &Request, pass, colour| {
            let pixels = drawn(request, pass);
            pixels.iter().filter(|&&pixel| pixel == colour).count()
        };
        let colours = |request: &Request| {
            let pixels = drawn(request, Pass::Fast);
            pixels.into_iter().collect::<BTreeSet<_>>().len()
        };
        assert!(colours(&request) > 20);
        let colour = |[red, green, blue]: [u8; 3]| Colour::from_srgb8(red, green, blue);
        request.look = Look {
            border_colour: colour(border),
            background: colour(background),
            shading: Shading::Flat,
            ..request.look.with_border(0.02)
        };
        assert_eq!(colours(&request), 4);
        let wide = count(&request, Pass::Fast, border);
        assert_eq!(
            drawn(&request, Pass::Full).first().copied(),
            Some(background)
        );
        request.look = request.look.with_border(0.002);
        let thin = count(&request, Pass::Fast, border);
        assert!(thin > 0 && thin < wide);
        request.look = request.look.with_border(0.0);
        assert_eq!(count(&request, Pass::Fast, border), 0);
        assert_eq!(colours(&request), 3);
    }

    #[test]
    fn view_beyond_the_pan_limit_is_drawn_inside_it() {
        let mut request = request("*732", 90, 60);
        request.model = HyperbolicModel::Band;
        let centre = DVec3::new(6.9_f64.sinh(), 0.0, 6.9_f64.cosh());
        request.view = View::new(centre, 0.0, 0.25).expect("the view is valid");
        let mut worker = worker();
        worker.draw(&request, Pass::Fast);
        let frame = worker.sender.take().frame.expect("a frame is sent");
        let shown = frame.expect("the frame is drawn").shown;
        assert_eq!(shown.asked, request.view);
        assert!(shown.view.centre().z < 0.5 * centre.z);
        assert_eq!(
            shown.renderer.within_pan_limit(shown.view),
            Some(shown.view)
        );
    }
}
