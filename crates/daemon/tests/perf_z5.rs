//! Perf PR 2B at the daemon (T-PERF-46, 50, 55 to 57, 65, 66; Z5.3, Z5.5 to Z5.7). Uses only what main has, so the same file runs on main.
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

mod perf_common;

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::ChatEvent;
use svapna_store::ChatId;
use tokio::io::AsyncWriteExt as _;

use h::Opts;
use perf_common::{
    Raw, Seed, flags, new_chat, obj, repaired_messages, replay, seed, start, task_state, user,
};

// T-PERF-50

fn flag_rows(seed: &Seed) -> Vec<(ChatId, bool, &'static str)> {
    let s = &seed.store;
    let mut rows = Vec::new();
    let mut add = |label: &'static str, want: bool, f: &dyn Fn(&ChatId)| {
        let id = new_chat(s);
        f(&id);
        rows.push((id, want, label));
    };
    let both = |id: &ChatId, task: &str, states: &[&str]| {
        s.append_message(id, &user("go", 1)).expect("user");
        for st in states {
            s.append_message_quiet(id, &task_state(task, st))
                .expect("state");
        }
    };
    add("a no records at all", false, &|_| {});
    add(
        "a2 one user message, nothing else (repair opens a task)",
        true,
        &|id| {
            s.append_message(id, &user("hello", 1)).expect("user");
        },
    );
    add("b running, no end", true, &|id| {
        both(id, "t1", &["running"]);
        s.append_task(id, &obj(json!({ "type": "startCommit", "taskId": "t1" })))
            .expect("t");
    });
    add("c finished", false, &|id| {
        both(id, "t1", &["running", "finished"]);
    });
    add("d discarded", false, &|id| {
        both(id, "t1", &["running", "discarded"]);
    });
    add("e legacy task, no clone", false, &|id| {
        both(id, "t1", &["running", "waiting"]);
        s.append_task(
            id,
            &obj(json!({ "taskId": "t1", "systemPromptVersion": 1, "requestSeq": 1 })),
        )
        .expect("t");
    });
    add("f ended chatDeleted", false, &|id| {
        both(id, "t1", &["running", "waiting"]);
        s.append_task(
            id,
            &obj(json!({ "type": "ended", "taskId": "t1", "at": "2026-12-01T00:00:00Z", "reason": "chatDeleted", "lastSeq": 3 })),
        )
        .expect("t");
    });
    add("h no tasks.jsonl, waiting", true, &|id| {
        both(id, "t1", &["running", "waiting"]);
    });
    add("i torn tasks.jsonl, stopped", true, &|id| {
        both(id, "t1", &["running", "stopped"]);
        s.append_task(id, &obj(json!({ "type": "startCommit", "taskId": "t1" })))
            .expect("t");
        let file = svapna_store::layout::tasks_path(&seed.root.path, id);
        let mut text = std::fs::read_to_string(&file).expect("read");
        text.push_str("{\"v\":1,\"type\":\"ended\",\"tas");
        std::fs::write(&file, text).expect("write");
    });
    add("j stopped", true, &|id| {
        both(id, "t1", &["running", "stopped"]);
    });
    add(
        "k waiting then a new task id with unknown state",
        true,
        &|id| {
            both(id, "t1", &["running", "waiting", "bogus"]);
        },
    );
    add(
        "m an unknown state alone (repair opens a task)",
        true,
        &|id| both(id, "t1", &["bogus"]),
    );
    rows
}

/// T-PERF-50: `chat.list`'s `openTask` equals what main answers, row by row, and for 50 mixed chats.
#[tokio::test]
async fn perf50_open_task_flags_equal_main() {
    let seed_home = seed("perf50");
    let rows = flag_rows(&seed_home);
    let mut mixed = Vec::new();
    for n in 0..50 {
        let id = new_chat(&seed_home.store);
        seed_home
            .store
            .append_message(&id, &user("go", 1))
            .expect("user");
        let (states, want): (&[&str], bool) = match n % 5 {
            0 => (&["running", "waiting"], true),
            1 => (&["running", "finished"], false),
            2 => (&["running", "stopped"], true),
            3 => (&["running", "discarded"], false),
            _ => (&[], true),
        };
        for st in states {
            seed_home
                .store
                .append_message_quiet(&id, &task_state("t1", st))
                .expect("state");
        }
        mixed.push((id, want, "mixed"));
    }
    let d = start(seed_home, &Opts::no_resume());
    let got = flags(&d).await;
    assert_eq!(got.len(), rows.len() + mixed.len());
    for (id, want, label) in rows.iter().chain(&mixed) {
        assert_eq!(got.get(id.as_str()), Some(want), "{label}");
    }
}

