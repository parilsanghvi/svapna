//! Perf PR 2B: the line reader's buffer stays bounded and its head is compacted (T-PERF-64; Z5.6), through the test-only accessors.

use svapna_ipc::framing::LineReader;

mod perf_script;
use perf_script::{Item, R, Script, pull};

const KIB: usize = 1024;
const MIB: usize = 1024 * KIB;
const CHUNK: usize = 64 * KIB;

struct Peaks {
    capacity: usize,
    head: usize,
}

async fn run(reader: &mut LineReader<Script>, lines: usize, peaks: &mut Peaks) -> usize {
    let mut got = 0;
    for _ in 0..lines {
        match pull(reader).await {
            Some(R::Line(_)) => got += 1,
            other => panic!("expected a line, got {other:?}"),
        }
        peaks.capacity = peaks.capacity.max(reader.capacity());
        peaks.head = peaks.head.max(reader.head());
    }
    got
}

fn bound(longest: usize) -> usize {
    2 * (longest + 2 * CHUNK) + CHUNK
}

fn repeated(line: &[u8], total: usize) -> (Vec<Item>, usize) {
    let mut data = Vec::with_capacity(4 * MIB + line.len());
    let mut items = Vec::new();
    let mut lines = 0;
    let mut written = 0;
    while written < total {
        data.extend_from_slice(line);
        data.push(b'\n');
        lines += 1;
        written += line.len() + 1;
        if data.len() >= 4 * MIB {
            for c in data.chunks(CHUNK) {
                items.push(Item::Data(c.to_vec(), 0));
            }
            data.clear();
        }
    }
    for c in data.chunks(CHUNK) {
        items.push(Item::Data(c.to_vec(), 0));
    }
    (items, lines)
}

/// T-PERF-64 a, b, c: small and large lines in 64 KB chunks; capacity stays near the longest line and the head under one chunk.
#[tokio::test]
async fn perf64_buffer_stays_bounded() {
    for (len, total) in [(99_usize, 200 * MIB), (MIB, 100 * MIB), (50, 20 * MIB)] {
        let (items, lines) = repeated(&vec![b'x'; len], total);
        let mut reader = LineReader::new(Script::new(items));
        let mut peaks = Peaks {
            capacity: 0,
            head: 0,
        };
        assert_eq!(run(&mut reader, lines, &mut peaks).await, lines);
        println!(
            "T-PERF-64 line {len}: {lines} lines, peak capacity {} KB, peak head {} KB",
            peaks.capacity / KIB,
            peaks.head / KIB
        );
        assert!(
            peaks.capacity <= bound(len + 1),
            "line {len}: capacity {}",
            peaks.capacity
        );
        assert!(peaks.head < CHUNK, "line {len}: head {}", peaks.head);
        assert!(matches!(pull(&mut reader).await, Some(R::Eof)));
        assert_eq!(reader.head(), 0);
        assert_eq!(reader.buffered(), 0);
    }
}

/// T-PERF-64 d: one-byte lines for a few million bytes; the head never passes one chunk.
#[tokio::test]
async fn perf64_tiny_lines() {
    let (items, lines) = repeated(b"x", 6 * MIB);
    let mut reader = LineReader::new(Script::new(items));
    let mut peaks = Peaks {
        capacity: 0,
        head: 0,
    };
    assert_eq!(run(&mut reader, lines, &mut peaks).await, lines);
    assert!(peaks.capacity <= bound(2), "capacity {}", peaks.capacity);
    assert!(peaks.head < CHUNK, "head {}", peaks.head);
}

/// T-PERF-64 e: ten lines of exactly 16 MiB in a row.
#[tokio::test]
async fn perf64_ten_lines_at_the_limit() {
    let (items, lines) = repeated(&vec![b'y'; 16 * MIB], 10 * (16 * MIB + 1));
    assert_eq!(lines, 10);
    let mut reader = LineReader::new(Script::new(items));
    let mut peaks = Peaks {
        capacity: 0,
        head: 0,
    };
    assert_eq!(run(&mut reader, lines, &mut peaks).await, 10);
    println!("T-PERF-64 e: peak capacity {} MiB", peaks.capacity / MIB);
    assert!(
        peaks.capacity <= bound(16 * MIB + 1),
        "capacity {}",
        peaks.capacity
    );
    assert!(peaks.head < CHUNK);
}

/// T-PERF-64 f: a reader that stalls mid-line for a long time makes the buffer grow by nothing.
#[tokio::test]
async fn perf64_stalled_reader_does_not_grow_the_buffer() {
    let mut items = vec![Item::Data(b"mid li".to_vec(), 0)];
    items.extend((0..200_000).map(|_| Item::Stall));
    items.push(Item::Data(b"ne\n".to_vec(), 0));
    let mut reader = LineReader::new(Script::new(items));
    assert_eq!(pull(&mut reader).await, None);
    let capacity = reader.capacity();
    for _ in 0..199_999 {
        assert_eq!(pull(&mut reader).await, None);
    }
    assert_eq!(reader.capacity(), capacity);
    assert_eq!(reader.buffered(), 6);
    assert_eq!(
        pull(&mut reader).await,
        Some(R::Line("mid line".to_owned()))
    );
}

/// T-PERF-64: the head is compacted when it reaches the end or passes a chunk.
#[tokio::test]
async fn perf64_compaction_points() {
    let mut data = Vec::new();
    for _ in 0..3 {
        data.extend_from_slice(&vec![b'a'; 30 * KIB]);
        data.push(b'\n');
    }
    let mut reader = LineReader::new(Script::new(vec![Item::Data(data, 0)]));
    assert!(matches!(pull(&mut reader).await, Some(R::Line(_))));
    assert!(
        reader.head() > 0,
        "one line consumed, under a chunk: the head moves"
    );
    assert!(matches!(pull(&mut reader).await, Some(R::Line(_))));
    assert!(reader.head() == 0 || reader.head() < CHUNK);
    assert!(matches!(pull(&mut reader).await, Some(R::Line(_))));
    assert_eq!(reader.head(), 0, "all consumed: the buffer is cleared");
    assert_eq!(reader.buffered(), 0);
}
