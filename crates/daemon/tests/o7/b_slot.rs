//! One onboarding chat per project, and dropped launches: T-O7-09, 10, 11, 12 and 23.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;

fn provider_error() -> Reply {
    let body =
        json!({ "error": { "code": 400, "message": "bad request", "status": "INVALID_ARGUMENT" } });
    Reply::error(400, &body)
}

/// A start that is refused because the project's slot is taken.
async fn running(c: &mut Client, folder: &Path) {
    let r = start(c, folder).await;
    assert_eq!(refused(&r), "onboardingRunning", "{r}");
}

/// T-O7-09: a project has one active onboarding chat, from its creation until its run ends however it ends; finished proposals stay readable; another project never blocks (G5, G2).
#[tokio::test]
async fn t09_one_per_project() {
    let l = L::new("t09");
    let mut c = l.d.ready().await;
    let src = l.w.repo.join("src");

    let hold = Hold::new(&l.w.repo, 30);
    let g = gate();
    l.d.tt.push_all([rf("README.md"), held(pr(&pv()), &g)]);
    let (first, project) = ob(&mut c, &l.w.repo).await;
    running(&mut c, &l.w.repo).await;
    running(&mut c, &src).await;
    hold.release();
    requested(&l, 2).await;
    running(&mut c, &l.w.repo).await;
    open(&g);
    ended(&l.d, &first).await;
    assert_eq!(of(&l.d.messages(&first), "onboardingProposal").len(), 1);
    let got = c
        .call("projectConfig.get", json!({ "projectId": project }))
        .await;
    assert_eq!(
        got["result"]["status"]["exists"], false,
        "O7-P1: no file yet"
    );

    l.d.tt.push_all(limit_script());
    let (limit, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &limit).await;
    assert_eq!(errors(&l.d, &limit)[0].0, "onboardingLimit");

    let g = gate();
    l.d.tt.push(held(rf("README.md"), &g));
    let (stopped, _) = accepted(&mut c, &l.w.repo).await;
    requested(&l, 11).await;
    let r = on_chat(&mut c, "chat.cancel", &stopped).await;
    assert!(r.get("result").is_some(), "{r}");
    ended(&l.d, &stopped).await;
    open(&g);
    assert_eq!(errors(&l.d, &stopped)[0].0, "userStopped");

    l.d.tt.push(provider_error());
    let (failed, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &failed).await;
    assert_eq!(errors(&l.d, &failed).len(), 1, "a provider error");

    let bad = || pr(&crate::fix::pbad(1));
    l.d.tt.push_all([bad(), bad(), bad()]);
    let (repeated, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &repeated).await;
    assert_eq!(errors(&l.d, &repeated)[0].0, "repeatedToolFailure");

    l.d.tt.push(pr(&pv2()));
    let (second, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &second).await;
    let got = on_chat(&mut c, "chat.get", &first).await;
    let events = got["result"]["events"].as_array().expect("events");
    let kept = events
        .iter()
        .filter(|e| e["event"]["type"] == "onboardingProposal")
        .count();
    assert_eq!(kept, 1, "{got}");
    let mut late = l.d.ready().await;
    let sub = json!({ "chatId": first, "afterSeq": 0 });
    let r = late.call("chat.subscribe", sub).await;
    assert!(r.get("result").is_some(), "{r}");
    let mut replayed = false;
    while let Some(e) = late.chat_event(&first, Duration::from_secs(5)).await {
        if e["event"]["type"] == "onboardingProposal" {
            replayed = true;
            break;
        }
    }
    assert!(replayed, "the proposal reaches a late client by replay");

    let other = repo_beside(&l.w, "other");
    let hold = Hold::new(&other, 30);
    let (blocking, _) = ob(&mut c, &other).await;
    l.d.tt.push(pr(&pv()));
    let (mine, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &mine).await;
    let _ = on_chat(&mut c, "chat.cancel", &blocking).await;
    hold.release();
}

/// Two starts sent together on `folder`: the one chat created, or none while the last chat's slot is still being freed.
async fn pair(c1: &mut Client, c2: &mut Client, folder: &Path) -> Option<(String, String)> {
    let (a, b) = tokio::join!(start(c1, folder), start(c2, folder));
    let (won, lost): (Vec<_>, Vec<_>) = [a, b].into_iter().partition(|r| r["result"].is_object());
    assert!(won.len() < 2, "two chats: {won:?}");
    for r in &lost {
        assert_eq!(refused(r), "onboardingRunning");
    }
    won.first().map(ids)
}

/// T-O7-10 b, c: two starts sent together create one chat: 50 pairs on R, then 5 on git folders new to svapna, each writing one project file (G3).
#[tokio::test]
async fn t10_two_starts_one_chat() {
    let l = L::new("t10");
    let mut c1 = l.d.ready().await;
    let mut c2 = l.d.ready().await;
    let hold = Hold::new(&l.w.repo, 30);
    for i in 0..50 {
        let end = Instant::now() + Duration::from_secs(10);
        let (chat, _) = loop {
            if let Some(won) = pair(&mut c1, &mut c2, &l.w.repo).await {
                break won;
            }
            assert!(i > 0 && Instant::now() < end, "pair {i}: none accepted");
        };
        assert_eq!(onboarding_chats(&mut c1).await.len(), 1, "pair {i}");
        let r = on_chat(&mut c1, "chat.delete", &chat).await;
        assert!(r["result"].is_object(), "{r}");
    }
    hold.release();
    for i in 0..5 {
        let dir = repo_beside(&l.w, &format!("new{i}"));
        let before = project_files(&l.d);
        l.d.tt.push(pr(&pv()));
        let won = pair(&mut c1, &mut c2, &dir).await;
        let (chat, project) = won.expect("one accepted");
        let mut added = project_files(&l.d);
        added.retain(|f| !before.contains(f));
        assert_eq!(added.len(), 1, "new {i}: {added:?}");
        assert!(added[0].starts_with(&project), "{added:?}");
        ended(&l.d, &chat).await;
    }
}

