//! Bringing a task back (B1) and keeping tasks apart (M1, M5): T-P2.5-46 to 48.

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

/// Fetches the clone's branch into the checkout as `refs/tmp/task` (P2.2 K5's first route).
fn fetch_into(repo: &Path, clone: &Path) {
    let r = branch_ref(clone);
    git(
        repo,
        &[
            "fetch",
            "-q",
            &clone.display().to_string(),
            &format!("{r}:refs/tmp/task"),
        ],
    );
}

/// T-P2.5-46: task commits cherry-pick cleanly onto the checkout's branch, in order, when Paril's changes since are elsewhere or are his copied-in changes committed with the same content (B1, P2.5-A1, P2.2 K5).
#[tokio::test]
async fn t46_cherry_pick_clean() {
    // a: two task commits on an unchanged checkout.
    let w = world("t46a");
    let d = start(&w, "p25-t46a", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[
        ed("src/a.txt", "a2", "A2"),
        wr("src/n.txt", "n\n"),
        finish("one"),
    ]));
    let _ = go(&d, &mut c, &chat).await;
    let x1 = tip(&clone);
    d.tt.push(calls(&[ed("src/a.txt", "a3", "A3"), finish("two")]));
    let _ = go(&d, &mut c, &chat).await;
    let x2 = tip(&clone);
    // b: Paril commits an unrelated change after the chat started.
    std::fs::write(w.repo.join("src").join("b.txt"), "b1\nB2-paril\n").expect("b");
    git(&w.repo, &["commit", "-q", "-am", "paril"]);
    fetch_into(&w.repo, &clone);
    git(&w.repo, &["cherry-pick", &x1, &x2]);
    for f in ["src/a.txt", "src/n.txt"] {
        assert_eq!(
            std::fs::read(w.repo.join(f)).expect("checkout"),
            std::fs::read(clone.join(f)).expect("clone"),
            "{f}"
        );
    }
    let log = gout(
        &w.repo,
        &[
            "log",
            "-2",
            "--format=%(trailers:key=svapna-task,valueonly)",
        ],
    );
    assert_eq!(
        log.lines().filter(|l| !l.trim().is_empty()).count(),
        2,
        "{log}"
    );
    // c: R+U, Paril commits his copied-in changes with the same content.
    let w = world("t46c");
    user_changes(&w);
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[
        ed("src/a.txt", "a2", "A2"),
        ed("notes.txt", "user notes", "user notes, edited"),
        finish("c"),
    ]));
    let _ = go(&d, &mut c, &chat).await;
    let x = tip(&clone);
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "paril's own changes"]);
    fetch_into(&w.repo, &clone);
    git(&w.repo, &["cherry-pick", &x]);
    assert_eq!(
        std::fs::read_to_string(w.repo.join("notes.txt")).expect("n"),
        "user notes, edited\n"
    );
}

/// T-P2.5-47 a, b: the cherry-pick stops when Paril has uncommitted changes in a file the task touched (the plain-patch route then applies), or committed different edits to the same lines; the README gives both routes (B1, R3-3).
#[tokio::test]
async fn t47_cherry_pick_stops() {
    let w = world("t47");
    let d = start(&w, "p25-t47", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[
        ed("src/main.rs", "line 15\n", "LINE 15\n"),
        finish("x"),
    ]));
    let _ = go(&d, &mut c, &chat).await;
    let x = tip(&clone);
    // a: an uncommitted change in the same file, far from the task's line.
    std::fs::write(
        w.repo.join("src").join("main.rs"),
        lines(20).replacen("line 1\n", "LINE 1 paril\n", 1),
    )
    .expect("w");
    fetch_into(&w.repo, &clone);
    assert!(
        gtry(&w.repo, &["cherry-pick", &x]).is_none(),
        "the cherry-pick stops"
    );
    let _ = gtry(&w.repo, &["cherry-pick", "--abort"]);
    let patch = std::process::Command::new("git")
        .args(["show", "--binary", "--format=", &x])
        .current_dir(&clone)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .output()
        .expect("show");
    let pfile = w.base.join("task.patch");
    std::fs::write(&pfile, &patch.stdout).expect("patch");
    git(&w.repo, &["apply", &pfile.display().to_string()]);
    let now = std::fs::read_to_string(w.repo.join("src").join("main.rs")).expect("r");
    assert!(
        now.contains("LINE 1 paril") && now.contains("LINE 15"),
        "{now}"
    );
    // b: different committed edits to the same line.
    git(&w.repo, &["checkout", "-q", "--", "."]);
    std::fs::write(
        w.repo.join("src").join("main.rs"),
        lines(20).replacen("line 15\n", "line fifteen\n", 1),
    )
    .expect("w");
    git(&w.repo, &["commit", "-q", "-am", "paril"]);
    assert!(
        gtry(&w.repo, &["cherry-pick", &x]).is_none(),
        "a conflict stops it"
    );
    let _ = gtry(&w.repo, &["cherry-pick", "--abort"]);
    // c [R]: the README gives both routes.
    let readme = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("README.md"),
    )
    .expect("readme");
    assert!(
        readme.contains("cherry-pick") && readme.contains("git apply"),
        "R3-3"
    );
}

