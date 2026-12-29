//! Storing the files a look read, judged by the commit's blobs and the copy's files: T-CU-73.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use serde_json::json;
use svapna_agent::CancelToken;
use svapna_agent::seams::CatchUpStep;
use svapna_agent::workspace::CatchUpLimits;

use crate::c::*;
use crate::d_changed::no_settings_world;

/// A file of the folder and the bytes git there makes of it.
struct Item {
    path: String,
    disk: Vec<u8>,
    stored: Vec<u8>,
}

fn item(path: impl Into<String>, disk: impl AsRef<[u8]>, stored: impl AsRef<[u8]>) -> Item {
    Item {
        path: path.into(),
        disk: disk.as_ref().to_vec(),
        stored: stored.as_ref().to_vec(),
    }
}

fn as_is(path: &str, bytes: impl AsRef<[u8]>) -> Item {
    item(path, bytes.as_ref(), bytes.as_ref())
}

const SHAPES: [(&str, &[u8]); 5] = [
    ("crlf", b"a\r\nb\r\n"),
    ("lf", b"a\nb\n"),
    ("mixed", b"a\r\nb\n"),
    ("zero", b"a\r\n\0b\r\n"),
    ("lone", b"a\rb\r\nc\r\n"),
];

/// How git's rules treat a file's line endings when it stores it.
#[derive(Clone, Copy, PartialEq)]
enum Ends {
    Kept,
    /// As LF, unless the bytes don't look like a text.
    Guessed,
    Lf,
}

impl Ends {
    fn of(self, bytes: &[u8]) -> Vec<u8> {
        let text = String::from_utf8(bytes.to_vec()).expect("a text");
        let lf = text.replace("\r\n", "\n");
        let odd = lf.contains(['\0', '\r']);
        let kept = self == Self::Kept || self == Self::Guessed && odd;
        if kept { text } else { lf }.into_bytes()
    }
}

/// The names in svapna's temp folder.
pub fn in_tmp(w: &W) -> Vec<String> {
    names(&svapna_store::layout::workspaces_tmp_dir(&w.lab.home))
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Puts the items into the folder and takes them in on `on`; answers the commit.
fn takes(w: &W, on: &str, items: &[Item]) -> String {
    for i in items {
        put(&w.lab.repo, &i.path, &i.disk);
    }
    taken_in(w, on, items)
}

fn taken_in(w: &W, on: &str, items: &[Item]) -> String {
    let had = w.lab.tree(&w.clone, on);
    let paths: BTreeSet<&str> = items.iter().map(|i| i.path.as_str()).collect();
    let (changed, added): (Vec<&str>, Vec<&str>) =
        paths.into_iter().partition(|p| had.contains_key(*p));
    let want = Want {
        added: &added,
        changed: &changed,
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(on), &want);
    assert_eq!(in_tmp(w), [""; 0], "svapna's temp folder");
    base
}

/// The blobs hold what they must, and the copy's files are as git in the folder writes them.
fn right(w: &W, base: &str, items: &[Item]) {
    let tree = w.lab.tree(&w.clone, base);
    let mut ids: BTreeMap<&[u8], String> = BTreeMap::new();
    for i in items {
        let id = ids
            .entry(&i.stored)
            .or_insert_with(|| w.lab.blob_id(&i.stored));
        assert_eq!(&tree[&i.path].1, id, "the blob of {}", i.path);
        let copy = read(&w.clone.join(&i.path));
        assert_eq!(copy, w.form(base, &i.path), "the copy's {}", i.path);
    }
}

/// Bytes that git can't make smaller.
fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.extend_from_slice(&x.to_le_bytes());
    }
    out.truncate(len);
    out
}

/// The odd contents of row a, each named after what it is.
fn odd() -> Vec<(&'static str, Vec<u8>)> {
    let lines = numbered("a line of a long file ", 130_000).into_bytes();
    assert!(lines.len() > 3_000_000);
    vec![
        ("empty", Vec::new()),
        ("line-end", b"\n".to_vec()),
        ("zeros", b"\0one\0\n\0".to_vec()),
        ("blob", b"blob\nmark :1\ndata 5\nhello\n".to_vec()),
        ("blob-open", b"blob\nmark :1\ndata 5".to_vec()),
        ("done", b"done\n".to_vec()),
        ("done-open", b"done".to_vec()),
        ("data", b"data 5\n".to_vec()),
        ("here", b"data <<EOF\nx\nEOF\n\ndone\n".to_vec()),
        ("lines", lines),
        ("noise", noise(3_000_000, 7)),
        ("twin-1", b"the same\n".to_vec()),
        ("twin-2", b"the same\n".to_vec()),
    ]
}

