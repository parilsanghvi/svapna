//! Crashes, restarts and rebuilt state (O3 R, H2a, D2, D5, H7): T-O5-68, 70, 72 to 75, 80 and 83. A crash image is the home as it is on disk at that point, or a stopped home cut back to it.

use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::gate::CompletionAnswer;

use crate::j::*;

/// Cuts the chat back to the record `seq`, as a crash right after it would have left it, its close undone.
fn cut_to(home: &Path, chat: &Chat, seq: u64) {
    keep_messages(home, &chat.id, |r| r["seq"].as_u64() <= Some(seq));
    keep_tasks(home, &chat.id, |r| r["type"] != "finished");
}

fn seq_at(record: &Value) -> u64 {
    record["seq"].as_u64().expect("seq")
}

/// What the load pass must rebuild for a task: its failed runs, its allowance, whether it was found not done, and every answer.
type State = (u32, Option<u32>, bool, Vec<CompletionAnswer>);

fn state(w: &J, task: &str) -> State {
    let book = w.seams.book().expect("the live book");
    (
        book.failed_runs(task),
        book.allowance(task),
        book.not_done(task),
        book.completion_answers(task),
    )
}

/// T-O5-73, 70 (U1, D3, H7, O3 R2): a daemon killed during the first call leaves nothing of it, and the next `notDone` is the first.
#[tokio::test]
async fn t73_a_crash_during_the_call() {
    crashed("t73a", vec![silent()], 0, "failed").await;
}

/// T-O5-73 (U1, D3): killed during the re-ask, the first call's row and record are there, and the re-ask's aren't.
#[tokio::test]
async fn t73_a_crash_during_the_re_ask() {
    crashed("t73b", vec![say("done"), silent()], 1, "failed").await;
}

/// T-O5-72, 73 (G5, H3, H7): killed during the second judgement, the third attempt is disputed by the stored first.
#[tokio::test]
async fn t73_a_crash_during_the_second_judgement() {
    crashed("t73c", vec![say("NOT_DONE a"), silent()], 1, "disputed").await;
}

/// Kills the daemon while the last of `script` is awaited: the run is `cutOff` with no verdict, `whole` calls left their row and record, and the next `NOT_DONE` makes the layer `next`.
async fn crashed(row: &str, script: Vec<Reply>, whole: usize, next: &str) {
    let w = J::with(row, with_config(NO_RESUME));
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let asked = script.len();
    w.judge(script);
    w.begin(&mut c, &chat, vec![edit(), fin("x")]).await;
    if next == "disputed" {
        w.d.tt.push(fin("y"));
    }
    w.until_asked(&mut c, &chat, asked).await;
    drop(c);
    let w = w.crash(row).await;
    let end = w.finished(&chat).pop().expect("a run");
    assert_eq!(end["result"], "cutOff", "{row}: {end}");
    assert_eq!(end["layers"], json!([]), "{row}: {end}");
    let last = w.answers(&chat).pop().expect("answer");
    assert_eq!(last, ("error".to_owned(), CUT_OFF.to_owned()), "{row}");
    assert_eq!(w.rows(&chat).len(), whole, "{row}");
    assert_eq!(w.calls_logged(&chat).len(), whole, "{row}");
    w.audit(&chat, &[]);
    let before = w.records(&chat);
    let w = w.restart(|_| {}).await;
    assert_eq!(w.records(&chat), before, "{row}: a second repair");
    let mut c = w.d.client().await;
    w.says(&["NOT_DONE x"]);
    let after = (next == "failed").then(|| say("it failed"));
    let ev = w.again(&mut c, &chat, after).await;
    assert_eq!(
        w.completion(&chat).last(),
        Some(&not_done(next, "x")),
        "{row}"
    );
    assert_eq!(w.failed_runs(&chat), 1, "{row}");
    w.audit(&chat, &ev);
}

