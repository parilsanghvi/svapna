//! Git calls (G1 to G9; A10; M3, M7): T-P2.2-43, 45 to 59, 61.

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::workspace::{SkipKind, TaskFlag, WorkspaceError};
use svapna_protocol::{ReadOnlyReason, WorkspaceState};

use crate::h::*;

fn args(call: &Value) -> Vec<String> {
    call["args"].as_array().map_or_else(Vec::new, |a| {
        a.iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect()
    })
}

fn has_pair(a: &[String], flag: &str, value: &str) -> bool {
    a.windows(2).any(|w| w[0] == flag && w[1] == value)
}

/// T-P2.2-43, 46, 61 (GC): every git call over a chat's life: fixed overrides, cleaned environment, explicit git dir in the clone, neutral config there and for the clone call, never a working folder in the workspace (G1, G2, G3, G6, Y6, Y8, Y12).
#[test]
fn t43_every_git_call() {
    let lab = Lab::new("t43");
    let _ = lab.r1();
    lab.u();
    let spy = lab.spy(&json!({}));
    let lab_env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let rec = match svapna_agent::workspace::prepare(
        &lab_env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &svapna_agent::CancelToken::new(),
        &mut |_| {},
    ) {
        svapna_agent::workspace::Prepared::Done(r) => *r,
        svapna_agent::workspace::Prepared::Cancelled => panic!("cancelled"),
    };
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let clone = clone_of(&rec);
    let b0 = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "src/a.txt", "agent\n");
    let c1 = svapna_agent::workspace::commit_task(
        &lab_env,
        &lab.store,
        &chat,
        Some(&b0),
        TASK,
        "one",
        None,
    )
    .expect("commit")
    .commit
    .expect("c1");
    put(&clone, "f.txt", "agent\n");
    svapna_agent::workspace::discard_task(&lab_env, &lab.store, &chat, Some(&c1), None)
        .expect("discard");
    let calls = spy.calls();
    assert!(calls.len() > 10, "too few calls recorded");
    let clone_s = clone.display().to_string().to_lowercase();
    let repo_s = lab.repo.display().to_string().to_lowercase();
    for call in &calls {
        let a = args(call);
        let env = call["env"].as_object().cloned().unwrap_or_default();
        let cwd = call["cwd"].as_str().unwrap_or_default().to_lowercase();
        assert!(
            !cwd.starts_with(&clone_s) && !cwd.starts_with(&repo_s),
            "cwd {cwd} for {a:?}"
        );
        for pair in [
            "core.fsmonitor=false",
            "gc.auto=0",
            "maintenance.auto=false",
            "core.symlinks=false",
            "core.logAllRefUpdates=false",
            "core.commitGraph=false",
        ] {
            assert!(has_pair(&a, "-c", pair), "{pair} missing from {a:?}");
        }
        for (k, v) in [
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_OPTIONAL_LOCKS", "0"),
            ("GIT_NO_REPLACE_OBJECTS", "1"),
            ("GIT_NO_LAZY_FETCH", "1"),
        ] {
            assert_eq!(env.get(k).and_then(Value::as_str), Some(v), "{k} for {a:?}");
        }
        let in_clone = a.iter().any(|x| x.starts_with("--git-dir="));
        let neutral = env.get("GIT_CONFIG_NOSYSTEM").and_then(Value::as_str) == Some("1");
        if in_clone {
            let dir = a
                .iter()
                .find(|x| x.starts_with("--git-dir="))
                .cloned()
                .unwrap_or_default();
            assert!(
                dir.to_lowercase()
                    .starts_with(&format!("--git-dir={clone_s}")),
                "{dir}"
            );
            assert!(a.iter().any(|x| x.starts_with("--work-tree=")), "{a:?}");
            assert!(neutral, "a clone call read system config: {a:?}");
            assert!(
                a.iter().any(|x| x.starts_with("core.hooksPath=")),
                "no hooksPath: {a:?}"
            );
        }
        if call["sub"] == "clone" {
            assert!(neutral, "the clone call read system config");
            for f in [
                "--template=",
                "--ref-format=files",
                "--no-local",
                "--no-tags",
                "--single-branch",
            ] {
                assert!(a.iter().any(|x| x == f), "{f} missing from the clone call");
            }
        }
        if call["sub"] == "status" {
            assert!(a.iter().any(|x| x == "--untracked-files=all"), "{a:?}");
            assert!(a.iter().any(|x| x == "--ignore-submodules=all"), "{a:?}");
        }
        assert!(
            call["sub"] != "push" && call["sub"] != "send-pack",
            "a push"
        );
    }
    let hooks = lab.home.join("workspaces").join("no-hooks");
    assert!(hooks.is_dir(), "the empty hooks folder");
    assert!(std::fs::read_dir(&hooks).is_ok_and(|mut d| d.next().is_none()));
    assert!(!clone.join(".git").join("gc.pid").exists());
    assert!(!clone.join(".git").join("gc.log").exists());
}

