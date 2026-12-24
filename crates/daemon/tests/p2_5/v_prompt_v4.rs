//! Prompt v4 in the daemon (PV, PT, PR), from prompt-v4-tests.md: T-PV-05, 06 [D], 09, 10, 11, 15; T-PV-07 and 08 run as T-P2.5-11 and 12 with PT2's text.

use std::path::Path;

use serde_json::Value;

use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

const PV2: &str = "- Put calls that don't depend on each other in the same turn: read the files you need together, create several new files in one turn, and run a check alongside other work. Calls in one turn run in the order you give them. Keep a turn to a size you can finish in one answer; split a very large batch over two turns.";
const PV3: &str = "- Call `finish_task` once what the user asked for is done. You can make it the last call of the same turn as your final check: it runs only if every earlier call in that turn succeeded, and otherwise it isn't run and you carry on.";
const CP1: &str = "- After a task is finished, file contents and long results from earlier tasks are shortened. Read a file again before you edit it or rely on it.";
/// The bullet P2.5 AO5 added.
const ANSWER: &str = "- If the user only asked a question or for an explanation and you changed no files, write the whole answer as a message in the chat and don't call `finish_task`: svapna finishes the task itself. If you also changed files, write the answer as a message before you call `finish_task`; both can be in the same turn. The user sees your messages, never your thinking, and the `summary` is no place for an answer.";
/// PT1 as O0-P 3a and P2.5 AO5 replaced it.
const PT1: &str = "Ends the task once the user's request is done. Don't call it for a question or an explanation when you changed no files: write the whole answer as a message instead, and svapna finishes the task itself. When the task changed files, svapna first runs the project's checks, if it has any; if one fails, you get the reason and the task stays open. Then svapna commits the task's changes as one commit. Don't call it to pause or to ask the user something; just reply instead. You can make it the last call of the same turn as your final check; it runs only if every earlier call in that turn succeeded.";

/// The names of the `functionResponse` parts in a request's last content, in order.
fn last_responses(req: &Req) -> Vec<String> {
    req.body["contents"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|c| c["parts"].as_array())
        .map_or_default(|parts| {
            parts
                .iter()
                .filter_map(|p| p["functionResponse"]["name"].as_str().map(str::to_owned))
                .collect()
        })
}