/// T-CU-73 a: any content arrives byte for byte, in a new file and in a changed one.
#[test]
fn t73_a_any_content() {
    let w = world_with("cu73a", |lab| {
        for (name, _) in odd() {
            lab.put(&format!("old/{name}"), "before\n");
        }
    });
    let tip = first_task(&w);
    let items: Vec<Item> = odd()
        .into_iter()
        .flat_map(|(name, bytes)| ["new", "old"].map(|dir| as_is(&format!("{dir}/{name}"), &bytes)))
        .collect();
    let base = takes(&w, &tip, &items);
    right(&w, &base, &items);
    for i in &items {
        assert!(read(&w.clone.join(&i.path)) == i.disk, "{}", i.path);
    }
    w.lab.hg(&w.clone, &["fsck", "--no-dangling"]);
}

/// T-CU-73 b: more files than git keeps as loose objects, then fewer.
#[test]
fn t73_b_many_and_few() {
    let (w, mut on) = done1("cu73b");
    for (round, count) in [("many", 140), ("few", 60)] {
        let items: Vec<Item> = (0..count)
            .map(|n| {
                let bytes = format!("{round} {}\n", n.max(1));
                as_is(&format!("{round}/{n}.txt"), bytes)
            })
            .collect();
        on = takes(&w, &on, &items);
        for i in &items {
            assert_eq!(read(&w.clone.join(&i.path)), i.disk, "{}", i.path);
        }
        w.lab.hg(&w.clone, &["fsck", "--no-dangling"]);
    }
}

fn shapes(dir: &str, ext: &str, ends: Ends) -> Vec<Item> {
    SHAPES
        .iter()
        .map(|(name, bytes)| item(format!("{dir}/{name}.{ext}"), bytes, ends.of(bytes)))
        .collect()
}

fn old_shapes(lab: &Lab, exts: &[&str]) {
    for (name, _) in SHAPES {
        for ext in exts {
            lab.put(&format!("old/{name}.{ext}"), "before\n");
        }
    }
}

/// T-CU-73 c: every kind of line ending under each `autocrlf`.
fn t73_c_row(row: &str, autocrlf: Option<&str>, ends: Ends) {
    let label = format!("cu73c{row}");
    let w = match autocrlf {
        Some(value) => world_with(&label, |lab| {
            lab.hg(&lab.repo, &["config", "core.autocrlf", value]);
            old_shapes(lab, &["txt"]);
        }),
        None => no_settings_world(&label, |lab| old_shapes(lab, &["txt"])),
    };
    let on = w.next_start().expect("a start");
    let mut items = shapes("new", "txt", ends);
    items.extend(shapes("old", "txt", ends));
    let base = takes(&w, &on, &items);
    right(&w, &base, &items);
    let bytes = read(&w.clone.join("new/lf.txt"));
    let crlf = autocrlf == Some("true");
    assert_eq!(
        bytes,
        if crlf {
            b"a\r\nb\r\n".as_slice()
        } else {
            b"a\nb\n"
        }
    );
    w.catches_nothing("the endings alone are no change");
}

rows! { t73_c_row:
    t73_c_autocrlf_true("true", Some("true"), Ends::Guessed);
    t73_c_autocrlf_input("input", Some("input"), Ends::Guessed);
    t73_c_no_setting("unset", None, Ends::Kept);
}

const RULES: &str = "\
*.text text
*.tcrlf text eol=crlf
*.tlf text eol=lf
*.auto text=auto
*.raw -text
*.id ident
*.u16 text working-tree-encoding=UTF-16LE
";

const BY_RULE: [(&str, Ends); 5] = [
    ("text", Ends::Lf),
    ("tcrlf", Ends::Lf),
    ("tlf", Ends::Lf),
    ("auto", Ends::Guessed),
    ("raw", Ends::Kept),
];

