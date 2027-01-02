//! Reads and writes PNG (b8 PC IN5, IN6).

use png::{BitDepth, ColorType, Decoder, Encoder, Limits, Transformations};

use crate::shrink::{CHANNELS, Shrinker};
use crate::{Pixels, Refusal};

/// The most memory the library may take, over an interlaced picture of 17 million pixels at 16 bits a colour.
const MEMORY: usize = 160 * 1024 * 1024;

/// The pixels of a PNG that [`crate::parts::of_png`] let through, made smaller.
pub fn read(file: &[u8]) -> Result<Pixels, Refusal> {
    let mut decoder =
        Decoder::new_with_limits(std::io::Cursor::new(file), Limits { bytes: MEMORY });
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| Refusal::Unreadable)?;
    let (width, height) = reader.info().size();
    let (colour, depth) = reader.output_color_type();
    if depth != BitDepth::Eight {
        return Err(Refusal::Unreadable);
    }
    let mut shrinker = Shrinker::new(width, height);
    if reader.info().interlaced {
        let size = reader.output_buffer_size().ok_or(Refusal::Unreadable)?;
        let mut whole = vec![0; size];
        let frame = reader
            .next_frame(&mut whole)
            .map_err(|_| Refusal::Unreadable)?;
        for row in whole.chunks_exact(frame.line_size) {
            shrinker.push(&widened(row, colour)?);
        }
        return shrinker.finish();
    }
    for _ in 0..height {
        let row = reader.next_row().map_err(|_| Refusal::Unreadable)?;
        let row = row.ok_or(Refusal::Unreadable)?;
        shrinker.push(&widened(row.data(), colour)?);
    }
    shrinker.finish()
}

/// A row with four bytes for each pixel.
fn widened(row: &[u8], colour: ColorType) -> Result<Vec<u8>, Refusal> {
    Ok(match colour {
        ColorType::Rgba => row.to_vec(),
        ColorType::Rgb => wide(row, |[r, g, b]: [u8; 3]| [r, g, b, u8::MAX]),
        ColorType::Grayscale => wide(row, |[g]: [u8; 1]| [g, g, g, u8::MAX]),
        ColorType::GrayscaleAlpha => wide(row, |[g, a]: [u8; 2]| [g, g, g, a]),
        ColorType::Indexed => return Err(Refusal::Unreadable),
    })
}

fn wide<const N: usize>(row: &[u8], pixel: impl Fn([u8; N]) -> [u8; CHANNELS]) -> Vec<u8> {
    let (pixels, _) = row.as_chunks::<N>();
    pixels.iter().flat_map(|p| pixel(*p)).collect()
}

/// A PNG that holds the pixels and nothing else, without the fourth byte when every pixel is solid.
pub fn write(pixels: &Pixels) -> Result<Vec<u8>, Refusal> {
    let (each, _) = pixels.rgba.as_chunks::<CHANNELS>();
    let is_solid = each.iter().all(|[_, _, _, a]| *a == u8::MAX);
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, pixels.width, pixels.height);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_color(if is_solid {
        ColorType::Rgb
    } else {
        ColorType::Rgba
    });
    let narrow: Vec<u8>;
    let data = if is_solid {
        narrow = each.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]).collect();
        &narrow
    } else {
        &pixels.rgba
    };
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(data)?;
            writer.finish()
        })
        .map_err(|_| Refusal::Unreadable)?;
    Ok(bytes)
}