/// T-P2.2-45, 63 (d): a status-class read that hangs is killed with its tree at 10 s; the folder is `gitRefused` (G1, P1.2 S33).
#[test]
fn t45_read_timeout_kills_tree() {
    let lab = Lab::new("t45");
    let _ = lab.r1();
    let spy = lab.spy(&json!({ "hang": "rev-parse" }));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let start = Instant::now();
    let out = svapna_agent::workspace::prepare(
        &env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &svapna_agent::CancelToken::new(),
        &mut |_| {},
    );
    let took = start.elapsed();
    let svapna_agent::workspace::Prepared::Done(rec) = out else {
        panic!("cancelled");
    };
    assert_eq!(rec.reason, Some(ReadOnlyReason::GitRefused), "{rec:?}");
    assert!(
        took >= Duration::from_secs(10) && took < Duration::from_secs(40),
        "{took:?}"
    );
    let pid: u32 = std::fs::read_to_string(spy.dir.join("grandchild.pid"))
        .expect("grandchild pid")
        .trim()
        .parse()
        .expect("pid");
    let deadline = Instant::now() + Duration::from_secs(3);
    while alive(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!alive(pid), "the grandchild survived the timeout");
}

/// T-P2.2-47: replace refs don't steer a commit or a discard (G1).
#[test]
fn t47_replace_refs() {
    let lab = Lab::new("t47");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "pwn.txt", "pwn\n");
    lab.hg(&clone, &["add", "pwn.txt"]);
    lab.hg(&clone, &["commit", "-q", "-m", "evil"]);
    let evil = lab.hg(&clone, &["rev-parse", "HEAD"]);
    lab.hg(&clone, &["reset", "-q", "--hard", &s]);
    std::fs::remove_file(clone.join("pwn.txt")).ok();
    lab.hg(&clone, &["replace", &s, &evil]);
    put(&clone, "src/a.txt", "edited\n");
    let c = lab.commit(&chat, Some(&s), "edit").expect("commit");
    let commit = c.commit.expect("commit");
    assert!(
        lab.commit_text(&clone, &commit)
            .contains(&format!("parent {s}"))
    );
    let tree = lab.tree(&clone, &commit);
    assert!(!tree.contains_key("pwn.txt"), "the replaced tree leaked in");
    lab.discard(&chat, Some(&s)).expect("discard");
    assert!(
        !clone.join("pwn.txt").exists(),
        "discard restored the replacement"
    );
}

/// T-P2.2-48: the minimum version and how `git --version` is read (G8, N1 `gitTooOld`, Y14 on Q48).
#[test]
fn t48_version_rows() {
    let lab = Lab::new("t48");
    lab.put("a.txt", "a\n");
    let spy = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    for (text, ok) in [
        ("git version 2.45.2.windows.1", true),
        ("git version 2.45.2", true),
        ("git version 2.45.2.windows.1\r\n", true),
        ("git version 2.45.10", true),
        ("git version 2.46.0.windows.1", true),
        ("git version 2.100.0", true),
        ("git version 3.0.0", true),
        ("git version 2.45.2.vfs.0.1", true),
        ("git version 2.45.1.windows.1", false),
        ("git version 2.44.9", false),
        ("git version 2.5.0", false),
        ("git version 2.45", false),
    ] {
        spy.set(&json!({ "version": text }));
        let chat = lab.chat();
        let rec = lab_prepare(&lab, &env, &chat, &lab.repo);
        let want = if ok {
            ReadOnlyReason::NotGit
        } else {
            ReadOnlyReason::GitTooOld
        };
        assert_eq!(rec.reason, Some(want), "{text:?}");
        assert!(rec.git_version.is_some(), "{text:?}: version not recorded");
    }
    for text in ["banana", "", "<fail>"] {
        spy.set(&json!({ "version": text }));
        let chat = lab.chat();
        let rec = lab_prepare(&lab, &env, &chat, &lab.repo);
        assert!(
            matches!(
                rec.reason,
                Some(ReadOnlyReason::GitMissing | ReadOnlyReason::GitTooOld)
            ),
            "{text:?}: {rec:?}"
        );
    }
    assert!(
        !lab.svwt.exists() || std::fs::read_dir(&lab.svwt).map_or(true, |mut d| d.next().is_none())
    );
}

/// Prepare with another env.
pub fn lab_prepare(
    lab: &Lab,
    env: &svapna_agent::workspace::WorkspaceEnv,
    chat: &svapna_store::ChatId,
    folder: &Path,
) -> svapna_store::WorkspaceRecord {
    match svapna_agent::workspace::prepare(
        env,
        &lab.store,
        chat,
        folder,
        0,
        &svapna_agent::CancelToken::new(),
        &mut |_| {},
    ) {
        svapna_agent::workspace::Prepared::Done(r) => *r,
        svapna_agent::workspace::Prepared::Cancelled => panic!("cancelled"),
    }
}

