//! `read_file` (P1.4 A8, R1, H25, H26): T-P1.4-82 to 89 and 108.

use serde_json::json;

use crate::fixture::git;
use crate::support::{T, assert_error};

fn body_lines(text: &str) -> Vec<&str> {
    text.lines().take_while(|l| !l.is_empty()).collect()
}

/// T-P1.4-82: a 5,000-line file in pages.
#[test]
fn t82_paging() {
    let t = T::new("t82");
    let first = t.read("big.txt");
    assert!(first.ok);
    let lines = body_lines(&first.model_text);
    assert_eq!(lines.len(), 2000);
    assert_eq!(lines[0], "1\tline 1");
    assert_eq!(lines[1999], "2000\tline 2000");
    assert!(
        first
            .model_text
            .contains("(lines 1-2000 of 5,000; more remains: call read_file with offset 2001.)"),
        "{}",
        &first.model_text[first.model_text.len() - 200..]
    );
    let page = |offset: u32, limit: Option<u32>| {
        let mut args = json!({ "path": "big.txt", "offset": offset });
        if let Some(l) = limit {
            args["limit"] = json!(l);
        }
        t.run("read_file", &args)
    };
    let second = page(2001, None);
    let l2 = body_lines(&second.model_text);
    assert_eq!(
        (l2[0], l2[l2.len() - 1]),
        ("2001\tline 2001", "4000\tline 4000")
    );
    assert!(second.model_text.contains("offset 4001"));
    let third = page(4001, None);
    let l3 = body_lines(&third.model_text);
    assert_eq!((l3.len(), l3[999]), (1000, "5000\tline 5000"));
    assert!(
        third.model_text.contains("end of file"),
        "{}",
        third.model_text
    );
    let last = page(5000, Some(1));
    assert_eq!(body_lines(&last.model_text), vec!["5000\tline 5000"]);
    let tail = page(4990, Some(2000));
    assert_eq!(body_lines(&tail.model_text).len(), 11);
    let past = page(5001, None);
    assert_error(&past, "offset 5001");
    assert!(
        past.model_text.contains("5,000 lines"),
        "{}",
        past.model_text
    );
}

/// T-P1.4-83: long lines are cut at 2,000 characters (Unicode scalar
/// values, H25), on character boundaries.
#[test]
fn t83_long_lines() {
    let t = T::new("t83");
    let cases: [(&str, String, String); 4] = [
        ("exact.txt", "a".repeat(2000), "a".repeat(2000)),
        ("over.txt", "b".repeat(2001), "b".repeat(2000)),
        ("accent.txt", "é".repeat(2001), "é".repeat(2000)),
        ("emoji.txt", "😀".repeat(3000), "😀".repeat(2000)),
    ];
    for (name, line, kept) in &cases {
        t.f.write(name, format!("{line}\n"));
        let run = t.read(name);
        assert!(run.ok, "{name}");
        let first = run.model_text.lines().next().unwrap_or_default();
        let cut = line.chars().count() > 2000;
        if cut {
            assert_eq!(
                first,
                format!("1\t{kept} … [line cut at 2,000 characters]"),
                "{name}"
            );
            assert!(
                run.model_text
                    .contains("1 line was cut at 2,000 characters"),
                "{name}"
            );
        } else {
            assert_eq!(first, format!("1\t{kept}"), "{name}");
        }
    }
    t.f.write("huge-line.txt", "z".repeat(1024 * 1024));
    let run = t.read("huge-line.txt");
    assert!(run.ok && run.model_text.contains("[line cut at 2,000 characters]"));
}

/// T-P1.4-84: line endings (H25).
#[test]
fn t84_line_endings() {
    let t = T::new("t84");
    let cases: [(&str, &[u8], &[&str]); 5] = [
        ("crlf.txt", b"a\r\nb\r\n", &["1\ta", "2\tb"]),
        ("mixed.txt", b"a\r\nb\nc\r\n", &["1\ta", "2\tb", "3\tc"]),
        ("no-final.txt", b"a\nb", &["1\ta", "2\tb"]),
        ("lone-cr.txt", b"a\rb\n", &["1\ta\rb"]),
        ("cr-crlf.txt", b"a\r\r\nb", &["1\ta\r", "2\tb"]),
    ];
    for (name, bytes, want) in cases {
        t.f.write(name, bytes);
        let run = t.read(name);
        let got: Vec<&str> = run.model_text.split('\n').take(want.len()).collect();
        assert_eq!(got, want, "{name}: {:?}", run.model_text);
        assert!(
            run.model_text.contains(&format!("of {}", want.len())),
            "{name}: {}",
            run.model_text
        );
    }
}

/// T-P1.4-85: non-UTF-8 text is decoded lossily, with a note.
#[test]
fn t85_lossy() {
    let t = T::new("t85");
    t.f.write("latin1.txt", b"caf\xe9\nok\n\xff end\n");
    let run = t.read("latin1.txt");
    assert!(run.ok);
    assert!(
        run.model_text
            .starts_with("1\tcaf\u{FFFD}\n2\tok\n3\t\u{FFFD} end\n"),
        "{}",
        run.model_text
    );
    assert!(
        run.model_text.contains("not valid UTF-8"),
        "{}",
        run.model_text
    );
    let clean = t.read("README.md");
    assert!(!clean.model_text.contains("not valid UTF-8"));
}

