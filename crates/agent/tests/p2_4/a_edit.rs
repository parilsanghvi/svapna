//! `edit_file`'s matcher and writer (T2): T-P2.4-03 to 09 and 11's Stop row.

use svapna_agent::tools::edit::{
    EditError, EditFileArgs, apply_edit, check_args, normalize, snippet,
};

use crate::h::{Lab, edit_at, edit_with, names, numbered, state};

fn edited(original: &str, old: &str, new: &str, all: bool) -> String {
    apply_edit(original, old, new, all)
        .unwrap_or_else(|e| panic!("{old:?}: {e}"))
        .text
}

/// The line numbers a snippet shows.
fn shown_lines(s: &str) -> Vec<usize> {
    s.lines()
        .filter_map(|l| l.split('\t').next().and_then(|n| n.parse().ok()))
        .collect()
}

/// T-P2.4-03: a single match is replaced and the model gets the edited lines with up to 3 lines of context, numbered as `read_file` numbers them (T2, A9).
#[test]
fn t03_single_match_and_snippet() {
    let file = numbered(20, "\n");
    let rows: [(
        &str,
        &str,
        &str,
        std::ops::RangeInclusive<usize>,
        (usize, usize),
    ); 5] = [
        ("a", "line 10\n", "ten\nTEN\n", 7..=14, (2, 1)),
        ("b", "line 1\n", "ONE\n", 1..=4, (1, 1)),
        ("c", "line 20\n", "TWENTY\n", 17..=20, (1, 1)),
        ("d", "line 5\nline 6\n", "", 2..=8, (0, 2)),
        ("e", "ine 7", "INE 7", 4..=10, (1, 1)),
    ];
    for (row, old, new, lines, (plus, minus)) in rows {
        let e = apply_edit(&file, old, new, false).expect(row);
        assert_eq!(e.text, file.replacen(old, new, 1), "{row}");
        let s = snippet(&e);
        assert_eq!(
            shown_lines(&s),
            lines.clone().collect::<Vec<_>>(),
            "{row}: {s}"
        );
        let new_lines: Vec<&str> = e.text.lines().collect();
        for l in s.lines() {
            let (n, t) = l.split_once('\t').expect("numbered");
            let n: usize = n.parse().expect("n");
            assert_eq!(t, new_lines[n - 1], "{row}: line {n}");
        }
        assert_eq!((e.added, e.removed), (plus, minus), "{row}");
    }
    let lab = Lab::new("t03");
    let p = lab.put("src/main.rs", &file);
    let (run, started) = edit_at(&p, "line 10\n", "ten\nTEN\n", false);
    assert!(run.run.ok, "{}", run.run.model_text);
    assert_eq!(run.run.display, "edited f (+2 \u{2212}1 lines)");
    assert!(
        run.run.model_text.contains("7\tline 7\n"),
        "{}",
        run.run.model_text
    );
    assert!(run.run.model_text.contains("10\tten\n11\tTEN\n"));
    assert!(run.run.model_text.contains("14\tline 13\n"));
    assert!(!run.run.model_text.contains("15\tline 14"));
    assert_eq!(started.len(), 1, "L8: one started record");
    assert_eq!(
        std::fs::read_to_string(&p).expect("read"),
        file.replacen("line 10\n", "ten\nTEN\n", 1)
    );
}

/// T-P2.4-04: lines outside the replaced text keep their endings; the new text takes the dominant ending, LF on a tie or with no break (T2, R3-2, A9).
#[test]
fn t04_line_endings_kept() {
    let rows: [(&str, &str, &str, &str, &str); 10] = [
        ("1 lf", "a\nb\nc\n", "b\n", "X\nY\n", "a\nX\nY\nc\n"),
        (
            "2 crlf",
            "a\r\nb\r\nc\r\n",
            "b\n",
            "X\nY\n",
            "a\r\nX\r\nY\r\nc\r\n",
        ),
        (
            "2 crlf new crlf",
            "a\r\nb\r\nc\r\n",
            "b\n",
            "X\r\nY\r\n",
            "a\r\nX\r\nY\r\nc\r\n",
        ),
        (
            "3 lf new crlf",
            "a\nb\nc\n",
            "b\n",
            "X\r\nY\r\n",
            "a\nX\nY\nc\n",
        ),
        (
            "4 mixed",
            "l1\r\nl2\r\nl3\r\nl4\nl5\nl6\nl7\r\n",
            "l2\n",
            "X\nY\n",
            "l1\r\nX\r\nY\r\nl3\r\nl4\nl5\nl6\nl7\r\n",
        ),
        (
            "5 mixed2",
            "l1\r\nl2\r\nl3\nl4\nl5\n",
            "l2\n",
            "X\nY\n",
            "l1\r\nX\nY\nl3\nl4\nl5\n",
        ),
        (
            "6 tie",
            "l1\r\nl2\r\nl3\nl4\n",
            "l2\n",
            "X\nY\n",
            "l1\r\nX\nY\nl3\nl4\n",
        ),
        ("7 noeol", "one line", "one line", "X\nY", "X\nY"),
        ("8 cr", "a\rb\rc", "b", "X\nY", "a\rX\nY\rc"),
        (
            "9 crlf old crlf",
            "line 1\r\nline 2\r\nline 3\r\nline 4\r\n",
            "line 3\r\n",
            "three\n",
            "line 1\r\nline 2\r\nthree\r\nline 4\r\n",
        ),
    ];
    for (row, file, old, new, want) in rows {
        assert_eq!(edited(file, old, new, false), want, "{row}");
    }
}

