//! Restarts: T-O7-76, 77 and 78, with the kill parts of T-O7-21 and 73.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::MemoryKeyStore;

use crate::h::*;

const QUIET: Duration = Duration::from_millis(400);
const RESTART: &str = "interruptedByRestart";

/// A daemon on the home `image`, its transport already scripted.
fn revive(l: &L, image: Root, script: Vec<Reply>) -> D {
    let tt = Tt::default();
    tt.push_all(script);
    let (keys, key) = (MemoryKeyStore::new(), l.d.key.clone());
    crate::h24::start_on(&l.w, image, tt, keys, key, &Opts::default())
}

/// The home as a kill would leave it with only `keep` of the chat's records, its tasks if it had any then, and no end of the run.
fn cut(l: &L, chat: &str, keep: usize, tasks: Tasks) -> Root {
    let image = crash_image(&l.d, "o7-cut");
    let dir = image.path.join("chats").join(chat);
    let lines = |rows: &[Value]| rows.iter().map(|r| format!("{r}\n")).collect::<String>();
    let records = l.d.messages(chat);
    std::fs::write(dir.join("messages.jsonl"), lines(&records[..keep])).expect("records");
    let mut rows = l.d.tasks(chat);
    match tasks {
        Tasks::None => rows.clear(),
        Tasks::Open => rows.retain(|r| r["type"] != "finished"),
        Tasks::Closed => {}
    }
    std::fs::write(dir.join("tasks.jsonl"), lines(&rows)).expect("tasks");
    let mut log = l.d.log(chat);
    log.retain(|r| r["type"] != "onboardingEnded");
    std::fs::write(dir.join("log.jsonl"), lines(&log)).expect("log");
    let mut meta = l.d.meta(chat);
    meta["state"] = json!("running");
    meta["lastSeq"] = json!(keep);
    std::fs::write(dir.join("meta.json"), meta.to_string()).expect("meta");
    image
}

#[derive(Clone, Copy, PartialEq)]
enum Tasks {
    None,
    Open,
    Closed,
}

/// Restarts twice on `image`: the records added once, with none by the second start, no request, no `onboardingEnded`, `chat.resume` refused, and a new start accepted; also whether a task is open, and the workspace's state.
async fn after(
    l: &L,
    image: Root,
    chat: &str,
    kept: &[Value],
    row: &str,
) -> (Vec<Value>, bool, String) {
    let d = revive(l, image, Vec::new());
    drop(d.ready().await);
    let first = d.messages(chat);
    let was = first.get(..kept.len());
    assert_eq!(was, Some(kept), "{row}: the kept records");
    let d = crate::h24::restart(&l.w, d, &Opts::default()).await;
    let mut c = d.ready().await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(d.messages(chat), first, "{row}: a second restart");
    assert!(d.tt.requests().is_empty(), "{row}: a request");
    assert!(of(&d.log(chat), "onboardingEnded").is_empty(), "{row}");
    let r = on_chat(&mut c, "chat.resume", chat).await;
    assert_eq!(refused(&r), "notResumable", "{row}");
    let open = info(&mut c, chat).await["openTask"] == true;
    d.tt.push(pr(&pv()));
    let (again, _) = ob(&mut c, &l.w.repo).await;
    ended(&d, &again).await;
    assert_eq!(d.tt.model_requests().len(), 1, "{row}: the new run's call");
    let made = ws(&d, chat).expect("a workspace");
    (first[kept.len()..].to_vec(), open, made)
}

/// The place just after the `n`th record (from 1) that `f` holds for.
fn nth(records: &[Value], n: usize, f: impl Fn(&Value) -> bool) -> usize {
    let mut places = records.iter().enumerate().filter(|(_, r)| f(r));
    places.nth(n - 1).expect("the record").0 + 1
}

/// What repair adds to a run cut off with no proposal: these many `notRun` results, the error and the stopped task.
#[track_caller]
fn interrupted(added: &[Value], not_run: usize, row: &str) {
    let mut want = vec!["toolResult"; not_run];
    want.extend(["error", "taskState"]);
    assert_eq!(kinds(added), want, "{row}: {added:#?}");
    let results = &added[..not_run];
    assert!(results.iter().all(|r| r["outcome"] == "notRun"), "{row}");
    assert_eq!(added[not_run]["kind"], RESTART, "{row}");
    assert_eq!(added[not_run + 1]["state"], "stopped", "{row}");
}

