//! Secret and ignored files: T-i304-31 and 32.

use serde_json::json;

use crate::m::*;

/// What a row of 31 has before the task, what T1 writes and what the user has.
struct Case {
    path: &'static str,
    start: Option<&'static str>,
    ignored: bool,
    deleted: bool,
}

/// T1 against the user's version, which holds the mark, held on the secret file and on an ordinary one.
fn secret_world(label: &str, case: &Case, secret: &str) -> (W, String, Vec<BringBackChoice>) {
    let w = world_with(label, |lab| {
        if let Some(text) = case.start {
            lab.put(case.path, text);
        }
    });
    if case.ignored {
        put(&w.lab.repo, ".git/info/exclude", format!("{}\n", case.path));
    }
    let tip = w.next(T1, "done", |c| {
        put(c, case.path, "by svapna\n");
        put(c, "src/b.txt", b_task());
    });
    assert!(w.in_copy(&tip, case.path).is_some(), "T1 has {}", case.path);
    if case.deleted {
        rm(&w.co(case.path));
    } else {
        put(&w.lab.repo, case.path, format!("{secret}\n"));
    }
    put(&w.lab.repo, "src/b.txt", b_user());
    let h = held(w.press(&[]));
    assert_eq!(h.paths.len(), 2, "{h:?}");
    let choices = all(&h, Mine);
    (w, tip, choices)
}

/// T-i304-31: a kept secret or ignored file never reaches the copy, the backups or a record, and goes back to where this change started (K6).
fn t31_row(row: &str, case: &Case) {
    let secret = mark("secret");
    let (w, tip, choices) = secret_world(&format!("i31{row}"), case, &secret);
    let before = std::fs::read(w.co(case.path)).ok();
    let start = case.start.map(|t| w.lab.blob_id(t.as_bytes()));
    let o = w.press(&choices);
    is_brought(&o);
    assert_eq!(
        std::fs::read(w.co(case.path)).ok(),
        before,
        "{row}: untouched"
    );
    let base = w.is_kept(
        &tip,
        &[(case.path, start), ("src/b.txt", w.mine("src/b.txt"))],
    );
    let rec = w.last("broughtBack");
    let mut both = [case.path, "src/b.txt"];
    both.sort_unstable();
    assert_eq!(rec["kept"], json!(both), "{row}");
    assert_eq!(rec["keptHidden"], json!([case.path]), "{row}");
    let event = json!(o.event());
    assert_eq!(event["kept"], json!(both), "{row}");
    assert!(event.get("keptHidden").is_none(), "{row}");
    assert!(w.backed_up(case.path).is_none(), "{row}: no backup of it");
    w.no_leak(&secret, row);
    w.agree(&["src/b.txt"], row);
    let note = json!(o.events()[1])["text"]
        .as_str()
        .expect("text")
        .to_owned();
    assert_eq!(
        note,
        format!(
            "[svapna harness note, not from the user] When the last task's changes went into the user's folder, the user kept their own version of these files: \"src/b.txt\". Your copy now has their version. Read them before you rely on what you wrote there. The user kept their own version of these files, and you can't see it: \"{}\"{}. Don't create or change them again unless the user asks.",
            case.path,
            if case.deleted { " (deleted)" } else { "" }
        ),
        "{row}"
    );
    let next = w.next(T2, "done", |c| {
        put(c, "src/a.txt", a_task());
    });
    assert_eq!(
        w.recs("startCommit").pop().expect("T2")["startCommit"],
        json!(base)
    );
    let o = w.bring(svapna_agent::workspace::BringTrigger::Closed(T2));
    brought(&w, &o, &[T2], &["src/a.txt"], Some("main"), &next);
    assert_eq!(
        std::fs::read(w.co(case.path)).ok(),
        before,
        "{row}: after T2"
    );
}

const ENV: Case = Case {
    path: ".env",
    start: None,
    ignored: false,
    deleted: false,
};

rows! { t31_row:
    t31_a_env("a1", &ENV);
    t31_a_env_ignored("a2", &Case { ignored: true, ..ENV });
    t31_b_npmrc("b", &Case { path: ".npmrc", start: Some("start\n"), ..ENV });
    t31_c_npmrc_deleted("c", &Case { path: ".npmrc", start: Some("start\n"), deleted: true, ..ENV });
    t31_d_odd_case("d1", &Case { path: "certs/Server.PEM", ..ENV });
    t31_d_secret_folder("d2", &Case { path: ".ssh/config", ..ENV });
    t31_e_ignored_only("e", &Case { path: "conf/local.json", ignored: true, ..ENV });
}

