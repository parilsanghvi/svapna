//! Checks before writing: T-P2.8-11 to 23.

use std::path::{Path, PathBuf};

use serde_json::json;
use svapna_agent::workspace::{BringOutcome, BringTrigger};
use svapna_protocol::{BringBackClash, BringBackClashKind as K, BringBackHeldReason as R};

use crate::w::*;

fn edit_a3(clone: &Path) {
    put(
        clone,
        "src/a.txt",
        numbered("a", 10).replace("a3\n", "A3\n"),
    );
}

fn no_backups(w: &W) {
    let left = files_but_git(&svapna_store::layout::backups_dir(&w.lab.home));
    assert!(left.is_empty(), "backups left: {:?}", left.keys());
}

fn id(n: usize) -> String {
    format!("0193a1b2-0000-7000-8000-00000000{n:04}")
}

/// T-P2.8-11: a checkout that is no longer ready holds the task with `checkoutNotReady` and nothing is written (G1, H1, H3); one row.
fn t11_row(name: &str, spoil: impl FnOnce(&W)) {
    let w = world(&format!("t11{}", &name[..1]));
    w.task(T1, "done", edit_a3);
    spoil(&w);
    let before = w.work_snap();
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::CheckoutNotReady, "{name}");
    assert!(h.paths.is_empty() && h.detail.is_some(), "{name}: {h:?}");
    assert_eq!(w.work_snap(), before, "{name}: NOWRITE");
    no_backups(&w);
    if name == "b-gone" {
        assert!(!w.lab.repo.exists(), "nothing made at the old path");
    }
    if name == "c-merge" {
        std::fs::remove_file(w.co(".git/MERGE_HEAD")).expect("unmerge");
        let tip = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
        let o = w.bring(BringTrigger::Click);
        brought(&w, &o, &[T1], &["src/a.txt"], Some("main"), &tip);
    }
}

rows! { t11_row:
    t11_a_no_git("a-no-git", |w| {
        std::fs::rename(w.co(".git"), w.lab.base().join("git-away")).expect("move");
    });
    t11_b_gone("b-gone", |w| {
        std::fs::rename(&w.lab.repo, w.lab.base().join("repo-away")).expect("move");
    });
    t11_c_merge("c-merge", |w| mid(w, "MERGE_HEAD"));
    t11_c_cherry("c-cherry", |w| mid(w, "CHERRY_PICK_HEAD"));
    t11_c_revert("c-revert", |w| mid(w, "REVERT_HEAD"));
    t11_c_rebase("c-rebase", |w| {
        std::fs::create_dir_all(w.co(".git/rebase-merge")).expect("rebase");
    });
    t11_c_bisect("c-bisect", |w| mid(w, "BISECT_LOG"));
    t11_d_gitfile("d-gitfile", |w| {
        let away = w.lab.base().join("git-away");
        std::fs::rename(w.co(".git"), &away).expect("move");
        std::fs::write(w.co(".git"), format!("gitdir: {}\n", away.display())).expect("gitfile");
    });
    t11_e_junction("e-junction", |w| {
        let away = w.lab.base().join("git-away");
        std::fs::rename(w.co(".git"), &away).expect("move");
        junction(&w.co(".git"), &away);
    });
    t11_f_lfs("f-lfs", |w| {
        put(&w.lab.repo, ".gitattributes", "*.bin filter=lfs\n");
    });
    t11_g_shallow("g-shallow", |w| {
        let head = w.lab.hg(&w.lab.repo, &["rev-parse", "HEAD"]);
        put(&w.lab.repo, ".git/shallow", format!("{head}\n"));
    });
}

fn mid(w: &W, file: &str) {
    let head = w.lab.hg(&w.lab.repo, &["rev-parse", "HEAD"]);
    put(&w.lab.repo, &format!(".git/{file}"), format!("{head}\n"));
}

