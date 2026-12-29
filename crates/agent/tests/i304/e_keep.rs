//! Keep mine: T-i304-24 to 26, 29, 30 and 35.

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringOutcome, BringTrigger, Unbrought, WorkspaceError};
use svapna_protocol::WorkspaceState;

use crate::m::*;

const KEPT_FOUR: [&str; 4] = ["src/b.txt", "src/c.txt", "src/new.txt", "sub/d.txt"];

/// T-i304-24: the private copy takes the user's versions in one kept commit, and their files aren't touched (K1, K2).
#[test]
fn t24_kept() {
    let (w, tip, h) = mix("i24");
    let git = w.git_snap();
    let there = ["src/b.txt", "src/c.txt", "src/new.txt"];
    let before: Vec<_> = there
        .iter()
        .map(|p| (read(&w.co(p)), modified(&w.co(p))))
        .collect();
    let o = w.press(&all(&h, Mine));
    is_brought(&o);
    let after: Vec<_> = there
        .iter()
        .map(|p| (read(&w.co(p)), modified(&w.co(p))))
        .collect();
    assert_eq!(before, after, "K1: untouched");
    assert!(!w.co("sub/d.txt").exists());
    assert_eq!(read(&w.co("src/a.txt")), a_task().as_bytes());
    let mine: Vec<(&str, Option<String>)> = KEPT_FOUR.iter().map(|p| (*p, w.mine(p))).collect();
    w.is_kept(&tip, &mine);
    let rec = w.last("broughtBack");
    assert_eq!(rec["kept"], json!(KEPT_FOUR));
    assert_eq!(
        rec["paths"],
        json!(["README.md", "img/logo.png", "src/a.txt"])
    );
    assert_eq!(rec["hashes"]["src/a.txt"], json!(w.blob(&tip, "src/a.txt")));
    for field in ["replaced", "backupDir", "keptHidden", "nothingWritten"] {
        assert!(rec.get(field).is_none(), "{field}");
    }
    for (path, (bytes, _)) in there.iter().zip(&before) {
        assert_eq!(w.backed_up(path).as_ref(), Some(bytes), "{path}");
    }
    w.agree(&MIX, "24");
    same_snap(&git, &w.git_snap(), "24");
    let event = json!(o.event().expect("an event"));
    assert_eq!(event["kept"], json!(KEPT_FOUR));
    assert!(event.get("base").is_none());
    let events = o.events();
    assert_eq!(events.len(), 2, "the event and K7's note");
    let note = json!(events[1]);
    assert_eq!(
        (&note["kind"], &note["taskId"]),
        (&json!("kept"), &json!(T1))
    );
    assert_eq!(
        note["text"],
        json!(
            "[svapna harness note, not from the user] When the last task's changes went into the user's folder, the user kept their own version of these files: \"src/b.txt\", \"src/c.txt\", \"src/new.txt\", \"sub/d.txt\" (deleted). Your copy now has their version. Read them before you rely on what you wrote there."
        )
    );
}

/// T-i304-24 b to e: the kept blob is the user's file cleaned with the checkout's own settings.
fn t24_row(row: &str, user: &[u8]) {
    let label = format!("i24{row}");
    let w = if row == "d" {
        crlf_world(&label)
    } else {
        world(&label)
    };
    let tip = w.next(T1, "done", |c| {
        put(
            c,
            "src/a.txt",
            if row == "d" {
                crlf(&a_task())
            } else {
                a_task()
            },
        );
        put(c, "src/b.txt", b_task());
    });
    if row == "e" {
        w.lab.hg(&w.lab.repo, &["config", "core.autocrlf", "true"]);
    }
    put(&w.lab.repo, "src/a.txt", user);
    let h = held(w.press(&[]));
    is_brought(&w.press(&all(&h, Mine)));
    assert_eq!(read(&w.co("src/a.txt")), user, "{row}");
    let mine = w.mine("src/a.txt");
    let base = w.is_kept(&tip, &[("src/a.txt", mine)]);
    if matches!(row, "d" | "e") {
        let blob = w.lab.hg_out(
            &w.clone,
            &["cat-file", "blob", &format!("{base}:src/a.txt")],
        );
        assert!(!blob.stdout.contains(&b'\r'), "{row}: the blob is LF");
    }
    if row == "d" {
        assert_eq!(
            read(&w.clone.join("src/a.txt")),
            user,
            "d: CRLF in the copy"
        );
    }
}

