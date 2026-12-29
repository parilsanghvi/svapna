//! Perf PR 2B at the daemon, through the store's and the daemon's test-only seams (T-PERF-49, 50, 52, 58; Z5.3, Z5.4, Z5.5).
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    reason = "the shared harnesses use plain formatting and short names"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "each test file uses part of the harness")]
#[path = "p1_5/h.rs"]
mod h;
#[expect(dead_code, reason = "each test file uses part of the harness")]
#[path = "p1_4/support.rs"]
mod support;

#[expect(dead_code, reason = "this file uses part of the helpers")]
mod perf_common;

use std::os::windows::fs::OpenOptionsExt as _;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::{ChatEvent, TaskRunState};
use svapna_store::ChatId;

use h::Opts;
use perf_common::{flags, new_chat, obj, repaired_messages, seed, start, task_state, user};

fn reference_mark(records: &[Value]) -> Option<(String, TaskRunState)> {
    let mut mark = None;
    for r in records {
        if r["type"] != "taskState" {
            continue;
        }
        let state = serde_json::from_value::<TaskRunState>(r["state"].clone()).ok();
        if let (Some(task), Some(state)) = (r["taskId"].as_str(), state) {
            mark = Some((task.to_owned(), state));
        }
    }
    mark
}

/// T-PERF-49: the repair records appended at start (quiet appends) move the mark, and `chat.list` agrees.
#[tokio::test]
async fn perf49_quiet_repair_appends_update_the_mark() {
    let seed_home = seed("perf49");
    let s = &seed_home.store;
    let open = new_chat(s);
    s.append_message(&open, &user("go", 1)).expect("user");
    s.append_message(&open, &task_state("t1", "running"))
        .expect("state");
    s.append_message(
        &open,
        &obj(json!({ "type": "messageStarted", "messageId": "019ad000-0000-7000-8000-0000000000aa", "role": "model" })),
    )
    .expect("started");
    let ended = new_chat(s);
    s.append_message(&ended, &user("go", 1)).expect("user");
    s.append_message(&ended, &task_state("t1", "running"))
        .expect("state");
    s.append_message(&ended, &task_state("t1", "waiting"))
        .expect("state");
    s.append_task(
        &ended,
        &obj(json!({ "type": "ended", "taskId": "t1", "at": "2026-12-01T00:00:00Z", "reason": "chatDeleted", "lastSeq": 3 })),
    )
    .expect("ended");
    let d = start(seed_home, &Opts::no_resume());
    let after_open = repaired_messages(&d, open.as_str()).await;
    let _ = repaired_messages(&d, ended.as_str()).await;
    let got = flags(&d).await;
    assert_eq!(got.get(open.as_str()), Some(&true));
    assert_eq!(got.get(ended.as_str()), Some(&false));
    let store = d.daemon.store();
    assert_eq!(
        store.held_task_mark(&open),
        reference_mark(&after_open),
        "the mark includes the repair record"
    );
    assert_eq!(
        store.held_task_mark(&open),
        Some(("t1".to_owned(), TaskRunState::Stopped))
    );
    assert_eq!(
        store.held_task_mark(&ended),
        Some(("t1".to_owned(), TaskRunState::Waiting))
    );
    assert_eq!(
        store.last_task_mark(&open).expect("mark"),
        store.held_task_mark(&open)
    );
}

/// T-PERF-50: with the chats warm, `chat.list` answers its flags while every transcript is locked against reading.
#[tokio::test]
async fn perf50_list_does_not_read_the_transcript() {
    let seed_home = seed("perf50b");
    let s = &seed_home.store;
    let mut want = Vec::new();
    for (states, open) in [
        (&["running", "waiting"][..], true),
        (&["running", "finished"][..], false),
        (&["running", "stopped"][..], true),
        (&["running", "discarded"][..], false),
    ] {
        let id = new_chat(s);
        s.append_message(&id, &user("go", 1)).expect("user");
        for st in states {
            s.append_message(&id, &task_state("t1", st)).expect("state");
        }
        want.push((id, open));
    }
    let d = start(seed_home, &Opts::no_resume());
    let store = d.daemon.store();
    let mut held = Vec::new();
    for (id, _) in &want {
        let _ = repaired_messages(&d, id.as_str()).await;
        store.chat_meta(id).expect("warm");
        let file = d.chat_dir(id.as_str()).join("messages.jsonl");
        held.push(
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&file)
                .expect("lock the transcript"),
        );
    }
    let got = flags(&d).await;
    assert_eq!(got.len(), want.len(), "no chat left out of the list");
    for (id, open) in &want {
        assert_eq!(got.get(id.as_str()), Some(open), "{id}");
    }
    drop(held);
}