fn by_rule() -> Vec<Item> {
    BY_RULE
        .iter()
        .flat_map(|(ext, ends)| {
            let mut all = shapes("new", ext, *ends);
            all.extend(shapes("old", ext, *ends).into_iter().step_by(2));
            all
        })
        .collect()
}

/// T-CU-73 d: the same under each attribute, which the folder has already or which come in with the files.
fn t73_d_row(row: &str, autocrlf: &'static str, known: bool) {
    let w = world_with(&format!("cu73d{row}"), |lab| {
        lab.hg(&lab.repo, &["config", "core.autocrlf", autocrlf]);
        old_shapes(lab, &BY_RULE.map(|(ext, _)| ext));
        if known {
            lab.put(".gitattributes", RULES);
        }
    });
    let on = w.next_start().expect("a start");
    let mut items = by_rule();
    if !known {
        items.push(as_is(".gitattributes", RULES));
    }
    let base = takes(&w, &on, &items);
    right(&w, &base, &items);
}

rows! { t73_d_row:
    t73_d_known("known", "false", true);
    t73_d_known_and_autocrlf("both", "true", true);
    t73_d_new_attributes("new", "false", false);
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// Files whose blob is neither their bytes nor those with LF endings, and two plain ones, in `dir`.
fn converted(dir: &str) -> Vec<Item> {
    let id = "$Id: of another time $";
    let name = |n: &str| format!("{dir}/{n}");
    vec![
        item(
            name("a.id"),
            format!("{dir}\n{id}\n"),
            format!("{dir}\n$Id$\n"),
        ),
        item(
            name("b.u16"),
            utf16(&format!("{dir}\r\nü\r\n")),
            format!("{dir}\nü\n"),
        ),
        as_is(&name("c.raw"), format!("{dir}\r\n")),
        as_is(&name("d.txt"), format!("{dir}\n")),
        as_is(&name("e.txt"), ""),
    ]
}

/// T-CU-73 e: what git stores after a rule svapna can't follow itself.
fn t73_e_row(row: &str, autocrlf: &'static str) {
    let w = world_with(&format!("cu73e{row}"), |lab| {
        lab.hg(&lab.repo, &["config", "core.autocrlf", autocrlf]);
        lab.put(".gitattributes", RULES);
        lab.put("old/a.id", "before\n");
        lab.put("old/b.u16", utf16("before\r\n"));
    });
    let on = w.next_start().expect("a start");
    let mut items = converted("new");
    items.extend(converted("old"));
    let base = takes(&w, &on, &items);
    right(&w, &base, &items);
    w.catches_nothing("the same files");
}

rows! { t73_e_row:
    t73_e_ident_and_encoding("off", "false");
    t73_e_with_autocrlf("on", "true");
}

/// T-CU-73 f: blobs the folder's own git has already, packed, loose and only staged.
#[test]
fn t73_f_the_folder_has_the_blobs() {
    let w = world_with("cu73f", |lab| {
        lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
        lab.put(".gitattributes", RULES);
    });
    let on = w.next_start().expect("a start");
    let mut items = Vec::new();
    for dir in ["packed", "loose", "staged"] {
        let mut some = converted(dir);
        some.push(item(
            format!("{dir}/f.txt"),
            format!("{dir}\r\nx\r\n"),
            format!("{dir}\nx\n"),
        ));
        for i in &some {
            put(&w.lab.repo, &i.path, &i.disk);
        }
        w.user(&["add", "-A"]);
        if dir != "staged" {
            w.user(&["commit", "-q", "-m", dir]);
        }
        if dir == "packed" {
            w.user(&["repack", "-a", "-d", "-q"]);
        }
        items.extend(some);
    }
    let base = taken_in(&w, &on, &items);
    right(&w, &base, &items);
    w.lab.hg(&w.clone, &["fsck", "--no-dangling"]);
}

/// The names git leaves things behind under, in the copy's `.git`.
fn git_names(w: &W) -> (Vec<String>, Vec<String>) {
    let git = w.clone.join(".git");
    let mut half = names(&git.join("objects/pack"));
    half.retain(|n| n.starts_with("tmp_"));
    (names(&git), half)
}

/// T-CU-73 g: git's own error while it stores the files leaves nothing behind.
#[test]
fn t73_g_an_error_of_gits() {
    let (w, tip) = done1("cu73g1");
    w.user_edits();
    let (before, left) = (w.copy(), git_names(&w));
    let (up, spy) = w.catch_spied(&json!({ "replace": ["--done", "--depth=99999"] }));
    assert!(
        spy.calls().iter().any(|c| c["sub"] == "fast-import"),
        "the control"
    );
    w.is_skip(&up, "failed", None, &[]);
    assert_eq!(w.copy(), before);
    assert_eq!(in_tmp(&w), [""; 0], "svapna's temp folder");
    let after = git_names(&w);
    w.taken(&w.catch(), Some(&tip), &user_want());
    assert_eq!(after, left, "the copy's .git");
}

/// Stops a catch-up by `press`, which must leave the copy and svapna's temp folder as they were; the next one takes all in.
fn stopped(w: &W, tip: &str, cancel: &CancelToken, want: &Want<'_>, what: &str) {
    let (before, left) = (w.state(), git_names(w));
    let up = w
        .catch_raw(&w.lab.env, CatchUpLimits::default(), Some(cancel))
        .expect("a stopped catch-up");
    assert!(cancel.is_cancelled(), "{what}: the control");
    assert!(up.stopped && up.events.is_empty(), "{what}: {up:?}");
    assert_eq!(w.state(), before, "{what}: NOTHING");
    assert_eq!(in_tmp(w), [""; 0], "{what}: svapna's temp folder");
    let after = git_names(w);
    w.taken(&w.catch(), Some(tip), want);
    assert_eq!(after, left, "{what}: the copy's .git");
}

/// T-CU-73 g: a Stop before, between and after the reads.
fn t73_g_row(row: &str, stop: impl Fn(&CatchUpStep) -> bool + 'static) {
    let (w, tip) = done1(&format!("cu73g{row}"));
    w.user_edits();
    let cancel = std::sync::Arc::new(CancelToken::new());
    let press = cancel.clone();
    let hook = on_step(move |step| {
        if stop(step) {
            press.cancel();
        }
    });
    stopped(&w, &tip, &cancel, &user_want(), row);
    drop(hook);
}

rows! { t73_g_row:
    t73_g_stopped_at_the_first("first", |s| *s == CatchUpStep::Reading("img/logo.png".to_owned()));
    t73_g_stopped_at_the_last("last", |s| *s == CatchUpStep::Reading("src/new.txt".to_owned()));
    t73_g_stopped_after_the_reads("read", |s| *s == CatchUpStep::Looked);
}

/// T-CU-73 g: a Stop while git writes the files leaves no half-written pack.
#[test]
fn t73_g_stopped_while_git_writes() {
    let (w, tip) = done1("cu73gw");
    let added: Vec<String> = (0..4).map(|n| format!("big/{n}.bin")).collect();
    for (n, path) in (1u64..).zip(&added) {
        put(&w.lab.repo, path, noise(12 << 20, n * 0x9e37_79b9));
    }
    let added: Vec<&str> = added.iter().map(String::as_str).collect();
    let want = Want {
        added: &added,
        ..Want::default()
    };
    let cancel = std::sync::Arc::new(CancelToken::new());
    let (press, packs) = (cancel.clone(), w.clone.join(".git/objects/pack"));
    let watch = std::thread::spawn(move || {
        for _ in 0..24_000 {
            if names(&packs).iter().any(|n| n.starts_with("tmp_pack")) {
                press.cancel();
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    stopped(&w, &tip, &cancel, &want, "while git writes");
    watch.join().expect("the watcher");
}

/// T-CU-73 h: files git stores with other line endings need no call of their own.
#[test]
fn t73_h_no_call_for_each_file() {
    let count = |label: &str, files: usize| {
        let w = crlf_world(label);
        for n in 0..files {
            put(
                &w.lab.repo,
                &format!("new/{n}.txt"),
                format!("{n}\r\nx\r\n"),
            );
        }
        let (up, spy) = w.catch_spied(&json!({}));
        assert_eq!(json!(up.events[0])["totals"]["added"], json!(files));
        spy.calls().len()
    };
    assert_eq!(count("cu73h1", 2), count("cu73h2", 30));
}
