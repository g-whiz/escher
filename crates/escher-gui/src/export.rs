use std::cell::RefCell;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use escher_render::encode_png;
use rayon::{ThreadPool, ThreadPoolBuilder};

use crate::error::{Error, Result};
use crate::mailbox::{Delivery, Mailbox};
use crate::masks::{ExportedMasks, MaskExport};
use crate::news::NewsSender;
use crate::painter::{Quality, draw_rows, renderer, rows_of};
use crate::ring::Refusal;
use crate::save::{Destination, Part, PathKind, Stop};
use crate::session::Request;
use crate::symmetry::explained;
use crate::threads::{Cancel, spawn};

#[derive(Debug)]
pub(crate) struct Export {
    pub(crate) request: Request,
    pub(crate) samples: u32,
    pub(crate) destination: Destination,
}

#[derive(Debug)]
pub(crate) struct Exported {
    pub(crate) path: PathBuf,
    pub(crate) kind: PathKind,
    pub(crate) result: core::result::Result<(), Stop>,
}

#[derive(Debug)]
pub(crate) enum Work {
    Image(Box<Export>),
    Masks(MaskExport),
}

#[derive(Debug)]
pub(crate) enum Outcome {
    Image(Exported),
    Masks(ExportedMasks),
}

#[derive(Debug, Default)]
struct Job {
    waiting: Option<(Work, Cancel)>,
}

#[derive(Debug)]
pub(crate) struct Exporter {
    jobs: Arc<Mailbox<Job>>,
    cancel: RefCell<Cancel>,
    ended: Arc<Mailbox<()>>,
}

impl Exporter {
    pub(crate) fn start(sender: NewsSender) -> Result<Self> {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let pool = ThreadPoolBuilder::new()
            .num_threads((threads / 2).max(1))
            .thread_name(|index| format!("export-{index}"))
            .build()
            .map_err(Error::threads)?;
        let exporter = Self {
            jobs: Arc::default(),
            cancel: RefCell::default(),
            ended: Arc::default(),
        };
        let jobs = Arc::clone(&exporter.jobs);
        let ended = Arc::clone(&exporter.ended);
        spawn("export", move || {
            while let Delivery::Content(job) = jobs.wait(None) {
                let Some((work, cancel)) = job.waiting else {
                    continue;
                };
                let tell = |progress| {
                    sender.tell(|news| news.progress = news.progress.max(Some(progress)));
                };
                let done = match work {
                    Work::Image(export) => {
                        let result = export.run(&pool, &cancel, tell);
                        let path = export.destination.path;
                        let kind = PathKind::of(&path);
                        Outcome::Image(Exported { path, kind, result })
                    }
                    Work::Masks(export) => Outcome::Masks(export.run(&pool, &cancel, tell)),
                };
                sender.tell(|news| news.exported = Some(done));
            }
            ended.close();
        })?;
        Ok(exporter)
    }

    pub(crate) fn give(&self, work: Work) {
        let cancel = Cancel::default();
        self.cancel.replace(cancel.clone());
        self.jobs.put(|job| job.waiting = Some((work, cancel)));
    }

    pub(crate) fn cancel(&self) {
        self.cancel.borrow().cancel();
    }

    pub(crate) fn end(&self) {
        self.cancel();
        self.jobs.close();
    }

    pub(crate) fn wait_until(&self, deadline: Instant) {
        self.ended.wait_until(deadline);
    }
}

impl Drop for Exporter {
    fn drop(&mut self) {
        self.end();
    }
}

impl Export {
    fn run(
        &self,
        pool: &ThreadPool,
        cancel: &Cancel,
        progress: impl Fn(u32) + Sync,
    ) -> core::result::Result<(), Stop> {
        let is_cancelled = || cancel.is_cancelled();
        let target = self.destination.check()?;
        let pixels = self.draw(pool, is_cancelled, progress)?;
        let Request { width, height, .. } = self.request;
        let file =
            encode_png(width, height, &pixels).map_err(|error| Stop::Failed(explained(&error)))?;
        drop(pixels);
        let write = |part: &mut Part<'_>| part.write_all(&file);
        self.destination
            .save(&target, write, is_cancelled)
            .map(drop)
    }

    fn draw(
        &self,
        pool: &ThreadPool,
        is_cancelled: impl Fn() -> bool + Sync,
        progress: impl Fn(u32) + Sync,
    ) -> core::result::Result<Vec<u8>, Stop> {
        let request = &self.request;
        let fill = request.fill().map_err(Stop::Failed)?;
        let quality = Quality::exact(self.samples);
        let failed = |error| {
            let hint = Refusal::of(&error).map(|refusal| refusal.hint(&request.tiles));
            let hint = hint.map(|hint| hint.trim_end_matches('.').to_owned());
            Stop::Failed(hint.unwrap_or_else(|| explained(&error)))
        };
        let (renderer, _) =
            renderer(request, &fill, quality, request.width, request.height).map_err(failed)?;
        let [columns, rows] =
            [request.width, request.height].map(|side| usize::try_from(side).unwrap_or(usize::MAX));
        let mut pixels = vec![0; 3 * columns * rows];
        let percent = |rows: u32| u64::from(rows) * 100 / u64::from(request.height);
        let drawn = AtomicU32::new(0);
        let row_drawn = || {
            let before = drawn.fetch_add(1, Ordering::Relaxed);
            let now = percent(before + 1);
            if now > percent(before) {
                progress(u32::try_from(now).unwrap_or(100));
            }
        };
        draw_rows(
            pool,
            rows_of(&renderer),
            request.height,
            &mut pixels,
            is_cancelled,
            row_drawn,
        )
        .map_err(|error| error.map_or(Stop::Cancelled, failed))?;
        Ok(pixels)
    }
}