/// T-O7-11 a: a clone that ends `failed` starts no run and stores nothing; the chat shows `failed` and the slot is free (G4, G5, H10).
#[tokio::test]
async fn t11_clone_failed() {
    let l = L::new("t11");
    let mut c = l.d.ready().await;
    std::fs::remove_dir(&l.w.svwt).expect("the empty clone root");
    std::fs::write(&l.w.svwt, "not a folder\n").expect("a file in its place");
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    assert_eq!(settled(&l.d, &chat).await, "failed");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(info(&mut c, &chat).await["workspaceState"], "failed");
    assert!(l.d.messages(&chat).is_empty());
    assert!(l.d.tasks(&chat).is_empty());
    assert_eq!(l.requests(), 0);
    std::fs::remove_file(&l.w.svwt).expect("the file");
    std::fs::create_dir(&l.w.svwt).expect("the clone root again");
    l.d.tt.push(pr(&pv()));
    let (again, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &again).await;
}

/// T-O7-11 e: with the chat's records unwritable at the launch, no listing note, task or request is made, and the slot is free (G4, G5, H10).
#[tokio::test]
async fn t11_launch_store_fails() {
    let l = L::new("t11e");
    let mut c = l.d.ready().await;
    let hold = Hold::new(&l.w.repo, 30);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    let file = l.d.chat_dir(&chat).join("messages.jsonl");
    let mut o = std::fs::OpenOptions::new();
    o.create(true).append(true).share_mode(0);
    let locked = o.open(file).expect("lock the records");
    hold.release();
    assert_eq!(settled(&l.d, &chat).await, "ready");
    l.d.tt.push(pr(&pv()));
    let (again, _) = accepted(&mut c, &l.w.repo).await;
    drop(locked);
    ended(&l.d, &again).await;
    assert_eq!(l.requests(), 1, "only the second chat's");
    let kinds = kinds(&l.d.messages(&chat));
    assert!(kinds.is_empty() || kinds == ["error"], "{kinds:?}");
    assert!(l.d.tasks(&chat).is_empty());
}

/// T-O7-12: Stop or delete while the clone is `preparing` drops the launch: one `userStopped` error with no task for a Stop, the chat gone for a delete, no request after the clone is ready, and the slot free (H7, H8, H10, G4, G5).
#[tokio::test]
async fn t12_cancel_or_delete_while_preparing() {
    let l = L::new("t12");
    let mut c = l.d.ready().await;
    let hold = Hold::new(&l.w.repo, 30);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    let r = on_chat(&mut c, "chat.cancel", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    until(30, "the stop's error", || !errors(&l.d, &chat).is_empty()).await;
    let stop = errors(&l.d, &chat);
    assert_eq!(stop.len(), 1, "{stop:?}");
    assert_eq!(stop[0].0, "userStopped");
    hold.release();
    assert_eq!(settled(&l.d, &chat).await, "ready");
    tokio::time::sleep(Duration::from_millis(500)).await;
    let records = l.d.messages(&chat);
    assert_eq!(kinds(&records), ["error"], "{records:#?}");
    assert!(l.d.tasks(&chat).is_empty());
    assert_eq!(l.requests(), 0);
    let _ = on_chat(&mut c, "chat.cancel", &chat).await;
    assert_eq!(l.d.messages(&chat).len(), 1, "a second Stop adds nothing");
    assert!(
        of(&l.d.log(&chat), "onboardingEnded").is_empty(),
        "T-O7-73: no run, no end"
    );

    let hold = Hold::new(&l.w.repo, 30);
    let (deleted, _) = accepted(&mut c, &l.w.repo).await;
    let r = on_chat(&mut c, "chat.delete", &deleted).await;
    assert!(r.get("result").is_some(), "{r}");
    hold.release();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!l.d.chat_dir(&deleted).exists());
    assert!(listed(&mut c).await.iter().all(|i| i["chatId"] != deleted));
    assert_eq!(l.requests(), 0);
    l.d.tt.push(pr(&pv()));
    let (again, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &again).await;
}

/// `chat.delete` once the stopped run has let the chat go.
async fn until_deleted(c: &mut Client, chat: &str) -> Value {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let r = on_chat(c, "chat.delete", chat).await;
        if reason(&r) != Some("chatBusy") || Instant::now() > end {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// T-O7-23: delete mid-run is `chatBusy` as for any chat (P2.2 X1) and leaves the run and its slot; after a Stop it deletes the chat, no other request is made and the slot is free (H8, G5).
#[tokio::test]
async fn t23_delete_mid_run() {
    let l = L::new("t23");
    let mut c = l.d.ready().await;
    let g = gate();
    l.d.tt
        .push_all([rf("README.md"), held(rf("package.json"), &g), pr(&pv())]);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    requested(&l, 2).await;
    let r = on_chat(&mut c, "chat.delete", &chat).await;
    assert_eq!(refused(&r), "chatBusy");
    running(&mut c, &l.w.repo).await;
    let _ = on_chat(&mut c, "chat.cancel", &chat).await;
    ended(&l.d, &chat).await;
    let r = until_deleted(&mut c, &chat).await;
    assert!(r["result"].is_object(), "{r}");
    open(&g);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let r = on_chat(&mut c, "chat.get", &chat).await;
    assert_eq!(refused(&r), "unknownChat");
    assert!(!l.d.chat_dir(&chat).join("messages.jsonl").exists());
    assert_eq!(l.requests(), 2);
    let (again, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &again).await;
    assert_eq!(l.requests(), 3);
}
