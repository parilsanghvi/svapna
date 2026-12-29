//! A task's usage from real calls and at every end (US): U2-32, 33 and 35.

use serde_json::{Value, json};

use crate::w::*;

/// US2 by the test's own sum over the meter's rows of `task` for the agent.
fn by_rows(rows: &[Value], task: &str) -> Value {
    let ours: Vec<&Value> = rows
        .iter()
        .filter(|r| r["owner"] == task && r["role"] == "wake")
        .collect();
    let keys = ["inputTokens", "cachedInputTokens", "outputTokens"];
    let count = |r: &&Value| r["calls"].as_u64().expect("calls");
    let mut out = json!({ "calls": ours.iter().map(count).sum::<u64>() });
    for key in keys {
        let known: Vec<u64> = ours.iter().filter_map(|r| r[key].as_u64()).collect();
        out[key] = if known.is_empty() && !ours.is_empty() {
            Value::Null
        } else {
            json!(known.iter().sum::<u64>())
        };
    }
    let unknown: u64 = ours
        .iter()
        .filter(|r| keys.iter().any(|key| r[*key].is_null()))
        .map(count)
        .sum();
    if unknown > 0 {
        out["unknownCalls"] = json!(unknown);
    }
    out
}

/// A model's answer that comes with no token counts.
fn unmetered(text: &str) -> Reply {
    let mut last = chunk(&[], Some("STOP"));
    last.as_object_mut()
        .expect("a chunk")
        .remove("usageMetadata");
    Reply::sse(&[chunk(&[crate::w::text(text)], None), last])
}

fn invalid() -> Reply {
    let body = json!({ "error": { "code": 400, "status": "INVALID_ARGUMENT", "message": "no" } });
    Reply::error(400, &body)
}

/// U2-32: a good call, a retried one, one cut mid-stream and one that fails for good all count, the known tokens add up, and no other task's or chat's rows are in the sum.
#[tokio::test]
async fn u32_from_real_calls() {
    let g = G::new("u32");
    let mut c = g.d.client().await;
    let other = g.chat(&mut c).await;
    g.task(&mut c, &other, []).await;
    let chat = g.chat(&mut c).await;
    g.task(&mut c, &chat, []).await;
    idle(&mut c, &chat.id).await;
    let first = g.task_id(&chat);

    let cut = Reply::sse(&[chunk(&[text("Part")], None)]).with_step(1, Step::Fail);
    for replies in [
        vec![calls(&[ed("src/b.txt", "b2", "B2")]), quick_503(), cut],
        vec![invalid()],
        vec![fin("done")],
    ] {
        g.d.tt.push_all(replies);
        g.go(&mut c, &chat).await;
        idle(&mut c, &chat.id).await;
        assert_eq!(g.d.tt.remaining(), 0, "unused replies");
    }
    let task = g.task_id(&chat);
    assert_ne!(task, first);
    let done = g.task_finished(&chat);
    assert_eq!(done["taskId"], task);
    let rows = g.d.meter();
    let want = by_rows(&rows, &task);
    assert_eq!(done["usage"]["agent"], want, "{rows:#?}");
    assert!(want["calls"].as_u64() >= Some(4), "{want}");
    assert!(want["unknownCalls"].as_u64() >= Some(1), "{want}");
    for key in ["inputTokens", "cachedInputTokens", "outputTokens"] {
        assert!(want[key].as_u64().is_some(), "{key}: {want}");
        assert_eq!(done["usage"]["judge"][key], 0, "{done}");
    }
    let earlier = &recs(&g.d, &chat.id, "taskFinished")[0];
    assert_eq!(earlier["usage"]["agent"], by_rows(&rows, &first));
    assert_eq!(earlier["usage"]["agent"].get("unknownCalls"), None);
    g.audit(&chat, &[]);
}