rows! { t24_row:
    t24_b_empty("b", b"");
    t24_c_binary("c", b"\0\r\r\n\0 by the user");
    t24_d_crlf("d", b"a1\r\nby the user\r\n");
    t24_e_setting_changed_later("e", b"a1\r\nby the user\r\n");
}

/// T-i304-24 g to j: a kept file whose version the user's own repo already has, beside one it doesn't have; nothing of theirs is touched, object times included (K2, K3, N3).
fn t24_owned(row: &str) {
    let label = format!("i24{row}");
    let autocrlf = row == "j";
    let w = if autocrlf {
        crlf_world(&label)
    } else {
        world(&label)
    };
    let repo = w.lab.repo.clone();
    let eol = |text: String| if autocrlf { crlf(&text) } else { text };
    let tip = w.next(T1, "done", |c| {
        put(c, "src/b.txt", eol(b_task()));
        put(c, "src/new.txt", eol("new by svapna\n".to_owned()));
    });
    let user = [
        ("src/b.txt", eol(b_user())),
        ("src/new.txt", eol("new by the user\n".to_owned())),
    ];
    for (path, text) in &user {
        put(&repo, path, text);
    }
    w.lab.hg(&repo, &["add", "src/b.txt"]);
    if row != "g" {
        w.lab.hg(&repo, &["commit", "-q", "-m", "by the user"]);
    }
    if row == "i" {
        w.lab.hg(&repo, &["repack", "-a", "-d", "-q"]);
    }
    let mine: Vec<(&str, Option<String>)> = user.iter().map(|(p, _)| (*p, w.mine(p))).collect();
    let owned: Vec<bool> = mine
        .iter()
        .map(|(_, id)| {
            let id = id.as_deref().expect("a blob id");
            w.lab
                .hg_out(&repo, &["cat-file", "-e", id])
                .status
                .success()
        })
        .collect();
    assert_eq!(
        owned,
        [true, false],
        "{row}: which blobs the user's repo has"
    );
    let h = held(w.press(&[]));
    let (files, before) = (w.work_snap(), w.git_snap());
    let o = w.press(&all(&h, Mine));
    same_snap(&before, &w.git_snap(), row);
    is_brought(&o);
    assert_eq!(w.work_snap(), files, "{row}: the folder");
    let base = w.is_kept(&tip, &mine);
    for (path, text) in &user {
        let at = format!("{base}:{path}");
        let blob = w.lab.hg_out(&w.clone, &["cat-file", "blob", &at]);
        let clean = text.replace("\r\n", "\n");
        assert_eq!(blob.stdout, clean.as_bytes(), "{row}: {path}'s blob");
        assert_eq!(
            read(&w.clone.join(path)),
            text.as_bytes(),
            "{row}: {path} in the copy"
        );
    }
}

rows! { t24_owned:
    t24_g_staged("g");
    t24_h_committed("h");
    t24_i_packed("i");
    t24_j_committed_crlf("j");
}

/// T-i304-24 k: a project folder that is a linked worktree has its `.git` elsewhere, so it is held before any choice, and nothing of the user's repo changes (P2.8 G1, C1, N3).
#[test]
fn t24_k_linked_worktree() {
    let (w, git) = worktree_world("i24k");
    let tip = w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
    });
    put(&w.lab.repo, "src/b.txt", b_user());
    w.lab.hg(&w.lab.repo, &["add", "src/b.txt"]);
    w.lab
        .hg(&w.lab.repo, &["commit", "-q", "-m", "by the user"]);
    let choices = [BringBackChoice {
        path: "src/b.txt".to_owned(),
        keep: Mine,
        mine: w.mine("src/b.txt"),
        theirs: w.in_copy(&tip, "src/b.txt"),
    }];
    let (files, before) = (w.work_snap(), snap(&git));
    for list in [&[][..], &choices[..]] {
        let h = held(w.press(list));
        assert_eq!((h.reason, &h.clashes), (R::CheckoutNotReady, &None));
        assert_eq!(
            h.detail.as_deref(),
            Some("its .git folder is a link or points elsewhere")
        );
    }
    same_snap(&before, &snap(&git), "24k");
    assert_eq!(w.work_snap(), files);
    w.copy_at(&tip, "24k");
    w.no_backup_folder("24k");
}