/// T-O5-74 (H2a, D2, O3 R7, R10): cut between the failed run and its result, repair rebuilds the result and its `gateFailure` from the stored verdict, and the card where it was due.
#[tokio::test]
async fn t74_a_cut_before_the_result() {
    let w = J::with("t74", with_config(NO_RESUME));
    let mut c = w.d.client().await;
    let reasons = "caf\u{e9} \"quoted\" [cut 3]";
    let mut cuts = Vec::new();
    for card in [false, true] {
        let chat = w.chat(&mut c).await;
        w.says(&[&format!("NOT_DONE {reasons}")]);
        if card {
            w.to_card(&mut c, &chat, only_criteria()).await;
        } else {
            w.set(&mut c, &chat, &only_criteria()).await;
            w.task(&mut c, &chat, [say("it failed")]).await;
            w.d.wait_idle(&chat.id).await;
        }
        let live = recs(&w.d, &chat.id, "toolResult").pop().expect("result");
        let at = seq_at(&w.finished(&chat)[0]);
        cuts.push((chat, at, live, card));
    }
    drop(c);
    let w = w
        .restart(|home| {
            for (chat, at, ..) in &cuts {
                cut_to(home, chat, *at);
            }
        })
        .await;
    for (chat, _, live, card) in &cuts {
        let now = recs(&w.d, &chat.id, "toolResult").pop().expect("result");
        for key in ["outcome", "modelCopy", "display", "gateFailure", "callId"] {
            assert_eq!(now[key], live[key], "{card} {key}");
        }
        assert_eq!(now["modelCopy"]["message"], failed_text(reasons));
        assert_eq!(now["gateFailure"]["reasons"], reasons);
        assert_eq!(now["gateFailure"]["source"], ROLE);
        let cards = recs(&w.d, &chat.id, "gateCard");
        assert_eq!(cards.len(), usize::from(*card), "{cards:?}");
        let end = recs(&w.d, &chat.id, "taskState").pop().expect("state");
        let want = if *card { "waiting" } else { "stopped" };
        assert_eq!(end["state"], want, "{end}");
        w.audit(chat, &[]);
    }
    let before: Vec<_> = cuts.iter().map(|cut| w.records(&cut.0)).collect();
    let w = w.restart(|_| {}).await;
    for (cut, before) in cuts.iter().zip(&before) {
        assert_eq!(&w.records(&cut.0), before, "a second repair adds nothing");
    }
    let mut c = w.d.client().await;
    let chat = &cuts[0].0;
    w.says(&["NOT_DONE x"]);
    let ev = w.again(&mut c, chat, []).await;
    assert_eq!(w.completion(chat)[1], not_done("disputed", "x"));
    assert_eq!(w.failed_runs(chat), 1);
    w.audit(chat, &ev);
}

/// T-O5-75, 68 (D2, H5, H7, O3 R3, R5): cut after a passed run's end, the task stays open with its verdicts, and the next `notDone` is disputed by them.
#[tokio::test]
async fn t75_a_cut_after_a_passed_run() {
    let w = J::with("t75", with_config(NO_RESUME));
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let start = baseline(&w.d, &chat.id);
    w.says(&["NOT_DONE a", "NOT_DONE b"]);
    w.task(&mut c, &chat, [fin("y")]).await;
    w.settled(&chat).await;
    let at = seq_at(&w.finished(&chat)[1]);
    drop(c);
    let branch = branch_ref(&chat.clone);
    let w = w
        .restart(|home| {
            cut_to(home, &chat, at);
            gout(&chat.clone, &["update-ref", &branch, &start]);
        })
        .await;
    let last = w.answers(&chat).pop().expect("answer");
    assert_eq!(last, ("error".to_owned(), CUT_OFF.to_owned()));
    let mut c = w.d.client().await;
    assert_eq!(info(&mut c, &chat.id).await["openTask"], true);
    w.says(&["NOT_DONE c"]);
    let ev = w.again(&mut c, &chat, []).await;
    assert_eq!(w.completion(&chat)[2], not_done("disputed", "c"));
    let reasons = ["a", "b", "c"].map(|r| CompletionAnswer::NotDone {
        reasons: r.to_owned(),
    });
    assert_eq!(w.floor(&chat), reasons, "read back from the records");
    w.closes(&chat);
    w.audit(&chat, &ev);
}

