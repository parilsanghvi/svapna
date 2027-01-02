//! Files made to hurt: none panics, hangs, takes much memory or gets something past the cleaning.

use std::panic::catch_unwind;
use std::time::{Duration, Instant};

use svapna_pictures::{Refusal, clean};

use crate::look::{is_clean, refused, seen, taken, upright, without};
use crate::make::{
    Dice, Kind, Png, RED, SIGNATURE, chunk, claims, crc, in_scans, index, jpeg, photo, quarters,
    with_segments, zlib_bomb,
};
use crate::memory::{of_changes, of_file, unpacks_nothing};

/// PC-A3's bound.
const MOST_MB: f64 = 250.0;
/// Every picture's time (IN7).
const LIMIT: Duration = Duration::from_secs(10);
const WORD: &str = "LEAK-10";

/// Cleans a file nobody vouches for; whether it was taken.
#[track_caller]
fn survives(file: &[u8], what: &str) -> bool {
    let start = Instant::now();
    let answer = catch_unwind(|| clean(file));
    let took = start.elapsed();
    assert!(took < LIMIT, "{what}: {took:?}");
    let Ok(answer) = answer else {
        panic!("{what}: a panic");
    };
    let Ok(picture) = answer else {
        return false;
    };
    is_clean(&picture, what);
    without(&picture, WORD, what);
    true
}

/// One small picture of each kind, with words in its hidden places.
fn seeds() -> Vec<(&'static str, Vec<u8>)> {
    let pixel = quarters(40, 30);
    let with_text = |mut png: Png| {
        png.extra = chunk(*b"tEXt", format!("a\0{WORD}").as_bytes());
        png.behind = WORD.as_bytes().to_vec();
        png.file()
    };
    let mut palette = Png::of_rows((40, 30), (3, 8), |y| vec![u8::from(y > 15); 40]);
    palette.palette = vec![1, 2, 3, 200, 100, 50];
    palette.see_through = vec![0, 200];
    vec![
        ("RGB", with_text(Png::of((40, 30), (2, 8), &pixel))),
        ("RGBA 16", with_text(Png::of((40, 30), (6, 16), &pixel))),
        (
            "interlaced",
            with_text(Png::interlaced((40, 30), (6, 8), &pixel)),
        ),
        ("palette", with_text(palette)),
        ("plain", photo((40, 30), 6, Kind::Plain, WORD)),
        ("halved", photo((40, 30), 3, Kind::Halved, WORD)),
        ("grey", photo((40, 30), 8, Kind::Grey, WORD)),
        ("CMYK", photo((40, 30), 5, Kind::Cmyk, WORD)),
        (
            "progressive",
            photo((40, 30), 7, Kind::Progressive(12), WORD),
        ),
    ]
}

/// T-PC-10 (IN4, PC-A3): cut at each tenth of its length, no picture is taken whole, and none does harm.
#[test]
fn t10_cut_files() {
    for (name, file) in seeds() {
        for tenth in 0..10 {
            let cut = &file[..file.len() * tenth / 10];
            survives(cut, &format!("{name} cut at {tenth} tenths"));
        }
        let end = file.len().min(64);
        for from_end in 1..end {
            let cut = &file[..file.len() - from_end];
            survives(cut, &format!("{name} without its last {from_end}"));
        }
    }
    let png = Png::of((40, 30), (2, 8), quarters(40, 30)).file();
    let photo = jpeg((40, 30), Kind::Plain, quarters(40, 30));
    for file in [png, photo] {
        for tenth in 0..10 {
            let why = refused(&file[..file.len() * tenth / 10], "a cut file");
            assert!(matches!(why, Refusal::Unreadable | Refusal::NotAPicture));
        }
    }
}

/// T-PC-10 (IN4, PC-A3): each of the first 200 bytes changed once.
#[test]
fn t10_changed_bytes() {
    for (name, file) in seeds() {
        for at in 0..file.len().min(200) {
            for change in [0xFF, 0x01, 0x80] {
                let mut file = file.clone();
                file[at] ^= change;
                survives(&file, &format!("{name}, byte {at} ^ {change}"));
            }
        }
    }
}

