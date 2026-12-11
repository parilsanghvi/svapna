//! Scripts: the hold on real lab files (T-A3-56, 57, 60, 63), the known test over a hash table (T-A3-58), the views and their cuts (T-A3-65), and pins (T-A3-64).

use std::fs::OpenOptions;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

use svapna_agent::auto::scripts::{
    FileState, Hasher, MAX_HELD, Predicate, RunFile, VIEW_BYTES, VIEW_LINES, ViewSources,
    cut_content, cut_diff, diff_entries, hold_file, is_known, pins_of, relative, view,
};
use svapna_agent::auto::{AutoSeams, IoCounts};
use svapna_policy::KnownRun as _;
use svapna_protocol::{DiffAgainst, DiffEntry, ScriptPin, Unheld};

use crate::fixture::Root;

/// A path as the engine reports it: long form, no `\\?\`.
fn norm(p: &Path) -> String {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy().into_owned();
    s.strip_prefix(r"\\?\").map_or(s.clone(), str::to_owned)
}

fn writable(p: &Path) -> bool {
    OpenOptions::new().append(true).open(p).is_ok()
}

/// A fake hasher: a fixed filtered and raw id per relative path, a baseline table, blob texts, and a record of raw requests.
#[derive(Default)]
struct Table {
    hashes: Vec<(String, String, String)>,
    baseline: Vec<(String, String)>,
    blobs: Vec<(String, Vec<u8>)>,
    raw_asked: Mutex<u32>,
}

impl Hasher for Table {
    fn filtered(&self, rel: &str, _bytes: &[u8]) -> Option<String> {
        self.hashes
            .iter()
            .find(|(p, _, _)| p == rel)
            .map(|(_, f, _)| f.clone())
    }

    fn raw(&self, bytes: &[u8]) -> Option<String> {
        *self
            .raw_asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner) += 1;
        let _ = bytes;
        self.hashes.first().map(|(_, _, r)| r.clone())
    }

    fn baseline(&self, rel: &str) -> Option<String> {
        self.baseline
            .iter()
            .find(|(p, _)| p == rel)
            .map(|(_, b)| b.clone())
    }

    fn blob_text(&self, blob: &str) -> Option<Vec<u8>> {
        self.blobs
            .iter()
            .find(|(b, _)| b == blob)
            .map(|(_, t)| t.clone())
    }
}

fn pin(path: &str, blob: &str) -> ScriptPin {
    ScriptPin {
        path: path.to_owned(),
        blob: blob.to_owned(),
    }
}

/// T-A3-56, 63 [L]: the hold's answer per kind of file: held, missing, folder, more than one link, over 64 MiB, open for writing elsewhere (S1, S2, S4).
#[test]
fn t56_hold_kinds() {
    let root = Root::new("a3-t56");
    let seams = AutoSeams::default();
    let plain = root.write("w.sh", "echo w\n");
    match hold_file(&norm(&plain), &seams) {
        FileState::Held { bytes, file } => {
            assert_eq!(bytes, b"echo w\n");
            assert!(!writable(&plain), "S2: no write sharing while held");
            assert!(
                std::fs::remove_file(&plain).is_err(),
                "S2: no delete while held"
            );
            drop(file);
            assert!(writable(&plain), "HC: closed when dropped");
        }
        other => panic!("held: {other:?}"),
    }
    let missing = root.path.join("x.py");
    assert!(matches!(
        hold_file(&missing.display().to_string(), &seams),
        FileState::Unheld(Unheld::Missing)
    ));
    let folder = root.dir("src");
    assert!(matches!(
        hold_file(&norm(&folder), &seams),
        FileState::Unheld(Unheld::Folder)
    ));
    let hl = root.write("hl.sh", "echo hl\n");
    std::fs::hard_link(&hl, root.path.join("hl2.sh")).expect("hard link");
    assert!(matches!(
        hold_file(&norm(&hl), &seams),
        FileState::Unheld(Unheld::MultiLink)
    ));
    let big = root.path.join("big64.sh");
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&big)
        .expect("big")
        .set_len(MAX_HELD + 1)
        .expect("set_len");
    assert!(matches!(
        hold_file(&norm(&big), &seams),
        FileState::Unheld(Unheld::TooLarge)
    ));
    let exact = root.path.join("exact64.sh");
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&exact)
        .expect("exact")
        .set_len(MAX_HELD)
        .expect("set_len");
    assert!(
        matches!(hold_file(&norm(&exact), &seams), FileState::Held { .. }),
        "exactly 64 MiB is held"
    );
    let busy = root.write("busy.sh", "echo busy\n");
    let writer = OpenOptions::new().write(true).open(&busy).expect("writer");
    match hold_file(&norm(&busy), &seams) {
        FileState::Busy { bytes } => assert_eq!(bytes.as_deref(), Some(&b"echo busy\n"[..])),
        other => panic!("S4: open for writing elsewhere: {other:?}"),
    }
    drop(writer);
    assert!(matches!(
        hold_file(&norm(&busy), &seams),
        FileState::Held { .. }
    ));
}

