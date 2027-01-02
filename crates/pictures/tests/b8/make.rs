//! Makes the cases' pictures at run time, with a PNG and a JPEG writer of its own, so svapna's library never tests itself.

pub type Rgba = [u8; 4];

pub const RED: Rgba = [200, 30, 30, 255];
pub const GREEN: Rgba = [30, 180, 40, 255];
pub const BLUE: Rgba = [30, 50, 200, 255];
pub const YELLOW: Rgba = [220, 200, 40, 255];
/// The corners of every picture: top left, top right, bottom left, bottom right.
pub const CORNERS: [Rgba; 4] = [RED, GREEN, BLUE, YELLOW];

pub fn index(value: u32) -> usize {
    usize::try_from(value).expect("a small number")
}

/// A different colour in each quarter.
pub fn quarters(width: u32, height: u32) -> impl Fn(u32, u32) -> Rgba {
    move |x, y| {
        let right = usize::from(x * 2 >= width && width > 1);
        let bottom = usize::from(y * 2 >= height && height > 1);
        CORNERS[bottom * 2 + right]
    }
}

/// Repeatable random numbers.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, end: usize) -> usize {
        let end = u64::try_from(end.max(1)).expect("a size");
        usize::try_from(self.next() % end).expect("below the end")
    }

    pub fn byte(&mut self) -> u8 {
        self.next().to_le_bytes()[0]
    }

    pub fn bytes(&mut self, len: usize) -> Vec<u8> {
        let mut all = Vec::with_capacity(len + 8);
        while all.len() < len {
            all.extend_from_slice(&self.next().to_le_bytes());
        }
        all.truncate(len);
        all
    }
}

/// Bits for deflate, lowest first.
#[derive(Default)]
struct Low {
    out: Vec<u8>,
    held: u64,
    count: u32,
}

