use core::fmt::{self, Display};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use escher_domain::{FundamentalDomain, ParameterSpec, ShapeParameters, parameters};
use escher_group::{ColouringId, SearchBudget};
use escher_render::{
    Colour, Fill, Image, Paint, RenderOptions, RenderStats, Renderer, Ring, Shading, View,
    WholeFace, Wythoff, encode_png,
};
use escher_scene::{
    ChosenColouring, ColouringChoice, ErrorKind, default_colours, parse_colour, picture_count,
    whole_face, whole_face_fill, wythoff_fill,
};
use escher_signature::{Geometry, Signature};
use rayon::iter::{IndexedParallelIterator as _, ParallelIterator as _};
use rayon::slice::ParallelSliceMut as _;

use crate::args::{
    ArmEndsChoice, ModelChoice, ModelOptions, RenderArgs, SHORTEST_ARM_LENGTH, Setting,
    ShadingChoice,
};
use crate::diagnostic::{SignatureError, echoed};
use crate::{count_of, usize_from};

const MAX_THREADS: usize = 256;

const IMAGE_PREFIX: &str = "image:";

pub(crate) const ARRANGEMENT_NEEDS_WYTHOFF: &str = "--arrangement needs --wythoff";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Statistics {
    Skip,
    Print,
}

impl Statistics {
    const fn from_flag(stats: bool) -> Self {
        if stats { Self::Print } else { Self::Skip }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Task<'a> {
    Render(&'a Signature),
    Masks(&'a Signature),
}

impl Task<'_> {
    pub(crate) fn failed(self) -> String {
        match self {
            Self::Render(signature) => format!("cannot render {signature}"),
            Self::Masks(signature) => format!("cannot render the masks of {signature}"),
        }
    }
}

pub(crate) fn render(args: &RenderArgs, stdout: &mut dyn Write) -> anyhow::Result<()> {
    let statistics = Statistics::from_flag(args.stats);
    let signature = parse_signature(&args.tiling.signature)?;
    let task = Task::Render(&signature);
    refuse_model_options(task, args)?;
    let border_colour = parse_colour(&args.border_colour)
        .ok()
        .ok_or_else(|| cannot_render(task, "--border-colour is not of the form #rgb or #rrggbb"))?;
    let background = parse_colour(&args.background)
        .ok()
        .ok_or_else(|| cannot_render(task, "--background is not of the form #rgb or #rrggbb"))?;
    let domain = build_domain(task, &signature, &args.tiling.set)?;
    let painting = match (args.tiling.wythoff, args.tiling.arrangement) {
        (None, Some(_)) => return Err(cannot_render(task, ARRANGEMENT_NEEDS_WYTHOFF)),
        (None, None) => {
            let colouring = chosen_colouring(&domain, task, args.tiling.colouring)?;
            let choice = colouring.choice();
            let items = items_or_defaults(
                choice.colours(),
                args.colours.as_deref(),
                format_args!("the colouring {choice}"),
            )
            .map_err(|detail| cannot_render(task, detail))?;
            Painting::Tiles {
                colouring,
                paints: read_paints(task, items)?,
            }
        }
        (Some(marks), None) => wythoff_painting(&domain, task, marks, args)?,
        (Some(marks), Some(id)) => whole_face_painting(&domain, task, marks, id, args)?,
    };
    let start = start_view(&domain, args);
    let options_with = |fill| {
        render_options(args, start, fill, border_colour, background).with_context(|| task.failed())
    };
    Renderer::new(&domain, options_with(Fill::One(border_colour))?)
        .map_err(|error| renderer_error(task, args, &domain, error))?;
    if start == Start::TooFar {
        return Err(corner_too_far(task, args, &domain));
    }
    let fill = match painting {
        Painting::Tiles { colouring, paints } => {
            colouring.fill(&domain, paints, SearchBudget::DEFAULT)
        }
        Painting::Wythoff { wythoff, colours } => wythoff_fill(*wythoff, colours),
        Painting::WholeFace { face, id, paints } => {
            whole_face_fill(*face, id, paints, SearchBudget::DEFAULT)
        }
    }
    .map_err(|error| scene_error(task, error))?;
    let options = options_with(fill)?;
    let threads = args.threads.map_or_else(default_threads, usize::from);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|error| thread_pool_error(task, &error))?;
    let (width, height) = (options.width(), options.height());
    let renderer = Renderer::new(&domain, options)
        .map_err(|error| renderer_error(task, args, &domain, error))?;
    let start = Instant::now();
    let (pixels, stats) = pool
        .install(|| render_bands(&renderer, width, height))
        .with_context(|| task.failed())?;
    let elapsed = start.elapsed();
    let png = encode_png(width, height, &pixels).with_context(|| task.failed())?;
    std::fs::write(&args.output, png).context("cannot write the output file")?;
    match statistics {
        Statistics::Skip => Ok(()),
        Statistics::Print => crate::write_stdout(
            stdout,
            &statistics_text(
                stats.samples(),
                stats.outside(),
                stats.folds(),
                stats.largest_fold(),
                stats.unconverged(),
                elapsed,
            ),
        ),
    }
}

pub(crate) fn parse_signature(text: &str) -> anyhow::Result<Signature> {
    text.parse()
        .map_err(|error| anyhow::Error::new(SignatureError::new(text, error)))
}

pub(crate) fn build_domain(
    task: Task<'_>,
    signature: &Signature,
    settings: &[Setting],
) -> anyhow::Result<FundamentalDomain> {
    let parameters = shape_parameters(settings).map_err(|detail| cannot_render(task, detail))?;
    FundamentalDomain::build_with(signature, &parameters).map_err(|error| {
        if matches!(
            error.kind(),
            escher_domain::ErrorKind::UnknownParameter
                | escher_domain::ErrorKind::ParameterOutOfRange
        ) && let Some(detail) = setting_text(signature, settings)
        {
            return cannot_render(task, detail);
        }
        if error.kind() == escher_domain::ErrorKind::UnsupportedSignature {
            anyhow::Error::new(error).context(format!(
                "{}: rendering this signature is not supported",
                task.failed()
            ))
        } else {
            anyhow::Error::new(error).context(task.failed())
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Start {
    Corner,
    Shown(View),
    TooFar,
}

fn start_view(domain: &FundamentalDomain, args: &RenderArgs) -> Start {
    let arms = matches!(args.model, ModelChoice::BentBand | ModelChoice::Star);
    if !arms || domain.geometry() != Geometry::Hyperbolic {
        return Start::Corner;
    }
    let model = args.model.model(&args.model_options);
    View::start(domain, model, args.centre).map_or(Start::TooFar, Start::Shown)
}

fn corner_too_far(task: Task<'_>, args: &RenderArgs, domain: &FundamentalDomain) -> anyhow::Error {
    let shortest = args.model.model(&ModelOptions {
        arm_ends: Some(ArmEndsChoice::Rounded),
        arm_length: Some(SHORTEST_ARM_LENGTH),
        ..args.model_options
    });
    let shorter = match View::start(domain, shortest, args.centre) {
        Some(_) => " or --arm-ends rounded with a smaller --arm-length",
        None => "",
    };
    cannot_render(
        task,
        format_args!(
            "the corner of --centre lies too far from the middle of the domain for arms of this length, so try another --centre{shorter}"
        ),
    )
}

fn render_options(
    args: &RenderArgs,
    start: Start,
    fill: Fill,
    border_colour: Colour,
    background: Colour,
) -> escher_render::Result<RenderOptions> {
    let [yaw, pitch, roll] = match start {
        Start::Corner | Start::TooFar => args.rotation,
        Start::Shown(_) => args
            .rotation
            .map(|angle| if angle.is_finite() { 0.0 } else { angle }),
    };
    let builder = RenderOptions::builder(fill)
        .size(args.tiling.size.width, args.tiling.size.height)
        .samples(args.samples)
        .border_width(
            args.border_width
                .unwrap_or_else(|| args.border_unit.default_width()),
        )
        .border_unit(args.border_unit.unit())
        .border_colour(border_colour)
        .background(background)
        .max_folds(args.max_folds)
        .rotation(yaw.to_radians(), pitch.to_radians(), roll.to_radians())
        .light(args.light.into())
        .shading(match args.shading {
            ShadingChoice::Phong => Shading::Phong,
            ShadingChoice::Flat => Shading::Flat,
        })
        .model(args.model.model(&args.model_options));
    match (start, args.centre) {
        (Start::Shown(view), _) => builder.view(view),
        (Start::Corner | Start::TooFar, Some(corner)) => builder.centre(corner),
        (Start::Corner | Start::TooFar, None) => builder,
    }
    .build()
}

fn shape_parameters(settings: &[Setting]) -> Result<ShapeParameters, String> {
    let mut parameters = ShapeParameters::new();
    let mut first_positions: HashMap<&str, usize> = HashMap::new();
    for (position, setting) in settings.iter().enumerate() {
        if let Some(earlier) = first_positions.insert(&setting.name, position) {
            return Err(format!(
                "setting {} of --set names the same parameter as setting {}",
                position + 1,
                earlier + 1
            ));
        }
        parameters.set(setting.name.clone(), setting.value);
    }
    Ok(parameters)
}

fn render_bands(
    renderer: &Renderer,
    width: u32,
    height: u32,
) -> escher_render::Result<(Vec<u8>, RenderStats)> {
    let row_bytes = 3 * usize_from(width);
    let mut pixels = vec![0; row_bytes * usize_from(height)];
    let stats = pixels
        .par_chunks_mut(row_bytes)
        .zip(0..height)
        .map(|(band, row)| renderer.render_rows(row, band))
        .try_reduce(RenderStats::default, |first, second| {
            Ok(first.merged(second))
        })?;
    Ok((pixels, stats))
}

fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(MAX_THREADS)
}

fn thread_pool_error(task: Task<'_>, error: &dyn Display) -> anyhow::Error {
    anyhow::anyhow!("{error}")
        .context("cannot start the thread pool")
        .context(task.failed())
}

fn setting_text(signature: &Signature, settings: &[Setting]) -> Option<String> {
    let specs = parameters(signature);
    let names: Vec<&str> = specs.iter().map(ParameterSpec::name).collect();
    if let Some(unknown) = settings
        .iter()
        .find(|setting| !names.contains(&setting.name.as_str()))
    {
        let name: String = unknown.name.chars().map(echoed).collect();
        let taken = match names.as_slice() {
            [] => "nor any other".to_owned(),
            [only] => format!("and its parameter is {only}"),
            [first, second] => format!("and its parameters are {first} and {second}"),
            [first @ .., last] => {
                format!("and its parameters are {}, and {last}", first.join(", "))
            }
        };
        return Some(format!(
            "the signature has no shape parameter {name}, {taken}"
        ));
    }
    settings.iter().find_map(|setting| {
        let spec = specs.iter().find(|spec| spec.name() == setting.name)?;
        let range = spec.minimum()..=spec.maximum();
        (!range.contains(&setting.value)).then(|| {
            format!(
                "the value {} of the parameter {} is outside its range of {} to {}",
                setting.value,
                spec.name(),
                spec.minimum(),
                spec.maximum()
            )
        })
    })
}

pub(crate) fn cannot_render(task: Task<'_>, detail: impl Display) -> anyhow::Error {
    anyhow::anyhow!("{}: {detail}", task.failed())
}

fn refuse_model_options(task: Task<'_>, args: &RenderArgs) -> anyhow::Result<()> {
    let options = &args.model_options;
    let ring = (&[ModelChoice::Ring][..], "ring");
    let bent_band = (&[ModelChoice::BentBand][..], "bent-band");
    let star = (&[ModelChoice::Star][..], "star");
    let arms = (
        &[ModelChoice::BentBand, ModelChoice::Star][..],
        "bent-band or star",
    );
    for (given, option, (models, names)) in [
        (options.ring_side.is_some(), "--ring-side", ring),
        (options.ring_repeats.is_some(), "--ring-repeats", ring),
        (options.bend_angle.is_some(), "--bend-angle", bent_band),
        (options.star_arms.is_some(), "--star-arms", star),
        (options.arm_ends.is_some(), "--arm-ends", arms),
        (options.arm_length.is_some(), "--arm-length", arms),
    ] {
        if given && !models.contains(&args.model) {
            return Err(cannot_render(
                task,
                format_args!("{option} needs --model {names}"),
            ));
        }
    }
    if options.arm_length.is_some() && options.arm_ends != Some(ArmEndsChoice::Rounded) {
        return Err(cannot_render(task, "--arm-length needs --arm-ends rounded"));
    }
    Ok(())
}

fn has_ring_around_a_side(domain: &FundamentalDomain) -> bool {
    Ring::closing_sides(domain, &Fill::One(Colour::BLACK)).is_ok()
}

fn renderer_error(
    task: Task<'_>,
    args: &RenderArgs,
    domain: &FundamentalDomain,
    error: escher_render::Error,
) -> anyhow::Error {
    let side_given = args.model_options.ring_side.is_some();
    match error.kind() {
        escher_render::ErrorKind::RingNotClosed => {
            let (name, option) = match args.tiling.arrangement {
                Some(_) => ("arrangement", "--arrangement"),
                None => ("colouring", "--colouring"),
            };
            let other_side = if side_given { " or --ring-side" } else { "" };
            cannot_render(
                task,
                format_args!(
                    "the tiling does not close to a ring in this {name}, so try another {option}{other_side}"
                ),
            )
        }
        escher_render::ErrorKind::RingTooLong if side_given && has_ring_around_a_side(domain) => {
            cannot_render(
                task,
                "the tiling repeats along this side only after a length that is too long for a ring, so try another --ring-side",
            )
        }
        escher_render::ErrorKind::RingTooLong => cannot_render(
            task,
            "the tiling repeats only after a length that is too long for a ring, so try another --model",
        ),
        _ => anyhow::Error::new(error).context(task.failed()),
    }
}

pub(crate) fn scene_error(task: Task<'_>, error: escher_scene::Error) -> anyhow::Error {
    let kind = error.kind();
    match error.into_source() {
        Some(source) => anyhow::Error::from_boxed(source).context(task.failed()),
        None => cannot_render(task, kind),
    }
}

pub(crate) fn chosen_colouring(
    domain: &FundamentalDomain,
    task: Task<'_>,
    requested: Option<ColouringChoice>,
) -> anyhow::Result<ChosenColouring> {
    match requested {
        Some(choice) => Ok(choice.into()),
        None => ChosenColouring::default_for(domain, SearchBudget::DEFAULT)
            .map_err(|error| scene_error(task, error)),
    }
}

#[derive(Debug)]
enum Painting {
    Tiles {
        colouring: ChosenColouring,
        paints: Vec<Paint>,
    },
    Wythoff {
        wythoff: Box<Wythoff>,
        colours: Vec<Colour>,
    },
    WholeFace {
        face: Box<WholeFace>,
        id: ColouringId,
        paints: Vec<Paint>,
    },
}

pub(crate) fn refuse_colouring(
    task: Task<'_>,
    colouring: Option<ColouringChoice>,
) -> anyhow::Result<()> {
    match colouring {
        Some(_) => Err(cannot_render(
            task,
            "--wythoff cannot be combined with --colouring",
        )),
        None => Ok(()),
    }
}

fn wythoff_painting(
    domain: &FundamentalDomain,
    task: Task<'_>,
    marks: [bool; 3],
    args: &RenderArgs,
) -> anyhow::Result<Painting> {
    refuse_colouring(task, args.tiling.colouring)?;
    let wythoff = Box::new(Wythoff::new(domain, marks).with_context(|| task.failed())?);
    let colours = face_colours(wythoff.face_types(), args.colours.as_deref())
        .map_err(|detail| cannot_render(task, detail))?;
    Ok(Painting::Wythoff { wythoff, colours })
}

fn whole_face_painting(
    domain: &FundamentalDomain,
    task: Task<'_>,
    marks: [bool; 3],
    id: ColouringId,
    args: &RenderArgs,
) -> anyhow::Result<Painting> {
    refuse_colouring(task, args.tiling.colouring)?;
    let face = Box::new(whole_face(domain, marks).map_err(|error| scene_error(task, error))?);
    let pictures = picture_count(&face, id).map_err(|error| scene_error(task, error))?;
    let items = items_or_defaults(
        pictures,
        args.colours.as_deref(),
        format_args!("the arrangement {id}"),
    )
    .map_err(|detail| cannot_render(task, detail))?;
    Ok(Painting::WholeFace {
        face,
        id,
        paints: read_paints(task, items)?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item<'a> {
    Colour(Colour),
    Image(&'a str),
}

fn items_or_defaults(
    needed: u32,
    colours: Option<&str>,
    subject: impl Display,
) -> Result<Vec<Item<'_>>, String> {
    match colours {
        Some(text) => read_items(text, needed, subject),
        None => Ok(defaults(needed, subject)?
            .into_iter()
            .map(Item::Colour)
            .collect()),
    }
}

fn defaults(needed: u32, subject: impl Display) -> Result<Vec<Colour>, String> {
    default_colours(needed).map_err(|error| match error.kind() {
        ErrorKind::TooFewDefaultColours { needed, available } => format!(
            "{subject} needs {needed} colours, more than the {available} default colours, so give {needed} colours with --colours"
        ),
        kind => kind.to_string(),
    })
}

fn face_colours(face_types: u32, colours: Option<&str>) -> Result<Vec<Colour>, String> {
    let subject = "the Wythoff construction";
    let Some(text) = colours else {
        return defaults(face_types, subject);
    };
    counted_items(text, face_types, subject)?
        .iter()
        .enumerate()
        .map(|(index, item)| {
            parse_colour(item).ok().ok_or_else(|| {
                format!(
                    "colour {} of --colours is not of the form #rgb or #rrggbb",
                    index + 1
                )
            })
        })
        .collect()
}

fn read_items(text: &str, needed: u32, subject: impl Display) -> Result<Vec<Item<'_>>, String> {
    counted_items(text, needed, subject)?
        .iter()
        .enumerate()
        .map(|(position, item)| fill_item(position + 1, item))
        .collect()
}

fn counted_items(text: &str, needed: u32, subject: impl Display) -> Result<Vec<&str>, String> {
    let items: Vec<&str> = text.split(',').collect();
    if u64::try_from(items.len()).ok() != Some(u64::from(needed)) {
        return Err(format!(
            "{subject} needs {}, and {} given",
            count_of(u64::from(needed), "colour"),
            given(items.len())
        ));
    }
    Ok(items)
}

fn fill_item(position: usize, text: &str) -> Result<Item<'_>, String> {
    if let Some(path) = text.strip_prefix(IMAGE_PREFIX)
        && !path.is_empty()
    {
        return Ok(Item::Image(path));
    }
    parse_colour(text).ok().map(Item::Colour).ok_or_else(|| {
        format!("colour {position} of --colours is not of the form #rgb, #rrggbb, or image:FILE")
    })
}

fn read_paints(task: Task<'_>, items: Vec<Item<'_>>) -> anyhow::Result<Vec<Paint>> {
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| match item {
            Item::Colour(colour) => Ok(Paint::Solid(colour)),
            Item::Image(path) => open_image(task, index + 1, path).map(Paint::Image),
        })
        .collect()
}

fn open_image(task: Task<'_>, position: usize, path: &str) -> anyhow::Result<Image> {
    let file = std::fs::File::open(path).with_context(|| {
        format!(
            "{}: the image of colour {position} of --colours cannot be opened",
            task.failed()
        )
    })?;
    decode_image(task, position, &mut std::io::BufReader::new(file))
}

fn decode_image(task: Task<'_>, position: usize, reader: &mut dyn Read) -> anyhow::Result<Image> {
    Image::decode_png(reader).map_err(|error| {
        anyhow::Error::new(ImageError::new(error)).context(format!(
            "{}: the image of colour {position} of --colours cannot be used",
            task.failed()
        ))
    })
}

#[derive(Debug)]
struct ImageError {
    error: escher_render::Error,
    cause: Option<PrintableText>,
}

impl ImageError {
    fn new(error: escher_render::Error) -> Self {
        let cause = core::error::Error::source(&error)
            .map(|source| PrintableText(source.to_string().chars().map(echoed).collect()));
        Self { error, cause }
    }
}

impl Display for ImageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.error, formatter)
    }
}

