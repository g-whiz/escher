use png::{BitDepth, ColorType, Compression, Encoder, Filter, SrgbRenderingIntent};

use crate::error::{Error, Result};

/// The bytes of each pixel that [`encode_compact_png`] takes, 8 bits a channel.
///
/// # Examples
///
/// ```
/// use escher_render::{PixelLayout, SrgbChunk, encode_compact_png};
///
/// let blue = [0, 0, 255, 128];
/// let file = encode_compact_png(1, 1, &blue, PixelLayout::Rgba, SrgbChunk::Written)?;
/// assert_eq!(file.get(1..4), Some(&b"PNG"[..]));
/// # Ok::<(), escher_render::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PixelLayout {
    /// Three bytes: red, green, and blue.
    Rgb,
    /// Four bytes: red, green, blue, and an alpha that is not multiplied into
    /// the colours.
    Rgba,
}

/// Whether the file of [`encode_compact_png`] names its colour space.
///
/// # Examples
///
/// ```
/// use escher_render::{PixelLayout, SrgbChunk, encode_compact_png};
///
/// let file = |chunk| encode_compact_png(1, 1, &[0, 0, 255], PixelLayout::Rgb, chunk);
/// assert!(file(SrgbChunk::Omitted)?.len() < file(SrgbChunk::Written)?.len());
/// # Ok::<(), escher_render::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SrgbChunk {
    /// The file has the sRGB chunk with the perceptual rendering intent.
    Written,
    /// The file has no colour chunk, so each viewer chooses the colour space.
    Omitted,
}

/// Encodes an image of 8-bit sRGB pixels as a PNG file in memory.
///
/// Use it on the pixels of [`Renderer::render`](crate::Renderer::render), or
/// on the bands of [`Renderer::render_rows`](crate::Renderer::render_rows)
/// joined in order. The buffer holds 3 bytes per pixel, red, green, and blue,
/// row by row from the top. The file has the colour type RGB, the bit depth
/// 8, and the sRGB chunk with the perceptual rendering intent, which tells a
/// viewer that the samples are in the sRGB colour space. It has no `gAMA` or
/// `cHRM` chunk. The function touches no file and returns the bytes of the PNG
/// file.
///
/// # Examples
///
/// ```
/// use escher_render::encode_png;
///
/// let file = encode_png(2, 1, &[255, 0, 0, 0, 0, 255])?;
/// assert_eq!(file.get(1..4), Some(&b"PNG"[..]));
/// # Ok::<(), escher_render::Error>(())
/// ```
///
/// # Errors
///
/// Returns an error of kind
/// [`ErrorKind::InvalidBuffer`](crate::ErrorKind::InvalidBuffer) when the
/// width or the height is 0 or the length of the buffer is not 3 times the
/// number of pixels, and of kind
/// [`ErrorKind::Encoding`](crate::ErrorKind::Encoding) when the PNG encoder
/// fails.
pub fn encode_png(width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>> {
    let mut file = Vec::new();
    let encoder = Encoder::new(&mut file, width, height);
    write_png(
        encoder,
        (width, height),
        pixels,
        PixelLayout::Rgb,
        SrgbChunk::Written,
    )?;
    Ok(file)
}

/// Encodes an image of 8-bit sRGB pixels with flat colours, such as an icon or
/// a picture of a window, as a small PNG file in memory.
///
/// It takes more time than [`encode_png`], because it compresses more, and it
/// filters no row, which suits flat colours and not photographs. The buffer
/// holds the pixels row by row from the top, in the given layout, and the file
/// has the same colour type and the bit depth 8.
///
/// # Examples
///
/// ```
/// use escher_render::{PixelLayout, SrgbChunk, encode_compact_png, encode_png};
///
/// let pixels = [90; 64 * 64 * 3];
/// let small = encode_compact_png(64, 64, &pixels, PixelLayout::Rgb, SrgbChunk::Written)?;
/// assert!(small.len() <= encode_png(64, 64, &pixels)?.len());
/// # Ok::<(), escher_render::Error>(())
/// ```
///
/// # Errors
///
/// Returns an error of kind
/// [`ErrorKind::InvalidBuffer`](crate::ErrorKind::InvalidBuffer) when the
/// width or the height is 0 or the length of the buffer does not match the
/// size and the layout, and of kind
/// [`ErrorKind::Encoding`](crate::ErrorKind::Encoding) when the PNG encoder
/// fails.
pub fn encode_compact_png(
    width: u32,
    height: u32,
    pixels: &[u8],
    layout: PixelLayout,
    chunk: SrgbChunk,
) -> Result<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = Encoder::new(&mut file, width, height);
    encoder.set_compression(Compression::High);
    encoder.set_filter(Filter::NoFilter);
    write_png(encoder, (width, height), pixels, layout, chunk)?;
    Ok(file)
}

fn write_png(
    mut encoder: Encoder<'_, &mut Vec<u8>>,
    (width, height): (u32, u32),
    pixels: &[u8],
    layout: PixelLayout,
    chunk: SrgbChunk,
) -> Result<()> {
    let (colour, channels) = match layout {
        PixelLayout::Rgb => (ColorType::Rgb, 3),
        PixelLayout::Rgba => (ColorType::Rgba, 4),
    };
    let expected = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|count| count.checked_mul(channels));
    let length = u64::try_from(pixels.len()).ok();
    if width == 0 || height == 0 || expected.is_none() || expected != length {
        return Err(Error::wrong_image(pixels.len(), width, height));
    }
    encoder.set_color(colour);
    encoder.set_depth(BitDepth::Eight);
    match chunk {
        SrgbChunk::Written => encoder.set_source_srgb(SrgbRenderingIntent::Perceptual),
        SrgbChunk::Omitted => {}
    }
    let mut writer = encoder.write_header().map_err(Error::encoding)?;
    writer.write_image_data(pixels).map_err(Error::encoding)?;
    writer.finish().map_err(Error::encoding)
}
