use std::io::{Cursor, Read, Seek, SeekFrom};

use escher_render::{ErrorKind, Image, encode_png};
use proptest::prelude::*;

const NOT_JPEG: &str = "cannot decode image: the data is not a valid JPEG image";
const UNSUPPORTED: &str = "cannot decode image: the JPEG image has a compression method, a bit depth, or colour channels that are not supported";
const NO_HEIGHT: &str = "cannot decode image: the JPEG image does not give its height in the header, which is not supported";
const MANY_SCANS: &str =
    "cannot decode image: the JPEG image has more than 100 scans, which is not supported";
const BASELINE: u8 = 0xc0;
const PROGRESSIVE: u8 = 0xc2;

struct Jpeg {
    frame: u8,
    bits: u8,
    size: [u16; 2],
    adobe_transform: Option<u8>,
    exif: Vec<u8>,
    extras: Vec<(u8, Vec<u8>)>,
    factors: Vec<u8>,
    bands: [u8; 3],
    planes: Vec<Vec<u8>>,
}

impl Jpeg {
    fn new(size: [u16; 2], planes: &[&[u8]]) -> Self {
        Self {
            frame: BASELINE,
            bits: 8,
            size,
            adobe_transform: None,
            exif: Vec::new(),
            extras: Vec::new(),
            factors: vec![0x11; planes.len()],
            bands: [1; 3],
            planes: planes.iter().map(|plane| plane.to_vec()).collect(),
        }
    }

    fn file(&self) -> Vec<u8> {
        let mut file = vec![0xff, 0xd8];
        self.add_extras(&mut file);
        if !self.exif.is_empty() {
            segment(
                &mut file,
                0xe1,
                &[b"Exif\0\0", self.exif.as_slice()].concat(),
            );
        }
        if let Some(transform) = self.adobe_transform {
            segment(
                &mut file,
                0xee,
                &[b"Adobe\0\x64\0\0\0\0".as_slice(), &[transform]].concat(),
            );
        }
        segment(&mut file, 0xdb, &[[0].as_slice(), &[8; 64]].concat());
        let [width, height] = self.size.map(u16::to_be_bytes);
        let ids = 1..=u8::try_from(self.planes.len()).expect("a few planes");
        let mut frame = [
            &[self.bits],
            height.as_slice(),
            &width,
            &[ids.end().to_owned()],
        ]
        .concat();
        frame.extend(
            ids.clone()
                .zip(&self.factors)
                .flat_map(|(id, &factors)| [id, factors, 0]),
        );
        segment(&mut file, self.frame, &frame);
        let lengths = |code: usize, count: u8| {
            let mut lengths = [0; 16];
            lengths[code - 1] = count;
            lengths
        };
        let sizes: Vec<u8> = (0..9).collect();
        segment(
            &mut file,
            0xc4,
            &[&[0x00], lengths(4, 9).as_slice(), &sizes].concat(),
        );
        segment(
            &mut file,
            0xc4,
            &[&[0x10], lengths(1, 1).as_slice(), &[0]].concat(),
        );
        let mut scan = vec![*ids.end()];
        scan.extend(ids.flat_map(|id| [id, 0]));
        self.add_extras(&mut file);
        let last = if self.frame == PROGRESSIVE { 0 } else { 63 };
        scan.extend([0, last, 0]);
        segment(&mut file, 0xda, &scan);
        file.extend(self.entropy());
        if self.frame == PROGRESSIVE {
            let bands = self.bands.iter().chain(&[1]);
            for ((id, plane), &bands) in (1..).zip(&self.planes).zip(bands) {
                for band in 1..=bands {
                    self.add_extras(&mut file);
                    let last = if band == bands { 63 } else { band };
                    segment(&mut file, 0xda, &[1, id, 0, band, last, 0]);
                    file.extend(packed(&vec![0; plane.len()]));
                }
            }
        }
        file.extend([0xff, 0xd9]);
        file
    }

    fn add_extras(&self, file: &mut Vec<u8>) {
        for (marker, content) in &self.extras {
            segment(file, *marker, content);
        }
    }

    fn entropy(&self) -> Vec<u8> {
        let mut bits = Vec::new();
        let mut write = |value: u32, count: u32| {
            bits.extend((0..count).rev().map(|place| (value >> place) & 1));
        };
        let mut before = vec![128; self.planes.len()];
        for block in 0..self.planes[0].len() {
            for (plane, before) in self.planes.iter().zip(&mut before) {
                let value = i32::from(plane[block]);
                let change = value - *before;
                *before = value;
                let size = 32 - change.unsigned_abs().leading_zeros();
                write(size, 4);
                let code = if change < 0 {
                    !change.unsigned_abs()
                } else {
                    change.unsigned_abs()
                };
                write(code, size);
                if self.frame != PROGRESSIVE {
                    write(0, 1);
                }
            }
        }
        packed(&bits)
    }
}