/// T-i304-24 f: two kept and two replaced in one press.
#[test]
fn t24_f_both() {
    let (w, tip, h) = mix("i24f");
    let keep = |p: &str| {
        if matches!(p, "src/b.txt" | "sub/d.txt") {
            Mine
        } else {
            Svapna
        }
    };
    let new = read(&w.co("src/new.txt"));
    is_brought(&w.press(&picks(&h, keep)));
    let rec = w.last("broughtBack");
    assert_eq!(rec["kept"], json!(["src/b.txt", "sub/d.txt"]));
    assert_eq!(rec["replaced"], json!(["src/c.txt", "src/new.txt"]));
    w.is_kept(
        &tip,
        &[("src/b.txt", w.mine("src/b.txt")), ("sub/d.txt", None)],
    );
    w.agree(&MIX, "24f");
    assert_eq!(w.backed_up("src/new.txt"), Some(new));
    assert_eq!(read(&w.co("src/b.txt")), b_user().as_bytes());
    assert!(!w.co("src/c.txt").exists());
}

/// A world where `sub/d.txt` is the one clash, held; answers T1's commit and the choice Keep mine.
fn one(label: &str, user: &str) -> (W, String, Vec<BringBackChoice>) {
    let w = world(label);
    let tip = w.next(T1, "done", |c| {
        put(c, "sub/d.txt", "d by svapna\n");
        put(c, "src/a.txt", a_task());
    });
    put(&w.lab.repo, "sub/d.txt", user);
    let h = held(w.press(&[]));
    let choices = all(&h, Mine);
    (w, tip, choices)
}

/// T-i304-25: what an agent left in the private copy never runs, is never followed and is never committed (K3).
fn t25_row(row: &str) {
    let (w, tip, choices) = one(&format!("i25{row}"), "d by the user\n");
    let c = w.clone.clone();
    let run = format!(
        "sh -c 'echo ran >> \"{}\"'",
        p(&w.lab.hits()).replace('\\', "/")
    );
    match row {
        "a" => {
            for hook in crate::h::HOOKS {
                put(&c, &format!(".git/hooks/{hook}"), w.lab.marker_script(hook));
            }
            for key in ["core.fsmonitor", "filter.x.clean", "filter.x.smudge"] {
                w.lab.hg(&c, &["config", key, &run]);
            }
            put(&c, ".gitattributes", "* filter=x\n");
        }
        "b" => {
            std::fs::remove_dir_all(c.join("sub")).expect("rm sub");
            junction(&c.join("sub"), &w.out.join("sub"));
        }
        "c" => {
            rm(&c.join("sub/d.txt"));
            put(&c, "sub/d.txt/x.txt", "nested\n");
            w.lab.hg(&c.join("sub/d.txt"), &["init", "-q"]);
        }
        "d" => {
            put(&c, "left.txt", "left\n");
            w.lab.hg(&c, &["add", "left.txt"]);
        }
        _ => {
            for key in ["filter.y.clean", "filter.y.smudge"] {
                w.lab.hg(&w.lab.repo, &["config", key, &run]);
            }
        }
    }
    let out = w.out_snap();
    is_brought(&w.press(&choices));
    let base = w.kept_commit(&tip, &[("sub/d.txt", w.mine("sub/d.txt"))]);
    assert_eq!(read(&c.join("sub/d.txt")), b"d by the user\n", "{row}");
    assert!(
        !w.lab
            .hg_out(&c, &["config", "filter.x.clean"])
            .status
            .success()
    );
    w.lab.no_marker();
    assert_eq!(w.out_snap(), out, "{row}: outside");
    match row {
        "a" => rm(&c.join(".gitattributes")),
        "d" => rm(&c.join("left.txt")),
        _ => {}
    }
    w.copy_at(&base, row);
}

rows! { t25_row:
    t25_a_programs("a");
    t25_b_junction("b");
    t25_c_nested_repo("c");
    t25_d_staged("d");
    t25_e_checkout_driver("e");
}