/// T-A3-63 [L] DM: a file found replaced by a symbolic link at the open is `link` (A3-A12, Q12).
#[test]
fn t63_link_at_open() {
    let root = Root::new("a3-t63");
    let target = root.write("real.sh", "echo real\n");
    if !root.symlink_file("ln.sh", &target.display().to_string()) {
        println!("SKIPPED: needs Developer Mode or elevation for a symbolic link (P1.4 G10)");
        return;
    }
    let link = format!("{}\\ln.sh", norm(&root.path));
    assert!(matches!(
        hold_file(&link, &AutoSeams::default()),
        FileState::Unheld(Unheld::Link)
    ));
}

/// T-A3-57, 60 [L]: the bytes hashed are the bytes read through the held handle; a write tried at SEAM-HOLD-S's gate after the open fails, and the hard link made after the hold can't be written through (S2, S3, Q25).
#[test]
fn t57_bytes_are_the_held_bytes() {
    let root = Root::new("a3-t57");
    let w = root.write("w.sh", "echo original\n");
    let path = norm(&w);
    let hashed: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let seen = Arc::clone(&hashed);
    let table = Table {
        hashes: vec![("w.sh".to_owned(), "f".to_owned(), "r".to_owned())],
        baseline: vec![("w.sh".to_owned(), "f".to_owned())],
        ..Table::default()
    };
    let counts = Arc::new(IoCounts::default());
    let seams = AutoSeams {
        io: Some(Arc::clone(&counts)),
        ..AutoSeams::default()
    };
    let pins: Vec<ScriptPin> = Vec::new();
    let ws = norm(&root.path);
    let p = Predicate::new(&ws, Some(&table), &pins, &seams);
    assert!(p.known(&path), "known through the baseline");
    let files = p.into_files();
    assert_eq!(counts.opens.load(Ordering::Relaxed), 1);
    let FileState::Held { bytes, .. } = &files[0].state else {
        panic!("held");
    };
    *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(bytes.clone());
    assert!(
        std::fs::write(&w, "echo changed\n").is_err(),
        "a rewrite after the open fails with a sharing violation"
    );
    assert!(
        OpenOptions::new().append(true).open(&w).is_err(),
        "append fails"
    );
    assert!(
        std::fs::rename(&w, root.path.join("moved.sh")).is_err(),
        "rename fails"
    );
    let parent_rename = std::fs::rename(&root.path, root.path.with_extension("moved"));
    assert!(parent_rename.is_err(), "renaming the folder fails");
    if std::fs::hard_link(&w, root.path.join("w-link.sh")).is_ok() {
        assert!(
            OpenOptions::new()
                .write(true)
                .open(root.path.join("w-link.sh"))
                .is_err(),
            "writing through a link made after the hold fails (Q25)"
        );
    }
    assert_eq!(
        hashed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_deref(),
        Some(&b"echo original\n"[..])
    );
    drop(files);
    assert!(writable(&w), "HC");
}

/// T-A3-58 [U]: S4 over a hash table: filtered against the baseline, raw only against the baseline and only when filtered misses, a pin only by its filtered blob for its own path (P-S5).
#[test]
fn t58_known_table() {
    let (f, r, x) = ("F", "R", "X");
    let other_path = [pin("g.sh", f)];
    let rows: Vec<(&str, Option<&str>, Vec<ScriptPin>, bool)> = vec![
        ("BASE F", Some(f), vec![], true),
        ("BASE R (raw)", Some(r), vec![], true),
        ("BASE X", Some(x), vec![], false),
        ("pin F", None, vec![pin("f.sh", f)], true),
        (
            "pin R (no raw against a pin)",
            None,
            vec![pin("f.sh", r)],
            false,
        ),
        ("BASE X, pin F", Some(x), vec![pin("f.sh", f)], true),
        ("BASE R, pin R", Some(r), vec![pin("f.sh", r)], true),
        ("pin F for another path", None, other_path.to_vec(), false),
        (
            "pin F in another chat (not in this chat's list)",
            None,
            vec![],
            false,
        ),
    ];
    for (label, base, pins, want) in rows {
        assert_eq!(
            is_known("f.sh", Some(f), || Some(r.to_owned()), base, &pins),
            want,
            "{label}"
        );
    }
    let mut asked = 0;
    assert!(is_known(
        "f.sh",
        Some(f),
        || {
            asked += 1;
            Some(r.to_owned())
        },
        Some(f),
        &[]
    ));
    assert_eq!(asked, 0, "no raw request when the filtered hash hits BASE");
    assert!(
        !is_known("f.sh", None, || Some(f.to_owned()), Some(f), &[]),
        "no hash, not known"
    );
}