impl core::error::Error for ImageError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        let cause: &PrintableText = self.cause.as_ref()?;
        Some(cause)
    }
}

#[derive(Debug)]
struct PrintableText(String);

impl Display for PrintableText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl core::error::Error for PrintableText {}

fn given(count: usize) -> String {
    if count == 1 {
        "1 was".to_owned()
    } else {
        format!("{count} were")
    }
}

fn statistics_text(
    samples: u64,
    outside: u64,
    folds: u64,
    largest_fold: u32,
    unconverged: u64,
    elapsed: Duration,
) -> String {
    let inside = u128::from(samples.saturating_sub(outside));
    let mean = (u128::from(folds) * 100).checked_div(inside).unwrap_or(0);
    format!(
        "Samples: {samples}\n\
         Mean folds: {}.{:02}\n\
         Maximum folds: {largest_fold}\n\
         Unconverged samples: {unconverged}\n\
         Time: {:.3} s\n",
        mean / 100,
        mean % 100,
        elapsed.as_secs_f64()
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use escher_render::Colour;
    use escher_scene::{ColouringChoice, default_colours, parse_colour, whole_face};
    use escher_signature::Signature;

    use super::{
        Item, Task, decode_image, face_colours, fill_item, items_or_defaults, scene_error,
        setting_text, shape_parameters, statistics_text, thread_pool_error,
    };
    use crate::Status;
    use crate::args::Setting;
    use crate::colouring_id;
    use crate::diagnostic::report;

    #[derive(Debug)]
    struct PoolBuildError(std::io::Error);

    impl core::fmt::Display for PoolBuildError {
        fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            core::fmt::Display::fmt(&self.0, formatter)
        }
    }

    impl core::error::Error for PoolBuildError {
        fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
            Some(&self.0)
        }
    }

    #[test]
    fn thread_pool_error_names_the_pool_and_gives_the_cause_once() {
        let signature = "*732".parse().expect("the signature is valid");
        let error = PoolBuildError(std::io::Error::other("no thread can be started"));
        let mut stderr = Vec::new();
        let status = report(
            &thread_pool_error(Task::Render(&signature), &error),
            &mut stderr,
        );
        assert_eq!(status, Status::Failure);
        assert_eq!(
            String::from_utf8(stderr).expect("standard error is UTF-8"),
            "error: cannot render *732\n  caused by: cannot start the thread pool\n  caused by: no thread can be started\n"
        );
    }

    fn reported(error: escher_scene::Error) -> String {
        let signature = "*732".parse().expect("the signature is valid");
        let mut stderr = Vec::new();
        let status = report(&scene_error(Task::Masks(&signature), error), &mut stderr);
        assert_eq!(status, Status::Failure);
        String::from_utf8(stderr).expect("standard error is UTF-8")
    }

    #[test]
    fn scene_error_puts_the_cause_after_the_failed_task() {
        let error = parse_colour("red").expect_err("the text is not a colour");
        assert_eq!(
            reported(error),
            "error: cannot render the masks of *732: the text is not of the form #rgb or #rrggbb\n"
        );
    }

    #[test]
    fn scene_error_names_only_the_error_that_a_library_error_wraps() {
        let signature: Signature = "732".parse().expect("the signature is valid");
        let domain = escher_domain::FundamentalDomain::build(&signature)
            .expect("the signature has a domain");
        let error =
            whole_face(&domain, [false, true, false]).expect_err("the domain is no triangle");
        let expected = escher_render::Wythoff::new(&domain, [false, true, false])
            .expect_err("the domain is no triangle");
        assert_eq!(
            reported(error),
            format!("error: cannot render the masks of *732\n  caused by: {expected}\n")
        );
    }

    fn fill_items(colouring: ColouringChoice, text: Option<&str>) -> Result<Vec<Item<'_>>, String> {
        items_or_defaults(
            colouring.colours(),
            text,
            format_args!("the colouring {colouring}"),
        )
    }

    fn picture_items<'a>(
        id: &str,
        pictures: u32,
        text: Option<&'a str>,
    ) -> Result<Vec<Item<'a>>, String> {
        items_or_defaults(pictures, text, format_args!("the arrangement {id}"))
    }

    fn fill_colours(colouring: ColouringChoice, text: Option<&str>) -> Result<Vec<Colour>, String> {
        fill_items(colouring, text).map(|items| {
            items
                .into_iter()
                .map(|item| match item {
                    Item::Colour(colour) => colour,
                    Item::Image(path) => panic!("the item names the image {path}"),
                })
                .collect()
        })
    }

    #[test]
    fn fill_colours_reports_the_position_of_the_first_bad_colour() {
        assert_eq!(
            fill_colours(ColouringChoice::Parity, Some("red,#e9c")),
            Err("colour 1 of --colours is not of the form #rgb, #rrggbb, or image:FILE".to_owned())
        );
        assert_eq!(
            fill_colours(ColouringChoice::Parity, Some("#e9c,")),
            Err("colour 2 of --colours is not of the form #rgb, #rrggbb, or image:FILE".to_owned())
        );
    }

    #[test]
    fn fill_colours_names_one_colour_in_the_singular() {
        assert_eq!(
            fill_colours(ColouringChoice::One, Some("#e9c,#2a9")),
            Err("the colouring one needs 1 colour, and 2 were given".to_owned())
        );
        assert_eq!(
            fill_colours(ColouringChoice::Parity, Some("#e9c")),
            Err("the colouring parity needs 2 colours, and 1 was given".to_owned())
        );
    }

    #[test]
    fn face_colours_count_the_face_types_in_words() {
        assert_eq!(
            face_colours(1, Some("#e9c,#2a9")),
            Err("the Wythoff construction needs 1 colour, and 2 were given".to_owned())
        );
        assert_eq!(
            face_colours(2, Some("#e9c")),
            Err("the Wythoff construction needs 2 colours, and 1 was given".to_owned())
        );
    }

    #[test]
    fn face_colours_read_the_colours_in_order_and_no_image_item() {
        assert_eq!(
            face_colours(2, Some("#000,#fff")),
            Ok(vec![Colour::BLACK, Colour::WHITE])
        );
        assert_eq!(
            face_colours(2, Some("#000,image:fill.png")),
            Err("colour 2 of --colours is not of the form #rgb or #rrggbb".to_owned())
        );
    }

    #[test]
    fn fill_colours_names_the_id_of_a_wrong_count() {
        assert_eq!(
            fill_colours(id("3a"), Some("#e9c,#2a9")),
            Err("the colouring 3a needs 3 colours, and 2 were given".to_owned())
        );
    }

    #[test]
    fn fill_colours_reads_the_colours_in_order() {
        let colours = fill_colours(id("3a"), Some("#123,#fed,#000000")).map(|colours| {
            colours
                .into_iter()
                .map(Colour::to_srgb8)
                .collect::<Vec<_>>()
        });
        assert_eq!(
            colours,
            Ok(vec![[0x11, 0x22, 0x33], [0xff, 0xee, 0xdd], [0, 0, 0]])
        );
    }

    fn id(text: &str) -> ColouringChoice {
        ColouringChoice::Id(colouring_id(text))
    }

    #[test]
    fn fill_colours_takes_the_default_colours_that_the_colouring_needs() {
        for (colouring, count) in [
            (ColouringChoice::One, 1),
            (ColouringChoice::Parity, 2),
            (id("12a"), 12),
        ] {
            assert_eq!(
                fill_colours(colouring, None),
                Ok(default_colours(count).expect("there are 12 default colours")),
                "{colouring}"
            );
        }
    }

    #[test]
    fn fill_colours_asks_for_the_colours_of_more_than_twelve() {
        assert_eq!(
            fill_colours(id("13b"), None),
            Err("the colouring 13b needs 13 colours, more than the 12 default colours, so give 13 colours with --colours".to_owned())
        );
    }

    #[test]
    fn statistics_text_writes_the_five_lines() {
        assert_eq!(
            statistics_text(250, 150, 1001, 17, 3, Duration::from_secs_f64(0.3154)),
            "Samples: 250\nMean folds: 10.01\nMaximum folds: 17\nUnconverged samples: 3\nTime: 0.315 s\n"
        );
    }

    #[test]
    fn statistics_text_writes_a_zero_mean_without_inside_samples() {
        assert!(statistics_text(16, 16, 0, 0, 0, Duration::ZERO).contains("\nMean folds: 0.00\n"));
    }

    #[test]
    fn statistics_text_writes_the_mean_of_the_largest_fold_count() {
        assert!(
            statistics_text(u64::MAX, 0, u64::MAX, 1, 0, Duration::ZERO)
                .contains("\nMean folds: 1.00\n")
        );
        assert!(
            statistics_text(3, 0, u64::MAX, 1, 0, Duration::ZERO)
                .contains("\nMean folds: 6148914691236517205.00\n")
        );
    }

    fn setting(name: &str, value: f64) -> Setting {
        Setting {
            name: name.to_owned(),
            value,
        }
    }

    #[test]
    fn shape_parameters_names_the_first_repeated_setting_and_the_earlier_one() {
        let settings = [
            setting("aspect", 2.0),
            setting("other", 1.0),
            setting("aspect", 3.0),
            setting("other", 4.0),
        ];
        assert_eq!(
            shape_parameters(&settings),
            Err("setting 3 of --set names the same parameter as setting 1".to_owned())
        );
    }

    #[test]
    fn shape_parameters_keeps_every_setting_with_a_new_name() {
        let Ok(parameters) = shape_parameters(&[setting("aspect", 2.0), setting("other", 1.0)])
        else {
            panic!("settings with distinct names are kept");
        };
        let mut expected = escher_domain::ShapeParameters::new();
        expected.set("aspect", 2.0);
        expected.set("other", 1.0);
        assert_eq!(parameters, expected);
    }

    fn text_of(signature: &str, settings: &[Setting]) -> Option<String> {
        let Ok(signature) = signature.parse::<Signature>() else {
            panic!("{signature} is a valid signature");
        };
        setting_text(&signature, settings)
    }

    #[test]
    fn setting_text_names_the_first_unknown_setting_and_the_parameters() {
        let cases = [
            (
                "*2222",
                vec![setting("aspect", 9.0), setting("foo", 1.0)],
                "the signature has no shape parameter foo, and its parameter is aspect",
            ),
            (
                "*2222",
                vec![setting("skew", 0.1)],
                "the signature has no shape parameter skew, and its parameter is aspect",
            ),
            (
                "*632",
                vec![setting("aspect", 1.0)],
                "the signature has no shape parameter aspect, nor any other",
            ),
            (
                "o",
                vec![setting("skew", 0.0), setting("Aspect", 1.0)],
                "the signature has no shape parameter Aspect, and its parameters are aspect and skew",
            ),
            (
                "*22222222",
                vec![setting("slice2.length", 1.0)],
                "the signature has no shape parameter slice2.length, and its parameters are \
                 cornerpair1.length, cornerpair2.length, cornerpair3.length, cornerpair4.length, \
                 and slice1.length",
            ),
            (
                "*2222",
                vec![setting("a\u{1b}[31m\u{e9}", 1.0)],
                "the signature has no shape parameter a?[31m?, and its parameter is aspect",
            ),
        ];
        for (signature, settings, expected) in cases {
            assert_eq!(
                text_of(signature, &settings),
                Some(expected.to_owned()),
                "{signature}"
            );
        }
    }

    #[test]
    fn setting_text_names_the_value_and_range_of_the_first_setting_out_of_range() {
        let cases = [
            (
                "*2222",
                vec![setting("aspect", 9.0)],
                "the value 9 of the parameter aspect is outside its range of 0.125 to 8",
            ),
            (
                "o",
                vec![setting("skew", f64::NAN), setting("aspect", 0.0)],
                "the value NaN of the parameter skew is outside its range of -0.5 to 0.5",
            ),
            (
                "o",
                vec![setting("skew", 0.0), setting("aspect", 9.0)],
                "the value 9 of the parameter aspect is outside its range of 0.125 to 8",
            ),
            (
                "*3333",
                vec![setting("slice1.length", f64::INFINITY)],
                "the value inf of the parameter slice1.length is outside its range of 0.5 to 3.5",
            ),
        ];
        for (signature, settings, expected) in cases {
            assert_eq!(
                text_of(signature, &settings),
                Some(expected.to_owned()),
                "{signature}"
            );
        }
    }

    #[test]
    fn setting_text_is_none_for_settings_that_escher_domain_accepts() {
        assert_eq!(text_of("*2222", &[setting("aspect", 8.0)]), None);
        assert_eq!(text_of("o", &[]), None);
    }

    #[test]
    fn fill_item_reads_an_image_item_with_its_path_as_given() {
        assert_eq!(fill_item(1, "image:fill.png"), Ok(Item::Image("fill.png")));
        assert_eq!(fill_item(1, "image:~/a.png"), Ok(Item::Image("~/a.png")));
        assert_eq!(
            fill_item(1, "image:$HOME/*.png"),
            Ok(Item::Image("$HOME/*.png"))
        );
        assert_eq!(fill_item(1, "image: a.png"), Ok(Item::Image(" a.png")));
    }

    #[test]
    fn fill_item_reads_image_without_a_path_as_a_bad_colour() {
        for text in ["image:", "Image:a.png", " image:a.png", "image"] {
            assert_eq!(
                fill_item(3, text),
                Err(
                    "colour 3 of --colours is not of the form #rgb, #rrggbb, or image:FILE"
                        .to_owned()
                ),
                "{text:?}"
            );
        }
    }

    struct FailingReader;

    impl std::io::Read for FailingReader {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("bad \u{1b}[31m\u{e9}\u{221e} text"))
        }
    }

    #[test]
    fn decode_image_replaces_each_character_outside_printable_ascii_in_the_decoder_line() {
        let signature: Signature = "*732".parse().expect("the signature is valid");
        let Err(error) = decode_image(Task::Render(&signature), 2, &mut FailingReader) else {
            panic!("a reader that fails gives no image");
        };
        let mut stderr = Vec::new();
        assert_eq!(report(&error, &mut stderr), Status::Failure);
        assert_eq!(
            String::from_utf8(stderr).expect("standard error is UTF-8"),
            "error: cannot render *732: the image of colour 2 of --colours cannot be used\n  \
             caused by: cannot decode image: the image cannot be read\n  \
             caused by: bad ?[31m?\u{221e} text\n"
        );
    }

    fn default_items(count: u32) -> Vec<Item<'static>> {
        default_colours(count)
            .expect("there are 12 default colours")
            .into_iter()
            .map(Item::Colour)
            .collect()
    }

    #[test]
    fn picture_items_take_one_colour_or_image_item_and_the_first_default_colour() {
        assert_eq!(picture_items("12a", 1, None), Ok(default_items(1)));
        assert_eq!(
            picture_items("12a", 1, Some("#123")),
            Ok(vec![Item::Colour(Colour::from_srgb8(0x11, 0x22, 0x33))])
        );
        assert_eq!(
            picture_items("12a", 1, Some("image:a.png")),
            Ok(vec![Item::Image("a.png")])
        );
        assert_eq!(
            picture_items("12a", 1, Some("#123,#456")),
            Err("the arrangement 12a needs 1 colour, and 2 were given".to_owned())
        );
        assert_eq!(
            picture_items("12a", 1, Some("red")),
            Err("colour 1 of --colours is not of the form #rgb, #rrggbb, or image:FILE".to_owned())
        );
    }

    #[test]
    fn picture_items_take_one_item_for_each_picture_in_order() {
        assert_eq!(picture_items("24a", 2, None), Ok(default_items(2)));
        assert_eq!(
            picture_items("24a", 2, Some("image:b.png,#123")),
            Ok(vec![
                Item::Image("b.png"),
                Item::Colour(Colour::from_srgb8(0x11, 0x22, 0x33))
            ])
        );
        assert_eq!(
            picture_items("24a", 2, Some("#123")),
            Err("the arrangement 24a needs 2 colours, and 1 was given".to_owned())
        );
        assert_eq!(
            picture_items("24a", 2, Some("#123,red")),
            Err("colour 2 of --colours is not of the form #rgb, #rrggbb, or image:FILE".to_owned())
        );
    }

    #[test]
    fn an_arrangement_of_more_than_12_pictures_needs_colours() {
        assert_eq!(
            picture_items("84a", 41, None),
            Err(
                "the arrangement 84a needs 41 colours, more than the 12 default colours, so give 41 colours with --colours"
                    .to_owned()
            )
        );
        assert_eq!(picture_items("24a", 12, None), Ok(default_items(12)));
    }
}
