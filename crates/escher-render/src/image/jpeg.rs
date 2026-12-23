use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::iter;
use std::sync::Arc;

use zune_jpeg::JpegDecoder;
use zune_jpeg::errors::DecodeErrors;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use super::segments::{LARGEST_SCANS, Segments};
use super::{Image, Stream, TEXEL_BYTES, expand};
use crate::error::{DECODE, Error, Result};
use crate::options::check_size;

const ORIENTATION: u16 = 0x0112;
const SHORT: u16 = 3;
const ENTRY_BYTES: usize = 12;
const BAND: usize = 16;
const PIXELS_PER_BYTE: u64 = 1 << 10;

pub(super) trait Source: Read + Seek {}

impl<T: Read + Seek> Source for T {}

pub(super) fn decode(reader: &mut dyn Source) -> Result<Image> {
    let length = remaining(reader).map_err(Error::unreadable)?;
    let mut segments = Segments::new(Stream {
        reader: BufReader::new(reader),
        failure: None,
    });
    let result = decode_segments(&mut segments, length);
    let result = result.map_err(|error| segments.refusal.unwrap_or(error));
    segments.stream.explain(result)
}

fn remaining(reader: &mut dyn Source) -> io::Result<u64> {
    let start = reader.stream_position()?;
    let end = reader.seek(SeekFrom::End(0))?;
    reader.seek(SeekFrom::Start(start))?;
    Ok(end.saturating_sub(start))
}

fn decode_segments(segments: &mut Segments<'_>, length: u64) -> Result<Image> {
    let largest = usize::from(u16::MAX);
    let options = DecoderOptions::default()
        .set_use_unsafe(false)
        .set_max_width(largest)
        .set_max_height(largest)
        .jpeg_set_max_scans(LARGEST_SCANS)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(segments, options);
    decoder.decode_headers().map_err(refusal)?;
    let header = decoder.info().ok_or_else(Error::unsupported_jpeg)?;
    if header.pixel_density != 8 {
        return Err(Error::unsupported_jpeg());
    }
    if header.height == 0 {
        return Err(Error::missing_height());
    }
    let (width, height) = (u32::from(header.width), u32::from(header.height));
    check_size(width, height).map_err(|error| error.during(DECODE))?;
    if length < u64::from(width) * u64::from(height) / PIXELS_PER_BYTE {
        return Err(Error::not_jpeg(DecodeErrors::ExhaustedData));
    }
    decoder.set_options(options.set_strict_mode(true));
    let pixels = usize::from(header.width) * usize::from(header.height);
    let mut texels: Arc<[u8]> = iter::repeat_n(0, pixels * TEXEL_BYTES).collect();
    let buffer = Arc::make_mut(&mut texels);
    decoder.decode_into(buffer).map_err(refusal)?;
    expand(buffer, pixels, ColorSpace::RGB.num_components());
    let orientation = decoder.exif().and_then(|exif| orientation(exif));
    drop(decoder);
    let sides = [header.width, header.height].map(usize::from);
    let (texels, turned) = upright(texels, sides, orientation.unwrap_or_default());
    let (width, height) = if turned {
        (height, width)
    } else {
        (width, height)
    };
    Ok(Image {
        width,
        height,
        texels,
    })
}

fn refusal(source: DecodeErrors) -> Error {
    match source {
        DecodeErrors::Unsupported(_) => Error::unsupported_jpeg(),
        source => Error::not_jpeg(source),
    }
}

fn orientation(exif: &[u8]) -> Option<u16> {
    let bytes = |at: usize, count: usize| exif.get(at..at.checked_add(count)?);
    let little = match bytes(0, 4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let short = |at: usize| {
        let read = bytes(at, 2)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(read)
        } else {
            u16::from_be_bytes(read)
        })
    };
    let offset = bytes(4, 4)?.try_into().ok()?;
    let directory = usize::try_from(if little {
        u32::from_le_bytes(offset)
    } else {
        u32::from_be_bytes(offset)
    })
    .ok()?;
    let entries = directory.checked_add(2)?;
    let count = usize::from(short(directory)?);
    let entry = (0..count)
        .map_while(|index| entries.checked_add(index * ENTRY_BYTES))
        .map_while(|entry| Some((entry, short(entry)?)))
        .find_map(|(entry, tag)| (tag == ORIENTATION).then_some(entry))?;
    (short(entry + 2)? == SHORT).then(|| short(entry + 8))?
}

fn upright(stored: Arc<[u8]>, sides: [usize; 2], orientation: u16) -> (Arc<[u8]>, bool) {
    let turned = matches!(orientation, 5..=8);
    let (mut texels, columns) = if turned {
        (transposed(&stored, sides), sides[1])
    } else {
        (stored, sides[0])
    };
    if matches!(orientation, 2..=4 | 6..=8) {
        let (texels, _) = Arc::make_mut(&mut texels).as_chunks_mut::<TEXEL_BYTES>();
        match orientation {
            2 | 6 => texels.chunks_exact_mut(columns).for_each(<[_]>::reverse),
            3 | 7 => texels.reverse(),
            _ => {
                let mut rows = texels.chunks_exact_mut(columns);
                while let (Some(top), Some(bottom)) = (rows.next(), rows.next_back()) {
                    top.swap_with_slice(bottom);
                }
            }
        }
    }
    (texels, turned)
}

fn transposed(stored: &[u8], [columns, rows]: [usize; 2]) -> Arc<[u8]> {
    let mut texels: Arc<[u8]> = iter::repeat_n(0, stored.len()).collect();
    let (target, _) = Arc::make_mut(&mut texels).as_chunks_mut::<TEXEL_BYTES>();
    let (source, _) = stored.as_chunks::<TEXEL_BYTES>();
    for (band, target) in target.chunks_mut(BAND * rows).enumerate() {
        for (row, line) in source.chunks_exact(columns).enumerate() {
            let places = target.iter_mut().skip(row).step_by(rows);
            for (place, texel) in places.zip(line.iter().skip(band * BAND)) {
                *place = *texel;
            }
        }
    }
    texels
}
