//! Discard (D1, D2; A8): T-P2.2-84 to 91.

use std::os::windows::fs::OpenOptionsExt as _;
use std::time::Duration;

use svapna_agent::workspace::WorkspaceError;

use crate::h::*;

/// T-P2.2-84: discard puts back the start tree, removes what the task created (nested repos included), keeps ignored files (D1, A8, M4).
#[test]
fn t84_discard_restores() {
    let lab = Lab::new("t84");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "cache/x.bin", "cached\n");
    let start_tree = lab.tree(&clone, &s);
    put(&clone, "src/a.txt", "edited\n");
    std::fs::remove_file(clone.join("README.md")).expect("rm");
    put(&clone, "new.txt", "new\n");
    put(&clone, "newdir/x", "x\n");
    let sub = clone.join("sub");
    std::fs::create_dir_all(&sub).expect("sub");
    lab.hg(&sub, &["init", "-q"]);
    put(&sub, "s.txt", "s\n");
    lab.hg(&sub, &["add", "s.txt"]);
    lab.hg(
        &sub,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=x@x",
            "commit",
            "-q",
            "-m",
            "s",
        ],
    );
    lab.hg(&sub, &["gc", "-q"]);
    put(&clone, "build/out.o", "o\n");
    std::fs::remove_file(clone.join("cache/x.bin")).expect("rm cache");
    put(&clone, "pkg/index.js", "js\n");
    put(&clone, "pkg/node_modules/m.js", "m\n");
    for p in ["f.txt", "ro-new.txt"] {
        if !clone.join(p).exists() {
            put(&clone, p, "ro\n");
        }
        let mut perms = std::fs::metadata(clone.join(p))
            .expect("meta")
            .permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(clone.join(p), perms).expect("ro");
    }
    let d = lab.discard(&chat, Some(&s)).expect("discard");
    let now: std::collections::BTreeMap<String, Vec<u8>> = files(&clone)
        .into_iter()
        .filter(|(k, _)| !k.starts_with("build/") && !k.starts_with("pkg/node_modules/"))
        .collect();
    let want: Vec<String> = start_tree.keys().cloned().collect();
    let got: Vec<String> = now.keys().cloned().collect();
    assert_eq!(got, want, "the work tree is not the start tree");
    for (path, (_, blob)) in &start_tree {
        assert_eq!(&lab.blob_id(&now[path]), blob, "{path}");
    }
    assert!(
        clone.join("build/out.o").exists(),
        "an ignored file was removed"
    );
    assert!(
        clone.join("pkg/node_modules/m.js").exists(),
        "an ignored file was removed"
    );
    assert!(
        !clone.join("cache/x.bin").exists(),
        "an ignored file the task deleted came back"
    );
    assert!(
        !clone.join("sub").exists()
            && !clone.join("pkg/index.js").exists()
            && !clone.join("ro-new.txt").exists()
    );
    let branch = format!("refs/heads/svapna/{}", chat.short());
    assert_eq!(lab.hg(&clone, &["rev-parse", &branch]), s);
    assert_eq!(lab.hg(&clone, &["symbolic-ref", "HEAD"]), branch);
    assert!(
        d.flags
            .iter()
            .all(|f| matches!(f, svapna_agent::workspace::TaskFlag::NestedRepoSkipped)),
        "{:?}",
        d.flags
    );
}

/// T-P2.2-84 (case): an agent's case-only rename is undone by discard (D1, A8).
#[test]
#[ignore = "P2.2 code bug (D1, A8): an agent's case-only rename (g.txt to G.txt) survives discard; read-tree -u leaves the on-disk spelling on a case-insensitive disk"]
fn t84_case_rename_undone() {
    let lab = Lab::new("t84c");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    std::fs::rename(clone.join("g.txt"), clone.join("G.txt")).expect("case rename");
    lab.discard(&chat, rec.baseline_commit.as_deref())
        .expect("discard");
    let names: Vec<String> = std::fs::read_dir(&clone)
        .expect("clone")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.eq_ignore_ascii_case("g.txt"))
        .collect();
    assert_eq!(names, ["g.txt"], "the case-only rename survived");
}

