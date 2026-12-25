use core::error::Error as _;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{Cursor, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use escher_render::Image;
use rfd::FileDialog;
use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::error::Result;
use crate::mailbox::{Delivery, Mailbox};
use crate::news::NewsSender;
use crate::save::Destination;
use crate::threads::spawn;

pub(crate) const IMAGE_EXTENSION: &str = "png";
pub(crate) const PROJECT_EXTENSION: &str = "escher";
const FIRST_NAME: &str = "escher.png";
const FIRST_MASK: &str = "mask.png";
const FIRST_PROJECT: &str = "untitled.escher";
const PROJECT_EXTENSIONS: [&str; 2] = ["escher", "ESCHER"];
const LONGEST_PREVIEW_SIDE: u32 = 512;
const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_START: &[u8] = b"\xff\xd8\xff";
const PNG_EXTENSIONS: [&str; 2] = ["png", "PNG"];
const PICTURE_EXTENSIONS: [&str; 6] = ["png", "PNG", "jpg", "JPG", "jpeg", "JPEG"];
const FOREIGN: &str = "it is not a PNG or JPEG picture";
const LONGEST_SHOWN_NAME: usize = 200;
const DECODING_ERROR_PREFIX: &str = "cannot decode image: ";

#[derive(Debug)]
pub(crate) struct Opened {
    pub(crate) slot: usize,
    pub(crate) number: u64,
    pub(crate) picture: core::result::Result<Loaded, String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Loaded {
    pub(crate) name: String,
    pub(crate) file: Arc<[u8]>,
    pub(crate) image: Image,
    pub(crate) preview: SharedPixelBuffer<Rgba8Pixel>,
}

#[derive(Debug)]
pub(crate) enum Question {
    Picture { slot: usize, document: u64 },
    Target(Option<PathBuf>),
    Project(Option<PathBuf>),
    ProjectTarget(Option<PathBuf>),
    MaskTarget(Option<PathBuf>),
}

#[derive(Debug)]
pub(crate) enum Chosen {
    Picture {
        slot: usize,
        document: u64,
        path: Option<PathBuf>,
    },
    Target(Option<Destination>),
    Project(Option<PathBuf>),
    ProjectTarget(Option<Destination>),
    MaskTarget(Option<PathBuf>),
}

#[derive(Debug)]
struct Job {
    slot: usize,
    number: u64,
    path: PathBuf,
}

#[derive(Debug)]
pub(crate) struct Files {
    jobs: Arc<Mailbox<Vec<Job>>>,
    dialogs: Arc<Mailbox<Option<Question>>>,
}

impl Files {
    pub(crate) fn start(sender: &NewsSender) -> Result<Self> {
        let files = Self {
            jobs: Arc::default(),
            dialogs: Arc::default(),
        };
        let (work, reader) = (Arc::clone(&files.jobs), sender.clone());
        spawn("files", move || {
            while let Delivery::Content(jobs) = work.wait(None) {
                for Job { slot, number, path } in jobs {
                    let picture = read(&path);
                    let opened = Opened {
                        slot,
                        number,
                        picture,
                    };
                    reader.tell(|news| news.pictures.push(opened));
                }
            }
        })?;
        let (work, sender) = (Arc::clone(&files.dialogs), sender.clone());
        spawn("dialog", move || {
            while let Delivery::Content(question) = work.wait(None) {
                let Some(question) = question else { continue };
                let chosen = question.ask();
                sender.tell(|news| news.chosen = Some(chosen));
            }
        })?;
        Ok(files)
    }

    pub(crate) fn open(&self, slot: usize, number: u64, path: PathBuf) {
        self.jobs.put(|jobs| {
            jobs.retain(|job| job.slot != slot);
            jobs.push(Job { slot, number, path });
        });
    }

    pub(crate) fn ask(&self, question: Question) {
        if cfg!(test) {
            return;
        }
        self.dialogs.put(|waiting| *waiting = Some(question));
    }
}

impl Question {
    fn ask(self) -> Chosen {
        match self {
            Self::Picture { slot, document } => Chosen::Picture {
                slot,
                document,
                path: FileDialog::new()
                    .add_filter("PNG and JPEG files", &PICTURE_EXTENSIONS)
                    .set_title("Open a picture")
                    .pick_file(),
            },
            Self::Target(last) => {
                let dialog = FileDialog::new()
                    .add_filter("PNG files", &PNG_EXTENSIONS)
                    .set_title("Export the image");
                Chosen::Target(ask_for_target(dialog, last, FIRST_NAME, IMAGE_EXTENSION))
            }
            Self::MaskTarget(last) => {
                let dialog = FileDialog::new()
                    .add_filter("PNG files", &PNG_EXTENSIONS)
                    .set_title("Export the masks");
                Chosen::MaskTarget(ask_for_path(dialog, last, FIRST_MASK))
            }
            Self::Project(last) => {
                let dialog = FileDialog::new()
                    .add_filter("Escher projects", &PROJECT_EXTENSIONS)
                    .set_title("Open a project");
                Chosen::Project(beside(dialog, last.as_deref()).pick_file())
            }
            Self::ProjectTarget(last) => {
                let dialog = FileDialog::new()
                    .add_filter("Escher projects", &PROJECT_EXTENSIONS)
                    .set_title("Save the project");
                let target = ask_for_target(dialog, last, FIRST_PROJECT, PROJECT_EXTENSION);
                Chosen::ProjectTarget(target)
            }
        }
    }
}

fn beside(dialog: FileDialog, last: Option<&Path>) -> FileDialog {
    match last.and_then(Path::parent) {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

fn ask_for_path(dialog: FileDialog, last: Option<PathBuf>, first_name: &str) -> Option<PathBuf> {
    let last = last.unwrap_or_else(|| PathBuf::from(first_name));
    let name = last.file_name().unwrap_or(OsStr::new(first_name));
    beside(dialog, Some(&last))
        .set_file_name(name.to_string_lossy())
        .save_file()
}

fn ask_for_target(
    dialog: FileDialog,
    last: Option<PathBuf>,
    first_name: &str,
    extension: &str,
) -> Option<Destination> {
    ask_for_path(dialog, last, first_name)
        .map(|path| Destination::chosen_in_dialog(&path, extension))
}

impl Drop for Files {
    fn drop(&mut self) {
        self.jobs.close();
        self.dialogs.close();
    }
}

pub(crate) fn typed_path(text: &str) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let home = text
        .strip_prefix('~')
        .and_then(|rest| rest.strip_prefix(std::path::is_separator))
        .and_then(|rest| Some(std::env::home_dir()?.join(rest)));
    Some(home.unwrap_or_else(|| PathBuf::from(text)))
}

impl Loaded {
    pub(crate) fn from_file(name: String, file: Arc<[u8]>) -> core::result::Result<Self, String> {
        let image = decode(&file)?;
        Ok(Self {
            name,
            file,
            preview: preview(&image, LONGEST_PREVIEW_SIDE),
            image,
        })
    }
}

fn read(path: &Path) -> core::result::Result<Loaded, String> {
    let name = path.file_name().unwrap_or(path.as_os_str());
    open(path)
        .and_then(picture_bytes)
        .and_then(|file| Loaded::from_file(name.to_string_lossy().into_owned(), file))
        .map_err(|reason| format!("Escher cannot open {}: {reason}.", shown_name(path)))
}

pub(crate) fn shown_name(path: &Path) -> String {
    readable(path.file_name().unwrap_or(path.as_os_str()))
}

pub(crate) fn shortened(name: &str) -> String {
    let mut start: String = name.chars().take(LONGEST_SHOWN_NAME).collect();
    if start.len() < name.len() {
        start.push_str("...");
    }
    readable(start.as_ref())
}

#[cfg(windows)]
fn without_verbatim_prefix(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
    }
}

pub(crate) fn readable(name: &OsStr) -> String {
    let name = name.to_string_lossy();
    #[cfg(windows)]
    let name = without_verbatim_prefix(&name);
    name.chars()
        .map(|letter| {
            let turns_the_text = matches!(
                letter,
                '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
            );
            if letter.is_control() || turns_the_text {
                '?'
            } else {
                letter
            }
        })
        .collect()
}

pub(crate) fn open(path: &Path) -> core::result::Result<File, String> {
    if path
        .metadata()
        .map_err(|error| unreadable(&error))?
        .is_file()
    {
        File::open(path).map_err(|error| unreadable(&error))
    } else {
        Err("it is not a file".to_owned())
    }
}

pub(crate) fn unreadable(error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => "there is no such file".to_owned(),
        ErrorKind::PermissionDenied => "the file may not be read".to_owned(),
        _ => format!("the file cannot be read: {error}"),
    }
}

fn picture_bytes(file: impl Read) -> core::result::Result<Arc<[u8]>, String> {
    let mut bytes = Vec::new();
    let mut file = file.take(u64::MAX);
    file.by_ref()
        .take(8)
        .read_to_end(&mut bytes)
        .map_err(|error| unreadable(&error))?;
    if !bytes.starts_with(PNG_START) && !bytes.starts_with(JPEG_START) {
        return Err(FOREIGN.to_owned());
    }
    file.read_to_end(&mut bytes)
        .map_err(|error| unreadable(&error))?;
    Ok(bytes.into())
}

fn decode(file: &[u8]) -> core::result::Result<Image, String> {
    let decoded = if file.starts_with(PNG_START) {
        Image::decode_png(file)
    } else if file.starts_with(JPEG_START) {
        Image::decode_jpeg(Cursor::new(file))
    } else {
        return Err(FOREIGN.to_owned());
    };
    decoded.map_err(|error| {
        if error.source().is_some() && error.kind() == escher_render::ErrorKind::Decoding {
            "the file is damaged or incomplete".to_owned()
        } else {
            let text = error.to_string();
            text.strip_prefix(DECODING_ERROR_PREFIX)
                .map_or_else(|| text.clone(), str::to_owned)
        }
    })
}

fn preview(image: &Image, longest: u32) -> SharedPixelBuffer<Rgba8Pixel> {
    let (width, height) = (image.width(), image.height());
    let larger = width.max(height);
    let shrunk = |side: u32| {
        if larger <= longest {
            side
        } else {
            scaled(side, longest, larger).max(1)
        }
    };
    let (columns, rows) = (shrunk(width), shrunk(height));
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(columns, rows);
    let (texels, _) = image.texels().as_chunks::<4>();
    let range = |index: u32, count: u32, side: u32| {
        [index, index + 1]
            .map(|index| usize::try_from(scaled(index, side, count)).unwrap_or(usize::MAX))
    };
    let stride = usize::try_from(width).unwrap_or(usize::MAX);
    let places = (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row)));
    for (pixel, (column, row)) in pixels.make_mut_slice().iter_mut().zip(places) {
        let [left, right] = range(column, columns, width);
        let [top, bottom] = range(row, rows, height);
        let lines = texels.chunks_exact(stride).take(bottom).skip(top);
        *pixel = mean_colour(
            lines
                .filter_map(|line| line.get(left..right))
                .flatten()
                .copied(),
        );
    }
    pixels
}

