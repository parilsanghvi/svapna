//! Degraded Auto: T-A3-13 to 18.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_policy::Mode;
use svapna_protocol::{AUTO_NOTICE_VERSION, WorkspaceState};
use svapna_store::ChatId;

use crate::h::*;

pub const ASKO: [&str; 3] = ["allowOnce", "alwaysAllow", "deny"];

pub fn force_state(a: &A, chat: &str, state: WorkspaceState) {
    let store = a.daemon.store();
    let id = ChatId::parse(chat).expect("id");
    let mut r = store.read_workspace(&id).expect("read").expect("record");
    r.state = state;
    store.write_workspace(&id, &r).expect("write");
}

/// T-A3-13 [D]: an elevated daemon judges every Auto action as Ask; FJ-0; a user allow rule runs as in Ask.
#[tokio::test]
async fn t13_elevated_acts_as_ask() {
    let w = World::new("t13");
    let up = Opts {
        elevated: Some(true),
        ..Opts::default()
    };
    let a = A::start(&w, "t13", &up);
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    assert_eq!(
        info(&mut c, &ca.id).await.0["autoDegraded"],
        json!(["elevated"])
    );
    a.clear_engine();
    script(
        &a,
        vec![
            rs("echo cargo-build-13"),
            one("read_file", &json!({ "path": "src/main.rs" })),
        ],
    );
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    let asked = events_of(&ev, "permissionAsked");
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(
        asked[0]["stop"],
        json!({ "kind": "degraded", "causes": ["elevated"] })
    );
    assert_eq!(asked[0]["offers"], json!(ASKO));
    assert_eq!(results(&a, &ca.id)[1].0, "ok", "the in-clone read runs");
    assert!(stored(&a, &ca.id, "autoVerdict").is_empty());
    assert_eq!(a.fj.calls(), 0, "FJ-0");
    let decided: Vec<Mode> = a
        .engine_calls()
        .iter()
        .filter(|e| e.known_run || e.mode == Mode::Ask)
        .map(|e| e.mode)
        .collect();
    assert!(decided.contains(&Mode::Ask), "{decided:?}");
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "allow", &["echo"], false),
    )
    .await;
    script(&a, vec![rs("echo cargo-build-13b")]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(
        events_of(&ev, "permissionAsked").is_empty(),
        "Ask's verdict runs it"
    );
    assert_eq!(results(&a, &ca.id).last().expect("r").0, "ok");
    nj(&a, &ca.id, &ev);
    a.fj.done();
}

/// T-A3-14 [P]: the real token reader agrees with `whoami /groups`.
#[test]
fn t14_reader_agrees_with_windows() {
    let ours = svapna_winsys::security::process_elevated().expect("token");
    let out = std::process::Command::new("whoami")
        .arg("/groups")
        .output()
        .expect("whoami");
    let text = String::from_utf8_lossy(&out.stdout);
    let high = text.contains("S-1-16-12288") || text.contains("S-1-16-16384");
    assert_eq!(ours, high, "{text}");
}

/// T-A3-14 [D]: with the real reader, a daemon serving three chats and several actions reads the token once.
#[tokio::test]
async fn t14_reads_once() {
    let w = World::new("t14");
    let reads = Arc::new(AtomicU64::new(0));
    let o = Opts {
        elevated: None,
        reads: Some(Arc::clone(&reads)),
        ..Opts::default()
    };
    let a = A::start(&w, "t14", &o);
    let mut c = a.ready().await;
    let elevated = svapna_winsys::security::process_elevated().expect("token");
    for _ in 0..3 {
        let ch = chat_in(&a, &mut c, &w, "auto").await;
        if !elevated {
            a.fj.out(allow_l());
            a.fj.out(allow_l());
        }
        script(
            &a,
            vec![
                rs("echo r1"),
                one("read_file", &json!({ "path": "src/main.rs" })),
                rs("echo r2"),
            ],
        );
        let _ = run(&a, &mut c, &ch.id, always("allowOnce")).await;
        let _ = info(&mut c, &ch.id).await;
    }
    assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 1);
    a.fj.done();
}

