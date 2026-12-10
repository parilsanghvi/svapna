//! Perf PR 2C Z6.4 (T-PERF-80 to 88): the clone walk lists a folder first, probes `.gitignore` only for a listed name that may open as one, pushes the matcher before any sibling or subfolder, and drops each listing before it recurses. The walk runs inside `commit_task`; WALK is its result and the task commit's tree.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

use serde_json::json;

use crate::gold;
use crate::h::*;
use crate::z6::*;

const README: (&str, &[u8]) = ("README.md", b"readme\n");

/// One row of T-PERF-80: files put into the clone, the walk's digest equals main's.
fn spelling_row(name: &str, files: &[(&str, &[u8])]) {
    let (_, digest) = walk_row(&format!("w80-{name}"), &[README], &|_, clone| {
        for (rel, bytes) in files {
            put(clone, rel, bytes);
        }
    });
    gold::same(&format!("80-{name}"), &digest);
}

rows! {
    spelling_row_args:
    perf80_lower("lower", ".gitignore");
    perf80_upper("upper", ".GITIGNORE");
    perf80_mixed("mixed", ".GitIgnore");
}

fn spelling_row_args(tag: &str, spelling: &str) {
    spelling_row(
        &format!("spelling-{tag}"),
        &[
            (spelling, b"*.log\nbuild/\n"),
            ("a.log", b"x"),
            ("b.txt", b"y"),
            ("build/o.txt", b"o"),
            ("sub/c.txt", b"c"),
        ],
    );
}

/// T-PERF-80 d to l: `.gitignore` placed in the root, nested, alone, empty, with CRLF and a BOM, self-ignoring, near-misses and a long path.
#[test]
fn perf80_shapes() {
    spelling_row(
        "root-and-nested",
        &[
            (".gitignore", b"*.log\n"),
            ("d1/.gitignore", b"!keep.log\n*.tmp\n"),
            ("d1/keep.log", b"k"),
            ("d1/x.log", b"x"),
            ("d1/x.tmp", b"t"),
            ("d1/d2/.GitIgnore", b"d3/\n"),
            ("d1/d2/d3/inner.txt", b"i"),
            ("d1/d2/other.txt", b"o"),
            ("d1/d2/y.log", b"y"),
        ],
    );
    spelling_row("none", &[("a/b.txt", b"b"), ("c.log", b"c")]);
    spelling_row("alone", &[("only/.gitignore", b"*\n")]);
    spelling_row("empty", &[(".gitignore", b""), ("a.log", b"a")]);
    spelling_row(
        "crlf-bom-negation",
        &[
            (".gitignore", b"\xEF\xBB\xBF*.log\r\n!keep.log\r\nsub/\r\n"),
            ("keep.log", b"k"),
            ("other.log", b"o"),
            ("sub/.gitignore", b"!x.txt\n"),
            ("sub/x.txt", b"x"),
            ("sub/y.txt", b"y"),
        ],
    );
    spelling_row(
        "self-ignoring",
        &[
            (".gitignore", b".gitignore\n*.log\n"),
            ("a.log", b"a"),
            ("b.txt", b"b"),
        ],
    );
    spelling_row(
        "near-misses",
        &[
            (".gitignore.bak", b"*.txt\n"),
            ("gitignore", b"*.txt\n"),
            ("a.txt", b"a"),
        ],
    );
    let long = "long-folder-name-of-forty-characters-".to_owned();
    let deep = format!("{long}1/{long}2/{long}3/{long}4/{long}5");
    let gi = format!("{deep}/.gitignore");
    let log = format!("{deep}/a.log");
    let txt = format!("{deep}/a.txt");
    spelling_row(
        "long-path",
        &[(&gi, b"*.log\n"), (&log, b"l"), (&txt, b"t")],
    );
}

/// The names of `T-PERF-81`: a dotless-i look-alike of `.gitignore` (10 characters, starts with `.`), and others that must not count.
const LOOKALIKES: [&str; 3] = [".git\u{131}gnore", ".g\u{131}tignore", ".gitignor\u{e9}"];

/// T-PERF-81: a look-alike the volume folds onto `.gitignore` is read and applied, one it doesn't is not; the walk equals main's either way.
#[test]
fn perf81_lookalike_names() {
    for (i, name) in LOOKALIKES.iter().enumerate() {
        let (_, digest) = walk_row(&format!("w81-{i}"), &[README], &|_, clone| {
            put(clone, &format!("d/{name}"), b"*.log\n");
            put(clone, "d/x.log", b"x");
            put(clone, "d/y.txt", b"y");
        });
        gold::same(&format!("81-lookalike-{i}"), &digest);
    }
}