/// T-P2.8-12: a change that brings its own filter or textconv driver holds; the driver never runs (G1, N2, Q4); one row.
fn t12_row(row: &str, path: &str, text: &str) {
    let w = world(&format!("t12{row}"));
    let run = format!(
        "echo ran >> '{}'",
        w.lab.hits().display().to_string().replace('\\', "/")
    );
    for k in [
        "filter.mine.smudge",
        "filter.mine.clean",
        "diff.pic.textconv",
    ] {
        w.lab.hg(&w.lab.repo, &["config", k, &run]);
    }
    let tip = w
        .task(T1, "done", |c| {
            put(c, path, text);
            edit_a3(c);
        })
        .expect("commit");
    let before = w.work_snap();
    let o = w.bring(BringTrigger::Closed(T1));
    w.lab.no_marker();
    if row == "c" {
        // git apply writes with the attributes in place before the change, so only the hashes are checked here.
        assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
        let rec = w.recs("broughtBack").pop().expect("broughtBack");
        assert_eq!(rec["hashes"]["src/a.txt"], json!(w.blob(&tip, "src/a.txt")));
    } else {
        let h = held(o);
        assert_eq!(h.reason, R::UnsupportedChange, "{row}");
        assert_eq!(h.paths, vec![path.to_owned()], "{row}");
        assert_eq!(w.work_snap(), before, "{row}: NOWRITE");
    }
}

rows! { t12_row:
    t12_a("a", ".gitattributes", "*.txt filter=mine\n");
    t12_b("b", "sub/.gitattributes", "* filter=lfs\n");
    t12_c("c", ".gitattributes", "*.txt eol=crlf\n");
    t12_d("d", ".gitattributes", "*.png diff=pic\n");
}

/// T-P2.8-11 f2: a filter in use in the checkout holds; the driver never runs (G1, N2, Q4).
#[test]
fn t11_f2_filter_in_use() {
    let w = world("t12f2");
    w.task(T1, "done", edit_a3);
    let run = format!(
        "echo ran >> '{}'",
        w.lab.hits().display().to_string().replace('\\', "/")
    );
    w.lab
        .hg(&w.lab.repo, &["config", "filter.mine.smudge", &run]);
    put(&w.lab.repo, ".gitattributes", "*.txt filter=mine\n");
    assert_eq!(
        held(w.bring(BringTrigger::Closed(T1))).reason,
        R::CheckoutNotReady
    );
    w.lab.no_marker();
}

