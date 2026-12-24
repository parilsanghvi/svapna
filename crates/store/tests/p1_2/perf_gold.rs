//! Perf PR 2B: the load and the first append equal main's on every file shape (T-PERF-37, 38, 40, 43; Z5.1, Z5.2), against a fixture recorded on main with `SVAPNA_PERF_RECORD=1`.
#![expect(clippy::too_many_lines, reason = "the shape table is one list")]

use std::fmt::Write as _;
use std::path::PathBuf;

use serde_json::{Value, json};
use svapna_store::layout::{messages_path, meta_path};
use svapna_store::{ChatId, StoreError, torn_path};

use super::jsonl::new_chat;
use super::support::{Home, at, json_file, obj, write};

const GOLD: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/perf/stream_gold.txt"
);

fn rec(seq: u64) -> String {
    format!("{{\"v\":1,\"seq\":{seq},\"type\":\"note\",\"n\":{seq}}}\n")
}

fn recs(from: u64, to: u64) -> String {
    (from..=to).map(rec).collect()
}

fn user_rec(seq: u64, text: &str) -> String {
    format!(
        "{{\"v\":1,\"seq\":{seq},\"type\":\"userMessage\",\"spans\":[{{\"text\":{},\"origin\":\"typed\"}}]}}\n",
        json!(text)
    )
}

fn no_nl(mut s: String) -> String {
    s.pop();
    s
}

struct Shape {
    name: String,
    bytes: Option<Vec<u8>>,
}

fn shape(name: &str, bytes: impl Into<Vec<u8>>) -> Shape {
    Shape {
        name: name.to_owned(),
        bytes: Some(bytes.into()),
    }
}

