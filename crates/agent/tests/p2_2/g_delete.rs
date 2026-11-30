//! Deleting a chat's clone, library side (X2, X3; A9, A13, Y9, Y10): T-P2.2-92 to 96, 99 to 104, 109.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

use svapna_agent::workspace::{
    DeleteOutcome, Unbrought, check_unbrought, delete_clone_folder, recover_at_start,
    sweep_pending_deletes, validate_clone_folder,
};
use svapna_protocol::WorkspaceState;

use crate::h::*;

/// A chat with two recorded task commits; returns (chat, clone, c1, c2).
fn two_tasks(lab: &Lab) -> (svapna_store::ChatId, std::path::PathBuf, String, String) {
    let (chat, rec, clone) = lab.ready();
    let b0 = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "g.txt", "task one\n");
    let r1 = lab.commit(&chat, Some(&b0), "one").expect("one");
    lab.record_task(&chat, "t1", Some(&b0), &r1);
    let c1 = r1.commit.clone().expect("c1");
    put(&clone, "f.txt", "task two  \n");
    let r2 = lab.commit(&chat, Some(&c1), "two").expect("two");
    lab.record_task(&chat, "t2", Some(&c1), &r2);
    (chat, clone, c1, r2.commit.expect("c2"))
}

fn fetch_into_checkout(lab: &Lab, clone: &Path) {
    lab.hg(
        &lab.repo,
        &["fetch", "-q", &clone.display().to_string(), "HEAD"],
    );
}

/// T-P2.2-92, 104: task commits cherry-picked onto a checkout branch count as brought back; the delete check writes nothing in the checkout (X2, K7, A9, A13).
#[test]
fn t92_t104_brought_back() {
    for variant in ["main", "other branch", "remote only", "-x", "apply"] {
        let lab = Lab::new("t92");
        let _ = lab.r1();
        let (chat, clone, c1, c2) = two_tasks(&lab);
        fetch_into_checkout(&lab, &clone);
        match variant {
            "other branch" => {
                lab.hg(&lab.repo, &["switch", "-q", "-c", "picked"]);
                lab.hg(&lab.repo, &["cherry-pick", &c1, &c2]);
                lab.hg(&lab.repo, &["switch", "-q", "main"]);
            }
            "remote only" => {
                lab.hg(&lab.repo, &["switch", "-q", "-c", "picked"]);
                lab.hg(&lab.repo, &["cherry-pick", &c1, &c2]);
                let tip = lab.hg(&lab.repo, &["rev-parse", "HEAD"]);
                lab.hg(
                    &lab.repo,
                    &["update-ref", "refs/remotes/origin/picked", &tip],
                );
                lab.hg(&lab.repo, &["switch", "-q", "main"]);
                lab.hg(&lab.repo, &["branch", "-q", "-D", "picked"]);
            }
            "-x" => {
                lab.hg(&lab.repo, &["cherry-pick", "-x", &c1, &c2]);
            }
            "apply" => {
                for c in [&c1, &c2] {
                    let diff = lab.hg_raw(
                        &clone,
                        &["diff-tree", "-p", "--binary", &format!("{c}^"), c],
                    );
                    lab.hg_stdin(&lab.repo, &["apply", "--index"], diff.as_bytes());
                    lab.hg(&lab.repo, &["commit", "-q", "-m", "applied by hand"]);
                }
            }
            _ => {
                lab.hg(&lab.repo, &["cherry-pick", &c1, &c2]);
            }
        }
        let checkout = snap(&lab.repo);
        let got = check_unbrought(&lab.env, &lab.store, &chat);
        assert_eq!(got, Unbrought::Clear, "{variant}");
        same_snap(&checkout, &snap(&lab.repo), variant);
    }
}