/// T-PERF-81 (ORACLE): where the volume resolves `.gitignore` to the look-alike, its rules apply in the commit.
#[test]
fn perf81_lookalike_applied_where_folded() {
    let lab = Lab::new("w81o");
    base_repo(&lab, &[README]);
    let (chat, rec, clone) = lab.ready();
    let name = LOOKALIKES[0];
    put(&clone, &format!("d/{name}"), b"*.log\n");
    put(&clone, "d/x.log", b"x");
    put(&clone, "d/y.txt", b"y");
    let folded = clone.join("d").join(".gitignore").exists();
    let result = lab
        .commit(&chat, rec.baseline_commit.as_deref(), "m")
        .expect("commit");
    let paths: Vec<&str> = result.changed.iter().map(|c| c.path.as_str()).collect();
    eprintln!("look-alike folded on this volume: {folded}; changed: {paths:?}");
    assert!(paths.contains(&"d/y.txt"), "{paths:?}");
    assert_eq!(
        paths.contains(&"d/x.log"),
        !folded,
        "folded {folded}: {paths:?}"
    );
}

/// The tree of T-PERF-84: matchers at three depths, one re-including what the parent ignored.
fn order_tree(clone: &Path) {
    put(
        clone,
        ".gitignore",
        b"a.log
b/
z.txt
",
    );
    for f in [
        "a.log",
        "z.txt",
        "m.txt",
        "b/in.txt",
        "n/.gitignore",
        "n/ok.txt",
        "n/p.log",
        "n/q/.gitignore",
        "n/q/r.txt",
    ] {
        let body: &[u8] = if f.ends_with(".gitignore") {
            b"!p.log
*.txt
"
        } else {
            b"x"
        };
        put(clone, f, body);
    }
}

/// T-PERF-84: matchers at three depths and a re-include give main's result.
#[test]
fn perf84_order_equals_main() {
    let (_, digest) = walk_row("w84g", &[README], &|_, clone| order_tree(clone));
    gold::same("84-order", &digest);
}

/// T-PERF-82: `.gitignore` as a folder, a link, a hard link, a placeholder, a locked file and a large file.
#[test]
fn perf82_gitignore_that_is_not_a_plain_file() {
    type Put = Box<dyn Fn(&Lab, &Path)>;
    let rows: Vec<(&str, Put)> = vec![
        (
            "folder",
            Box::new(|_, c| {
                put(c, "d/.gitignore/inside.txt", b"*.log\n");
                put(c, "d/x.log", b"x");
            }),
        ),
        (
            "junction",
            Box::new(|lab, c| {
                put(&lab.base().join("elsewhere"), ".gitignore", b"*.log\n");
                put(c, "d/x.log", b"x");
                junction(
                    &c.join("d").join(".gitignore"),
                    &lab.base().join("elsewhere"),
                );
            }),
        ),
        (
            "hard-link",
            Box::new(|_, c| {
                put(c, "src/.gitignore", b"*.log\n");
                put(c, "d/x.log", b"x");
                std::fs::hard_link(c.join("src/.gitignore"), c.join("d/.gitignore")).expect("link");
            }),
        ),
        (
            "hard-link-outside",
            Box::new(|lab, c| {
                put(&lab.base().join("elsewhere"), "gi", b"*.log\n");
                put(c, "d/x.log", b"x");
                std::fs::hard_link(lab.base().join("elsewhere/gi"), c.join("d/.gitignore"))
                    .expect("link");
            }),
        ),
        (
            "large",
            Box::new(|_, c| {
                let text = (0..500_000).fold(String::new(), |mut acc, i| {
                    acc.push_str(&format!("n{i}.dat\n"));
                    acc
                });
                put(c, "d/.gitignore", text.as_bytes());
                put(c, "d/n5.dat", b"x");
                put(c, "d/keep.txt", b"k");
            }),
        ),
    ];
    for (name, put_row) in rows {
        let (_, digest) = walk_row(&format!("w82-{name}"), &[README], &*put_row);
        gold::same(&format!("82-{name}"), &digest);
    }
}

/// T-PERF-82 (locked): a `.gitignore` another process holds open is not read, as on main.
#[test]
fn perf82_locked_gitignore() {
    let lab = Lab::new("w82l");
    base_repo(&lab, &[README]);
    let (chat, rec, clone) = lab.ready();
    put(
        &clone,
        "d/.gitignore",
        b"*.log
",
    );
    put(&clone, "d/x.log", b"x");
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(clone.join("d/.gitignore"))
        .expect("lock");
    let result = lab.commit(&chat, rec.baseline_commit.as_deref(), "m");
    drop(held);
    let shape = match &result {
        Ok(r) => json!({ "ok": walkout(&lab, &clone, r) }),
        Err(e) => json!({ "err": norm(&lab, &format!("{e:?}")) }),
    };
    gold::same("82-locked", &shape);
}

