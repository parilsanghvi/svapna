//! Writing, repair, line endings, binaries, chat deletion and two chats on one checkout: T-P2.8-24 to 33, 37.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringOutcome, BringTrigger, Unbrought};
use svapna_protocol::BringBackHeldReason as R;

use crate::w::*;

/// T1 of 25 and 29: modifies `src/a.txt` and `src/b.txt`, adds `src/new/x.txt`, deletes `src/c.txt`.
fn four(c: &Path) {
    put(c, "src/a.txt", numbered("a", 10).replace("a3\n", "A3\n"));
    put(c, "src/b.txt", numbered("b", 10).replace("b2\n", "B2\n"));
    put(c, "src/new/x.txt", "new\n");
    std::fs::remove_file(c.join("src/c.txt")).expect("rm c");
}

const FOUR: [&str; 4] = ["src/a.txt", "src/b.txt", "src/c.txt", "src/new/x.txt"];

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

fn p(path: &Path) -> String {
    path.display().to_string()
}

/// No conflict markers or reject files anywhere in the checkout (N1).
fn no_markers(w: &W) {
    for (path, bytes) in w.work_snap() {
        let ext = Path::new(&path)
            .extension()
            .map(std::ffi::OsStr::to_ascii_lowercase);
        assert!(
            ext.as_deref().is_none_or(|e| e != "rej" && e != "orig"),
            "{path}"
        );
        assert!(
            !bytes.windows(7).any(|x| x == b"<<<<<<<"),
            "{path} holds a conflict marker"
        );
    }
}

fn backup_root(w: &W) -> std::path::PathBuf {
    svapna_store::layout::backups_dir(&w.lab.home)
}