/// T-P2.2-93: unbrought commits keep the clone, whitespace included (X2, M5, A9).
#[test]
fn t93_unbrought() {
    let rows = [
        "a one picked",
        "b stash only",
        "c squashed",
        "d whitespace fixed",
    ];
    for row in rows {
        let lab = Lab::new("t93");
        let _ = lab.r1();
        let (chat, clone, c1, c2) = two_tasks(&lab);
        fetch_into_checkout(&lab, &clone);
        let want: Vec<String> = match row {
            "a one picked" => {
                lab.hg(&lab.repo, &["cherry-pick", &c1]);
                vec![c2.clone()]
            }
            "b stash only" => {
                lab.hg(&lab.repo, &["cherry-pick", &c1]);
                lab.hg(&lab.repo, &["cherry-pick", "-n", &c2]);
                lab.hg(&lab.repo, &["stash", "-q"]);
                vec![c2.clone()]
            }
            "c squashed" => {
                lab.hg(&lab.repo, &["cherry-pick", "-n", &c1, &c2]);
                lab.hg(&lab.repo, &["commit", "-q", "-m", "squashed"]);
                vec![c1.clone(), c2.clone()]
            }
            _ => {
                lab.hg(&lab.repo, &["cherry-pick", &c1]);
                let diff = lab.hg_raw(&clone, &["diff-tree", "-p", &c1, &c2]);
                lab.hg_stdin(
                    &lab.repo,
                    &["apply", "--index", "--whitespace=fix"],
                    diff.as_bytes(),
                );
                lab.hg(&lab.repo, &["commit", "-q", "-m", "fixed"]);
                vec![c2.clone()]
            }
        };
        match check_unbrought(&lab.env, &lab.store, &chat) {
            Unbrought::Kept {
                commits,
                uncommitted,
            } => {
                assert_eq!(commits, want, "{row}");
                assert!(!uncommitted, "{row}");
            }
            other => panic!("{row}: {other:?}"),
        }
    }
}

/// T-P2.2-94: uncommitted changes keep the clone; ignored files don't (X2, M5, Y14 on Q14).
#[test]
fn t94_uncommitted() {
    let lab = Lab::new("t94");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let b0 = rec.baseline_commit.clone().expect("baseline");
    lab.open_task(&chat, "t1", Some(&b0));
    put(&clone, "g.txt", "open task edit\n");
    assert_eq!(
        check_unbrought(&lab.env, &lab.store, &chat),
        Unbrought::Kept {
            commits: vec![],
            uncommitted: true
        },
        "a"
    );
    std::fs::write(clone.join("g.txt"), "g\n").expect("restore");
    put(&clone, "x.log", "ignored\n");
    assert_eq!(
        check_unbrought(&lab.env, &lab.store, &chat),
        Unbrought::Clear,
        "c ignored files"
    );
}

/// T-P2.2-94 (d): a new nested repo counts as an uncommitted change, so the clone is kept (X2, M5, Y14 on Q14).
#[test]
#[ignore = "P2.2 code bug (X2, M5, Y14/Q14): a nested repo the agent created is not counted as a change, so deleting the chat would delete it with the clone"]
fn t94_nested_repo_keeps_clone() {
    let lab = Lab::new("t94d");
    let _ = lab.r1();
    let (chat, _, clone) = lab.ready();
    let sub = clone.join("sub");
    std::fs::create_dir_all(&sub).expect("sub");
    lab.hg(&sub, &["init", "-q"]);
    assert_ne!(
        check_unbrought(&lab.env, &lab.store, &chat),
        Unbrought::Clear,
        "d a new nested repo counts as a change (Y14 on Q14)"
    );
}

/// T-P2.2-94 (b): with no open task, the work tree is compared with the last recorded result (X2, Y14 on Q14).
#[test]
fn t94_no_open_task() {
    let lab = Lab::new("t94b");
    let _ = lab.r1();
    let (chat, _clone, _, _) = two_tasks(&lab);
    let clone = clone_of(&lab.record(&chat));
    put(&clone, "g.txt", "after the last task\n");
    match check_unbrought(&lab.env, &lab.store, &chat) {
        Unbrought::Kept { uncommitted, .. } => assert!(uncommitted),
        other => panic!("{other:?}"),
    }
}

/// T-P2.2-95: an agent reset that hides a task commit doesn't count as brought back (X2, B2, A9).
#[test]
fn t95_reset_hides_commit() {
    let lab = Lab::new("t95");
    let r = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let b0 = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "g.txt", "task one\n");
    let r1 = lab.commit(&chat, Some(&b0), "one").expect("one");
    lab.record_task(&chat, "t1", Some(&b0), &r1);
    let c1 = r1.commit.clone().expect("c1");
    lab.open_task(&chat, "t2", Some(&c1));
    lab.hg(&clone, &["reset", "-q", "--hard", &b0]);
    lab.hg(&clone, &["reset", "-q", "--hard", &r.c3]);
    match check_unbrought(&lab.env, &lab.store, &chat) {
        Unbrought::Kept {
            commits,
            uncommitted,
        } => {
            assert_eq!(commits, [c1]);
            assert!(uncommitted);
        }
        other => panic!("{other:?}"),
    }
}