// T-PERF-46

fn types_of(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .map(|v| {
            format!(
                "{} {}",
                v["type"].as_str().unwrap_or("?"),
                v["state"].as_str().unwrap_or("")
            )
            .trim()
            .to_owned()
        })
        .collect()
}

/// T-PERF-46: repair at start on torn, no-newline and clean tails writes what main writes, and every file ends at a newline.
#[tokio::test]
async fn perf46_repair_after_each_tail_state() {
    let seed_home = seed("perf46");
    let root = seed_home.root.path.clone();
    let mut ids = Vec::new();
    for _ in 0..3 {
        let id = new_chat(&seed_home.store);
        seed_home
            .store
            .append_message(&id, &user("go", 1))
            .expect("user");
        seed_home
            .store
            .append_message(&id, &task_state("t1", "running"))
            .expect("state");
        seed_home
            .store
            .append_message(
                &id,
                &obj(json!({ "type": "messageStarted", "messageId": "019ad000-0000-7000-8000-0000000000aa", "role": "model" })),
            )
            .expect("started");
        ids.push(id);
    }
    let file = |id: &ChatId| root.join("chats").join(id.as_str()).join("messages.jsonl");
    let mut text = std::fs::read_to_string(file(&ids[0])).expect("read");
    text.push_str("{\"v\":1,\"seq\":4,\"type\":\"textDelta\",\"mes");
    std::fs::write(file(&ids[0]), text).expect("torn");
    let mut text = std::fs::read_to_string(file(&ids[1])).expect("read");
    text.pop();
    std::fs::write(file(&ids[1]), text).expect("no newline");
    let before: Vec<Vec<u8>> = ids
        .iter()
        .map(|id| std::fs::read(file(id)).expect("read"))
        .collect();
    let d = start(seed_home, &Opts::no_resume());
    let _ = flags(&d).await;
    let tail = |i: usize| types_of(&file(&ids[i]));
    let want = vec![
        "userMessage",
        "taskState running",
        "messageStarted",
        "messageEnded",
        "error",
        "taskState stopped",
    ];
    for (i, id) in ids.iter().enumerate() {
        let got = tail(i);
        println!("chat {i}: {got:?}");
        assert!(
            std::fs::read(file(id)).expect("read").ends_with(b"\n"),
            "chat {i} ends at a newline"
        );
        assert!(
            got.starts_with(
                &want[..3]
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect::<Vec<_>>()
            ),
            "chat {i}: {got:?}"
        );
    }
    assert_eq!(tail(0), tail(2), "the torn chat repairs as the clean one");
    assert_eq!(
        tail(1),
        tail(2),
        "the no-newline chat repairs as the clean one"
    );
    let torn = std::fs::read_to_string(format!("{}.torn", file(&ids[0]).display())).expect(".torn");
    assert!(torn.contains("{\"v\":1,\"seq\":4,\"type\":\"textDelta\",\"mes"));
    assert!(!Path::new(&format!("{}.torn", file(&ids[1]).display())).exists());
    assert!(!Path::new(&format!("{}.torn", file(&ids[2]).display())).exists());
    let after = std::fs::read(file(&ids[2])).expect("read");
    assert!(
        after.starts_with(&before[2]),
        "the repair only appends to the clean file"
    );
    let _ = want;
}

// T-PERF-55, 57