/// T-P1.4-86: binary detection on the first 8 KB, and UTF-16 with a BOM
/// (H26).
#[test]
fn t86_binary_and_utf16() {
    let t = T::new("t86");
    let mut at0 = [b'a'; 100];
    at0[0] = 0;
    let mut at8191 = vec![b'a'; 9000];
    at8191[8191] = 0;
    let mut at8192 = vec![b'a'; 9000];
    at8192[8192] = 0;
    let png: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR";
    for (name, bytes) in [
        ("nul0.bin", &at0[..]),
        ("nul8191.bin", &at8191[..]),
        ("img.png", png),
    ] {
        t.f.write(name, bytes);
        let run = t.read(name);
        assert!(
            !run.ok && run.model_text.contains("binary"),
            "{name}: {}",
            run.model_text
        );
    }
    t.f.write("nul8192.txt", &at8192);
    assert!(t.read("nul8192.txt").ok, "a NUL past 8 KB is not binary");
    let utf16 = |be: bool, bom: bool| {
        let mut out = Vec::new();
        if bom {
            out.extend_from_slice(if be { &[0xFE, 0xFF] } else { &[0xFF, 0xFE] });
        }
        for u in "Hello\r\nWörld 😀\n".encode_utf16() {
            out.extend_from_slice(&if be { u.to_be_bytes() } else { u.to_le_bytes() });
        }
        out
    };
    for (name, be) in [("le.txt", false), ("be.txt", true)] {
        t.f.write(name, utf16(be, true));
        let run = t.read(name);
        assert!(
            run.model_text.starts_with("1\tHello\n2\tWörld 😀\n"),
            "{name}: {}",
            run.model_text
        );
    }
    t.f.write("le-nobom.txt", utf16(false, false));
    let run = t.read("le-nobom.txt");
    assert!(
        !run.ok && run.model_text.contains("binary"),
        "{}",
        run.model_text
    );
    t.f.write("empty.txt", b"");
    assert!(t.read("empty.txt").ok);
}

/// T-P1.4-87: offsets and empty files (H25).
#[test]
fn t87_offsets_and_empty() {
    let t = T::new("t87");
    t.f.write("empty.txt", b"");
    t.f.write("one.txt", b"only\n");
    let e = t.read("empty.txt");
    assert!(e.ok && e.model_text.contains("0 lines"), "{}", e.model_text);
    let e1 = t.run("read_file", &json!({ "path": "empty.txt", "offset": 1 }));
    assert!(
        e1.ok && e1.model_text.contains("0 lines"),
        "{}",
        e1.model_text
    );
    let past = t.run("read_file", &json!({ "path": "one.txt", "offset": 2 }));
    assert!(
        !past.ok && past.model_text.contains("1 line"),
        "{}",
        past.model_text
    );
}

/// T-P1.4-88: the 20,000-token cap, with a note that says how to go on.
#[test]
fn t88_result_cap() {
    let t = T::new("t88");
    let line = "x".repeat(1990);
    let text: String = (0..2000).fold(String::new(), |mut acc, _| {
        acc.push_str(&format!("{line}\n"));
        acc
    });
    t.f.write("wide.txt", text);
    let run = t.read("wide.txt");
    assert!(run.ok);
    assert!(
        run.model_text.len().div_ceil(3) <= 20_000,
        "{} bytes",
        run.model_text.len()
    );
    let shown = body_lines(&run.model_text).len();
    assert!(shown > 10 && shown < 2000);
    let next = shown + 1;
    assert!(
        run.model_text.contains("output capped at 20,000 tokens")
            && run
                .model_text
                .contains(&format!("Continue with offset {next}.")),
        "{}",
        &run.model_text[run.model_text.len() - 300..]
    );
    assert!(run.full_text.len() > run.model_text.len());
    let more = t.run("read_file", &json!({ "path": "wide.txt", "offset": next }));
    let first = body_lines(&more.model_text)[0].to_owned();
    assert!(first.starts_with(&format!("{next}\t")), "{first:.20}");
}

/// T-P1.4-89: folders, missing files, a UTF-8 BOM (H25).
#[test]
fn t89_folders_missing_bom() {
    let t = T::new("t89");
    let dir = t.read("src");
    assert!(
        !dir.ok && dir.model_text.contains("folder"),
        "{}",
        dir.model_text
    );
    let missing = t.read("missing.txt");
    assert!(
        !missing.ok && missing.model_text.starts_with("not found"),
        "{}",
        missing.model_text
    );
    t.f.write("bom.txt", b"\xEF\xBB\xBFfirst\n");
    let bom = t.read("bom.txt");
    assert!(
        bom.model_text.starts_with("1\tfirst\n"),
        "{:?}",
        bom.model_text
    );
}

/// T-P1.4-108: `read_file` reads ignored files and `.git` contents (only
/// walkers skip them).
#[test]
fn t108_read_ignores_ignore_rules() {
    let t = T::new("t108");
    git(&t.f.repo, &["init", "-q"]);
    t.f.write(".gitignore", "*.log\n");
    t.f.write("a.log", "logged\n");
    assert!(t.read("a.log").ok);
    let cfg = t.read(".git/config");
    assert!(cfg.ok, "{}", cfg.model_text);
}