/// T-P2.2-85: discard on a first task brings back the copied-in changes (D1, A8, T6).
#[test]
fn t85_first_task_brings_back_copy_in() {
    let lab = Lab::new("t85");
    let _ = lab.r1();
    lab.u();
    let copied = [
        "src/a.txt",
        "README.md",
        "new/added.txt",
        "renamed.txt",
        "untracked.txt",
        "newdir/x.txt",
    ];
    let want: Vec<Vec<u8>> = copied.iter().map(|p| read(&lab.repo.join(p))).collect();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    let c3 = rec.base_commit.clone().expect("base");
    lab.hg(&clone, &["checkout", "-q", &c3, "--", "."]);
    lab.hg(
        &clone,
        &[
            "rm",
            "-q",
            "-r",
            "--cached",
            "new",
            "renamed.txt",
            "untracked.txt",
            "newdir",
        ],
    );
    for p in ["new", "renamed.txt", "untracked.txt", "newdir"] {
        let path = clone.join(p);
        if path.is_dir() {
            std::fs::remove_dir_all(path).expect("rm");
        } else {
            std::fs::remove_file(path).expect("rm");
        }
    }
    lab.hg(&clone, &["commit", "-q", "-am", "revert the user"]);
    lab.discard(&chat, Some(&s)).expect("discard");
    for (p, bytes) in copied.iter().zip(&want) {
        assert_eq!(&read(&clone.join(p)), bytes, "{p}");
    }
    assert!(!clone.join("old.txt").exists() && !clone.join("gone.txt").exists());
}

/// T-P2.2-86: discard clears operations the agent left in progress (D1, A8, Y14 on Q6, Q27).
#[test]
fn t86_clears_operations() {
    ops(&["merge", "rebase", "rebase --apply", "cherry-pick", "revert"]);
}

/// T-P2.2-86 (bisect): discard ends a bisect the agent started (D1, Y14 on Q27).
#[test]
#[ignore = "P2.2 code bug (D1, Y14/Q27): discard leaves an agent's bisect running (BISECT_LOG and the other BISECT_* files stay)"]
fn t86_ends_bisect() {
    ops(&["bisect"]);
}

fn ops(list: &[&str]) {
    for &how in list {
        let lab = Lab::new("t86");
        let _ = lab.r1();
        let (chat, rec, clone) = lab.ready();
        let s = rec.baseline_commit.clone().expect("baseline");
        lab.hg(&clone, &["switch", "-q", "-c", "theirs"]);
        put(&clone, "g.txt", "theirs\n");
        lab.hg(&clone, &["commit", "-q", "-am", "theirs"]);
        let theirs = lab.hg(&clone, &["rev-parse", "HEAD"]);
        lab.hg(
            &clone,
            &["switch", "-q", &format!("svapna/{}", chat.short())],
        );
        put(&clone, "g.txt", "ours\n");
        lab.hg(&clone, &["commit", "-q", "-am", "ours"]);
        let _ = match how {
            "merge" => lab.hg_out(&clone, &["merge", "-q", "theirs"]),
            "rebase" => lab.hg_out(&clone, &["rebase", "--merge", "theirs"]),
            "rebase --apply" => lab.hg_out(&clone, &["rebase", "--apply", "theirs"]),
            "cherry-pick" => lab.hg_out(&clone, &["cherry-pick", &theirs]),
            "revert" => {
                put(&clone, "g.txt", "rewritten\n");
                lab.hg(&clone, &["commit", "-q", "-am", "rewrite"]);
                lab.hg_out(&clone, &["revert", "--no-edit", "HEAD~1"])
            }
            _ => lab.hg_out(&clone, &["bisect", "start", "HEAD", &s]),
        };
        lab.discard(&chat, Some(&s))
            .unwrap_or_else(|e| panic!("{how}: {e}"));
        for f in [
            "MERGE_HEAD",
            "MERGE_MSG",
            "AUTO_MERGE",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "rebase-merge",
            "rebase-apply",
            "sequencer",
        ] {
            assert!(!clone.join(".git").join(f).exists(), "{how}: .git/{f} left");
        }
        if how == "bisect" {
            assert!(
                !clone.join(".git/BISECT_LOG").exists(),
                "bisect: still bisecting (Y14 on Q27)"
            );
        }
        assert_eq!(read(&clone.join("g.txt")), b"g\n", "{how}");
        assert_eq!(
            lab.hg(&clone, &["symbolic-ref", "HEAD"]),
            format!("refs/heads/svapna/{}", chat.short())
        );
        assert_eq!(
            lab.hg(&clone, &["status", "--porcelain"]),
            "",
            "{how}: not clean"
        );
    }
}