fn packed(bits: &[u32]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for bits in bits.chunks(8) {
        let ones = std::iter::repeat_n(&1, 8 - bits.len());
        let byte = bits.iter().chain(ones).fold(0, |byte, bit| 2 * byte + bit);
        bytes.push(byte.to_le_bytes()[0]);
        if byte == 0xff {
            bytes.push(0);
        }
    }
    bytes
}

fn segment(file: &mut Vec<u8>, marker: u8, content: &[u8]) {
    let length = u16::try_from(content.len() + 2).expect("the segment is short");
    file.extend([0xff, marker]);
    file.extend(length.to_be_bytes());
    file.extend(content);
}

fn exif(little: bool, orientation: u16) -> Vec<u8> {
    let short = |value: u16| {
        if little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let long = |value: u32| {
        if little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let mut exif = if little {
        b"II*\0".to_vec()
    } else {
        b"MM\0*".to_vec()
    };
    exif.extend(long(8));
    exif.extend(short(2));
    for (tag, value) in [(0x0100, 7), (0x0112, orientation)] {
        exif.extend([short(tag), short(3)].concat());
        exif.extend(long(1));
        exif.extend([short(value), short(0)].concat());
    }
    exif.extend(long(0));
    exif
}

fn decoded(file: &[u8]) -> Image {
    Image::decode_jpeg(Cursor::new(file)).unwrap_or_else(|error| {
        let cause = core::error::Error::source(&error).map(ToString::to_string);
        panic!("{error}: {cause:?}")
    })
}

fn refusal(file: &[u8]) -> (ErrorKind, String) {
    match Image::decode_jpeg(Cursor::new(file)) {
        Ok(image) => panic!("the file decodes to {image:?}"),
        Err(error) => (error.kind(), error.to_string()),
    }
}

fn blocks(image: &Image) -> Vec<Vec<[u8; 4]>> {
    let width = usize::try_from(image.width()).expect("the width is small");
    let texels = image.texels().as_chunks::<4>().0;
    let rows: Vec<_> = texels.chunks_exact(width).collect();
    rows.chunks(8)
        .map(|band| {
            let starts = (0..width).step_by(8);
            starts
                .map(|start| {
                    let colour = band[0][start];
                    for row in band {
                        let block = &row[start..width.min(start + 8)];
                        assert!(block.iter().all(|texel| *texel == colour), "{block:?}");
                    }
                    colour
                })
                .collect()
        })
        .collect()
}

fn greys(image: &Image) -> Vec<Vec<u8>> {
    let grey = |[red, green, blue, alpha]: [u8; 4]| {
        assert_eq!([green, blue, alpha], [red, red, 255]);
        red
    };
    blocks(image)
        .into_iter()
        .map(|row| row.into_iter().map(grey).collect())
        .collect()
}

#[test]
fn decoding_a_jpeg_gives_the_texels_of_greyscale_baseline_and_progressive() {
    for frame in [BASELINE, PROGRESSIVE] {
        let jpeg = Jpeg {
            frame,
            ..Jpeg::new([19, 9], &[&[0, 128, 255, 7, 90, 200]])
        };
        let image = decoded(&jpeg.file());
        assert_eq!((image.width(), image.height()), (19, 9));
        assert_eq!(greys(&image), [[0, 128, 255], [7, 90, 200]]);
    }
}

#[test]
fn decoding_a_jpeg_gives_the_colours_of_every_colour_model() {
    let red = [255, 0, 0, 255];
    let dark_green = [0, 100, 0, 255];
    let rgb = [[255, 0], [0, 100], [0, 0]];
    let ycc = [[76, 59], [85, 95], [255, 86]];
    let cmyk = [[255, 0], [0, 255], [0, 0], [255, 100]];
    let ycck = [[179, 105], [171, 212], [0, 235], [255, 100]];
    for (name, transform, planes) in [
        ("rgb", Some(0), rgb.as_slice()),
        ("ycc", None, &ycc),
        ("ycc of Adobe", Some(1), &ycc),
        ("cmyk", Some(0), &cmyk),
        ("ycck", Some(2), &ycck),
    ] {
        let planes: Vec<&[u8]> = planes.iter().map(<[u8; 2]>::as_slice).collect();
        let jpeg = Jpeg {
            adobe_transform: transform,
            ..Jpeg::new([16, 8], &planes)
        };
        let found = blocks(&decoded(&jpeg.file())).concat();
        for (found, expected) in found.iter().zip([red, dark_green]) {
            let near = found.iter().zip(expected);
            let near = near.map(|(found, expected)| found.abs_diff(expected));
            assert!(near.max() <= Some(3), "{name}: {found:?} {expected:?}");
        }
    }
}

#[test]
fn decoding_a_jpeg_turns_it_upright_for_every_orientation() {
    let stored = [[10, 20, 30], [40, 50, 60]].concat();
    let as_stored = vec![vec![10, 20, 30], vec![40, 50, 60]];
    for (orientation, expected) in [
        (0, as_stored.clone()),
        (1, as_stored.clone()),
        (2, vec![vec![30, 20, 10], vec![60, 50, 40]]),
        (3, vec![vec![60, 50, 40], vec![30, 20, 10]]),
        (4, vec![vec![40, 50, 60], vec![10, 20, 30]]),
        (5, vec![vec![10, 40], vec![20, 50], vec![30, 60]]),
        (6, vec![vec![40, 10], vec![50, 20], vec![60, 30]]),
        (7, vec![vec![60, 30], vec![50, 20], vec![40, 10]]),
        (8, vec![vec![30, 60], vec![20, 50], vec![10, 40]]),
        (9, as_stored),
    ] {
        for little in [true, false] {
            let jpeg = Jpeg {
                exif: exif(little, orientation),
                ..Jpeg::new([24, 16], &[&stored])
            };
            assert_eq!(greys(&decoded(&jpeg.file())), expected, "{orientation}");
        }
    }
}

#[test]
fn decoding_a_jpeg_ignores_damaged_exif_data() {
    let good = exif(true, 6);
    let far = [b"II*\0".as_slice(), &[0xff; 4], &[0; 20]].concat();
    let mut long = good.clone();
    long[8..10].copy_from_slice(&[0xff, 0xff]);
    long[22] = 0;
    let cuts = (1..good.len() - 7).map(|length| good[..length].to_vec());
    let mut other_type = good.clone();
    other_type[24] = 4;
    for exif in cuts.chain([far, long, other_type, b"no exif data".to_vec()]) {
        let jpeg = Jpeg {
            exif,
            ..Jpeg::new([16, 8], &[&[10, 20]])
        };
        assert_eq!(greys(&decoded(&jpeg.file())), [[10, 20]]);
    }
}

#[test]
fn decoding_a_jpeg_checks_the_size_from_the_header_before_the_image_data() {
    let limit = ErrorKind::LimitExceeded;
    for (size, kind, text) in [
        (
            [16385, 1],
            limit,
            "cannot decode image: the image size 16385x1 is larger than 16384 pixels on a side",
        ),
        (
            [65535, 65535],
            limit,
            "cannot decode image: the image size 65535x65535 is larger than 16384 pixels on a side",
        ),
        (
            [16384, 4097],
            limit,
            "cannot decode image: the image size 16384x4097 has more than 67108864 pixels",
        ),
        ([0, 8], ErrorKind::Decoding, NOT_JPEG),
        ([8, 0], ErrorKind::Decoding, NO_HEIGHT),
    ] {
        let file = Jpeg::new(size, &[&[9]]).file();
        assert_eq!(refusal(&file), (kind, text.to_owned()), "{size:?}");
    }
    let image = decoded(&Jpeg::new([16384, 1], &[&[9; 2048]]).file());
    assert_eq!((image.width(), image.height()), (16384, 1));
}

#[test]
fn decoding_a_jpeg_refuses_what_the_decoder_does_not_support() {
    let frames = [0xc3, 0xc5, 0xc6, 0xc7, 0xc9, 0xca, 0xcb, 0xcd, 0xce, 0xcf];
    let frames = frames.map(|frame| (frame, 8)).into_iter();
    for (frame, bits) in frames.chain([(0xc1, 12), (0xc2, 12)]) {
        let jpeg = Jpeg {
            frame,
            bits,
            ..Jpeg::new([8, 8], &[&[9]])
        };
        let expected = (ErrorKind::Decoding, UNSUPPORTED.to_owned());
        assert_eq!(refusal(&jpeg.file()), expected, "{frame:x} {bits}");
    }
}

#[test]
fn decoding_a_jpeg_refuses_channels_that_the_decoder_cannot_combine() {
    let expected = (ErrorKind::Decoding, UNSUPPORTED.to_owned());
    for factors in [
        [0x11, 0x11].as_slice(),
        &[0x11; 5],
        &[0x31, 0x11, 0x11],
        &[0x13, 0x12, 0x11],
        &[0x12, 0x14, 0x14],
    ] {
        for frame in [BASELINE, PROGRESSIVE] {
            let jpeg = Jpeg {
                frame,
                factors: factors.to_vec(),
                ..Jpeg::new([8, 8], &vec![[9].as_slice(); factors.len()])
            };
            assert_eq!(refusal(&jpeg.file()), expected, "{frame:x} {factors:x?}");
        }
    }
}

#[test]
fn decoding_a_jpeg_opens_an_image_with_a_vertical_factor_of_three() {
    let jpeg = Jpeg {
        factors: vec![0x13],
        ..Jpeg::new([8, 24], &[&[10, 20, 30]])
    };
    assert_eq!(greys(&decoded(&jpeg.file())), [[10], [20], [30]]);
}

#[test]
fn decoding_a_jpeg_accepts_arithmetic_conditioning_that_no_scan_uses() {
    let jpeg = Jpeg {
        extras: vec![(0xcc, vec![0, 0x10])],
        ..Jpeg::new([16, 8], &[&[10, 20]])
    };
    assert_eq!(greys(&decoded(&jpeg.file())), [[10, 20]]);
}

#[test]
fn decoding_a_jpeg_takes_the_orientation_of_the_first_exif_segment() {
    let segment = |orientation| {
        let content = [b"Exif\0\0".as_slice(), &exif(true, orientation)].concat();
        (0xe1, content)
    };
    let jpeg = Jpeg {
        extras: vec![segment(3), segment(1)],
        ..Jpeg::new([16, 8], &[&[10, 20]])
    };
    assert_eq!(greys(&decoded(&jpeg.file())), [[20, 10]]);
}

#[test]
fn decoding_a_jpeg_refuses_the_frames_of_a_hierarchical_image() {
    let jpeg = Jpeg {
        extras: vec![(0xde, vec![8, 0, 8, 0, 8, 1, 1, 0x11, 0])],
        ..Jpeg::new([8, 8], &[&[9]])
    };
    let expected = (ErrorKind::Decoding, UNSUPPORTED.to_owned());
    assert_eq!(refusal(&jpeg.file()), expected);
}

#[test]
fn decoding_a_jpeg_accepts_a_hundred_scans_and_refuses_more() {
    let jpeg = |bands| Jpeg {
        frame: PROGRESSIVE,
        bands,
        ..Jpeg::new([8, 8], &[&[90], &[128], &[128]])
    };
    assert_eq!(greys(&decoded(&jpeg([63, 35, 1]).file())), [[90]]);
    let expected = (ErrorKind::Decoding, MANY_SCANS.to_owned());
    assert_eq!(refusal(&jpeg([63, 36, 1]).file()), expected);
}

#[test]
fn decoding_a_jpeg_skips_the_metadata_that_the_image_does_not_need() {
    let xmp = b"http://ns.adobe.com/xmp/extension/\0short".to_vec();
    for frame in [BASELINE, PROGRESSIVE] {
        let plain = Jpeg {
            frame,
            exif: exif(true, 6),
            ..Jpeg::new([16, 8], &[&[10, 20]])
        };
        let jpeg = Jpeg {
            extras: vec![
                (0xe1, xmp.clone()),
                (
                    0xe2,
                    [b"ICC_PROFILE\0\x01\x01".as_slice(), &[0xff; 60000]].concat(),
                ),
                (0xed, b"Photoshop 3.0\0\xff\xda".to_vec()),
                (0xfe, b"\xff\xd9".to_vec()),
                (0xef, Vec::new()),
            ],
            ..Jpeg::new([16, 8], &[&[10, 20]])
        };
        let jpeg = Jpeg {
            frame,
            exif: exif(true, 6),
            ..jpeg
        };
        assert_eq!(decoded(&jpeg.file()), decoded(&plain.file()));
    }
}

#[test]
fn decoding_a_jpeg_refuses_another_format_and_every_cut_of_an_image() {
    let not_jpeg = (ErrorKind::Decoding, NOT_JPEG.to_owned());
    assert_eq!(refusal(b"\x89PNG\r\n\x1a\n"), not_jpeg);
    for frame in [BASELINE, PROGRESSIVE] {
        let jpeg = Jpeg {
            frame,
            exif: exif(true, 6),
            ..Jpeg::new([24, 24], &[&[1, 250, 3, 240, 5, 230, 7, 220, 9]])
        };
        let file = jpeg.file();
        for length in 0..file.len() {
            assert_eq!(refusal(&file[..length]), not_jpeg, "{length} bytes");
        }
        let longer = [file.as_slice(), b"what a phone adds"].concat();
        assert_eq!(decoded(&longer), decoded(&file));
    }
}

struct Failing {
    file: Cursor<Vec<u8>>,
    readable: usize,
}

impl Read for Failing {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let position = usize::try_from(self.file.position()).expect("the file is short");
        let most = buffer.len().min(self.readable.saturating_sub(position));
        if most == 0 {
            return Err(std::io::Error::other("the disk is gone"));
        }
        self.file.read(&mut buffer[..most])
    }
}

impl Seek for Failing {
    fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(position)
    }
}

