use std::sync::Arc;
use std::time::{Duration, Instant};

use escher_render::{Fill, RenderOptions, Renderer, View};
use glam::DVec2;
use rayon::iter::{IndexedParallelIterator as _, IntoParallelIterator as _, ParallelIterator as _};
use rayon::slice::ParallelSliceMut as _;
use rayon::{ThreadPool, ThreadPoolBuilder};
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::error::{Error, Result};
use crate::mailbox::{Delivery, Mailbox};
use crate::news::NewsSender;
use crate::outline::{Outline, Seen, Spot, Target, Trace, middle_pixel};
use crate::preview::{self, Event, Outcome, Pass, Stage};
use crate::session::{Request, Shown};
use crate::symmetry::{Symmetry, explained};

const BORDER: f64 = 0.002;
const THINNEST_FAST_BORDER: f64 = 1.1;
const FULL_SAMPLES: u32 = 4;

#[derive(Debug, Default)]
pub(crate) struct Work {
    pub(crate) signature: Option<(u64, escher_signature::Signature)>,
    pub(crate) request: Option<Request>,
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
        };
        std::thread::Builder::new()
            .name("render".to_owned())
            .spawn(move || preview::run(&mut worker))
            .map_err(Error::threads)?;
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
}

#[derive(Clone, Copy, Debug)]
struct Drawn {
    look: u64,
    place: u64,
    pass: Pass,
}

impl RenderWorker {
    fn trace(&mut self, request: &Request) -> bool {
        let Some(Target { number, tile }) = request.edited else {
            return true;
        };
        if self.traced == Some((request.place, number)) {
            return true;
        }
        let Ok(fill) = request.symmetry.fill(request.paints.clone()) else {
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
        let work = &self.work;
        let finished = self.pool.install(|| {
            (0..request.height)
                .into_par_iter()
                .zip(coverage.par_chunks_mut(width))
                .all(|(row, band)| !work.has_news() && renderer.tile_rows(tile, row, band).is_ok())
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

    fn frame(&self, request: &Request, pass: Pass) -> core::result::Result<Option<Frame>, String> {
        let (width, height) = match pass {
            Pass::Fast | Pass::Full => (request.width, request.height),
            Pass::FastHalfSize => (request.width.div_ceil(2), request.height.div_ceil(2)),
        };
        let failed = |reason| format!("Escher cannot draw the tiling: {reason}.");
        let fill = request
            .symmetry
            .fill(request.paints.clone())
            .map_err(failed)?;
        let (renderer, view) = renderer(request, &fill, pass.into(), width, height)
            .map_err(|error| failed(explained(&error)))?;
        let mut pixels = SharedPixelBuffer::new(width, height);
        let bytes = pixels.make_mut_bytes();
        let stops = || pass == Pass::Full && self.work.has_news();
        match draw_rows(&self.pool, &renderer, height, bytes, stops, || {}) {
            Ok(()) => Ok(Some(Frame {
                pixels,
                shown: Shown {
                    number: request.number,
                    place: request.place,
                    asked: request.view,
                    view,
                    renderer: Arc::new(renderer),
                    size: DVec2::new(f64::from(width), f64::from(height)),
                },
            })),
            Err(None) => Ok(None),
            Err(Some(error)) => Err(failed(explained(&error))),
        }
    }

    fn show(&mut self, request: &Request, pass: Pass) -> Outcome {
        let ready = self.drawn.is_some_and(|drawn| {
            drawn.look == request.look && (drawn.pass == Pass::Full || drawn.pass == pass)
        });
        if ready {
            return Outcome::Unneeded;
        }
        let start = Instant::now();
        let Some(frame) = self.frame(request, pass).transpose() else {
            return Outcome::Interrupted;
        };
        self.sender.tell(|news| news.frame = Some(frame));
        self.drawn = Some(Drawn {
            look: request.look,
            place: request.place,
            pass,
        });
        Outcome::Finished(start.elapsed())
    }
}

impl Stage for RenderWorker {
    type Request = Request;

    fn next(&mut self, limit: Option<Duration>) -> Event<Request> {
        loop {
            let work = match self.work.wait(limit) {
                Delivery::Content(work) => work,
                Delivery::Quiet => return Event::Quiet,
                Delivery::Closed => return Event::Closed,
            };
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
            return if self.trace(request) {
                self.show(request, pass)
            } else {
                Outcome::Interrupted
            };
        }
        let settled = self.drawn.is_some_and(|drawn| drawn.place == request.place);
        let outcome = self.show(request, pass);
        if settled {
            self.trace(request);
        }
        outcome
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

pub(crate) fn draw_rows(
    pool: &ThreadPool,
    renderer: &Renderer,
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
                renderer.render_rows(row, band).map_err(Some)?;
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
    let border = BORDER * f64::from(width.min(height));
    let build = |view| {
        let options = RenderOptions::builder(fill.clone())
            .size(width, height)
            .samples(quality.samples)
            .border_width(border.max(quality.thinnest_border))
            .model(request.model)
            .view(view)
            .build()?;
        Renderer::new(&request.symmetry.domain, options)
    };
    let renderer = build(request.view)?;
    match renderer.within_pan_limit(request.view) {
        Some(view) if view != request.view => Ok((build(view)?, view)),
        _ => Ok((renderer, request.view)),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use escher_render::{HyperbolicModel, Location, Paint, RenderOptions, Renderer, View};
    use glam::{DVec2, DVec3};
    use rayon::ThreadPoolBuilder;

    use super::{BORDER, RenderWorker, Work};
    use crate::mailbox::Mailbox;
    use crate::news::NewsSender;
    use crate::outline::Target;
    use crate::preview::{Outcome, Pass, Stage as _};
    use crate::session::Request;
    use crate::symmetry::Symmetry;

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
        }
    }

    fn request(text: &str, width: u32, height: u32) -> Request {
        let signature = text.parse().expect("the signature is valid");
        let symmetry = Symmetry::build(signature).expect("the signature is supported");
        let paints = symmetry.colours.iter().copied().map(Paint::Solid).collect();
        Request {
            number: 1,
            look: 1,
            place: 1,
            symmetry,
            paints,
            edited: None,
            model: HyperbolicModel::Disk,
            view: View::HOME,
            width,
            height,
        }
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
    fn draw_reports_a_picture_that_is_too_large() {
        let mut worker = worker();
        worker.draw(&request("*442", 16385, 1), Pass::Fast);
        let problem = worker.sender.take().frame.and_then(Result::err);
        assert!(
            problem
                .as_ref()
                .is_some_and(|text| text.starts_with("Escher cannot draw the tiling: ")),
            "{problem:?}"
        );
    }

    #[test]
    fn waiting_work_stops_the_full_pass_and_no_fast_one() {
        let mut worker = worker();
        let request = request("*442", 40, 30);
        worker.work.put(|_: &mut Work| {});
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
        worker.work.put(|_: &mut Work| {});
        for (look, pass) in [(2, Pass::Fast), (3, Pass::FastHalfSize)] {
            request.look = look;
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
        request.look = 4;
        assert!(matches!(
            worker.draw(&request, Pass::Full),
            Outcome::Finished(_)
        ));
        assert!(worker.sender.take().trace.is_none());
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
        const { assert!(BORDER * 300.0 < 1.0) };
        let border = |pixels: &[[u8; 3]]| {
            let count = pixels.iter().filter(|&&pixel| pixel == [0; 3]).count();
            f64::from(u32::try_from(count).unwrap_or(u32::MAX))
        };
        let fill = request
            .symmetry
            .fill(request.paints.clone())
            .expect("the fill is valid");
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