/// T-P2.8-24: `bringBackStarted` is stored before the write, and an edit after the backup but before the write holds with `changedSince` and runs no apply (W1, N1).
#[test]
fn t24_start_record_and_restat() {
    let same_size = format!("{}\n", "x".repeat(numbered("b", 10).len() - 1));
    for (row, action) in [
        ("a", json!({ "append": "", "text": "b-user\n" })),
        ("b", json!({ "write": "", "text": same_size })),
    ] {
        let w = world(&format!("t24{row}"));
        w.task(T1, "done", |c| {
            put(c, "src/a.txt", "a task\n");
            put(c, "src/b.txt", "b task\n");
        });
        let mut action = action;
        let key = if row == "a" { "append" } else { "write" };
        action[key] = json!(p(&w.co("src/b.txt")));
        let spy = w.lab.spy(&json!({ "hooks": [{ "sub": "hash-object", "arg": "--path=src/b.txt", "after": [action] }] }));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let h = held(w.bring_with(&env, BringTrigger::Closed(T1)));
        assert_eq!(
            (h.reason, h.paths),
            (R::ChangedSince, s(&["src/b.txt"])),
            "{row}"
        );
        assert!(
            spy.calls().iter().all(|c| c["sub"] != "apply"),
            "{row}: no apply"
        );
        assert_eq!(
            read(&w.co("src/a.txt")),
            numbered("a", 10).as_bytes(),
            "{row}"
        );
        let types: Vec<String> = w
            .tasks()
            .iter()
            .filter_map(|r| r["type"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(
            &types[types.len() - 2..],
            ["bringBackStarted", "bringBackHeld"],
            "{row}"
        );
    }
    let w = world("t24c");
    w.task(T1, "done", |c| {
        put(c, "src/a.txt", "a task\n");
        put(c, "src/b.txt", "b task\n");
    });
    let seen = w.lab.base().join("tasks-at-apply.jsonl");
    let tasks = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let spy = w.lab.spy(
        &json!({ "hooks": [{ "sub": "apply", "before": [{ "copy": [p(&tasks), p(&seen)] }] }] }),
    );
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    assert!(matches!(
        w.bring_with(&env, BringTrigger::Closed(T1)),
        BringOutcome::Brought { .. }
    ));
    let last: Value = std::fs::read_to_string(&seen)
        .expect("tasks at apply")
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .next_back()
        .expect("a record");
    assert_eq!(last["type"], json!("bringBackStarted"));
    assert_eq!(last["taskIds"], json!([T1]));
    assert_eq!(last["paths"], json!(["src/a.txt", "src/b.txt"]));
}

/// T-P2.8-25: a failed or wrong apply puts every path back; a file holding neither image is saved first (W2, N1, Q2).
#[test]
fn t25_failed_apply_restores() {
    let rows = [
        ("a", json!({ "sub": "apply", "real": false, "exit": 1 })),
        ("b", json!({ "sub": "apply", "exit": 1 })),
        (
            "c",
            json!({ "sub": "apply", "after": [{ "append": "src/b.txt", "text": "!" }] }),
        ),
        (
            "d",
            json!({ "sub": "apply", "after": [{ "write": "src/c.txt", "text": "x\n" }] }),
        ),
    ];
    for (row, hook) in rows {
        let w = world(&format!("t25{row}"));
        w.task(T1, "done", four);
        let before = w.work_snap();
        let git = w.git_snap();
        let mut hook = hook;
        if let Some(after) = hook["after"].as_array_mut() {
            for a in after {
                for k in ["append", "write"] {
                    if let Some(rel) = a[k].as_str().map(str::to_owned) {
                        a[k] = json!(p(&w.co(&rel)));
                    }
                }
            }
        }
        let spy = w.lab.spy(&json!({ "hooks": [hook] }));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let h = held(w.bring_with(&env, BringTrigger::Closed(T1)));
        assert_eq!(
            (h.reason, h.paths.clone()),
            (R::ApplyFailed, s(&FOUR)),
            "{row}"
        );
        assert_eq!(w.work_snap(), before, "{row}: every path back");
        assert!(
            !w.co("src/new").exists(),
            "{row}: the folder made for the added file is gone"
        );
        no_markers(&w);
        same_snap(&git, &w.git_snap(), row);
        match row {
            "c" | "d" => {
                let saved = h.saved_to.clone().expect("Q2: savedTo");
                let rel = if row == "c" { "src/b.txt" } else { "src/c.txt" };
                let kept = read(&Path::new(&saved).join(rel));
                let want: &[u8] = if row == "c" { b"!" } else { b"x\n" };
                assert!(
                    kept.ends_with(want),
                    "{row}: the saved copy holds the bytes found"
                );
                assert_eq!(
                    w.recs("bringBackHeld").last().expect("held")["savedTo"],
                    json!(saved)
                );
            }
            _ => assert!(h.saved_to.is_none(), "{row}: {h:?}"),
        }
    }
}

/// T-P2.8-26: the user edits a touched file while the apply runs; the newest bytes are saved before the restore, never lost (W2, N1, Q2).
#[test]
fn t26_user_edit_during_apply() {
    for row in ["a", "b", "d"] {
        let w = world(&format!("t26{row}"));
        w.task(T1, "done", |c| {
            put(c, "src/a.txt", numbered("a", 10).replace("a3\n", "A3\n"));
            put(c, "src/b.txt", numbered("b", 10).replace("b2\n", "B2\n"));
        });
        let action = match row {
            "a" => json!({ "append": p(&w.co("src/a.txt")), "text": "user-late\n" }),
            "b" => json!({ "remove": p(&w.co("src/a.txt")) }),
            _ => json!({ "append": p(&w.co("src/c.txt")), "text": "user-c\n" }),
        };
        let spy = w
            .lab
            .spy(&json!({ "hooks": [{ "sub": "apply", "before": [action] }] }));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let o = w.bring_with(&env, BringTrigger::Closed(T1));
        if row == "d" {
            assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
            assert!(read(&w.co("src/c.txt")).ends_with(b"user-c\n"));
            continue;
        }
        let h = held(o);
        assert_eq!(h.reason, R::ApplyFailed, "{row}");
        assert_eq!(
            read(&w.co("src/b.txt")),
            numbered("b", 10).as_bytes(),
            "{row}"
        );
        no_markers(&w);
        if row == "a" {
            let mut user = numbered("a", 10);
            user.push_str("user-late\n");
            let in_place = read(&w.co("src/a.txt"));
            let saved = h
                .saved_to
                .as_ref()
                .map(|d| read(&Path::new(d).join("src/a.txt")));
            let kept = in_place == user.as_bytes()
                || saved
                    .as_ref()
                    .is_some_and(|b| String::from_utf8_lossy(b).contains("user-late"));
            assert!(
                kept,
                "the user's late edit is lost: in place {in_place:?}, saved {saved:?}"
            );
        }
    }
}

/// T-P2.8-27 a: a touched file locked by another process during the checks holds the task; nothing is written (G2, N1, Q12).
#[test]
fn t27_locked_file() {
    let w = world("t27");
    w.task(T1, "done", |c| {
        put(c, "src/a.txt", "a task\n");
        put(c, "src/b.txt", "b task\n");
    });
    let before = w.work_snap();
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(w.co("src/b.txt"))
        .expect("lock");
    let h = held(w.bring(BringTrigger::Closed(T1)));
    drop(lock);
    assert_eq!((h.reason, h.paths), (R::ChangedSince, s(&["src/b.txt"])));
    assert_eq!(w.work_snap(), before);
}

/// T-P2.8-28: backups older than 30 days are deleted, newer ones kept, a junction inside one is deleted as a link (W4).
#[test]
fn t28_backups_kept_30_days() {
    let w = world("t28");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("now")
        .as_millis();
    let day = 24 * 60 * 60 * 1000;
    let root = backup_root(&w);
    let old = root.join(format!("{}-abcd-old", now - 31 * day));
    let recent = root.join(format!("{}-abcd-new", now - 29 * day));
    put(&old, "files/src/a.txt", "old\n");
    put(&recent, "files/src/a.txt", "recent\n");
    junction(&old.join("link"), &w.out);
    let out = w.out_snap();
    workspace::sweep_backups(&w.lab.store);
    assert!(!old.exists(), "a 31-day-old backup is deleted");
    assert_eq!(read(&recent.join("files/src/a.txt")), b"recent\n");
    assert_eq!(w.out_snap(), out, "the junction was not followed");
}

/// Cuts `tasks.jsonl` back to before its last record (a crash between the write and `broughtBack`).
fn cut_last_task(w: &W) {
    let path = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let text = std::fs::read_to_string(&path).expect("tasks");
    let mut lines: Vec<&str> = text.lines().collect();
    let last: Value = serde_json::from_str(lines.pop().expect("a line")).expect("json");
    assert_eq!(last["type"], json!("broughtBack"));
    let mut out = lines.join("\n");
    out.push('\n');
    std::fs::write(&path, out).expect("cut");
}

/// T-P2.8-29 and 30: a write cut off by a crash is finished or put back at the next start, never left partial; repair runs once (W5, A-6, N1, Q2).
#[test]
fn t29_repair_crash_images() {
    type Image = fn(&W, &std::collections::BTreeMap<String, Vec<u8>>);
    let rows: [(&str, Image); 5] = [
        ("b-nothing-written", |w, pre| {
            for rel in ["src/a.txt", "src/b.txt", "src/c.txt"] {
                std::fs::write(w.co(rel), &pre[rel]).expect("put back");
            }
            std::fs::remove_dir_all(w.co("src/new")).expect("rm new");
        }),
        ("c-all-written", |_, _| {}),
        ("d-partial", |w, pre| {
            std::fs::write(w.co("src/b.txt"), &pre["src/b.txt"]).expect("b pre");
            std::fs::write(w.co("src/c.txt"), &pre["src/c.txt"]).expect("c pre");
            std::fs::remove_dir_all(w.co("src/new")).expect("rm new");
        }),
        ("g-torn", |w, _| {
            let full = read(&w.co("src/a.txt"));
            std::fs::write(w.co("src/a.txt"), &full[..full.len() / 2]).expect("torn");
        }),
        ("30-user-after-crash", |w, _| {
            let mut b = read(&w.co("src/a.txt"));
            b.extend_from_slice(b"user after crash\n");
            std::fs::write(w.co("src/a.txt"), b).expect("user edit");
        }),
    ];
    for (row, image) in rows {
        let w = world(&format!("t29{}", &row[..2]));
        let tip = w.task(T1, "done", four).expect("commit");
        let pre = w.work_snap();
        assert!(matches!(
            w.bring(BringTrigger::Closed(T1)),
            BringOutcome::Brought { .. }
        ));
        cut_last_task(&w);
        image(&w, &pre);
        let found = read(&w.co("src/a.txt"));
        let spy = w.lab.spy(&json!({}));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let o = workspace::repair_bring_back(&env, &w.lab.store, &w.chat).expect("repair");
        assert!(
            spy.calls().iter().all(|c| c["sub"] != "apply"),
            "{row}: repair never applies"
        );
        if row.starts_with('c') {
            brought(&w, &o, &[T1], &FOUR, Some("main"), &tip);
        } else {
            let h = held(o);
            assert_eq!(
                (h.reason, h.paths.clone()),
                (R::Interrupted, s(&FOUR)),
                "{row}"
            );
            assert_eq!(w.work_snap(), pre, "{row}: every path back as before");
            no_markers(&w);
            if row.starts_with('g') || row.starts_with('3') {
                let saved = h.saved_to.expect("Q2: savedTo");
                assert_eq!(
                    read(&Path::new(&saved).join("src/a.txt")),
                    found,
                    "{row}: the bytes found are saved"
                );
            } else {
                assert!(h.saved_to.is_none(), "{row}");
            }
        }
        let again =
            workspace::repair_bring_back(&w.lab.env, &w.lab.store, &w.chat).expect("repair");
        assert_eq!(again, BringOutcome::Nothing, "{row}: repair is idempotent");
        if !row.starts_with('c') {
            let o = w.bring(BringTrigger::Click);
            brought(&w, &o, &[T1], &FOUR, Some("main"), &tip);
        }
    }
}

/// T-P2.8-31: CRLF and other line-ending settings: each file is written as git itself would write it (A-7, W1, G2, Q5).
#[test]
fn t31_line_endings() {
    let rows: [(&str, fn(&Lab), &str, &str); 4] = [
        (
            "a",
            |lab| {
                lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
                lab.put("src/a.txt", numbered("a", 10).replace('\n', "\r\n"));
            },
            "src/a.txt",
            "src/n.txt",
        ),
        (
            "c",
            |lab| {
                lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
                lab.put(".gitattributes", "*.sh text eol=lf\n");
            },
            "src/a.txt",
            "run.sh",
        ),
        (
            "d",
            |lab| {
                lab.put("src/w.txt", "w1\r\nw2\r\n");
            },
            "src/w.txt",
            "src/n.txt",
        ),
        (
            "e",
            |lab| {
                lab.hg(&lab.repo, &["config", "core.autocrlf", "input"]);
            },
            "src/a.txt",
            "src/n.txt",
        ),
    ];
    for (row, setup, modified, added) in rows {
        let w = world_with(&format!("t31{row}"), setup);
        let tip = w
            .task(T1, "done", |c| {
                let now = String::from_utf8(read(&c.join(modified))).expect("utf8");
                put(c, modified, now.replacen('1', "ONE", 1));
                put(c, added, "n1\nn2\n");
            })
            .expect("commit");
        let o = w.bring(BringTrigger::Closed(T1));
        let mut paths = vec![modified, added];
        paths.sort_unstable();
        brought(&w, &o, &[T1], &paths, Some("main"), &tip);
        let crlf = |rel: &str| read(&w.co(rel)).windows(2).any(|x| x == b"\r\n");
        match row {
            "a" => assert!(crlf(modified) && crlf(added), "a: CRLF files"),
            "c" => assert!(!crlf(added), "c: run.sh stays LF"),
            "d" => assert!(crlf(modified), "d: committed CRLF kept"),
            _ => assert!(!crlf(added), "e: input writes LF"),
        }
        let numstat = w
            .lab
            .hg(&w.lab.repo, &["diff", "--numstat", "--", modified]);
        assert!(
            numstat.starts_with("1\t1\t"),
            "{row}: only the changed line differs: {numstat}"
        );
    }
    let w = world_with("t31f", |lab| {
        lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
        lab.put("src/m.txt", "m1\r\nm2\nm3\r\n");
    });
    let before = w.work_snap();
    let tip = w
        .task(T1, "done", |c| {
            let now = String::from_utf8(read(&c.join("src/m.txt"))).expect("utf8");
            put(c, "src/m.txt", now.replace("m2", "M2"));
        })
        .expect("commit");
    match w.bring(BringTrigger::Closed(T1)) {
        o @ BringOutcome::Brought { .. } => {
            brought(&w, &o, &[T1], &["src/m.txt"], Some("main"), &tip);
        }
        BringOutcome::Held(_) => assert_eq!(w.work_snap(), before, "f: held means nothing written"),
        BringOutcome::Nothing => panic!("f: nothing"),
    }
}

/// T-P2.8-32: binary files and exact whitespace arrive byte-exact, in LF and CRLF checkouts (A-7, B4).
#[test]
fn t32_binary_byte_exact() {
    for crlf in [false, true] {
        let w = world_with(&format!("t32{}", u8::from(crlf)), |lab| {
            if crlf {
                lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
            }
            lab.put("img/old.png", logo());
            lab.put("src/ws.txt", "x");
        });
        let big: Vec<u8> = (0..3 * 1024 * 1024_u32)
            .map(|i| match i % 97 {
                0 => 0,
                1 => b'\r',
                2 => b'\n',
                _ => u8::try_from(i % 251).unwrap_or(0),
            })
            .collect();
        let mut logo2 = logo();
        logo2[100] ^= 0xff;
        logo2.extend_from_slice(b"\r\n\0");
        w.task(T1, "done", |c| {
            put(c, "img/logo.png", &logo2);
            put(c, "bin/big.bin", &big);
            std::fs::remove_file(c.join("img/old.png")).expect("rm");
            put(c, "empty.bin", b"");
            put(c, ".gitattributes", "*.dat binary\n");
            put(c, "data.dat", "text-looking\r\nline\n");
            put(c, "src/ws.txt", "trailing   \nno newline at end");
        });
        let o = w.bring(BringTrigger::Closed(T1));
        assert!(
            matches!(o, BringOutcome::Brought { .. }),
            "crlf={crlf}: {o:?}"
        );
        for rel in ["img/logo.png", "bin/big.bin", "empty.bin", "data.dat"] {
            assert!(
                read(&w.co(rel)) == read(&w.clone.join(rel)),
                "crlf={crlf}: {rel} byte-exact"
            );
        }
        if !crlf {
            assert_eq!(read(&w.co("src/ws.txt")), b"trailing   \nno newline at end");
        }
        assert!(!w.co("img/old.png").exists());
    }
}

/// T-P2.8-33: a clone whose tasks were all brought back (by record) can go, even after the user threw the changes away; held, abandoned or uncommitted work keeps it (X1, A-8).
#[test]
fn t33_delete_counts_records() {
    let w = world("t33a");
    w.task(T1, "done", |c| {
        put(c, "src/a.txt", "one\n");
    });
    w.bring(BringTrigger::Closed(T1));
    w.task(T2, "done", |c| {
        put(c, "src/b.txt", "two\n");
    });
    w.bring(BringTrigger::Closed(T2));
    assert_eq!(
        workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat),
        Unbrought::Clear
    );
    w.lab.hg(&w.lab.repo, &["checkout", "--", "."]);
    assert_eq!(
        workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat),
        Unbrought::Clear,
        "b"
    );

    let w = world("t33d");
    put(&w.lab.repo, "src/a.txt", "user\n");
    let c1 = w.task(T1, "done", |c| {
        put(c, "src/a.txt", "one\n");
    });
    held(w.bring(BringTrigger::Closed(T1)));
    match workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat) {
        Unbrought::Kept { commits, .. } => assert_eq!(commits, vec![c1.expect("commit")]),
        other => panic!("d: {other:?}"),
    }

    let w = world("t33e");
    w.task(T1, "abandoned", |c| {
        put(c, "src/a.txt", "one\n");
    });
    assert!(matches!(
        workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat),
        Unbrought::Kept { .. }
    ));

    let w = world("t33f");
    let tip = w.task(T1, "done", |c| {
        put(c, "src/a.txt", "one\n");
    });
    w.bring(BringTrigger::Closed(T1));
    w.append(&json!({ "type": "task", "taskId": T2, "startCommit": tip }));
    put(&w.clone, "src/b.txt", "uncommitted\n");
    match workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat) {
        Unbrought::Kept { uncommitted, .. } => assert!(uncommitted),
        other => panic!("f: {other:?}"),
    }
}