/// T-PC-10 (IN4, PC-A3): 1,000 files of random bytes, also behind a good start.
#[test]
fn t10_random_files() {
    let mut dice = Dice::new(1);
    for at in 0..1_000 {
        let len = dice.below(4_000);
        let random = dice.bytes(len);
        let start: &[u8] = match at % 3 {
            0 => &[],
            1 => &SIGNATURE,
            _ => &[0xFF, 0xD8, 0xFF],
        };
        let file = [start, &random].concat();
        assert!(!survives(&file, &format!("random file {at}")));
    }
}

/// Every chunk's checksum put right, so a change gets past it.
fn with_sums(file: &mut [u8]) {
    let mut at = SIGNATURE.len();
    while let Some(len) = file.get(at..at + 4) {
        let len = index(u32::from_be_bytes(len.try_into().expect("four")));
        let Some(part) = file.get(at + 4..).and_then(|rest| rest.get(..len + 4)) else {
            return;
        };
        let sum = crc([&part[..4], &part[4..]]).to_be_bytes();
        let end = at + 8 + len;
        let Some(place) = file.get_mut(end..end + 4) else {
            return;
        };
        place.copy_from_slice(&sum);
        at = end + 4;
    }
}

fn change(file: &mut Vec<u8>, dice: &mut Dice) {
    let at = dice.below(file.len());
    let len = (dice.below(40) + 1).min(file.len() - at);
    match dice.below(9) {
        0 | 1 => file[at] = dice.byte(),
        2 => file[at] ^= 1 << dice.below(8),
        3 => file[at..at + len].fill([0, 0xFF, 0x7F][dice.below(3)]),
        4 => {
            file.drain(at..at + len);
        }
        5 => {
            let random = dice.bytes(len);
            file.splice(at..at, random);
        }
        6 => {
            let again = file[at..at + len].to_vec();
            file.splice(at..at, again);
        }
        7 => file.truncate(at + 1),
        // A marker or a length of its own in the middle.
        _ => {
            let size = dice.bytes(2);
            let marker = [0xC0, 0xC2, 0xC4, 0xDA, 0xDB, 0xDD, 0xD9, 0xE1][dice.below(8)];
            file.splice(at..at, [0xFF, marker, size[0] & 1, size[1]]);
        }
    }
    if file.is_empty() {
        file.push(0);
    }
}

/// A seeded run over changed files; how many of them were still taken.
pub fn change_files() -> u32 {
    let mut dice = Dice::new(0xB8);
    let mut taken = 0;
    for (name, seed) in seeds() {
        for round in 0..1_500 {
            let mut file = seed.clone();
            for _ in 0..=dice.below(6) {
                change(&mut file, &mut dice);
            }
            if file.starts_with(&SIGNATURE) && dice.below(4) != 0 {
                with_sums(&mut file);
            }
            taken += u32::from(survives(&file, &format!("{name}, round {round}")));
        }
    }
    taken
}

/// T-PC-10 (IN4, IN7, PC-A3): 13,500 randomly changed pictures: no panic, no hang, nothing hidden in the result, and never much memory.
#[test]
fn t10_random_changes() {
    let cost = of_changes();
    assert!(cost.peak < MOST_MB, "{} MB", cost.peak);
    let taken = cost.answer.split(' ').next().map(str::parse::<u32>);
    let taken = taken.expect("a count").expect("a number");
    assert!((500..13_000).contains(&taken), "{taken} were taken");
}

/// T-PC-10 (IN4, PC-A3): a small file that says 30,000x30,000 is refused before anything is unpacked, as a PNG and as a JPEG.
#[test]
fn t10_a_false_size() {
    let mut png = Png::of((10, 10), (2, 8), quarters(10, 10));
    (png.width, png.height) = (30_000, 30_000);
    png.data = zlib_bomb(20_000 * 8 / 13);
    let file = png.file();
    assert!((19_000..22_000).contains(&file.len()), "{}", file.len());
    unpacks_nothing("huge-png", &file, Refusal::TooManyPixels);
    let mut photo = jpeg((16, 16), Kind::Plain, |_, _| RED);
    let frame = photo.windows(2).position(|at| at == [0xFF, 0xC0]);
    let at = frame.expect("a frame") + 5;
    photo[at..at + 4].copy_from_slice(&[0x75, 0x30, 0x75, 0x30]);
    unpacks_nothing("huge-jpeg", &photo, Refusal::TooManyPixels);
}

