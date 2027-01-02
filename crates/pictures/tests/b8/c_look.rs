//! A cleaned picture still looks as it did, and stands upright.

use svapna_pictures::{Format, Refusal, clean};

use crate::look::{near, parts, seen, taken, upright};
use crate::make::{
    CORNERS, GREEN, Kind, Png, RED, YELLOW, chunk, exif, jpeg, photo, quarters, with_segments,
};

/// T-PC-07 (IN5, PC-A2): each of the eight turns stands upright, in both byte orders, and its size is the turned one.
#[test]
fn t07_the_eight_turns() {
    for turn in 1..=8 {
        let what = format!("turn {turn}");
        let picture = taken(&photo((96, 64), turn, Kind::Plain, "x"), &what);
        assert_eq!((picture.width, picture.height), (96, 64), "{what}");
        upright(&seen(&picture), &what);
        assert!(!parts(&picture).contains(&"E1".to_owned()), "{what}");
    }
    // A mirrored turn shows only when all four corners differ: this one would pass as another.
    let wrong = jpeg((96, 64), Kind::Plain, |x, y| quarters(96, 64)(95 - x, y));
    let found = seen(&taken(&wrong, "mirrored"));
    assert!(found.at(0, 0)[0] < 60, "{:?}", found.at(0, 0));
}

/// T-PC-07 (IN5, IN6): a large photo is made smaller and turned.
#[test]
fn t07_a_large_photo() {
    let file = photo((3_000, 4_000), 6, Kind::Halved, "x");
    let picture = taken(&file, "4,000x3,000, turned");
    assert_eq!((picture.width, picture.height), (1_659, 2_212));
    upright(&seen(&picture), "4,000x3,000, turned");
}

/// T-PC-07 (IN5): a flag that doesn't exist, and one in a broken part, turn nothing and refuse nothing.
#[test]
fn t07_odd_flags() {
    let plain = jpeg((96, 64), Kind::Plain, quarters(96, 64));
    let good = exif(6, false, "x");
    let mut rows: Vec<(String, Vec<u8>)> = [0, 9, 0xFFFF]
        .map(|flag| (format!("flag {flag}"), exif(flag, true, "x")))
        .into();
    for cut in [0, 5, 6, 8, 12, 14, 15, 16, 23, 24, 25] {
        rows.push((format!("cut at {cut}"), good[..cut].to_vec()));
    }
    let mut far = good.clone();
    far[10..14].fill(0xFF);
    rows.push(("a list out of the part".to_owned(), far));
    let mut order = good.clone();
    order[6..8].copy_from_slice(b"XX");
    rows.push(("no byte order".to_owned(), order));
    for (what, part) in rows {
        let file = with_segments(&plain, &[(0xE1, part)]);
        let picture = taken(&file, &what);
        assert_eq!((picture.width, picture.height), (96, 64), "{what}");
        upright(&seen(&picture), &what);
    }
}

fn packed(bits: u32, width: u32, sample: impl Fn(u32) -> u8) -> Vec<u8> {
    let each = 8 / bits;
    let byte = |start: u32| {
        let byte = (0..each).fold(0, |byte: u32, at| {
            let x = start * each + at;
            byte << bits | if x < width { u32::from(sample(x)) } else { 0 }
        });
        u8::try_from(byte).expect("eight bits")
    };
    (0..width.div_ceil(each)).map(byte).collect()
}