/// T-PERF-52 (daemon row): a chat folder removed mid-run fails the run, the daemon stays up, and nothing recreates the folder.
#[tokio::test]
async fn perf52_folder_removed_mid_run() {
    let f = fixture::F0::new("perf52");
    let d = h::start("perf52", &Opts::no_resume());
    d.tt.push(
        support::Reply::sse(&[
            support::chunk(&[support::text("first part")], None),
            support::chunk(&[support::text(" second part")], None),
            support::chunk(&[], Some("STOP")),
        ])
        .with_step(1, support::Step::Wait(Duration::from_millis(1500))),
    );
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let r = d.send(&mut c, &chat, "hi").await;
    assert!(r.get("result").is_some(), "{r}");
    let first = c
        .chat_event(&chat, Duration::from_secs(10))
        .await
        .expect("an event");
    println!("first event: {first}");
    let folder = d.chat_dir(&chat);
    std::fs::remove_dir_all(&folder).expect("remove the chat folder");
    let deadline = Instant::now() + Duration::from_secs(30);
    while d.daemon.running_tasks() > 0 {
        assert!(Instant::now() < deadline, "the run never ended");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(d.daemon.is_running(), "the daemon is still up");
    let left: Vec<String> = std::fs::read_dir(&folder).map_or_else(
        |_| Vec::new(),
        |r| {
            r.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        },
    );
    println!("left in the folder: {left:?}");
    assert!(
        left.iter().all(|n| n == "meta.json"),
        "a jsonl append recreated the folder: {left:?}"
    );
    let meta: Value = std::fs::read_to_string(folder.join("meta.json")).map_or(Value::Null, |t| {
        serde_json::from_str(&t).unwrap_or(Value::Null)
    });
    println!("meta after the run: {meta}");
    assert_ne!(meta["state"], "running", "the run ended");
    let _ = flags(&d).await;
}

/// T-PERF-58: a line that cannot be serialized is not sent, the next event is, and the run state still updates.
#[tokio::test]
async fn perf58_serialization_failure_sends_nothing_and_updates_the_run_state() {
    let f = fixture::F0::new("perf58");
    let d = h::start("perf58", &Opts::no_resume());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let id = ChatId::parse(&chat).expect("id");
    let sub = h::subscribe(&mut c, &chat, 0).await;
    assert!(sub.get("result").is_some(), "{sub}");
    let event = |state| ChatEvent::TaskState {
        task_id: "t9".to_owned(),
        state,
        reason: None,
    };
    d.daemon
        .publish_unserializable(&id, 5, &event(TaskRunState::Running));
    assert!(
        c.quiet(&chat, Duration::from_millis(400)).await,
        "nothing was sent"
    );
    assert_eq!(
        flags(&d).await.get(chat.as_str()),
        Some(&true),
        "open_task from the failed running event"
    );
    d.daemon
        .publish_unserializable(&id, 6, &event(TaskRunState::Finished));
    assert!(c.quiet(&chat, Duration::from_millis(400)).await);
    assert_eq!(
        flags(&d).await.get(chat.as_str()),
        Some(&false),
        "open_task from the failed finished event"
    );
    d.tt.push(support::say("hello back"));
    let events = d.run(&mut c, &chat, "hello").await;
    assert!(
        events.iter().any(|(_, e)| e["type"] == "textDelta"),
        "the connection still gets events"
    );
    assert!(d.daemon.is_running());
}