/// T-A3-58 [L]: the same through the predicate on a held file, with SEAM-HASH's table; a file outside the workspace is never known (Z3).
#[test]
fn t58_predicate_with_hash_table() {
    let root = Root::new("a3-t58");
    let ws = root.dir("ws");
    let f = root.write("ws/f.sh", "echo f\n");
    let o = root.write("other/x.sh", "echo x\n");
    let table = Table {
        hashes: vec![("f.sh".to_owned(), "F".to_owned(), "R".to_owned())],
        baseline: vec![("f.sh".to_owned(), "R".to_owned())],
        ..Table::default()
    };
    let seams = AutoSeams::default();
    let none: Vec<ScriptPin> = Vec::new();
    let ws_s = norm(&ws);
    let p = Predicate::new(&ws_s, Some(&table), &none, &seams);
    assert!(p.known(&norm(&f)), "raw fallback against BASE");
    assert_eq!(
        *table
            .raw_asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
        1
    );
    assert!(!p.known(&norm(&o)), "Z3: outside");
    let files = p.into_files();
    assert!(
        files.iter().any(|x| x.rel.is_none() && !x.known),
        "outside has no relative path"
    );
    assert!(
        pins_of(&files).iter().all(|x| x.path == "f.sh"),
        "S5: never pinned outside"
    );
    drop(files);
    let pins = vec![pin("f.sh", "R")];
    let only_pin = Table {
        hashes: vec![("f.sh".to_owned(), "F".to_owned(), "R".to_owned())],
        ..Table::default()
    };
    let p = Predicate::new(&ws_s, Some(&only_pin), &pins, &seams);
    assert!(
        !p.known(&norm(&f)),
        "P-S5: a pin of the raw blob doesn't match"
    );
    drop(p);
    let p = Predicate::new(&ws_s, None, &none, &seams);
    assert!(!p.known(&norm(&f)), "no clone, nothing known");
}

/// T-A3-64 [U]: S5's pins: each held file inside the workspace with its filtered blob, workspace-relative with forward slashes; unheld and outside files never.
#[test]
fn t64_pins_of() {
    let root = Root::new("a3-t64");
    let a = root.write("ws/scripts/new.sh", "echo n\n");
    let seams = AutoSeams::default();
    let FileState::Held { bytes, file } = hold_file(&norm(&a), &seams) else {
        panic!("held");
    };
    let files = vec![
        RunFile {
            path: norm(&a),
            rel: Some("scripts/new.sh".to_owned()),
            state: FileState::Held { bytes, file },
            filtered: Some("blob1".to_owned()),
            known: false,
        },
        RunFile {
            path: "x".to_owned(),
            rel: Some("x.py".to_owned()),
            state: FileState::Unheld(Unheld::Missing),
            filtered: None,
            known: false,
        },
        RunFile {
            path: "o".to_owned(),
            rel: None,
            state: FileState::Unheld(Unheld::MultiLink),
            filtered: None,
            known: false,
        },
    ];
    assert_eq!(pins_of(&files), vec![pin("scripts/new.sh", "blob1")]);
}

fn held(root: &Root, rel: &str, text: &[u8], filtered: &str) -> RunFile {
    let p = root.write(rel, text);
    let FileState::Held { bytes, file } = hold_file(&norm(&p), &AutoSeams::default()) else {
        panic!("held {rel}");
    };
    RunFile {
        path: norm(&p),
        rel: Some(rel.to_owned()),
        state: FileState::Held { bytes, file },
        filtered: Some(filtered.to_owned()),
        known: false,
    }
}