/// T-PC-10 (IN4, PC-A3): data, text or a profile that unpacks to 1 GB costs next to nothing, whatever the size says.
#[test]
fn t10_bombs() {
    let bomb = zlib_bomb(1_073_741_824 / 258);
    assert!(bomb.len() < 8_000_000, "{}", bomb.len());
    let small = Png::of((100, 100), (2, 8), quarters(100, 100));
    let with = |extra: Vec<u8>| {
        Png {
            extra,
            ..small.clone()
        }
        .file()
    };
    let text = with(chunk(*b"zTXt", &[&b"note\0\0"[..], &bomb].concat()));
    let profile = with(chunk(*b"iCCP", &[&b"profile\0\0"[..], &bomb].concat()));
    for (name, file) in [("text", text), ("profile", profile)] {
        let cost = of_file(name, &file);
        assert_eq!(cost.answer, "100x100", "{name}");
        assert!(cost.peak < 20.0, "{name}: {} MB", cost.peak);
    }
    let data = Png {
        data: bomb,
        ..small
    };
    let cost = of_file("data", &data.file());
    assert!(cost.peak < 20.0, "{}: {} MB", cost.answer, cost.peak);
}

/// T-PC-10 (IN2, IN7, PC-A3): the largest picture of each kind stays under 250 MB and gives the memory back.
#[test]
fn t10_the_largest() {
    let full = (8_192, 4_150);
    let half = (5_800, 2_931);
    let on_edge = (half.1, half.0);
    let pixel = |size: (u32, u32)| quarters(size.0, size.1);
    let rows = [
        ("rgba8", Png::of(full, (6, 8), pixel(full)).file(), full),
        ("rgba16", Png::of(half, (6, 16), pixel(half)).file(), half),
        (
            "interlaced",
            Png::interlaced(half, (6, 16), pixel(half)).file(),
            half,
        ),
        (
            "plain",
            photo((full.1, full.0), 6, Kind::Plain, WORD),
            (full.1, full.0),
        ),
        (
            "halved",
            photo((full.1, full.0), 6, Kind::Halved, WORD),
            (full.1, full.0),
        ),
        ("cmyk", photo(on_edge, 6, Kind::Cmyk, WORD), on_edge),
        (
            "progressive",
            photo(on_edge, 6, Kind::Progressive(4), WORD),
            on_edge,
        ),
        (
            "scans",
            photo(on_edge, 6, Kind::Progressive(23), WORD),
            on_edge,
        ),
        (
            "progressive-cmyk",
            in_scans(half, (Kind::Cmyk, true), &[&[0, 1, 2, 3]], pixel(half)),
            half,
        ),
        (
            "split",
            in_scans(
                SPLIT,
                (Kind::Plain, false),
                &[&[0], &[1], &[2]],
                pixel(SPLIT),
            ),
            SPLIT,
        ),
        (
            "split-cmyk",
            in_scans(
                SPLIT,
                (Kind::Cmyk, false),
                &[&[0], &[1], &[2], &[3]],
                pixel(SPLIT),
            ),
            SPLIT,
        ),
    ];
    for (name, file, (width, height)) in rows {
        let start = Instant::now();
        let cost = of_file(name, &file);
        let took = start.elapsed();
        println!(
            "{name}: {} KB, {:.0} MB, {:.0} MB left, {took:?}, {}",
            file.len() / 1_024,
            cost.peak,
            cost.left,
            cost.answer
        );
        let (long, short) = cost.answer.split_once('x').expect("taken");
        let is_wide = long.parse::<u32>().expect("a side") > short.parse().expect("a side");
        assert_eq!(is_wide, width > height, "{name}: {}", cost.answer);
        assert!(cost.peak < MOST_MB, "{name}: {} MB", cost.peak);
        assert!(cost.left < 40.0, "{name}: {} MB left", cost.left);
        assert!(took < LIMIT, "{name}: {took:?}");
    }
}

/// The largest picture that may hold its colours one after the other, just under 11 million pixels.
const SPLIT: (u32, u32) = (3_790, 2_900);

