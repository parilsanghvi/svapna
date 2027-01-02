//! Reads and writes JPEG (b8 PC IN5, IN6).

use std::io::Cursor;

use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
use image::{ColorType, ExtendedColorType, ImageDecoder};

use crate::parts::JpegParts;
use crate::shrink::{CHANNELS, Shrinker};
use crate::{Pixels, Refusal};

/// The pixels of a JPEG that [`crate::parts::of_jpeg`] let through, made smaller.
pub fn read(parts: &JpegParts) -> Result<Pixels, Refusal> {
    let unreadable = |_| Refusal::Unreadable;
    let decoder = JpegDecoder::new(Cursor::new(&parts.file)).map_err(unreadable)?;
    let (width, height) = decoder.dimensions();
    let bytes_each = match decoder.color_type() {
        ColorType::L8 => 1,
        ColorType::Rgb8 => 3,
        _ => return Err(Refusal::Unreadable),
    };
    let size = usize::try_from(decoder.total_bytes()).map_err(|_| Refusal::Unreadable)?;
    let mut whole = vec![0; size];
    decoder.read_image(&mut whole).map_err(unreadable)?;
    let row_bytes = usize::try_from(width).map_err(|_| Refusal::Unreadable)? * bytes_each;
    let mut shrinker = Shrinker::new(width, height);
    for row in whole.chunks_exact(row_bytes) {
        shrinker.push(&widened(row, bytes_each));
    }
    shrinker.finish()
}

fn widened(row: &[u8], bytes_each: usize) -> Vec<u8> {
    row.chunks_exact(bytes_each)
        .flat_map(|pixel| match pixel {
            [r, g, b] => [*r, *g, *b, u8::MAX],
            [g] => [*g, *g, *g, u8::MAX],
            _ => [0; CHANNELS],
        })
        .collect()
}

/// A JPEG of the pixels on white, and nothing else.
pub fn write(pixels: &Pixels, quality: u8) -> Result<Vec<u8>, Refusal> {
    let (each, _) = pixels.rgba.as_chunks::<CHANNELS>();
    let rgb: Vec<u8> = each
        .iter()
        .flat_map(|[r, g, b, a]| [r, g, b].map(|part| on_white(*part, *a)))
        .collect();
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode(&rgb, pixels.width, pixels.height, ExtendedColorType::Rgb8)
        .map_err(|_| Refusal::Unreadable)?;
    Ok(bytes)
}

fn on_white(part: u8, solid: u8) -> u8 {
    let (part, solid) = (u32::from(part), u32::from(solid));
    let mixed = (part * solid + 255 * (255 - solid) + 127) / 255;
    u8::try_from(mixed).unwrap_or(u8::MAX)
}
