//! O0-P in the daemon, from o0p-system-prompt-tests.md: T-O0P-07 to 09 [D] and 13 to 18.

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;

/// `finish_task`'s declaration as sent, checked by hand against O0-P 3a, for O6 to keep byte for byte (O6 P9).
const DECLARATION: &str = include_str!("../../../agent/tests/fixtures/o0p/finish-task.json");

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

fn finr(summary: &str, review: &Value) -> Value {
    call(
        "finish_task",
        &json!({ "summary": summary, "review": review }),
    )
}

fn good() -> Value {
    json!({ "level": "inspect", "reason": "It could lose data." })
}

fn system(req: &Req) -> &str {
    req.body["systemInstruction"]["parts"][0]["text"]
        .as_str()
        .expect("system text")
}

/// `v` without its ids and times, at any depth.
fn timeless(v: &Value) -> Value {
    match v {
        Value::Object(m) => m
            .iter()
            .filter(|(k, _)| {
                !matches!(
                    k.as_str(),
                    "taskId" | "commit" | "startCommit" | "at" | "storedAt"
                )
            })
            .map(|(k, v)| (k.clone(), timeless(v)))
            .collect(),
        other => other.clone(),
    }
}

/// v9 as sent, read from the file by the test.
fn prompt() -> String {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../agent/prompts/system.md"
    ))
    .expect("system.md");
    let text = source.strip_prefix("version: 9\n").expect("version 9");
    text.trim_end().to_owned()
}