/// T-PERF-82 (symlink): a symbolic link named `.gitignore` is not read.
#[test]
fn perf82_symlink_gitignore() {
    let lab = Lab::new("w82s");
    base_repo(&lab, &[README]);
    put(&lab.base().join("elsewhere"), "gi", b"*.log\n");
    let (chat, rec, clone) = lab.ready();
    put(&clone, "d/x.log", b"x");
    if !symlink_file(
        &clone.join("d/.gitignore"),
        &lab.base().join("elsewhere/gi"),
    ) {
        skip("perf82_symlink_gitignore", "no symlink privilege");
        return;
    }
    let result = lab
        .commit(&chat, rec.baseline_commit.as_deref(), "m")
        .expect("commit");
    gold::same("82-symlink", &walkout(&lab, &clone, &result));
}

/// T-PERF-83: a case-sensitive folder (needs the WSL feature for `fsutil`; skipped where it can't be set).
#[test]
fn perf83_case_sensitive_folder() {
    let lab = Lab::new("w83");
    base_repo(&lab, &[README]);
    let (chat, rec, clone) = lab.ready();
    let dir = clone.join("cs");
    std::fs::create_dir_all(&dir).expect("dir");
    if !case_sensitive(&dir) {
        skip(
            "perf83_case_sensitive_folder",
            "case-sensitive folders can't be enabled here",
        );
        return;
    }
    put(&dir, ".GitIgnore", b"*.log\n");
    put(&dir, "a.log", b"a");
    put(&dir, "b.txt", b"b");
    put(&dir, "sub/.gitignore", b"*.txt\n");
    put(&dir, "sub/c.txt", b"c");
    put(&dir, "sub/d.log", b"d");
    let result = lab
        .commit(&chat, rec.baseline_commit.as_deref(), "m")
        .expect("commit");
    let digest = walkout(&lab, &clone, &result);
    let files: Vec<&str> = digest["files"]
        .as_str()
        .unwrap_or_default()
        .lines()
        .collect();
    for kept in [
        "cs/.GitIgnore",
        "cs/a.log",
        "cs/b.txt",
        "cs/sub/.gitignore",
        "cs/sub/d.log",
    ] {
        assert!(files.contains(&kept), "{kept} missing: {files:?}");
    }
    assert!(
        !files.contains(&"cs/sub/c.txt"),
        "cs/sub/c.txt not ignored: {files:?}"
    );
}

#[cfg(feature = "test-support")]
mod seams {
    use std::path::{Path, PathBuf};

    use svapna_agent::seams::{self, WalkEvent};

    use super::*;