#[cfg(test)]
mod tests {

    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use escher_reference::link_file;
    use escher_render::{
        Colour, HyperbolicModel, Image, Paint, PicturePlacement, RenderOptions, Renderer, View,
        encode_png,
    };
    use glam::{DVec2, DVec3};
    use rayon::{ThreadPool, ThreadPoolBuilder};

    use super::{Export, Exporter, Outcome, Work};
    use crate::look::Look;
    use crate::mailbox::Delivery;
    use crate::news::NewsSender;
    use crate::ring::AUTOMATIC;
    use crate::save::{Agreement, Destination, PathKind, Stop};
    use crate::session::Request;
    use crate::symmetry::Symmetry;
    use crate::threads::{Cancel, PATIENCE};
    use crate::tiles::Tiles;

    fn pool(threads: usize) -> ThreadPool {
        ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("the threads start")
    }

    fn folder(name: &str) -> PathBuf {
        let folder = format!("escher-export-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).expect("the folder is made");
        folder
    }

    fn export(folder: &Path, width: u32, height: u32) -> Export {
        let signature = "*642".parse().expect("the signature is valid");
        let symmetry = Symmetry::build(signature).expect("the signature is supported");
        let picture: Vec<u8> = (0..=199)
            .flat_map(|shade| [shade, 90, 255 - shade])
            .collect();
        let picture = encode_png(20, 10, &picture).expect("the picture is encoded");
        let placement = PicturePlacement::new(DVec2::new(0.1, -0.2), 0.4, 1.3);
        let mut paints: Vec<Paint> = symmetry
            .colouring
            .colours
            .iter()
            .copied()
            .map(Paint::Solid)
            .collect();
        paints[0] = Paint::Placed {
            image: Image::decode_png(picture.as_slice()).expect("the picture is decoded"),
            placement: placement.expect("the placement is valid"),
            backing: Some(symmetry.colouring.colours[0]),
        };
        let centre = DVec3::new(0.3, 0.4, 1.25_f64.sqrt());
        Export {
            request: Request {
                number: 1,
                formed: 1,
                version: 1,
                place: 1,
                symmetry: Arc::new(symmetry),
                tiles: Tiles::Basic(None),
                paints,
                edited: None,
                look: Look {
                    border_colour: Colour::WHITE,
                    background: Colour::BLACK,
                    ..Look::DEFAULT.with_border(0.01)
                },
                model: HyperbolicModel::Klein,
                view: View::new(centre, 0.5, 1.5).expect("the view is valid"),
                width,
                height,
            },
            samples: 2,
            destination: Destination {
                path: folder.join("a.png"),
                agreement: Agreement::None,
            },
        }
    }

    #[test]
    fn run_writes_the_pixels_of_the_renderer() {
        let folder = folder("pixels");
        let export = export(&folder, 150, 100);
        let percents = Mutex::new(Vec::new());
        let result = export.run(&pool(2), &Cancel::default(), |percent| {
            percents.lock().expect("no test panicked").push(percent);
        });
        let again = export.run(&pool(2), &Cancel::default(), |_| {});
        let file = std::fs::File::open(&export.destination.path);
        let written = Image::decode_png(file.expect("the file exists"));
        let real = export.destination.path.canonicalize();
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
        assert_eq!(result, Ok(()));
        assert_eq!(again, Err(Stop::Exists(real.expect("the file existed"))));
        let percents = percents.into_inner().expect("no test panicked");
        assert_eq!(percents.len(), 100);
        assert_eq!(percents.iter().max(), Some(&100));
        let request = &export.request;
        let options = RenderOptions::builder(request.fill().expect("the fill is valid"))
            .size(150, 100)
            .samples(2)
            .border_width(1.0)
            .border_colour(Colour::WHITE)
            .background(Colour::BLACK)
            .model(HyperbolicModel::Klein)
            .view(request.view)
            .build()
            .expect("the options are valid");
        let (expected, _) = Renderer::new(&request.symmetry.domain, options)
            .expect("the domain has a renderer")
            .render();
        let written = written.expect("the file is a picture");
        assert_eq!((written.width(), written.height()), (150, 100));
        let texels = written.texels().as_chunks::<4>().0;
        let written: Vec<[u8; 3]> = texels.iter().map(|&[r, g, b, _]| [r, g, b]).collect();
        assert!(written.iter().collect::<BTreeSet<_>>().len() > 100);
        assert_eq!(written, expected.as_chunks::<3>().0);
    }

    #[test]
    fn ring_that_does_not_close_stops_the_export_with_the_hint() {
        let folder = folder("ring");
        let mut export = export(&folder, 30, 20);
        let signature = "*(100)(100)(100)".parse();
        let symmetry = Symmetry::build(signature.expect("the signature is valid"));
        let request = &mut export.request;
        request.symmetry = Arc::new(symmetry.expect("the signature is supported"));
        request.model = AUTOMATIC;
        request.view = View::HOME;
        request.paints = vec![Paint::Solid(Colour::WHITE); 2];
        let result = export.run(&pool(1), &Cancel::default(), |_| {});
        let written = export.destination.path.exists();
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
        let hint = "This tiling repeats too rarely to close into a ring. Try another model";
        assert_eq!(result, Err(Stop::Failed(hint.to_owned())));
        assert!(!written);
    }

    #[test]
    fn cancel_stops_the_drawing_and_leaves_the_old_file() {
        let folder = folder("cancel");
        let mut export = export(&folder, 60, 400);
        let path = export.destination.path.clone();
        std::fs::write(&path, "old").expect("the file is written");
        let agreed = path.canonicalize().expect("the file exists");
        export.destination.agreement = Agreement::File(agreed);
        let cancelled = Cancel::default();
        let whole = AtomicBool::new(false);
        let cancel = |percent| {
            cancelled.cancel();
            whole.fetch_or(percent == 100, Ordering::Relaxed);
        };
        let result = export.run(&pool(1), &cancelled, cancel);
        let content = std::fs::read_to_string(&path);
        let files = std::fs::read_dir(&folder).expect("the folder is read");
        let files = files.count();
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
        assert_eq!(result, Err(Stop::Cancelled));
        assert_eq!(content.ok().as_deref(), Some("old"));
        assert_eq!(files, 1);
        assert!(!whole.into_inner());
    }

    #[test]
    fn exporter_tells_a_link_from_a_file() {
        let folder = folder("kind");
        let sender = NewsSender::new(|| {});
        let exporter = Exporter::start(sender.clone()).expect("the thread starts");
        let kind = |name: &str| {
            let mut export = export(&folder, 20, 10);
            export.destination.path = folder.join(name);
            exporter.give(Work::Image(Box::new(export)));
            let start = Instant::now();
            loop {
                if let Some(Outcome::Image(exported)) = sender.take().exported {
                    assert!(matches!(exported.result, Err(Stop::Exists(_))));
                    return exported.kind;
                }
                assert!(start.elapsed() < PATIENCE, "no answer");
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        std::fs::write(folder.join("a.png"), "old").expect("the file is written");
        assert_eq!(kind("a.png"), PathKind::File);
        link_file(&folder.join("a.png"), &folder.join("b.png"));
        assert_eq!(kind("b.png"), PathKind::Link);
        exporter.end();
        exporter.wait_until(Instant::now() + PATIENCE);
        assert_eq!(exporter.ended.wait(Some(Duration::ZERO)), Delivery::Closed);
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
    }

    #[test]
    fn close_cancels_the_export_and_waits_for_its_end() {
        let folder = folder("close");
        let exporter = Exporter::start(NewsSender::new(|| {})).expect("the thread starts");
        exporter.give(Work::Image(Box::new(export(&folder, 6000, 6000))));
        exporter.end();
        exporter.wait_until(Instant::now() + PATIENCE);
        assert_eq!(exporter.ended.wait(Some(Duration::ZERO)), Delivery::Closed);
        let files = std::fs::read_dir(&folder).expect("the folder is read");
        assert_eq!(files.count(), 0);
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
    }

    #[test]
    fn close_leaves_an_export_that_does_not_end() {
        let (release, blocked) = std::sync::mpsc::channel::<()>();
        let blocked = Mutex::new(blocked);
        let sender = NewsSender::new(move || {
            let blocked = blocked.lock().expect("no test panicked");
            blocked.recv().expect("the test releases the thread");
        });
        let exporter = Exporter::start(sender.clone()).expect("the thread starts");
        let folder = std::env::temp_dir().join("escher-no-such-folder");
        exporter.give(Work::Image(Box::new(export(&folder, 20, 10))));
        let start = Instant::now();
        while sender.take().exported.is_none() {
            assert!(start.elapsed() < PATIENCE, "no answer");
            std::thread::sleep(Duration::from_millis(1));
        }
        exporter.end();
        exporter.wait_until(Instant::now());
        assert_eq!(exporter.ended.wait(Some(Duration::ZERO)), Delivery::Quiet);
        release.send(()).expect("the thread still waits");
        assert_eq!(exporter.ended.wait(Some(PATIENCE)), Delivery::Closed);
    }

    #[test]
    fn run_draws_nothing_for_a_missing_folder() {
        let folder = std::env::temp_dir().join("escher-no-such-folder");
        let export = export(&folder, 60, 40);
        let result = export.run(&pool(2), &Cancel::default(), |percent| {
            panic!("{percent} percent is drawn");
        });
        let expected = Stop::Failed("there is no such folder".to_owned());
        assert_eq!(result, Err(expected));
    }
}