/// T-P2.4-05: matching reads CRLF and lone CR as LF in the file and in both strings (T2, R3-2).
#[test]
fn t05_matching_ignores_line_endings() {
    let crlf = numbered(6, "\r\n");
    let lf = numbered(6, "\n");
    let rows: [(&str, &str, &str, &str); 6] = [
        (
            "a",
            &crlf,
            "line 3\nline 4",
            "line 1\r\nline 2\r\nX\r\nline 5\r\nline 6\r\n",
        ),
        (
            "b",
            &lf,
            "line 3\r\nline 4",
            "line 1\nline 2\nX\nline 5\nline 6\n",
        ),
        ("c", "a\rb\rc", "a\nb", "X\rc"),
        (
            "d",
            &crlf,
            "line 3\r",
            "line 1\r\nline 2\r\nXline 4\r\nline 5\r\nline 6\r\n",
        ),
        (
            "e",
            "l1\r\nl2\r\nl3\r\nl4\nl5\n",
            "l3\nl4",
            "l1\r\nl2\r\nX\nl5\n",
        ),
        (
            "f",
            &lf,
            "line 3\rline 4",
            "line 1\nline 2\nX\nline 5\nline 6\n",
        ),
    ];
    for (row, file, old, want) in rows {
        let e = apply_edit(file, old, "X", false).unwrap_or_else(|e| panic!("{row}: {e}"));
        assert_eq!(e.count, 1, "{row}");
        assert_eq!(e.text, want, "{row}");
    }
}

/// T-P2.4-06: zero and several matches are errors that say which; replaceAll replaces every original occurrence once (T2, A9).
#[test]
fn t06_zero_several_replace_all() {
    let rep = "foo\nbar foo\nfoo\n";
    assert_eq!(
        apply_edit(rep, "missing", "x", false).expect_err("a"),
        EditError::NotFound
    );
    let several = apply_edit(rep, "foo", "x", false).expect_err("b");
    assert_eq!(several, EditError::Ambiguous(3));
    let text = several.to_string();
    for w in ["3 times", "context", "replaceAll"] {
        assert!(text.contains(w), "b: {text}");
    }
    assert!(EditError::NotFound.to_string().contains("not found"));
    let c = apply_edit(rep, "foo", "x", true).expect("c");
    assert_eq!((c.text.as_str(), c.count), ("x\nbar x\nx\n", 3));
    assert_eq!(
        apply_edit(rep, "missing", "x", true).expect_err("d"),
        EditError::NotFound
    );
    let e = apply_edit("aaa", "aa", "X", false).expect("e: one non-overlapping match");
    assert_eq!(e.text, "Xa");
    assert_eq!(
        apply_edit("x\r\nx\n", "x\n", "y", false).expect_err("f"),
        EditError::Ambiguous(2)
    );
    let g = apply_edit(rep, "foo", "foofoo", true).expect("g");
    assert_eq!(g.text, "foofoo\nbar foofoo\nfoofoo\n");
}

fn args(old: &str, new: &str) -> EditFileArgs {
    EditFileArgs {
        path: "f".to_owned(),
        old_string: old.to_owned(),
        new_string: new.to_owned(),
        replace_all: None,
        description: None,
    }
}

/// T-P2.4-07: an empty `oldString`, or one equal to `newString` (also after normalising line endings, Q5), is refused; an empty `newString` deletes (T2).
#[test]
fn t07_invalid_strings() {
    assert_eq!(check_args(&args("", "x")), Err(EditError::EmptyOld));
    assert_eq!(check_args(&args("a", "a")), Err(EditError::Unchanged));
    assert_eq!(
        check_args(&args("line 1\r\n", "line 1\n")),
        Err(EditError::Unchanged)
    );
    assert_eq!(check_args(&args("a", "")), Ok(()));
    assert_eq!(normalize("a\r\nb\rc\n"), "a\nb\nc\n");
    let lab = Lab::new("t07");
    let p = lab.put("a.txt", "a\nb\n");
    let before = state(&p);
    for (old, new) in [("", "x"), ("a", "a"), ("a\r\n", "a\n")] {
        let (run, started) = edit_at(&p, old, new, false);
        assert!(!run.run.ok, "{old:?}");
        assert!(started.is_empty(), "{old:?}: nothing started");
        assert_eq!(state(&p), before, "{old:?}");
    }
    let (run, _) = edit_at(&p, "a\n", "", false);
    assert!(run.run.ok, "{}", run.run.model_text);
    assert_eq!(std::fs::read_to_string(&p).expect("r"), "b\n");
}

