//! Perf PR 2B: the line reader's head cursor (T-PERF-60 to 63; Z5.6, K12, W2). Uses only what main's `LineReader` has, so the same file runs on main.

use std::time::Duration;

use svapna_ipc::framing::LineReader;

mod perf_script;
use perf_script::{Item, R, Script, drain, pull};

const MIB: usize = 1024 * 1024;
const LIMIT: usize = 16 * MIB;

fn line(n: usize, b: u8) -> Vec<u8> {
    vec![b; n]
}

fn halves(bytes: &[u8], at: usize) -> Vec<Item> {
    [&bytes[..at], &bytes[at..]]
        .into_iter()
        .filter(|c| !c.is_empty())
        .map(|c| Item::Data(c.to_vec(), 0))
        .collect()
}

fn text(v: &[u8]) -> String {
    String::from_utf8(v.to_vec()).expect("utf-8")
}

fn with_nl(mut v: Vec<u8>) -> Vec<u8> {
    v.push(b'\n');
    v
}

/// T-PERF-60: limits are measured from the line's start, for a limit `l` and chunks of `chunk`.
async fn limits_for(l: usize, chunk: usize) {
    let short = l * 10 / 16;
    let label = format!("limit {l} chunk {chunk}");
    // a. exactly the limit, with its newline
    let mut r = LineReader::with_limit(
        Script::new(Script::chunks(&with_nl(line(l, b'a')), chunk)),
        l,
    );
    assert_eq!(
        pull(&mut r).await,
        Some(R::Line(text(&line(l, b'a')))),
        "a {label}"
    );
    // b. one over, then a newline
    let mut r = LineReader::with_limit(
        Script::new(Script::chunks(&with_nl(line(l + 1, b'a')), chunk)),
        l,
    );
    assert_eq!(
        drain(&mut r, 10_000_000).await,
        vec![R::TooLong],
        "b {label}"
    );
    // c. one over with no newline ever: TooLong at once
    let mut items = Script::chunks(&line(l + 1, b'a'), chunk);
    items.push(Item::Hang);
    let mut r = LineReader::with_limit(Script::new(items), l);
    let mut seen = None;
    for _ in 0..10_000_000 {
        if let Some(x) = pull(&mut r).await {
            seen = Some(x);
            break;
        }
    }
    assert_eq!(seen, Some(R::TooLong), "c {label}");
    // d. exactly the limit, no newline yet: pending, then the line
    let mut items = Script::chunks(&line(l, b'a'), chunk);
    items.push(Item::Stall);
    items.push(Item::Data(b"\n".to_vec(), 0));
    let mut r = LineReader::with_limit(Script::new(items), l);
    let got = drain(&mut r, 10_000_000).await;
    assert_eq!(
        got,
        vec![R::Line(text(&line(l, b'a'))), R::Eof],
        "d {label}"
    );
    // e. a shorter line consumed, then one of exactly the limit
    let mut data = with_nl(line(short, b's'));
    data.extend_from_slice(&with_nl(line(l, b'e')));
    let mut r = LineReader::with_limit(Script::new(Script::chunks(&data, chunk)), l);
    assert_eq!(
        drain(&mut r, 10_000_000).await,
        vec![
            R::Line(text(&line(short, b's'))),
            R::Line(text(&line(l, b'e'))),
            R::Eof
        ],
        "e {label}"
    );
    // f. a shorter line consumed, then one over with no newline
    let mut data = with_nl(line(short, b's'));
    data.extend_from_slice(&line(l + 1, b'f'));
    let mut items = Script::chunks(&data, chunk);
    items.push(Item::Hang);
    let mut r = LineReader::with_limit(Script::new(items), l);
    let got = drain(&mut r, 10_000_000).await;
    assert_eq!(
        got,
        vec![R::Line(text(&line(short, b's'))), R::TooLong],
        "f {label}"
    );
    // g. many short lines consumed, then one over with no newline
    let mut data = Vec::new();
    for _ in 0..1000 {
        data.extend_from_slice(b"short line\n");
    }
    data.extend_from_slice(&line(l + 1, b'g'));
    let mut items = Script::chunks(&data, chunk);
    items.push(Item::Hang);
    let mut r = LineReader::with_limit(Script::new(items), l);
    let got = drain(&mut r, 10_000_000).await;
    assert_eq!(got.len(), 1001, "g {label}");
    assert_eq!(got.last(), Some(&R::TooLong), "g {label}");
    // h. a long prefix consumed in front of a new line that is well within the limit
    let mut data = with_nl(line(short, b's'));
    data.extend_from_slice(&with_nl(line(l / 16, b'h')));
    let mut r = LineReader::with_limit(Script::new(Script::chunks(&data, chunk)), l);
    assert_eq!(
        drain(&mut r, 10_000_000).await,
        vec![
            R::Line(text(&line(short, b's'))),
            R::Line(text(&line(l / 16, b'h'))),
            R::Eof
        ],
        "h {label}"
    );
}

