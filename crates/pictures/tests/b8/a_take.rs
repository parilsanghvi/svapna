//! What is taken in, and what is refused with which reason.

use svapna_pictures::{Format, MAX_BYTES, Refusal};

use crate::look::{parts, refused, seen, taken, upright, without};
use crate::make::{Kind, Png, RED, SIGNATURE, chunk, jpeg, quarters};
use crate::memory::unpacks_nothing;

/// A PNG of one colour of this size, whose data is small.
fn plain(size: (u32, u32), depth: u8) -> Vec<u8> {
    Png::of_rows(size, (0, depth), |_| {
        vec![90; usize::try_from(size.0).expect("small") * usize::from(depth) / 8]
    })
    .file()
}

/// T-PC-03 (IN2, IN4): the limits to the pixel, for a PNG, at 16 bits, interlaced and in a progressive JPEG.
#[test]
fn t03_pixels() {
    let progressive = |size| jpeg(size, Kind::Progressive(4), |_, _| RED);
    let plain_jpeg = |size| jpeg(size, Kind::Grey, |_, _| RED);
    let interlaced = |size| Png::interlaced(size, (0, 8), |_, _| RED).file();
    let rows = [
        ("8 bits", plain((8_192, 4_150), 8), plain((8_192, 4_151), 8)),
        (
            "16 bits",
            plain((5_800, 2_931), 16),
            plain((5_800, 2_932), 16),
        ),
        ("a side", plain((8_192, 1), 8), plain((8_193, 1), 8)),
        ("the other side", plain((1, 8_192), 8), plain((1, 8_193), 8)),
        (
            "progressive",
            progressive((5_800, 2_931)),
            progressive((5_800, 2_932)),
        ),
        (
            "interlaced",
            interlaced((5_800, 2_931)),
            interlaced((5_800, 2_932)),
        ),
        (
            "a JPEG",
            plain_jpeg((8_192, 4_150)),
            plain_jpeg((8_192, 4_151)),
        ),
        (
            "a JPEG's side",
            plain_jpeg((8_192, 8)),
            plain_jpeg((8_193, 8)),
        ),
    ];
    for (what, fits, over) in rows {
        taken(&fits, what);
        assert_eq!(refused(&over, what), Refusal::TooManyPixels, "{what}");
        unpacks_nothing("pixels", &over, Refusal::TooManyPixels);
    }
    let one = taken(&plain((1, 1), 8), "1x1");
    assert_eq!((one.width, one.height), (1, 1));
}

/// T-PC-03 (IN2): the limit to the byte, a file without a byte and one without width.
#[test]
fn t03_bytes() {
    let file = plain((100, 100), 8);
    let end = [file.as_slice(), &vec![7; MAX_BYTES - file.len()]].concat();
    assert_eq!(end.len(), 10_485_760);
    taken(&end, "10 MB");
    let over = [end.as_slice(), &[7]].concat();
    assert_eq!(refused(&over, "a byte more"), Refusal::TooManyBytes);
    unpacks_nothing("bytes", &over, Refusal::TooManyBytes);
    assert_eq!(refused(b"", "0 bytes"), Refusal::NotAPicture);
    for size in [(0, 10), (10, 0)] {
        let file = Png::of_rows(size, (0, 8), |_| vec![0; 10]).file();
        assert_eq!(refused(&file, "no size"), Refusal::Unreadable);
        let mut none = jpeg((16, 16), Kind::Grey, |_, _| RED);
        let frame = none.windows(2).position(|at| at == [0xFF, 0xC0]);
        let at = frame.expect("a frame") + if size.0 == 0 { 7 } else { 5 };
        none[at..at + 2].fill(0);
        assert_eq!(refused(&none, "no size"), Refusal::Unreadable);
    }
}

/// T-PC-05 (IN2, PC-A3): the content decides; whatever isn't a PNG or a JPEG is refused, also behind a PNG's first bytes.
#[test]
fn t05_content() {
    let others: [(&str, Vec<u8>); 8] = [
        (
            "GIF",
            b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;"
                .to_vec(),
        ),
        (
            "WebP",
            b"RIFF\x1a\0\0\0WEBPVP8L\x0d\0\0\0/\0\0\0\x10\x07\x10\x11\x11\x88\x88\xfe\x07\0"
                .to_vec(),
        ),
        (
            "SVG",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"/>".to_vec(),
        ),
        (
            "BMP",
            [
                &b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x01\0\0\0\x01\0\x18\0"[..],
                &[0; 28],
            ]
            .concat(),
        ),
        ("HEIC", b"\0\0\0\x18ftypheic\0\0\0\0mif1heic".to_vec()),
        ("PDF", b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF".to_vec()),
        ("text", b"PNG".to_vec()),
        ("a JPEG's first two bytes", vec![0xFF, 0xD8]),
    ];
    for (what, file) in others {
        assert_eq!(refused(&file, what), Refusal::NotAPicture, "{what}");
    }
    let html = [&SIGNATURE[..], b"<html><script>1</script></html>"].concat();
    assert_eq!(refused(&html, "HTML"), Refusal::Unreadable);

    let mut png = Png::of((64, 48), (2, 8), quarters(64, 48));
    png.behind = b"PK\x03\x04LEAK-zip-and-more PK\x05\x06".to_vec();
    let picture = taken(&png.file(), "a ZIP behind it");
    assert_eq!(picture.format, Format::Png);
    without(&picture, "LEAK-zip", "a ZIP behind it");
    without(&picture, "PK\x05\x06", "a ZIP behind it");
    upright(&seen(&picture), "a ZIP behind it");
    let photo = jpeg((64, 48), Kind::Plain, quarters(64, 48));
    let picture = taken(&photo, "a JPEG");
    assert_eq!(picture.format, Format::Jpeg);
    upright(&seen(&picture), "a JPEG");
}

/// T-PC-05 (IN4): a part that svapna doesn't know but that says it is needed, a second header or data in two places refuses the PNG.
#[test]
fn t05_odd_parts() {
    let png = Png::of((64, 48), (2, 8), quarters(64, 48));
    let with = |extra: Vec<u8>, late: Vec<u8>| {
        Png {
            extra,
            late,
            ..png.clone()
        }
        .file()
    };
    let none = Vec::new;
    let ok = with(chunk(*b"quIt", b"x"), none());
    assert_eq!(parts(&taken(&ok, "an unknown part")).len(), 3);
    let odd = [
        ("a needed part", with(chunk(*b"QUIT", b"x"), none())),
        (
            "two headers",
            with(
                chunk(*b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]),
                none(),
            ),
        ),
        (
            "data again",
            with(
                none(),
                [chunk(*b"tEXt", b"a\0b"), chunk(*b"IDAT", b"x")].concat(),
            ),
        ),
    ];
    for (what, file) in odd {
        assert_eq!(refused(&file, what), Refusal::Unreadable, "{what}");
    }
}
