//! Walks through a file's parts without unpacking anything, and keeps only those that make the picture (b8 PC IN4).

use crate::{
    MAX_PIXELS, MAX_SCAN_PIXELS, MAX_SCANS, Pixels, Refusal, check_size, shrink::CHANNELS,
};

pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
pub const JPEG_START: [u8; 3] = [0xFF, 0xD8, 0xFF];

/// The chunks of a PNG that make the picture.
const KEPT_CHUNKS: [&[u8; 4]; 5] = [b"IHDR", b"PLTE", b"tRNS", b"IDAT", b"IEND"];

/// A JPEG's parts that make the picture, and what its other parts said about it.
pub struct JpegParts {
    pub file: Vec<u8>,
    pub turn: Turn,
}

/// Reads from a file's start, never past its end.
struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], Refusal> {
        let (taken, rest) = self.rest.split_at_checked(len).ok_or(Refusal::Unreadable)?;
        self.rest = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Refusal> {
        let (taken, rest) = self
            .rest
            .split_first_chunk::<N>()
            .ok_or(Refusal::Unreadable)?;
        self.rest = rest;
        Ok(*taken)
    }
}

/// The PNG with only the parts that make the picture, its size checked.
pub fn of_png(file: &[u8]) -> Result<Vec<u8>, Refusal> {
    let mut reader = Reader { rest: file };
    let mut kept = reader.take(PNG_SIGNATURE.len())?.to_vec();
    let mut before: [u8; 4] = [0; 4];
    let mut has_data = false;
    loop {
        let whole = reader.rest;
        let len = u32::from_be_bytes(reader.array()?);
        let name: [u8; 4] = reader.array()?;
        let len = usize::try_from(len).map_err(|_| Refusal::Unreadable)?;
        let body = reader.take(len)?;
        reader.take(4)?;
        let is_first = kept.len() == PNG_SIGNATURE.len();
        match &name {
            b"IHDR" if is_first => check_png_header(body)?,
            _ if is_first => return Err(Refusal::Unreadable),
            b"IHDR" => return Err(Refusal::Unreadable),
            b"IDAT" if has_data && &before != b"IDAT" => return Err(Refusal::Unreadable),
            b"IDAT" => has_data = true,
            b"IEND" if !has_data => return Err(Refusal::Unreadable),
            _ => {}
        }
        before = name;
        if KEPT_CHUNKS.contains(&&name) {
            let end = whole.len() - reader.rest.len();
            kept.extend_from_slice(whole.get(..end).unwrap_or_default());
        } else if name.first().is_some_and(u8::is_ascii_uppercase) {
            return Err(Refusal::Unreadable);
        }
        if &name == b"IEND" {
            return Ok(kept);
        }
    }
}

fn check_png_header(body: &[u8]) -> Result<(), Refusal> {
    let mut reader = Reader { rest: body };
    let width = u32::from_be_bytes(reader.array()?);
    let height = u32::from_be_bytes(reader.array()?);
    let [depth, _, _, _, interlaced] = reader.array()?;
    check_size(width, height, depth == 16 || interlaced != 0)
}

/// The JPEG up to its end with only the parts that make the picture, its size and scans checked.
pub fn of_jpeg(file: &[u8]) -> Result<JpegParts, Refusal> {
    let mut reader = Reader { rest: file };
    let mut kept = reader.take(2)?.to_vec();
    let mut turn = None;
    let mut frame = None;
    let mut scans = 0;
    loop {
        let [start] = reader.array()?;
        if start != 0xFF {
            return Err(Refusal::Unreadable);
        }
        let mut marker = 0xFF;
        while marker == 0xFF {
            [marker] = reader.array()?;
        }
        if marker == 0xD9 {
            if scans == 0 {
                return Err(Refusal::Unreadable);
            }
            kept.extend_from_slice(&[0xFF, marker]);
            return Ok(JpegParts {
                file: kept,
                turn: turn.unwrap_or_default(),
            });
        }
        let size: [u8; 2] = reader.array()?;
        let len = usize::from(u16::from_be_bytes(size))
            .checked_sub(2)
            .ok_or(Refusal::Unreadable)?;
        let body = reader.take(len)?;
        let is_kept = match marker {
            0xC0..=0xC2 if frame.is_none() => {
                frame = Some(read_frame(body, marker == 0xC2)?);
                true
            }
            0xDA => {
                scans += 1;
                frame
                    .as_ref()
                    .ok_or(Refusal::Unreadable)?
                    .check_scan(scans, body)?;
                true
            }
            0xC4 | 0xDB | 0xDD => true,
            0xEE => body.starts_with(b"Adobe"),
            0xE1 => {
                turn = turn.or_else(|| turn_of(body));
                false
            }
            0xE0..=0xEF | 0xFE => false,
            _ => return Err(Refusal::Unreadable),
        };
        if is_kept {
            kept.extend_from_slice(&[0xFF, marker]);
            kept.extend_from_slice(&size);
            kept.extend_from_slice(body);
        }
        if marker == 0xDA {
            kept.extend_from_slice(reader.take(scan_length(reader.rest))?);
        }
    }
}