/// T-A3-65 [U]: the views: whole content, a diff against the baseline or the newest pin, binary, unheld (S6, Q11, Q13).
#[test]
fn t65_views() {
    let root = Root::new("a3-t65");
    let no_copy = |_: &str| None;
    let none = ViewSources {
        pins: &[],
        copy: &no_copy,
        hasher: None,
    };
    let n = held(&root, "n.sh", b"a\nb\nc\n", "hn");
    let v = view(&n, &none);
    assert_eq!(v.size, Some(6));
    assert_eq!(v.hash.as_deref(), Some("hn"));
    assert_eq!(v.binary, Some(false));
    assert_eq!(v.lines, Some(3));
    assert_eq!(v.content.as_deref(), Some("a\nb\nc\n"));
    assert_eq!(v.truncated, Some(false));
    assert!(v.diff.is_none() && v.diff_against.is_none() && v.unheld.is_none());
    let base_text = b"l1\nl2\nl3\nl4\nl5\nl6\nl7\nl8\nl9\n".to_vec();
    let table = Table {
        baseline: vec![("build.sh".to_owned(), "base".to_owned())],
        blobs: vec![("base".to_owned(), base_text)],
        ..Table::default()
    };
    let b = held(
        &root,
        "build.sh",
        b"l1\nL2\nl3\nl4\nl5\nl6\nl7\nl8\nl9\n",
        "hb",
    );
    let with_base = ViewSources {
        pins: &[],
        copy: &no_copy,
        hasher: Some(&table),
    };
    let v = view(&b, &with_base);
    assert_eq!(v.diff_against, Some(DiffAgainst::Baseline));
    assert!(v.content.is_none());
    let mut d = v.diff.expect("diff");
    if d.get(1) == Some(&DiffEntry::Add { text: "L2".into() }) {
        d.swap(1, 2);
    }
    assert_eq!(
        d,
        vec![
            DiffEntry::Same { text: "l1".into() },
            DiffEntry::Del { text: "l2".into() },
            DiffEntry::Add { text: "L2".into() },
            DiffEntry::Same { text: "l3".into() },
            DiffEntry::Same { text: "l4".into() },
            DiffEntry::Same { text: "l5".into() },
            DiffEntry::Skip { count: 4 },
        ],
        "3 lines of context, the rest one skip with its exact count"
    );
    let pins = [pin("build.sh", "p1"), pin("build.sh", "p2")];
    let copies = |blob: &str| match blob {
        "p1" => Some(b"old\n".to_vec()),
        "p2" => Some(b"l1\nL2\nl3\nl4\nl5\nl6\nl7\nl8\nX\n".to_vec()),
        _ => None,
    };
    let with_pins = ViewSources {
        pins: &pins,
        copy: &copies,
        hasher: Some(&table),
    };
    let v = view(&b, &with_pins);
    assert_eq!(
        v.diff_against,
        Some(DiffAgainst::Pin),
        "the newest pin wins over BASE"
    );
    let d = v.diff.expect("diff");
    assert!(
        d.contains(&DiffEntry::Del { text: "X".into() }),
        "against p2, the newer: {d:?}"
    );
    assert!(d.contains(&DiffEntry::Add { text: "l9".into() }));
    let bin = held(&root, "bin.dat", b"ab\0cd", "hbin");
    let v = view(&bin, &none);
    assert_eq!(v.binary, Some(true));
    assert_eq!(v.size, Some(5));
    assert_eq!(v.hash.as_deref(), Some("hbin"));
    assert_eq!(v.truncated, Some(false));
    assert!(v.lines.is_none() && v.content.is_none() && v.diff.is_none());
    let bad = held(&root, "bad.sh", b"echo \xff\n", "hbad");
    assert_eq!(
        view(&bad, &none).binary,
        Some(true),
        "one invalid UTF-8 byte"
    );
    let unheld = RunFile {
        path: "p".to_owned(),
        rel: Some("x.py".to_owned()),
        state: FileState::Unheld(Unheld::Missing),
        filtered: None,
        known: false,
    };
    let v = view(&unheld, &none);
    assert_eq!(
        serde_json::to_value(&v).expect("json"),
        serde_json::json!({ "path": "p", "unheld": "missing" }),
        "an unheld view carries only path and unheld"
    );
    let ctl = held(
        &root,
        "ctl.sh",
        "echo \u{202E}\u{200B}\u{1b}\u{7}\n".as_bytes(),
        "hctl",
    );
    assert_eq!(
        view(&ctl, &none).content.as_deref(),
        Some("echo \u{202E}\u{200B}\u{1b}\u{7}\n"),
        "control, format and bidi characters reach the wire unchanged"
    );
}

/// T-A3-65 [U]: a text over 10 MiB shows as binary (S6).
#[test]
fn t65_big_text_is_binary() {
    let root = Root::new("a3-t65big");
    let text = "x\n".repeat(10 * 1024 * 1024 / 2 + 1);
    let f = held(&root, "big.sh", text.as_bytes(), "h");
    assert_eq!(
        view(
            &f,
            &ViewSources {
                pins: &[],
                copy: &|_: &str| None,
                hasher: None
            }
        )
        .binary,
        Some(true)
    );
}

