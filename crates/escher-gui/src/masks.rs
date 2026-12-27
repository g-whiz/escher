use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use escher_render::{Mask, Masks, WholeFaceFill, encode_png};
use rayon::ThreadPool;

use crate::files::{readable, shown_name};
use crate::painter::draw_rows;
use crate::save::{
    Agreement, Destination, Part, PathKind, Stop, Target, names_a_folder, not_saved, question,
    saved_in,
};
use crate::slots::letter;
use crate::symmetry::{Symmetry, explained};
use crate::threads::Cancel;
use crate::tiles::Tiles;

#[derive(Debug)]
pub(crate) struct MaskRequest {
    pub(crate) symmetry: Arc<Symmetry>,
    pub(crate) tiles: Tiles,
    pub(crate) count: usize,
    pub(crate) displaced: Vec<usize>,
}

#[derive(Debug)]
pub(crate) struct MaskExport {
    pub(crate) request: MaskRequest,
    pub(crate) side: u32,
    pub(crate) files: MaskFiles,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MaskFiles {
    pub(crate) path: PathBuf,
    pub(crate) agreed: Vec<Taken>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Taken {
    path: PathBuf,
    file: PathBuf,
}

#[derive(Debug)]
pub(crate) struct ExportedMasks {
    pub(crate) written: Vec<PathBuf>,
    pub(crate) displaced: Vec<usize>,
    pub(crate) result: Result<(), MaskStop>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MaskStop {
    Cancelled,
    Exists(MaskFiles),
    Failed(String),
}

#[derive(Debug)]
pub(crate) enum MaskSet {
    Tiles(Masks),
    Polygons(WholeFaceFill),
}

impl MaskSet {
    pub(crate) fn mask(&self, slot: u32, side: u32) -> escher_render::Result<Mask> {
        match self {
            Self::Tiles(masks) => masks.mask(slot, side, side),
            Self::Polygons(polygons) => polygons.picture_mask(slot, side, side),
        }
    }
}

impl MaskFiles {
    pub(crate) fn unagreed(path: PathBuf) -> Self {
        Self {
            path,
            agreed: Vec::new(),
        }
    }

    fn destinations(&self, count: usize) -> Result<Vec<Destination>, MaskStop> {
        let names = (0..count).map(|slot| named(&self.path, slot));
        let names: Option<Vec<_>> = names.collect();
        let names = names.ok_or_else(|| {
            MaskStop::Failed(not_saved(&self.path, "the path does not name a file"))
        })?;
        let agreed = |path: &Path| self.agreed.iter().find(|taken| taken.path == path);
        Ok(names
            .into_iter()
            .map(|path| Destination {
                agreement: agreed(&path)
                    .map_or(Agreement::None, |taken| Agreement::File(taken.file.clone())),
                path,
            })
            .collect())
    }

    fn survey(
        &self,
        destinations: &[Destination],
        look: impl Fn(usize, &Destination) -> Result<Target, Stop>,
    ) -> Result<Vec<Target>, MaskStop> {
        let mut targets: Vec<Target> = Vec::new();
        let mut is_agreed = true;
        for (index, destination) in destinations.iter().enumerate() {
            let target = match look(index, destination) {
                Ok(target) => target,
                Err(Stop::Exists(file)) => {
                    is_agreed = false;
                    Target::Existing(file)
                }
                Err(Stop::Failed(reason)) => {
                    return Err(MaskStop::Failed(not_saved(&destination.path, &reason)));
                }
                Err(Stop::Cancelled) => return Err(MaskStop::Cancelled),
            };
            let mut earlier = targets.iter().zip(destinations);
            if let Some((_, other)) = earlier.find(|(earlier, _)| earlier.path() == target.path()) {
                let other = shown_name(&other.path);
                let reason = format!("it leads to the same file as {other}");
                return Err(MaskStop::Failed(not_saved(&destination.path, &reason)));
            }
            targets.push(target);
        }
        if is_agreed {
            return Ok(targets);
        }
        let taken = destinations.iter().zip(targets);
        Err(MaskStop::Exists(Self {
            path: self.path.clone(),
            agreed: taken
                .filter_map(|(destination, target)| match target {
                    Target::Existing(file) => Some(Taken {
                        path: destination.path.clone(),
                        file,
                    }),
                    Target::New(_) => None,
                })
                .collect(),
        }))
    }

    fn confirm(&self, destinations: &[Destination], targets: &[Target]) -> Result<(), MaskStop> {
        self.survey(destinations, |index, destination| {
            destination.confirm(&targets[index])
        })
        .map(drop)
    }

    fn save(
        &self,
        destinations: &[Destination],
        targets: &[Target],
        masks: &[Vec<u8>],
        is_cancelled: impl Fn() -> bool,
        written: &mut Vec<PathBuf>,
    ) -> Result<(), MaskStop> {
        for ((destination, target), mask) in destinations.iter().zip(targets).zip(masks) {
            let write = |part: &mut Part<'_>| part.write_all(mask);
            let path = &destination.path;
            match destination.save(target, write, &is_cancelled) {
                Ok(_) => written.push(path.clone()),
                Err(Stop::Cancelled) => return Err(MaskStop::Cancelled),
                Err(Stop::Exists(_)) => {
                    if written.is_empty() {
                        self.confirm(destinations, targets)?;
                    }
                    let reason = "a file with this name has appeared in the meantime";
                    return Err(MaskStop::Failed(not_saved(path, reason)));
                }
                Err(Stop::Failed(reason)) => {
                    return Err(MaskStop::Failed(not_saved(path, &reason)));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn question(&self) -> String {
        if let [Taken { path, file }] = self.agreed.as_slice() {
            return question(&shown_name(path), PathKind::of(path), file);
        }
        let files = self.agreed.iter().map(|Taken { path, file }| {
            let name = shown_name(path);
            match PathKind::of(path) {
                PathKind::Link => format!("{name} (a link to {})", readable(file.as_os_str())),
                PathKind::File => name,
            }
        });
        format!(
            "{} exist already. Replace them?",
            joined(&files.collect::<Vec<_>>())
        )
    }
}

impl MaskExport {
    pub(crate) fn run(
        &self,
        pool: &ThreadPool,
        cancel: &Cancel,
        progress: impl Fn(u32),
    ) -> ExportedMasks {
        let mut written = Vec::new();
        let result = self.write(pool, cancel, progress, &mut written);
        ExportedMasks {
            written,
            displaced: self.request.displaced.clone(),
            result,
        }
    }

    fn write(
        &self,
        pool: &ThreadPool,
        cancel: &Cancel,
        progress: impl Fn(u32),
        written: &mut Vec<PathBuf>,
    ) -> Result<(), MaskStop> {
        let is_cancelled = || cancel.is_cancelled();
        let files = &self.files;
        let destinations = files.destinations(self.request.count)?;
        let targets = files.survey(&destinations, |_, destination| destination.check())?;
        let masks = self.draw(pool, is_cancelled, progress)?;
        files.confirm(&destinations, &targets)?;
        files.save(&destinations, &targets, &masks, is_cancelled, written)
    }

    fn draw(
        &self,
        pool: &ThreadPool,
        is_cancelled: impl Fn() -> bool + Sync,
        progress: impl Fn(u32),
    ) -> Result<Vec<Vec<u8>>, MaskStop> {
        let MaskRequest {
            symmetry,
            tiles,
            count,
            ..
        } = &self.request;
        let cannot =
            |reason: String| MaskStop::Failed(format!("Escher cannot draw the masks: {reason}."));
        let failed = |error: escher_render::Error| cannot(explained(&error));
        let set = tiles.masks(symmetry).map_err(cannot)?;
        let side = usize::try_from(self.side).unwrap_or(usize::MAX);
        let mut pixels = vec![0; 3 * side * side];
        let mut masks = Vec::with_capacity(*count);
        for (slot, _) in (0..).zip(0..*count) {
            let mask = set.mask(slot, self.side).map_err(failed)?;
            draw_rows(
                pool,
                |row, band| mask.render_rows(row, band),
                self.side,
                &mut pixels,
                &is_cancelled,
                || {},
            )
            .map_err(|error| error.map_or(MaskStop::Cancelled, failed))?;
            masks.push(encode_png(self.side, self.side, &pixels).map_err(failed)?);
            if is_cancelled() {
                return Err(MaskStop::Cancelled);
            }
            progress(slot + 1);
        }
        Ok(masks)
    }
}

impl ExportedMasks {
    pub(crate) fn message(&self) -> String {
        let written: Vec<_> = self.written.iter().map(|path| shown_name(path)).collect();
        let verb = if written.len() == 1 { "was" } else { "were" };
        let already = if written.is_empty() {
            "No mask was written.".to_owned()
        } else {
            format!("{} {verb} written.", joined(&written))
        };
        let outcome = match &self.result {
            Ok(()) => {
                let first = self.written.first().map_or(Path::new(""), PathBuf::as_path);
                saved_in(&joined(&written), first)
            }
            Err(MaskStop::Cancelled) => format!("Export cancelled. {already}"),
            Err(MaskStop::Exists(files)) => return files.question(),
            Err(MaskStop::Failed(problem)) => format!("{problem} {already}"),
        };
        match self.advice() {
            Some(advice) => format!("{outcome} {advice}"),
            None => outcome,
        }
    }

    fn advice(&self) -> Option<String> {
        let displaced = self.displaced.iter().copied();
        let letters: Vec<_> = displaced
            .filter(|&slot| slot < self.written.len())
            .map(letter)
            .collect();
        let tiles = joined(&letters);
        match letters.len() {
            0 => None,
            1 => Some(format!(
                "Choose Reset for tile {tiles}, because its picture was moved, scaled, or turned."
            )),
            _ => Some(format!(
                "Choose Reset for the tiles {tiles}, because their pictures were moved, scaled, or turned."
            )),
        }
    }
}

fn named(path: &Path, slot: usize) -> Option<PathBuf> {
    if names_a_folder(path) {
        return None;
    }
    let mut name = path.file_stem()?.to_os_string();
    name.push("-");
    name.push(letter(slot));
    if let Some(extension) = path.extension() {
        name.push(".");
        name.push(extension);
    }
    Some(path.with_file_name(name))
}

fn joined(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [name] => name.clone(),
        [first, second] => format!("{first} and {second}"),
        [first @ .., last] => format!("{}, and {last}", first.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use escher_group::SearchBudget;
    use escher_reference::link_file;
    use escher_render::{Image, Paint, PicturePlacement, RenderOptions, Renderer};
    use escher_scene::{PolygonTiling, whole_face};
    use glam::DVec2;
    use rayon::{ThreadPool, ThreadPoolBuilder};

    use super::{
        ExportedMasks, MaskExport, MaskFiles, MaskRequest, MaskSet, MaskStop, Taken, joined, named,
    };
    use crate::files::readable;
    use crate::fit::{Fits, fitted};
    use crate::gallery::entries;
    use crate::slots::Pictures;
    use crate::symmetry::Symmetry;
    use crate::threads::Cancel;
    use crate::tiles::{Arrangement, Spread, Tiles};

    const SIDE: u32 = 256;

    struct Folder(PathBuf);

    fn arranged(tiling: &PolygonTiling, pictures: u32) -> Option<[Arrangement; 2]> {
        let found = tiling.arrangements(pictures, SearchBudget::DEFAULT).ok()?;
        let found = tiling.arrangement(found.list().first()?.clone());
        let found = Arc::new(found.expect("it is valid"));
        let spreads = [Spread::arranged(Arc::clone(&found)), Spread::upright(found)];
        Some(spreads.map(Arrangement::Found))
    }

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("escher-masks-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            std::fs::create_dir_all(&folder).expect("the folder is made");
            Self(folder.canonicalize().expect("the folder exists"))
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }

        fn put(&self, name: &str) -> PathBuf {
            let path = self.path(name);
            std::fs::write(&path, "old").expect("the file is written");
            path
        }

        fn state(&self) -> String {
            let entries = std::fs::read_dir(&self.0).expect("the folder is read");
            let names: BTreeSet<_> = entries
                .map(|entry| entry.expect("the entry is read").path())
                .map(|path| {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let name = name.trim_start_matches("mask-").replace(".png", "");
                    let old = std::fs::read(&path).is_ok_and(|content| content == b"old");
                    if old { format!("{name} old") } else { name }
                })
                .collect();
            names.into_iter().collect::<Vec<_>>().join(", ")
        }

        fn export(&self, agreed: Vec<Taken>) -> MaskExport {
            let symmetry = built("*642");
            let mut tilings = symmetry.tilings.iter();
            let tiling = tilings.find(|tiling| tiling.to_string() == "{4,6}");
            let tiling = tiling.expect("the squares are offered");
            let tiles = Tiles::Polygons {
                arrangement: arranged(tiling, 3)
                    .map(|[arranged, _]| arranged)
                    .expect("the squares take three pictures"),
                tiling: Arc::new(tiling.clone()),
            };
            MaskExport {
                request: MaskRequest {
                    symmetry: Arc::new(symmetry),
                    tiles,
                    count: 3,
                    displaced: vec![0, 2],
                },
                side: 16,
                files: MaskFiles {
                    path: self.path("mask.png"),
                    agreed,
                },
            }
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).expect("the folder is removed");
        }
    }

    fn built(text: &str) -> Symmetry {
        let signature = text.parse().expect("the signature is valid");
        Symmetry::build(signature).expect("the signature is supported")
    }

    fn pool() -> ThreadPool {
        let pool = ThreadPoolBuilder::new().num_threads(2).build();
        pool.expect("the threads start")
    }

    fn run(export: &MaskExport, progress: impl Fn(u32)) -> ExportedMasks {
        export.run(&pool(), &Cancel::default(), progress)
    }

    #[test]
    fn mask_gets_the_letter_of_its_slot_before_the_extension() {
        for (path, names) in [
            ("/tmp/mask.png", ["/tmp/mask-A.png", "/tmp/mask-B.png"]),
            ("a.b.png", ["a.b-A.png", "a.b-B.png"]),
            ("/tmp/mask", ["/tmp/mask-A", "/tmp/mask-B"]),
        ] {
            let found = [0, 1].map(|slot| named(Path::new(path), slot));
            assert_eq!(found, names.map(|name| Some(PathBuf::from(name))));
        }
        for path in ["/", "/tmp/..", "/tmp/masks/"] {
            assert_eq!(named(Path::new(path), 0), None, "{path}");
        }
    }

    #[test]
    fn export_writes_every_mask_and_counts_them() {
        let folder = Folder::new("all");
        let export = folder.export(Vec::new());
        let counted = Cell::new(Vec::new());
        let exported = run(&export, |done| {
            assert_eq!(folder.state(), "");
            let mut all = counted.take();
            all.push(done);
            counted.set(all);
        });
        assert_eq!(exported.result, Ok(()));
        assert_eq!(counted.take(), [1, 2, 3]);
        assert_eq!(folder.state(), "A, B, C");
        assert_eq!(
            exported.message(),
            format!(
                "Saved mask-A.png, mask-B.png, and mask-C.png in the folder {}. Choose Reset for the tiles A and C, because their pictures were moved, scaled, or turned.",
                readable(folder.0.as_os_str())
            )
        );
        for path in &exported.written {
            let file = std::fs::File::open(path).expect("the file exists");
            let mask = Image::decode_png(file).expect("the file is a picture");
            assert_eq!([mask.width(), mask.height()], [16, 16]);
        }
    }

    #[test]
    fn one_question_names_every_file_and_agrees_to_exactly_these() {
        let folder = Folder::new("question");
        folder.put("mask-A.png");
        folder.put("mask-C.png");
        let asked = |export: &MaskExport| {
            let exported = run(export, |_| {});
            assert_eq!(exported.written, Vec::<PathBuf>::new());
            let text = exported.message();
            match exported.result {
                Err(MaskStop::Exists(files)) => (text, files.agreed),
                other => panic!("no question is asked: {other:?}"),
            }
        };
        let (text, agreed) = asked(&folder.export(Vec::new()));
        assert_eq!(
            text,
            "mask-A.png and mask-C.png exist already. Replace them?"
        );
        assert_eq!(folder.state(), "A old, C old");
        folder.put("mask-B.png");
        let (text, all) = asked(&folder.export(agreed.clone()));
        assert_eq!(
            text,
            "mask-A.png, mask-B.png, and mask-C.png exist already. Replace them?"
        );
        assert_eq!(folder.state(), "A old, B old, C old");
        std::fs::remove_file(folder.path("mask-B.png")).expect("the file is removed");
        let late = run(&folder.export(agreed), |done| {
            if done == 3 {
                folder.put("mask-B.png");
            }
        });
        assert_eq!(late.written, Vec::<PathBuf>::new());
        let text = late.message();
        assert!(text.starts_with("mask-A.png, mask-B.png, and"), "{text}");
        assert_eq!(folder.state(), "A old, B old, C old");
        let exported = run(&folder.export(all), |_| {});
        assert_eq!(exported.result, Ok(()));
        assert_eq!(folder.state(), "A, B, C");
        std::fs::remove_file(folder.path("mask-A.png")).expect("the file is removed");
        std::fs::remove_file(folder.path("mask-C.png")).expect("the file is removed");
        let (text, _) = asked(&folder.export(Vec::new()));
        assert_eq!(text, "mask-B.png exists already. Replace it?");
    }

    #[test]
    fn question_names_the_files_behind_links_and_two_masks_never_share_a_file() {
        let folder = Folder::new("links");
        let real = folder.put("real");
        folder.put("mask-A.png");
        link_file(&real, &folder.path("mask-B.png"));
        let exported = run(&folder.export(Vec::new()), |_| {});
        assert_eq!(
            exported.message(),
            format!(
                "mask-A.png and mask-B.png (a link to {}) exist already. Replace them?",
                readable(real.as_os_str())
            )
        );
        link_file(&real, &folder.path("mask-C.png"));
        let exported = run(&folder.export(Vec::new()), |_| panic!("a mask is drawn"));
        assert_eq!(
            exported.message(),
            "Escher cannot save mask-C.png: it leads to the same file as mask-B.png. No mask was written."
        );
    }

    #[test]
    fn cancel_or_failure_before_the_writing_changes_no_file() {
        let folder = Folder::new("early");
        let export = folder.export(Vec::new());
        let cancel = Cancel::default();
        let exported = export.run(&pool(), &cancel, |done| {
            assert_eq!(done, 1);
            cancel.cancel();
        });
        assert_eq!(exported.message(), "Export cancelled. No mask was written.");
        assert_eq!(folder.state(), "");
        for (slot, name) in ["mask-A.png", "mask-B.png", "mask-C.png"]
            .into_iter()
            .enumerate()
        {
            let path = folder.path(name);
            let late = run(&export, |done| {
                if usize::try_from(done) == Ok(slot + 1) {
                    std::fs::create_dir(&path).expect("the folder is made");
                }
            });
            let early = run(&export, |_| panic!("a mask is drawn"));
            let expected = format!(
                "Escher cannot save {name}: there is a folder with this name. No mask was written."
            );
            assert_eq!([late.message(), early.message()], [&*expected; 2]);
            std::fs::remove_dir(&path).expect("the folder is removed");
            assert_eq!(folder.state(), "");
        }
        let mut lost = folder.export(Vec::new());
        lost.files.path = folder.path("absent/mask.png");
        assert_eq!(
            run(&lost, |_| panic!("a mask is drawn")).message(),
            "Escher cannot save mask-A.png: there is no such folder. No mask was written."
        );
        lost.files.path = Path::new(&readable(folder.0.as_os_str())).join("absent/");
        let result = run(&lost, |_| panic!("a mask is drawn")).result;
        assert!(matches!(result, Err(MaskStop::Failed(_))));
    }

    fn interrupted(
        folder: &Folder,
        at: usize,
        agreed: Vec<Taken>,
        meanwhile: impl Fn(&Path) -> bool,
    ) -> ExportedMasks {
        let MaskExport { request, files, .. } = folder.export(agreed);
        let destinations = files.destinations(3).expect("the path names a file");
        let targets = files
            .survey(&destinations, |_, destination| destination.check())
            .expect("every file may be written");
        let stops = Cell::new(None);
        let mut written = Vec::new();
        let interrupt = || {
            let earlier = &destinations[..at];
            let reached = folder.state().contains(".part")
                && earlier.iter().all(|destination| destination.path.is_file());
            if reached && stops.get().is_none() {
                stops.set(Some(meanwhile(&destinations[at].path)));
            }
            stops.get() == Some(true)
        };
        let masks = [vec![1], vec![2], vec![3]];
        let result = files.save(&destinations, &targets, &masks, interrupt, &mut written);
        ExportedMasks {
            written,
            displaced: request.displaced,
            result,
        }
    }

    #[test]
    fn stop_between_two_files_names_the_masks_that_were_written() {
        let advice = "Choose Reset for tile A, because its picture was moved, scaled, or turned.";
        let written = [
            ("A", "No mask was written.".to_owned(), ["", "A"]),
            (
                "B",
                format!("mask-A.png was written. {advice}"),
                ["A", "A, B"],
            ),
            (
                "C",
                format!("mask-A.png and mask-B.png were written. {advice}"),
                ["A, B", "A, B, C"],
            ),
        ];
        for (at, (name, already, [state, with_folder])) in written.into_iter().enumerate() {
            let folder = Folder::new("cancelled-between");
            let cancelled = interrupted(&folder, at, Vec::new(), |_| true);
            assert_eq!(cancelled.result, Err(MaskStop::Cancelled));
            assert_eq!(cancelled.message(), format!("Export cancelled. {already}"));
            assert_eq!(folder.state(), state);
            drop(folder);
            let folder = Folder::new("failed-between");
            let failed = interrupted(&folder, at, Vec::new(), |path| {
                std::fs::create_dir(path).expect("the folder is made");
                false
            });
            assert!(matches!(failed.result, Err(MaskStop::Failed(_))));
            assert_eq!(
                failed.message(),
                format!(
                    "Escher cannot save mask-{name}.png: there is a folder with this name. {already}"
                )
            );
            assert_eq!(folder.state(), with_folder);
        }
    }

    #[test]
    fn file_that_appears_between_two_masks_is_never_replaced() {
        for (at, state) in ["A old", "A, B old", "A, B, C old"].into_iter().enumerate() {
            let folder = Folder::new("appears-between");
            let exported = interrupted(&folder, at, Vec::new(), |path| {
                std::fs::write(path, "old").expect("the file is written");
                false
            });
            assert_eq!(folder.state(), state);
            let asks = matches!(exported.result, Err(MaskStop::Exists(_)));
            assert_eq!(asks, at == 0, "{exported:?}");
            if at == 2 {
                assert_eq!(
                    exported.message(),
                    "Escher cannot save mask-C.png: a file with this name has appeared in the meantime. mask-A.png and mask-B.png were written. Choose Reset for tile A, because its picture was moved, scaled, or turned."
                );
            }
        }
    }

    #[test]
    fn question_during_the_first_mask_keeps_the_earlier_agreements() {
        let folder = Folder::new("late-question");
        let agreed = Taken {
            path: folder.path("mask-C.png"),
            file: folder.put("mask-C.png"),
        };
        let asked = interrupted(&folder, 0, vec![agreed], |_| {
            folder.put("mask-A.png");
            folder.put("mask-B.png");
            false
        });
        assert_eq!(asked.written, Vec::<PathBuf>::new());
        assert_eq!(
            asked.message(),
            "mask-A.png, mask-B.png, and mask-C.png exist already. Replace them?"
        );
        assert_eq!(folder.state(), "A old, B old, C old");
        let Err(MaskStop::Exists(files)) = asked.result else {
            panic!("no question is asked");
        };
        let exported = run(&folder.export(files.agreed), |_| {});
        assert_eq!(exported.result, Ok(()));
        assert_eq!(folder.state(), "A, B, C");
    }

    #[test]
    fn advice_names_the_only_moved_picture() {
        let folder = Folder::new("one-moved");
        let mut export = folder.export(Vec::new());
        for (displaced, advice) in [
            (
                vec![1],
                " Choose Reset for tile B, because its picture was moved, scaled, or turned.",
            ),
            (Vec::new(), ""),
        ] {
            export.request.displaced = displaced;
            let exported = run(&export, |_| {});
            assert_eq!(
                exported.message(),
                format!(
                    "Saved mask-A.png, mask-B.png, and mask-C.png in the folder {}.{advice}",
                    readable(folder.0.as_os_str())
                )
            );
            for path in exported.written {
                std::fs::remove_file(path).expect("the mask is removed");
            }
        }
    }

    fn pixels(set: &MaskSet, slot: u32) -> Vec<[u8; 3]> {
        let mask = set.mask(slot, SIDE).expect("the mask exists");
        let count = usize::try_from(3 * SIDE * SIDE).expect("the mask is small");
        let mut pixels = vec![0; count];
        mask.render_rows(0, &mut pixels)
            .expect("the band is the mask");
        pixels.as_chunks::<3>().0.to_vec()
    }

    fn row_reader(set: &MaskSet, slot: u32) -> impl FnMut(DVec2) -> [u8; 3] {
        let mask = set.mask(slot, SIDE).expect("the mask exists");
        let mut rows = BTreeMap::new();
        move |point| {
            let below = |place: f64| {
                let whole = (0..SIDE).rfind(|&pixel| f64::from(pixel) <= place);
                whole.unwrap_or(0)
            };
            let row = rows.entry(below(point.y)).or_insert_with_key(|&row| {
                let count = usize::try_from(3 * SIDE).expect("the mask is small");
                let mut pixels = vec![0; count];
                mask.render_rows(row, &mut pixels)
                    .expect("the row is in the mask");
                pixels.as_chunks::<3>().0.to_vec()
            });
            row[usize::try_from(below(point.x)).expect("the mask is small")]
        }
    }

    fn check_edges(name: &str, mut at: impl FnMut(DVec2) -> [u8; 3], outline: &[DVec2]) {
        let depth = f64::from(SIDE) / 64.0;
        let corners: Vec<_> = outline
            .iter()
            .map(|corner| (corner + 0.5) * f64::from(SIDE))
            .collect();
        let count = u32::try_from(corners.len()).expect("a polygon has few corners");
        let middle = corners.iter().sum::<DVec2>() / f64::from(count);
        for (index, &start) in corners.iter().enumerate() {
            let end = corners[(index + 1) % corners.len()];
            let across = (end - start).perp().normalize();
            let inward = across * across.dot(middle - start).signum();
            for fraction in [0.3, 0.7] {
                let place = start.lerp(end, fraction);
                let seen =
                    [-1.5, depth / 2.0, depth + 2.0].map(|distance| at(place + distance * inward));
                assert_eq!(seen[0], [0; 3], "{name}: outside at {place}");
                assert!(
                    seen[1] != [255; 3] && seen[1] != [0; 3],
                    "{name}: no border at {place}"
                );
                assert_eq!(seen[2], [255; 3], "{name}: inside at {place}");
            }
        }
    }

    fn offered() -> Vec<(Arc<Symmetry>, Tiles)> {
        let signatures: BTreeSet<_> = entries().map(|entry| entry.signature).collect();
        let mut offered = Vec::new();
        for signature in signatures {
            let symmetry = Arc::new(built(signature));
            offered.push((Arc::clone(&symmetry), Tiles::Basic(None)));
            for tiling in &symmetry.tilings {
                let numbers = tiling.picture_counts().into_iter();
                let first = numbers.take(4).find_map(|number| arranged(tiling, number));
                let first = first.into_iter().flatten();
                for arrangement in core::iter::once(Arrangement::Upright).chain(first) {
                    let tiles = Tiles::Polygons {
                        tiling: Arc::new(tiling.clone()),
                        arrangement,
                    };
                    offered.push((Arc::clone(&symmetry), tiles));
                }
            }
        }
        offered
    }

    const PARTS: usize = 3;

    fn check_part(part: usize) {
        let square = escher_render::encode_png(2, 2, &[90; 12]).expect("the picture is encoded");
        let square = Image::decode_png(square.as_slice()).expect("the picture is decoded");
        let (mut enlarged, mut several) = (0, 0);
        for (symmetry, tiles) in offered().into_iter().skip(part).step_by(PARTS) {
            let tiling = tiles.tiling().map(ToString::to_string);
            let name = format!("{} {tiling:?}", symmetry.signature);
            let Ok(set) = tiles.masks(&symmetry) else {
                assert!(tiling.is_none(), "{name}");
                assert_eq!(symmetry.pictures, Pictures::Refused, "{name}");
                continue;
            };
            let fits = Fits::of(&tiles);
            let placements: Vec<_> = (0..tiles.default_colours(&symmetry).len())
                .map(|slot| fitted(PicturePlacement::default(), fits.scale(slot, [2, 2])))
                .collect();
            let paints = placements.iter().map(|&placement| Paint::Placed {
                image: square.clone(),
                placement,
                backing: None,
            });
            let fill = tiles.fill(&symmetry, paints.collect()).expect(&name);
            let options = RenderOptions::builder(fill).size(8, 8).build();
            let options = options.expect("the options are valid");
            let renderer = Renderer::new(&symmetry.domain, options).expect(&name);
            several += usize::from(
                tiles
                    .tiling()
                    .is_some_and(|tiling| tiling.has_several_kinds()),
            );
            for (slot, placement) in (0..).zip(&placements) {
                let outline = renderer.picture_outline(slot, 2, 2).expect(&name);
                let shown = placement.inverse();
                let outline: Vec<_> = outline
                    .into_iter()
                    .map(|corner| shown.transform_point2(corner))
                    .collect();
                check_edges(&name, row_reader(&set, slot), &outline);
                if placement.scale() < 1.0 {
                    enlarged += 1;
                } else if let Some(tiling) = tiles.tiling() {
                    let face = whole_face(&symmetry.domain, tiling.marks()).expect(&name);
                    let mask = match tiles.spread() {
                        Some(Spread {
                            arrangement,
                            is_upright,
                        }) => {
                            let found = arrangement.colouring();
                            if *is_upright {
                                face.render_upright_mask_in(found, slot, SIDE, SIDE)
                            } else {
                                face.render_mask(found, slot, SIDE, SIDE)
                            }
                        }
                        None => face.render_upright_mask(slot, SIDE, SIDE),
                    };
                    let mask = mask.expect(&name);
                    assert!(pixels(&set, slot) == mask.as_chunks::<3>().0, "{name}");
                }
            }
        }
        println!("{several} tilings of several kinds, {enlarged} enlarged pictures");
        assert!(several > 10 && enlarged > 30, "{several} {enlarged}");
    }

    #[test]
    fn mask_shows_the_polygon_where_the_renderer_reads_the_picture() {
        check_part(0);
    }

    #[test]
    fn mask_shows_the_polygon_where_the_renderer_reads_the_picture_in_the_second_part() {
        check_part(1);
    }

    #[test]
    fn mask_shows_the_polygon_where_the_renderer_reads_the_picture_in_the_last_part() {
        check_part(2);
    }

    #[test]
    fn joined_lists_names_as_a_sentence_does() {
        let names = ["a", "b", "c"].map(str::to_owned);
        let texts = [0, 1, 2, 3].map(|count| joined(&names[..count]));
        assert_eq!(texts, ["", "a", "a and b", "a, b, and c"]);
    }
}