#[test]
fn decoding_a_jpeg_reports_a_reader_that_returns_an_error_and_keeps_it_as_the_source() {
    let file = Jpeg::new([24, 8], &[&[1, 250, 3]]).file();
    for readable in 0..file.len() {
        let file = Cursor::new(file.clone());
        match Image::decode_jpeg(Failing { file, readable }) {
            Ok(image) => panic!("{readable} bytes decode to {image:?}"),
            Err(error) => {
                assert_eq!(
                    error.to_string(),
                    "cannot decode image: the image cannot be read"
                );
                let source = core::error::Error::source(&error)
                    .and_then(|source| source.downcast_ref::<std::io::Error>())
                    .map(ToString::to_string);
                assert_eq!(source.as_deref(), Some("the disk is gone"));
            }
        }
    }
}

#[test]
fn decoding_a_jpeg_refuses_a_stream_too_short_for_its_size_before_it_reads_the_image_data() {
    let jpeg = Jpeg::new([8192, 4096], &[&[9]]);
    let mut file = jpeg.file();
    file.truncate(file.len() - jpeg.entropy().len() - 2);
    for (length, text) in [
        (32767, NOT_JPEG),
        (32768, "cannot decode image: the image cannot be read"),
    ] {
        file.resize(length, 0);
        let failing = Failing {
            file: Cursor::new(file.clone()),
            readable: 25000,
        };
        let error = Image::decode_jpeg(failing)
            .err()
            .map(|error| error.to_string());
        assert_eq!(error.as_deref(), Some(text), "{length} bytes");
    }
}