/// T-PC-08 (IN5): every ordinary kind of PNG is taken with its colours, and its turn flag changes nothing.
#[test]
fn t08_png_kinds() {
    const SIZE: (u32, u32) = (50, 34);
    let pixel = quarters(50, 34);
    let corner = |x: u32, y: u32| u8::from(x >= 25) + 2 * u8::from(y >= 17);
    let palette = CORNERS.map(|[r, g, b, _]| [r, g, b]).concat();
    let of_palette = |bits: u8| {
        let mut png = Png::of_rows(SIZE, (3, bits), |y| {
            packed(u32::from(bits), 50, |x| corner(x, y))
        });
        png.palette.clone_from(&palette);
        png
    };
    let mut flagged = Png::of(SIZE, (2, 8), &pixel);
    flagged.extra = chunk(*b"eXIf", &exif(6, false, "x")[6..]);
    let rows = [
        ("RGB", Png::of(SIZE, (2, 8), &pixel)),
        ("RGBA", Png::of(SIZE, (6, 8), &pixel)),
        ("RGB, 16 bits", Png::of(SIZE, (2, 16), &pixel)),
        ("RGBA, 16 bits", Png::of(SIZE, (6, 16), &pixel)),
        ("palette, 8 bits", of_palette(8)),
        ("palette, 4 bits", of_palette(4)),
        ("palette, 2 bits", of_palette(2)),
        ("interlaced", Png::interlaced(SIZE, (2, 8), &pixel)),
        (
            "interlaced, 16 bits",
            Png::interlaced(SIZE, (6, 16), &pixel),
        ),
        ("a turn flag", flagged),
    ];
    for (what, png) in rows {
        let picture = taken(&png.file(), what);
        assert_eq!(picture.format, Format::Png, "{what}");
        assert_eq!((picture.width, picture.height), SIZE, "{what}");
        upright(&seen(&picture), what);
    }

    let mut partly = of_palette(8);
    partly.see_through = vec![255, 0, 128];
    let found = seen(&taken(&partly.file(), "a see-through colour"));
    near(found.at(0, 0), RED, "solid");
    assert_eq!(found.at(49, 0), [0; 4]);
    near(found.at(0, 33), [30, 50, 200, 128], "half");
    near(found.at(49, 33), YELLOW, "solid");

    let grey = |x: u32, _: u32| if x < 25 { [0, 0, 0, 255] } else { [255; 4] };
    let bits = Png::of_rows(SIZE, (0, 1), |_| packed(1, 50, |x| u8::from(x >= 25)));
    let rows = [
        ("1 bit", bits),
        ("grey", Png::of(SIZE, (0, 8), grey)),
        ("grey, 16 bits", Png::of(SIZE, (0, 16), grey)),
        ("grey with alpha", Png::of(SIZE, (4, 8), grey)),
    ];
    for (what, png) in rows {
        let found = seen(&taken(&png.file(), what));
        assert_eq!(found.at(0, 0), [0, 0, 0, 255], "{what}");
        assert_eq!(found.at(49, 33), [255; 4], "{what}");
    }
}

/// T-PC-08 (IN5): the still picture of a moving PNG is the one taken, also when it isn't part of the film.
#[test]
fn t08_a_moving_png() {
    let size = [0, 0, 0, 50, 0, 0, 0, 34, 0, 0, 0, 0, 0, 0, 0, 0];
    let frame = |at: u8| [&[0, 0, 0, at][..], &size, &[0, 1, 0, 1, 0, 0]].concat();
    let film = Png::of((50, 34), (2, 8), |_, _| [9, 8, 7, 255]);
    let mut png = Png::of((50, 34), (2, 8), quarters(50, 34));
    png.extra = chunk(*b"acTL", &[0, 0, 0, 1, 0, 0, 0, 0]);
    png.late = [
        chunk(*b"fcTL", &frame(0)),
        chunk(*b"fdAT", &[&[0, 0, 0, 1][..], &film.data].concat()),
    ]
    .concat();
    let picture = taken(&png.file(), "the film's own still");
    upright(&seen(&picture), "the film's own still");
}

/// T-PC-08 (IN5, IN6): every ordinary kind of JPEG keeps its colours; only CMYK may be refused.
#[test]
fn t08_jpeg_kinds() {
    let pixel = quarters(128, 96);
    for (what, kind) in [
        ("plain", Kind::Plain),
        ("colours halved", Kind::Halved),
        ("progressive", Kind::Progressive(4)),
        ("progressive, 100 scans", Kind::Progressive(100)),
    ] {
        let picture = taken(&jpeg((128, 96), kind, &pixel), what);
        assert_eq!((picture.width, picture.height), (128, 96), "{what}");
        upright(&seen(&picture), what);
    }
    let grey = jpeg((128, 96), Kind::Grey, |x, _| {
        [if x < 64 { 20 } else { 235 }; 4]
    });
    let found = seen(&taken(&grey, "grey"));
    near(found.at(0, 0), [20, 20, 20, 255], "grey");
    near(found.at(127, 95), [235, 235, 235, 255], "grey");
    let cmyk = jpeg((128, 96), Kind::Cmyk, &pixel);
    match clean(&cmyk) {
        Ok(picture) => upright(&seen(&picture), "CMYK"),
        Err(why) => assert_eq!(why, Refusal::Unreadable),
    }
}

/// T-PC-08 (IN6): one pixel stays one pixel, and a thin line never ends 0 high.
#[test]
fn t08_the_smallest() {
    let one = taken(&Png::of((1, 1), (2, 8), |_, _| GREEN).file(), "1x1");
    assert_eq!((one.width, one.height), (1, 1));
    assert_eq!(seen(&one).at(0, 0), GREEN);
    let one = taken(&jpeg((1, 1), Kind::Plain, |_, _| GREEN), "1x1");
    near(seen(&one).at(0, 0), GREEN, "1x1");
    let line = Png::of((8_192, 1), (2, 8), quarters(8_192, 1));
    let line = taken(&line.file(), "8,192x1");
    assert_eq!((line.width, line.height), (2_576, 1));
    near(seen(&line).at(0, 0), RED, "left");
    near(seen(&line).at(2_575, 0), GREEN, "right");
    let line = Png::of((1, 8_192), (2, 8), |_, _| RED);
    let line = taken(&line.file(), "1x8,192");
    assert_eq!((line.width, line.height), (1, 2_576));
}