/// T-O0P-07, 08, 09 [D] (A11, O1 X6, 3a, O6 P9): with no project settings the first request sends v9 alone, and `finish_task`'s declaration byte for byte.
#[tokio::test]
async fn t07_t08_t09_first_request() {
    let w = world("o0p07");
    let d = start(&w, "p25-o0p07", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(say("hi"));
    let _ = go(&d, &mut c, &chat).await;
    let req = &d.tt.model_requests()[0];
    assert_eq!(system(req), prompt());
    let raw = String::from_utf8(req.raw.clone()).expect("utf-8");
    assert_eq!(raw.matches(DECLARATION.trim_end()).count(), 1, "{raw}");
}

/// T-O0P-13 (3a, P1.4 V2): a refused review runs nothing, the model gets the exact error, and the task stays open for a corrected call.
#[tokio::test]
async fn t13_refused_review() {
    let w = world("o0p13");
    let d = start(&w, "p25-o0p13", &Opts::default());
    let mut c = d.client().await;
    let rows = [
        (
            json!({ "level": "approve", "reason": " \n\t" }),
            Some("at /review/reason: the reason is only whitespace"),
        ),
        (
            json!({ "level": "approve", "reason": "\u{1f9ea}".repeat(501) }),
            None,
        ),
        (json!({ "level": "auto", "reason": "It is small." }), None),
    ];
    for (bad, text) in rows {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        let n = d.tt.model_requests().len();
        d.tt.push_all([
            calls(&[wr("src/x.txt", "x\n"), finr("done", &bad)]),
            calls(&[wr("src/x.txt", "x\n"), finr("done", &good())]),
        ]);
        let ev = go(&d, &mut c, &chat).await;
        let rs = results_of(&d, &chat);
        assert_eq!(rs.len(), 4, "{rs:?}");
        assert_eq!(
            (rs[0].0.as_str(), rs[0].1.as_str()),
            ("write_file", "notRun")
        );
        assert!(
            rs[0]
                .2
                .starts_with("not run: another call in this turn was invalid"),
            "{rs:?}"
        );
        assert_eq!(
            (rs[1].0.as_str(), rs[1].1.as_str()),
            ("finish_task", "error")
        );
        assert!(
            rs[1]
                .2
                .starts_with("invalid arguments for finish_task: at /review/"),
            "{rs:?}"
        );
        if let Some(text) = text {
            assert_eq!(
                rs[1].2,
                format!("invalid arguments for finish_task: {text}")
            );
        }
        let reqs = d.tt.model_requests();
        assert_eq!(reqs.len(), n + 2);
        for (name, text) in [("write_file", &rs[0].2), ("finish_task", &rs[1].2)] {
            let sent = response_text(&reqs[n + 1], name);
            assert_eq!(sent.len(), 1);
            let sent: Value = serde_json::from_str(&sent[0]).expect("json");
            assert!(
                sent.to_string().contains(&json!(text).to_string()),
                "{sent}"
            );
        }
        assert_eq!(of_type(&ev, "permissionAsked").len(), 1, "only turn 2's");
        let t = task_of(&ev);
        closed(
            &d,
            &chat,
            Some(&clone),
            &t,
            "agent",
            "done",
            &[("src/x.txt", "added")],
        );
        assert_eq!(trecs(&d, &chat, "").len(), 1, "the same task throughout");
    }
}

/// T-O0P-14 (3a, P1.4 V3): refused reviews use up the re-asks like any bad call, and the task stays open with no commit.
#[tokio::test]
async fn t14_out_of_reasks() {
    let w = world("o0p14");
    let d = start(&w, "p25-o0p14", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let base = tip(&clone);
    let bad = json!({ "level": "approve", "reason": " " });
    d.tt.push_all((0..3).map(|_| calls(&[finr("done", &bad)])));
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "stopped");
    assert_eq!(end_state(&ev)["reason"], "layer1RetriesExhausted");
    assert_eq!(d.tt.model_requests().len(), 3);
    assert!(trecs(&d, &chat, "finished").is_empty());
    assert_eq!(tip(&clone), base);
}

/// T-O0P-15 (3a, O6 P9, I3, D2): a valid review, a null one and none close alike but for the task's review, where only the valid one counts; the call is stored as sent and the next message opens a new task.
#[tokio::test]
async fn t15_stored_and_counted() {
    let w = world("o0p15");
    let d = start(&w, "p25-o0p15", &Opts::default());
    let mut c = d.client().await;
    let mut seen = Vec::new();
    for args in [
        json!({ "summary": "done" }),
        json!({ "summary": "done", "review": good() }),
        json!({ "summary": "done", "review": null }),
    ] {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(calls(&[wr("src/x.txt", "x\n"), call("finish_task", &args)]));
        let ev = go(&d, &mut c, &chat).await;
        let t = task_of(&ev);
        let files = [("src/x.txt", "added")];
        let (rec, commit) = closed(&d, &chat, Some(&clone), &t, "agent", "done", &files);
        let commit = commit.expect("a commit");
        assert_eq!(message(&clone, &commit).lines().next(), Some("done"));
        let stored = recs(&d, &chat, "toolCall");
        let last = stored.last().expect("the call");
        assert_eq!(last["args"], args, "stored as sent");
        let result = results_of(&d, &chat).pop().expect("result");
        assert_eq!(result.1, "ok");
        assert!(result.2.starts_with("Task finished. Commit "), "{result:?}");
        let finished = recs(&d, &chat, "taskFinished").pop().expect("record");
        seen.push([rec, finished].map(|r| timeless(&r)));
        d.tt.push(say("ok"));
        let next = task_of(&go(&d, &mut c, &chat).await);
        assert_ne!(next, t);
    }
    let mut asked = seen[1].clone();
    let good = good();
    let level = good["level"].clone();
    for (record, places) in asked.iter_mut().zip([
        &["/gate/review"][..],
        &["/review", "/taskRecord/gate/review"],
    ]) {
        for place in places {
            let review = record.pointer_mut(place).expect("a review");
            let review = review.as_object_mut().expect("an object");
            assert_eq!(review["level"], level);
            review.insert("level".to_owned(), json!("approve"));
            let agent = review["reasons"].as_array_mut().and_then(Vec::pop);
            let want = json!({ "row": "agent", "level": level, "detail": level });
            assert_eq!(agent, Some(want), "O6 F2");
            if place.ends_with("gate/review") {
                assert_eq!(review.remove("agent"), Some(good.clone()), "O6 D2");
            }
        }
    }
    assert_eq!(asked, seen[0], "a review");
    assert_eq!(seen[2], seen[0], "null");
}

/// T-O0P-16, 17 (D1, prompt v4 H3): new tasks record 9; a task opened under 7 keeps 7, is sent v9 when continued, and the next one records 9.
#[tokio::test]
async fn t16_t17_versions() {
    let w = world("o0p17");
    let opts = Opts::default();
    let d = start(&w, "p25-o0p17", &opts);
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[wr("one.txt", "1")]), say("wrote"), say("wrote it")]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    let open = trecs(&d, &chat, "");
    assert_eq!(open.len(), 1);
    assert_eq!(open[0]["systemPromptVersion"], 9);
    drop(c);
    let id = chat.clone();
    let d = crash_at(&w, d, &opts, |home: &Path| {
        let p = home.join("chats").join(&id).join("tasks.jsonl");
        let text = std::fs::read_to_string(&p).expect("tasks");
        let old = text.replace("\"systemPromptVersion\":9", "\"systemPromptVersion\":7");
        assert_ne!(old, text);
        std::fs::write(&p, old).expect("seed version 7");
    })
    .await;
    let mut c = d.client().await;
    let n = d.tt.model_requests().len();
    d.tt.push(calls(&[finr("done", &good())]));
    assert_eq!(task_of(&go(&d, &mut c, &chat).await), t, "continued");
    let open = trecs(&d, &chat, "");
    assert_eq!(open.len(), 1);
    assert_eq!(open[0]["systemPromptVersion"], 7);
    assert_eq!(system(&d.tt.model_requests()[n]), prompt());
    d.tt.push(say("hi"));
    let _ = go(&d, &mut c, &chat).await;
    let open = trecs(&d, &chat, "");
    assert_eq!(open.len(), 2);
    assert_eq!(open[1]["systemPromptVersion"], 9);
}

/// T-O0P-18 (P1.5 C3): the system instruction and the tools stay the same bytes through a chat, over a close with a review and a new task.
#[tokio::test]
async fn t18_prefix_holds() {
    let w = world("o0p18");
    let d = start(&w, "p25-o0p18", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[wr("src/x.txt", "x\n")]),
        calls(&[sh("exit 0")]),
        calls(&[finr("done", &good())]),
        calls(&[rd("src/a.txt")]),
        say("read it"),
    ]);
    let _ = go(&d, &mut c, &chat).await;
    let _ = go(&d, &mut c, &chat).await;
    let reqs = d.tt.model_requests();
    assert_eq!(reqs.len(), 5);
    for r in &reqs {
        assert_eq!(system(r), system(&reqs[0]));
        assert_eq!(r.body["tools"], reqs[0].body["tools"]);
    }
    prefix_rule(&reqs);
}