/// How many bytes go until the next marker that ends a scan's data.
fn scan_length(data: &[u8]) -> usize {
    data.windows(2)
        .position(|pair| matches!(pair, [0xFF, next] if !matches!(next, 0x00 | 0xD0..=0xD7 | 0xFF)))
        .unwrap_or(data.len())
}

/// What a JPEG's header says about its size.
struct Frame {
    pixels: u64,
    colours: u8,
    is_progressive: bool,
}

impl Frame {
    /// Refuses a scan that makes the picture take too much time or memory.
    fn check_scan(&self, scans: u32, body: &[u8]) -> Result<(), Refusal> {
        if scans > MAX_SCANS {
            return Err(Refusal::Unreadable);
        }
        // Colours that come one after the other are all held until the last one.
        let is_split = body.first().is_some_and(|colours| *colours < self.colours);
        let is_heavy = is_split && !self.is_progressive && self.pixels > MAX_PIXELS / 3;
        if is_heavy || u64::from(scans) * self.pixels > MAX_SCAN_PIXELS {
            return Err(Refusal::TooManyPixels);
        }
        Ok(())
    }
}

fn read_frame(body: &[u8], is_progressive: bool) -> Result<Frame, Refusal> {
    let mut reader = Reader { rest: body };
    let [depth] = reader.array()?;
    let height = u16::from_be_bytes(reader.array()?);
    let width = u16::from_be_bytes(reader.array()?);
    let [colours] = reader.array()?;
    if depth != 8 || !matches!(colours, 1 | 3 | 4) {
        return Err(Refusal::Unreadable);
    }
    check_size(
        u32::from(width),
        u32::from(height),
        is_progressive || colours == 4,
    )?;
    Ok(Frame {
        pixels: u64::from(width) * u64::from(height),
        colours,
        is_progressive,
    })
}

/// How a JPEG says it has to be turned, by the number its camera wrote (1 to 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn(u16);

impl Default for Turn {
    fn default() -> Self {
        Self(1)
    }
}

impl Turn {
    /// The picture as it should stand.
    pub fn apply(self, from: Pixels) -> Pixels {
        let Self(turn) = self;
        if turn <= 1 || turn > 8 {
            return from;
        }
        let (old_width, old_height) = (from.width, from.height);
        let (width, height) = if turn >= 5 {
            (old_height, old_width)
        } else {
            (old_width, old_height)
        };
        let (right, bottom) = (old_width - 1, old_height - 1);
        let (pixels, _) = from.rgba.as_chunks::<CHANNELS>();
        let mut rgba = Vec::with_capacity(from.rgba.len());
        for y in 0..height {
            for x in 0..width {
                let (old_x, old_y) = match turn {
                    2 => (right - x, y),
                    3 => (right - x, bottom - y),
                    4 => (x, bottom - y),
                    5 => (y, x),
                    6 => (y, bottom - x),
                    7 => (right - y, bottom - x),
                    _ => (right - y, x),
                };
                let at = u64::from(old_y) * u64::from(old_width) + u64::from(old_x);
                let pixel = usize::try_from(at).ok().and_then(|at| pixels.get(at));
                rgba.extend_from_slice(pixel.unwrap_or(&[0; CHANNELS]));
            }
        }
        Pixels {
            width,
            height,
            rgba,
        }
    }
}

/// The turn flag in an EXIF part: the tag 0x0112 of its first list.
fn turn_of(body: &[u8]) -> Option<Turn> {
    let tiff = body.strip_prefix(b"Exif\0\0")?;
    let is_little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let short = |at: usize| -> Option<u16> {
        let bytes = *tiff.get(at..)?.first_chunk::<2>()?;
        Some(if is_little {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    };
    let long = |at: usize| -> Option<u32> {
        let bytes = *tiff.get(at..)?.first_chunk::<4>()?;
        Some(if is_little {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    };
    let list = usize::try_from(long(4)?).ok()?;
    let entries = list.checked_add(2)?;
    (0..usize::from(short(list)?))
        .filter_map(|i| entries.checked_add(i * 12))
        .find(|at| short(*at) == Some(0x0112))
        .and_then(|at| short(at.checked_add(8)?))
        .filter(|turn| (1..=8).contains(turn))
        .map(Turn)
}