/// T-P2.5-48: one task's edits never reach another task's commit: after Mark done, after a Discard, folded agent commits, two chats on one repo, a task with no change after a close (M1, M5, O1, X4, P2.5-A10).
#[tokio::test]
async fn t48_tasks_apart() {
    let w = world("t48");
    let d = start(&w, "p25-t48", &Opts::default());
    let mut c = d.client().await;
    let git_c = "git -c user.name=t -c user.email=t@example.invalid";
    // a: Mark done, then the next task's commit holds only its own file.
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[wr("a.txt", "a")]), say("x"), say("y")]);
    let _ = go(&d, &mut c, &chat).await;
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    let x1 = r["result"]["commit"].as_str().expect("x1").to_owned();
    d.tt.push(calls(&[wr("b.txt", "b"), finish("b")]));
    let _ = go(&d, &mut c, &chat).await;
    let x2 = tip(&clone);
    assert_eq!(parents(&clone, &x2), [x1]);
    assert_eq!(changed(&clone, &x2), set(&[("b.txt", "added")]), "a");
    // b: Discard, then the next task's commit holds only its own file.
    d.tt.push_all([calls(&[wr("c.txt", "c")]), say("x"), say("y")]);
    let _ = go(&d, &mut c, &chat).await;
    let (r, _) = act_read(&mut c, "discard", &chat).await;
    assert!(r.get("result").is_some());
    d.tt.push(calls(&[wr("d.txt", "d"), finish("d")]));
    let _ = go(&d, &mut c, &chat).await;
    let x3 = tip(&clone);
    assert_eq!(parents(&clone, &x3), [x2]);
    assert_eq!(changed(&clone, &x3), set(&[("d.txt", "added")]), "b");
    assert!(!clone.join("c.txt").exists());
    // d: two agent commits fold into the one task commit.
    d.tt.push_all([
        calls(&[wr("e.txt", "e")]),
        calls(&[sh(&format!("{git_c} add -A && {git_c} commit -qm e1"))]),
        calls(&[wr("f.txt", "f")]),
        calls(&[sh(&format!("{git_c} add -A && {git_c} commit -qm f1"))]),
        fin("ef"),
    ]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    let (rec, x4) = closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("e.txt", "added"), ("f.txt", "added")],
    );
    assert_eq!(
        parents(&clone, &x4.expect("x4")),
        std::slice::from_ref(&x3),
        "A10: one commit on S"
    );
    assert!(
        rec["flags"]
            .as_array()
            .is_some_and(|f| f.contains(&json!("agentCommitsFolded"))),
        "A10: {rec}"
    );
    // f: Close task with edits, then a task with no change makes no commit.
    d.tt.push_all([calls(&[wr("g.txt", "g")]), say("x"), say("y")]);
    let _ = go(&d, &mut c, &chat).await;
    let (r, _) = act_read(&mut c, "close", &chat).await;
    let x5 = r["result"]["commit"].as_str().expect("x5").to_owned();
    d.tt.push(fin("nothing"));
    let _ = go(&d, &mut c, &chat).await;
    assert_eq!(tip(&clone), x5, "f: no commit for the no-change task");
    // Each task id is in at most one commit's trailer.
    let all = gout(
        &clone,
        &[
            "log",
            "--format=%(trailers:key=svapna-task,valueonly)",
            &branch_ref(&clone),
        ],
    );
    let ids: Vec<&str> = all.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut dedup = ids.clone();
    dedup.sort_unstable();
    dedup.dedup();
    assert_eq!(ids.len(), dedup.len(), "{ids:?}");
    // e: two chats on one repo, each with its own commit.
    let (c1, _, k1) = clone_chat(&d, &mut c, &w).await;
    let (c2, _, k2) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[ed("src/a.txt", "a2", "ONE"), finish("one")]));
    let _ = go(&d, &mut c, &c1).await;
    d.tt.push(calls(&[ed("src/a.txt", "a2", "TWO"), finish("two")]));
    let _ = go(&d, &mut c, &c2).await;
    assert_ne!(k1, k2);
    assert_eq!(commits_after(&k1, &baseline(&d, &c1)).len(), 1);
    assert_eq!(commits_after(&k2, &baseline(&d, &c2)).len(), 1);
    assert!(
        std::fs::read_to_string(k1.join("src").join("a.txt"))
            .expect("1")
            .contains("ONE")
    );
    assert!(
        std::fs::read_to_string(k2.join("src").join("a.txt"))
            .expect("2")
            .contains("TWO")
    );
}