fn event_variants() -> Vec<Value> {
    let m = "019ad000-0000-7000-8000-00000000000b";
    vec![
        json!({ "type": "userMessage", "messageId": m, "spans": [{ "text": "caf\u{e9} \u{1f600} \"q\" \\ \u{2028}", "origin": "typed" }, { "text": "p", "origin": "pasted" }], "author": "user" }),
        json!({ "type": "messageStarted", "messageId": m, "role": "model" }),
        json!({ "type": "textDelta", "messageId": m, "partIndex": 0, "text": "line\nbreak\ttab \u{7} ctrl" }),
        json!({ "type": "partEnd", "messageId": m, "partIndex": 0, "text": "whole", "provider": { "sig": "abc" } }),
        json!({ "type": "toolCall", "messageId": m, "partIndex": 1, "callId": "c1", "name": "read_file", "args": { "path": "a.txt", "z": [1, 2], "b": { "y": 1, "a": 2 } }, "provider": { "id": "g1" } }),
        json!({ "type": "toolResult", "callId": "c1", "name": "read_file", "outcome": "ok", "display": "read 3 lines", "modelCopy": { "text": "x" } }),
        json!({ "type": "messageEnded", "messageId": m, "finishReason": "STOP" }),
        json!({ "type": "retrying", "attempt": 2, "waitSeconds": 1.5, "reason": "rateLimited" }),
        json!({ "type": "layer1Reask", "attempt": 1, "error": "bad call" }),
        json!({ "type": "taskState", "taskId": "t1", "state": "running" }),
        json!({ "type": "taskState", "taskId": "t1", "state": "stopped", "reason": "userStopped" }),
        json!({ "type": "error", "kind": "quotaExhausted", "message": "no more" }),
        json!({ "type": "cancelRequested", "taskId": "t1" }),
        json!({ "type": "resumed", "taskId": "t1", "cause": "restart" }),
        json!({ "type": "harnessNote", "taskId": "t1", "text": "note", "kind": "reminder" }),
        json!({ "type": "permissionAsked", "askId": "a1", "callId": "c1", "tool": "write_file", "summary": "write x", "reasons": ["alwaysAsk"], "description": "d", "alwaysAllow": null }),
        json!({ "type": "permissionAnswered", "askId": "a1", "answer": "allowOnce", "ruleId": "r1" }),
        json!({ "type": "permissionCancelled", "askId": "a2" }),
        json!({ "type": "permissionRuleUndone", "askId": "a1", "ruleId": "r1" }),
        json!({ "type": "initGitOffered", "askId": "a3", "callId": "c2", "folder": "C:\\work" }),
        json!({ "type": "modeChanged", "mode": "ask" }),
        json!({ "type": "taskFinished", "taskId": "t1", "by": "agent", "closedAs": "done", "commit": "abc123", "filesChanged": 2, "checks": "noneRan", "flags": ["branchSwitched"] }),
        json!({ "type": "taskDiscarded", "taskId": "t2", "filesDiscarded": 1, "flags": [] }),
        json!({ "type": "taskBroughtBack", "taskIds": ["t1"], "paths": ["a.txt"], "branch": "main" }),
        json!({ "type": "taskBringBackHeld", "taskIds": ["t1"], "reason": "changedSince", "paths": ["a.txt"], "detail": "d", "savedTo": "s" }),
        json!({ "type": "taskBringBackHeld", "taskIds": ["t1"], "reason": "clash", "paths": ["a.txt"], "clashes": [{ "path": "a.txt", "kind": "changed", "mine": "1f", "theirs": null }], "total": 2, "others": 1 }),
        json!({ "type": "taskBroughtBack", "taskIds": ["t1"], "paths": ["a.txt"], "branch": "main", "kept": ["b.txt"], "replaced": ["a.txt"], "backupDir": "d", "backupUntil": "2026-12-10T10:30:00.000Z", "nothingWritten": true }),
        json!({ "type": "caughtUp", "branch": "x", "headCommit": "2e", "at": "2026-12-25T10:42:00.000Z", "base": "3d", "added": [], "changed": ["a.txt"], "deleted": [], "totals": { "added": 0, "changed": 1, "deleted": 0, "leftOut": 1 }, "leftOut": [{ "path": ".env", "reason": "secret" }], "moved": { "from": { "branch": "main", "headCommit": "1f" }, "to": { "branch": "x", "headCommit": "2e" } } }),
        json!({ "type": "catchUpSkipped", "reason": "locked", "since": "2026-12-25T10:00:00.000Z", "at": "2026-12-25T10:42:00.000Z", "paths": ["a.txt"] }),
        json!({ "type": "folderBranch", "branch": null, "headCommit": "2e", "at": "2026-12-25T10:42:00.000Z", "chatBranch": { "branch": "main", "headCommit": "1f" }, "chatBranchGone": false }),
        json!({ "type": "chatMoved", "branch": "x", "headCommit": "2e", "at": "2026-12-25T10:42:00.000Z" }),
        json!({ "type": "taskBringBackHeld", "taskIds": ["t1"], "reason": "otherBranch", "paths": [], "folderBranch": { "branch": "x", "headCommit": "2e" }, "chatBranch": { "branch": "main", "headCommit": "1f" }, "chatBranchGone": true }),
        json!({ "type": "textDelta", "messageId": m, "partIndex": 0, "text": "x".repeat(1_000_000) }),
        json!({ "type": "taskState", "taskId": "t1", "state": "waiting" }),
    ]
}