/// T-P2.2-87: discard never follows links (D1, M4, M7).
#[test]
fn t87_never_follows_links() {
    let lab = Lab::new("t87");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    let victim2 = lab.base().join("victim2");
    std::fs::create_dir_all(&victim2).expect("victim2");
    junction(&clone.join("j"), &lab.victim);
    std::fs::remove_dir_all(clone.join("src")).expect("rm src");
    junction(&clone.join("src"), &victim2);
    let sub = clone.join("sub");
    std::fs::create_dir_all(&sub).expect("sub");
    lab.hg(&sub, &["init", "-q"]);
    junction(&sub.join("j"), &lab.victim);
    std::fs::create_dir_all(clone.join("build")).expect("build");
    junction(&clone.join("build").join("j"), &lab.victim);
    let dm = symlink_dir(&clone.join("s"), &lab.victim)
        && symlink_file(&clone.join("fl"), &lab.victim.join("ro.txt"));
    if !dm {
        skip(
            "T-P2.2-87 symlink rows",
            "symbolic links need Developer Mode",
        );
    }
    let victim = snap(&lab.victim);
    lab.discard(&chat, Some(&s)).expect("discard");
    same_snap(&victim, &snap(&lab.victim), "victim");
    assert!(
        std::fs::read_dir(&victim2)
            .expect("victim2")
            .next()
            .is_none(),
        "src files were written through the junction"
    );
    for p in ["j", "sub", "s", "fl"] {
        assert!(
            std::fs::symlink_metadata(clone.join(p)).is_err(),
            "{p} left"
        );
    }
    let src = std::fs::symlink_metadata(clone.join("src")).expect("src");
    assert!(
        src.is_dir() && !src.file_type().is_symlink(),
        "src is not a real folder"
    );
    assert!(clone.join("src/a.txt").is_file());
    assert!(
        std::fs::symlink_metadata(clone.join("build/j")).is_ok(),
        "an ignored junction was removed"
    );
    let _ = std::fs::remove_dir(clone.join("build").join("j"));
}

/// T-P2.2-88 (a): a briefly locked untracked file is retried and removed (D1, P1.2 R6).
#[test]
fn t88_locked_file() {
    let lab = Lab::new("t88");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    let p = put(&clone, "server.txt", "log\n");
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&p)
        .expect("lock");
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        drop(f);
    });
    lab.discard(&chat, Some(&s)).expect("discard");
    assert!(!p.exists());
    let _ = t.join();
}

/// T-P2.2-88 (b): a file locked past the retries fails the discard with a typed error; a second discard finishes it (D1, D2, Y14 on Q34).
#[test]
fn t88_long_lock() {
    let lab = Lab::new("t88b");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    let p = put(&clone, "server.txt", "log\n");
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&p)
        .expect("lock");
    let r = lab.discard(&chat, Some(&s));
    assert!(matches!(r, Err(WorkspaceError::Io(_))), "{r:?}");
    drop(f);
    lab.discard(&chat, Some(&s)).expect("second discard");
    assert!(!p.exists());
}

/// T-P2.2-90: locks and ref clashes the agent leaves (D1, K1, Y14 on Q26).
#[test]
fn t90_locks_and_clashes() {
    let lab = Lab::new("t90");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    let branch_lock = clone
        .join(".git/refs/heads/svapna")
        .join(format!("{}.lock", chat.short()));
    std::fs::write(&branch_lock, "").expect("lock");
    put(&clone, "g.txt", "x\n");
    let r = lab.commit(&chat, Some(&s), "x");
    assert!(matches!(r, Err(WorkspaceError::Git(_))), "{r:?}");
    assert_eq!(
        lab.record(&chat).state,
        svapna_protocol::WorkspaceState::Ready
    );
    std::fs::remove_file(&branch_lock).expect("unlock");
    std::fs::write(clone.join(".git/index.lock"), "").expect("index lock");
    lab.commit(&chat, Some(&s), "x")
        .expect("svapna's own index ignores index.lock");
    std::fs::remove_file(clone.join(".git/index.lock")).expect("unlock");
    lab.hg(&clone, &["pack-refs", "--all"]);
    put(&clone, "g.txt", "y\n");
    let head = lab.hg(&clone, &["rev-parse", "HEAD"]);
    lab.commit(&chat, Some(&head), "packed")
        .expect("packed refs");
}

/// T-P2.2-91: discard can be repeated (D1, D2, P2.5 X4).
#[test]
fn t91_repeatable() {
    let lab = Lab::new("t91");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "new.txt", "n\n");
    lab.discard(&chat, Some(&s)).expect("first");
    let before = files(&clone);
    let d = lab.discard(&chat, Some(&s)).expect("second");
    assert!(d.flags.is_empty() && d.removed.is_empty(), "{d:?}");
    assert_eq!(files(&clone), before);
}