/// T-i304-25 f: with the private copy's `.git` swapped for a junction nothing is done and the copy is damaged.
#[test]
fn t25_f_git_junction() {
    let (w, _, choices) = one("i25f", "d by the user\n");
    let away = w.lab.base().join("git-away");
    std::fs::rename(w.clone.join(".git"), &away).expect("move .git");
    junction(&w.clone.join(".git"), &away);
    let (before, git) = (w.work_snap(), snap(&away));
    let got = w.press_with(&w.lab.env, &choices);
    assert!(got.is_err(), "{got:?}");
    assert_eq!(w.work_snap(), before, "NOWRITE");
    same_snap(&git, &snap(&away), "the moved .git");
    assert_eq!(w.lab.record(&w.chat).state, WorkspaceState::Damaged);
}

/// T-i304-26: a link put in a kept file's place between the check and the read brings nothing from outside into the copy or svapna home (K3).
fn t26_row(row: &str) {
    let secret = mark("outside");
    let (w, tip, choices) = one(&format!("i26{row}"), "d by the user\n");
    let outside = put(&w.out, "sub/d.txt", format!("{secret}\n"));
    let d = w.co("sub/d.txt");
    if row == "b" {
        let probe = w.lab.base().join("probe");
        if !symlink_file(&probe, &outside) {
            skip(
                "T-i304-26 b",
                "no symlink privilege (Developer Mode or admin)",
            );
            return;
        }
    }
    let away = w.lab.base().join("sub-away");
    let actions = match row {
        "a" | "d" => json!([
            { "rename": [p(&w.co("sub")), p(&away)] },
            { "junction": [p(&w.co("sub")), p(&w.out.join("sub"))] },
        ]),
        "b" => json!([{ "remove": p(&d) }, { "symlink": [p(&d), p(&outside)] }]),
        _ => json!([{ "remove": p(&d) }, { "hardlink": [p(&d), p(&outside)] }]),
    };
    let hook = if row == "d" {
        json!({ "sub": "apply", "before": actions })
    } else {
        json!({ "sub": "hash-object", "arg": "--stdin-paths", "after": actions })
    };
    let chosen = w.mine("sub/d.txt");
    let (o, _) = w.press_hooked(&json!([hook]), &choices);
    assert_eq!(read(&outside), format!("{secret}\n").as_bytes(), "{row}");
    if row == "d" {
        is_brought(&o);
        w.is_kept(&tip, &[("sub/d.txt", chosen)]);
    } else {
        assert!(matches!(o, BringOutcome::Held(_)), "{row}: {o:?}");
        assert_eq!(read(&w.co("src/a.txt")), numbered("a", 10).as_bytes());
        w.copy_at(&tip, row);
        w.no_backup_folder(row);
    }
    w.no_leak(&secret, row);
}

rows! { t26_row:
    t26_a_junction("a");
    t26_b_symlink("b");
    t26_c_hard_link("c");
    t26_d_after_the_read("d");
}

fn state_after_keep(label: &str) -> (W, String, String) {
    let (w, tip, choices) = one(label, "d by the user\n");
    is_brought(&w.press(&choices));
    let base = w.is_kept(&tip, &[("sub/d.txt", w.mine("sub/d.txt"))]);
    (w, tip, base)
}

/// T-i304-28, the copy's part: after a keep, the next task starts at the base, a discard returns to it, and the chat can be deleted (K5, T6, X2).
#[test]
fn t28_next_task_starts_at_the_base() {
    let (w, _, base) = state_after_keep("i28");
    assert_eq!(
        workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat),
        Unbrought::Clear
    );
    let start = w.open(T2);
    assert_eq!(start, base);
    put(&w.clone, "src/b.txt", b_task());
    let r = workspace::commit_task(
        &w.lab.env,
        &w.lab.store,
        &w.chat,
        Some(&start),
        T2,
        "task",
        None,
    )
    .expect("commit");
    let changed: Vec<&str> = r.changed.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(changed, ["src/b.txt"]);
    assert!(r.flags.is_empty(), "{:?}", r.flags);
    let commit = r.commit.clone().expect("a commit");
    w.append(&json!({
        "type": "finished", "taskId": T2, "closedAs": "done", "by": "user",
        "startCommit": start, "commit": commit, "patchId": r.patch_id,
    }));
    let o = w.bring(BringTrigger::Closed(T2));
    brought(&w, &o, &[T2], &["src/b.txt"], Some("main"), &commit);
    assert_eq!(read(&w.co("sub/d.txt")), b"d by the user\n");

    let (w, _, base) = state_after_keep("i28b");
    let start = w.open(T2);
    put(&w.clone, "sub/d.txt", "d again\n");
    workspace::discard_task(&w.lab.env, &w.lab.store, &w.chat, Some(&start), None)
        .expect("discard");
    w.append(&json!({ "type": "discarded", "taskId": T2, "startCommit": start }));
    assert_eq!(read(&w.clone.join("sub/d.txt")), b"d by the user\n");
    w.copy_at(&base, "28b");
    assert_eq!(w.open(T3), base);
    assert_eq!(w.close(T3, "done", &base), base, "nothing changed");
    assert_eq!(w.open("0193a1b2-0000-7000-8000-000000000004"), base);
}