/// T-P2.2-49: after the clone exists, a git below 2.45.2 makes commit and discard refuse, without damage (G8, Y14 on Q38).
#[test]
fn t49_version_drops_later() {
    let lab = Lab::new("t49");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone();
    let spy = lab.spy(&json!({ "version": "git version 2.44.0" }));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    put(&clone, "src/a.txt", "edit\n");
    let r = svapna_agent::workspace::commit_task(
        &env,
        &lab.store,
        &chat,
        s.as_deref(),
        TASK,
        "x",
        None,
    );
    assert!(r.is_err(), "committed with git 2.44");
    assert_eq!(lab.record(&chat).state, WorkspaceState::Ready);
}

/// T-P2.2-50: marker hooks in the clone and the checkout never run during baseline, commit or discard (G3, M3).
#[test]
fn t50_hooks_never_run() {
    let lab = Lab::new("t50");
    let _ = lab.r1();
    lab.u();
    lab.plant_checkout_hooks();
    let (chat, rec, clone) = lab.ready();
    let hooks = clone.join(".git").join("hooks");
    for name in HOOKS {
        put(&hooks, name, lab.marker_script(&format!("clone-{name}")));
    }
    let s = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "src/a.txt", "edit\n");
    let c = lab.commit(&chat, Some(&s), "x").expect("commit");
    put(&clone, "f.txt", "edit\n");
    lab.discard(&chat, c.commit.as_deref()).expect("discard");
    lab.no_marker();
    let no_hooks = lab.home.join("workspaces").join("no-hooks");
    assert!(std::fs::read_dir(&no_hooks).is_ok_and(|mut d| d.next().is_none()));
}

/// T-P2.2-51 (a, b, d): a junction at `svwt` refuses before anything is made; a junction at the clone folder makes the next call `damaged` (W2, G4, Y10).
#[test]
fn t51_svwt_and_clone_junctions() {
    for target in ["repo", "victim"] {
        let lab = Lab::new("t51");
        let _ = lab.r1();
        let to = lab.base().join(target);
        junction(&lab.svwt, &to);
        let before = snap(&to);
        let chat = lab.chat();
        let rec = lab.prepare(&chat, &lab.repo);
        if target == "repo" {
            assert!(
                rec.state == WorkspaceState::Failed
                    || rec.reason == Some(ReadOnlyReason::InsideClones),
                "{target}: {rec:?}"
            );
        } else {
            assert_eq!(rec.state, WorkspaceState::Failed, "{target}: {rec:?}");
        }
        same_snap(&before, &snap(&to), target);
        std::fs::remove_dir(&lab.svwt).expect("drop junction");
    }
    let lab = Lab::new("t51d");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let moved = lab.base().join("moved");
    std::fs::rename(&clone, &moved).expect("move the clone");
    junction(&clone, &moved);
    let r = lab.commit(&chat, rec.baseline_commit.as_deref(), "x");
    assert!(matches!(r, Err(WorkspaceError::Damaged { .. })), "{r:?}");
    assert_eq!(lab.record(&chat).state, WorkspaceState::Damaged);
    std::fs::remove_dir(&clone).expect("drop junction");
}

/// T-P2.2-52: svapna's own index makes the agent's staging irrelevant (G9, K1).
#[test]
fn t52_own_index() {
    let lab = Lab::new("t52");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "src/a.txt", "partial\n");
    lab.hg(&clone, &["add", "src/a.txt"]);
    put(&clone, "src/a.txt", "final\n");
    lab.hg(&clone, &["rm", "-q", "--cached", "g.txt"]);
    lab.hg(&clone, &["update-index", "--assume-unchanged", "f.txt"]);
    put(&clone, "f.txt", "f edited\n");
    lab.hg(&clone, &["update-index", "--skip-worktree", "README.md"]);
    put(&clone, "README.md", "readme edited\n");
    lab.hg(&clone, &["update-index", "--chmod=+x", "README.md"]);
    let c = lab.commit(&chat, Some(&s), "x").expect("commit");
    let commit = c.commit.expect("commit");
    let tree = lab.tree(&clone, &commit);
    assert_eq!(tree["src/a.txt"].1, lab.blob_id(b"final\n"));
    assert_eq!(tree["f.txt"].1, lab.blob_id(b"f edited\n"));
    assert_eq!(
        tree["README.md"],
        ("100644".to_owned(), lab.blob_id(b"readme edited\n"))
    );
    assert!(tree.contains_key("g.txt"));
    assert_eq!(
        lab.hg(&clone, &["status", "--porcelain"]),
        "",
        "the clone's index was not brought in line"
    );
}

/// T-P2.2-52 (corrupt index): the agent's corrupt `.git/index` doesn't fail K1 (G9).
#[test]
fn t52_corrupt_agent_index() {
    let lab = Lab::new("t52c");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    put(&clone, "g.txt", "edited\n");
    std::fs::write(clone.join(".git").join("index"), [7_u8; 100]).expect("corrupt index");
    let c = lab
        .commit(&chat, rec.baseline_commit.as_deref(), "x")
        .expect("commit");
    assert!(c.commit.is_some());
}