fn expected_event(record: &Value) -> Option<Value> {
    let mut body = record.as_object()?.clone();
    body.remove("v");
    body.remove("seq");
    body.remove("storedAt");
    serde_json::from_value::<ChatEvent>(Value::Object(body))
        .ok()
        .and_then(|e| serde_json::to_value(e).ok())
}

/// T-PERF-55 and 57: every stored event kind replays as the JSON the old path made, key order is the struct's, and records that are not events are skipped as before.
#[tokio::test]
async fn perf55_replay_lines_equal_the_old_serialization_for_every_event_kind() {
    let seed_home = seed("perf55");
    let id = new_chat(&seed_home.store);
    let variants = event_variants();
    for v in &variants {
        seed_home
            .store
            .append_message_quiet(&id, &obj(v.clone()))
            .expect("append");
    }
    let junk = [
        json!({ "type": "bogusKind", "x": 1 }),
        json!({ "type": "textDelta", "messageId": "m", "partIndex": "zero", "text": "wrong typed" }),
        json!({ "type": "bringBackStarted", "taskIds": ["t1"] }),
        json!({ "type": "partEnd", "messageId": "m" }),
    ];
    for j in &junk {
        seed_home
            .store
            .append_message_quiet(&id, &obj(j.clone()))
            .expect("junk");
    }
    let tail = task_state("t1", "waiting");
    seed_home
        .store
        .append_message_quiet(&id, &tail)
        .expect("tail");
    let d = start(seed_home, &Opts::no_resume());
    let stored = repaired_messages(&d, id.as_str()).await;
    let want: Vec<(u64, Value)> = stored
        .iter()
        .filter_map(|r| Some((r["seq"].as_u64()?, expected_event(r)?)))
        .collect();
    assert!(
        want.len() >= variants.len() - 1,
        "the variants are all events: {}",
        want.len()
    );
    assert!(want.len() < stored.len(), "the junk is not");
    let lines = replay(&d, &id, want.len() as u64 + 5).await;
    let got_seqs: Vec<u64> = lines
        .iter()
        .map(|l| {
            serde_json::from_str::<Value>(l).expect("json")["params"]["seq"]
                .as_u64()
                .expect("seq")
        })
        .collect();
    let want_seqs: Vec<u64> = want.iter().map(|(s, _)| *s).collect();
    assert_eq!(
        got_seqs,
        want_seqs,
        "only events replay: stored {:?}",
        stored
            .iter()
            .map(|r| (r["seq"].clone(), r["type"].clone()))
            .collect::<Vec<_>>()
    );
    for (line, (seq, event)) in lines.iter().zip(&want) {
        assert!(!line.contains('\n') && !line.contains('\r'));
        let parsed: Value = serde_json::from_str(line).expect("json line");
        let time = stored
            .iter()
            .find(|r| r["seq"] == *seq)
            .and_then(|r| r.get("storedAt"));
        let mut old = json!({
            "jsonrpc": "2.0",
            "method": "chat.event",
            "params": { "chatId": id.as_str(), "seq": seq, "event": event },
        });
        if let Some(time) = time {
            old["params"]["storedAt"] = time.clone();
        }
        assert_eq!(parsed, old, "seq {seq}");
        let want_head = format!(
            "\"params\":{{\"chatId\":\"{}\",\"seq\":{seq},\"event\":{{",
            id.as_str()
        );
        assert!(
            line.contains(&want_head),
            "struct key order, seq {seq}: {}",
            line.chars().take(120).collect::<String>()
        );
    }
    let again = replay(&d, &id, want.len() as u64 + 5).await;
    assert_eq!(again, lines, "a second replay sends the same lines");
    let after = d.messages(id.as_str());
    assert_eq!(after, stored, "the replay stores nothing");
}