/// T-PERF-60: the same limits at a small limit with 1-byte chunks.
#[tokio::test]
async fn perf60_limits_small_limit_every_chunk_size() {
    for chunk in [1, 2, 7, 64, 1000, 4096, 65_536] {
        limits_for(1000, chunk).await;
    }
}

/// T-PERF-60: the protocol's 16 MiB limit (K12).
#[tokio::test]
async fn perf60_limits_at_16_mib() {
    for chunk in [4096, 65_536, MIB, LIMIT + 1] {
        limits_for(LIMIT, chunk).await;
    }
}

/// T-PERF-61: invalid UTF-8 after good lines in one chunk, and `TooLong` after them (W2).
#[tokio::test]
async fn perf61_errors_follow_the_lines_before_them() {
    for chunk in [1, 5, 4096] {
        let mut data = Vec::new();
        for n in 0..5 {
            data.extend_from_slice(format!("line {n}\n").as_bytes());
        }
        data.extend_from_slice(b"bad \xff byte\nafter\n");
        let mut r = LineReader::with_limit(Script::new(Script::chunks(&data, chunk)), 100);
        let got = drain(&mut r, 1000).await;
        let mut want: Vec<R> = (0..5).map(|n| R::Line(format!("line {n}"))).collect();
        want.extend([R::Utf8, R::Line("after".to_owned()), R::Eof]);
        assert_eq!(got, want, "chunk {chunk}");
    }
    for bad in [
        &b"\xff"[..],
        b"\xff start",
        b"mid \x80 dle",
        b"end \xe2\x82",
    ] {
        let mut data = bad.to_vec();
        data.extend_from_slice(b"\nok\n");
        let mut r = LineReader::with_limit(Script::new(Script::chunks(&data, 3)), 100);
        let got = drain(&mut r, 100).await;
        assert_eq!(got, vec![R::Utf8, R::Line("ok".to_owned()), R::Eof]);
    }
    let mut data = Vec::new();
    for n in 0..5 {
        data.extend_from_slice(format!("line {n}\n").as_bytes());
    }
    data.extend_from_slice(&line(200, b'x'));
    data.push(b'\n');
    let mut r = LineReader::with_limit(Script::new(Script::chunks(&data, 4096)), 100);
    let got = drain(&mut r, 100).await;
    assert_eq!(got.len(), 6);
    assert_eq!(got[5], R::TooLong);
    assert_eq!(pull(&mut r).await, Some(R::TooLong), "the same error again");
    let split = "caf\u{e9} \u{1f600}\n".as_bytes();
    for at in 0..=split.len() {
        let items = halves(split, at);
        let mut r = LineReader::with_limit(Script::new(items), 100);
        assert_eq!(
            drain(&mut r, 100).await,
            vec![R::Line("caf\u{e9} \u{1f600}".to_owned()), R::Eof],
            "split at {at}"
        );
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n as u64).expect("below")
    }
}