/// The clash of `path` with the hashes git itself gives both versions.
fn clash(w: &W, tip: &str, path: &str, kind: K) -> BringBackClash {
    let there = |dir: &Path, args: &[&str]| -> Option<String> {
        let out = w.lab.hg_out(dir, args);
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    BringBackClash {
        path: path.to_owned(),
        kind,
        mine: there(&w.lab.repo, &["hash-object", "--", path]),
        theirs: there(
            &w.clone,
            &["rev-parse", "-q", "--verify", &format!("{tip}:{path}")],
        ),
    }
}

/// T-P2.8-13: a file changed since svapna saw it is never overwritten; the whole task holds with the exact paths (G2, H1, N1, A-3); one row.
fn t13_row(row: &str, want: &[(&str, K)], user: impl FnOnce(&W)) {
    let w = world(&format!("t13{row}"));
    let tip = w
        .task(T1, "done", |c| {
            edit_a3(c);
            put(c, "src/b.txt", "b new\n");
            std::fs::remove_file(c.join("src/c.txt")).expect("rm c");
            if row == "f" {
                put(c, "img/logo.png", b"\x89PNG task");
            }
        })
        .expect("commit");
    std::thread::sleep(std::time::Duration::from_millis(20));
    user(&w);
    let before = w.work_snap();
    let o = w.bring(BringTrigger::Closed(T1));
    if want.is_empty() {
        brought(
            &w,
            &o,
            &[T1],
            &["src/a.txt", "src/b.txt", "src/c.txt"],
            Some("main"),
            &tip,
        );
        return;
    }
    let h = held(o);
    assert_eq!(h.reason, R::Clash, "{row}");
    assert_eq!(
        h.paths,
        want.iter()
            .map(|(p, _)| (*p).to_owned())
            .collect::<Vec<_>>(),
        "{row}"
    );
    let all: Vec<BringBackClash> = want.iter().map(|(p, k)| clash(&w, &tip, p, *k)).collect();
    assert_eq!(h.clashes, Some(all), "{row}");
    assert_eq!(w.work_snap(), before, "{row}: the user's bytes stay");
    no_backups(&w);
    if row == "a" {
        put(&w.lab.repo, "src/b.txt", numbered("b", 10));
        let o = w.bring(BringTrigger::Click);
        brought(
            &w,
            &o,
            &[T1],
            &["src/a.txt", "src/b.txt", "src/c.txt"],
            Some("main"),
            &tip,
        );
    }
}

rows! { t13_row:
    t13_a("a", &[("src/b.txt", K::Changed)], |w| append(w, "src/b.txt", "b-user\n"));
    t13_b("b", &[("src/a.txt", K::Deleted)], |w| std::fs::remove_file(w.co("src/a.txt")).expect("rm"));
    t13_c("c", &[("src/c.txt", K::Changed)], |w| append(w, "src/c.txt", "c-user\n"));
    t13_d("d", &[], |w| {
        put(&w.lab.repo, "src/a.txt", numbered("a", 10));
    });
    t13_e("e", &[("src/a.txt", K::Changed), ("src/b.txt", K::Changed), ("src/c.txt", K::Changed)], |w| {
        append(w, "src/a.txt", "u\n");
        append(w, "src/b.txt", "u\n");
        append(w, "src/c.txt", "u\n");
    });
    t13_f("f", &[("img/logo.png", K::Changed)], |w| {
        put(&w.lab.repo, "img/logo.png", b"\x89PNG other");
    });
}

fn append(w: &W, rel: &str, text: &str) {
    let mut bytes = read(&w.co(rel));
    bytes.extend_from_slice(text.as_bytes());
    std::fs::write(w.co(rel), bytes).expect("append");
}

/// T-P2.8-14: the preimage hash follows the checkout's own line-ending settings, so CRLF files match LF blobs (G2, Q5); one row.
fn t14_row(row: &str, setup: impl FnOnce(&Lab)) {
    let w = world_with(&format!("t14{row}"), setup);
    if row != "c" {
        assert!(
            read(&w.co("src/a.txt")).windows(2).any(|p| p == b"\r\n"),
            "{row}: CRLF in the checkout"
        );
    }
    let git = w.git_snap();
    let tip = w.task(T1, "done", |c| {
        let now = String::from_utf8(read(&c.join("src/a.txt"))).expect("utf8");
        put(c, "src/a.txt", now.replace("a3", "A3"));
    });
    let o = w.bring(BringTrigger::Closed(T1));
    brought(
        &w,
        &o,
        &[T1],
        &["src/a.txt"],
        Some("main"),
        &tip.expect("commit"),
    );
    same_snap(&git, &w.git_snap(), row);
}

rows! { t14_row:
    t14_a("a", |lab| {
        lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
        lab.put("src/a.txt", numbered("a", 10).replace('\n', "\r\n"));
    });
    t14_b("b", |lab| {
        lab.put(".gitattributes", "*.txt eol=crlf\n");
        lab.put("src/a.txt", numbered("a", 10).replace('\n', "\r\n"));
    });
    t14_c("c", |lab| {
        lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
    });
}

/// T-P2.8-15: an added path that exists in another form holds, one that is already the same is done (G3, N1); one row.
fn t15_row(row: &str, want: Option<R>, user: impl FnOnce(&W)) {
    let w = world(&format!("t15{row}"));
    let added = if row == "d" {
        "build/run.txt"
    } else {
        "src/new.txt"
    };
    w.task(T1, "done", |c| {
        if row == "d" {
            put(c, ".gitignore", "*.log\n");
        }
        put(c, added, "new\n");
    });
    user(&w);
    let before = w.work_snap();
    let o = w.bring(BringTrigger::Closed(T1));
    assert_eq!(w.work_snap(), before, "{row}");
    let Some(want) = want else {
        assert!(matches!(o, BringOutcome::Brought { .. }), "{row}: {o:?}");
        return;
    };
    let h = held(o);
    assert_eq!(h.reason, want, "{row}");
    assert_eq!(h.paths, vec![added.to_owned()], "{row}");
    let kinds: Option<Vec<K>> = h.clashes.map(|c| c.iter().map(|c| c.kind).collect());
    assert_eq!(kinds, (want == R::Clash).then(|| vec![K::Exists]), "{row}");
}

rows! { t15_row:
    t15_a("a", Some(R::Clash), |w| {
        put(&w.lab.repo, "src/new.txt", "user\n");
    });
    t15_b("b", Some(R::PathConflict), |w| {
        put(&w.lab.repo, "src/NEW.TXT", "user\n");
    });
    t15_c("c", Some(R::PathConflict), |w| {
        std::fs::create_dir_all(w.co("src/new.txt")).expect("dir");
    });
    t15_d("d", Some(R::Clash), |w| {
        put(&w.lab.repo, "build/run.txt", "ignored user file\n");
    });
    t15_e("e", None, |w| {
        put(&w.lab.repo, "src/new.txt", "new\n");
    });
}

/// T-P2.8-15 f: an added path that matches an existing file's 8.3 short name holds with `pathConflict` (G3, N1).
#[test]
fn t15_f() {
    let w = world("t15f");
    put(&w.lab.repo, "src/abcdefghijk.txt", "user long name\n");
    if std::fs::metadata(w.co("src/ABCDEF~1.TXT")).is_err() {
        skip(
            "T-P2.8-15 f",
            "the volume makes no 8.3 short names (turning them on needs admin)",
        );
        return;
    }
    w.task(T1, "done", |c| {
        put(c, "src/ABCDEF~1.TXT", "short\n");
    });
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::PathConflict);
    assert_eq!(read(&w.co("src/abcdefghijk.txt")), b"user long name\n");
}

