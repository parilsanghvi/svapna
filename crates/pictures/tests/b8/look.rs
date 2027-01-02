//! Reads a cleaned picture back, and its file's parts.

use image::ImageDecoder as _;
use svapna_pictures::{Clean, Format, Refusal, clean};

use crate::make::{CORNERS, Rgba, SIGNATURE, index};

pub struct Seen {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Seen {
    pub fn at(&self, x: u32, y: u32) -> Rgba {
        let start = (index(y) * index(self.width) + index(x)) * 4;
        self.rgba[start..start + 4].try_into().expect("a pixel")
    }

    pub fn pixels(&self) -> impl Iterator<Item = Rgba> + '_ {
        let (each, _) = self.rgba.as_chunks::<4>();
        each.iter().copied()
    }
}

pub fn seen(picture: &Clean) -> Seen {
    let (width, height, rgba) = match picture.format {
        Format::Png => read_png(&picture.bytes),
        Format::Jpeg => read_jpeg(&picture.bytes),
    };
    assert_eq!((width, height), (picture.width, picture.height));
    Seen {
        width,
        height,
        rgba,
    }
}

fn read_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("a PNG");
    let mut data = vec![0; reader.output_buffer_size().expect("a size")];
    let frame = reader.next_frame(&mut data).expect("its pixels");
    let rgba = match frame.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::Rgb => solid(&data),
        other => panic!("{other:?}"),
    };
    (frame.width, frame.height, rgba)
}

fn read_jpeg(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(bytes));
    let decoder = decoder.expect("a JPEG");
    let (width, height) = decoder.dimensions();
    let size = usize::try_from(decoder.total_bytes()).expect("a size");
    let mut data = vec![0; size];
    decoder.read_image(&mut data).expect("its pixels");
    (width, height, solid(&data))
}

fn solid(rgb: &[u8]) -> Vec<u8> {
    let (each, _) = rgb.as_chunks::<3>();
    each.iter()
        .flat_map(|[r, g, b]| [*r, *g, *b, 255])
        .collect()
}

#[track_caller]
pub fn near(found: Rgba, want: Rgba, what: &str) {
    let far = found.iter().zip(want).any(|(a, b)| a.abs_diff(b) > 8);
    assert!(!far, "{what}: {found:?}, not {want:?}");
}

/// Each corner has its own colour.
#[track_caller]
pub fn upright(picture: &Seen, what: &str) {
    let (right, bottom) = (picture.width - 1, picture.height - 1);
    let corners = [(0, 0), (right, 0), (0, bottom), (right, bottom)];
    for ((x, y), want) in corners.into_iter().zip(CORNERS) {
        near(picture.at(x, y), want, &format!("{what} at {x},{y}"));
    }
}

#[track_caller]
pub fn taken(file: &[u8], what: &str) -> Clean {
    let picture = clean(file).unwrap_or_else(|why| panic!("{what}: refused, {why:?}"));
    is_clean(&picture, what);
    picture
}

#[track_caller]
pub fn refused(file: &[u8], what: &str) -> Refusal {
    match clean(file) {
        Ok(picture) => panic!("{what}: taken, {picture:?}"),
        Err(why) => why,
    }
}

/// The names of a file's parts; fails on anything behind its end.
pub fn parts(picture: &Clean) -> Vec<String> {
    match picture.format {
        Format::Png => png_parts(&picture.bytes),
        Format::Jpeg => jpeg_parts(&picture.bytes),
    }
}

fn png_parts(bytes: &[u8]) -> Vec<String> {
    let mut rest = bytes.strip_prefix(&SIGNATURE).expect("a PNG");
    let mut names = Vec::new();
    while !rest.is_empty() {
        let (len, more) = rest.split_first_chunk::<4>().expect("a length");
        names.push(String::from_utf8_lossy(&more[..4]).into_owned());
        rest = &more[4 + index(u32::from_be_bytes(*len)) + 4..];
    }
    assert_eq!(names.last().map(String::as_str), Some("IEND"));
    names
}

fn jpeg_parts(bytes: &[u8]) -> Vec<String> {
    let mut rest = bytes.strip_prefix(&[0xFF, 0xD8]).expect("a JPEG");
    let mut names = Vec::new();
    loop {
        let [0xFF, marker, more @ ..] = rest else {
            panic!("no marker after {names:?}");
        };
        if *marker == 0xD9 {
            assert!(more.is_empty(), "{} bytes behind the end", more.len());
            return names;
        }
        let len = usize::from(u16::from_be_bytes([more[0], more[1]]));
        let body = &more[2..len];
        names.push(match marker {
            0xE0 if body.starts_with(b"JFIF\0") && body.len() == 14 => "JFIF".to_owned(),
            _ => format!("{marker:02X}"),
        });
        rest = &more[len..];
        if *marker == 0xDA {
            let end = rest
                .windows(2)
                .position(|pair| pair[0] == 0xFF && !matches!(pair[1], 0 | 0xD0..=0xD7));
            rest = &rest[end.expect("an end")..];
        }
    }
}

/// Holds for every picture that is taken: nothing but the picture in it, and IN6's limits.
#[track_caller]
pub fn is_clean(picture: &Clean, what: &str) {
    let allowed: &[&str] = match picture.format {
        Format::Png => &["IHDR", "PLTE", "tRNS", "IDAT", "IEND"],
        Format::Jpeg => &["JFIF", "DB", "C0", "C4", "DD", "DA"],
    };
    for name in parts(picture) {
        assert!(allowed.contains(&name.as_str()), "{what}: {name}");
    }
    let (long, short) = (
        picture.width.max(picture.height),
        picture.width.min(picture.height),
    );
    assert!(short > 0 && long <= 2_576, "{what}: {picture:?}");
    assert!(
        long.div_ceil(28) * short.div_ceil(28) <= 4_784,
        "{what}: {picture:?}"
    );
    assert!(picture.bytes.len() <= 2_097_152, "{what}: {picture:?}");
}

#[track_caller]
pub fn without(picture: &Clean, word: &str, what: &str) {
    let wide: Vec<u8> = word.bytes().flat_map(|byte| [byte, 0]).collect();
    for hidden in [word.as_bytes(), &wide] {
        let found = picture.bytes.windows(hidden.len()).any(|at| at == hidden);
        assert!(!found, "{what}: {word} is still there");
    }
}