/// T-PC-10 (IN4, PC-A3): one that holds its colours one after the other is taken with them under 11 million pixels, and over it refused before anything is unpacked, whichever colours come first; whole or progressive ones aren't.
#[test]
fn t10_colours_one_after_the_other() {
    let (small, over) = ((48, 32), (4_000, 2_900));
    let orders: [(&str, Kind, &[&[u8]]); 6] = [
        ("one by one", Kind::Plain, &[&[0], &[1], &[2]]),
        ("backwards", Kind::Plain, &[&[2], &[1], &[0]]),
        ("one, then two", Kind::Plain, &[&[0], &[1, 2]]),
        ("two, then one", Kind::Plain, &[&[0, 1], &[2]]),
        ("four", Kind::Cmyk, &[&[0], &[1], &[2], &[3]]),
        ("three of four", Kind::Cmyk, &[&[0, 1, 2], &[3]]),
    ];
    for (name, kind, scans) in orders {
        let file = in_scans(small, (kind, false), scans, quarters(48, 32));
        if kind == Kind::Plain {
            upright(&seen(&taken(&file, name)), name);
        } else {
            survives(&file, name);
        }
        unpacks_nothing("split-over", &claims(&file, over), Refusal::TooManyPixels);
    }
    for (name, kind, is_progressive, scans) in [
        ("whole", Kind::Plain, false, &[&[0, 1, 2][..]][..]),
        ("grey", Kind::Grey, false, &[&[0]]),
        ("progressive", Kind::Plain, true, &[&[0], &[1], &[2]]),
    ] {
        let pixel = quarters(over.0, over.1);
        let file = in_scans(over, (kind, is_progressive), scans, pixel);
        assert!(survives(&file, name), "{name}");
    }
    let thrice = in_scans(
        small,
        (Kind::Plain, false),
        &[&[0, 0, 0], &[1], &[2]],
        |_, _| RED,
    );
    let cost = of_file("thrice", &claims(&thrice, (8_192, 4_150)));
    assert!(cost.peak < MOST_MB, "{}: {} MB", cost.answer, cost.peak);
}

/// T-PC-10 (IN4, IN7): scans times pixels may be 400 million and no more, whatever the kind; an ordinary progressive photo is far below it.
#[test]
fn t10_scans_times_pixels() {
    let photo = jpeg(
        (4_000, 3_000),
        Kind::Progressive(10),
        quarters(4_000, 3_000),
    );
    assert!(survives(&photo, "an ordinary photo"));
    let edge = jpeg((2_500, 1_600), Kind::Progressive(100), |_, _| RED);
    assert!(survives(&edge, "400 million"));
    let of = |scans| jpeg((16, 16), Kind::Progressive(scans), |_, _| RED);
    let rows = [
        ("100 scans", of(100), (2_501, 1_600)),
        ("24 scans", of(24), (5_800, 2_931)),
        (
            "whole ones, 12 times",
            in_scans(
                (16, 16),
                (Kind::Plain, false),
                &[&[0, 1, 2][..]; 12],
                |_, _| RED,
            ),
            (8_192, 4_150),
        ),
    ];
    for (name, file, size) in rows {
        let file = claims(&file, size);
        println!("{name}");
        unpacks_nothing("scans-pixels", &file, Refusal::TooManyPixels);
    }
}

/// T-PC-10 (IN4): 100 scans are taken, 101 are refused before the library is called, and comments before the size hurt nobody.
#[test]
fn t10_scans_and_comments() {
    let of = |scans| jpeg((1_600, 1_200), Kind::Progressive(scans), |_, _| RED);
    assert!(survives(&of(100), "100 scans"));
    unpacks_nothing("scans", &of(101), Refusal::Unreadable);
    let comments = vec![(0xFE, vec![b'x'; 60_000]); 88];
    let file = with_segments(&jpeg((64, 48), Kind::Plain, quarters(64, 48)), &comments);
    assert!(file.len() > 5_242_880);
    let cost = of_file("comments", &file);
    assert_eq!(cost.answer, "64x48");
    assert!(cost.peak < 20.0, "{} MB", cost.peak);
}