/// T-A3-15 [D]: PowerShell only, and every state with no clone, give their causes; a ready bash clone gives `[]`.
#[tokio::test]
async fn t15_powershell_and_no_clone() {
    let w = World::new("t15");
    let a = A::start(&w, "t15", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let (i, _) = info(&mut c, &ca.id).await;
    assert_eq!(i["autoDegraded"], json!([]), "present and empty: {i}");
    for state in [
        WorkspaceState::ReadOnly,
        WorkspaceState::Failed,
        WorkspaceState::Damaged,
    ] {
        force_state(&a, &ca.id, state);
        assert_eq!(
            info(&mut c, &ca.id).await.0["autoDegraded"],
            json!(["noClone"]),
            "{state:?}"
        );
    }
    force_state(&a, &ca.id, WorkspaceState::Ready);
    let plain = w.root.path.join("plain");
    std::fs::create_dir_all(&plain).expect("plain");
    std::fs::write(plain.join("a.txt"), "a\n").expect("w");
    let (pc, pp) = new_chat(&mut c, &plain).await;
    let _ = clone_of(&a, &pc).await;
    assert_eq!(ack(&mut c, &pp).await["result"], json!({}));
    assert_eq!(set_mode(&mut c, &pc, "auto").await["result"], json!({}));
    assert_eq!(
        info(&mut c, &pc).await.0["autoDegraded"],
        json!(["noClone"]),
        "notGit"
    );
    assert_eq!(a.fj.calls(), 0, "FJ-0");
    drop(c);
    let ps = Opts {
        shell: Some(powershell_only()),
        ..Opts::default()
    };
    let a = a.restart(&w, &ps).await;
    let mut c = a.ready().await;
    assert_eq!(
        info(&mut c, &ca.id).await.0["autoDegraded"],
        json!(["powershellOnly"])
    );
    script(&a, vec![rs("Get-ChildItem")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(
        p["stop"],
        json!({ "kind": "degraded", "causes": ["powershellOnly"] })
    );
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(a.fj.calls(), 0, "FJ-0");
    a.fj.done();
}

/// T-A3-15 [D]: a chat still `preparing` lists no cause.
#[tokio::test]
async fn t15_preparing_has_no_cause() {
    let w = World::new("t15p");
    let a = A::start(&w, "t15p", &Opts::default());
    let mut c = a.ready().await;
    let (chat, _) = new_chat(&mut c, &w.repo).await;
    let (i, _) = info(&mut c, &chat).await;
    if i["workspaceState"] == "preparing" {
        assert_eq!(i["autoDegraded"], json!([]), "{i}");
    } else {
        println!("NOTE: the clone was ready before chat.list; the preparing row didn't run");
    }
}

/// T-A3-17 [D]: all four causes in D1's order in Auto; three in Ask; a change reaches a client subscribed to no chat.
#[tokio::test]
async fn t17_every_cause_in_order() {
    let w = World::new("t17");
    let a = A::start(&w, "t17", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let (ck, _) = new_chat(&mut c, &w.repo).await;
    let _ = clone_of(&a, &ck).await;
    force_state(&a, &ca.id, WorkspaceState::Damaged);
    force_state(&a, &ck, WorkspaceState::Damaged);
    drop(c);
    let all = Opts {
        elevated: Some(true),
        shell: Some(powershell_only()),
        notice: Some(AUTO_NOTICE_VERSION + 1),
        ..Opts::default()
    };
    let a = a.restart(&w, &all).await;
    let mut c = a.ready().await;
    assert_eq!(
        info(&mut c, &ca.id).await.0["autoDegraded"],
        json!(["elevated", "powershellOnly", "noClone", "noticeChanged"])
    );
    assert_eq!(
        info(&mut c, &ck).await.0["autoDegraded"],
        json!(["elevated", "powershellOnly", "noClone"])
    );
    let mut other = a.client().await;
    let r = ack_at(&mut c, &ca.project, AUTO_NOTICE_VERSION + 1).await;
    assert_eq!(r["result"], json!({}));
    let mut got = None;
    for _ in 0..50 {
        let Some(n) = other.next_note(Duration::from_millis(200)).await else {
            continue;
        };
        if n["method"] == "chat.autoDegraded" && n["params"]["chatId"] == ca.id.as_str() {
            got = Some(n["params"]["causes"].clone());
            break;
        }
    }
    assert_eq!(
        got,
        Some(json!(["elevated", "powershellOnly", "noClone"])),
        "a client subscribed to no chat gets it"
    );
}

/// T-A3-18 [D]: in degraded Auto C6 runs first: a denial asks `deniedInTask`, a block from before the degradation asks `blockedInTask` even under a user allow rule; degraded prompts offer ASKO.
#[tokio::test]
async fn t18_task_checks_first() {
    let w = World::new("t18");
    let a = A::start(&w, "t18", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    a.fj.out(block("otherProcesses"));
    script(&a, vec![rs("echo taskkill-18")]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    drop(c);
    let up = Opts {
        elevated: Some(true),
        ..Opts::default()
    };
    let a = a.restart(&w, &up).await;
    let mut c = a.ready().await;
    script(&a, vec![rs("echo npm-test-18")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(p["stop"]["kind"], "degraded");
    assert_eq!(p["offers"], json!(ASKO));
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "allow", &["echo"], false),
    )
    .await;
    script(&a, vec![rs("echo npm-test-18"), rs("echo taskkill-18")]);
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    let kinds: Vec<Value> = events_of(&ev, "permissionAsked")
        .iter()
        .map(|p| p["stop"]["kind"].clone())
        .collect();
    assert_eq!(kinds, [json!("deniedInTask"), json!("blockedInTask")]);
    assert_eq!(a.fj.calls(), 1, "only the first block reached FJ");
    nj(&a, &ca.id, &ev);
    a.fj.done();
}
