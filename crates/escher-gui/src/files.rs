use core::error::Error as _;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek};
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

const FIRST_NAME: &str = "escher.png";
const LONGEST_PREVIEW_SIDE: u32 = 512;
const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_START: &[u8] = b"\xff\xd8\xff";
const PNG_EXTENSIONS: [&str; 2] = ["png", "PNG"];
const PICTURE_EXTENSIONS: [&str; 6] = ["png", "PNG", "jpg", "JPG", "jpeg", "JPEG"];
const DECODING_ERROR_PREFIX: &str = "cannot decode image: ";

#[derive(Debug)]
pub(crate) struct Opened {
    pub(crate) slot: usize,
    pub(crate) number: u64,
    pub(crate) picture: core::result::Result<Loaded, String>,
}

#[derive(Debug)]
pub(crate) struct Loaded {
    pub(crate) name: String,
    pub(crate) image: Image,
    pub(crate) preview: SharedPixelBuffer<Rgba8Pixel>,
}

#[derive(Debug)]
pub(crate) enum Question {
    Picture(usize),
    Target(Option<PathBuf>),
}

#[derive(Debug)]
pub(crate) enum Chosen {
    Picture(usize, Option<PathBuf>),
    Target(Option<Destination>),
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
        self.dialogs.put(|waiting| *waiting = Some(question));
    }
}

impl Question {
    fn ask(self) -> Chosen {
        match self {
            Self::Picture(slot) => Chosen::Picture(
                slot,
                FileDialog::new()
                    .add_filter("PNG and JPEG files", &PICTURE_EXTENSIONS)
                    .set_title("Open a picture")
                    .pick_file(),
            ),
            Self::Target(last) => {
                let last = last.unwrap_or_else(|| PathBuf::from(FIRST_NAME));
                let name = last.file_name().unwrap_or(OsStr::new(FIRST_NAME));
                let mut dialog = FileDialog::new()
                    .add_filter("PNG files", &PNG_EXTENSIONS)
                    .set_title("Export the image")
                    .set_file_name(name.to_string_lossy());
                if let Some(folder) = last.parent() {
                    dialog = dialog.set_directory(folder);
                }
                Chosen::Target(
                    dialog
                        .save_file()
                        .map(|path| Destination::chosen_in_dialog(&path)),
                )
            }
        }
    }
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
        .strip_prefix("~/")
        .and_then(|rest| Some(std::env::home_dir()?.join(rest)));
    Some(home.unwrap_or_else(|| PathBuf::from(text)))
}

fn read(path: &Path) -> core::result::Result<Loaded, String> {
    let name = shown_name(path);
    match open(path).and_then(decode) {
        Ok(image) => Ok(Loaded {
            name,
            preview: preview(&image, LONGEST_PREVIEW_SIDE),
            image,
        }),
        Err(reason) => Err(format!("Escher cannot open {name}: {reason}.")),
    }
}

pub(crate) fn shown_name(path: &Path) -> String {
    readable(path.file_name().unwrap_or(path.as_os_str()))
}

pub(crate) fn readable(name: &OsStr) -> String {
    name.to_string_lossy()
        .chars()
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

fn open(path: &Path) -> core::result::Result<File, String> {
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

fn unreadable(error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => "there is no such file".to_owned(),
        ErrorKind::PermissionDenied => "the file may not be read".to_owned(),
        _ => format!("the file cannot be read: {error}"),
    }
}

fn decode(mut file: impl Read + Seek) -> core::result::Result<Image, String> {
    let mut start = Vec::new();
    file.by_ref()
        .take(8)
        .read_to_end(&mut start)
        .and_then(|_| file.rewind())
        .map_err(|error| unreadable(&error))?;
    let decoded = if start == PNG_START {
        Image::decode_png(file)
    } else if start.starts_with(JPEG_START) {
        Image::decode_jpeg(file)
    } else {
        return Err("it is not a PNG or JPEG picture".to_owned());
    };
    decoded.map_err(|error| {
        let cause = error.source();
        if let Some(cause) = cause.and_then(|cause| cause.downcast_ref()) {
            unreadable(cause)
        } else if cause.is_some() && error.kind() == escher_render::ErrorKind::Decoding {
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
    use std::io::{Cursor, Read, Seek, SeekFrom};
    use std::path::PathBuf;

    use escher_render::{Image, encode_png};
    use slint::Rgba8Pixel;

    use super::{decode, mean_colour, preview, read, shown_name, typed_path};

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

    impl Seek for Failing {
        fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
            self.0.seek(position)
        }
    }

    #[test]
    fn decode_tells_why_a_file_stops_in_the_middle() {
        let good = encode_png(30, 20, &[90; 1800]).expect("the picture is encoded");
        for file in [good.as_slice(), TURNED] {
            for length in [0, 4, 8, 40] {
                let reason = decode(Failing(Cursor::new(file[..length].to_vec()))).err();
                assert_eq!(
                    reason.as_deref(),
                    Some("the file cannot be read: the disk is gone")
                );
            }
        }
    }

    #[test]
    fn decode_goes_by_the_content_and_turns_a_photo_upright() {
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
            home.or_else(|| Some("~/cat.png".into()))
        );
    }
}
