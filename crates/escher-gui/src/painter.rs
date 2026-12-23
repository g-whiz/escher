use std::sync::Arc;
use std::time::{Duration, Instant};

use escher_render::{RenderOptions, Renderer, View};
use glam::DVec2;
use rayon::iter::{IndexedParallelIterator as _, IntoParallelIterator as _, ParallelIterator as _};
use rayon::slice::ParallelSliceMut as _;
use rayon::{ThreadPool, ThreadPoolBuilder};
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::error::{Error, Result};
use crate::mailbox::{Delivery, Mailbox};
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

#[derive(Debug, Default)]
pub(crate) struct News {
    pub(crate) built: Option<(u64, core::result::Result<Symmetry, String>)>,
    pub(crate) frame: Option<core::result::Result<Frame, String>>,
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
    pub(crate) fn start(
        news: Arc<Mailbox<News>>,
        announce: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let pool = ThreadPoolBuilder::new()
            .num_threads(threads.saturating_sub(1).max(1))
            .thread_name(|index| format!("paint-{index}"))
            .build()
            .map_err(Error::threads)?;
        let work = Arc::new(Mailbox::default());
        let mut worker = RenderWorker {
            work: Arc::clone(&work),
            news,
            announce,
            pool,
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

struct RenderWorker<F> {
    work: Arc<Mailbox<Work>>,
    news: Arc<Mailbox<News>>,
    announce: F,
    pool: ThreadPool,
}

impl<F: Fn()> RenderWorker<F> {
    fn tell(&self, change: impl FnOnce(&mut News)) {
        if self.news.put(change) {
            (self.announce)();
        }
    }

    fn frame(&self, request: &Request, pass: Pass) -> core::result::Result<Option<Frame>, String> {
        let (width, height) = match pass {
            Pass::Fast | Pass::Full => (request.width, request.height),
            Pass::FastHalfSize => (request.width.div_ceil(2), request.height.div_ceil(2)),
        };
        let failed = |error| format!("Escher cannot draw the tiling: {}.", explained(&error));
        let (renderer, view) = renderer(request, pass, width, height).map_err(failed)?;
        let mut pixels = SharedPixelBuffer::new(width, height);
        let bytes = pixels.make_mut_bytes();
        let row_bytes = bytes.len() / usize::try_from(height).unwrap_or(usize::MAX);
        let work = &self.work;
        let finished = self.pool.install(|| {
            (0..height)
                .into_par_iter()
                .zip(bytes.par_chunks_mut(row_bytes))
                .try_for_each(|(row, band)| {
                    if pass == Pass::Full && work.has_news() {
                        return Err(None);
                    }
                    renderer.render_rows(row, band).map(drop).map_err(Some)
                })
        });
        match finished {
            Ok(()) => Ok(Some(Frame {
                pixels,
                shown: Shown {
                    number: request.number,
                    asked: request.view,
                    view,
                    renderer: Arc::new(renderer),
                    size: DVec2::new(f64::from(width), f64::from(height)),
                },
            })),
            Err(None) => Ok(None),
            Err(Some(error)) => Err(failed(error)),
        }
    }
}

impl<F: Fn()> Stage for RenderWorker<F> {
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
                self.tell(|news| news.built = Some((number, built)));
            }
            if let Some(request) = work.request {
                return Event::Request(request);
            }
        }
    }

    fn draw(&mut self, request: &Request, pass: Pass) -> Outcome {
        let start = Instant::now();
        let Some(frame) = self.frame(request, pass).transpose() else {
            return Outcome::Interrupted;
        };
        self.tell(|news| news.frame = Some(frame));
        Outcome::Finished(start.elapsed())
    }
}

fn renderer(
    request: &Request,
    pass: Pass,
    width: u32,
    height: u32,
) -> escher_render::Result<(Renderer, View)> {
    let border = BORDER * f64::from(width.min(height));
    let (samples, border) = match pass {
        Pass::Fast | Pass::FastHalfSize => (1, border.max(THINNEST_FAST_BORDER)),
        Pass::Full => (FULL_SAMPLES, border),
    };
    let build = |view| {
        let options = RenderOptions::builder(request.symmetry.fill.clone())
            .size(width, height)
            .samples(samples)
            .border_width(border)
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

    use escher_render::{HyperbolicModel, RenderOptions, Renderer, View};
    use glam::DVec3;
    use rayon::ThreadPoolBuilder;

    use super::{BORDER, RenderWorker, Work};
    use crate::mailbox::Mailbox;
    use crate::preview::{Outcome, Pass, Stage as _};
    use crate::session::Request;
    use crate::symmetry::Symmetry;

    fn worker() -> RenderWorker<impl Fn()> {
        RenderWorker {
            work: Arc::new(Mailbox::default()),
            news: Arc::new(Mailbox::default()),
            announce: || {},
            pool: ThreadPoolBuilder::new()
                .num_threads(2)
                .build()
                .expect("the threads start"),
        }
    }

    fn request(text: &str, width: u32, height: u32) -> Request {
        let signature = text.parse().expect("the signature is valid");
        Request {
            number: 1,
            symmetry: Symmetry::build(signature).expect("the signature is supported"),
            model: HyperbolicModel::Disk,
            view: View::HOME,
            width,
            height,
        }
    }

    fn drawn(request: &Request, pass: Pass) -> Vec<[u8; 3]> {
        let mut worker = worker();
        assert!(matches!(worker.draw(request, pass), Outcome::Finished(_)));
        let frame = worker.news.take().frame.expect("a frame is sent");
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
        let problem = worker.news.take().frame.and_then(Result::err);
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
        assert!(worker.news.take().frame.is_none());
        for pass in [Pass::Fast, Pass::FastHalfSize] {
            assert!(matches!(worker.draw(&request, pass), Outcome::Finished(_)));
            assert!(worker.news.take().frame.is_some());
        }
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
        let options = RenderOptions::builder(request.symmetry.fill.clone())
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
        let frame = worker.news.take().frame.expect("a frame is sent");
        let shown = frame.expect("the frame is drawn").shown;
        assert_eq!(shown.asked, request.view);
        assert!(shown.view.centre().z < 0.5 * centre.z);
        assert_eq!(
            shown.renderer.within_pan_limit(shown.view),
            Some(shown.view)
        );
    }
}