impl Low {
    fn put(&mut self, value: u32, len: u32) {
        self.held |= u64::from(value) << self.count;
        self.count += len;
        while self.count >= 8 {
            self.out.push(self.held.to_le_bytes()[0]);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    fn code(&mut self, value: u32, len: u32) {
        self.put(value.reverse_bits() >> (32 - len), len);
    }

    fn literal(&mut self, byte: u8) {
        if byte < 144 {
            self.code(0x30 + u32::from(byte), 8);
        } else {
            self.code(0x190 + u32::from(byte) - 144, 9);
        }
    }

    /// `len` bytes again from `back` bytes before; only the lengths 3 to 10 and 258.
    fn again(&mut self, len: u32, back: u32) {
        if len == 258 {
            self.code(0xC5, 8);
        } else {
            self.code(len - 2, 7);
        }
        if back < 5 {
            self.code(back - 1, 5);
        } else {
            self.code(4 + (back - 5) / 2, 5);
            self.put((back - 5) % 2, 1);
        }
    }
}

fn adler(data: impl Iterator<Item = u8>) -> u32 {
    let (a, b) = data.fold((1_u32, 0_u32), |(a, b), byte| {
        let a = (a + u32::from(byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    b << 16 | a
}

/// A zlib stream of the data, which only notices what repeats after `back` bytes (1 to 8).
pub fn zlib(data: &[u8], back: usize) -> Vec<u8> {
    let mut bits = Low::default();
    bits.put(0b011, 3);
    let mut at = 0;
    while at < data.len() {
        let same = if at < back {
            0
        } else {
            let rest = data[at..].iter().zip(&data[at - back..]);
            rest.take(258).take_while(|(a, b)| a == b).count()
        };
        let len = match same {
            258 => 258,
            3..=257 => same.min(10),
            _ => 0,
        };
        if len == 0 {
            bits.literal(data[at]);
            at += 1;
        } else {
            let back = u32::try_from(back).expect("small");
            bits.again(u32::try_from(len).expect("small"), back);
            at += len;
        }
    }
    bits.code(0, 7);
    bits.put(0, 7);
    let sum = adler(data.iter().copied()).to_be_bytes();
    [&[0x78, 0x01][..], &bits.out, &sum].concat()
}

/// A zlib stream that unpacks to this many times 258 zeros.
pub fn zlib_bomb(times: u32) -> Vec<u8> {
    let mut bits = Low::default();
    bits.put(0b011, 3);
    bits.literal(0);
    for _ in 0..times {
        bits.again(258, 1);
    }
    bits.code(0, 7);
    bits.put(0, 7);
    let zeros = (u64::from(times) * 258 + 1) % 65_521;
    let sum = u32::try_from(zeros).expect("small") << 16 | 1;
    [&[0x78, 0x01][..], &bits.out, &sum.to_be_bytes()].concat()
}

const fn crc_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut at = 0;
    let mut first = 0;
    while at < 256 {
        let mut value: u32 = first;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 {
                0xEDB8_8320 ^ (value >> 1)
            } else {
                value >> 1
            };
            bit += 1;
        }
        table[at] = value;
        at += 1;
        first += 1;
    }
    table
}

static CRC: [u32; 256] = crc_table();

pub fn crc(parts: [&[u8]; 2]) -> u32 {
    let all = parts.into_iter().flatten();
    !all.fold(u32::MAX, |sum, byte| {
        CRC[index((sum ^ u32::from(*byte)) & 0xFF)] ^ (sum >> 8)
    })
}

pub const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";

pub fn chunk(name: [u8; 4], body: &[u8]) -> Vec<u8> {
    let len = u32::try_from(body.len()).expect("a chunk");
    let sum = crc([&name, body]);
    [&len.to_be_bytes()[..], &name, body, &sum.to_be_bytes()].concat()
}

/// A PNG's own chunks, and what stands between them.
#[derive(Clone)]
pub struct Png {
    pub width: u32,
    pub height: u32,
    pub depth: u8,
    pub colour: u8,
    pub interlaced: bool,
    pub palette: Vec<u8>,
    pub see_through: Vec<u8>,
    pub data: Vec<u8>,
    /// Chunks between `IHDR` and the data, as they stand in the file.
    pub extra: Vec<u8>,
    /// Chunks between the data and `IEND`.
    pub late: Vec<u8>,
    /// What stands behind `IEND`.
    pub behind: Vec<u8>,
}

impl Png {
    /// Of rows that hold packed samples already.
    pub fn of_rows(
        (width, height): (u32, u32),
        (colour, depth): (u8, u8),
        row: impl Fn(u32) -> Vec<u8>,
    ) -> Self {
        let mut raw = Vec::new();
        for y in 0..height {
            raw.push(0);
            raw.extend(row(y));
        }
        Self {
            width,
            height,
            depth,
            colour,
            interlaced: false,
            palette: Vec::new(),
            see_through: Vec::new(),
            data: zlib(&raw, step_of(colour, depth)),
            extra: Vec::new(),
            late: Vec::new(),
            behind: Vec::new(),
        }
    }

    /// With the colour types grey (0), RGB (2), grey and alpha (4) and RGBA (6), at 8 or 16 bits.
    pub fn of(
        (width, height): (u32, u32),
        (colour, depth): (u8, u8),
        pixel: impl Fn(u32, u32) -> Rgba,
    ) -> Self {
        Self::of_rows((width, height), (colour, depth), |y| {
            let pixels = (0..width).map(|x| pixel(x, y));
            pixels.flat_map(|p| samples(p, colour, depth)).collect()
        })
    }

    /// The same colours in the seven passes of an interlaced picture.
    pub fn interlaced(
        (width, height): (u32, u32),
        (colour, depth): (u8, u8),
        pixel: impl Fn(u32, u32) -> Rgba,
    ) -> Self {
        const PASSES: [[u32; 4]; 7] = [
            [0, 0, 8, 8],
            [4, 0, 8, 8],
            [0, 4, 4, 8],
            [2, 0, 4, 4],
            [0, 2, 2, 4],
            [1, 0, 2, 2],
            [0, 1, 1, 2],
        ];
        let mut raw = Vec::new();
        for [left, top, right, down] in PASSES {
            if left >= width {
                continue;
            }
            for y in (top..height).step_by(index(down)) {
                raw.push(0);
                for x in (left..width).step_by(index(right)) {
                    raw.extend(samples(pixel(x, y), colour, depth));
                }
            }
        }
        let empty = Self::of_rows((width, 0), (colour, depth), |_| Vec::new());
        Self {
            height,
            interlaced: true,
            data: zlib(&raw, step_of(colour, depth)),
            ..empty
        }
    }

    pub fn file(&self) -> Vec<u8> {
        let mut head = [self.width.to_be_bytes(), self.height.to_be_bytes()].concat();
        head.extend([self.depth, self.colour, 0, 0, u8::from(self.interlaced)]);
        let mut all = [&SIGNATURE[..], &chunk(*b"IHDR", &head)].concat();
        all.extend_from_slice(&self.extra);
        if !self.palette.is_empty() {
            all.extend(chunk(*b"PLTE", &self.palette));
        }
        if !self.see_through.is_empty() {
            all.extend(chunk(*b"tRNS", &self.see_through));
        }
        all.extend(chunk(*b"IDAT", &self.data));
        all.extend_from_slice(&self.late);
        all.extend(chunk(*b"IEND", b""));
        all.extend_from_slice(&self.behind);
        all
    }
}

fn step_of(colour: u8, depth: u8) -> usize {
    let samples = match colour {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        _ => 4,
    };
    (samples * usize::from(depth) / 8).max(1)
}

fn samples([r, g, b, a]: Rgba, colour: u8, depth: u8) -> Vec<u8> {
    let each = match colour {
        0 => vec![r],
        4 => vec![r, a],
        2 => vec![r, g, b],
        _ => vec![r, g, b, a],
    };
    if depth == 16 {
        return each.into_iter().flat_map(|part| [part, part]).collect();
    }
    each
}

/// Bits for a JPEG's scans, highest first, with the zero that follows each 0xFF.
#[derive(Default)]
struct High {
    out: Vec<u8>,
    held: u32,
    count: u32,
}

impl High {
    fn put(&mut self, value: u32, len: u32) {
        for at in (0..len).rev() {
            self.held = self.held << 1 | (value >> at & 1);
            self.count += 1;
            if self.count == 8 {
                let byte = self.held.to_le_bytes()[0];
                self.out.push(byte);
                if byte == 0xFF {
                    self.out.push(0);
                }
                (self.held, self.count) = (0, 0);
            }
        }
    }

    /// The change of a block's mean: its size in four bits, then the value.
    fn mean(&mut self, change: i32) {
        let size = 32 - change.unsigned_abs().leading_zeros();
        self.put(size, 4);
        let bits = if change < 0 { change - 1 } else { change };
        let bits = bits.cast_unsigned();
        self.put(bits & ((1 << size) - 1), size);
    }

    fn end(mut self) -> Vec<u8> {
        while self.count != 0 {
            self.put(1, 1);
        }
        self.out
    }
}

/// How a JPEG is made.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Grey,
    Cmyk,
    /// The colours at half the size each way.
    Halved,
    /// This many scans, the first with the means, the others empty.
    Progressive(usize),
}

fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
    let len = u16::try_from(body.len() + 2).expect("a segment");
    [&[0xFF, marker][..], &len.to_be_bytes(), body].concat()
}

fn colour_parts([r, g, b, _]: Rgba, kind: Kind) -> Vec<i32> {
    let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
    let share =
        |red: i32, green: i32, blue: i32| (red * r + green * g + blue * b + 500).div_euclid(1_000);
    match kind {
        Kind::Grey => vec![r],
        Kind::Cmyk => vec![r, g, b, 255],
        _ => vec![
            share(299, 587, 114),
            (share(-169, -331, 500) + 128).clamp(0, 255),
            (share(500, -419, -81) + 128).clamp(0, 255),
        ],
    }
}

/// A JPEG whose blocks of 8x8 hold one colour each, without any part that hides something.
pub fn jpeg((width, height): (u32, u32), kind: Kind, pixel: impl Fn(u32, u32) -> Rgba) -> Vec<u8> {
    let blank = colour_parts(RED, kind).len();
    let count = u8::try_from(blank).expect("at most four");
    let halved = kind == Kind::Halved;
    let unit = if halved { 16 } else { 8 };
    let side = |value: u32| u16::try_from(value).expect("a side").to_be_bytes();
    let mut all = vec![0xFF, 0xD8];
    if kind == Kind::Cmyk {
        all.extend(segment(0xEE, b"Adobe\0\x64\0\0\0\0\0"));
    }
    all.extend(segment(0xDB, &[&[0][..], &[8; 64]].concat()));
    let mut frame = [&[8][..], &side(height), &side(width), &[count]].concat();
    for part in 0..count {
        let blocks = if halved && part == 0 { 0x22 } else { 0x11 };
        frame.extend([part + 1, blocks, 0]);
    }
    let scans = match kind {
        Kind::Progressive(scans) => Some(scans),
        _ => None,
    };
    all.extend(segment(if scans.is_some() { 0xC2 } else { 0xC0 }, &frame));
    let lengths = [0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let values: Vec<u8> = (0..12).collect();
    all.extend(segment(0xC4, &[&[0][..], &lengths, &values].concat()));
    let lengths = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    all.extend(segment(0xC4, &[&[0x10][..], &lengths, &[0]].concat()));

    let parts: Vec<u8> = (0..count).flat_map(|part| [part + 1, 0]).collect();
    let last = if scans.is_some() { 0 } else { 63 };
    all.extend(segment(
        0xDA,
        &[&[count][..], &parts, &[0, last, 0]].concat(),
    ));
    let mut bits = High::default();
    let mut before = vec![0; blank];
    let block = |x: u32, y: u32| {
        let inside = |at: u32, end: u32| (at + 4).min(end - 1);
        colour_parts(pixel(inside(x, width), inside(y, height)), kind)
    };
    for y in (0..height).step_by(unit) {
        for x in (0..width).step_by(unit) {
            let whole = block(x, y);
            for part in 0..blank {
                let here: &[(u32, u32)] = if halved && part == 0 {
                    &[(0, 0), (8, 0), (0, 8), (8, 8)]
                } else {
                    &[(0, 0)]
                };
                for (right, down) in here {
                    let mean = if halved && part == 0 {
                        block(x + right, y + down)[0]
                    } else {
                        whole[part]
                    } - 128;
                    bits.mean(mean - before[part]);
                    before[part] = mean;
                    if scans.is_none() {
                        bits.put(0, 1);
                    }
                }
            }
        }
    }
    all.extend(bits.end());
    for scan in 1..scans.unwrap_or(1) {
        let part = u8::try_from(scan % blank).expect("small") + 1;
        let at = u8::try_from((scan - 1) / blank + 1).expect("at most 63");
        let end = if scans == Some(blank + 1) { 63 } else { at };
        all.extend(segment(0xDA, &[1, part, 0, at, end, 0]));
        let blocks = width.div_ceil(8) * height.div_ceil(8);
        let mut bits = High::default();
        for _ in 0..blocks.div_ceil(8) {
            bits.put(0, 8);
        }
        all.extend(bits.end());
    }
    all.extend([0xFF, 0xD9]);
    all
}

/// The same file with another size in its header.
pub fn claims(file: &[u8], (width, height): (u32, u32)) -> Vec<u8> {
    let is_frame = |at: &[u8]| matches!(at, [0xFF, 0xC0 | 0xC2]);
    let at = file.windows(2).position(is_frame).expect("a frame") + 5;
    let side = |value: u32| u16::try_from(value).expect("a side").to_be_bytes();
    let sides = [side(height), side(width)].concat();
    [&file[..at], &sides, &file[at + 4..]].concat()
}

/// A JPEG of this kind whose scans hold these colours each (0 is the first one): a whole baseline one, or a progressive one with its means alone.
pub fn in_scans(
    size: (u32, u32),
    (kind, is_progressive): (Kind, bool),
    scans: &[&[u8]],
    pixel: impl Fn(u32, u32) -> Rgba,
) -> Vec<u8> {
    let mut all = claims(&jpeg((8, 8), kind, |_, _| RED), size);
    let scan = all.windows(2).position(|at| at == [0xFF, 0xDA]);
    all.truncate(scan.expect("a scan"));
    if is_progressive {
        let frame = all.windows(2).position(|at| at == [0xFF, 0xC0]);
        all[frame.expect("a frame") + 1] = 0xC2;
    }
    let (width, height) = size;
    for colours in scans {
        let count = u8::try_from(colours.len()).expect("at most four");
        let parts: Vec<u8> = colours.iter().flat_map(|part| [part + 1, 0]).collect();
        let last = if is_progressive { 0 } else { 63 };
        let head = [&[count][..], &parts, &[0, last, 0]].concat();
        all.extend(segment(0xDA, &head));
        let mut bits = High::default();
        let mut before = vec![0; colours.len()];
        for y in (0..height).step_by(8) {
            for x in (0..width).step_by(8) {
                let at = pixel((x + 4).min(width - 1), (y + 4).min(height - 1));
                let whole = colour_parts(at, kind);
                for (part, before) in colours.iter().zip(&mut before) {
                    let mean = whole[usize::from(*part)] - 128;
                    bits.mean(mean - *before);
                    *before = mean;
                    if !is_progressive {
                        bits.put(0, 1);
                    }
                }
            }
        }
        all.extend(bits.end());
    }
    all.extend([0xFF, 0xD9]);
    all
}

/// Puts segments behind the JPEG's start.
pub fn with_segments(file: &[u8], segments: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let extra = segments.iter().map(|(marker, body)| segment(*marker, body));
    [&file[..2], &extra.collect::<Vec<_>>().concat(), &file[2..]].concat()
}

/// An EXIF part with a turn flag, and with words in its time, camera, comment, maker's data and place, and in a small preview.
pub fn exif(turn: u16, is_little: bool, word: &str) -> Vec<u8> {
    let two = |value: u16| {
        if is_little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let four = |value: u32| {
        if is_little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let words: Vec<Vec<u8>> = ["make", "time", "maker", "place", "view"]
        .map(|name| format!("{word}-{name}\0").into_bytes())
        .to_vec();
    let tags = [0x010F, 0x0132, 0x927C, 0x8825, 0x0201];
    let start = 8 + 2 + 12 * 6 + 4;
    let mut list = two(6).to_vec();
    list.extend([two(0x0112), two(3)].concat());
    list.extend(four(1));
    list.extend([two(turn), [0, 0]].concat());
    let mut at = start;
    for (tag, text) in tags.into_iter().zip(&words) {
        let len = u32::try_from(text.len()).expect("short");
        list.extend([two(tag), two(2)].concat());
        list.extend([four(len), four(at)].concat());
        at += len;
    }
    list.extend(four(0));
    let order: &[u8] = if is_little { b"II" } else { b"MM" };
    let head = [b"Exif\0\0", order, &two(42), &four(8)].concat();
    [head, list, words.concat()].concat()
}

/// A JPEG as its camera stored it: the turned picture, which stands upright once its flag is followed.
pub fn photo((width, height): (u32, u32), turn: u16, kind: Kind, word: &str) -> Vec<u8> {
    let upright = quarters(width, height);
    let size = if turn >= 5 {
        (height, width)
    } else {
        (width, height)
    };
    // EXIF names the sides that the stored row 0 and column 0 belong to.
    let stored = jpeg(size, kind, |x, y| {
        let (right, bottom) = (width - 1, height - 1);
        match turn {
            2 => upright(right - x, y),
            3 => upright(right - x, bottom - y),
            4 => upright(x, bottom - y),
            5 => upright(y, x),
            6 => upright(right - y, x),
            7 => upright(right - y, bottom - x),
            8 => upright(y, bottom - x),
            _ => upright(x, y),
        }
    });
    let profile = format!("ICC_PROFILE\0\x01\x01{word}-profile").into_bytes();
    let xmp = format!("http://ns.adobe.com/xap/1.0/\0<x>{word}-xmp</x>").into_bytes();
    with_segments(
        &stored,
        &[
            (0xE1, exif(turn, turn.is_multiple_of(2), word)),
            (0xE1, xmp),
            (0xE2, profile),
            (0xED, format!("Photoshop 3.0\0{word}-maker").into_bytes()),
            (0xFE, format!("{word}-comment").into_bytes()),
        ],
    )
}
