//! The text of a result, its first part, and the rest of it: T-MCP3-16 to 18, 20 and 43.

use serde_json::{Value, json};
use svapna_mcp::kept_result::{
    MAX_KEPT_BYTES, MAX_PIECE_CHARS, first_piece, kept, read_from, search, text_of,
};
use svapna_mcp::{LeftOut, Part, ToolResult};

fn text(own: &str) -> Part {
    Part::Text(own.to_owned())
}

const fn left_out(what: LeftOut) -> Part {
    Part::LeftOut {
        what,
        media_type: None,
    }
}

fn shown(parts: Vec<Part>, data: Option<Value>) -> String {
    text_of(&ToolResult {
        parts,
        data,
        is_error: false,
    })
}

fn chars(text: &str) -> usize {
    text.chars().count()
}

/// T-MCP3-16: texts in order, one line for what is left out, data only when it is alone, and a word for nothing.
#[test]
fn t16_what_becomes_text() {
    assert_eq!(shown(vec![text("one"), text("two")], None), "one\ntwo");
    let mixed = vec![text("one"), left_out(LeftOut::Picture), text("two")];
    let mixed = shown(mixed, None);
    let lines: Vec<&str> = mixed.lines().collect();
    assert_eq!((lines.len(), lines[0], lines[2]), (3, "one", "two"));
    assert!(lines[1].contains("picture"), "{mixed}");
    for (what, word) in [(LeftOut::Sound, "sound"), (LeftOut::File, "file")] {
        let line = shown(vec![left_out(what)], None);
        assert!(line.contains(word) && line.lines().count() == 1, "{line}");
    }
    let data = json!({ "number": 139, "title": "It \"broke\"" });
    let alone = shown(vec![], Some(data.clone()));
    let read: Value = serde_json::from_str(&alone).expect("the data as JSON");
    assert_eq!(read, data);
    assert_eq!(shown(vec![text("one")], Some(data)), "one");
    for nothing in [vec![], vec![text("")], vec![text(" \n")]] {
        assert_eq!(shown(nothing, None), "(no output)");
    }
    let odd = shown(vec![text("a\u{0}b\r\n\tc\u{1b}\u{9b}")], None);
    assert_eq!(odd, "ab\n\tc");
}

/// T-MCP3-17: 4,000 Unicode characters over all parts, then how many are left, the id, and how to get them.
#[test]
fn t17_the_first_part() {
    for whole in [
        "a".repeat(3_999),
        "a".repeat(4_000),
        "\u{1F600}".repeat(4_000),
    ] {
        assert_eq!(first_piece(&whole, "r7"), (whole.clone(), None));
    }
    let accent = format!("{}e\u{301}", "a".repeat(3_999));
    let parts = shown((0..30).map(|_| text(&"b".repeat(1_000))).collect(), None);
    for (long, left) in [
        ("a".repeat(4_001), " 1 "),
        ("\u{1F600}".repeat(4_001), " 1 "),
        (accent, " 1 "),
        (parts, " 26,029 "),
    ] {
        let (piece, note) = first_piece(&long, "r7");
        assert_eq!(chars(&piece), MAX_PIECE_CHARS);
        assert!(long.starts_with(&piece));
        let note = note.expect("svapna's line");
        for word in ["4,000", left, "\"r7\"", "find_tool", "query", "position"] {
            assert!(note.contains(word), "{word}: {note}");
        }
    }
    assert_eq!(MAX_PIECE_CHARS, 4_000);
}

/// A result of 300,000 characters with a mark at 5,000, at 150,000 and at its end.
fn long_result() -> String {
    let line = "Every line of the log is like this one, \u{130}\u{1F600}.\n";
    let mut all: Vec<char> = line.chars().cycle().take(300_000).collect();
    let marks = [
        (5_000, "MARK-1"),
        (150_000, "MARK-2 is here"),
        (299_994, "MARK-3"),
    ];
    for (at, mark) in marks {
        for (i, c) in mark.chars().enumerate() {
            all[at + i] = c;
        }
    }
    all.into_iter().collect()
}

/// The first position a search names, as a number.
fn position(found: &str) -> usize {
    let (_, rest) = found.split_once("[position ").expect("a position");
    let (number, _) = rest.split_once(']').expect("its end");
    number.replace(',', "").parse().expect("a number")
}

/// T-MCP3-18: a search gives exact text with its true position, and reading from there gives it again.
#[test]
fn t18_search_and_read() {
    let all = long_result();
    for query in ["MARK-2", "  mark-2 IS here ", "zebra here"] {
        let found = search(&all, query).unwrap_or_else(|e| panic!("{query}: {e}"));
        assert!(found.contains("MARK-2 is here"), "{query}: {found}");
        assert!(chars(&found) <= MAX_PIECE_CHARS);
        let at = position(&found);
        let (piece, note) = read_from(&all, at).expect("that position");
        assert_eq!(chars(&piece), MAX_PIECE_CHARS);
        let place = all.chars().skip(at).take(MAX_PIECE_CHARS);
        assert_eq!(piece, place.collect::<String>());
        assert!(piece.contains("MARK-2 is here"), "{query}: {at}");
        assert!(note.contains("left"), "{note}");
    }
    let many = search(&all, "every line of the log").expect("many places");
    assert!(chars(&many) <= MAX_PIECE_CHARS);
    let (end, note) = read_from(&all, 299_000).expect("the last part");
    assert!(chars(&end) == 1_000 && end.ends_with("MARK-3"));
    assert!(note.contains("end"), "{note}");
    for query in ["ZEBRAQUILL", "(((", ".*", "%"] {
        let not_found = search(&all, query).expect_err(query);
        assert!(not_found.contains("not found"), "{not_found}");
    }
}

/// T-MCP3-43: a position at the end or past it is an error that names the size.
#[test]
fn t43_past_the_end() {
    let all = long_result();
    let _ = read_from(&all, 299_999).expect("the last character");
    for past in [300_000, 300_001, usize::MAX] {
        let error = read_from(&all, past).expect_err("past the end");
        assert!(error.contains("300,000"), "{error}");
    }
}

/// T-MCP3-20: 1 MB is kept whole, and what is over is lost at a whole character.
#[test]
fn t20_one_megabyte() {
    assert_eq!(MAX_KEPT_BYTES, 1_048_576);
    let full = "a".repeat(MAX_KEPT_BYTES);
    assert_eq!(kept(&full), (full.as_str(), false));
    let over = format!("{full}b");
    assert_eq!(kept(&over), (full.as_str(), true));
    let split = format!("{}\u{1F600}", "a".repeat(MAX_KEPT_BYTES - 2));
    assert_eq!(kept(&split), (&split[..MAX_KEPT_BYTES - 2], true));
}
