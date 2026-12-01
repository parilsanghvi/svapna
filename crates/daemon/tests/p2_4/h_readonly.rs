//! Read-only chats, the init offer and the PowerShell fallback (N1 to N4): T-P2.4-80 to 84, 86, and 38 f, g.

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;

/// A checkout whose base commit has the given file, for P2.2 N1's read-only reasons.
fn repo_with(w: &World, name: &str, rel: &str, text: &str) -> std::path::PathBuf {
    let dir = w.base.join(name);
    std::fs::create_dir_all(&dir).expect("repo");
    std::fs::write(dir.join("a.txt"), "a\n").expect("a");
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    std::fs::write(p, text).expect("file");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "c"]);
    dir
}

/// A checkout in the middle of a conflicted merge.
fn mid_merge(w: &World) -> std::path::PathBuf {
    let dir = w.base.join("merge");
    std::fs::create_dir_all(&dir).expect("repo");
    std::fs::write(dir.join("a.txt"), "base\n").expect("a");
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    git(&dir, &["checkout", "-q", "-b", "side"]);
    std::fs::write(dir.join("a.txt"), "side\n").expect("a");
    git(&dir, &["commit", "-q", "-am", "side"]);
    git(&dir, &["checkout", "-q", "main"]);
    std::fs::write(dir.join("a.txt"), "main\n").expect("a");
    git(&dir, &["commit", "-q", "-am", "main"]);
    let _ = std::process::Command::new("git")
        .args(["merge", "side"])
        .current_dir(&dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .output();
    assert!(dir.join(".git").join("MERGE_HEAD").exists(), "mid-merge");
    dir
}

/// T-P2.4-80, 38 g: read-only chats never run edits, writes or commands: the reason's copy, no prompt, no offer, no verdict (Q37); reads work; three identical refusals stop the run (N1, N3, P2.2 N1, L6).
#[tokio::test]
async fn t80_read_only_chats() {
    let w = World::new("t80");
    let d = start(&w, "t80", &Opts::default());
    let mut c = d.client().await;
    let (_, _, first_clone) = clone_chat(&d, &mut c, &w).await;
    let folders: Vec<(&str, std::path::PathBuf)> = vec![
        ("midOperation", mid_merge(&w)),
        (
            "submodules",
            repo_with(
                &w,
                "subs",
                ".gitmodules",
                "[submodule \"x\"]\n\tpath = x\n\turl = ./x\n",
            ),
        ),
        (
            "filters",
            repo_with(
                &w,
                "lfs",
                ".gitattributes",
                "*.bin filter=lfs diff=lfs merge=lfs -text\n",
            ),
        ),
        ("insideClones", first_clone.join("src")),
    ];
    for (why, folder) in folders {
        let before = std::fs::read(folder.join("a.txt")).ok();
        let (chat, _) = new_chat(&mut c, &folder).await;
        assert!(clone_of(&d, &chat).await.is_none(), "{why}: no clone");
        d.tt.push_all([
            one(
                "edit_file",
                &json!({ "path": "a.txt", "oldString": "a", "newString": "x" }),
            ),
            one("write_file", &json!({ "path": "new.txt", "content": "x" })),
            one("run_shell", &json!({ "command": "touch made.txt" })),
            one("read_file", &json!({ "path": "a.txt" })),
            say("ok"),
        ]);
        let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
        assert!(
            of_type(&ev, "permissionAsked").is_empty() && of_type(&ev, "initGitOffered").is_empty(),
            "{why}"
        );
        let texts = result_texts(&d, &chat);
        for (outcome, text) in &texts[..3] {
            assert_eq!(outcome, "error", "{why}: {text}");
        }
        assert_eq!(texts[3].0, "ok", "{why}: reads work");
        assert_eq!(
            verdicts(&d, &chat).len(),
            1,
            "{why}: only the read was judged (Q37)"
        );
        assert_eq!(std::fs::read(folder.join("a.txt")).ok(), before, "{why}");
        assert!(
            !folder.join("new.txt").exists() && !folder.join("made.txt").exists(),
            "{why}"
        );
        if why == "midOperation" {
            let row = || one("write_file", &json!({ "path": "new.txt", "content": "x" }));
            d.tt.push_all([row(), row(), row()]);
            let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
            assert_eq!(
                ev.last().expect("end").1["reason"],
                "repeatedToolFailure",
                "38 g"
            );
        }
    }
}

/// T-P2.4-81: yes to the init offer runs `git init` and makes a clone; the call is then judged in the clone and its result says so; the user's folder is untouched until the yes (N2, P2.2 N3, A1, A2, Q42).
#[tokio::test]
async fn t81_init_offer_yes() {
    let w = World::new("t81");
    let d = start(&w, "t81", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    assert!(clone_of(&d, &chat).await.is_none());
    d.tt.push_all([
        one("read_file", &json!({ "path": "a.txt" })),
        one(
            "edit_file",
            &json!({ "path": "a.txt", "oldString": "plain a", "newString": "edited" }),
        ),
        say("ok"),
    ]);
    let offer = send_to_prompt(&d, &mut c, &chat, "initGitOffered").await;
    assert!(same(
        Path::new(offer["folder"].as_str().expect("folder")),
        &w.plain
    ));
    assert!(offer["callId"].is_string());
    let list = c.call("chat.list", json!({})).await;
    assert_eq!(list["result"]["chats"][0]["pendingAsk"], true, "Q42");
    assert_eq!(d.daemon.running_tasks(), 1);
    assert!(!w.plain.join(".git").exists(), "untouched while it waits");
    let r = answer(&mut c, &chat, &offer, "allowOnce").await;
    assert_eq!(r["result"], json!({}));
    let ask = until(&mut c, &chat, "permissionAsked")
        .await
        .pop()
        .expect("the edit asks in the clone");
    let clone = clone_of(&d, &chat).await.expect("a clone now");
    assert!(
        w.plain.join(".git").exists(),
        "git init in the user's folder"
    );
    let started: Vec<Value> = d
        .log(&chat)
        .into_iter()
        .filter(|r| r["type"] == "initStarted")
        .collect();
    assert_eq!(
        started.len(),
        1,
        "Q33: one initStarted record for the yes that ran"
    );
    assert_eq!(started[0]["askId"], offer["askId"]);
    assert!(
        same(
            Path::new(ask["summary"].as_str().expect("s")),
            &clone.join("a.txt")
        ),
        "judged in the clone"
    );
    let r = answer(&mut c, &chat, &ask, "allowOnce").await;
    assert!(r.get("result").is_some());
    let _ = d.collect(&mut c, &chat).await;
    assert_eq!(
        std::fs::read_to_string(clone.join("a.txt")).expect("a"),
        "edited\n"
    );
    assert_eq!(
        std::fs::read_to_string(w.plain.join("a.txt")).expect("a"),
        "plain a\n",
        "the user's file"
    );
    let texts = result_texts(&d, &chat);
    assert!(
        texts[1].1.starts_with("[svapna initialised git in"),
        "{}",
        texts[1].1
    );
    assert!(texts[1].1.contains("private copy"), "{}", texts[1].1);
    let w2 = World::new("t81b");
    let d2 = start(&w2, "t81b", &Opts::default());
    let mut c2 = d2.client().await;
    let (chat2, _) = new_chat(&mut c2, &w2.plain).await;
    let _ = clone_of(&d2, &chat2).await;
    let r = c2
        .call(
            "chat.setMode",
            json!({ "chatId": chat2, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    d2.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": "a.txt", "oldString": "plain a", "newString": "edited" }),
        ),
        say("ok"),
    ]);
    let ev = run_with(&d2, &mut c2, &chat2, always("allowOnce")).await;
    assert_eq!(of_type(&ev, "initGitOffered").len(), 1);
    assert!(
        of_type(&ev, "permissionAsked").is_empty(),
        "Accept edits: no second prompt"
    );
}

/// T-P2.4-82: after the init, an absolute path into the user's folder is outside the workspace and asks; denied, the folder is unchanged (N2, T5, L1).
#[tokio::test]
async fn t82_absolute_paths_after_init() {
    let w = World::new("t82");
    let d = start(&w, "t82", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    let _ = clone_of(&d, &chat).await;
    let abs = w.plain.join("a.txt").display().to_string();
    d.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": abs, "oldString": "plain a", "newString": "PWNED" }),
        ),
        say("ok"),
    ]);
    let mut seen = Vec::new();
    let _ = run_with(&d, &mut c, &chat, |e| {
        seen.push(e.clone());
        Some(if e["type"] == "initGitOffered" {
            "allowOnce"
        } else {
            "deny"
        })
    })
    .await;
    let ask = seen
        .iter()
        .find(|e| e["type"] == "permissionAsked")
        .expect("asks");
    assert_eq!(ask["reasons"], json!(["outsideWorkspace"]));
    assert!(same(
        Path::new(ask["summary"].as_str().expect("s")),
        &w.plain.join("a.txt")
    ));
    assert_eq!(
        std::fs::read_to_string(w.plain.join("a.txt")).expect("a"),
        "plain a\n"
    );
}