/// T-O5-80, 75 (D2, H7, O3 R5): the open task's state rebuilt from its runs' own records equals the live one after a fail, a stop, a dispute that couldn't commit and a card; an earlier task's verdicts never count.
#[tokio::test]
async fn t80_rebuilt_state() {
    let w = J::with("t80", with_config(NO_RESUME));
    let mut c = w.d.client().await;
    let mut live = Vec::new();
    for row in ["failed", "stopped", "disputed", "card"] {
        let chat = w.chat_with(&mut c, &only_criteria()).await;
        w.says(&["NOT_DONE old", "UNSURE"]);
        w.task(&mut c, &chat, [fin("y")]).await;
        w.settled(&chat).await;
        w.d.wait_idle(&chat.id).await;
        let next = calls(&[wr("n.txt", "n\n")]);
        w.says(&["NOT_DONE a"]);
        w.d.tt.push_all([next, fin("x")]);
        let asked = w.asked().len();
        match row {
            "stopped" => {
                w.judge([silent()]);
                w.begin(&mut c, &chat, vec![fin("y")]).await;
                w.until_asked(&mut c, &chat, asked + 2).await;
                w.stop(&mut c, &chat).await;
                w.rest(&mut c, &chat).await;
            }
            "disputed" => {
                w.says(&["NOT_DONE b"]);
                w.d.tt.push(fin("y"));
                let lock = w.fail_the_commit(&chat);
                w.go(&mut c, &chat).await;
                w.seams.after_t1(None);
                std::fs::remove_file(&lock).expect("unlock");
            }
            _ => {
                if row == "card" {
                    let config = allowing(0, only_criteria());
                    w.set(&mut c, &chat, &config).await;
                } else {
                    w.d.tt.push(say("it failed"));
                }
                w.go(&mut c, &chat).await;
            }
        }
        w.d.wait_idle(&chat.id).await;
        let was = state(&w, &w.task_id(&chat));
        assert!(was.2, "{row}: {was:?}");
        assert_eq!(was.0, 1, "{row}: {was:?}");
        assert_eq!(was.3.len(), if row == "disputed" { 2 } else { 1 }, "{row}");
        live.push((row, chat, was));
    }
    drop(c);
    let w = w
        .restart(|home| {
            for (_, chat, _) in &live {
                keep_messages(home, &chat.id, |r| r["type"] != "gateProgress");
                let log = home.join("chats").join(&chat.id).join("log.jsonl");
                std::fs::write(log, "").expect("the log");
            }
        })
        .await;
    let mut c = w.d.client().await;
    for (row, chat, was) in &live {
        w.d.tt.push(say("still open"));
        w.go(&mut c, chat).await;
        assert_eq!(&state(&w, &w.task_id(chat)), was, "{row}");
        w.d.wait_idle(&chat.id).await;
    }
}

/// T-O5-83 (D5, P3, O5-A19): records from before O5 load: a run with only checks is one where layer 5 didn't run, a task's missing bucket reads as zero calls, and a task from before V2.3 loads too.
#[tokio::test]
async fn t83_older_records_load() {
    let w = J::with("t83", with_config(NO_RESUME));
    let mut c = w.d.client().await;
    let config = cfg(vec![pass("unit")], vec![pass("lint")]);
    let gated = w.chat_with(&mut c, &judged(config)).await;
    w.says(&["DONE"]);
    w.task(&mut c, &gated, []).await;
    w.settled(&gated).await;
    let plain = w.chat(&mut c).await;
    w.task(&mut c, &plain, []).await;
    w.settled(&plain).await;
    drop(c);
    let w = w
        .restart(|home| {
            for chat in [&gated, &plain] {
                for file in ["messages.jsonl", "tasks.jsonl"] {
                    let path = home.join("chats").join(&chat.id).join(file);
                    let mut records = jsonl(&path);
                    records.retain(|r| r["layer"] != "completion");
                    for r in &mut records {
                        before_o5(r);
                        if chat.id == plain.id && r["type"] == "finished" {
                            r["gate"] = json!({ "ran": false });
                        }
                    }
                    let lines: Vec<String> = records.iter().map(Value::to_string).collect();
                    let lines = lines.join("\n") + "\n";
                    assert!(!lines.contains("ompletion"), "{lines}");
                    std::fs::write(path, lines).expect("write");
                }
            }
        })
        .await;
    let mut c = w.d.client().await;
    for chat in [&gated, &plain] {
        let r = c.call("chat.get", json!({ "chatId": chat.id })).await;
        let mut buckets = Vec::new();
        found(&r["result"], "completionJudge", &mut buckets);
        assert!(!buckets.is_empty(), "{r}");
        for bucket in buckets {
            for key in ["calls", "inputTokens", "cachedInputTokens", "outputTokens"] {
                assert_eq!(bucket[key], 0, "{bucket}");
            }
        }
        assert!(!r.to_string().contains(r#""layer":"completion""#), "{r}");
        w.set(&mut c, chat, &only_criteria()).await;
        w.says(&["NOT_DONE x"]);
        let next = calls(&[wr("next.txt", "n\n")]);
        w.d.tt.push_all([next, fin("x"), say("it failed")]);
        w.go(&mut c, chat).await;
        let last = w.finished(chat).pop().expect("run");
        assert_eq!(completion_of(&last["layers"]), not_done("failed", "x"));
        w.d.wait_idle(&chat.id).await;
    }
}

/// Every value stored under `key`.
fn found(v: &Value, key: &str, out: &mut Vec<Value>) {
    match v {
        Value::Array(items) => items.iter().for_each(|i| found(i, key, out)),
        Value::Object(map) => {
            out.extend(map.get(key).cloned());
            map.values().for_each(|i| found(i, key, out));
        }
        _ => {}
    }
}

/// Takes O5's fields out of a stored record.
fn before_o5(v: &mut Value) {
    match v {
        Value::Array(items) => {
            items.retain(|l| l["layer"] != "completion");
            items.iter_mut().for_each(before_o5);
        }
        Value::Object(map) => {
            map.remove("completionJudge");
            map.values_mut().for_each(before_o5);
        }
        _ => {}
    }
}