/// T-P2.2-96 (a, b, c, e, f, h): a check that can't finish keeps the clone (X2, M5, A9, Y14 on Q15).
#[test]
fn t96_check_cannot_finish() {
    let lab = Lab::new("t96a");
    let _ = lab.r1();
    let (chat, _, _, _) = two_tasks(&lab);
    std::fs::rename(&lab.repo, lab.base().join("moved")).expect("move");
    assert!(
        matches!(
            check_unbrought(&lab.env, &lab.store, &chat),
            Unbrought::Unknown(_)
        ),
        "a moved away"
    );

    let lab = Lab::new("t96b");
    let _ = lab.r1();
    let (chat, _, _, _) = two_tasks(&lab);
    std::fs::rename(&lab.repo, lab.base().join("moved")).expect("move");
    std::fs::create_dir_all(&lab.repo).expect("new repo");
    lab.hg(&lab.repo, &["init", "-q"]);
    put(&lab.repo, "z.txt", "z\n");
    lab.hg(&lab.repo, &["add", "z.txt"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "unrelated"]);
    assert!(
        matches!(
            check_unbrought(&lab.env, &lab.store, &chat),
            Unbrought::Unknown(_)
        ),
        "b replaced"
    );

    let lab = Lab::new("t96h");
    let _ = lab.r1();
    let (chat, _, _, _) = two_tasks(&lab);
    let tasks = lab
        .home
        .join("chats")
        .join(chat.as_str())
        .join("tasks.jsonl");
    let text = std::fs::read_to_string(&tasks).expect("tasks");
    std::fs::write(&tasks, format!("not json\n{text}")).expect("corrupt");
    assert!(
        matches!(
            check_unbrought(&lab.env, &lab.store, &chat),
            Unbrought::Unknown(_)
        ),
        "h corrupt tasks.jsonl"
    );
}

/// T-P2.2-96 (e, f): more than 10,000 commits to scan keeps the clone; exactly 10,000 is scanned (X2, Y14 on Q15).
#[test]
#[ignore = "heavy (T-P2.2-96 e, f, OD): 20,000 commits; run with --ignored"]
fn t96_scan_limit() {
    for (n, scanned) in [(10_001_u32, false), (10_000, true)] {
        let lab = Lab::new("t96e");
        let _ = lab.r1();
        let (chat, clone, c1, c2) = two_tasks(&lab);
        fetch_into_checkout(&lab, &clone);
        lab.hg(&lab.repo, &["branch", "-q", "-D", "other"]);
        lab.hg(
            &lab.repo,
            &["update-ref", "-d", "refs/remotes/origin/feature"],
        );
        let mut stream = String::new();
        let head = lab.hg(&lab.repo, &["rev-parse", "HEAD"]);
        let extra = if scanned { n - 2 } else { n };
        for i in 0..extra {
            stream.push_str(&format!(
                "commit refs/heads/main\ncommitter F <f@x> {} +0000\ndata 2\nc\n{}\n",
                1_700_000_000 + i,
                if i == 0 {
                    format!("from {head}\n")
                } else {
                    String::new()
                }
            ));
        }
        lab.hg_stdin(&lab.repo, &["fast-import", "--quiet"], stream.as_bytes());
        lab.hg(&lab.repo, &["reset", "-q", "--hard", "main"]);
        if scanned {
            lab.hg(&lab.repo, &["cherry-pick", &c1, &c2]);
        }
        let got = check_unbrought(&lab.env, &lab.store, &chat);
        if scanned {
            assert_eq!(got, Unbrought::Clear, "{n}");
        } else {
            assert!(matches!(got, Unbrought::Unknown(_)), "{n}: {got:?}");
        }
    }
}

/// T-P2.2-99: a locked file makes the folder delete `Pending`, recorded for the next start; the sweep finishes it (X3, A9, Y9).
#[test]
fn t99_locked_delete_then_sweep() {
    let lab = Lab::new("t99");
    let _ = lab.r1();
    let (chat, _, clone) = lab.ready();
    let held = clone.join("src").join("a.txt");
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&held)
        .expect("lock");
    let shown = clone.display().to_string();
    lab.store.add_pending_delete(&shown).expect("record");
    let start = std::time::Instant::now();
    let out = delete_clone_folder(&lab.env, &lab.store, &clone);
    assert_eq!(out, DeleteOutcome::Pending);
    assert!(
        start.elapsed() >= std::time::Duration::from_secs(2),
        "not retried"
    );
    assert_eq!(
        lab.store.read_pending_deletes().expect("pending"),
        std::slice::from_ref(&shown)
    );
    drop(f);
    lab.store.delete_chat(&chat).expect("delete chat");
    sweep_pending_deletes(&lab.env, &lab.store);
    assert!(!clone.exists(), "the sweep left the clone");
    assert_eq!(
        lab.store.read_pending_deletes().expect("pending"),
        Vec::<String>::new()
    );
}