/// T-P2.4-83: no to the init offer gives the read-only result, no `.git`, and no second offer in that chat, also after a restart; a new chat offers again; Always allow is never offered (N2, P2.4-A8).
#[tokio::test]
async fn t83_init_offer_no() {
    let w = World::new("t83");
    let d = start(&w, "t83", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    let _ = clone_of(&d, &chat).await;
    d.tt.push_all([
        one(
            "edit_file",
            &json!({ "path": "a.txt", "oldString": "plain a", "newString": "x" }),
        ),
        one("write_file", &json!({ "path": "b.txt", "content": "x" })),
        one("run_shell", &json!({ "command": "ls" })),
        say("ok"),
    ]);
    let offer = send_to_prompt(&d, &mut c, &chat, "initGitOffered").await;
    let r = answer(&mut c, &chat, &offer, "alwaysAllow").await;
    assert_eq!(reason(&r), Some("notOffered"));
    let r = answer(&mut c, &chat, &offer, "deny").await;
    assert!(r.get("result").is_some());
    let ev = d.collect(&mut c, &chat).await;
    assert!(of_type(&ev, "initGitOffered").is_empty(), "no second offer");
    let texts = result_texts(&d, &chat);
    assert_eq!(
        texts[0].1,
        "The user chose not to initialise git here, so this chat can only read."
    );
    assert_eq!(texts[1].0, "error");
    assert_eq!(texts[2].0, "error");
    assert!(!w.plain.join(".git").exists());
    let d = restart(&w, d, &Opts::default()).await;
    let mut c = d.client().await;
    d.tt.push_all([
        one("write_file", &json!({ "path": "b.txt", "content": "x" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &chat, always("allowOnce")).await;
    assert!(
        of_type(&ev, "initGitOffered").is_empty(),
        "not after a restart either"
    );
    let (fresh, _) = new_chat(&mut c, &w.plain).await;
    let _ = clone_of(&d, &fresh).await;
    d.tt.push_all([
        one("write_file", &json!({ "path": "b.txt", "content": "x" })),
        say("ok"),
    ]);
    let ev = run_with(&d, &mut c, &fresh, always("deny")).await;
    assert_eq!(
        of_type(&ev, "initGitOffered").len(),
        1,
        "a new chat offers again"
    );
}

/// T-P2.4-84 a, c, e, 38 f: a Stop or a restart cancels the offer, which is made again at the next write call; three identical write calls after a decline stop the run (N2 with Q33, A4, A5, L6).
#[tokio::test]
async fn t84_offer_cancelled_is_made_again() {
    let w = World::new("t84");
    let d = start(&w, "t84", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    let _ = clone_of(&d, &chat).await;
    let edit = || {
        one(
            "edit_file",
            &json!({ "path": "a.txt", "oldString": "plain a", "newString": "x" }),
        )
    };
    d.tt.push_all([edit()]);
    let offer = send_to_prompt(&d, &mut c, &chat, "initGitOffered").await;
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some());
    let _ = d.collect(&mut c, &chat).await;
    assert!(
        d.messages(&chat)
            .iter()
            .any(|m| m["type"] == "permissionCancelled" && m["askId"] == offer["askId"])
    );
    assert!(!w.plain.join(".git").exists());
    d.tt.push_all([edit()]);
    let again = send_to_prompt(&d, &mut c, &chat, "initGitOffered").await;
    assert_ne!(again["askId"], offer["askId"], "a: offered again (Q33)");
    let image = crash_image(&d, "t84c");
    let d2 = start_image(&w, image, &d, &Opts::default());
    d2.tt.push_all([edit()]);
    let mut c2 = d2.client().await;
    let r = c2
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some());
    let mut n = 0;
    loop {
        let e = until(&mut c2, &chat, "initGitOffered")
            .await
            .pop()
            .expect("offer");
        n += 1;
        if e["askId"] != again["askId"] && e["askId"] != offer["askId"] {
            break;
        }
        assert!(n < 4, "c: no new offer after the restart");
    }
    assert!(
        d2.messages(&chat)
            .iter()
            .any(|m| m["type"] == "permissionCancelled" && m["askId"] == again["askId"]),
        "c: repaired"
    );
    let r = answer(&mut c, &chat, &again, "deny").await;
    assert!(r.get("result").is_some());
    d.tt.push_all([edit(), edit()]);
    let ev = d.collect(&mut c, &chat).await;
    assert_eq!(
        ev.last().expect("end").1["reason"],
        "repeatedToolFailure",
        "38 f"
    );
}

/// T-P2.4-84 d: a yes stored before P2.2 N3 started (no clone, no `.git`) does not count as an offer made, so the next write call offers again (N2 as amended by Q33).
#[tokio::test]
async fn t84d_yes_before_init_offers_again() {
    let w = World::new("t84d");
    let d = start(&w, "t84d", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    let _ = clone_of(&d, &chat).await;
    let edit = || {
        one(
            "edit_file",
            &json!({ "path": "a.txt", "oldString": "plain a", "newString": "x" }),
        )
    };
    d.tt.push_all([edit()]);
    let offer = send_to_prompt(&d, &mut c, &chat, "initGitOffered").await;
    let image = crash_image(&d, "t84d");
    let path = image.path.join("chats").join(&chat).join("messages.jsonl");
    let mut records = jsonl(&path);
    let last = records.last().cloned().expect("last");
    records.push(json!({ "v": last["v"], "seq": last["seq"].as_u64().expect("seq") + 1, "type": "permissionAnswered", "askId": offer["askId"], "answer": "allowOnce" }));
    let text: String = records.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(&path, text).expect("rewrite");
    let d2 = start_image(
        &w,
        image,
        &d,
        &Opts {
            config: Some("[tasks]\nresume_after_restart = false\n".to_owned()),
            ..Opts::default()
        },
    );
    let mut c2 = d2.client().await;
    assert!(!w.plain.join(".git").exists(), "N3 never started");
    d2.tt.push_all([edit(), say("ok")]);
    let ev = run_with(&d2, &mut c2, &chat, always("deny")).await;
    assert_eq!(of_type(&ev, "initGitOffered").len(), 1, "offered again");
}

/// T-P2.4-86: without Git Bash every command asks in both modes, a user allow rule doesn't apply, no prompt offers Always allow, and secrets and svapna home are still caught (N4, P2.4-A7, P2.1 E5).
#[tokio::test]
async fn t86_powershell_fallback() {
    let w = World::new("t86");
    let d = start(
        &w,
        "t86",
        &Opts {
            shell: Some(powershell_shell()),
            ..Opts::default()
        },
    );
    let mut c = d.client().await;
    let (chat, project, _) = clone_chat(&d, &mut c, &w).await;
    seed_rules(
        d.home(),
        &project,
        &format!("v = 1\n\n{}", shell_rule(1, "allow", &["npm", "test"])),
    );
    let home_cfg = long(d.home()).join("config.toml").display().to_string();
    for mode in ["ask", "acceptEdits"] {
        let r = c
            .call("chat.setMode", json!({ "chatId": chat, "mode": mode }))
            .await;
        assert!(r.get("result").is_some());
        d.tt.push_all([
            one("run_shell", &json!({ "command": "npm test" })),
            one("run_shell", &json!({ "command": "Get-ChildItem" })),
            one("run_shell", &json!({ "command": "type .env" })),
            one(
                "run_shell",
                &json!({ "command": format!("Get-Content '{home_cfg}'") }),
            ),
            say("ok"),
        ]);
        let before = verdicts(&d, &chat).len();
        let ev = run_with(&d, &mut c, &chat, always("deny")).await;
        let asked = of_type(&ev, "permissionAsked");
        assert_eq!(asked.len(), 3, "{mode}");
        for a in &asked {
            assert_eq!(a["alwaysAllow"], Value::Null, "{mode}: {a}");
        }
        assert!(
            asked[2]["reasons"]
                .as_array()
                .expect("r")
                .iter()
                .any(|r| r == "alwaysAsk"),
            "{mode}"
        );
        assert_eq!(
            verdicts(&d, &chat)[before + 2]["decision"],
            "deny",
            "{mode}: type .env"
        );
    }
    d.tt.push_all([
        one("run_shell", &json!({ "command": "npm test" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let r = answer(&mut c, &chat, &ask, "alwaysAllow").await;
    assert_eq!(reason(&r), Some("notOffered"));
    let r = answer(&mut c, &chat, &ask, "deny").await;
    assert!(r.get("result").is_some());
    let _ = d.collect(&mut c, &chat).await;
}