/// T-PERF-56: what a client saw live equals what a late subscriber replays, with no stored-only field in either.
#[tokio::test]
async fn perf56_live_equals_replayed() {
    let f = fixture::F0::new("perf56");
    let d = h::start("perf56", &Opts::no_resume());
    d.tt.push(support::turn(
        &[
            support::text("Looking."),
            support::call("list", &json!({})),
            support::call("read_file", &json!({ "path": "README.md" })),
        ],
        "STOP",
    ));
    d.tt.push(support::say("It says hi."));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let live = d.run(&mut c, &chat, "hi").await;
    h::settle(&d, &chat).await;
    let id = ChatId::parse(&chat).expect("chat id");
    let stored = d.messages(&chat);
    let lines = replay(&d, &id, stored.len() as u64 + 2).await;
    let replayed: Vec<Value> = lines
        .iter()
        .map(|l| serde_json::from_str::<Value>(l).expect("json"))
        .collect();
    assert!(replayed.len() >= live.len());
    for (seq, event) in &live {
        let found = replayed
            .iter()
            .find(|r| r["params"]["seq"].as_u64() == Some(*seq))
            .unwrap_or_else(|| panic!("seq {seq} was not replayed"));
        assert_eq!(&found["params"]["event"], event, "seq {seq}");
        for field in ["provider", "modelCopy", "author"] {
            assert!(
                found["params"]["event"].get(field).is_none(),
                "{field} leaked"
            );
        }
        assert!(event.get("provider").is_none() && event.get("modelCopy").is_none());
    }
    let seqs: Vec<u64> = replayed
        .iter()
        .map(|r| r["params"]["seq"].as_u64().expect("seq"))
        .collect();
    let mut sorted = seqs.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(seqs, sorted, "no gap order change or duplicate");
    d.check_all(&chat, &live);
}

// T-PERF-65

/// T-PERF-65: every request on a real pipe is answered once, in order, whether it arrives in one write, in single bytes or split mid-character; an oversized line closes the connection.
#[tokio::test]
async fn perf65_pipe_answers_once_in_order() {
    let d = h::start("perf65", &Opts::no_resume());
    let mut raw = Raw::open(&d).await;
    let mut all = Vec::new();
    for n in 0..10_000_u64 {
        let line = json!({ "jsonrpc": "2.0", "id": 1000 + n, "method": "chat.list", "params": {} });
        all.extend_from_slice(line.to_string().as_bytes());
        all.push(b'\n');
    }
    raw.pipe.write_all(&all).await.expect("write");
    for n in 0..10_000_u64 {
        let line = raw.reply().await;
        let v: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(v["id"], json!(1000 + n), "answer {n} in order");
        assert!(v.get("result").is_some(), "{line}");
    }
    let mut bytes = Vec::new();
    for n in 0..300_u64 {
        let line =
            json!({ "jsonrpc": "2.0", "id": 50_000 + n, "method": "chat.list", "params": {} });
        bytes.extend_from_slice(line.to_string().as_bytes());
        bytes.push(b'\n');
    }
    for b in &bytes {
        raw.pipe
            .write_all(std::slice::from_ref(b))
            .await
            .expect("byte");
    }
    for n in 0..300_u64 {
        let v: Value = serde_json::from_str(&raw.reply().await).expect("json");
        assert_eq!(v["id"], json!(50_000 + n));
    }
    let line = json!({ "jsonrpc": "2.0", "id": 77, "method": "chat.list", "params": { "note": "caf\u{e9} \u{1f600}" } }).to_string();
    let at = line.find('\u{1f600}').expect("emoji") + 2;
    raw.pipe
        .write_all(&line.as_bytes()[..at])
        .await
        .expect("first half");
    tokio::time::sleep(Duration::from_millis(50)).await;
    raw.pipe
        .write_all(&line.as_bytes()[at..])
        .await
        .expect("second half");
    raw.pipe.write_all(b"\n").await.expect("nl");
    let v: Value = serde_json::from_str(&raw.reply().await).expect("json");
    assert_eq!(v["id"], json!(77));
    assert!(v.get("result").is_some());
    let big = vec![b'x'; 16 * 1024 * 1024 + 1];
    let _ = raw.pipe.write_all(&big).await;
    let _ = raw.pipe.write_all(b"\n").await;
    let answer = raw
        .try_reply(Duration::from_secs(20))
        .await
        .expect("an error answer");
    let v: Value = serde_json::from_str(&answer).expect("json");
    assert_eq!(v["error"]["code"], json!(-32700), "{answer}");
    assert_eq!(v["id"], Value::Null);
    assert!(
        raw.try_reply(Duration::from_secs(5)).await.is_none(),
        "the connection is closed"
    );
}