/// T-O7-77 (seeded from a finished run's own records): every kill point of a run that proposes, up to its last record (H6, H10, E1, R9).
#[tokio::test]
async fn t77_kill_points_of_a_proposal() {
    let l = L::new("t77");
    let mut c = l.d.ready().await;
    let read = |p: &str| call("read_file", &json!({ "path": p }));
    let last = [
        call("propose_project_config", &pv()),
        read("src/a.js"),
        read("src/b.js"),
    ];
    l.d.tt
        .push_all([rf("README.md"), rf("package.json"), turn(&last, "STOP")]);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
    let all = l.d.messages(&chat);
    let is = |what: &'static str| move |r: &Value| kind(r) == what;

    for (row, keep) in [("afterCloneReady", 0), ("afterListingNote", 1)] {
        let image = cut(&l, &chat, keep, Tasks::None);
        let (added, open, _) = after(&l, image, &chat, &all[..keep], row).await;
        assert_eq!(kinds(&added), ["error"], "{row}");
        assert_eq!(added[0]["kind"], RESTART, "{row}");
        assert!(added[0].get("taskId").is_none(), "{row}: {}", added[0]);
        assert!(!open, "{row}: no task");
    }
    let turn = |n| nth(&all, n, is("messageEnded"));
    let rows = [
        ("afterTaskOpened", nth(&all, 1, is("taskState")), 0),
        ("afterToolCall#2", turn(2), 1),
        ("afterToolCall#3, the proposal", turn(3), 3),
    ];
    for (row, keep, not_run) in rows {
        let image = cut(&l, &chat, keep, Tasks::Open);
        let (added, open, _) = after(&l, image, &chat, &all[..keep], row).await;
        interrupted(&added, not_run, row);
        assert!(open, "{row}: the task stays open");
    }
    let ok = nth(&all, 3, is("toolResult"));
    let proposed = nth(&all, 1, is("onboardingProposal"));
    let rows = [
        ("afterProposalResult", ok),
        ("between the notRun results", ok + 1),
        ("afterTrailingNotRun", ok + 2),
        ("afterProposalEvent", proposed),
    ];
    for (row, keep) in rows {
        let image = cut(&l, &chat, keep, Tasks::Open);
        let (added, open, _) = after(&l, image, &chat, &all[..keep], row).await;
        assert_eq!(kinds(&added), kinds(&all[keep..]), "{row}: {added:#?}");
        for (a, b) in added.iter().zip(&all[keep..]) {
            let same = [
                "seq",
                "callId",
                "outcome",
                "modelCopy",
                "proposal",
                "closedAs",
            ];
            for k in same {
                assert_eq!(a[k], b[k], "{row}: {k}");
            }
        }
        assert!(!open, "{row}: the task is closed");
    }
    let row = "afterTaskFinished";
    let image = cut(&l, &chat, all.len(), Tasks::Closed);
    let (added, open, _) = after(&l, image, &chat, &all, row).await;
    assert!(added.is_empty() && !open, "{row}: {added:#?}");
}

/// T-O7-77 (seeded): the kill points of a run at its call limit: after the last-call note, and between the limit's error and the stopped state (H6, R9).
#[tokio::test]
async fn t77_kill_points_of_the_limit() {
    let l = L::new("t77l");
    let mut c = l.d.ready().await;
    l.d.tt.push_all(limit_script());
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
    let all = l.d.messages(&chat);
    let row = "afterLastCallNote";
    let keep = nth(&all, 1, |r| r["kind"] == "onboardingLastCall");
    let image = cut(&l, &chat, keep, Tasks::Open);
    let (added, open, _) = after(&l, image, &chat, &all[..keep], row).await;
    interrupted(&added, 0, row);
    assert!(open, "{row}");
    let row = "afterLimitError";
    let keep = nth(&all, 1, |r| kind(r) == "error");
    let image = cut(&l, &chat, keep, Tasks::Open);
    let (added, open, _) = after(&l, image, &chat, &all[..keep], row).await;
    assert_eq!(kinds(&added), ["taskState"], "{row}");
    assert_eq!(
        (&added[0]["state"], &added[0]["reason"]),
        (&json!("stopped"), &json!("onboardingLimit")),
        "{row}"
    );
    assert!(open, "{row}");
}