/// U2-33: every end of a task gives the usage by the same rule, and no stored line has an invented 0.
#[tokio::test]
async fn u33_at_every_end() {
    let g = G::new("u33");
    let mut c = g.d.client().await;
    g.d.tt.route(|request| {
        last_text(request)
            .contains("haven't called finish_task")
            .then(|| unmetered("still stopping"))
    });
    for end in ["finish_task", "markDone", "anyway", "close", "discard"] {
        for known in [true, false] {
            let at = format!("{end}, a call with counts: {known}");
            let chat = g.chat(&mut c).await;
            g.mode(&mut c, &chat, "acceptEdits").await;
            let config = match end {
                "anyway" => allowing(0, cfg(vec![fail("lint")], vec![])),
                _ => cfg(vec![], vec![]),
            };
            g.set(&mut c, &chat, &config).await;
            std::fs::write(chat.clone.join("src").join("new.txt"), "new\n").expect("a file");
            if known {
                g.d.tt.push(calls(&[ed("src/a.txt", "a2", "A2")]));
            }
            g.d.tt.push(unmetered("Part"));
            g.go(&mut c, &chat).await;
            idle(&mut c, &chat.id).await;
            let mut kind = "taskFinished";
            let r = match end {
                "finish_task" | "anyway" => {
                    let mut last = chunk(&[], Some("STOP"));
                    last.as_object_mut()
                        .expect("a chunk")
                        .remove("usageMetadata");
                    let turn = Reply::sse(&[chunk(&[finish("x")], None), last]);
                    g.d.tt.push(turn);
                    g.go(&mut c, &chat).await;
                    idle(&mut c, &chat.id).await;
                    if end == "anyway" {
                        g.answer_card(&mut c, &chat, "markDone").await
                    } else {
                        json!({ "result": {} })
                    }
                }
                "discard" => {
                    kind = "taskDiscarded";
                    sent(&mut c, "task.discard", &json!({ "chatId": chat.id })).await
                }
                _ => {
                    let method = format!("task.{end}");
                    sent(&mut c, &method, &json!({ "chatId": chat.id })).await
                }
            };
            assert!(r.get("result").is_some(), "{at}: {r}");
            assert_eq!(g.d.tt.remaining(), 0, "{at}: unused replies");
            let done = recs(&g.d, &chat.id, kind).pop().expect("the end");
            let want = by_rows(&g.d.meter(), &g.task_id(&chat));
            assert_eq!(done["usage"]["agent"], want, "{at}");
            assert_eq!(want["inputTokens"].is_null(), !known, "{at}: {want}");
            assert!(want["unknownCalls"].as_u64() >= Some(1), "{at}: {want}");
            for file in ["messages.jsonl", "tasks.jsonl"] {
                let path = g.d.chat_dir(&chat.id).join(file);
                let stored = std::fs::read_to_string(path).expect("the records");
                assert!(!stored.contains("\"unknownCalls\":0"), "{at}: {file}");
            }
        }
    }
}

/// U2-35: a task closed before this keeps its stored nulls, though the meter has the counts of some of its calls.
#[tokio::test]
async fn u35_an_older_task_keeps_its_nulls() {
    let g = G::new("u35");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.task(&mut c, &chat, []).await;
    g.settled(&chat).await;
    drop(c);
    let nulls = json!({
        "calls": 2, "inputTokens": null, "cachedInputTokens": null, "outputTokens": null,
    });
    let g = g
        .restart(|home| {
            rewrite(home, &chat.id, "messages.jsonl", |r| {
                older(r);
                if r["type"] == "taskFinished" {
                    r["usage"]["agent"] = nulls.clone();
                }
            });
        })
        .await;
    assert_eq!(by_rows(&g.d.meter(), &g.task_id(&chat))["inputTokens"], 20);
    let mut c = g.d.client().await;
    let got = get(&mut c, &chat.id).await;
    let events = got["events"].as_array().expect("events").iter();
    let done = events
        .map(|e| &e["event"])
        .find(|e| e["type"] == "taskFinished")
        .expect("taskFinished");
    assert_eq!(done["usage"]["agent"], nulls);
    assert_eq!(done.get("files"), None);
    assert_eq!(done["filesChanged"], 1);
}