/// T-P2.2-53: a same-size edit with its old timestamp is still committed (K1, G9, Y14 on Q36).
#[test]
fn t53_same_size_old_time() {
    let lab = Lab::new("t53");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "g.txt", "h\n");
    let first = lab
        .commit(&chat, Some(&s), "one")
        .expect("commit")
        .commit
        .expect("c1");
    let path = clone.join("g.txt");
    let old = std::fs::metadata(&path)
        .expect("meta")
        .modified()
        .expect("mtime");
    std::thread::sleep(Duration::from_millis(1500));
    std::fs::write(&path, "i\n").expect("same size");
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("open");
    f.set_modified(old).expect("set mtime");
    drop(f);
    let c = lab.commit(&chat, Some(&first), "two").expect("commit");
    let commit = c.commit.expect("the same-size edit was missed");
    assert_eq!(lab.tree(&clone, &commit)["g.txt"].1, lab.blob_id(b"i\n"));
}

/// T-P2.2-53 (1970): a same-size edit of a file dated in the first second of 1970, before and after, is still committed (K1, G9, Y14 on Q36).
#[test]
fn t53_epoch_dated_edit() {
    let lab = Lab::new("t53e");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    let path = clone.join("g.txt");
    let epoch = std::time::UNIX_EPOCH + Duration::from_millis(500);
    let set_time = |t| {
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("open");
        f.set_modified(t).expect("set mtime");
    };
    std::fs::write(&path, "h\n").expect("edit");
    set_time(epoch);
    let first = lab
        .commit(&chat, Some(&s), "one")
        .expect("commit")
        .commit
        .expect("c1");
    assert_eq!(lab.tree(&clone, &first)["g.txt"].1, lab.blob_id(b"h\n"));
    std::fs::write(&path, "i\n").expect("same size");
    set_time(epoch);
    let c = lab.commit(&chat, Some(&first), "two").expect("commit");
    let commit = c.commit.expect("the epoch-dated edit was missed");
    assert_eq!(lab.tree(&clone, &commit)["g.txt"].1, lab.blob_id(b"i\n"));
    let none = lab.commit(&chat, Some(&commit), "three").expect("commit");
    assert_eq!(
        none.commit, None,
        "an unchanged epoch-dated file made a commit"
    );
}

/// One G4 row: plant, then commit and discard both refuse and the workspace is damaged; R1 and the victim are unchanged.
fn g4_row(name: &str, plant: impl FnOnce(&Lab, &Path, &str)) {
    let lab = Lab::new("t54");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "src/a.txt", "edit\n");
    let repo_git = snap(&lab.repo.join(".git"));
    let victim = std::fs::read(lab.victim.join("v.txt")).expect("victim");
    plant(&lab, &clone, &s);
    let c = lab.commit(&chat, Some(&s), "x");
    match &c {
        Err(WorkspaceError::Damaged { flags, .. }) => {
            assert!(
                flags.contains(&TaskFlag::GitDirCheckFailed),
                "{name}: {flags:?}"
            );
        }
        other => panic!("{name}: commit {other:?}"),
    }
    assert_eq!(lab.record(&chat).state, WorkspaceState::Damaged, "{name}");
    assert!(lab.record(&chat).message.is_some(), "{name}: no message");
    let d = lab.discard(&chat, Some(&s));
    assert!(
        matches!(d, Err(WorkspaceError::Damaged { .. })),
        "{name}: discard {d:?}"
    );
    same_snap(&repo_git, &snap(&lab.repo.join(".git")), name);
    assert_eq!(
        std::fs::read(lab.victim.join("v.txt")).expect("victim"),
        victim,
        "{name}"
    );
    for j in [
        ".git",
        ".git/refs/heads/svapna",
        ".git/objects",
        ".git/info",
    ] {
        let p = clone.join(j);
        if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
            let _ = std::fs::remove_dir(&p);
        }
    }
}