fn random_lines(rng: &mut Rng, count: usize, max: usize) -> Vec<String> {
    let alphabet = [
        "a",
        "b",
        "\u{e9}",
        "\u{2192}",
        "\u{1f600}",
        " ",
        "\"",
        "\\",
        "\t",
    ];
    (0..count)
        .map(|_| {
            let target = rng.below(max + 1);
            let mut s = String::new();
            while s.len() < target {
                s.push_str(alphabet[rng.below(alphabet.len())]);
            }
            s
        })
        .collect()
}

/// T-PERF-62: many lines in one read, every split of one line, empty lines, endings, and random chunkings against a plain splitter.
#[tokio::test]
async fn perf62_many_lines_and_split_lines() {
    let mut data = Vec::new();
    for n in 0..100_000 {
        data.extend_from_slice(format!("{n:039}\n").as_bytes());
    }
    let mut r = LineReader::new(Script::new(Script::chunks(&data, 4 * MIB)));
    for n in 0..100_000 {
        assert_eq!(pull(&mut r).await, Some(R::Line(format!("{n:039}"))));
    }
    assert_eq!(pull(&mut r).await, Some(R::Eof));

    let line = "caf\u{e9} \u{2192} \u{1f600} ".repeat(8);
    let data = format!("{line}\nsecond\n");
    for at in 0..=data.len() {
        let bytes = data.as_bytes();
        let items = halves(bytes, at);
        let mut r = LineReader::new(Script::new(items));
        assert_eq!(
            drain(&mut r, 100).await,
            vec![R::Line(line.clone()), R::Line("second".to_owned()), R::Eof],
            "split {at}"
        );
    }

    let mut r = LineReader::new(Script::new(Script::chunks(b"\n\nx\n", 1)));
    assert_eq!(
        drain(&mut r, 100).await,
        vec![
            R::Line(String::new()),
            R::Line(String::new()),
            R::Line("x".to_owned()),
            R::Eof
        ]
    );
    let mut r = LineReader::new(Script::new(Script::chunks(b"one\ntwo", 3)));
    assert_eq!(
        drain(&mut r, 100).await,
        vec![R::Line("one".to_owned()), R::Eof],
        "a partial last line is dropped"
    );
    let mut r = LineReader::new(Script::new(Script::chunks(b"abc\r\nd\n", 2)));
    assert_eq!(
        drain(&mut r, 100).await,
        vec![R::Line("abc\r".to_owned()), R::Line("d".to_owned()), R::Eof],
        "the carriage return stays on the line"
    );

    for seed in 1..=200_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let count = 1 + rng.below(60);
        let lines = random_lines(&mut rng, count, 5000);
        let mut data = Vec::new();
        for l in &lines {
            data.extend_from_slice(l.as_bytes());
            data.push(b'\n');
        }
        let mut items = Vec::new();
        let mut at = 0;
        while at < data.len() {
            let n = (1 + rng.below(70_000)).min(data.len() - at);
            items.push(Item::Data(data[at..at + n].to_vec(), 0));
            at += n;
        }
        let mut r = LineReader::new(Script::new(items));
        let got = drain(&mut r, 1_000_000).await;
        let mut want: Vec<R> = lines.iter().cloned().map(R::Line).collect();
        want.push(R::Eof);
        assert_eq!(got, want, "seed {seed}");
    }
}

fn script_with_stalls(rng: &mut Rng, lines: &[String], every: usize) -> (Vec<Item>, usize) {
    let mut data = Vec::new();
    for l in lines {
        data.extend_from_slice(l.as_bytes());
        data.push(b'\n');
    }
    let mut items = Vec::new();
    let mut stalls = 0;
    let mut at = 0;
    while at < data.len() {
        let n = (1 + rng.below(every)).min(data.len() - at);
        items.push(Item::Data(data[at..at + n].to_vec(), 0));
        at += n;
        if rng.below(3) == 0 {
            items.push(Item::Stall);
            stalls += 1;
        }
    }
    (items, stalls)
}