/// T-PV-05, 06 [D] (PV-A1, PV-A2, H4): REQ(1) sends the new bullets, no CR, and PT1 as `finish_task`'s description, not inside its schema.
#[tokio::test]
async fn t05_t06_first_request() {
    let w = world("pv05");
    let d = start(&w, "p25-pv05", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(say("hi"));
    let _ = go(&d, &mut c, &chat).await;
    let req = &d.tt.model_requests()[0];
    let system = req.body["systemInstruction"]["parts"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    for bullet in [PV2, PV3, ANSWER, CP1] {
        assert_eq!(system.matches(bullet).count(), 1, "{bullet}");
    }
    assert!(!system.contains('\r') && !system.contains("version:"));
    let decl = req.body["tools"][0]["functionDeclarations"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == "finish_task").cloned())
        .expect("finish_task declared");
    assert_eq!(decl["description"], PT1);
    let schema = if decl["parametersJsonSchema"].is_null() {
        decl["parameters"].clone()
    } else {
        decl["parametersJsonSchema"].clone()
    };
    assert!(schema.get("description").is_none(), "H4: {decl}");
    assert!(!req.body.to_string().contains("on its own"));
}

/// T-PV-09 (PV-A3, F2, F4): a check and `finish_task` in one turn close after one request; a failed edit before `finish_task` gets PT2's text, the next call is made with both results in call order, and the task stays open.
#[tokio::test]
async fn t09_f2_with_the_fake_provider() {
    let w = world("pv09");
    let d = start(&w, "p25-pv09", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let n0 = d.tt.model_requests().len();
    d.tt.push(calls(&[sh("exit 0"), finish("checked")]));
    let ev = go(&d, &mut c, &chat).await;
    let t = task_of(&ev);
    closed(&d, &chat, Some(&clone), &t, "agent", "done", &[]);
    assert_eq!(
        d.tt.model_requests().len(),
        n0 + 1,
        "a: no call after the close"
    );
    let rs = results_of(&d, &chat);
    assert_eq!(
        rs.last().map(|r| (r.0.as_str(), r.1.as_str())),
        Some(("finish_task", "ok"))
    );
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let n0 = d.tt.model_requests().len();
    d.tt.push_all([
        calls(&[ed("src/a.txt", "nomatch", "x"), finish("done")]),
        cut_off("ok"),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting", "b");
    let rs = results_of(&d, &chat);
    assert_eq!(rs[0].1, "error");
    assert_eq!(
        (rs[1].1.as_str(), rs[1].2.as_str()),
        ("notRun", NOT_RUN_EARLIER)
    );
    assert!(of_type(&ev, "taskFinished").is_empty());
    assert!(
        trecs(&d, &chat, "finished").is_empty(),
        "b: the task stays open"
    );
    let reqs = d.tt.model_requests();
    assert_eq!(reqs.len(), n0 + 2);
    assert_eq!(last_responses(&reqs[n0 + 1]), ["edit_file", "finish_task"]);
    assert!(
        response_text(&reqs[n0 + 1], "finish_task")
            .iter()
            .any(|r| r.contains(NOT_RUN_EARLIER)),
        "PT2 is what Gemini gets"
    );
}

/// T-PV-10 (PV3, PT1, PN1, L2): writes, a check and `finish_task` in one turn run in order and close with one request; with the check failing, `finish_task` is not run, and a later turn with a passing check and `finish_task` closes.
#[tokio::test]
async fn t10_check_and_finish_in_one_turn() {
    let w = world("pv10");
    let d = start(&w, "p25-pv10", &Opts::default());
    let mut c = d.client().await;
    let files = [("src/x.txt", "added"), ("src/y.txt", "added")];
    for check in ["exit 0", "exit 1"] {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        let n0 = d.tt.model_requests().len();
        d.tt.push(calls(&[
            wr("src/x.txt", "x\n"),
            wr("src/y.txt", "y\n"),
            sh(check),
            finish("added x and y"),
        ]));
        if check == "exit 1" {
            d.tt.push(calls(&[sh("exit 0"), finish("fixed")]));
        }
        let ev = go(&d, &mut c, &chat).await;
        let t = task_of(&ev);
        let rs: Vec<(String, String)> = results_of(&d, &chat)
            .into_iter()
            .map(|r| (r.0, r.1))
            .collect();
        let pairs: Vec<(&str, &str)> = rs.iter().map(|(n, o)| (n.as_str(), o.as_str())).collect();
        if check == "exit 0" {
            assert_eq!(d.tt.model_requests().len(), n0 + 1);
            assert_eq!(
                pairs,
                [
                    ("write_file", "ok"),
                    ("write_file", "ok"),
                    ("run_shell", "ok"),
                    ("finish_task", "ok")
                ]
            );
        } else {
            assert_eq!(d.tt.model_requests().len(), n0 + 2);
            assert_eq!(
                pairs,
                [
                    ("write_file", "ok"),
                    ("write_file", "ok"),
                    ("run_shell", "error"),
                    ("finish_task", "notRun"),
                    ("run_shell", "ok"),
                    ("finish_task", "ok")
                ]
            );
            assert_eq!(results_of(&d, &chat)[3].2, NOT_RUN_EARLIER);
        }
        let seqs: Vec<u64> = recs(&d, &chat, "toolResult")
            .iter()
            .filter_map(|r| r["seq"].as_u64())
            .collect();
        assert!(
            seqs.windows(2).all(|p| p[0] < p[1]),
            "results in part order"
        );
        closed(&d, &chat, Some(&clone), &t, "agent", "done", &files);
    }
}

/// T-PV-11 (PN1, L2): 30 reads in one turn all run, in order, and go back in one content; 30 writes give 30 prompts and 30 results.
#[tokio::test]
async fn t11_no_call_cap() {
    let w = world("pv11");
    let d = start(&w, "p25-pv11", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let paths: Vec<&str> = (0..30)
        .map(|i| if i % 3 == 0 { "src/a.txt" } else { "src/b.txt" })
        .collect();
    let reads: Vec<Value> = paths.iter().map(|p| rd(p)).collect();
    let n0 = d.tt.model_requests().len();
    d.tt.push_all([calls(&reads), say("done")]);
    let ev = go(&d, &mut c, &chat).await;
    let rs = results_of(&d, &chat);
    assert_eq!(rs.len(), 30);
    assert!(
        rs.iter().all(|r| r.0 == "read_file" && r.1 == "ok"),
        "{rs:?}"
    );
    let sent = d.tt.model_requests()[n0 + 1].clone();
    assert_eq!(last_responses(&sent).len(), 30, "one content, 30 results");
    let read_calls: Vec<Value> = recs(&d, &chat, "toolCall");
    let order: Vec<&str> = read_calls
        .iter()
        .filter_map(|r| r["args"]["path"].as_str())
        .collect();
    assert_eq!(order, paths);
    assert!(
        of_type(&ev, "toolResult")
            .iter()
            .all(|r| r["outcome"] != "notRun")
    );
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let writes: Vec<Value> = (0..30).map(|i| wr(&format!("w/{i}.txt"), "w\n")).collect();
    d.tt.push_all([calls(&writes), say("done"), say("still done")]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(of_type(&ev, "permissionAsked").len(), 30);
    let rs = results_of(&d, &chat);
    assert_eq!(rs.len(), 30);
    assert!(rs.iter().all(|r| r.1 == "ok"), "{rs:?}");
}

/// T-PV-15 a, b (PR1, H3): a new task records the shipped version (9 since AO5); a task opened under version 3 keeps its record when continued, is sent the new prompt, and the next new task records 8.
#[tokio::test]
async fn t15_versions_in_records() {
    let w = world("pv15");
    let opts = Opts::default();
    let d = start(&w, "p25-pv15", &opts);
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[wr("one.txt", "1")]), say("wrote"), say("wrote it")]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    let open = trecs(&d, &chat, "");
    assert_eq!(open.len(), 1);
    assert_eq!(open[0]["systemPromptVersion"], 9, "a: 9 since AO5");
    drop(c);
    let id = chat.clone();
    let d = crash_at(&w, d, &opts, |home: &Path| {
        let p = home.join("chats").join(&id).join("tasks.jsonl");
        let text = std::fs::read_to_string(&p).expect("tasks");
        std::fs::write(
            &p,
            text.replace("\"systemPromptVersion\":9", "\"systemPromptVersion\":3"),
        )
        .expect("seed version 3");
    })
    .await;
    assert_eq!(trecs(&d, &chat, "")[0]["systemPromptVersion"], 3, "seeded");
    let mut c = d.client().await;
    let n0 = d.tt.model_requests().len();
    d.tt.push(fin("done"));
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(task_of(&ev), t, "CONT");
    let open = trecs(&d, &chat, "");
    assert_eq!(open.len(), 1, "b: no new open record");
    assert_eq!(open[0]["systemPromptVersion"], 3, "b: nothing rewritten");
    let system = d.tt.model_requests()[n0].body["systemInstruction"].to_string();
    assert!(
        system.contains("Put calls that don't depend on each other"),
        "b: the new prompt"
    );
    d.tt.push(say("hi"));
    let _ = go(&d, &mut c, &chat).await;
    let open = trecs(&d, &chat, "");
    assert_eq!(open.len(), 2);
    assert_eq!(open[1]["systemPromptVersion"], 9, "the next task");
}