/// T-A3-65 [U]: the cuts: 400 lines or 32 KiB of content; 400 diff entries counting skips; UTF-8 bytes; whole scalar values (S6, Q13).
#[test]
fn t65_cuts() {
    let long: String = (1..=1000).map(|i| format!("l{i}\n")).collect();
    let (kept, cut) = cut_content(&long);
    assert!(cut);
    assert_eq!(kept.lines().count(), VIEW_LINES);
    let exact: String = (1..=400).map(|i| format!("l{i}\n")).collect();
    assert_eq!(
        cut_content(&exact),
        (exact.clone(), false),
        "exactly 400 lines"
    );
    let wide = "w".repeat(40 * 1024);
    let (kept, cut) = cut_content(&wide);
    assert!(cut);
    assert_eq!(kept.len(), VIEW_BYTES);
    let multi = "é".repeat(20 * 1024);
    let (kept, cut) = cut_content(&multi);
    assert!(cut);
    assert!(
        kept.len() <= VIEW_BYTES && kept.len() > VIEW_BYTES - 2,
        "UTF-8 bytes"
    );
    assert!(kept.chars().all(|c| c == 'é'), "whole scalar values");
    let mut entries = Vec::new();
    for i in 0..300 {
        entries.push(DiffEntry::Add {
            text: format!("a{i}"),
        });
        entries.push(DiffEntry::Skip { count: 5 });
    }
    let (kept, cut) = cut_diff(entries);
    assert!(cut);
    assert_eq!(kept.len(), VIEW_LINES, "skip entries count one each");
    let big = vec![
        DiffEntry::Add {
            text: "a".repeat(30 * 1024),
        },
        DiffEntry::Del {
            text: "é".repeat(2 * 1024),
        },
    ];
    let (kept, cut) = cut_diff(big);
    assert!(cut);
    let total: usize = kept
        .iter()
        .map(|e| match e {
            DiffEntry::Add { text } | DiffEntry::Del { text } | DiffEntry::Same { text } => {
                text.len()
            }
            DiffEntry::Skip { .. } => 0,
        })
        .sum();
    assert!(total <= VIEW_BYTES && total > VIEW_BYTES - 2, "{total}");
    let (kept, cut) = cut_diff(vec![DiffEntry::Same { text: "x".into() }]);
    assert!(!cut && kept.len() == 1);
}

/// T-A3-65 [U]: a diff compares lines without endings: a CRLF copy against an LF blob shows only real changes, and one differing only in endings has no add or del (S6, Q11).
#[test]
fn t65_line_endings() {
    let base = "a\nb\nc\nd\ne\nf\ng\nh\n";
    let crlf = "a\r\nb\r\nc\r\nd\r\nE\r\nf\r\ng\r\nh\r\n";
    let d = diff_entries(base, crlf);
    let mut changes: Vec<&DiffEntry> = d
        .iter()
        .filter(|e| matches!(e, DiffEntry::Add { .. } | DiffEntry::Del { .. }))
        .collect();
    changes.sort_by_key(|e| matches!(e, DiffEntry::Add { .. }));
    assert_eq!(
        changes,
        [
            &DiffEntry::Del { text: "e".into() },
            &DiffEntry::Add { text: "E".into() }
        ]
    );
    let only = diff_entries(base, &base.replace('\n', "\r\n"));
    assert!(
        only.iter()
            .all(|e| matches!(e, DiffEntry::Same { .. } | DiffEntry::Skip { .. })),
        "{only:?}"
    );
    let gap = diff_entries(
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n",
        "X\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\nY\n",
    );
    assert!(gap.contains(&DiffEntry::Skip { count: 4 }), "{gap:?}");
}

/// T-A3-64 [U], review 1: a name whose lowercase has another UTF-8 length (`İ` lowers to two scalars) gives the right relative path, and no panic when the cut would land inside a character.
#[test]
fn t64_relative_with_case_changing_length() {
    assert_eq!(relative(r"E:\W\İİ.sh", r"E:\W").as_deref(), Some("İİ.sh"));
    assert_eq!(
        relative(r"E:\Wé\İ\x.sh", r"E:\Wé").as_deref(),
        Some("İ/x.sh")
    );
    assert_eq!(relative(r"E:\Wİ\a.sh", r"E:\wİ").as_deref(), Some("a.sh"));
}