/// T-PERF-63: cancelling `next_line` at any await point loses, repeats and corrupts nothing.
#[tokio::test]
async fn perf63_cancel_safety() {
    let mut r = LineReader::new(Script::new(vec![
        Item::Data(b"half a li".to_vec(), 0),
        Item::Stall,
        Item::Data(b"ne\nnext\n".to_vec(), 0),
    ]));
    assert_eq!(pull(&mut r).await, None, "pending mid-line");
    assert_eq!(pull(&mut r).await, Some(R::Line("half a line".to_owned())));
    assert_eq!(pull(&mut r).await, Some(R::Line("next".to_owned())));
    assert_eq!(pull(&mut r).await, Some(R::Eof));

    for k in 1..=200_usize {
        let data = "alpha\nbeta gamma\n\ndelta\u{e9}\nlast line here\n".as_bytes();
        let mut items = Vec::new();
        let mut at = 0;
        let mut polls = 0;
        while at < data.len() {
            let n = 3.min(data.len() - at);
            items.push(Item::Data(data[at..at + n].to_vec(), 0));
            at += n;
            polls += 1;
            if polls == k % 14 + 1 {
                items.push(Item::Stall);
            }
        }
        let mut r = LineReader::new(Script::new(items));
        let got = drain(&mut r, 10_000).await;
        let want: Vec<R> = ["alpha", "beta gamma", "", "delta\u{e9}", "last line here"]
            .iter()
            .map(|s| R::Line((*s).to_owned()))
            .chain([R::Eof])
            .collect();
        assert_eq!(got, want, "cancelled at poll {}", k % 14 + 1);
    }

    let mut rng = Rng(0x1234_5678_9abc_def1);
    let lines = random_lines(&mut rng, 10_000, 300);
    let (items, stalls) = script_with_stalls(&mut rng, &lines, 2000);
    assert!(stalls > 100);
    let mut r = LineReader::new(Script::new(items));
    let got = drain(&mut r, 10_000_000).await;
    let mut want: Vec<R> = lines.into_iter().map(R::Line).collect();
    want.push(R::Eof);
    assert_eq!(got, want, "{stalls} cancellations over 10 000 lines");

    let mut rng = Rng(77);
    let lines: Vec<String> = (0..300)
        .map(|_| "z".repeat(1000 + rng.below(2000)))
        .collect();
    let (items, _) = script_with_stalls(&mut rng, &lines, 150_000);
    let mut r = LineReader::new(Script::new(items));
    let got = drain(&mut r, 1_000_000).await;
    let mut want: Vec<R> = lines.into_iter().map(R::Line).collect();
    want.push(R::Eof);
    assert_eq!(
        got, want,
        "long lines, cancelled across the compaction threshold"
    );

    let mut items = Script::chunks(&line(150, b'x'), 40);
    items.insert(2, Item::Stall);
    items.push(Item::Stall);
    items.push(Item::Hang);
    let mut r = LineReader::with_limit(Script::new(items), 100);
    let mut got = None;
    for _ in 0..100 {
        if let Some(x) = pull(&mut r).await {
            got = Some(x);
            break;
        }
    }
    assert_eq!(
        got,
        Some(R::TooLong),
        "cancelled across a too-long partial line"
    );
}

/// T-PERF-65 support: a reader that never delivers is still pending, not an error.
#[tokio::test]
async fn perf60_a_hung_reader_stays_pending() {
    let mut r = LineReader::new(Script::new(vec![
        Item::Data(b"partial".to_vec(), 0),
        Item::Hang,
    ]));
    let waited = tokio::time::timeout(Duration::from_millis(100), r.next_line()).await;
    assert!(waited.is_err(), "still waiting for the newline");
}