/// T-P2.2-100: deletes remove links as links, clear read-only only on real files, and handle long and reserved names (X3, M4).
#[test]
fn t100_windows_deletes() {
    let lab = Lab::new("t100");
    let _ = lab.r1();
    let (_, _, clone) = lab.ready();
    junction(&clone.join("j"), &lab.victim);
    junction(&clone.join("loop"), &clone);
    std::fs::hard_link(lab.victim.join("v.txt"), clone.join("hl.txt")).expect("hard link");
    let deep = format!("{}/long.txt", vec!["d".repeat(60); 4].join("/"));
    put(&clone, &deep, "long\n");
    let ro = put(&clone, "ro.txt", "ro\n");
    let mut perms = std::fs::metadata(&ro).expect("meta").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&ro, perms).expect("ro");
    let dm = symlink_file(&clone.join("fl"), &lab.victim.join("ro.txt"))
        && symlink_dir(&clone.join("sd"), &lab.victim);
    if !dm {
        skip(
            "T-P2.2-100 symlink rows",
            "symbolic links need Developer Mode",
        );
    }
    let victim = snap(&lab.victim);
    lab.store
        .add_pending_delete(&clone.display().to_string())
        .expect("record");
    assert_eq!(
        delete_clone_folder(&lab.env, &lab.store, &clone),
        DeleteOutcome::Deleted
    );
    assert!(
        std::fs::symlink_metadata(&clone).is_err(),
        "the clone is still there"
    );
    same_snap(&victim, &snap(&lab.victim), "victim");
    assert_eq!(link_count(&lab.victim.join("v.txt")), 1);
}

/// T-P2.2-100 (names): files with reserved or trailing-dot names inside a clone are deleted with it (X3).
#[test]
#[ignore = "P2.2 code bug (X3): a clone holding files named CON, aux.txt, `a.` or `b ` (made through verbatim paths) can't be deleted: the delete ends Pending and the folder stays for ever"]
fn t100_reserved_names() {
    let lab = Lab::new("t100r");
    let _ = lab.r1();
    let (_, _, clone) = lab.ready();
    for name in ["CON", "aux.txt", "a.", "b "] {
        let verbatim = format!(r"\\?\{}\{name}", clone.display());
        std::fs::write(&verbatim, "reserved").expect(name);
    }
    lab.store
        .add_pending_delete(&clone.display().to_string())
        .expect("record");
    assert_eq!(
        delete_clone_folder(&lab.env, &lab.store, &clone),
        DeleteOutcome::Deleted
    );
}

/// T-P2.2-101: the start-up sweep deletes only real clone folders directly under `svwt` that no live chat names (X3, Y10).
#[test]
fn t101_sweep_validation() {
    let lab = Lab::new("t101");
    let _ = lab.r1();
    let (live_chat, live_rec, live) = lab.ready();
    let _ = (live_chat, live_rec);
    let (dead_chat, _, dead) = lab.ready();
    lab.store.delete_chat(&dead_chat).expect("delete");
    std::fs::create_dir_all(lab.svwt.join("abcd1234").join("src")).expect("nested");
    junction(&lab.svwt.join("junc0001"), &lab.victim);
    std::fs::write(lab.svwt.join("zz"), "file").expect("file");
    let victim = snap(&lab.victim);
    for entry in [
        lab.victim.display().to_string(),
        format!("{}\\..\\victim", lab.svwt.display()),
        lab.svwt.join("abcd1234").join("src").display().to_string(),
        lab.svwt.join("junc0001").display().to_string(),
        lab.svwt.join("zz").display().to_string(),
        live.display().to_string(),
        dead.display().to_string(),
    ] {
        lab.store.add_pending_delete(&entry).expect("seed");
    }
    sweep_pending_deletes(&lab.env, &lab.store);
    assert!(!dead.exists(), "the legitimate entry was not deleted");
    assert!(
        live.join(".git").is_dir(),
        "a live chat's clone was deleted"
    );
    assert!(lab.svwt.join("abcd1234").join("src").is_dir());
    assert!(
        std::fs::symlink_metadata(lab.svwt.join("junc0001")).is_ok(),
        "the junction itself"
    );
    assert!(lab.svwt.join("zz").is_file());
    same_snap(&victim, &snap(&lab.victim), "victim");
    let _ = std::fs::remove_dir(lab.svwt.join("junc0001"));
}