/// T-P2.8-37: two chats bring back into one checkout at once; one at a time, the second holds when its preimage is gone, and the first's change stays (Q3, N1, W1).
#[test]
fn t37_two_chats_one_checkout() {
    let w = world("t37");
    let chat2 = w.lab.chat();
    let rec2 = w.lab.prepare(&chat2, &w.lab.repo);
    let clone2 = std::path::PathBuf::from(rec2.path.expect("clone 2"));
    let commit_in = |chat: &svapna_store::ChatId, clone: &Path, id: &str, text: String| -> String {
        put(clone, "src/a.txt", text);
        let r = workspace::commit_task(&w.lab.env, &w.lab.store, chat, None, id, "t", None)
            .expect("commit");
        for rec in [
            json!({ "type": "task", "taskId": id }),
            json!({ "type": "finished", "taskId": id, "closedAs": "done", "commit": r.commit }),
        ] {
            w.lab
                .store
                .append_task(chat, rec.as_object().expect("obj"))
                .expect("append");
        }
        r.commit.expect("commit")
    };
    commit_in(
        &w.chat,
        &w.clone,
        T1,
        numbered("a", 10).replace("a2\n", "A2\n"),
    );
    commit_in(
        &chat2,
        &clone2,
        T2,
        numbered("a", 10).replace("a9\n", "A9\n"),
    );
    let (env, store, chat1, chat2) = (&w.lab.env, &w.lab.store, &w.chat, &chat2);
    let (o1, o2) = std::thread::scope(|sc| {
        let one =
            sc.spawn(move || workspace::bring_back(env, store, chat1, BringTrigger::Closed(T1)));
        let two =
            sc.spawn(move || workspace::bring_back(env, store, chat2, BringTrigger::Closed(T2)));
        (
            one.join().expect("one").expect("bring 1"),
            two.join().expect("two").expect("bring 2"),
        )
    });
    let a = String::from_utf8(read(&w.co("src/a.txt"))).expect("utf8");
    let (won, lost) = match (&o1, &o2) {
        (BringOutcome::Brought { .. }, BringOutcome::Held(h)) => ("A2", h),
        (BringOutcome::Held(h), BringOutcome::Brought { .. }) => ("A9", h),
        other => panic!("one brought, one held: {other:?}"),
    };
    assert_eq!(lost.reason, R::ChangedSince);
    assert!(
        a.contains(won) && !a.contains(if won == "A2" { "A9" } else { "A2" }),
        "{a}"
    );
}