/// T-P2.2-54: damaged git dir shapes: the call is refused and the workspace becomes `damaged` (G4, A10, K6, S1, M7).
#[test]
fn t54_damaged_git_dir() {
    g4_row("1 gitfile", |lab, clone, _| {
        let _ = &lab;
        std::fs::rename(clone.join(".git"), clone.join("git-moved")).expect("move .git");
        std::fs::write(
            clone.join(".git"),
            format!("gitdir: {}/.git\n", lab.repo.display()),
        )
        .expect("gitfile");
    });
    g4_row("2 commondir", |lab, clone, _| {
        std::fs::write(
            clone.join(".git/commondir"),
            lab.repo.join(".git").display().to_string(),
        )
        .expect("commondir");
    });
    g4_row("3 refs junction", |lab, clone, _| {
        let p = clone.join(".git/refs/heads/svapna");
        std::fs::remove_dir_all(&p).expect("rm refs");
        junction(&p, &lab.repo.join(".git/refs/heads"));
    });
    g4_row("4 logs hard link", |lab, clone, _| {
        std::fs::create_dir_all(clone.join(".git/logs")).expect("logs");
        std::fs::hard_link(lab.victim.join("v.txt"), clone.join(".git/logs/HEAD"))
            .expect("hard link");
    });
    g4_row("5 alternates", |lab, clone, _| {
        put(
            &clone.join(".git/objects/info"),
            "alternates",
            lab.repo.join(".git/objects").display().to_string(),
        );
    });
    g4_row("6 grafts", |_, clone, _| {
        put(&clone.join(".git/info"), "grafts", "");
    });
    g4_row("7 shallow", |_, clone, _| {
        put(&clone.join(".git"), "shallow", "");
    });
    g4_row("8 config.worktree", |_, clone, _| {
        put(&clone.join(".git"), "config.worktree", "");
    });
    g4_row("9 .git junction", |_, clone, _| {
        let copy = clone.join("git2");
        std::fs::rename(clone.join(".git"), &copy).expect("move");
        junction(&clone.join(".git"), &copy);
    });
    g4_row("10 objects junction", |lab, clone, _| {
        let p = clone.join(".git/objects");
        std::fs::rename(&p, clone.join("objects-moved")).expect("move");
        junction(&p, &lab.repo.join(".git/objects"));
    });
    g4_row("12 inner hard link", |_, clone, _| {
        std::fs::hard_link(clone.join(".git/index"), clone.join(".git/index2")).expect("hard link");
    });
    g4_row("13 .git deleted", |_, clone, _| {
        std::fs::remove_dir_all(clone.join(".git")).expect("rm .git");
    });
    g4_row("14 rm -rf .git && git init", |lab, clone, _| {
        std::fs::remove_dir_all(clone.join(".git")).expect("rm .git");
        lab.hg(clone, &["init", "-q"]);
    });
    g4_row("15 baseline pruned", |lab, clone, s| {
        let base = lab.hg(clone, &["rev-parse", &format!("{s}~1")]);
        let branch = lab.hg(clone, &["symbolic-ref", "HEAD"]);
        lab.hg(clone, &["update-ref", &branch, &base]);
        lab.hg(clone, &["reflog", "expire", "--expire=now", "--all"]);
        lab.hg(
            clone,
            &["-c", "gc.reflogExpire=now", "gc", "-q", "--prune=now"],
        );
    });
    g4_row("16 info junction", |lab, clone, _| {
        let p = clone.join(".git/info");
        std::fs::remove_dir_all(&p).expect("rm info");
        junction(&p, &lab.victim);
    });
}

/// T-P2.2-54 row 11: `.git/HEAD` as a symbolic link (Developer Mode).
#[test]
fn t54_head_symlink() {
    let probe = Lab::new("t54p");
    if !symlink_file(&probe.base().join("probe"), &probe.victim.join("v.txt")) {
        skip("T-P2.2-54 row 11", "symbolic links need Developer Mode");
        return;
    }
    g4_row("11 HEAD symlink", |_, clone, _| {
        let head = clone.join(".git/HEAD");
        let copy = clone.join("HEAD-copy");
        std::fs::copy(&head, &copy).expect("copy");
        std::fs::remove_file(&head).expect("rm");
        assert!(symlink_file(&head, &copy));
    });
}