    fn list_dirs(dir: &Path, root: bool, out: &mut Vec<PathBuf>) {
        out.push(dir.to_path_buf());
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let is_git_root = root && e.file_name().eq_ignore_ascii_case(".git");
            if e.file_type().is_ok_and(|t| t.is_dir()) && !is_git_root {
                list_dirs(&e.path(), false, out);
            }
        }
    }

    /// The rule `.gitignore` lookups follow (Z6.4).
    fn may_be_gitignore(name: &str) -> bool {
        name.eq_ignore_ascii_case(".gitignore")
            || (!name.is_ascii() && name.starts_with('.') && name.chars().count() == 10)
    }

    /// A clone with `dirs` folders; the ones named in `with` hold a file called as given.
    fn tree_with(lab: &Lab, clone: &Path, dirs: usize, with: &[(usize, &str)]) {
        for i in 0..dirs {
            put(clone, &format!("t/d{i:03}/f.txt"), b"f");
        }
        for (i, name) in with {
            put(clone, &format!("t/d{i:03}/{name}"), b"*.log\n");
        }
        let _ = lab;
    }

    /// T-PERF-84: in each folder the matcher is pushed before any entry is evaluated and before any subfolder is entered; the listing is dropped before the walk recurses (T-PERF-86 a).
    #[test]
    fn perf84_matcher_before_entries_and_subfolders() {
        let lab = Lab::new("w84");
        base_repo(&lab, &[README]);
        let (chat, rec, clone) = lab.ready();
        put(&clone, ".gitignore", b"a.log\nb/\nz.txt\n");
        for f in [
            "a.log",
            "z.txt",
            "m.txt",
            "b/in.txt",
            "n/.gitignore",
            "n/ok.txt",
            "n/p.log",
            "n/q/.gitignore",
            "n/q/r.txt",
        ] {
            let body: &[u8] = if f.ends_with(".gitignore") {
                b"!p.log\n*.txt\n"
            } else {
                b"x"
            };
            put(&clone, f, body);
        }
        seams::record_walk_events(true);
        let _ = seams::take_walk_counts();
        let result = lab
            .commit(&chat, rec.baseline_commit.as_deref(), "m")
            .expect("commit");
        let events = seams::take_walk_events();
        seams::record_walk_events(false);
        assert_ne!(events.len(), 0, "the walk recorded events");
        let mut pushed = 0;
        for (i, ev) in events.iter().enumerate() {
            match ev {
                WalkEvent::MatcherPushed(dir) => {
                    pushed += 1;
                    for (j, other) in events.iter().enumerate().take(i) {
                        match other {
                            WalkEvent::Evaluated(p) | WalkEvent::Entered(p) => assert_ne!(
                                p.parent(),
                                Some(dir.as_path()),
                                "{p:?} (event {j}) came before the matcher of {dir:?} (event {i})"
                            ),
                            _ => {}
                        }
                    }
                }
                WalkEvent::Entered(dir) => {
                    let drop_at = events[..i].iter().rposition(|e| matches!(e, WalkEvent::ListingDropped(p) if Some(p.as_path()) == dir.parent()));
                    if dir.parent().is_some_and(|p| {
                        events[..i]
                            .iter()
                            .any(|e| matches!(e, WalkEvent::Listed(l, _) if l == p))
                    }) {
                        assert!(
                            drop_at.is_some(),
                            "{dir:?} entered before its parent's listing was dropped"
                        );
                    }
                }
                _ => {}
            }
        }
        assert!(
            pushed >= 3,
            "the matchers of the root, n and n/q: {events:?}"
        );
        let _ = result;
    }

    /// T-PERF-85: `.gitignore` is probed only in folders that list a name that may open as one; `.git` probes are one per subfolder.
    #[test]
    fn perf85_probes_only_where_listed() {
        let lab = Lab::new("w85");
        base_repo(&lab, &[README]);
        let (chat, rec, clone) = lab.ready();
        tree_with(
            &lab,
            &clone,
            30,
            &[
                (0, ".gitignore"),
                (10, ".GITIGNORE"),
                (20, ".GitIgnore"),
                (1, ".git\u{131}gnore"),
                (2, ".g\u{131}tignore"),
                (3, ".gitignor"),
                (4, ".gitignores"),
                (5, "gitignore"),
                (6, ".gitign\u{f6}re!"),
            ],
        );
        let mut dirs = Vec::new();
        list_dirs(&clone, true, &mut dirs);
        let want_probes = dirs
            .iter()
            .filter(|d| {
                std::fs::read_dir(d)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|e| may_be_gitignore(&e.file_name().to_string_lossy()))
            })
            .count() as u64;
        let want_listings = dirs.len() as u64;
        let _ = seams::take_walk_counts();
        let _ = lab
            .commit(&chat, rec.baseline_commit.as_deref(), "m")
            .expect("commit");
        let counts = seams::take_walk_counts();
        assert!(
            counts.listings >= want_listings,
            "{counts:?} vs {want_listings} folders"
        );
        let walks = counts.listings / want_listings;
        assert_eq!(counts.listings, want_listings * walks, "{counts:?}");
        assert_eq!(counts.ignore_probes, want_probes * walks, "{counts:?}");
        assert_eq!(counts.git_probes, (want_listings - 1) * walks, "{counts:?}");
        assert_eq!(counts.max_live_listings, 1, "{counts:?}");
        assert!(
            want_probes < want_listings / 2,
            "the tree has few probes: {want_probes} of {want_listings}"
        );
    }

    /// T-PERF-85 (none): a tree with no `.gitignore` anywhere probes none.
    #[test]
    fn perf85_no_gitignore_no_probe() {
        let lab = Lab::new("w85n");
        base_repo(&lab, &[README]);
        let (chat, rec, clone) = lab.ready();
        tree_with(&lab, &clone, 20, &[]);
        let _ = seams::take_walk_counts();
        let _ = lab
            .commit(&chat, rec.baseline_commit.as_deref(), "m")
            .expect("commit");
        let counts = seams::take_walk_counts();
        assert_eq!(
            (counts.ignore_probes, counts.matchers_pushed),
            (0, 0),
            "{counts:?}"
        );
    }

    /// T-PERF-86 (a): a tree 30 deep holds one listing at a time and drops each before it goes down.
    #[test]
    fn perf86_one_listing_alive_in_a_deep_tree() {
        let lab = Lab::new("w86");
        base_repo(&lab, &[README]);
        let (chat, rec, clone) = lab.ready();
        let mut rel = String::from("deep");
        for level in 0..30 {
            for f in 0..120 {
                put(&clone, &format!("{rel}/f{level:02}-{f:03}.txt"), b"x");
            }
            rel.push_str(&format!("/l{level:02}"));
        }
        seams::record_walk_events(true);
        let _ = seams::take_walk_counts();
        let result = lab
            .commit(&chat, rec.baseline_commit.as_deref(), "m")
            .expect("commit");
        let counts = seams::take_walk_counts();
        let events = seams::take_walk_events();
        seams::record_walk_events(false);
        assert_eq!(counts.max_live_listings, 1, "{counts:?}");
        assert_eq!(result.changed.len(), 30 * 120);
        let live = events.iter().fold((0i64, 0i64), |(now, max), e| match e {
            WalkEvent::Listed(..) => (now + 1, max.max(now + 1)),
            WalkEvent::ListingDropped(_) => (now - 1, max),
            _ => (now, max),
        });
        assert_eq!(live, (0, 1), "listings alive at the end and at most");
    }
}