fn shapes() -> Vec<Shape> {
    let big = "h\u{e9}llo w\u{f6}rld ".repeat(200_000);
    let mut out = vec![
        Shape {
            name: "a37_missing".to_owned(),
            bytes: None,
        },
        shape("b37_empty", ""),
        shape("c37_one", recs(1, 1)),
        shape("d37_thousand", recs(1, 1000)),
        shape(
            "e37_torn",
            format!("{}{{\"v\":1,\"seq\":4,\"ty", recs(1, 3)),
        ),
        shape("f37_nonl", format!("{}{}", recs(1, 3), no_nl(rec(4)))),
        shape(
            "g37_last_v_missing",
            format!("{}{{\"seq\":4,\"type\":\"note\"}}", recs(1, 3)),
        ),
        shape(
            "g37_last_v_zero",
            format!("{}{{\"v\":0,\"seq\":4,\"type\":\"note\"}}", recs(1, 3)),
        ),
        shape(
            "h37_last_v_missing_nl",
            format!("{}{{\"seq\":4,\"type\":\"note\"}}\n", recs(1, 3)),
        ),
        shape(
            "h37_last_v_zero_nl",
            format!("{}{{\"v\":0,\"seq\":4,\"type\":\"note\"}}\n", recs(1, 3)),
        ),
        shape(
            "i37_last_seq_missing",
            format!("{}{{\"v\":1,\"type\":\"note\"}}", recs(1, 3)),
        ),
        shape(
            "j37_last_seq_zero_nl",
            format!("{}{{\"v\":1,\"seq\":0,\"type\":\"note\"}}\n", recs(1, 3)),
        ),
        shape(
            "k37_mid_garbage",
            format!("{}garbage\n{}", recs(1, 2), recs(4, 6)),
        ),
        shape(
            "l37_mid_garbage_torn",
            format!("{}garbage\n{}{{\"v\":1,\"se", recs(1, 2), recs(4, 5)),
        ),
        shape(
            "m37_mid_newer",
            format!(
                "{}{{\"v\":99,\"seq\":3,\"type\":\"note\"}}\n{}",
                recs(1, 2),
                recs(4, 5)
            ),
        ),
        shape(
            "n37_last_newer",
            format!("{}{{\"v\":99,\"seq\":4,\"type\":\"note\"}}\n", recs(1, 3)),
        ),
        shape("o37_crlf", recs(1, 4).replace('\n', "\r\n")),
        shape("p37_blank_mid", format!("{}\n{}", recs(1, 2), recs(3, 4))),
        shape("q37_bom", format!("\u{feff}{}", recs(1, 3))),
        shape("w37_float_seq_mid", {
            let mut s = recs(1, 2);
            s.push_str("{\"v\":1,\"seq\":1.5,\"type\":\"note\"}\n");
            s.push_str(&recs(4, 5));
            s
        }),
        shape("w37_string_v_mid", {
            let mut s = recs(1, 2);
            s.push_str("{\"v\":\"1\",\"seq\":3,\"type\":\"note\"}\n");
            s.push_str(&recs(4, 5));
            s
        }),
        shape("x37_seq_duplicate", format!("{}{}", recs(1, 3), rec(3))),
        shape("x37_seq_decrease", format!("{}{}", recs(1, 5), rec(2))),
        shape("x37_seq_gap", format!("{}{}", recs(1, 3), rec(9))),
        shape("t37_ws_last_nonl", format!("{}   ", recs(1, 3))),
        shape("t37_ws_last_nl", format!("{}   \n", recs(1, 3))),
        shape(
            "u37_array_mid",
            format!("{}[1,2]\n{}", recs(1, 2), recs(4, 5)),
        ),
        shape(
            "u37_string_mid",
            format!("{}\"text\"\n{}", recs(1, 2), recs(4, 5)),
        ),
        shape("u37_array_last", format!("{}[1,2]\n", recs(1, 3))),
        shape("u37_string_last", format!("{}\"text\"\n", recs(1, 3))),
        shape("u37_array_last_nonl", format!("{}[1,2]", recs(1, 3))),
        shape(
            "v37_big_line",
            format!("{}{}{}", rec(1), user_rec(2, &big), rec(3)),
        ),
    ];
    let mut invalid_mid = recs(1, 2).into_bytes();
    invalid_mid.extend_from_slice(b"{\"v\":1,\"seq\":3,\"text\":\"\xff\xfe\"}\n");
    invalid_mid.extend_from_slice(recs(4, 5).as_bytes());
    out.push(shape("r37_invalid_utf8_mid", invalid_mid));
    let mut invalid_last = recs(1, 3).into_bytes();
    invalid_last.extend_from_slice(b"{\"v\":1,\"seq\":4,\"text\":\"\xff");
    out.push(shape("s37_invalid_utf8_last", invalid_last));
    let mut lines_a = recs(1, 2);
    lines_a.push_str("garbage\n");
    lines_a.push_str(&recs(4, 6));
    lines_a.push_str("{\"v\":99,\"seq\":7,\"type\":\"note\"}\n");
    out.push(shape("a38_corrupt_then_newer", lines_a));
    out.push(shape(
        "b38_newer_then_corrupt",
        format!(
            "{}{{\"v\":99,\"seq\":3,\"type\":\"note\"}}\n{}garbage\n{}",
            recs(1, 2),
            recs(4, 6),
            rec(8)
        ),
    ));
    out.push(shape(
        "c38_bad_seq_then_newer",
        format!(
            "{}{{\"v\":1,\"seq\":0,\"type\":\"note\"}}\n{}{{\"v\":99,\"seq\":9,\"type\":\"note\"}}\n",
            recs(1, 3),
            recs(5, 8)
        ),
    ));
    out.push(shape(
        "d38_bad_seq_rest_clean",
        format!(
            "{}{{\"v\":1,\"seq\":0,\"type\":\"note\"}}\n{}",
            recs(1, 3),
            recs(5, 9)
        ),
    ));
    out.push(shape(
        "e38_bad_seq_and_corrupt",
        format!(
            "{}{{\"v\":1,\"seq\":0,\"type\":\"note\"}}\n{}garbage\n{}",
            recs(1, 3),
            rec(5),
            recs(7, 8)
        ),
    ));
    out.push(shape(
        "f38_bad_seq_last",
        format!("{}{{\"v\":1,\"type\":\"note\"}}\n", recs(1, 5)),
    ));
    out.push(shape(
        "g38_bad_seq_and_torn",
        format!(
            "{}{{\"v\":1,\"seq\":0,\"type\":\"note\"}}\n{}{{\"v\":1,\"se",
            recs(1, 3),
            recs(5, 6)
        ),
    ));
    out.push(shape(
        "h38_corrupt_newer_at_scale",
        format!(
            "{}garbage\n{}{{\"v\":99,\"seq\":100004,\"type\":\"note\"}}\n",
            recs(1, 2),
            recs(4, 100_003)
        ),
    ));
    out.push(shape(
        "a40_title",
        format!("{}{}", rec(1), user_rec(2, "fix the bug")),
    ));
    out.push(shape("c40_no_user", recs(1, 4)));
    out.push(shape(
        "d40_late_user",
        format!(
            "{}{}{}",
            recs(1, 30),
            user_rec(31, "late question"),
            user_rec(32, "second")
        ),
    ));
    out.push(shape(
        "i40_user_nonl",
        format!("{}{}", rec(1), no_nl(user_rec(2, "last line title"))),
    ));
    out.push(shape(
        "e40_cleaning",
        format!(
            "{}{}",
            user_rec(1, "  one \t two\r\n\nthree\u{7}\u{202e}x "),
            user_rec(2, "other")
        ),
    ));
    out
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)
    })
}

