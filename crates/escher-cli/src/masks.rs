use core::fmt::Display;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use escher_group::{Colouring, SearchBudget};
use escher_render::{Colour, Fill, Masks, RenderOptions, encode_png};
use escher_scene::{ArrangementChoice, Pictures, resolve_arrangement, whole_face};
use escher_signature::Signature;

use crate::args::MasksArgs;
use crate::render::{
    ARRANGEMENT_NEEDS_WYTHOFF, Task, build_domain, cannot_render, chosen_colouring,
    parse_signature, refuse_colouring, scene_error,
};

const NO_FILE: &str = "the output path names no file";

pub(crate) fn render_masks(args: &MasksArgs) -> anyhow::Result<()> {
    let signature = parse_signature(&args.tiling.signature)?;
    let task = Task::Masks(&signature);
    if let Some(marks) = args.tiling.wythoff {
        return render_face_mask(args, &signature, marks);
    }
    let names = MaskNames::new(&args.output).ok_or_else(|| cannot_render(task, NO_FILE))?;
    let domain = build_domain(task, &signature, &args.tiling.set)?;
    if args.tiling.arrangement.is_some() {
        return Err(cannot_render(task, ARRANGEMENT_NEEDS_WYTHOFF));
    }
    let chosen = chosen_colouring(&domain, task, args.tiling.colouring)?;
    let (width, height) = (args.tiling.size.width, args.tiling.size.height);
    check_size(task, width, height)?;
    let colouring = chosen
        .resolve(&domain, SearchBudget::DEFAULT)
        .map_err(|error| scene_error(task, error))?;
    let masks = Masks::new(&domain, &colouring).with_context(|| task.failed())?;
    for colour in 0..masks.count() {
        let pixels = masks
            .render(colour, width, height)
            .with_context(|| task.failed())?;
        let png = encode_png(width, height, &pixels).with_context(|| task.failed())?;
        std::fs::write(names.name(colour), png)
            .with_context(|| format!("cannot write the mask of colour {colour}"))?;
    }
    Ok(())
}

fn render_face_mask(
    args: &MasksArgs,
    signature: &Signature,
    marks: [bool; 3],
) -> anyhow::Result<()> {
    let task = Task::Masks(signature);
    let domain = build_domain(task, signature, &args.tiling.set)?;
    refuse_colouring(task, args.tiling.colouring)?;
    let choice = args
        .tiling
        .arrangement
        .unwrap_or(ArrangementChoice::Upright);
    let face = whole_face(&domain, marks).map_err(|error| scene_error(task, error))?;
    let pictures = Pictures::of_choice(&face, choice).map_err(|error| scene_error(task, error))?;
    let names = if pictures.count() == 1 {
        None
    } else {
        Some(MaskNames::new(&args.output).ok_or_else(|| cannot_render(task, NO_FILE))?)
    };
    let (width, height) = (args.tiling.size.width, args.tiling.size.height);
    check_size(task, width, height)?;
    let resolved = |id| {
        resolve_arrangement(&face, id, SearchBudget::DEFAULT)
            .map_err(|error| scene_error(task, error))
    };
    let shown = match choice {
        ArrangementChoice::Upright => FaceMasks::Upright,
        ArrangementChoice::Id(id) => FaceMasks::Arranged(resolved(id)?),
        ArrangementChoice::UprightIn(id) => FaceMasks::UprightIn(resolved(id)?),
    };
    for (position, picture) in (0..).zip(pictures.list()) {
        let pixels = match &shown {
            FaceMasks::Upright => face.render_upright_mask(position, width, height),
            FaceMasks::Arranged(arrangement) => {
                face.render_mask(arrangement, position, width, height)
            }
            FaceMasks::UprightIn(arrangement) => {
                face.render_upright_mask_in(arrangement, position, width, height)
            }
        }
        .with_context(|| task.failed())?;
        let png = encode_png(width, height, &pixels).with_context(|| task.failed())?;
        match names {
            None => std::fs::write(&args.output, png).context("cannot write the face mask")?,
            Some(names) => {
                let file = if pictures.has_several_face_types() {
                    names.name(picture.name())
                } else {
                    names.name(position)
                };
                std::fs::write(file, png).with_context(|| {
                    format!("cannot write the face mask of picture {}", picture.name())
                })?;
            }
        }
    }
    Ok(())
}

enum FaceMasks {
    Upright,
    Arranged(Colouring),
    UprightIn(Colouring),
}

fn check_size(task: Task<'_>, width: u32, height: u32) -> anyhow::Result<()> {
    RenderOptions::builder(Fill::One(Colour::WHITE))
        .size(width, height)
        .build()
        .with_context(|| task.failed())?;
    Ok(())
}

#[derive(Clone, Copy, Debug)]
struct MaskNames<'a> {
    output: &'a Path,
    stem: &'a OsStr,
    extension: Option<&'a OsStr>,
}

impl<'a> MaskNames<'a> {
    fn new(output: &'a Path) -> Option<Self> {
        Some(Self {
            output,
            stem: output.file_stem()?,
            extension: output.extension(),
        })
    }

    fn name(self, suffix: impl Display) -> PathBuf {
        let mut file = self.stem.to_os_string();
        file.push("-");
        file.push(suffix.to_string());
        if let Some(extension) = self.extension {
            file.push(".");
            file.push(extension);
        }
        self.output.with_file_name(file)
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use escher_reference::not_unicode;

    use super::MaskNames;

    fn names(output: &Path) -> Option<Vec<PathBuf>> {
        MaskNames::new(output).map(|names| (0..3).map(|colour| names.name(colour)).collect())
    }

    fn paths(texts: [&str; 3]) -> Vec<PathBuf> {
        texts.into_iter().map(PathBuf::from).collect()
    }

    #[test]
    fn mask_names_add_the_colour_before_the_extension() {
        assert_eq!(
            names(Path::new("/tmp/masks/mask.png")),
            Some(paths([
                "/tmp/masks/mask-0.png",
                "/tmp/masks/mask-1.png",
                "/tmp/masks/mask-2.png"
            ]))
        );
        assert_eq!(
            names(Path::new("mask.png")),
            Some(paths(["mask-0.png", "mask-1.png", "mask-2.png"]))
        );
    }

    #[test]
    fn mask_names_of_a_stem_without_an_extension_have_no_extension() {
        assert_eq!(
            names(Path::new("/tmp/masks")),
            Some(paths(["/tmp/masks-0", "/tmp/masks-1", "/tmp/masks-2"]))
        );
    }

    #[test]
    fn mask_names_keep_every_dot_of_the_stem() {
        assert_eq!(
            names(Path::new("archive.tar.png")),
            Some(paths([
                "archive.tar-0.png",
                "archive.tar-1.png",
                "archive.tar-2.png"
            ]))
        );
    }

    #[test]
    fn mask_names_keep_a_stem_that_is_not_unicode() {
        let output = PathBuf::from(not_unicode("/tmp/m", "sk.png"));
        let expected =
            ["sk-0.png", "sk-1.png", "sk-2.png"].map(|end| not_unicode("/tmp/m", end).into());
        assert_eq!(names(&output), Some(expected.to_vec()));
    }

    #[test]
    fn mask_names_need_a_file_stem() {
        for text in ["/", "..", "/tmp/.."] {
            assert_eq!(names(Path::new(text)), None, "{text}");
        }
    }
}
