//! Turns a picture file nobody vouches for into a small, clean one: no hidden data, upright, within the models' limits (b8 PC IN2 to IN7).

mod jpeg;
mod parts;
mod pngs;
mod shrink;

use std::fmt;

/// The most bytes of a picture that is taken in (IN2).
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// The most pixels a side (IN2).
pub const MAX_SIDE: u32 = 8_192;
/// The most pixels in all (IN2).
pub const MAX_PIXELS: u64 = 34_000_000;
/// The most scans of a JPEG (IN4).
pub const MAX_SCANS: u32 = 100;
/// The most scans times pixels of a JPEG (IN4).
pub const MAX_SCAN_PIXELS: u64 = 400_000_000;
/// The most bytes of a cleaned picture (IN6).
pub const MAX_CLEAN_BYTES: usize = 2 * 1024 * 1024;
/// The longer side of a cleaned picture at most (IN6).
pub const MAX_CLEAN_SIDE: u32 = 2_576;
/// The squares a cleaned picture covers at most (IN6).
pub const MAX_SQUARES: u32 = 4_784;
/// A square's side in pixels.
pub const SQUARE: u32 = 28;

/// The qualities a JPEG is written at, until it fits (IN6).
const QUALITIES: [u8; 3] = [90, 80, 70];

/// What a cleaned picture's file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// A PNG.
    Png,
    /// A JPEG.
    Jpeg,
}

/// A cleaned picture.
#[derive(Clone, PartialEq, Eq)]
pub struct Clean {
    /// What the file is.
    pub format: Format,
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The whole file.
    pub bytes: Vec<u8>,
}

impl fmt::Debug for Clean {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Clean")
            .field("format", &self.format)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("len", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

/// Why a picture is refused (IN2 to IN6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Neither a PNG nor a JPEG.
    NotAPicture,
    /// Over [`MAX_BYTES`].
    TooManyBytes,
    /// Too many pixels, a side or in all.
    TooManyPixels,
    /// Cut off, damaged, or made in a way that isn't read.
    Unreadable,
    /// Still over [`MAX_CLEAN_BYTES`] at the lowest quality.
    StaysTooLarge,
}

/// Pixels of a picture that is small enough, four bytes each: red, green, blue and how solid it is.
struct Pixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Cleans one picture.
/// # Errors
/// [`Refusal`], with nothing unpacked when the file's parts alone give the reason.
pub fn clean(file: &[u8]) -> Result<Clean, Refusal> {
    if file.len() > MAX_BYTES {
        return Err(Refusal::TooManyBytes);
    }
    if file.starts_with(&parts::PNG_SIGNATURE) {
        let pixels = pngs::read(&parts::of_png(file)?)?;
        return match pngs::write(&pixels)? {
            bytes if bytes.len() <= MAX_CLEAN_BYTES => Ok(pixels.into_clean(Format::Png, bytes)),
            _ => as_jpeg(pixels),
        };
    }
    if file.starts_with(&parts::JPEG_START) {
        let parts = parts::of_jpeg(file)?;
        return as_jpeg(parts.turn.apply(jpeg::read(&parts)?));
    }
    Err(Refusal::NotAPicture)
}

fn as_jpeg(pixels: Pixels) -> Result<Clean, Refusal> {
    for quality in QUALITIES {
        let bytes = jpeg::write(&pixels, quality)?;
        if bytes.len() <= MAX_CLEAN_BYTES {
            return Ok(pixels.into_clean(Format::Jpeg, bytes));
        }
    }
    Err(Refusal::StaysTooLarge)
}

impl Pixels {
    fn into_clean(self, format: Format, bytes: Vec<u8>) -> Clean {
        Clean {
            format,
            width: self.width,
            height: self.height,
            bytes,
        }
    }
}

/// Refuses a size that is over the limits, half as many pixels where unpacking takes more memory.
fn check_size(width: u32, height: u32, is_heavy: bool) -> Result<(), Refusal> {
    if width == 0 || height == 0 {
        return Err(Refusal::Unreadable);
    }
    let most = if is_heavy { MAX_PIXELS / 2 } else { MAX_PIXELS };
    let is_over = width > MAX_SIDE || height > MAX_SIDE;
    if is_over || u64::from(width) * u64::from(height) > most {
        return Err(Refusal::TooManyPixels);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Refusal, clean};

    #[test]
    fn an_empty_file_is_no_picture() {
        assert_eq!(clean(b""), Err(Refusal::NotAPicture));
    }
}