fn name_of(path: &std::path::Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn error_of(e: &StoreError, root: &std::path::Path) -> String {
    match e {
        StoreError::CorruptLine { file, line } => format!("Corrupt({}:{line})", name_of(file)),
        StoreError::NewerFormat { file, version } => {
            format!("Newer({}:v{version})", name_of(file))
        }
        other => format!(
            "Other({})",
            other
                .to_string()
                .replace(&root.display().to_string(), "<root>")
        ),
    }
}

/// The time UI-2 TM1 adds to an appended line, on [`Home`]'s fixed clock.
const ADDED: &[u8] = b"\"storedAt\":\"2026-11-29T10:00:00Z\",";

/// `bytes` without the one time an append adds, which the recorded table is older than.
fn without_time(bytes: Vec<u8>) -> Vec<u8> {
    match bytes.windows(ADDED.len()).position(|w| w == ADDED) {
        Some(at) => [&bytes[..at], &bytes[at + ADDED.len()..]].concat(),
        None => bytes,
    }
}

fn bytes_of(p: &std::path::Path) -> String {
    match std::fs::read(p).map(without_time) {
        Ok(b) => {
            let tail: Vec<u8> = b.iter().rev().take(24).rev().copied().collect();
            format!(
                "len={} fnv={:016x} tail={}",
                b.len(),
                fnv(&b),
                tail.escape_ascii()
            )
        }
        Err(_) => "absent".to_owned(),
    }
}

fn describe(shape: &Shape) -> String {
    let mut home = Home::new("gold");
    let id = new_chat(&mut home);
    let file = messages_path(home.root(), &id);
    if let Some(bytes) = &shape.bytes {
        write(&file, bytes);
    }
    let root = home.root().to_path_buf();
    let mut out = String::new();
    home.reopen();
    let meta = home.store.chat_meta(&id);
    let _ = write!(out, "{} | meta ", shape.name);
    match &meta {
        Ok(m) => {
            let _ = write!(out, "last_seq={} title={:?}", m.last_seq, m.title);
        }
        Err(e) => {
            let _ = write!(out, "{}", error_of(e, &root));
        }
    }
    home.reopen();
    let _ = write!(out, " | load ");
    match home.store.load_chat(&id) {
        Ok(l) => {
            let joined: String = l
                .messages
                .iter()
                .map(|m| serde_json::to_string(m).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("\n");
            let _ = write!(
                out,
                "n={} last_seq={} title={:?} records={:016x}",
                l.messages.len(),
                l.meta.last_seq,
                l.meta.title,
                fnv(joined.as_bytes())
            );
        }
        Err(e) => {
            let _ = write!(out, "{}", error_of(&e, &root));
        }
    }
    let _ = write!(out, " | append ");
    match home
        .store
        .append_message(&id, &obj(json!({ "type": "note", "n": 0 })))
    {
        Ok(seq) => {
            let raw = std::fs::read(&file).expect("messages");
            let times = raw.windows(ADDED.len()).filter(|w| *w == ADDED).count();
            assert_eq!(times, 1, "{}: TM1", shape.name);
            let _ = write!(out, "seq={seq}");
        }
        Err(e) => {
            let _ = write!(out, "{}", error_of(&e, &root));
        }
    }
    let _ = write!(
        out,
        " | file {} | torn {}",
        bytes_of(&file),
        bytes_of(&torn_path(&file))
    );
    out
}

fn table() -> String {
    let mut out = String::new();
    for s in shapes() {
        out.push_str(&describe(&s));
        out.push('\n');
    }
    out
}

/// T-PERF-37, 38, 40, 43: every shape loads, lists and takes its first append as main does.
#[test]
fn perf37_shapes_equal_main() {
    let got = table();
    let path = PathBuf::from(GOLD);
    if std::env::var_os("SVAPNA_PERF_RECORD").is_some() {
        std::fs::create_dir_all(path.parent().expect("dir")).expect("fixture dir");
        std::fs::write(&path, &got).expect("record");
        return;
    }
    let want = std::fs::read_to_string(&path).expect("recorded fixture");
    let got_lines: Vec<&str> = got.lines().collect();
    let want_lines: Vec<&str> = want.lines().collect();
    assert_eq!(got_lines.len(), want_lines.len(), "shape count");
    for (g, w) in got_lines.iter().zip(&want_lines) {
        assert_eq!(g, w);
    }
}

fn load_part(shape: &str) -> String {
    let s = shapes()
        .into_iter()
        .find(|s| s.name == shape)
        .expect("shape");
    let described = describe(&s);
    let load = described.split(" | load ").nth(1).expect("load part");
    load.split(" | append").next().expect("load").to_owned()
}

/// T-PERF-37: the rows the spec names are the typed errors it names, whatever main did.
#[test]
fn perf37_named_errors() {
    assert!(load_part("g37_last_v_missing").starts_with("Corrupt(messages.jsonl:4)"));
    assert!(load_part("g37_last_v_zero").starts_with("Corrupt(messages.jsonl:4)"));
    assert!(load_part("h37_last_v_missing_nl").starts_with("Corrupt(messages.jsonl:4)"));
    assert!(load_part("h37_last_v_zero_nl").starts_with("Corrupt(messages.jsonl:4)"));
    assert!(load_part("i37_last_seq_missing").starts_with("Corrupt(messages.jsonl:4)"));
    assert!(load_part("j37_last_seq_zero_nl").starts_with("Corrupt(messages.jsonl:4)"));
    assert!(load_part("k37_mid_garbage").starts_with("Corrupt(messages.jsonl:3)"));
    assert!(load_part("l37_mid_garbage_torn").starts_with("Corrupt(messages.jsonl:3)"));
    assert!(load_part("m37_mid_newer").starts_with("Newer(messages.jsonl:v99)"));
    assert!(load_part("n37_last_newer").starts_with("Newer(messages.jsonl:v99)"));
    assert!(load_part("e37_torn").starts_with("n=3 last_seq=3"));
    assert!(load_part("f37_nonl").starts_with("n=4 last_seq=4"));
    assert!(load_part("d37_thousand").starts_with("n=1000 last_seq=1000"));
    assert!(load_part("a37_missing").starts_with("n=0 last_seq=0"));
}

/// T-PERF-38: corrupt beats newer, newer beats a bad seq, a bad seq is reported with its own line only when the rest is clean.
#[test]
fn perf38_error_precedence() {
    assert!(load_part("a38_corrupt_then_newer").starts_with("Corrupt(messages.jsonl:3)"));
    assert!(load_part("c38_bad_seq_then_newer").starts_with("Newer(messages.jsonl:v99)"));
    assert!(load_part("d38_bad_seq_rest_clean").starts_with("Corrupt(messages.jsonl:4)"));
    assert!(load_part("e38_bad_seq_and_corrupt").starts_with("Corrupt(messages.jsonl:6)"));
    assert!(load_part("f38_bad_seq_last").starts_with("Corrupt(messages.jsonl:6)"));
    assert!(load_part("h38_corrupt_newer_at_scale").starts_with("Corrupt(messages.jsonl:3)"));
    assert!(load_part("b38_newer_then_corrupt").starts_with("Newer(messages.jsonl:v99)"));
}

/// T-PERF-37, 38: the first append after a failed load fails with the same typed error and leaves the file alone (S5).
#[test]
fn perf37_failed_load_append_same_error() {
    for name in [
        "k37_mid_garbage",
        "m37_mid_newer",
        "d38_bad_seq_rest_clean",
        "a38_corrupt_then_newer",
    ] {
        let s = shapes()
            .into_iter()
            .find(|s| s.name == name)
            .expect("shape");
        let line = describe(&s);
        let load = line
            .split(" | load ")
            .nth(1)
            .expect("l")
            .split(" | append ")
            .next()
            .expect("l")
            .to_owned();
        let append = line
            .split(" | append ")
            .nth(1)
            .expect("a")
            .split(" | file")
            .next()
            .expect("a")
            .to_owned();
        assert_eq!(load, append, "{name}");
    }
}

/// T-PERF-40: title and `lastActivityAt` from the one pass equal the transcript's own.
#[test]
fn perf40_title_and_activity() {
    assert!(load_part("a40_title").contains("title=Some(\"fix the bug\")"));
    assert!(load_part("c40_no_user").contains("title=None"));
    assert!(load_part("d40_late_user").contains("title=Some(\"late question\")"));
    assert!(load_part("i40_user_nonl").contains("title=Some(\"last line title\")"));
    assert!(
        load_part("e40_cleaning").contains("title=Some(\"one two threex\")"),
        "{}",
        load_part("e40_cleaning")
    );

    let mut home = Home::new("t40");
    let id = new_chat(&mut home);
    write(
        &messages_path(home.root(), &id),
        format!("{}{}", rec(1), user_rec(2, "from the transcript")),
    );
    let bare = |home: &Home, id: &ChatId, title: Option<&str>| {
        let mut raw = json_file(&meta_path(home.root(), id));
        let o = raw.as_object_mut().expect("o");
        o.remove("lastActivityAt");
        o.remove("title");
        if let Some(t) = title {
            o.insert("title".to_owned(), Value::String(t.to_owned()));
        }
        write(
            &meta_path(home.root(), id),
            serde_json::to_vec_pretty(&raw).expect("json"),
        );
    };
    bare(&home, &id, Some("kept title"));
    let written = at("2026-10-01T08:30:00Z");
    std::fs::OpenOptions::new()
        .write(true)
        .open(messages_path(home.root(), &id))
        .expect("open")
        .set_modified(written)
        .expect("mtime");
    home.reopen();
    let meta = home.store.load_chat(&id).expect("load").meta;
    assert_eq!(meta.title.as_deref(), Some("kept title"));
    assert!(super::support::is_rfc3339_utc(
        meta.last_activity_at.as_deref().expect("fallback")
    ));
    assert_eq!(
        at(meta.last_activity_at.as_deref().expect("fallback")),
        written
    );
    bare(&home, &id, None);
    home.reopen();
    assert_eq!(
        home.store.chat_meta(&id).expect("meta").title.as_deref(),
        Some("from the transcript")
    );
}