/// T-P2.8-16: a link, junction or other reparse point in any component of a touched path holds with `link`; nothing outside is read or written (G4, N1); one row.
fn t16_row(row: &str, want: &[&str], edit: impl FnOnce(&Path)) {
    let w = world(&format!("t16{row}"));
    w.task(T1, "done", edit);
    let ok = match row {
        "a" | "b" | "c" => {
            std::fs::rename(w.co("sub"), w.lab.base().join("sub-away")).expect("move");
            junction(&w.co("sub"), &w.out.join("sub"));
            true
        }
        "d" => {
            std::fs::remove_file(w.co("src/a.txt")).expect("rm");
            std::fs::write(w.out.join("a.txt"), numbered("a", 10)).expect("outside a");
            symlink_file(&w.co("src/a.txt"), &w.out.join("a.txt"))
        }
        "e" => {
            std::fs::rename(w.co("sub"), w.lab.base().join("sub-away")).expect("move");
            symlink_dir(&w.co("sub"), &w.out.join("sub"))
        }
        _ => {
            let real = w.co("src-real");
            std::fs::rename(w.co("src"), &real).expect("move");
            junction(&w.co("src"), &real);
            true
        }
    };
    if !ok {
        skip(
            &format!("T-P2.8-16 {row}"),
            "no symlink privilege (Developer Mode or admin)",
        );
        return;
    }
    let out = w.out_snap();
    let before = w.work_snap();
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::Link, "{row}");
    assert_eq!(
        h.paths,
        want.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(),
        "{row}"
    );
    assert_eq!(w.out_snap(), out, "{row}: outside untouched");
    assert_eq!(w.work_snap(), before, "{row}");
    no_backups(&w);
}

rows! { t16_row:
    t16_a("a", &["sub/d.txt"], |c| {
        put(c, "sub/d.txt", "d task\n");
    });
    t16_b("b", &["sub/e.txt"], |c| {
        put(c, "sub/e.txt", "e\n");
    });
    t16_c("c", &["sub/d.txt"], |c| std::fs::remove_file(c.join("sub/d.txt")).expect("rm"));
    t16_d("d", &["src/a.txt"], edit_a3);
    t16_e("e", &["sub/d.txt"], |c| {
        put(c, "sub/d.txt", "d task\n");
    });
    t16_f("f", &["src/a.txt"], edit_a3);
}

/// T-P2.8-16 g: a junction at a folder the task adds holds with `link`; nothing outside is written (G4, N1).
#[test]
fn t16_g() {
    let w = world("t16g");
    w.task(T1, "done", |c| {
        put(c, "newdir/x.txt", "x\n");
    });
    junction(&w.co("newdir"), &w.out);
    let out = w.out_snap();
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::Link);
    assert_eq!(w.out_snap(), out);
}