/// T-i304-29 a: a second keep of the same file gives a second base on the newer task's commit.
#[test]
fn t29_a_kept_twice() {
    let (w, _, base) = state_after_keep("i29a");
    let first = w.in_copy(&base, "sub/d.txt");
    let tip = w.next(T2, "done", |c| {
        put(c, "sub/d.txt", "d by task two\n");
    });
    put(&w.lab.repo, "sub/d.txt", "d by the user, again\n");
    let h = w.is_clash(
        &w.bring(BringTrigger::Closed(T2)),
        &[T2],
        &[("sub/d.txt", K::Changed)],
        1,
        0,
    );
    let start = w
        .recs("startCommit")
        .pop()
        .map(|r| r["startCommit"].clone());
    assert_eq!(start, Some(json!(base)), "the change starts at the base");
    assert_eq!(first, Some(w.lab.blob_id(b"d by the user\n")));
    is_brought(&w.press(&all(&h, Mine)));
    let second = w.is_kept(&tip, &[("sub/d.txt", w.mine("sub/d.txt"))]);
    assert_ne!(second, base);
    let tip = w.next(T3, "done", |c| {
        put(c, "src/b.txt", b_task());
    });
    assert_eq!(
        w.recs("startCommit").pop().expect("T3")["startCommit"],
        json!(second)
    );
    let o = w.bring(BringTrigger::Closed(T3));
    brought(&w, &o, &[T3], &["src/b.txt"], Some("main"), &tip);
    assert_eq!(read(&w.co("sub/d.txt")), b"d by the user, again\n");
}

/// T-i304-29 b, c: the newest of the task commits and bases counts, by order and not by time.
#[test]
fn t29_b_c_newest_by_order() {
    let (w, _, _) = state_after_keep("i29b");
    let tip = w.next(T2, "done", |c| {
        put(c, "sub/d.txt", "d by task two\n");
    });
    put(&w.lab.repo, "sub/d.txt", "d by the user, again\n");
    let h = held(w.bring(BringTrigger::Closed(T2)));
    is_brought(&w.press(&all(&h, Svapna)));
    assert!(w.last("broughtBack").get("base").is_none());
    assert_eq!(w.open(T3), tip, "b");

    let (w, _, base) = state_after_keep("i29c");
    let path = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let text = std::fs::read_to_string(&path).expect("tasks");
    let old: String = text
        .lines()
        .map(|l| {
            let mut v: Value = serde_json::from_str(l).expect("json");
            if v["type"] == json!("broughtBack") {
                v["at"] = json!("2020-01-01T00:00:00Z");
            }
            format!("{v}\n")
        })
        .collect();
    std::fs::write(&path, old).expect("rewrite");
    assert_eq!(w.open(T2), base, "c");
}

/// T-i304-29 d: a commit the agent made itself with the kept title and trailers is never a base.
#[test]
fn t29_d_forged() {
    let w = world("i29d");
    let tip = w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
        w.lab.hg(c, &["add", "-A"]);
        let message = format!(
            "svapna kept\n\nsvapna-kept: true\nsvapna-chat: {}",
            w.chat.as_str()
        );
        w.lab.hg(c, &["commit", "-q", "-m", &message]);
        put(c, "src/b.txt", b_task());
    });
    let o = w.bring(BringTrigger::Closed(T1));
    brought(
        &w,
        &o,
        &[T1],
        &["src/a.txt", "src/b.txt"],
        Some("main"),
        &tip,
    );
    assert_eq!(w.open(T2), tip);
}