struct Interrupted {
    good: Cursor<Vec<u8>>,
    interrupted: bool,
}

impl Read for Interrupted {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.interrupted = !self.interrupted;
        if self.interrupted {
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        let most = buffer.len().min(7);
        self.good.read(&mut buffer[..most])
    }
}

impl Seek for Interrupted {
    fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
        self.good.seek(position)
    }
}

#[test]
fn decoding_reads_on_after_an_interruption() {
    let interrupted = |file: &[u8]| Interrupted {
        good: Cursor::new(file.to_vec()),
        interrupted: false,
    };
    let jpeg = Jpeg::new([24, 8], &[&[1, 250, 3]]).file();
    let image = Image::decode_jpeg(interrupted(&jpeg)).expect("the image is decoded");
    assert_eq!(image, decoded(&jpeg));
    let png = encode_png(2, 1, &[255, 0, 0, 0, 0, 255]).expect("the image is encoded");
    let image = Image::decode_png(interrupted(&png)).expect("the image is decoded");
    assert_eq!(image.texels(), [255, 0, 0, 255, 0, 0, 255, 255]);
}

proptest! {
    #[test]
    fn decoding_a_jpeg_with_changed_bytes_returns_an_image_or_a_documented_error(
        changes in proptest::collection::vec((any::<proptest::sample::Index>(), any::<u8>()), 1..4),
        progressive in any::<bool>(),
        channels in 1..=4_usize,
    ) {
        let jpeg = Jpeg {
            frame: if progressive { PROGRESSIVE } else { BASELINE },
            exif: exif(true, 6),
            ..Jpeg::new([24, 16], &vec![[1, 250, 3, 240, 5, 230].as_slice(); channels])
        };
        let mut file = jpeg.file();
        for (index, byte) in changes {
            let at = index.index(file.len());
            file[at] = byte;
        }
        match Image::decode_jpeg(Cursor::new(file)) {
            Ok(image) => prop_assert!(u64::from(image.width()) * u64::from(image.height()) <= 1 << 26),
            Err(error) => {
                let text = error.to_string();
                let documented = match error.kind() {
                    ErrorKind::Decoding => {
                        [NOT_JPEG, UNSUPPORTED, NO_HEIGHT, MANY_SCANS].contains(&text.as_str())
                    }
                    ErrorKind::LimitExceeded => text.contains("pixels"),
                    _ => false,
                };
                prop_assert!(documented, "{text}");
            }
        }
    }
}