/// T-i304-31 g: in a second bring-back the file goes back to the first one's version.
#[test]
fn t31_g_second_change() {
    let secret = mark("secret");
    let w = world_with("i31g", |lab| {
        lab.put(".npmrc", "start\n");
    });
    let first = w.next(T1, "done", |c| {
        put(c, ".npmrc", "by task one\n");
    });
    is_brought(&w.bring(svapna_agent::workspace::BringTrigger::Closed(T1)));
    let tip = w.next(T2, "done", |c| {
        put(c, ".npmrc", "by task two\n");
    });
    put(&w.lab.repo, ".npmrc", format!("{secret}\n"));
    let h = held(w.press(&[]));
    is_brought(&w.press(&all(&h, Mine)));
    w.is_kept(&tip, &[(".npmrc", Some(w.blob(&first, ".npmrc")))]);
    w.no_leak(&secret, "g");
}

/// T-i304-31 h: the ignore rules are the folder's own before anything is written, also when the change drops the rule.
#[test]
fn t31_h_rule_dropped_by_the_change() {
    let secret = mark("local");
    let w = world("i31h");
    put(&w.lab.repo, "build/conf.json", format!("{secret}\n"));
    let tip = w.next(T1, "done", |c| {
        put(c, ".gitignore", "*.log\n");
        put(c, "build/conf.json", "by svapna\n");
    });
    let h = held(w.press(&[]));
    assert_eq!(h.paths, s(&["build/conf.json"]));
    is_brought(&w.press(&all(&h, Mine)));
    assert_eq!(read(&w.co(".gitignore")), b"*.log\n");
    w.is_kept(&tip, &[("build/conf.json", None)]);
    w.no_leak(&secret, "h");
}

/// T-i304-31 i: a kept secret edited between the look and the press is asked again, and neither version is anywhere.
#[test]
fn t31_i_edited_meanwhile() {
    let (one, two) = (mark("first"), mark("second"));
    let (w, tip, choices) = secret_world("i31i", &ENV, &one);
    put(&w.lab.repo, ".env", format!("{two}\n"));
    let h = held(w.press(&choices));
    assert_eq!((h.reason, h.paths), (R::Clash, s(&[".env", "src/b.txt"])));
    w.no_leak(&one, "i, first");
    w.no_leak(&two, "i, second");
    w.copy_at(&tip, "i");
}

/// T-i304-32: when the press fails, at any step, the kept secret is nowhere (K6, R2).
fn t32_row(row: &str, hooks: &serde_json::Value) {
    let secret = mark("secret");
    let (w, tip, mut choices) = secret_world(&format!("i32{row}"), &ENV, &secret);
    choices[1].keep = Svapna;
    let before = w.work_snap();
    let spy = w.lab.spy(&json!({ "hooks": hooks }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let got = w.press_with(&env, &choices);
    assert!(
        !matches!(
            got,
            Ok(svapna_agent::workspace::BringOutcome::Brought { .. })
        ),
        "{row}: {got:?}"
    );
    assert_eq!(w.work_snap(), before, "{row}");
    w.copy_at(&tip, row);
    w.no_leak(&secret, row);
}

rows! { t32_row:
    t32_a_while_checking("a", &json!([{ "sub": "commit-tree", "real": false, "exit": 1 }]));
    t32_b_while_writing("b", &json!([{ "sub": "apply", "exit": 1 }]));
    t32_c_while_moving_the_copy(
        "c",
        &json!([{ "sub": "update-ref", "arg": "refs/heads/", "real": false, "exit": 1 }])
    );
}

/// T-i304-32 b: a secret replaced by svapna's is in the backup folder and nowhere else.
#[test]
fn t32_replaced_secret() {
    let secret = mark("secret");
    let (w, _, mut choices) = secret_world("i32r", &ENV, &secret);
    choices[0].keep = Svapna;
    is_brought(&w.press(&choices));
    assert_eq!(read(&w.co(".env")), b"by svapna\n");
    let leaks = w.leaks(&secret);
    assert_eq!(leaks.len(), 1, "{leaks:?}");
    assert!(
        leaks[0].contains("/backups/") && leaks[0].ends_with("/files/.env"),
        "{leaks:?}"
    );
}