/// T-P2.4-08: binary, UTF-16, invalid UTF-8, over-10-MiB, read-only, folder, missing and empty files are refused with a reason and left unchanged; a NUL after 8 KB is still text (T2, A9).
#[test]
fn t08_files_refused() {
    let lab = Lab::new("t08");
    let mut bin = b"text ".to_vec();
    bin.push(0);
    bin.extend_from_slice(b" more\n");
    let mut late = "x".repeat(9_000).into_bytes();
    late.push(0);
    late.extend_from_slice(b"\nold\n");
    let mut u16bom = vec![0xFF, 0xFE];
    for c in "old\n".encode_utf16() {
        u16bom.extend_from_slice(&c.to_le_bytes());
    }
    let mut u16raw = Vec::new();
    for c in "old\n".encode_utf16() {
        u16raw.extend_from_slice(&c.to_le_bytes());
    }
    let mut bad = b"old ".to_vec();
    bad.push(0xFF);
    bad.push(b'\n');
    let limit = 10 * 1024 * 1024;
    let mut exact = vec![b'a'; limit - 4];
    exact.extend_from_slice(b"old\n");
    let mut over = exact.clone();
    over.insert(0, b'a');
    let rows: Vec<(&str, Vec<u8>, Option<&str>)> = vec![
        ("bin.dat", bin, Some("binary")),
        ("u16.txt", u16bom, Some("UTF-16")),
        ("u16raw.txt", u16raw, Some("binary")),
        ("bad.txt", bad, Some("UTF-8")),
        ("late-nul.txt", late, None),
        ("exact.txt", exact, None),
        ("over.txt", over, Some("10 MiB")),
        ("empty.txt", Vec::new(), Some("not found")),
    ];
    for (name, bytes, refused) in rows {
        let p = lab.put(name, &bytes);
        let before = state(&p);
        let (run, _) = edit_at(&p, "old", "new", false);
        match refused {
            Some(word) => {
                assert!(!run.run.ok, "{name}");
                assert!(
                    run.run.model_text.contains(word),
                    "{name}: {}",
                    run.run.model_text
                );
                assert_eq!(state(&p), before, "{name}");
                assert!(run.log.is_empty(), "T7: {name} logs no write");
            }
            None => assert!(run.run.ok, "{name}: {}", run.run.model_text),
        }
    }
    let ro = lab.put("ro.txt", "old\n");
    let mut perms = std::fs::metadata(&ro).expect("m").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&ro, perms).expect("ro");
    let before = state(&ro);
    let (run, _) = edit_at(&ro, "old", "new", false);
    assert!(
        run.run.model_text.contains("read-only"),
        "{}",
        run.run.model_text
    );
    assert_eq!(state(&ro), before);
    let dir = lab.base.join("src");
    std::fs::create_dir_all(&dir).expect("dir");
    let (run, _) = edit_at(&dir, "old", "new", false);
    assert!(
        run.run.model_text.contains("folder"),
        "{}",
        run.run.model_text
    );
    let (run, _) = edit_at(&lab.at("nope.txt"), "old", "new", false);
    assert!(
        run.run.model_text.contains("not found"),
        "Q7: {}",
        run.run.model_text
    );
    assert!(!lab.at("nope.txt").exists());
}

/// T-P2.4-09: a UTF-8 BOM stays the file's first bytes, once, and is not matchable text (T2).
#[test]
fn t09_bom_kept() {
    let lab = Lab::new("t09");
    let body = numbered(5, "\n");
    let p = lab.put("bom.txt", format!("\u{FEFF}{body}"));
    let (run, _) = edit_at(&p, "line 2", "TWO", false);
    assert!(run.run.ok);
    let (run, _) = edit_at(&p, "line 1", "ONE", false);
    assert!(run.run.ok);
    let bytes = std::fs::read(&p).expect("r");
    assert_eq!(&bytes[..3], b"\xEF\xBB\xBF");
    assert_eq!(
        String::from_utf8_lossy(&bytes[3..]),
        "ONE\nTWO\nline 3\nline 4\nline 5\n"
    );
    let (run, _) = edit_at(&p, "\u{FEFF}ONE", "x", false);
    assert!(!run.run.ok, "c: the BOM is not text");
}

/// T-P2.4-11 (a, library form): a Stop before the write leaves the file and the folder as they were, with "interrupted by the user" (P1.5 S2, Q48).
#[test]
fn t11_stop_writes_nothing() {
    let lab = Lab::new("t11");
    let p = lab.put("src/a.txt", "old\n");
    let before = state(&p);
    let (run, _) = edit_with(&p, "old", "new", false, true);
    assert!(!run.run.ok);
    assert!(
        run.run.model_text.contains("interrupted by the user"),
        "{}",
        run.run.model_text
    );
    assert_eq!(state(&p), before);
    assert_eq!(names(&lab.at("src")), ["a.txt"]);
}