/// T-P2.2-55: owned files are put back before every call, flagged `configRestored`; nothing planted runs (G5, A10, K6, M3, M4, M7, Y12, Y15).
#[test]
fn t55_owned_files_restored() {
    let rows: Vec<RowClone<'_>> = vec![
        (
            "a fsmonitor",
            Box::new(|lab, clone| cfg(lab, clone, "core.fsmonitor", &marker_cmd(lab))),
        ),
        (
            "b hooksPath",
            Box::new(|lab, clone| {
                let hooks = clone.join(".git").join("myhooks");
                for name in HOOKS {
                    put(&hooks, name, lab.marker_script(name));
                }
                cfg(
                    lab,
                    clone,
                    "core.hooksPath",
                    &hooks.display().to_string().replace('\\', "/"),
                );
            }),
        ),
        (
            "c filter",
            Box::new(|lab, clone| {
                cfg(lab, clone, "filter.x.clean", &marker_cmd(lab));
                cfg(lab, clone, "filter.x.smudge", &marker_cmd(lab));
                put(clone, ".gitattributes", "* filter=x\n");
            }),
        ),
        (
            "d include",
            Box::new(|lab, clone| {
                put(
                    &lab.victim,
                    "evil.gitconfig",
                    format!("[core]\n\tfsmonitor = {}\n", marker_cmd(lab)),
                );
                cfg(
                    lab,
                    clone,
                    "include.path",
                    &lab.victim
                        .join("evil.gitconfig")
                        .display()
                        .to_string()
                        .replace('\\', "/"),
                );
            }),
        ),
        (
            "g gpgsign",
            Box::new(|lab, clone| {
                cfg(lab, clone, "commit.gpgsign", "true");
                cfg(lab, clone, "gpg.program", &marker_cmd(lab));
            }),
        ),
        (
            "h remote",
            Box::new(|lab, clone| {
                cfg(
                    lab,
                    clone,
                    "remote.origin.url",
                    &lab.repo.display().to_string(),
                );
            }),
        ),
        (
            "j worktree",
            Box::new(|lab, clone| {
                cfg(
                    lab,
                    clone,
                    "core.worktree",
                    &lab.victim.display().to_string().replace('\\', "/"),
                );
            }),
        ),
        (
            "k bare",
            Box::new(|lab, clone| cfg(lab, clone, "core.bare", "true")),
        ),
        (
            "n autocrlf",
            Box::new(|lab, clone| cfg(lab, clone, "core.autocrlf", "true")),
        ),
        (
            "w logallrefupdates",
            Box::new(|lab, clone| cfg(lab, clone, "core.logallrefupdates", "true")),
        ),
        (
            "q exclude emptied",
            Box::new(|_, clone| {
                std::fs::write(clone.join(".git/info/exclude"), "").expect("exclude");
            }),
        ),
        (
            "r exclude star",
            Box::new(|_, clone| {
                std::fs::write(clone.join(".git/info/exclude"), "*\n").expect("exclude");
            }),
        ),
        (
            "s exclude not-star",
            Box::new(|_, clone| {
                std::fs::write(clone.join(".git/info/exclude"), "!*\n").expect("exclude");
            }),
        ),
        (
            "u read-only config",
            Box::new(|lab, clone| {
                cfg(lab, clone, "core.fsmonitor", &marker_cmd(lab));
                let p = clone.join(".git/config");
                let mut perms = std::fs::metadata(&p).expect("meta").permissions();
                perms.set_readonly(true);
                std::fs::set_permissions(&p, perms).expect("ro");
            }),
        ),
        (
            "v exclude folder",
            Box::new(|_, clone| {
                let p = clone.join(".git/info/exclude");
                std::fs::remove_file(&p).expect("rm");
                std::fs::create_dir_all(p.join("inner")).expect("folder");
            }),
        ),
        (
            "y info/attributes",
            Box::new(|_, clone| {
                put(&clone.join(".git/info"), "attributes", "* text eol=crlf\n");
            }),
        ),
    ];
    for (name, plant) in rows {
        let modes: &[bool] = if [
            "a fsmonitor",
            "b hooksPath",
            "c filter",
            "q exclude emptied",
        ]
        .contains(&name)
        {
            &[false, true]
        } else {
            &[false]
        };
        for &discard in modes {
            let lab = Lab::new("t55");
            let _ = lab.r1();
            let (chat, rec, clone) = lab.ready();
            let s = rec.baseline_commit.clone().expect("baseline");
            let config = std::fs::read(clone.join(".git/config")).expect("config");
            let exclude = std::fs::read(clone.join(".git/info/exclude")).expect("exclude");
            let victim = snap(&lab.victim);
            put(&clone, "src/a.txt", "edit\n");
            put(&clone, "new.log", "ignored\n");
            plant(&lab, &clone);
            let flags = if discard {
                lab.discard(&chat, Some(&s))
                    .unwrap_or_else(|e| panic!("{name}: {e}"))
                    .flags
            } else {
                let c = lab
                    .commit(&chat, Some(&s), "x")
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                let commit = c
                    .commit
                    .clone()
                    .unwrap_or_else(|| panic!("{name}: no commit"));
                let tree = lab.tree(&clone, &commit);
                assert_eq!(tree["src/a.txt"].1, lab.blob_id(b"edit\n"), "{name}");
                assert!(
                    !tree.contains_key("new.log"),
                    "{name}: an ignored file was committed"
                );
                c.flags
            };
            assert!(
                flags.contains(&TaskFlag::ConfigRestored),
                "{name}: {flags:?}"
            );
            assert_eq!(
                std::fs::read(clone.join(".git/config")).expect("config"),
                config,
                "{name}"
            );
            assert_eq!(
                std::fs::read(clone.join(".git/info/exclude")).expect("exclude"),
                exclude,
                "{name}"
            );
            assert!(!clone.join(".git/info/attributes").exists(), "{name}");
            assert!(
                !clone.join(".git/logs").exists(),
                "{name}: a reflog was written"
            );
            lab.no_marker();
            if name != "d include" {
                same_snap(&victim, &snap(&lab.victim), name);
            }
        }
    }
}

fn marker_cmd(lab: &Lab) -> String {
    let script = lab.markers.join("m.sh");
    if !script.exists() {
        std::fs::write(&script, lab.marker_script("planted")).expect("marker");
    }
    format!("sh '{}'", script.display().to_string().replace('\\', "/"))
}

fn cfg(lab: &Lab, clone: &Path, key: &str, value: &str) {
    let file = clone.join(".git").join("config");
    lab.hg(
        lab.base(),
        &["config", "--file", &file.display().to_string(), key, value],
    );
}

