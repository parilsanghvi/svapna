//! The sidebar's wire fields: `title`, `lastActivityAt` and `projectPath` on `chat.list` and `chat.get`, `lastActivityAt` and `title` on `chat.stateChanged` (P1.6 sidebar T1 to T3, Wire): T-P1.6-205 to 208, 223.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::fixture::git;
use crate::h6::*;

// The store writes `YYYY-MM-DDTHH:MM:SS.mmmZ`, so same-format strings order as times.
fn is_utc(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 24
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'.'
        && b[23] == b'Z'
        && b.iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7 | 10 | 13 | 16 | 19 | 23) || c.is_ascii_digit())
}

fn listed(list: &Value, chat: &str) -> Value {
    list["result"]["chats"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["chatId"] == chat))
        .cloned()
        .unwrap_or_else(|| panic!("{chat} not in {list}"))
}

fn project_file(home: &Path, project: &str) -> Value {
    let text = std::fs::read_to_string(home.join("projects").join(format!("{project}.json")))
        .expect("project file");
    serde_json::from_str(&text).expect("project json")
}

fn repo_with_commit(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "one"]);
}

/// T-P1.6-205 (Wire, T1, T2, T3): `chat.list` and `chat.get` carry `title`, `lastActivityAt` and `projectPath`, matching `meta.json` and the project file.
#[tokio::test]
async fn t205_list_and_get_carry_sidebar_fields() {
    let f = F0::new("p16t205");
    repo_with_commit(&f.repo);
    let d = start("p16t205", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let before = listed(&c.call("chat.list", json!({})).await, &chat);
    assert!(before.get("title").is_none_or(Value::is_null), "{before}");
    let project = before["projectId"].as_str().expect("projectId").to_owned();
    assert_eq!(
        before["projectPath"],
        project_file(d.home(), &project)["lastKnownPath"],
        "{before}"
    );
    if let Some(at) = before.get("lastActivityAt").and_then(Value::as_str) {
        assert!(is_utc(at), "{at}");
    }
    d.tt.push(say("done"));
    let _ = d.run(&mut c, &chat, "  fix\nthe   bug ").await;
    settle(&d, &chat).await;
    let after = listed(&c.call("chat.list", json!({})).await, &chat);
    assert_eq!(after["title"], "fix the bug", "{after}");
    let at = after["lastActivityAt"].as_str().expect("lastActivityAt");
    let created = after["createdAt"].as_str().expect("createdAt");
    assert!(is_utc(at) && at >= created, "{at} vs {created}");
    assert_eq!(d.meta(&chat)["lastActivityAt"], json!(at));
    assert_eq!(d.meta(&chat)["title"], "fix the bug");
    assert_eq!(after["projectPath"], before["projectPath"]);
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    let info = &got["result"];
    for key in ["title", "lastActivityAt", "projectPath"] {
        assert_eq!(info[key], after[key], "chat.get {key}: {got}");
    }
}

/// T-P1.6-206 (T3, P1.2 S26): a chat in a worktree of the project reports the project's path, not its own folder.
#[tokio::test]
async fn t206_project_path_not_chat_folder() {
    let f = F0::new("p16t206");
    repo_with_commit(&f.repo);
    let wt = f.root.path.join("repo-wt");
    git(
        &f.repo,
        &["worktree", "add", "-q", &wt.display().to_string()],
    );
    let d = start("p16t206", &Opts::default());
    let mut c = d.client().await;
    let a = d.create(&mut c, &f.repo).await;
    let b = d.create(&mut c, &wt).await;
    let list = c.call("chat.list", json!({})).await;
    let (ia, ib) = (listed(&list, &a), listed(&list, &b));
    assert_eq!(ia["projectId"], ib["projectId"], "{list}");
    assert_eq!(ib["folder"], json!(wt.display().to_string()));
    let project = ia["projectId"].as_str().expect("projectId");
    let path = project_file(d.home(), project)["lastKnownPath"].clone();
    assert!(path.is_string(), "{path}");
    assert_eq!(ia["projectPath"], path, "{list}");
    assert_eq!(ib["projectPath"], path, "the worktree chat: {list}");
    assert_ne!(ib["projectPath"], ib["folder"]);
}

/// T-P1.6-207 (T2, I7): every `chat.stateChanged` carries `lastActivityAt`, never going back; the last equals `chat.list`'s.
#[tokio::test]
async fn t207_state_changed_carries_last_activity() {
    let f = F0::new("p16t207");
    let d = start("p16t207", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let mut w = d.client().await;
    let _ = pull(&mut w, Duration::from_millis(100)).await;
    for text in ["one", "two"] {
        d.tt.push(say(text));
        let watched = chat.clone();
        let reader = tokio::spawn(async move {
            let notes = pull_until_settled(&mut w, &watched, Duration::from_secs(60)).await;
            (w, notes)
        });
        let _ = d.run(&mut c, &chat, text).await;
        settle(&d, &chat).await;
        let (back, notes) = reader.await.expect("reader");
        w = back;
        let states = of(&notes, "chat.stateChanged", Some(&chat));
        assert!(states.len() >= 2, "{states:?}");
        let times: Vec<&str> = states
            .iter()
            .map(|s| {
                s["lastActivityAt"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{s}"))
            })
            .collect();
        assert!(times.iter().all(|t| is_utc(t)), "{times:?}");
        assert!(times.windows(2).all(|p| p[0] <= p[1]), "{times:?}");
        let info = listed(&c.call("chat.list", json!({})).await, &chat);
        assert_eq!(
            info["lastActivityAt"].as_str(),
            times.last().copied(),
            "{info}"
        );
    }
}

/// T-P1.6-223 (Wire, T1; PR 144 review): every `chat.stateChanged` after the first user message carries its cleaned title, as `meta.json` holds it.
#[tokio::test]
async fn t223_state_changed_carries_title() {
    let f = F0::new("p16t223");
    let d = start("p16t223", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let mut w = d.client().await;
    let _ = pull(&mut w, Duration::from_millis(100)).await;
    d.tt.push(say("done"));
    let watched = chat.clone();
    let reader =
        tokio::spawn(
            async move { pull_until_settled(&mut w, &watched, Duration::from_secs(60)).await },
        );
    let _ = d.run(&mut c, &chat, "  fix\tthe\nbug ").await;
    settle(&d, &chat).await;
    let states = of(
        &reader.await.expect("reader"),
        "chat.stateChanged",
        Some(&chat),
    );
    assert!(states.len() >= 2, "{states:?}");
    for s in &states {
        assert_eq!(s["title"], "fix the bug", "{s}");
    }
    assert_eq!(d.meta(&chat)["title"], "fix the bug");
}

/// T-P1.6-208 (T2): a start-up repair appends its records but leaves `lastActivityAt` as it was, so a restart doesn't reorder the sidebar.
#[tokio::test]
async fn t208_repair_keeps_last_activity() {
    let f = F0::new("p16t208-ref");
    let d = start("p16t208-ref", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(say("ok"));
    let _ = d.run(&mut c, &chat, "hi").await;
    settle(&d, &chat).await;
    let n = d.messages(&chat).len();
    assert!(n >= 3, "{n}");
    let r = finish_ref(d, f, &chat).await;
    let home = copy_home(&r.home.path);
    cut_at(&home.path, &r.chat, 2);
    let meta_file = home.path.join("chats").join(&r.chat).join("meta.json");
    let mut meta: Value =
        serde_json::from_str(&std::fs::read_to_string(&meta_file).expect("meta")).expect("json");
    let old = "2026-01-02T03:04:05.000Z";
    meta["lastActivityAt"] = json!(old);
    std::fs::write(&meta_file, meta.to_string()).expect("meta");
    let d = start_seed(home, &r, &Opts::no_resume());
    repaired(&d).await;
    let mut c = d.client().await;
    let info = listed(&c.call("chat.list", json!({})).await, &r.chat);
    assert_eq!(info["state"], "stopped", "{info}");
    assert!(d.messages(&r.chat).len() > 2, "the repair appended records");
    assert_eq!(info["lastActivityAt"], old, "{info}");
    assert_eq!(d.meta(&r.chat)["lastActivityAt"], old);
    assert_eq!(info["title"], "hi", "{info}");
}