/// T-P2.8-17 a: a junction that appears after the checks, just before `git apply`, is never written through (G4, W1, W2, N1).
#[test]
fn t17a_late_junction_before_apply() {
    let w = world("t17a");
    w.task(T1, "done", |c| {
        put(c, "sub/d.txt", "d task\n");
    });
    let away = w.lab.base().join("sub-away");
    let spy = w.lab.spy(&json!({ "hooks": [{ "sub": "apply", "before": [
        { "rename": [w.co("sub").display().to_string(), away.display().to_string()] },
        { "junction": [w.co("sub").display().to_string(), w.out.join("sub").display().to_string()] },
    ] }] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let out = w.out_snap();
    let o = w.bring_with(&env, BringTrigger::Closed(T1));
    assert_eq!(
        w.out_snap(),
        out,
        "N1/G4: git apply wrote through a junction made after the checks; outcome {o:?}"
    );
    assert!(matches!(o, BringOutcome::Held(_)), "{o:?}");
    assert_eq!(read(&away.join("d.txt")), b"d\n");
}

/// T-P2.8-17 c: a restore never writes through a junction that appeared after the apply (G4, W2, N1).
#[test]
fn t17c_restore_through_junction() {
    let w = world("t17c");
    w.task(T1, "done", edit_a3);
    let real = w.lab.base().join("src-real");
    let target = w.lab.base().join("outside");
    let spy = w
        .lab
        .spy(&json!({ "hooks": [{ "sub": "apply", "exit": 1, "after": [
        { "rename": [w.co("src").display().to_string(), real.display().to_string()] },
        { "junction": [w.co("src").display().to_string(), target.display().to_string()] },
    ] }] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let out = w.out_snap();
    let o = w.bring_with(&env, BringTrigger::Closed(T1));
    assert_eq!(held(o).reason, R::ApplyFailed);
    assert_eq!(w.out_snap(), out, "the restore wrote outside the checkout");
}

/// T-P2.8-18: a hard-linked file is brought back; the other link keeps its old bytes (G4, N1, Q7).
#[test]
fn t18_hard_link() {
    let w = world("t18");
    let other: PathBuf = w.out.join("a-link.txt");
    std::fs::hard_link(w.co("src/a.txt"), &other).expect("hard link");
    let tip = w.task(T1, "done", edit_a3).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    brought(&w, &o, &[T1], &["src/a.txt"], Some("main"), &tip);
    assert_eq!(
        read(&other),
        numbered("a", 10).as_bytes(),
        "the other link was written through"
    );
}

/// A commit in the clone built from the baseline's tree with `entries` (mode, path, bytes or none to remove), recorded as task `id`.
fn craft(w: &W, id: &str, entries: &[(&str, &str, Option<&[u8]>)]) -> String {
    let base = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
    let idx = w.lab.base().join(format!("craft-{id}.idx"));
    let run = |args: &[&str]| -> String {
        let out = w
            .lab
            .hg_cmd(&w.clone, args)
            .env("GIT_INDEX_FILE", &idx)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    run(&["read-tree", &base]);
    for (mode, path, bytes) in entries {
        match bytes {
            Some(b) => {
                let blob = if *mode == "160000" {
                    base.clone()
                } else {
                    w.lab
                        .hg_stdin(&w.clone, &["hash-object", "-w", "--stdin"], b)
                };
                run(&[
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    &format!("{mode},{blob},{path}"),
                ]);
            }
            None => {
                run(&["update-index", "--force-remove", path]);
            }
        }
    }
    let tree = run(&["write-tree"]);
    let commit = run(&["commit-tree", &tree, "-p", &base, "-m", "crafted"]);
    w.finished(id, "done", Some(&commit));
    commit
}

/// T-P2.8-19: symlinks, gitlinks, case-only renames and type changes hold with `unsupportedChange` (G5); one row.
fn t19_row(row: &str, entries: &[(&str, &str, Option<&[u8]>)], want: &[&str]) {
    let w = world(&format!("t19{row}"));
    craft(&w, T1, entries);
    let before = w.work_snap();
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::UnsupportedChange, "{row}");
    assert_eq!(
        h.paths,
        want.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(),
        "{row}"
    );
    assert_eq!(w.work_snap(), before, "{row}");
}

rows! { t19_row:
    t19_a("a", &[("120000", "ln", Some(&b"src/a.txt"[..]))], &["ln"]);
    t19_b("b", &[("160000", "mod", Some(&b""[..]))], &["mod"]);
    t19_c(
        "c",
        &[
            ("100644", "README.md", None),
            ("100644", "Readme.md", Some(&b"# readme\n"[..])),
        ],
        &["README.md", "Readme.md"],
    );
    t19_d("d", &[("120000", "src/a.txt", Some(&b"src/b.txt"[..]))], &["src/a.txt"]);
}

/// T-P2.8-19 e: a delete plus an add of another name is not a case-only rename and is brought back (G5).
#[test]
fn t19_e() {
    let w = world("t19e");
    let tip = w
        .task(T1, "done", |c| {
            std::fs::remove_file(c.join("src/c.txt")).expect("rm");
            put(c, "src/C2.txt", "c2\n");
        })
        .expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    brought(
        &w,
        &o,
        &[T1],
        &["src/C2.txt", "src/c.txt"],
        Some("main"),
        &tip,
    );
}

/// T-P2.8-20 a: the branch the changes went onto is named (G6, W3).
#[test]
fn t20_a() {
    let w = world("t20a");
    w.lab.hg(&w.lab.repo, &["checkout", "-q", "-b", "other"]);
    let w = again(w);
    let tip = w.task(T1, "done", edit_a3).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    brought(&w, &o, &[T1], &["src/a.txt"], Some("other"), &tip);
}

/// T-P2.8-20 b: on another branch than the chat's nothing is written, whatever the content (catch-up B5).
#[test]
fn t20_b() {
    let w = world("t20b");
    w.lab.hg(&w.lab.repo, &["checkout", "-q", "-b", "other"]);
    let folder = w.work_snap();
    w.task(T1, "done", edit_a3);
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!((h.reason, h.paths), (R::OtherBranch, Vec::new()));
    let (now, chat) = h.branches.expect("both branches");
    assert_eq!(now.branch.as_deref(), Some("other"));
    assert_eq!(chat.branch.as_deref(), Some("main"));
    assert_eq!(w.work_snap(), folder);
}

/// T-P2.8-20 c: a detached checkout is brought back with no branch named (G6, W3).
#[test]
fn t20_c() {
    let w = world("t20c");
    w.lab.hg(&w.lab.repo, &["checkout", "-q", "--detach"]);
    let w = again(w);
    let tip = w.task(T1, "done", edit_a3).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    brought(&w, &o, &[T1], &["src/a.txt"], None, &tip);
}

/// T-P2.8-20 d: a non-ASCII branch name is named as it is (G6, W3).
#[test]
fn t20_d() {
    let w = world("t20d");
    w.lab
        .hg(&w.lab.repo, &["checkout", "-q", "-b", "feature/ünï"]);
    let w = again(w);
    let tip = w.task(T1, "done", edit_a3).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    brought(&w, &o, &[T1], &["src/a.txt"], Some("feature/ünï"), &tip);
}

/// T-P2.8-21: risky paths hold until the click, which covers only the tasks pending then; `core.hooksPath` inside the checkout counts, outside it doesn't (G7, H3, N3, A-5).
#[test]
fn t21_risky_paths() {
    let w = world("t21");
    let hooks_out = w.out.join("hooks").display().to_string();
    let rows: [(&str, &str, Option<&str>, bool); 8] = [
        ("a", ".husky/pre-commit", None, true),
        ("b", ".githooks/pre-push", None, true),
        ("c", ".vscode/tasks.json", None, true),
        ("d", ".vscode/launch.json", None, true),
        ("e", ".envrc", None, true),
        ("f", "tools/hooks/post-checkout", Some("tools/hooks"), true),
        ("h", "tools/hooks/x", Some(hooks_out.as_str()), false),
        ("j", ".vscode/settings.json", None, false),
    ];
    for (n, (row, path, hooks, risky)) in rows.into_iter().enumerate() {
        let task = id(n + 1);
        match hooks {
            Some(h) => {
                w.lab.hg(&w.lab.repo, &["config", "core.hooksPath", h]);
            }
            None => {
                let _ = w
                    .lab
                    .hg_out(&w.lab.repo, &["config", "--unset", "core.hooksPath"]);
            }
        }
        let line = format!("{row}\n");
        let tip = w
            .task(&task, "done", |c| {
                put(c, path, &line);
                put(c, "src/a.txt", format!("a for {row}\n"));
            })
            .expect("commit");
        let before = w.work_snap();
        let o = w.bring(BringTrigger::Closed(&task));
        let mut paths = vec![path, "src/a.txt"];
        paths.sort_unstable();
        if risky {
            let h = held(o);
            assert_eq!(
                (h.reason, h.paths),
                (R::RiskyPath, vec![path.to_owned()]),
                "{row}"
            );
            assert_eq!(w.work_snap(), before, "{row}: NOWRITE");
            let o = w.bring(BringTrigger::Click);
            brought(&w, &o, &[task.as_str()], &paths, Some("main"), &tip);
        } else {
            brought(&w, &o, &[task.as_str()], &paths, Some("main"), &tip);
        }
    }
    let w = world("t21i");
    let tip = w
        .task(T1, "done", |c| {
            put(c, ".HUSKY/pre-commit", "x\n");
            put(c, ".VSCode/Tasks.JSON", "{}\n");
            put(c, "src/.husky-notes.md", "notes\n");
        })
        .expect("commit");
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(
        (h.reason, h.paths),
        (
            R::RiskyPath,
            vec![
                ".HUSKY/pre-commit".to_owned(),
                ".VSCode/Tasks.JSON".to_owned()
            ]
        )
    );
    let o = w.bring(BringTrigger::Click);
    brought(
        &w,
        &o,
        &[T1],
        &[
            ".HUSKY/pre-commit",
            ".VSCode/Tasks.JSON",
            "src/.husky-notes.md",
        ],
        Some("main"),
        &tip,
    );
}

/// A commit whose root tree is the baseline's plus a folder named `name` holding `config`, made with `mktree` (which, unlike the index, takes any name).
fn craft_dot_git(w: &W, id: &str, name: &str) {
    let base = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
    let blob = w
        .lab
        .hg_stdin(&w.clone, &["hash-object", "-w", "--stdin"], b"[core]\n");
    let inner = w.lab.hg_stdin(
        &w.clone,
        &["mktree"],
        format!("100644 blob {blob}\tconfig\n").as_bytes(),
    );
    let mut root = w.lab.hg_raw(&w.clone, &["ls-tree", &base]);
    root.push_str(&format!("040000 tree {inner}\t{name}\n"));
    let tree = w.lab.hg_stdin(&w.clone, &["mktree"], root.as_bytes());
    let commit = w.lab.hg(
        &w.clone,
        &["commit-tree", &tree, "-p", &base, "-m", "crafted"],
    );
    w.finished(id, "done", Some(&commit));
}

/// T-P2.8-22: `.git` in any Windows spelling is refused, and the click never clears it (G7, N2, N3); one spelling.
fn t22_row(n: usize, name: &str) {
    let w = world(&format!("t22{n}"));
    let git = w.git_snap();
    craft_dot_git(&w, T1, name);
    let before = w.work_snap();
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!((h.reason, h.paths.len()), (R::RiskyPath, 1), "{name:?}");
    let h = held(w.bring(BringTrigger::Click));
    assert_eq!(
        h.reason,
        R::RiskyPath,
        "{name:?}: the click never clears .git"
    );
    assert_eq!(w.work_snap(), before, "{name:?}");
    same_snap(&git, &w.git_snap(), name);
}

rows! { t22_row:
    t22_upper(0, ".GIT");
    t22_trailing_dot(1, ".git.");
    t22_trailing_space(2, ".git ");
    t22_short_name(3, "git~1");
    t22_short_name_upper(4, "GIT~1");
}

/// T-P2.8-23 a: a risky path is reported before a changed file (H1, Q12).
#[test]
fn t23_a() {
    let w = world("t23a");
    put(&w.lab.repo, "src/a.txt", "user\n");
    w.task(T1, "done", |c| {
        edit_a3(c);
        put(c, ".husky/pre-commit", "x\n");
    });
    assert_eq!(held(w.bring(BringTrigger::Closed(T1))).reason, R::RiskyPath);
    assert_eq!(held(w.bring(BringTrigger::Click)).reason, R::Clash);
    assert_eq!(read(&w.co("src/a.txt")), b"user\n");
}

/// T-P2.8-23 b: a link is reported before an added path that exists (H1, Q12).
#[test]
fn t23_b() {
    let w = world("t23b");
    w.task(T1, "done", |c| {
        put(c, "sub/d.txt", "task\n");
        put(c, "src/new.txt", "new\n");
    });
    put(&w.lab.repo, "src/new.txt", "user\n");
    std::fs::rename(w.co("sub"), w.lab.base().join("sub-away")).expect("move");
    junction(&w.co("sub"), &w.out.join("sub"));
    assert_eq!(held(w.bring(BringTrigger::Closed(T1))).reason, R::Link);
}

/// T-P2.8-23 c: a checkout that is not ready is reported first, and nothing is backed up before G1 passes (H1, Q12).
#[test]
fn t23_c() {
    let w = world("t23c");
    w.task(T1, "done", edit_a3);
    put(&w.lab.repo, "src/a.txt", "user\n");
    mid(&w, "MERGE_HEAD");
    assert_eq!(
        held(w.bring(BringTrigger::Closed(T1))).reason,
        R::CheckoutNotReady
    );
    no_backups(&w);
}