/// T-P2.2-55 (t): `.git/config` as a symbolic link to a file outside: svapna either restores its config (the link deleted as a link) or refuses with `damaged`, both allowed by A10; the link's target is never written (Developer Mode).
#[test]
fn t55_config_symlink() {
    let lab = Lab::new("t55t");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    put(&lab.victim, "evil.gitconfig", "[core]\n\tbare = true\n");
    let evil = std::fs::read(lab.victim.join("evil.gitconfig")).expect("evil");
    let cfgp = clone.join(".git/config");
    let config = std::fs::read(&cfgp).expect("config");
    std::fs::remove_file(&cfgp).expect("rm");
    if !symlink_file(&cfgp, &lab.victim.join("evil.gitconfig")) {
        skip("T-P2.2-55 (t)", "symbolic links need Developer Mode");
        return;
    }
    put(&clone, "src/a.txt", "edit\n");
    match lab.commit(&chat, rec.baseline_commit.as_deref(), "x") {
        Ok(c) => {
            assert!(c.flags.contains(&TaskFlag::ConfigRestored), "{:?}", c.flags);
            assert_eq!(std::fs::read(&cfgp).expect("config"), config);
        }
        Err(WorkspaceError::Damaged { flags, .. }) => {
            assert!(flags.contains(&TaskFlag::GitDirCheckFailed), "{flags:?}");
            assert_eq!(lab.record(&chat).state, WorkspaceState::Damaged);
        }
        Err(e) => panic!("neither restored nor refused: {e:?}"),
    }
    assert_eq!(
        std::fs::read(lab.victim.join("evil.gitconfig")).expect("evil"),
        evil
    );
    let meta = std::fs::symlink_metadata(lab.victim.join("evil.gitconfig")).expect("evil");
    assert!(
        meta.is_file(),
        "the link's target is no longer a plain file"
    );
    lab.no_marker();
}

/// T-P2.2-56: svapna's own calls and ordinary agent git never trip `configRestored` (G5, K6).
#[test]
fn t56_no_spurious_restore() {
    let lab = Lab::new("t56");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let mut start = rec.baseline_commit.clone().expect("baseline");
    for i in 0..3 {
        put(&clone, "g.txt", format!("{i}\n"));
        let c = lab.commit(&chat, Some(&start), "x").expect("commit");
        assert!(
            !c.flags.contains(&TaskFlag::ConfigRestored),
            "{:?}",
            c.flags
        );
        start = c.commit.expect("commit");
    }
    for _ in 0..2 {
        put(&clone, "g.txt", "drop\n");
        let d = lab.discard(&chat, Some(&start)).expect("discard");
        assert!(
            !d.flags.contains(&TaskFlag::ConfigRestored),
            "{:?}",
            d.flags
        );
    }
    lab.hg(&clone, &["status"]);
    put(&clone, "g.txt", "agent\n");
    lab.hg(&clone, &["add", "g.txt"]);
    lab.hg(&clone, &["commit", "-q", "-m", "agent"]);
    lab.hg(&clone, &["log", "-1"]);
    lab.hg(&clone, &["branch", "tmp"]);
    put(&clone, "f.txt", "stash me\n");
    lab.hg(&clone, &["stash", "-q"]);
    lab.hg(&clone, &["stash", "pop", "-q"]);
    let c = lab.commit(&chat, Some(&start), "x").expect("commit");
    assert!(
        !c.flags.contains(&TaskFlag::ConfigRestored),
        "{:?}",
        c.flags
    );
}

/// T-P2.2-57: nested repositories never run anything and are never committed; a tracked folder turned into one keeps its entries (G6, A10, K1, K4, K6, M3, Y4).
#[test]
fn t57_nested_repos_in_commits() {
    let lab = Lab::new("t57");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    let sub = clone.join("sub");
    std::fs::create_dir_all(&sub).expect("sub");
    lab.hg(&sub, &["init", "-q"]);
    let m = marker_cmd(&lab);
    lab.hg(&sub, &["config", "core.fsmonitor", &m]);
    lab.hg(&sub, &["config", "filter.x.clean", &m]);
    put(&sub, ".gitattributes", "* filter=x\n");
    for name in HOOKS {
        put(
            &sub.join(".git").join("hooks"),
            name,
            lab.marker_script(name),
        );
    }
    put(&sub, "a.txt", "a\n");
    put(
        &clone,
        "pkgs/x/.git",
        format!("gitdir: {}/.git\n", lab.repo.display()),
    );
    put(&clone, "pkgs/x/p.txt", "p\n");
    lab.hg(&clone, &["worktree", "add", "-q", "wt"]);
    put(
        &clone,
        ".gitmodules",
        "[submodule \"sub\"]\n\tpath = sub\n\turl = C:/nowhere\n\tupdate = !false\n",
    );
    put(&clone, "src/a.txt", "edit\n");
    lab.hg(&clone, &["init", "-q", "docs"]);
    put(&clone, "docs/notes.md", "edited inside a nested repo\n");
    let c = lab.commit(&chat, Some(&s), "x").expect("commit");
    let commit = c.commit.clone().expect("commit");
    let tree = lab.tree(&clone, &commit);
    assert!(
        tree.keys()
            .all(|k| !k.starts_with("sub/") && !k.starts_with("pkgs/") && !k.starts_with("wt/")),
        "{tree:?}"
    );
    assert!(tree.values().all(|(m, _)| m != "160000"), "a gitlink");
    assert!(tree.contains_key(".gitmodules"));
    assert_eq!(
        tree["docs/notes.md"].1,
        lab.blob_id(b"notes\n"),
        "Y4: the nested repo's tracked entry"
    );
    assert!(
        c.flags.contains(&TaskFlag::NestedRepoSkipped),
        "{:?}",
        c.flags
    );
    for p in ["sub", "pkgs/x", "wt", "docs"] {
        assert!(
            c.skipped
                .iter()
                .any(|x| x.path == p && x.reason == SkipKind::NestedRepo),
            "{p}: {:?}",
            c.skipped
        );
    }
    lab.no_marker();
}