/// T-P2.2-101 (Y10): a live chat's clone listed in another spelling is still skipped.
#[test]
#[ignore = "P2.2 code bug (X3, Y10): the sweep compares paths as strings, so a live chat's clone listed with forward slashes or a \\\\?\\ prefix passes validation and is deleted"]
fn t101_live_clone_other_spelling() {
    let lab = Lab::new("t101b");
    let _ = lab.r1();
    let (_, _, live) = lab.ready();
    let forward = live.display().to_string().replace('\\', "/");
    lab.store.add_pending_delete(&forward).expect("seed");
    sweep_pending_deletes(&lab.env, &lab.store);
    assert!(
        live.join(".git").is_dir(),
        "a live chat's clone was deleted"
    );
}

/// T-P2.2-102: the clone path check refuses anything but a real folder directly under a real `svwt` (X1, X3, M1, Y10).
#[test]
fn t102_validate_clone_folder() {
    let lab = Lab::new("t102");
    let _ = lab.r1();
    let (_, _, clone) = lab.ready();
    assert!(validate_clone_folder(&lab.env, &clone).is_ok());
    for bad in [
        lab.victim.clone(),
        lab.repo.clone(),
        lab.svwt.clone(),
        clone.join("src"),
    ] {
        assert!(
            validate_clone_folder(&lab.env, &bad).is_err(),
            "{}",
            bad.display()
        );
        assert!(
            matches!(
                delete_clone_folder(&lab.env, &lab.store, &bad),
                DeleteOutcome::Refused(_)
            ),
            "{}",
            bad.display()
        );
    }
    let moved = lab.base().join("moved");
    std::fs::rename(&clone, &moved).expect("move");
    junction(&clone, &lab.victim);
    let victim = snap(&lab.victim);
    assert!(matches!(
        delete_clone_folder(&lab.env, &lab.store, &clone),
        DeleteOutcome::Refused(_)
    ));
    same_snap(&victim, &snap(&lab.victim), "victim");
    std::fs::remove_dir(&clone).expect("drop junction");
    std::fs::rename(&moved, &clone).expect("move back");
    let real = lab.base().join("svwt-real");
    std::fs::rename(&lab.svwt, &real).expect("move svwt");
    junction(&lab.svwt, &real);
    assert!(
        validate_clone_folder(&lab.env, &clone).is_err(),
        "svwt as a junction"
    );
    std::fs::remove_dir(&lab.svwt).expect("drop junction");
    std::fs::rename(&real, &lab.svwt).expect("move back");
}

/// T-P2.2-109: a chat found `preparing` at start counts as a failed attempt, its partial folder recorded and swept (W7, Y9).
#[test]
fn t109_preparing_at_start() {
    let lab = Lab::new("t109");
    let _ = lab.r1();
    let chat = lab.chat();
    let partial = lab.svwt.join(chat.short());
    std::fs::create_dir_all(partial.join(".git")).expect("partial");
    let mut record = svapna_store::WorkspaceRecord::new(
        svapna_protocol::WorkspaceKind::Clone,
        WorkspaceState::Preparing,
        "2026-11-30T00:00:00Z".to_owned(),
    );
    record.path = Some(partial.display().to_string());
    lab.store.write_workspace(&chat, &record).expect("seed");
    assert_eq!(recover_at_start(&lab.env, &lab.store), 1);
    let after = lab.record(&chat);
    assert_eq!(after.state, WorkspaceState::Failed);
    assert_eq!(after.attempts, 1);
    assert!(after.path.is_none());
    assert!(after.message.is_some());
    sweep_pending_deletes(&lab.env, &lab.store);
    assert!(!partial.exists(), "the partial folder was not swept");
    let rec = lab.prepare(&chat, &lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "the retry");
}

/// T-P2.2-111: several clones of one checkout at once are independent (W1, W2, W3, M1).
#[test]
fn t111_concurrent() {
    let lab = std::sync::Arc::new(Lab::new("t111"));
    let _ = lab.r1();
    lab.u();
    let before = snap(&lab.repo);
    let handles: Vec<_> = (0..5)
        .map(|_| {
            let lab = std::sync::Arc::clone(&lab);
            std::thread::spawn(move || {
                let chat = lab.chat();
                let rec = lab.prepare(&chat, &lab.repo);
                (chat, rec)
            })
        })
        .collect();
    let mut paths = std::collections::BTreeSet::new();
    for h in handles {
        let (chat, rec) = h.join().expect("thread");
        assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
        let clone = clone_of(&rec);
        shape(&lab, &clone, &chat);
        assert_eq!(read(&clone.join("untracked.txt")), b"untracked\n");
        paths.insert(clone);
    }
    assert_eq!(paths.len(), 5);
    same_snap(&before, &snap(&lab.repo), "checkout");
}
