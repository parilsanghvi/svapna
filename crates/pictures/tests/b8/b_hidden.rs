//! What isn't picture doesn't survive.

use svapna_pictures::Format;

use crate::look::{parts, seen, taken, without};
use crate::make::{BLUE, Kind, Png, chunk, photo, quarters, zlib};

const WORD: &str = "LEAK-7";

/// T-PC-06 (IN5, PN2, PC-A2): a photo's place, time, camera, comment, preview, profile, maker's data and XMP go, and so does a second picture and a film behind its end.
#[test]
fn t06_a_jpeg() {
    for turn in 1..=8 {
        for kind in [Kind::Plain, Kind::Halved, Kind::Progressive(4)] {
            let mut file = photo((96, 64), turn, kind, WORD);
            assert!(
                file.windows(WORD.len())
                    .filter(|at| *at == WORD.as_bytes())
                    .count()
                    >= 9
            );
            file.extend(photo((32, 32), 1, Kind::Plain, WORD));
            file.extend(format!("\0\0\0\x18ftypmp42{WORD}-film").into_bytes());
            let picture = taken(&file, "a photo");
            assert_eq!(picture.format, Format::Jpeg);
            without(&picture, WORD, "a photo");
            for part in ["Exif", "ICC_PROFILE", "http", "Photoshop", "ftyp"] {
                without(&picture, part, "a photo");
            }
        }
    }
}

/// T-PC-06 (IN5, PN2, PC-A2): a PNG's text, packed text, flag, profile, time, unknown parts, film and what stands behind its end go.
#[test]
fn t06_a_png() {
    let words = format!("note\0{WORD}-text");
    let packed = zlib(format!("{WORD}-packed").repeat(9).as_bytes(), 1);
    let frame = |at: u8| {
        let size = [0, 0, 0, 32, 0, 0, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0];
        [&[0, 0, 0, at][..], &size, &[0, 1, 0, 1, 0, 0]].concat()
    };
    let film = Png::of((32, 32), (2, 8), |_, _| [9, 8, 7, 255]);
    let mut png = Png::of((32, 32), (2, 8), quarters(32, 32));
    png.extra = [
        chunk(*b"tEXt", words.as_bytes()),
        chunk(*b"zTXt", &[&b"note\0\0"[..], &packed].concat()),
        chunk(*b"iTXt", format!("note\0\0\0en\0\0{WORD}-itxt").as_bytes()),
        chunk(*b"eXIf", format!("MM\0*{WORD}-exif").as_bytes()),
        chunk(*b"iCCP", &[&b"profile\0\0"[..], &packed].concat()),
        chunk(*b"tIME", &[7, 0xEA, 12, 31, 23, 59, 58]),
        chunk(*b"leAk", format!("{WORD}-unknown").as_bytes()),
        chunk(*b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]),
        chunk(*b"fcTL", &frame(0)),
    ]
    .concat();
    png.late = [
        chunk(*b"fcTL", &frame(1)),
        chunk(*b"fdAT", &[&[0, 0, 0, 2][..], &film.data].concat()),
        chunk(*b"tEXt", words.as_bytes()),
    ]
    .concat();
    png.behind = format!("{WORD}-behind").into_bytes();
    let picture = taken(&png.file(), "a PNG");
    assert_eq!(parts(&picture), ["IHDR", "IDAT", "IEND"]);
    without(&picture, WORD, "a PNG");
    assert!(!picture.bytes.windows(packed.len()).any(|at| at == packed));
    let still = seen(&picture);
    assert!(still.pixels().all(|[r, g, b, _]| [r, g, b] != [9, 8, 7]));
}

/// T-PC-06 (IN5): a fully see-through pixel holds no colour, as RGBA, grey, 16 bits, interlaced, in a palette and by one see-through colour.
#[test]
fn t06_see_through() {
    let hidden = |x: u32, _: u32| if x < 20 { [251, 3, 7, 0] } else { BLUE };
    let size = (40, 30);
    let mut palette = Png::of_rows(size, (3, 8), |_| {
        (0..40).map(|x| u8::from(x >= 20)).collect()
    });
    palette.palette = vec![251, 3, 7, 30, 50, 200];
    palette.see_through = vec![0];
    let mut one_colour = Png::of(size, (2, 8), hidden);
    one_colour.see_through = vec![0, 251, 0, 3, 0, 7];
    let rows = [
        ("RGBA", Png::of(size, (6, 8), hidden)),
        ("16 bits", Png::of(size, (6, 16), hidden)),
        ("grey", Png::of(size, (4, 8), hidden)),
        ("interlaced", Png::interlaced(size, (6, 8), hidden)),
        ("palette", palette),
        ("one colour", one_colour),
    ];
    for (what, png) in rows {
        let picture = taken(&png.file(), what);
        assert_eq!(picture.format, Format::Png, "{what}");
        let found = seen(&picture);
        for y in 0..30 {
            for x in 0..20 {
                assert_eq!(found.at(x, y), [0; 4], "{what} at {x},{y}");
            }
            assert_eq!(found.at(39, y)[3], 255, "{what}");
        }
    }
}

/// T-PC-06 (IN5): made smaller, no pixel at the edge of the see-through part takes on any of its hidden colour.
#[test]
fn t06_see_through_edge() {
    let hidden = |x: u32, y: u32| {
        if (x + y / 3) % 901 < 450 {
            [255, 0, 0, 0]
        } else {
            [0, 0, 240, 255]
        }
    };
    let file = Png::of((4_000, 3_000), (6, 8), hidden).file();
    let picture = taken(&file, "4,000x3,000");
    assert_eq!((picture.width, picture.height), (2_212, 1_659));
    let found = seen(&picture);
    let mut edges = 0;
    for [r, g, b, a] in found.pixels() {
        assert_eq!([r, g], [0, 0], "{:?}", [r, g, b, a]);
        assert!(a == 0 && b == 0 || a > 0 && b >= 238, "{b} at {a}");
        edges += u32::from(a > 0 && a < 255);
    }
    assert!(edges > 1_000, "{edges}");
}
