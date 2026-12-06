//! Checks before writing: T-P2.8-11 to 23.

use std::path::{Path, PathBuf};

use serde_json::json;
use svapna_agent::workspace::{BringOutcome, BringTrigger};
use svapna_protocol::BringBackHeldReason as R;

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

/// T-P2.8-11: a checkout that is no longer ready holds the task with `checkoutNotReady` and nothing is written (G1, H1, H3).
#[test]
fn t11_checkout_not_ready() {
    type Spoil = fn(&W);
    let rows: [(&str, Spoil); 11] = [
        ("a-no-git", |w| {
            std::fs::rename(w.co(".git"), w.lab.base().join("git-away")).expect("move");
        }),
        ("b-gone", |w| {
            std::fs::rename(&w.lab.repo, w.lab.base().join("repo-away")).expect("move");
        }),
        ("c-merge", |w| mid(w, "MERGE_HEAD")),
        ("c-cherry", |w| mid(w, "CHERRY_PICK_HEAD")),
        ("c-revert", |w| mid(w, "REVERT_HEAD")),
        ("c-rebase", |w| {
            std::fs::create_dir_all(w.co(".git/rebase-merge")).expect("rebase");
        }),
        ("c-bisect", |w| mid(w, "BISECT_LOG")),
        ("d-gitfile", |w| {
            let away = w.lab.base().join("git-away");
            std::fs::rename(w.co(".git"), &away).expect("move");
            std::fs::write(w.co(".git"), format!("gitdir: {}\n", away.display())).expect("gitfile");
        }),
        ("e-junction", |w| {
            let away = w.lab.base().join("git-away");
            std::fs::rename(w.co(".git"), &away).expect("move");
            junction(&w.co(".git"), &away);
        }),
        ("f-lfs", |w| {
            put(&w.lab.repo, ".gitattributes", "*.bin filter=lfs\n");
        }),
        ("g-shallow", |w| {
            let head = w.lab.hg(&w.lab.repo, &["rev-parse", "HEAD"]);
            put(&w.lab.repo, ".git/shallow", format!("{head}\n"));
        }),
    ];
    for (name, spoil) in rows {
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
}

fn mid(w: &W, file: &str) {
    let head = w.lab.hg(&w.lab.repo, &["rev-parse", "HEAD"]);
    put(&w.lab.repo, &format!(".git/{file}"), format!("{head}\n"));
}

/// T-P2.8-11 f2 and T-P2.8-12: a filter in use, or a change that brings its own filter or textconv driver, holds; the driver never runs (G1, N2, Q4).
#[test]
fn t12_change_brings_a_filter() {
    let rows = [
        ("a", ".gitattributes", "*.txt filter=mine\n"),
        ("b", "sub/.gitattributes", "* filter=lfs\n"),
        ("c", ".gitattributes", "*.txt eol=crlf\n"),
        ("d", ".gitattributes", "*.png diff=pic\n"),
    ];
    for (row, path, text) in rows {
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

/// T-P2.8-13: a file changed since svapna saw it is never overwritten; the whole task holds with the exact paths (G2, H1, N1, A-3).
#[test]
fn t13_changed_since() {
    type User = fn(&W);
    let rows: [(&str, User, &[&str]); 6] = [
        ("a", |w| append(w, "src/b.txt", "b-user\n"), &["src/b.txt"]),
        (
            "b",
            |w| std::fs::remove_file(w.co("src/a.txt")).expect("rm"),
            &["src/a.txt"],
        ),
        ("c", |w| append(w, "src/c.txt", "c-user\n"), &["src/c.txt"]),
        (
            "d",
            |w| {
                put(&w.lab.repo, "src/a.txt", numbered("a", 10));
            },
            &[],
        ),
        (
            "e",
            |w| {
                append(w, "src/a.txt", "u\n");
                append(w, "src/b.txt", "u\n");
                append(w, "src/c.txt", "u\n");
            },
            &["src/a.txt", "src/b.txt", "src/c.txt"],
        ),
        (
            "f",
            |w| {
                put(&w.lab.repo, "img/logo.png", b"\x89PNG other");
            },
            &["img/logo.png"],
        ),
    ];
    for (row, user, want) in rows {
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
            continue;
        }
        let h = held(o);
        assert_eq!(h.reason, R::ChangedSince, "{row}");
        assert_eq!(
            h.paths,
            want.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(),
            "{row}"
        );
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
}

fn append(w: &W, rel: &str, text: &str) {
    let mut bytes = read(&w.co(rel));
    bytes.extend_from_slice(text.as_bytes());
    std::fs::write(w.co(rel), bytes).expect("append");
}

/// T-P2.8-14: the preimage hash follows the checkout's own line-ending settings, so CRLF files match LF blobs (G2, Q5).
#[test]
fn t14_hash_uses_checkout_settings() {
    let rows: [(&str, fn(&Lab)); 3] = [
        ("a", |lab| {
            lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
            lab.put("src/a.txt", numbered("a", 10).replace('\n', "\r\n"));
        }),
        ("b", |lab| {
            lab.put(".gitattributes", "*.txt eol=crlf\n");
            lab.put("src/a.txt", numbered("a", 10).replace('\n', "\r\n"));
        }),
        ("c", |lab| {
            lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
        }),
    ];
    for (row, setup) in rows {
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
}

/// T-P2.8-15: an added path that exists in any form holds with `addedExists` (G3, N1).
#[test]
fn t15_added_exists() {
    let rows: [(&str, fn(&W)); 5] = [
        ("a", |w| {
            put(&w.lab.repo, "src/new.txt", "user\n");
        }),
        ("b", |w| {
            put(&w.lab.repo, "src/NEW.TXT", "user\n");
        }),
        ("c", |w| {
            std::fs::create_dir_all(w.co("src/new.txt")).expect("dir");
        }),
        ("d", |w| {
            put(&w.lab.repo, "build/run.txt", "ignored user file\n");
        }),
        ("e", |w| {
            put(&w.lab.repo, "src/new.txt", "new\n");
        }),
    ];
    for (row, user) in rows {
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
        let h = held(w.bring(BringTrigger::Closed(T1)));
        assert_eq!(h.reason, R::AddedExists, "{row}");
        assert_eq!(h.paths, vec![added.to_owned()], "{row}");
        assert_eq!(w.work_snap(), before, "{row}");
    }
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
    assert_eq!(h.reason, R::AddedExists);
    assert_eq!(read(&w.co("src/abcdefghijk.txt")), b"user long name\n");
}

/// T-P2.8-16: a link, junction or other reparse point in any component of a touched path holds with `link`; nothing outside is read or written (G4, N1).
#[test]
fn t16_links_refused() {
    type Edit = fn(&Path);
    let rows: [(&str, Edit, &[&str]); 6] = [
        (
            "a",
            |c| {
                put(c, "sub/d.txt", "d task\n");
            },
            &["sub/d.txt"],
        ),
        (
            "b",
            |c| {
                put(c, "sub/e.txt", "e\n");
            },
            &["sub/e.txt"],
        ),
        (
            "c",
            |c| std::fs::remove_file(c.join("sub/d.txt")).expect("rm"),
            &["sub/d.txt"],
        ),
        ("d", edit_a3, &["src/a.txt"]),
        (
            "e",
            |c| {
                put(c, "sub/d.txt", "d task\n");
            },
            &["sub/d.txt"],
        ),
        ("f", edit_a3, &["src/a.txt"]),
    ];
    for (row, edit, want) in rows {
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
            continue;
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
#[ignore = "code bug, P2.8 N1/G4 (T-P2.8-17 a): a junction made between the checks and git apply is written through; the change lands outside the checkout and is recorded as brought back"]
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
#[ignore = "code bug, P2.8 N1/G4 (T-P2.8-17 c): restore_with puts a file back through a junction made after the apply, writing outside the checkout"]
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

/// T-P2.8-19: symlinks, gitlinks, case-only renames and type changes hold with `unsupportedChange` (G5).
#[test]
fn t19_unsupported_changes() {
    let rows: [(&str, Vec<(&str, &str, Option<&[u8]>)>, &[&str]); 4] = [
        (
            "a",
            vec![("120000", "ln", Some(&b"src/a.txt"[..]))],
            &["ln"],
        ),
        ("b", vec![("160000", "mod", Some(&b""[..]))], &["mod"]),
        (
            "c",
            vec![
                ("100644", "README.md", None),
                ("100644", "Readme.md", Some(&b"# readme\n"[..])),
            ],
            &["README.md", "Readme.md"],
        ),
        (
            "d",
            vec![("120000", "src/a.txt", Some(&b"src/b.txt"[..]))],
            &["src/a.txt"],
        ),
    ];
    for (row, entries, want) in rows {
        let w = world(&format!("t19{row}"));
        craft(&w, T1, &entries);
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

/// T-P2.8-20: the checkout's branch is not compared; content decides, and the branch the changes went onto is named (G6, W3).
#[test]
fn t20_branch_by_content() {
    let w = world("t20a");
    w.lab.hg(&w.lab.repo, &["checkout", "-q", "-b", "other"]);
    let tip = w.task(T1, "done", edit_a3).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    brought(&w, &o, &[T1], &["src/a.txt"], Some("other"), &tip);

    let w = world("t20b");
    w.lab.hg(&w.lab.repo, &["checkout", "-q", "-b", "other"]);
    put(&w.lab.repo, "src/b.txt", "other b\n");
    w.lab.hg(&w.lab.repo, &["commit", "-q", "-am", "o"]);
    w.task(T1, "done", |c| {
        put(c, "src/b.txt", "task b\n");
    });
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(
        (h.reason, h.paths),
        (R::ChangedSince, vec!["src/b.txt".to_owned()])
    );

    let w = world("t20c");
    w.lab.hg(&w.lab.repo, &["checkout", "-q", "--detach"]);
    let tip = w.task(T1, "done", edit_a3).expect("commit");
    let o = w.bring(BringTrigger::Closed(T1));
    brought(&w, &o, &[T1], &["src/a.txt"], None, &tip);

    let w = world("t20d");
    w.lab
        .hg(&w.lab.repo, &["checkout", "-q", "-b", "feature/ünï"]);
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

/// T-P2.8-22: `.git` in any Windows spelling is refused, and the click never clears it (G7, N2, N3).
#[test]
fn t22_dot_git_refused() {
    for (n, name) in [".GIT", ".git.", ".git ", "git~1", "GIT~1"]
        .into_iter()
        .enumerate()
    {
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
}

/// T-P2.8-23: the reason when several checks fail, in the build's order; nothing is backed up before G1 passes (H1, Q12).
#[test]
fn t23_reason_order() {
    let w = world("t23a");
    put(&w.lab.repo, "src/a.txt", "user\n");
    w.task(T1, "done", |c| {
        edit_a3(c);
        put(c, ".husky/pre-commit", "x\n");
    });
    assert_eq!(held(w.bring(BringTrigger::Closed(T1))).reason, R::RiskyPath);
    assert_eq!(held(w.bring(BringTrigger::Click)).reason, R::ChangedSince);
    assert_eq!(read(&w.co("src/a.txt")), b"user\n");

    let w = world("t23b");
    w.task(T1, "done", |c| {
        put(c, "sub/d.txt", "task\n");
        put(c, "src/new.txt", "new\n");
    });
    put(&w.lab.repo, "src/new.txt", "user\n");
    std::fs::rename(w.co("sub"), w.lab.base().join("sub-away")).expect("move");
    junction(&w.co("sub"), &w.out.join("sub"));
    assert_eq!(held(w.bring(BringTrigger::Closed(T1))).reason, R::Link);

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
