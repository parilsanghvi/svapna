//! How a large picture gets smaller, in pixels and in bytes.

use std::cell::RefCell;

use image::ExtendedColorType;
use image::codecs::jpeg::JpegEncoder;
use svapna_pictures::{Clean, Format, Refusal};

use crate::look::{refused, seen, taken};
use crate::make::{Dice, Kind, Png, Rgba, index, jpeg, quarters};

fn size(picture: &Clean) -> (u32, u32) {
    (picture.width, picture.height)
}

/// T-PC-09 (IN6): the largest size within both limits, for a PNG and a JPEG; one that fits stays as it is.
#[test]
fn t09_pixels() {
    let rows = [
        ((2_576, 1_449), (2_576, 1_449)),
        ((3_840, 2_160), (2_576, 1_449)),
        ((2_160, 3_840), (1_449, 2_576)),
        ((2_576, 2_576), (1_932, 1_932)),
        ((4_000, 3_000), (2_212, 1_659)),
        ((100, 100), (100, 100)),
    ];
    for (from, want) in rows {
        let png = Png::of(from, (2, 8), quarters(from.0, from.1)).file();
        let photo = jpeg(from, Kind::Plain, quarters(from.0, from.1));
        for file in [png, photo] {
            let found = size(&taken(&file, "a size"));
            let near = |found: u32, want: u32| found == want || found + 1 == want;
            assert!(
                near(found.0, want.0) && near(found.1, want.1),
                "{from:?}: {found:?}, not {want:?}"
            );
            if from == want {
                assert_eq!(found, want);
            }
        }
    }
    let wide = Png::of((2_577, 1_000), (2, 8), quarters(2_577, 1_000)).file();
    let wide = taken(&wide, "2,577x1,000");
    assert_eq!(wide.width, 2_576);
    assert!((999..=1_000).contains(&wide.height), "{wide:?}");
}

/// T-PC-09 (IN6): every size ends within both limits and keeps its shape, and the next larger one wouldn't fit.
#[test]
fn t09_any_size() {
    let mut dice = Dice::new(9);
    for _ in 0..60 {
        let side = |dice: &mut Dice| u32::try_from(dice.below(4_000) + 1).expect("small");
        let (width, height) = (side(&mut dice), side(&mut dice));
        let png = Png::of_rows((width, height), (0, 1), |_| {
            vec![0; index(width.div_ceil(8))]
        });
        let what = format!("{width}x{height}");
        let picture = taken(&png.file(), &what);
        let (long, short) = (width.max(height), width.min(height));
        let fits = |a: u32, b: u32| a <= 2_576 && a.div_ceil(28) * b.div_ceil(28) <= 4_784;
        if fits(long, short) {
            assert_eq!(size(&picture), (width, height), "{what}");
            continue;
        }
        let found = picture.width.max(picture.height);
        let exact = |side: u32| f64::from(short) * f64::from(side) / f64::from(long);
        let other = f64::from(picture.width.min(picture.height));
        assert!((other - exact(found)).abs() <= 1.0, "{what}: {picture:?}");
        let next = exact(found + 2).ceil();
        let squares = f64::from((found + 2).div_ceil(28)) * (next / 28.0).ceil();
        assert!(
            found + 2 > 2_576 || squares > 4_784.0,
            "{what}: {picture:?}"
        );
    }
}

/// Grey noise around the middle; `reach` 128 is full noise.
fn noise((width, height): (u32, u32), reach: u32) -> Png {
    let dice = RefCell::new(Dice::new(7));
    Png::of_rows((width, height), (2, 8), |_| {
        let mut dice = dice.borrow_mut();
        let part = |byte: u8| {
            let value = 128 - reach + u32::from(byte) * reach * 2 / 256;
            u8::try_from(value).expect("a colour")
        };
        dice.bytes(index(width) * 3).into_iter().map(part).collect()
    })
}

/// The quality a JPEG was written at, by its first table of steps.
fn quality_of(bytes: &[u8]) -> u8 {
    let table = |bytes: &[u8]| {
        let at = bytes.windows(2).position(|at| at == [0xFF, 0xDB]);
        let at = at.expect("a table");
        bytes[at + 4..at + 69].to_vec()
    };
    let of = |quality: u8| {
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, quality)
            .encode(&[0; 3], 1, 1, ExtendedColorType::Rgb8)
            .expect("a pixel");
        table(&out)
    };
    let own = table(bytes);
    let found = (1..=100).find(|quality| of(*quality) == own);
    found.expect("a quality")
}

const ROOM: (u32, u32) = (1_700, 1_700);

/// T-PC-09 (IN6): a PNG over 2 MB becomes a JPEG at 90, then 80, then 70, and one that is still over is refused.
#[test]
fn t09_bytes() {
    for (reach, want) in [(14, 90), (30, 80), (50, 70)] {
        let what = format!("noise of {reach}");
        let picture = taken(&noise(ROOM, reach).file(), &what);
        assert_eq!(picture.format, Format::Jpeg, "{what}");
        assert_eq!(quality_of(&picture.bytes), want, "{what}: {picture:?}");
        assert_eq!(size(&picture), ROOM);
    }
    assert_eq!(
        refused(&noise(ROOM, 128).file(), "all noise"),
        Refusal::StaysTooLarge
    );
}

/// T-PC-09 (IN6): a JPEG is written anew at the same steps.
#[test]
fn t09_bytes_of_a_jpeg() {
    let file = |reach: u32, quality: u8| {
        let mut rgb = Vec::new();
        let mut dice = Dice::new(5);
        for byte in dice.bytes(index(ROOM.0) * index(ROOM.1) * 3) {
            let value = 128 - reach + u32::from(byte) * reach * 2 / 256;
            rgb.push(u8::try_from(value).expect("a colour"));
        }
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, quality)
            .encode(&rgb, ROOM.0, ROOM.1, ExtendedColorType::Rgb8)
            .expect("a JPEG");
        out
    };
    for (reach, want) in [(14, 90), (30, 80), (50, 70)] {
        let what = format!("noise of {reach}");
        let picture = taken(&file(reach, 95), &what);
        assert_eq!(quality_of(&picture.bytes), want, "{what}: {picture:?}");
    }
    assert_eq!(refused(&file(127, 90), "all noise"), Refusal::StaysTooLarge);
}

/// T-PC-09 (IN6): a see-through PNG over 2 MB becomes a JPEG with white where one could see through.
#[test]
fn t09_see_through() {
    let noise = RefCell::new(Dice::new(3));
    let pixel = |x: u32, _: u32| -> Rgba {
        let byte = noise.borrow_mut().byte();
        match x {
            0..300 => [255, 0, 0, 0],
            300..400 => [0, 0, 0, 128],
            _ => [byte, byte / 2, byte / 3, 255],
        }
    };
    let file = Png::of((1_500, 1_500), (6, 8), pixel).file();
    let picture = taken(&file, "see-through");
    assert_eq!(picture.format, Format::Jpeg, "{picture:?}");
    let found = seen(&picture);
    for y in 0..1_500 {
        crate::look::near(found.at(100, y), [255; 4], "see-through");
        crate::look::near(found.at(350, y), [127, 127, 127, 255], "half");
    }
}