/// T-i304-29 e: when every kept file turns out to be done there is no kept commit.
#[test]
fn t29_e_ignored_choices() {
    let (w, tip, choices) = one("i29e", "d by the user\n");
    put(&w.lab.repo, "sub/d.txt", "d by svapna\n");
    is_brought(&w.press(&choices));
    let rec = w.last("broughtBack");
    assert!(
        rec.get("base").is_none() && rec.get("kept").is_none(),
        "{rec:?}"
    );
    w.copy_at(&tip, "29e");
    assert_eq!(w.open(T2), tip);
}

/// T-i304-30: without its base the private copy is damaged and nothing goes on from it (K5, G4).
fn t30_row(row: &str) {
    let (w, _, base) = state_after_keep(&format!("i30{row}"));
    let start = w.open(T2);
    put(&w.clone, "src/b.txt", b_task());
    if row == "a" {
        remove_all(&w.clone.join(".git"));
        w.lab.hg(&w.clone, &["init", "-q"]);
    } else {
        let object = w
            .clone
            .join(".git/objects")
            .join(&base[..2])
            .join(&base[2..]);
        remove_all(&object);
    }
    let before = w.work_snap();
    let commit = workspace::commit_task(
        &w.lab.env,
        &w.lab.store,
        &w.chat,
        Some(&start),
        T2,
        "task",
        None,
    );
    assert!(
        matches!(commit, Err(WorkspaceError::Damaged { .. })),
        "{commit:?}"
    );
    assert_eq!(
        w.lab.record(&w.chat).state,
        WorkspaceState::Damaged,
        "{row}"
    );
    let discard = workspace::discard_task(&w.lab.env, &w.lab.store, &w.chat, Some(&start), None);
    assert!(discard.is_err(), "{row}: {discard:?}");
    let press = w.press_with(&w.lab.env, &[]);
    assert!(press.is_err(), "{row}: {press:?}");
    assert_eq!(w.work_snap(), before, "{row}: NOWRITE");
    let left = workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat);
    assert_ne!(left, Unbrought::Clear, "{row}: the folder is kept");
}

rows! { t30_row:
    t30_a_new_repo("a");
    t30_b_object_gone("b");
}

/// T-i304-35: with every file kept nothing is written, and the task still counts as brought back (K9, R3).
fn t35_row(row: &str) {
    let w = world(&format!("i35{row}"));
    let paths: &[&str] = if row == "c" {
        &[".env"]
    } else {
        &["src/b.txt", "src/new.txt"]
    };
    let tip = w.next(T1, "done", |c| {
        for p in paths {
            put(c, p, "by svapna\n");
        }
        if row == "b" {
            put(c, "README.md", "same\n");
        }
    });
    for p in paths {
        put(&w.lab.repo, p, "by the user\n");
    }
    if row == "b" {
        put(&w.lab.repo, "README.md", "same\n");
    }
    let before = w.work_snap();
    let h = held(w.bring(BringTrigger::Closed(T1)));
    let (o, spy) = w.press_hooked(&json!([]), &all(&h, Mine));
    is_brought(&o);
    assert_eq!(w.work_snap(), before, "{row}");
    assert_eq!(applies(&spy), 0, "{row}");
    assert_eq!(w.last("bringBackStarted")["paths"], json!([]), "{row}");
    let rec = w.last("broughtBack");
    assert_eq!(rec["nothingWritten"], json!(true), "{row}");
    assert_eq!(rec["kept"], json!(paths), "{row}");
    assert_eq!(json!(o.event())["nothingWritten"], json!(true), "{row}");
    let mine: Vec<(&str, Option<String>)> = paths
        .iter()
        .map(|p| (*p, w.mine(p).filter(|_| row != "c")))
        .collect();
    let base = w.is_kept(&tip, &mine);
    assert_eq!(w.press(&[]), BringOutcome::Nothing, "{row}");
    assert_eq!(
        workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat),
        Unbrought::Clear,
        "{row}"
    );
    assert_eq!(w.open(T2), base, "{row}");
    put(&w.clone, "src/a.txt", a_task());
    let tip = w.close(T2, "done", &base);
    let o = w.bring(BringTrigger::Closed(T2));
    brought(&w, &o, &[T2], &["src/a.txt"], Some("main"), &tip);
}

rows! { t35_row:
    t35_a_all_clash("a");
    t35_b_some_done("b");
    t35_c_only_secret("c");
}
