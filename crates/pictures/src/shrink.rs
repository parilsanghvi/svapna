//! Makes a picture smaller while it is read, row by row (b8 PC IN6).

use crate::{MAX_CLEAN_SIDE, MAX_SQUARES, Pixels, Refusal, SQUARE};

/// The bytes of one pixel.
pub const CHANNELS: usize = 4;

/// The largest size within both limits that keeps the picture's shape.
pub fn target(width: u32, height: u32) -> (u32, u32) {
    let (long, short) = (width.max(height), width.min(height));
    let fit = (1..=long.min(MAX_CLEAN_SIDE))
        .rev()
        .map(|side| (side, scaled(short, side, long)))
        .find(|(a, b)| a.div_ceil(SQUARE) * b.div_ceil(SQUARE) <= MAX_SQUARES);
    let (long, short) = fit.unwrap_or((1, 1));
    if width >= height {
        (long, short)
    } else {
        (short, long)
    }
}

fn scaled(short: u32, side: u32, long: u32) -> u32 {
    let exact = (u64::from(short) * u64::from(side) + u64::from(long) / 2) / u64::from(long);
    u32::try_from(exact).unwrap_or(short).max(1)
}

/// How much of each source pixel a target pixel takes: the first one, and the shares from there.
fn shares(from: u32, to: u32) -> Vec<(usize, Vec<u32>)> {
    let (from, to) = (u64::from(from), u64::from(to));
    (0..to)
        .map(|at| {
            let (start, end) = (at * from, (at + 1) * from);
            let first = start / to;
            let share = |i: u64| {
                let overlap = end.min((i + 1) * to) - start.max(i * to);
                u32::try_from(overlap).unwrap_or(u32::MAX)
            };
            let list = (first..end.div_ceil(to)).map(share).collect();
            (usize::try_from(first).unwrap_or(usize::MAX), list)
        })
        .collect()
}

/// Takes the rows of a picture, top to bottom, and keeps only the smaller one.
pub struct Shrinker {
    from: (u32, u32),
    to: (u32, u32),
    columns: Vec<(usize, Vec<u32>)>,
    rows: Vec<(usize, Vec<u32>)>,
    sums: Vec<[u64; CHANNELS]>,
    next: usize,
    rgba: Vec<u8>,
}

impl Shrinker {
    pub fn new(width: u32, height: u32) -> Self {
        let to = target(width, height);
        Self {
            from: (width, height),
            to,
            columns: shares(width, to.0),
            rows: shares(height, to.1),
            sums: vec![[0; CHANNELS]; usize::try_from(to.0).unwrap_or(0)],
            next: 0,
            rgba: Vec::new(),
        }
    }

    /// Takes the next row, given as pixels of four bytes.
    pub fn push(&mut self, row: &[u8]) {
        let (pixels, _) = row.as_chunks::<CHANNELS>();
        if self.from == self.to {
            for [r, g, b, a] in pixels {
                let seen = [*r, *g, *b, *a];
                self.rgba
                    .extend_from_slice(if *a == 0 { &[0; CHANNELS] } else { &seen });
            }
            self.next += 1;
            return;
        }
        let narrow: Vec<[u64; CHANNELS]> = self
            .columns
            .iter()
            .map(|(first, shares)| sum_of(pixels.get(*first..).unwrap_or_default(), shares))
            .collect();
        while let Some((first, shares)) = self.rows.get(self.done()) {
            let Some(share) = self.next.checked_sub(*first).and_then(|i| shares.get(i)) else {
                break;
            };
            let is_last = self.next + 1 == first + shares.len();
            for (sum, add) in self.sums.iter_mut().zip(&narrow) {
                for (sum, add) in sum.iter_mut().zip(add) {
                    *sum += add * u64::from(*share);
                }
            }
            if !is_last {
                break;
            }
            self.end_row();
        }
        self.next += 1;
    }

    fn done(&self) -> usize {
        self.rgba.len() / (CHANNELS * self.sums.len().max(1))
    }

    fn end_row(&mut self) {
        let area = u64::from(self.from.0) * u64::from(self.from.1);
        for sum in &mut self.sums {
            let [red, green, blue, solid] = std::mem::take(sum);
            let alpha = byte((solid + area / 2) / area);
            let colour = |part: u64| (part + solid / 2).checked_div(solid).map_or(0, byte);
            let seen = [colour(red), colour(green), colour(blue), alpha];
            self.rgba
                .extend_from_slice(if alpha == 0 { &[0; CHANNELS] } else { &seen });
        }
    }

    /// The smaller picture, once every row has come.
    pub fn finish(self) -> Result<Pixels, Refusal> {
        let (width, height) = self.to;
        let want = u64::from(width) * u64::from(height) * 4;
        if u64::try_from(self.rgba.len()).ok() != Some(want) {
            return Err(Refusal::Unreadable);
        }
        Ok(Pixels {
            width,
            height,
            rgba: self.rgba,
        })
    }
}

/// The weighted sum of some pixels, each colour counted by how solid its pixel is.
fn sum_of(pixels: &[[u8; CHANNELS]], shares: &[u32]) -> [u64; CHANNELS] {
    let mut sum = [0; CHANNELS];
    for ([r, g, b, a], share) in pixels.iter().zip(shares) {
        let solid = u64::from(*share) * u64::from(*a);
        sum[0] += solid * u64::from(*r);
        sum[1] += solid * u64::from(*g);
        sum[2] += solid * u64::from(*b);
        sum[3] += solid;
    }
    sum
}

fn byte(value: u64) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}