// T-PERF-66

/// T-PERF-66: bring-back repair finds the events main finds in a transcript of mixed records.
#[tokio::test]
async fn perf66_missing_events_as_main() {
    let seed_home = seed("perf66");
    let s = &seed_home.store;
    let id = new_chat(s);
    for n in 0..2000_u64 {
        let body = match n % 5 {
            0 => user(&"big ".repeat(200), n),
            1 => obj(
                json!({ "type": "textDelta", "messageId": "m", "partIndex": 0, "text": "x".repeat(500) }),
            ),
            2 => obj(json!({ "type": "bogusKind", "taskIds": 5 })),
            3 => obj(
                json!({ "type": "userMessage", "taskIds": ["poison"], "paths": 7, "spans": "not spans" }),
            ),
            _ => task_state("t1", "waiting"),
        };
        s.append_message_quiet(&id, &body).expect("record");
    }
    let stored = |v: Value| {
        s.append_message_quiet(&id, &obj(v)).expect("stored event");
    };
    stored(
        json!({ "type": "taskBroughtBack", "taskIds": ["b1"], "paths": ["a.txt"], "branch": "main" }),
    );
    stored(
        json!({ "type": "taskBringBackHeld", "taskIds": ["h1"], "reason": "changedSince", "paths": ["a.txt"] }),
    );
    stored(json!({ "type": "taskBroughtBack", "taskIds": "wrong typed" }));
    let task = |v: Value| s.append_task(&id, &obj(v)).expect("task record");
    task(json!({ "type": "broughtBack", "taskIds": ["b1"], "paths": ["a.txt"], "branch": "main" }));
    task(
        json!({ "type": "broughtBack", "taskIds": ["b2"], "paths": ["a.txt", "b.txt"], "branch": "dev" }),
    );
    task(
        json!({ "type": "bringBackHeld", "taskIds": ["h1"], "reason": "changedSince", "paths": ["a.txt"] }),
    );
    task(
        json!({ "type": "bringBackHeld", "taskIds": ["h2"], "reason": "applyFailed", "paths": ["c.txt"], "detail": "d", "savedTo": "s" }),
    );
    task(json!({ "type": "broughtBack", "taskIds": ["b3"], "paths": 5 }));
    task(json!({ "type": "bringBackHeld", "taskIds": ["h3"], "reason": "nonsense", "paths": [] }));
    task(json!({ "type": "bringBackStarted", "taskIds": ["s1"] }));
    let events = svapna_agent::workspace::missing_events(s, &id).expect("missing events");
    let got = serde_json::to_string(&events).expect("json");
    println!("missing_events: {got}");
    let again = svapna_agent::workspace::missing_events(s, &id).expect("again");
    assert_eq!(
        serde_json::to_string(&again).expect("json"),
        got,
        "deterministic"
    );
    assert_eq!(got, EXPECTED_MISSING, "events as main finds them");
}

const EXPECTED_MISSING: &str = r#"[{"type":"taskBroughtBack","taskIds":["b2"],"paths":["a.txt","b.txt"],"branch":"dev"},{"type":"taskBringBackHeld","taskIds":["h2"],"reason":"applyFailed","paths":["c.txt"],"detail":"d","savedTo":"s"},{"type":"taskBroughtBack","taskIds":["b3"],"paths":[]}]"#;