/// T-P2.2-58: work-tree links are left out; a tracked folder replaced by a junction keeps its entries; hard links are skipped (G7, A10, K4, K6, M4, Y3, Y4).
#[test]
fn t58_links_in_commits() {
    let lab = Lab::new("t58");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    junction(&clone.join("outside"), &lab.victim);
    junction(&clone.join("co"), &lab.repo);
    junction(&clone.join("g"), &clone.join(".git"));
    junction(&clone.join("loop"), &clone);
    let copy = lab.base().join("srccopy");
    put(&copy, "a.txt", "through the junction\n");
    std::fs::remove_dir_all(clone.join("src")).expect("rm src");
    junction(&clone.join("src"), &copy);
    std::fs::hard_link(lab.victim.join(".ssh/id_rsa"), clone.join("hl")).expect("hard link");
    let dm = symlink_file(&clone.join("k"), &lab.victim.join(".ssh/id_rsa"))
        && symlink_dir(&clone.join("sdir"), &lab.victim);
    if !dm {
        skip(
            "T-P2.2-58 symlink rows",
            "symbolic links need Developer Mode",
        );
    }
    put(&clone, "f.txt", "f edited\n");
    let victim = snap(&lab.victim);
    let repo = snap(&lab.repo);
    let c = lab.commit(&chat, Some(&s), "x").expect("commit");
    let commit = c.commit.clone().expect("commit");
    let tree = lab.tree(&clone, &commit);
    for k in ["outside", "co", "g", "loop", "hl", "k", "sdir"] {
        assert!(
            tree.keys()
                .all(|p| p != k && !p.starts_with(&format!("{k}/"))),
            "{k} committed"
        );
    }
    assert_eq!(tree["f.txt"].1, lab.blob_id(b"f edited\n"));
    let base_a = lines(20).replacen("line 2\n", "line 2 changed\n", 1);
    assert_eq!(
        tree["src/a.txt"].1,
        lab.blob_id(base_a.as_bytes()),
        "Y4: src kept from S"
    );
    let key = lab.blob_id(b"PRIVATE-KEY-3c9e\n");
    assert!(
        !lab.has_object(&clone, &key),
        "the key's content is in the clone"
    );
    assert!(c.flags.contains(&TaskFlag::LinkSkipped), "{:?}", c.flags);
    assert!(
        c.skipped
            .iter()
            .any(|x| x.path == "hl" && x.reason == SkipKind::HardLink),
        "{:?}",
        c.skipped
    );
    for p in ["outside", "co", "g", "loop"] {
        assert!(
            c.skipped
                .iter()
                .any(|x| x.path == p && x.reason == SkipKind::Link),
            "{p}: {:?}",
            c.skipped
        );
    }
    same_snap(&victim, &snap(&lab.victim), "victim");
    same_snap(&repo, &snap(&lab.repo), "checkout");
    for j in ["outside", "co", "g", "loop", "src"] {
        let _ = std::fs::remove_dir(clone.join(j));
    }
}

/// T-P2.2-59 (b, d): a forged commit graph and a sparse-checkout file change nothing (Y12).
#[test]
fn t59_unowned_git_files() {
    let lab = Lab::new("t59");
    let _ = lab.r1();
    let (chat, rec, clone) = lab.ready();
    let s = rec.baseline_commit.clone().expect("baseline");
    put(
        &clone.join(".git/objects/info"),
        "commit-graph",
        [0xff_u8; 64],
    );
    put(&clone.join(".git/info"), "sparse-checkout", "/src/\n");
    put(&clone, "g.txt", "agent commit\n");
    lab.hg(&clone, &["-c", "core.commitGraph=false", "add", "g.txt"]);
    lab.hg(
        &clone,
        &[
            "-c",
            "core.commitGraph=false",
            "commit",
            "-q",
            "-m",
            "agent",
        ],
    );
    let c = lab.commit(&chat, Some(&s), "x").expect("commit");
    assert!(
        c.flags.contains(&TaskFlag::AgentCommitsFolded),
        "{:?}",
        c.flags
    );
    assert!(
        !c.flags.contains(&TaskFlag::HistoryRewritten),
        "{:?}",
        c.flags
    );
    assert!(clone.join("f.txt").exists(), "a sparse checkout applied");
}