/// T-PERF-87 (f): a subfolder holding a `.git` file or an empty `.git` folder.
#[test]
fn perf87_odd_git_entries() {
    let (_, digest) = walk_row("w87f", &[README], &|_, c| {
        put(c, "file-git/.git", b"gitdir: ../nowhere\n");
        put(c, "file-git/a.txt", b"a");
        std::fs::create_dir_all(c.join("empty-git/.git")).expect("empty .git");
        put(c, "empty-git/b.txt", b"b");
        put(c, "plain/c.txt", b"c");
    });
    gold::same("87-odd-git", &digest);
}

/// T-PERF-87 (a): a folder that can't be listed (list access denied), where the ACL can be set.
#[test]
fn perf87_unlistable_folder() {
    let lab = Lab::new("w87a");
    base_repo(&lab, &[README]);
    let (chat, rec, clone) = lab.ready();
    put(&clone, "locked/a.txt", b"a");
    put(&clone, "open/b.txt", b"b");
    let deny = |on: bool| {
        let dir = clone.join("locked");
        let args: Vec<String> = if on {
            vec![
                dir.display().to_string(),
                "/deny".into(),
                "*S-1-1-0:(RD)".into(),
            ]
        } else {
            vec![
                dir.display().to_string(),
                "/remove:d".into(),
                "*S-1-1-0".into(),
            ]
        };
        std::process::Command::new(r"C:\Windows\System32\icacls.exe")
            .args(&args)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if !deny(true) {
        skip("perf87_unlistable_folder", "the ACL can't be set here");
        return;
    }
    let result = lab.commit(&chat, rec.baseline_commit.as_deref(), "m");
    deny(false);
    let shape = match &result {
        Ok(r) => json!({ "ok": walkout(&lab, &clone, r) }),
        Err(e) => json!({ "err": norm(&lab, &format!("{e:?}")) }),
    };
    gold::same("87-unlistable", &shape);
}

/// T-PERF-88: `prepare`'s copy-in on the standard rows (R1 and U, plus links, a hard link, a nested repo, a secret name and `.gitignore` in other cases) equals main's.
#[test]
fn perf88_prepare_copy_in_equals_main() {
    let lab = Lab::new("w88");
    let _ = lab.r1();
    let _ = lab.u();
    put(&lab.repo, "d1/.GITIGNORE", b"*.dat\n");
    put(&lab.repo, "d1/a.dat", b"a");
    put(&lab.repo, "d1/b.txt", b"b");
    put(&lab.repo, "d2/.gitignore", b"*.tmp\n");
    put(&lab.repo, "d2/c.tmp", b"c");
    put(&lab.repo, "d2/d.txt", b"d");
    put(&lab.repo, "keys.pem", b"secret\n");
    std::fs::create_dir_all(lab.repo.join("nested")).expect("nested");
    lab.hg(&lab.repo.join("nested"), &["init", "-q"]);
    put(&lab.repo, "nested/n.txt", b"n");
    junction(&lab.repo.join("jlink"), &lab.victim);
    std::fs::hard_link(lab.repo.join("d1/b.txt"), lab.repo.join("d2/hard.txt")).expect("hard link");
    let rec = prepare_done(&lab, &lab.chat());
    ready_clone(&rec);
    gold::same("88-prepare-copy-in", &copyout(&lab, &rec));
}
