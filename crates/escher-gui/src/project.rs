use core::error::Error as _;
use std::cell::{Cell, RefCell};
use std::io::{self, BufWriter, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use escher_group::{Colouring, ColouringsOfIndex, SearchBudget};
use escher_project::{ErrorKind, FoundResult, Project, StoredArrangement, TileColouring};
use escher_render::{
    Colour, Fill, HyperbolicModel, PicturePlacement, RenderOptions, Renderer, View,
};
use escher_scene::{PolygonTiling, default_colours, find_by_table};

use crate::choices::{ChoiceSearch, Choices, chosen};
use crate::error::Result;
use crate::files::{self, Loaded, shortened, shown_name, unreadable};
use crate::look::Look;
use crate::mailbox::{Delivery, Mailbox};
use crate::news::NewsSender;
use crate::page::Page;
use crate::recovery::Offer;
use crate::ring::disk_for_a_ring;
use crate::save::{Destination, PathKind, Stamp, Stop};
use crate::setup::Setup;
use crate::shape::TileShape;
use crate::symmetry::{Symmetry, counted, reason};
use crate::threads::{Cancel, spawn};
use crate::tiles::{Arrangement, Tiles};

#[derive(Debug)]
pub(crate) struct Contents {
    pub(crate) symmetry: Symmetry,
    pub(crate) tiles: Tiles,
    pub(crate) known: Option<(PolygonTiling, Arrangement)>,
    pub(crate) searched: Option<(ChoiceSearch, Choices)>,
    pub(crate) slots: Vec<LoadedSlot>,
    pub(crate) setup: Setup,
    pub(crate) missing: Option<Missing>,
}

#[derive(Debug)]
pub(crate) struct LoadedSlot {
    pub(crate) colour: Colour,
    pub(crate) picture: Option<Loaded>,
    pub(crate) placement: PicturePlacement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Missing {
    Colouring,
    Arrangement,
    KeptArrangement,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProjectFile {
    pub(crate) path: PathBuf,
    pub(crate) real: PathBuf,
    pub(crate) stamp: Stamp,
}

#[derive(Clone, Debug)]
pub(crate) enum Source {
    Start(&'static str),
    File(PathBuf),
    Copy(Offer),
}

impl Source {
    pub(crate) fn name(&self) -> String {
        match self {
            Self::Start(_) => "a new project".to_owned(),
            Self::File(path) => shown_name(path),
            Self::Copy(offer) => format!("the recovery copy of {}", offer.name()),
        }
    }

    pub(crate) fn copy(&self) -> Option<u32> {
        match self {
            Self::Start(_) | Self::File(_) => None,
            Self::Copy(offer) => Some(offer.number),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Ready<C = Contents> {
    pub(crate) contents: C,
    pub(crate) origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    Start,
    File(ProjectFile),
    Copy(Offer),
}

impl Origin {
    pub(crate) fn copy(&self) -> Option<u32> {
        match self {
            Self::Start | Self::File(_) => None,
            Self::Copy(offer) => Some(offer.number),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Opened {
    pub(crate) cancel: Cancel,
    pub(crate) result: core::result::Result<Box<Ready>, String>,
}

#[derive(Debug)]
pub(crate) struct Saved {
    pub(crate) kind: PathKind,
    pub(crate) result: core::result::Result<ProjectFile, Stop>,
}

#[derive(Debug)]
struct Opening {
    source: Source,
    cancel: Cancel,
}

#[derive(Debug)]
struct Save {
    project: Project,
    destination: Destination,
    cancel: Cancel,
}

#[derive(Debug, Default)]
struct Jobs {
    save: Option<Save>,
    opening: Option<Opening>,
    is_last: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Ending {
    #[default]
    Whole,
    Abandoned,
}

#[derive(Debug)]
pub(crate) struct Projects {
    jobs: Arc<Mailbox<Jobs>>,
    opening: RefCell<Option<Cancel>>,
    save: RefCell<Option<Cancel>>,
    thread: RefCell<Option<JoinHandle<()>>>,
    ended: Arc<Mailbox<()>>,
    ending: Cell<Ending>,
}

impl Projects {
    pub(crate) fn start(sender: NewsSender) -> Result<Self> {
        let projects = Self {
            jobs: Arc::default(),
            opening: RefCell::default(),
            save: RefCell::default(),
            thread: RefCell::default(),
            ended: Arc::default(),
            ending: Cell::default(),
        };
        let work = Arc::clone(&projects.jobs);
        let ended = Arc::clone(&projects.ended);
        let thread = spawn("project", move || {
            while let Delivery::Content(jobs) = work.wait(None) {
                let Jobs {
                    save,
                    opening,
                    is_last,
                } = jobs;
                if let Some(save) = save {
                    let saved = save.run();
                    sender.tell(|news| news.saved = Some(saved));
                }
                if let Some(Opening { source, cancel }) = opening
                    && let Some(result) = source.open(&cancel)
                {
                    sender.tell(|news| news.opened = Some(Opened { cancel, result }));
                }
                if is_last {
                    break;
                }
            }
            ended.close();
        })?;
        projects.thread.replace(Some(thread));
        Ok(projects)
    }

    pub(crate) fn open(&self, source: Source) {
        self.cancel_opening();
        let cancel = Cancel::default();
        self.opening.replace(Some(cancel.clone()));
        self.jobs
            .put(|jobs| jobs.opening = Some(Opening { source, cancel }));
    }

    pub(crate) fn save(&self, project: Project, destination: Destination) {
        self.cancel_opening();
        let cancel = Cancel::default();
        self.save.replace(Some(cancel.clone()));
        self.ending.set(Ending::Whole);
        self.jobs.put(|jobs| {
            jobs.save = Some(Save {
                project,
                destination,
                cancel,
            });
        });
    }

    fn is_saving(&self) -> bool {
        self.save.borrow().is_some()
    }

    pub(crate) fn cancel_opening(&self) {
        if let Some(opening) = self.opening.take() {
            opening.cancel();
        }
    }

    pub(crate) fn cancel_save(&self) {
        if let Some(save) = &*self.save.borrow() {
            save.cancel();
        }
    }

    pub(crate) fn end_opening(&self) {
        self.opening.take();
    }

    pub(crate) fn end_save(&self) {
        self.save.take();
    }

    pub(crate) fn abandon_save(&self) {
        self.cancel_save();
        self.ending.set(Ending::Abandoned);
    }

    pub(crate) fn end(&self) {
        self.cancel_opening();
        self.jobs.put(|jobs| jobs.is_last = true);
        if self.ending.get() == Ending::Whole && self.is_saving() {
            #[expect(
                let_underscore_drop,
                reason = "a thread that panicked has ended as well, and the window is closed"
            )]
            let _ = self.thread.take().map(JoinHandle::join);
        }
    }

    pub(crate) fn wait_until(&self, deadline: Instant) {
        if self.ending.get() == Ending::Abandoned {
            self.ended.wait_until(deadline);
        }
    }
}

impl Drop for Projects {
    fn drop(&mut self) {
        self.cancel_opening();
        self.jobs.close();
    }
}

impl Save {
    fn run(self) -> Saved {
        let result = caught(|| self.write()).unwrap_or_else(|reason| Err(Stop::Failed(reason)));
        Saved {
            kind: PathKind::of(&self.destination.path),
            result,
        }
    }

    fn write(&self) -> core::result::Result<ProjectFile, Stop> {
        let Self {
            project,
            destination,
            cancel,
        } = self;
        let target = destination.check()?;
        let stamp = destination.save(
            &target,
            |file| write_project(project, BufWriter::new(file)),
            || cancel.is_cancelled(),
        )?;
        Ok(ProjectFile {
            path: destination.path.clone(),
            real: target.path().to_owned(),
            stamp,
        })
    }
}

pub(crate) fn write_project(project: &Project, writer: impl Write) -> io::Result<()> {
    escher_project::write(project, writer).map_err(|error| cause(&error))
}

pub(crate) fn caught<T>(job: impl FnOnce() -> T) -> core::result::Result<T, String> {
    catch_unwind(AssertUnwindSafe(job))
        .ok()
        .ok_or_else(|| "an internal error of Escher occurred".to_owned())
}

fn cause(error: &escher_project::Error) -> io::Error {
    let source = error.source().and_then(|source| source.downcast_ref());
    source.map_or_else(
        || io::Error::other(error.to_string()),
        |source: &io::Error| io::Error::new(source.kind(), source.to_string()),
    )
}

impl Source {
    fn open(self, cancel: &Cancel) -> Option<core::result::Result<Box<Ready>, String>> {
        let opened = match &self {
            Self::Start(signature) => caught(|| Contents::at_start(signature))
                .flatten()
                .map(|contents| Ready {
                    contents,
                    origin: Origin::Start,
                })
                .map_err(Halt::Refused),
            Self::File(path) => opened(caught(|| open(path, cancel)), &shown_name(path)),
            Self::Copy(offer) => {
                let copy = caught(|| open(&offer.copy, cancel)).map(|copy| {
                    copy.map(|Ready { contents, .. }| Ready {
                        contents,
                        origin: Origin::Copy(offer.clone()),
                    })
                });
                opened(copy, &self.name())
            }
        };
        match opened {
            Ok(ready) => Some(Ok(Box::new(ready))),
            Err(Halt::Refused(reason)) => Some(Err(reason)),
            Err(Halt::Cancelled) => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Halt {
    Cancelled,
    Refused(String),
}

fn opened(result: core::result::Result<Halting<Ready>, String>, name: &str) -> Halting<Ready> {
    let result = result.unwrap_or_else(|reason| Err(Halt::Refused(reason)));
    result.map_err(|halt| match halt {
        Halt::Cancelled => halt,
        Halt::Refused(reason) => Halt::Refused(format!("Escher cannot open {name}: {reason}.")),
    })
}

impl From<String> for Halt {
    fn from(reason: String) -> Self {
        Self::Refused(reason)
    }
}

impl From<&str> for Halt {
    fn from(reason: &str) -> Self {
        Self::Refused(reason.to_owned())
    }
}

type Halting<T> = core::result::Result<T, Halt>;

fn open(path: &Path, cancel: &Cancel) -> Halting<Ready> {
    check(cancel)?;
    let file = files::open(path)?;
    let metadata = file.metadata().map_err(|error| unreadable(&error))?;
    let real = path.canonicalize().map_err(|error| unreadable(&error))?;
    let project = escher_project::read(file).map_err(|error| explained(&error))?;
    let contents = Contents::of(&project, cancel)?;
    let file = ProjectFile {
        path: path.to_owned(),
        real,
        stamp: Stamp::from(&metadata),
    };
    Ok(Ready {
        origin: Origin::File(file),
        contents,
    })
}

fn check(cancel: &Cancel) -> Halting<()> {
    if cancel.is_cancelled() {
        Err(Halt::Cancelled)
    } else {
        Ok(())
    }
}

fn explained(error: &escher_project::Error) -> String {
    let source = error.source().and_then(|source| source.downcast_ref());
    match (error.kind(), source) {
        (ErrorKind::NewerVersion { .. }, _) => {
            "a newer Escher made it, and only a newer Escher can open it".to_owned()
        }
        (ErrorKind::NotProject, _) => "it is not a project of Escher".to_owned(),
        (ErrorKind::Read, Some(source)) => unreadable(source),
        (ErrorKind::Damaged, _) => "the file is damaged or incomplete".to_owned(),
        _ => reason(error, "cannot read project: "),
    }
}

impl Contents {
    fn at_start(signature: &str) -> core::result::Result<Self, String> {
        let signature = signature
            .parse()
            .map_err(|error: escher_signature::Error| error.to_string())?;
        let symmetry = Symmetry::build(signature)?;
        Ok(Self {
            symmetry,
            tiles: Tiles::Basic(None),
            known: None,
            searched: None,
            slots: Vec::new(),
            setup: Setup::default(),
            missing: None,
        })
    }

    fn of(project: &Project, cancel: &Cancel) -> Halting<Self> {
        let look = Look::try_from(project.look())?;
        let page = Page::try_from(project.page())?;
        let symmetry = built(project.symmetry())?;
        let slots = loaded(project.slots(), cancel)?;
        check(cancel)?;
        let Found {
            tiles,
            known,
            searched,
            missing,
        } = Found::of(project.tiles(), &symmetry)?;
        check(cancel)?;
        let (view, model) = (project.view(), project.model());
        let setup = Setup {
            look,
            view: drawable(&symmetry, view, model),
            model,
            page,
        };
        Ok(Self {
            symmetry,
            tiles,
            known,
            searched,
            slots,
            setup,
            missing,
        })
    }
}

fn built(stored: &escher_project::Symmetry) -> Halting<Symmetry> {
    let without_end = |reason: String| reason.trim_end_matches('.').to_owned();
    let symmetry = Symmetry::build(stored.signature().clone()).map_err(without_end)?;
    if symmetry.shape.values() == stored.shape() {
        return Ok(symmetry);
    }
    let shape = TileShape::with_values(stored.signature(), stored.shape());
    Ok(symmetry.reshaped(shape).map_err(without_end)?)
}

fn loaded(slots: &[escher_project::Slot], cancel: &Cancel) -> Halting<Vec<LoadedSlot>> {
    let mut decoded: Vec<Loaded> = Vec::new();
    let mut list = Vec::new();
    for slot in slots {
        let picture = match slot.picture() {
            None => None,
            Some(picture) => {
                check(cancel)?;
                let name = picture.name().to_owned();
                let same = |loaded: &&Loaded| Arc::ptr_eq(&loaded.file, picture.bytes());
                let loaded = if let Some(loaded) = decoded.iter().find(same) {
                    Loaded {
                        name,
                        ..loaded.clone()
                    }
                } else {
                    let shown = shortened(&name);
                    Loaded::from_file(name, Arc::clone(picture.bytes()))
                        .map_err(|reason| format!("its picture {shown} cannot be used: {reason}"))?
                };
                decoded.push(loaded.clone());
                Some(loaded)
            }
        };
        list.push(LoadedSlot {
            colour: slot.colour(),
            picture,
            placement: slot.placement(),
        });
    }
    Ok(list)
}

fn drawable(symmetry: &Symmetry, view: View, model: HyperbolicModel) -> View {
    let options = RenderOptions::builder(Fill::One(Colour::BLACK))
        .size(1, 1)
        .model(disk_for_a_ring(model))
        .view(view)
        .build();
    let drawn = options.and_then(|options| Renderer::new(&symmetry.domain, options));
    if drawn.is_ok() { view } else { View::HOME }
}

struct Found {
    tiles: Tiles,
    known: Option<(PolygonTiling, Arrangement)>,
    searched: Option<(ChoiceSearch, Choices)>,
    missing: Option<Missing>,
}

#[derive(Default)]
struct Match {
    found: Option<Colouring>,
    searched: Option<(ChoiceSearch, Choices)>,
}

impl Found {
    fn of(stored: &escher_project::Tiles, symmetry: &Symmetry) -> Halting<Self> {
        match stored {
            escher_project::Tiles::Colouring(colouring) => {
                let default = Self {
                    tiles: Tiles::Basic(None),
                    known: None,
                    searched: None,
                    missing: None,
                };
                let first = |list: &ColouringsOfIndex| list.list().first().cloned();
                let Match { found, searched } = match colouring {
                    TileColouring::One if symmetry.colouring.number() == 1 => return Ok(default),
                    TileColouring::Parity if symmetry.colouring.number() == 2 => {
                        return Ok(default);
                    }
                    TileColouring::One => matched(symmetry, None, 1, first),
                    TileColouring::Parity => matched(symmetry, None, 2, first),
                    TileColouring::Found(found) => {
                        let colours = found.id().colours();
                        let number = default_colours(colours).map(|_| colours);
                        stored_result(found, symmetry, None, within_limit(number, "colour")?)
                    }
                };
                let tiles = found.and_then(|found| chosen(None, &found).ok());
                Ok(Self {
                    missing: tiles.is_none().then_some(Missing::Colouring),
                    tiles: tiles.unwrap_or(Tiles::Basic(None)),
                    known: None,
                    searched,
                })
            }
            escher_project::Tiles::Polygons { marks, arrangement } => {
                let mut tilings = symmetry.tilings.iter();
                let tiling = tilings
                    .find(|tiling| tiling.marks() == *marks)
                    .ok_or("its symmetry has no such polygons")?;
                Self::polygons(tiling, arrangement, symmetry)
            }
        }
    }

    fn polygons(
        tiling: &PolygonTiling,
        stored: &StoredArrangement,
        symmetry: &Symmetry,
    ) -> Halting<Self> {
        let tiling = Arc::new(tiling.clone());
        let find = |stored: &FoundResult| -> Halting<_> {
            let number = within_limit(tiling.pictures_with(stored.id()), "picture")?;
            let Match { found, searched } = stored_result(stored, symmetry, Some(&tiling), number);
            let found = found.and_then(|found| {
                let arrangement = tiling.arrangement(found).and_then(Arrangement::chosen);
                arrangement.ok()
            });
            Ok((found, searched))
        };
        let default = || Arrangement::default_of(&tiling);
        let (arrangement, searched, missing) = match stored {
            StoredArrangement::Plain { kept: None } => (Arrangement::Plain(None), None, None),
            StoredArrangement::Default => (default(), None, None),
            StoredArrangement::Plain { kept: Some(kept) } => match find(kept)? {
                (Some(kept), searched) => (kept.in_plain_colours(), searched, None),
                (None, searched) => {
                    let missing = Some(Missing::KeptArrangement);
                    (Arrangement::Plain(None), searched, missing)
                }
            },
            StoredArrangement::Found(found) => match find(found)? {
                (Some(found), searched) => (found, searched, None),
                (None, searched) => (default(), searched, Some(Missing::Arrangement)),
            },
        };
        let known = match arrangement {
            Arrangement::Awaited => {
                let found = Arrangement::search(&tiling, SearchBudget::DEFAULT);
                Some((PolygonTiling::clone(&tiling), found))
            }
            Arrangement::Plain(_) | Arrangement::Missing(_) | Arrangement::Found { .. } => None,
        };
        Ok(Self {
            tiles: Tiles::Polygons {
                tiling,
                arrangement,
            },
            known,
            searched,
            missing,
        })
    }
}

fn within_limit(number: escher_scene::Result<u32>, part: &str) -> Halting<Option<u8>> {
    match number.map_err(|error| error.kind()) {
        Ok(number) => Ok(u8::try_from(number).ok()),
        Err(escher_scene::ErrorKind::TooFewDefaultColours { needed, available }) => {
            let needed = counted(needed, part);
            let reason = format!("its tiles need {needed}, more than {available}");
            Err(Halt::Refused(reason))
        }
        Err(_) => Ok(None),
    }
}

fn stored_result(
    stored: &FoundResult,
    symmetry: &Symmetry,
    tiling: Option<&Arc<PolygonTiling>>,
    number: Option<u8>,
) -> Match {
    let find = |list: &ColouringsOfIndex| find_by_table(list, stored.table()).cloned();
    number.map_or_else(Match::default, |number| {
        matched(symmetry, tiling, number, find)
    })
}

fn matched(
    symmetry: &Symmetry,
    tiling: Option<&Arc<PolygonTiling>>,
    number: u8,
    find: impl Fn(&ColouringsOfIndex) -> Option<Colouring>,
) -> Match {
    let search = ChoiceSearch {
        signature: symmetry.signature.clone(),
        domain: Arc::clone(&symmetry.domain),
        tiling: tiling.cloned(),
        number,
    };
    let choices = search.run(SearchBudget::DEFAULT);
    let found = match &choices {
        Choices::Listed(list) => find(list),
        Choices::Stopped(_) | Choices::Failed(_) => None,
    };
    Match {
        found,
        searched: Some((search, choices)),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use escher_domain::FundamentalDomain;
    use escher_group::SearchBudget;
    use escher_project::{
        FoundResult, Look, Page, PageShape, Picture, Project, Slot, StoredArrangement, Symmetry,
        TileColouring, Tiles,
    };
    use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View, encode_png};
    use escher_scene::colourings_with;
    use glam::DVec3;
    use rawzip::{CompressionMethod, ZipArchiveWriter};

    use super::{Cancel, Contents, Halt, Projects, Save, Source, caught};
    use crate::mailbox::Delivery;
    use crate::news::NewsSender;
    use crate::save::{Destination, Stop};
    use crate::threads::PATIENCE;

    pub(crate) fn contents(project: &Project) -> Result<Contents, String> {
        Contents::of(project, &Cancel::default()).map_err(|halt| match halt {
            Halt::Refused(reason) => reason,
            Halt::Cancelled => "cancelled".to_owned(),
        })
    }

    struct Parts {
        signature: &'static str,
        shape: Vec<f64>,
        tiles: Tiles,
        slots: Vec<Slot>,
        border: f64,
        view: View,
        samples: u32,
    }

    impl Parts {
        fn new() -> Self {
            Self {
                signature: "*642",
                shape: Vec::new(),
                tiles: Tiles::Colouring(TileColouring::Parity),
                slots: Vec::new(),
                border: 0.0,
                view: View::HOME,
                samples: 4,
            }
        }

        fn project(self) -> Project {
            let signature = self.signature.parse().expect("the signature is valid");
            Project::new(
                Symmetry::new(signature, self.shape).expect("the shape is valid"),
                self.tiles,
                self.slots,
                Look::new(self.border, Colour::BLACK, Colour::WHITE, Shading::Flat),
                self.view,
                HyperbolicModel::Disk,
                Page::new(PageShape::Window, 0, [1, 1], self.samples),
            )
            .expect("the parts fit together")
        }
    }

    pub(crate) fn project_of(signature: &'static str) -> Project {
        let parts = Parts::new();
        Parts { signature, ..parts }.project()
    }

    fn slot(name: &str, bytes: &Arc<[u8]>) -> Slot {
        let picture = Picture::new(name, Arc::clone(bytes)).expect("the bytes are a picture");
        Slot::new(Colour::BLACK, Some(picture), PicturePlacement::default())
    }

    fn png() -> Arc<[u8]> {
        let file = encode_png(30, 20, &[90; 1800]);
        file.expect("the picture is encoded").into()
    }

    fn refusal(parts: Parts) -> String {
        contents(&parts.project()).expect_err("the project is refused")
    }

    fn newer() -> Vec<u8> {
        let mut file = Vec::new();
        let mut archive = ZipArchiveWriter::new(&mut file);
        let entry = archive.new_file("project.json");
        let entry = entry.compression_method(CompressionMethod::STORE);
        let (mut entry, config) = entry.start().expect("the entry starts");
        let mut data = config.wrap(&mut entry);
        data.write_all(br#"{"format":"escher-project","version":1000}"#)
            .expect("the entry is written");
        let (_, descriptor) = data.finish().expect("the entry is complete");
        entry.finish(descriptor).expect("the entry ends");
        archive.finish().expect("the archive ends");
        file
    }

    fn folder(name: &str) -> PathBuf {
        let folder = format!("escher-project-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).expect("the folder is made");
        folder
    }

    #[test]
    fn values_outside_the_ranges_of_the_window_are_refused_with_the_reason() {
        let base = Parts::new;
        assert_eq!(
            refusal(Parts {
                border: 1.0,
                ..base()
            }),
            "the width of its border is out of range"
        );
        assert_eq!(
            refusal(Parts {
                samples: 0,
                ..base()
            }),
            "a setting of its export is out of range"
        );
        assert_eq!(
            refusal(Parts {
                tiles: Tiles::Polygons {
                    marks: [false; 3],
                    arrangement: StoredArrangement::Default,
                },
                ..base()
            }),
            "its symmetry has no such polygons"
        );
        let domain = FundamentalDomain::build(&"442".parse().expect("the signature is valid"));
        let domain = domain.expect("the signature has a domain");
        let found = colourings_with(&domain, 13, SearchBudget::DEFAULT).expect("the search runs");
        let found = found.list().first().expect("a colouring exists");
        assert_eq!(
            refusal(Parts {
                signature: "442",
                tiles: Tiles::Colouring(TileColouring::Found(FoundResult::new(found))),
                ..base()
            }),
            "its tiles need 13 colours, more than 12"
        );
        let mut damaged = png().to_vec();
        damaged.truncate(60);
        let reason = refusal(Parts {
            slots: vec![slot("fish\n.png", &damaged.into())],
            ..base()
        });
        let start = "its picture fish?.png cannot be used: ";
        assert!(reason.starts_with(start), "{reason}");
        assert!(!reason.ends_with('.'), "{reason}");
        assert!(contents(&base().project()).is_ok());
    }

    #[test]
    fn exact_shape_returns_and_a_view_that_cannot_be_drawn_becomes_the_home_view() {
        let elsewhere = DVec3::new(3.0, 0.0, 1.0);
        let parts = Parts {
            signature: "*2222",
            shape: vec![1.234_567_890_123],
            tiles: Tiles::Colouring(TileColouring::One),
            ..Parts::new()
        };
        let opened = contents(&parts.project()).expect("the project opens");
        assert_eq!(opened.symmetry.shape.values(), [1.234_567_890_123]);
        let parts = Parts {
            view: View::new(elsewhere, 0.5, 1.0).expect("the view is valid"),
            ..Parts::new()
        };
        let opened = contents(&parts.project()).expect("the project opens");
        assert_eq!(opened.setup.view, View::HOME);
    }

    #[test]
    fn slots_with_the_same_file_share_it_and_keep_their_own_names() {
        let file = png();
        let long = format!("b\n{}.png", "c".repeat(500));
        let parts = Parts {
            slots: vec![slot("a.png", &file), slot(&long, &file)],
            ..Parts::new()
        };
        let opened = contents(&parts.project()).expect("the project opens");
        let pictures = opened.slots.iter().filter_map(|slot| slot.picture.as_ref());
        let names = pictures.clone().map(|picture| &*picture.name);
        assert_eq!(names.collect::<Vec<_>>(), ["a.png", &*long]);
        assert!(
            pictures
                .into_iter()
                .all(|picture| Arc::ptr_eq(&picture.file, &file))
        );
    }

    #[test]
    fn file_that_is_no_project_is_refused_by_name() {
        let folder = folder("refused");
        std::fs::write(folder.join("note.escher"), "a note").expect("the file is written");
        std::fs::write(folder.join("newer.escher"), newer()).expect("the file is written");
        for (name, reason) in [
            (
                "newer.escher",
                "a newer Escher made it, and only a newer Escher can open it",
            ),
            ("note.escher", "it is not a project of Escher"),
            ("absent.escher", "there is no such file"),
        ] {
            let source = Source::File(folder.join(name));
            let opened = source.open(&Cancel::default());
            let refused = opened
                .expect("nothing was cancelled")
                .expect_err("it is refused");
            assert_eq!(refused, format!("Escher cannot open {name}: {reason}."));
        }
        let source = Source::File(folder.clone());
        assert!(
            source
                .open(&Cancel::default())
                .is_some_and(|opened| opened.is_err())
        );
        std::fs::remove_dir_all(folder).expect("the folder is removed");
    }

    #[test]
    fn cancelled_work_opens_nothing_and_leaves_the_old_file() {
        let cancel = Cancel::default();
        cancel.cancel();
        let project = Parts::new().project();
        assert_eq!(Contents::of(&project, &cancel).err(), Some(Halt::Cancelled));
        assert!(Source::File(PathBuf::new()).open(&cancel).is_none());
        let folder = folder("cancelled");
        let path = folder.join("a.escher");
        std::fs::write(&path, "old").expect("the file is written");
        let save = Save {
            project,
            destination: Destination::chosen_in_dialog(&path, "escher"),
            cancel,
        };
        assert_eq!(save.run().result, Err(Stop::Cancelled));
        let entries = std::fs::read_dir(&folder).expect("the folder is read");
        assert_eq!(entries.count(), 1);
        assert_eq!(std::fs::read(&path).expect("the file exists"), b"old");
        std::fs::remove_dir_all(folder).expect("the folder is removed");
    }

    #[test]
    fn closing_waits_for_the_end_of_a_save() {
        let folder = folder("closing");
        let path = folder.join("a.escher");
        let sender = NewsSender::new(|| ());
        let projects = Projects::start(sender).expect("the thread starts");
        projects.save(Parts::new().project(), Destination::unagreed(path.clone()));
        projects.end();
        let file = std::fs::File::open(&path).expect("the file is complete");
        let read = escher_project::read(file).expect("the file is a project");
        assert_eq!(read, Parts::new().project());
        std::fs::remove_dir_all(folder).expect("the folder is removed");
    }

    #[test]
    fn panic_in_a_job_becomes_a_reason() {
        let reason = caught(|| "none".parse::<u8>().expect("the job panics"));
        assert_eq!(
            reason,
            Err("an internal error of Escher occurred".to_owned())
        );
        assert_eq!(caught(|| 7), Ok(7));
    }

    #[test]
    fn closing_waits_until_an_abandoned_save_has_removed_its_file() {
        let folder = folder("abandoned");
        let sender = NewsSender::new(|| ());
        let projects = Projects::start(sender).expect("the thread starts");
        let destination = Destination::unagreed(folder.join("a.escher"));
        projects.save(Parts::new().project(), destination);
        projects.abandon_save();
        projects.end();
        projects.wait_until(Instant::now() + PATIENCE);
        assert_eq!(projects.ended.wait(Some(Duration::ZERO)), Delivery::Closed);
        let entries = std::fs::read_dir(&folder).expect("the folder is read");
        let names = entries.map(|entry| entry.expect("the entry is read").file_name());
        assert!(names.into_iter().all(|name| name == "a.escher"));
        std::fs::remove_dir_all(folder).expect("the folder is removed");
    }

    #[test]
    fn closing_leaves_an_abandoned_save_that_does_not_end() {
        let (release, blocked) = std::sync::mpsc::channel::<()>();
        let blocked = std::sync::Mutex::new(blocked);
        let sender = NewsSender::new(move || {
            let blocked = blocked.lock().expect("no test panicked");
            blocked.recv().expect("the test releases the thread");
        });
        let projects = Projects::start(sender).expect("the thread starts");
        projects.open(Source::Start("*642"));
        let path = std::env::temp_dir().join("absent/never.escher");
        projects.save(Parts::new().project(), Destination::unagreed(path));
        projects.abandon_save();
        projects.end();
        projects.wait_until(Instant::now());
        assert_eq!(projects.ended.wait(Some(Duration::ZERO)), Delivery::Quiet);
        release.send(()).expect("the thread still waits");
        assert_eq!(projects.ended.wait(Some(PATIENCE)), Delivery::Closed);
    }

    #[test]
    fn second_opening_withdraws_the_first() {
        let sender = NewsSender::new(|| ());
        let projects = Projects::start(sender.clone()).expect("the thread starts");
        projects.open(Source::Start("*732"));
        projects.open(Source::Start("*642"));
        let start = Instant::now();
        let opened = loop {
            assert!(start.elapsed() < PATIENCE, "nothing was opened");
            match sender.take().opened {
                Some(opened) if !opened.cancel.is_cancelled() => break opened,
                _ => std::thread::sleep(Duration::from_millis(1)),
            }
        };
        let ready = opened.result.expect("the symmetry is supported");
        assert_eq!(ready.contents.symmetry.signature.to_string(), "*642");
    }
}