fn mean_colour(texels: impl Iterator<Item = [u8; 4]>) -> Rgba8Pixel {
    let (mut colour, mut opacity, mut count) = ([0_u64; 3], 0_u64, 0_u64);
    for [red, green, blue, alpha] in texels {
        let alpha = u64::from(alpha);
        for (sum, channel) in colour.iter_mut().zip([red, green, blue]) {
            *sum += u64::from(channel) * alpha;
        }
        opacity += alpha;
        count += 1;
    }
    let mean = |sum: u64, weight: u64| {
        u8::try_from((sum + weight / 2).checked_div(weight).unwrap_or(0)).unwrap_or(u8::MAX)
    };
    let [red, green, blue] = colour.map(|sum| mean(sum, opacity));
    Rgba8Pixel::new(red, green, blue, mean(opacity, count))
}

fn scaled(value: u32, by: u32, over: u32) -> u32 {
    u32::try_from(u64::from(value) * u64::from(by) / u64::from(over)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};
    use std::path::PathBuf;

    use escher_render::{Image, encode_png};
    use slint::Rgba8Pixel;

    use super::{mean_colour, picture_bytes, preview, read, shortened, shown_name, typed_path};

    const TURNED: &[u8] = include_bytes!("../tests/pictures/turned.jpg");

    #[test]
    fn preview_keeps_a_small_picture_and_averages_a_large_one() {
        let file = encode_png(4, 2, &[[255, 0, 0], [0, 0, 255]].repeat(4).concat())
            .expect("the picture is encoded");
        let image = Image::decode_png(file.as_slice()).expect("the picture is decoded");
        let same = preview(&image, 4);
        assert_eq!((same.width(), same.height()), (4, 2));
        assert_eq!(
            same.as_slice().first(),
            Some(&Rgba8Pixel::new(255, 0, 0, 255))
        );
        let small = preview(&image, 2);
        assert_eq!((small.width(), small.height()), (2, 1));
        assert_eq!(small.as_slice(), [Rgba8Pixel::new(128, 0, 128, 255); 2]);
        let least = preview(&image, 1);
        assert_eq!((least.width(), least.height()), (1, 1));
    }

    #[test]
    fn read_explains_every_file_that_it_refuses() {
        let folder = std::env::temp_dir().join(format!("escher-files-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("the folder is made");
        let good = encode_png(30, 20, &[90; 1800]).expect("the picture is encoded");
        let mut huge = good.clone();
        huge[16..24].copy_from_slice(&[0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff]);
        huge[29..33].copy_from_slice(&0x9bab_9c31_u32.to_be_bytes());
        let mut deep = good.clone();
        deep[24] = 16;
        deep[29..33].copy_from_slice(&0x4559_c6d0_u32.to_be_bytes());
        let mut flipped = good.clone();
        let middle = flipped.len() / 2;
        flipped[middle] ^= 0xff;
        let frame = TURNED.windows(2).position(|pair| pair == [0xff, 0xc0]);
        let frame = frame.expect("the photo has a frame");
        let mut huge_photo = TURNED.to_vec();
        huge_photo[frame + 5..frame + 9].fill(0xff);
        let mut arithmetic = TURNED.to_vec();
        arithmetic[frame + 1] = 0xc9;
        let mut bad_table = TURNED.to_vec();
        bad_table[frame + 11] = 0;
        let damaged = "the file is damaged or incomplete";
        let foreign = "it is not a PNG or JPEG picture";
        let texts = [
            ("empty.png", Vec::new(), foreign),
            ("photo.jpg", b"GIF89a and more".to_vec(), foreign),
            ("start.jpg", TURNED[..3].to_vec(), damaged),
            ("cut.jpg", TURNED[..TURNED.len() - 20].to_vec(), damaged),
            ("flipped.jpg", bad_table, damaged),
            (
                "huge.jpg",
                huge_photo,
                "the image size 65535x65535 is larger than 16384 pixels on a side",
            ),
            (
                "arithmetic.jpg",
                arithmetic,
                "a compression method, a bit depth, or colour channels that are not supported",
            ),
            ("start.png", good[..8].to_vec(), damaged),
            ("cut.png", good[..good.len() - 20].to_vec(), damaged),
            ("huge.png", huge, "is larger than 16384 pixels on a side"),
            ("deep.png", deep, "the image has 16 bits per channel"),
            ("flipped.png", flipped, damaged),
        ]
        .map(|(name, content, reason)| {
            let path = folder.join(name);
            std::fs::write(&path, content).expect("the file is written");
            (name, read(&path).err(), reason)
        });
        let folder_text = read(&folder).err();
        let path = folder.join("good.png");
        std::fs::write(&path, good).expect("the file is written");
        let read_picture = read(&path);
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
        for (name, text, reason) in texts {
            let text = text.unwrap_or_else(|| panic!("{name} is refused"));
            assert!(
                text.starts_with(&format!("Escher cannot open {name}: ")),
                "{text}"
            );
            assert!(text.contains(reason), "{text}");
        }
        assert!(folder_text.is_some_and(|text| text.ends_with(": it is not a file.")));
        assert!(read(&path).is_err_and(|text| text.ends_with(": there is no such file.")));
        assert_eq!(
            read_picture.map(|picture| picture.name),
            Ok("good.png".to_owned())
        );
    }

    struct Failing(Cursor<Vec<u8>>);

    impl Read for Failing {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            match self.0.read(buffer) {
                Ok(0) => Err(std::io::Error::other("the disk is gone")),
                read => read,
            }
        }
    }

    #[test]
    fn reading_tells_why_a_file_stops_in_the_middle() {
        let good = encode_png(30, 20, &[90; 1800]).expect("the picture is encoded");
        for file in [good.as_slice(), TURNED] {
            for length in [0, 4, 8, 40] {
                let reason = picture_bytes(Failing(Cursor::new(file[..length].to_vec()))).err();
                assert_eq!(
                    reason.as_deref(),
                    Some("the file cannot be read: the disk is gone")
                );
            }
        }
    }

    #[test]
    fn read_goes_by_the_content_and_turns_a_photo_upright() {
        let folder = std::env::temp_dir().join(format!("escher-formats-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("the folder is made");
        let png = encode_png(2, 1, &[90; 6]).expect("the picture is encoded");
        let sizes = [
            ("photo.jpg", TURNED),
            ("photo.png", TURNED),
            ("photo", TURNED),
            ("drawing.jpg", &png),
        ]
        .map(|(name, content)| {
            let path = folder.join(name);
            std::fs::write(&path, content).expect("the file is written");
            read(&path).map(|picture| {
                let corner = picture.preview.as_slice().first().copied();
                (picture.image.width(), picture.image.height(), corner)
            })
        });
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
        let photo = Ok((32, 48, Some(Rgba8Pixel::new(240, 200, 40, 255))));
        let drawing = Ok((2, 1, Some(Rgba8Pixel::new(90, 90, 90, 255))));
        assert_eq!(sizes, [photo.clone(), photo.clone(), photo, drawing]);
    }

    #[test]
    fn shortened_cuts_a_name_only_when_it_is_too_long_to_show() {
        assert_eq!(shortened("fish\n.png"), "fish?.png");
        let longest = "\u{e9}".repeat(200);
        assert_eq!(shortened(&longest), longest);
        assert_eq!(
            shortened(&format!("{longest}.png")),
            format!("{longest}...")
        );
    }

    #[test]
    fn shown_name_replaces_only_the_characters_that_mislead() {
        for (path, name) in [
            ("/tmp/K\u{f6}nig 1.png", "K\u{f6}nig 1.png"),
            ("/tmp/a\nb\u{7f}.png", "a?b?.png"),
            ("/tmp/\u{202e}gnp.exe", "?gnp.exe"),
            ("/tmp/\u{2066}a\u{2069}\u{200f}\u{61c}.png", "?a???.png"),
        ] {
            assert_eq!(shown_name(path.as_ref()), name);
        }
    }

    #[cfg(windows)]
    #[test]
    fn readable_shows_a_whole_path_as_windows_does() {
        for (path, shown) in [
            (r"\\?\C:\pictures\cat.png", r"C:\pictures\cat.png"),
            (r"\\?\UNC\server\share\cat.png", r"\\server\share\cat.png"),
            (r"\\server\share\cat.png", r"\\server\share\cat.png"),
            (r"C:\pictures\cat.png", r"C:\pictures\cat.png"),
        ] {
            assert_eq!(super::readable(path.as_ref()), shown);
        }
    }

    #[test]
    fn mean_colour_counts_each_texel_by_its_opacity() {
        let mean = |texels: &[[u8; 4]]| mean_colour(texels.iter().copied());
        assert_eq!(
            mean(&[[200, 0, 40, 255], [0, 100, 0, 0]]),
            Rgba8Pixel::new(200, 0, 40, 128)
        );
        assert_eq!(
            mean(&[[200, 0, 0, 150], [0, 100, 0, 50]]),
            Rgba8Pixel::new(150, 25, 0, 100)
        );
        assert_eq!(mean(&[[9, 9, 9, 0]]), Rgba8Pixel::new(0, 0, 0, 0));
    }

    #[test]
    fn typed_path_ignores_spaces_around_it_and_knows_the_home_directory() {
        assert_eq!(typed_path("  "), None);
        assert_eq!(
            typed_path(" /tmp/a b.png "),
            Some(PathBuf::from("/tmp/a b.png"))
        );
        let home = std::env::home_dir().map(|home| home.join("cat.png"));
        assert_eq!(
            typed_path("~/cat.png"),
            home.clone().or_else(|| Some("~/cat.png".into()))
        );
        #[cfg(windows)]
        assert_eq!(typed_path(r"~\cat.png"), home);
        for text in ["~cat.png", "~"] {
            assert_eq!(typed_path(text), Some(text.into()));
        }
    }
}