/// T-O7-76, 73: with `tasks.resume_after_restart` on, an onboarding run killed during call 3 is repaired, writes no `onboardingEnded` and is never resumed over three starts, while a plain chat killed the same way is (H6, E3).
#[tokio::test]
async fn t76_killed_mid_run_never_resumed() {
    let opts = Opts {
        config: Some("[tasks]\nresume_after_restart = true\n".to_owned()),
        ..Opts::default()
    };
    let l = L::with("t76", &opts);
    let mut c = l.d.ready().await;
    let g = gate();
    let script = || {
        [
            rf("README.md"),
            rf("package.json"),
            held(rf("src/a.js"), &g),
        ]
    };
    let (plain, _) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &plain).await;
    l.d.tt.push_all(script());
    let r = send(&mut c, &plain, "go").await;
    assert!(r["result"].is_object(), "{r}");
    requested(&l, 3).await;
    l.d.tt.push_all(script());
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    requested(&l, 6).await;
    let mut d = revive(&l, crash_image(&l.d, "o7-t76"), vec![say("done")]);
    until(30, "the plain chat's resume", || {
        !d.tt.model_requests().is_empty()
    })
    .await;
    d.wait_idle(&plain).await;
    let records = d.messages(&chat);
    let errs = errors(&d, &chat);
    assert_eq!((errs.len(), errs[0].0.as_str()), (1, RESTART));
    let last = records.last().expect("records");
    assert_eq!(
        (kind(last), &last["state"]),
        ("taskState", &json!("stopped"))
    );
    for start in 2..=3 {
        d = crate::h24::restart(&l.w, d, &Opts::default()).await;
        tokio::time::sleep(QUIET).await;
        assert_eq!(d.messages(&chat), records, "start {start}");
    }
    for r in d.tt.model_requests() {
        assert!(!String::from_utf8_lossy(&r.raw).contains("propose_project_config"));
    }
    assert!(of(&d.log(&chat), "onboardingEnded").is_empty());
    let mut c = d.ready().await;
    assert_eq!(info(&mut c, &chat).await["openTask"], true);
    let r = on_chat(&mut c, "chat.resume", &chat).await;
    assert_eq!(refused(&r), "notResumable");
}

/// A home killed while the onboarding chat's clone was `preparing`, and the chat.
async fn killed_preparing(l: &L) -> (Root, String) {
    let mut c = l.d.ready().await;
    let hold = Hold::new(&l.w.repo, 30);
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    until(60, "preparing", || {
        ws(&l.d, &chat).as_deref() == Some("preparing")
    })
    .await;
    let image = crash_image(&l.d, "o7-t78");
    let _ = on_chat(&mut c, "chat.cancel", &chat).await;
    hold.release();
    settled(&l.d, &chat).await;
    (image, chat)
}

/// T-O7-77 `afterCreated`, 78: killed while its clone is `preparing`, the chat gets one `interruptedByRestart` with no task, never runs and doesn't hold the slot (H10, H6, G5).
#[tokio::test]
async fn t78_killed_while_preparing() {
    let l = L::new("t78");
    let (image, chat) = killed_preparing(&l).await;
    let (added, open, made) = after(&l, image, &chat, &[], "afterCreated").await;
    never_started(&added, open);
    assert_eq!(made, "failed", "P2.2 Y9");
}

#[track_caller]
fn never_started(added: &[Value], open: bool) {
    assert_eq!(kinds(added), ["error"], "H10's record");
    assert_eq!(added[0]["kind"], RESTART);
    assert!(added[0].get("taskId").is_none(), "{}", added[0]);
    assert!(!open, "no task");
}

/// Changes the chat's `workspace.json` in a killed home.
fn reseed(image: &Root, chat: &str, change: impl FnOnce(&mut Value)) {
    let file = image.path.join("chats").join(chat).join("workspace.json");
    let bytes = std::fs::read(&file).expect("workspace");
    let mut record: Value = serde_json::from_slice(&bytes).expect("json");
    change(&mut record);
    std::fs::write(&file, record.to_string()).expect("the record");
}

/// T-O7-78 (seeded with O2's `installing` stage, the one clone a restart makes `ready`): the chat still gets one `interruptedByRestart` and never starts (H10, G4).
#[tokio::test]
async fn t78_ready_after_the_restart() {
    let l = L::new("t78r");
    let mut c = l.d.ready().await;
    l.d.tt.push(pr(&pv()));
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
    let image = cut(&l, &chat, 0, Tasks::None);
    reseed(&image, &chat, |r| {
        r["state"] = json!("preparing");
        r["stage"] = json!("installing");
    });
    let (added, open, made) = after(&l, image, &chat, &[], "installing").await;
    never_started(&added, open);
    assert_eq!(made, "ready", "O2 R2");
}

/// T-O7-78 (seeded): a chat with no records whose clone had ended `failed` gets no error at a restart (H10).
#[tokio::test]
async fn t78_failed_clone_needs_no_error() {
    let l = L::new("t78f");
    let (image, chat) = killed_preparing(&l).await;
    reseed(&image, &chat, |r| r["state"] = json!("failed"));
    let (added, _, made) = after(&l, image, &chat, &[], "failed").await;
    assert!(added.is_empty(), "{added:#?}");
    assert_eq!(made, "failed");
}
