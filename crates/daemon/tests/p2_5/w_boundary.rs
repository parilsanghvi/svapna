//! Task-boundary shortening and the handoff note in the daemon, from task-boundary-context-tests.md: T-CB-01, 04, 09 to 11, 15, 16, 19 to 23, 25, 27, 28 ([D] parts).

use std::path::Path;

use serde_json::{Map, Value, json};
use svapna_agent::ChatHistory;
use svapna_provider::CallRequest;
use svapna_provider::gemini::request::request_body;

use crate::b_finish::mid_merge;
use crate::c_close::stopped_task;
use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

/// BIG(n): n ASCII bytes, `x` with a LF after every 80.
fn big(n: usize) -> String {
    (1..=n)
        .map(|i| if i % 81 == 0 { '\n' } else { 'x' })
        .collect()
}

fn argstub(display: &str) -> String {
    format!(
        "[shortened by svapna: {display}, from an earlier task. Read the file if you need its current text.]"
    )
}

fn cmdstub(display: &str) -> String {
    format!("[shortened by svapna: a long command from an earlier task, {display}.]")
}

fn resstub(display: &str) -> String {
    format!(
        "[shortened by svapna: {display}, from an earlier task. Run or read it again if you need it.]"
    )
}

/// A shell command printing n `x` characters.
fn print_x(n: usize) -> Value {
    sh(&format!("printf '%{n}s' | tr ' ' x"))
}

fn parts(req: &Req) -> Vec<Value> {
    req.body["contents"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|c| c["parts"].as_array().cloned().unwrap_or_default())
        .collect()
}

/// The arguments of the first call in a request matching `pred`.
fn args_where(req: &Req, pred: impl Fn(&Value) -> bool) -> Value {
    parts(req)
        .into_iter()
        .map(|p| p["functionCall"].clone())
        .find(|f| f.is_object() && pred(f))
        .map_or_else(
            || panic!("no such call in {}", req.body),
            |f| f["args"].clone(),
        )
}

/// The arguments of the call on `path`.
fn args_for(req: &Req, path: &str) -> Value {
    args_where(req, |f| f["args"]["path"] == path)
}

/// The `response` objects a request sends for `name`, in order.
fn responses(req: &Req, name: &str) -> Vec<Value> {
    parts(req)
        .into_iter()
        .filter(|p| p["functionResponse"]["name"] == name)
        .map(|p| p["functionResponse"]["response"].clone())
        .collect()
}

fn stubbed(req: &Req) -> bool {
    req.body["contents"].to_string().contains(SHORTENED_PREFIX)
}

/// The stored display of the first result of `name`.
fn display(d: &D, chat: &str, name: &str) -> String {
    recs(d, chat, "toolResult")
        .iter()
        .find(|r| r["name"] == name)
        .and_then(|r| r["display"].as_str().map(str::to_owned))
        .expect("display")
}

/// C3 as P1.5 has it, byte for byte, over consecutive requests of one task.
fn strict_prefix(reqs: &[Req]) {
    for (i, pair) in reqs.windows(2).enumerate() {
        let (a, b) = (&pair[0].body["contents"], &pair[1].body["contents"]);
        let (a, b) = (
            a.as_array().cloned().unwrap_or_default(),
            b.as_array().cloned().unwrap_or_default(),
        );
        assert!(a.len() <= b.len() && b[..a.len()] == a[..], "C3 pair {i}");
    }
}

fn est(v: &Value) -> u64 {
    u64::try_from(serde_json::to_vec(v).expect("json").len().div_ceil(3)).expect("u64")
}

/// T-CB-01, 28 (CB1, CB7, CN3): T1's content is a stub in each of T2's requests, a continued one included; T2's own content stays in full; the records, `chat.get` and the stored values stay full.
#[tokio::test]
async fn t01_t28_boundary_in_the_daemon() {
    let w = world("cb01");
    let d = start(&w, "p25-cb01", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let content = big(4000);
    d.tt.push(calls(&[wr("src/big.txt", &content), finish("t1")]));
    let _ = go(&d, &mut c, &chat).await;
    let stub = json!(argstub(&display(&d, &chat, "write_file")));
    let n0 = d.tt.model_requests().len();
    d.tt.push_all([
        calls(&[wr("src/big2.txt", &content)]),
        say("more?"),
        say("still more?"),
    ]);
    let _ = go(&d, &mut c, &chat).await;
    d.tt.push(say("ok"));
    let _ = go(&d, &mut c, &chat).await;
    let reqs = d.tt.model_requests()[n0..].to_vec();
    assert_eq!(reqs.len(), 4);
    for r in &reqs {
        assert_eq!(args_for(r, "src/big.txt")["content"], stub);
    }
    for r in &reqs[1..] {
        assert_eq!(
            args_for(r, "src/big2.txt")["content"],
            json!(content),
            "CB7"
        );
    }
    strict_prefix(&reqs);
    let stored = recs(&d, &chat, "toolCall");
    assert!(
        stored
            .iter()
            .any(|r| r["args"]["content"] == content.as_str()),
        "CN3"
    );
    for r in d.messages(&chat) {
        assert!(
            !r.to_string().contains(SHORTENED_PREFIX),
            "CN3: {}",
            r["seq"]
        );
    }
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    let text = got.to_string();
    assert!(!text.contains(SHORTENED_PREFIX), "CN3: chat.get");
    assert!(
        text.contains(&serde_json::to_string(&content).expect("json")),
        "chat.get: full"
    );
}

/// T-CB-04 [D] (CB4, H4): a long heredoc command is CMDSTUB of its stored display, which is cut short, so the stub stays under the threshold.
#[tokio::test]
async fn t04_command_stub_in_the_daemon() {
    let w = world("cb04");
    let d = start(&w, "p25-cb04", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let cmd = format!("cat > out.txt <<'EOF'\n{}\nEOF", big(3000));
    d.tt.push(calls(&[sh(&cmd), finish("t1")]));
    let _ = go(&d, &mut c, &chat).await;
    let shown = display(&d, &chat, "run_shell");
    let n0 = d.tt.model_requests().len();
    d.tt.push(say("ok"));
    let _ = go(&d, &mut c, &chat).await;
    let req = &d.tt.model_requests()[n0];
    let args = args_where(req, |f| f["name"] == "run_shell");
    assert_eq!(args["command"], json!(cmdstub(&shown)));
    assert!(cmdstub(&shown).len() <= 1500, "H4: {shown}");
}

/// T-CB-09, 21 (CB1, CH2, CB-A6, Q7): T1's content is a stub in T2's first request however T1 ended; user closes store their Q7 note, sent in full, and no handoff note.
#[tokio::test]
async fn t09_t21_however_it_ended() {
    let w = world("cb09");
    let d = start(&w, "p25-cb09", &Opts::default());
    let mut c = d.client().await;
    let content = big(3000);
    for how in ["fin", "markDone", "close", "discard"] {
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        let t1 = match how {
            "fin" => {
                d.tt.push(calls(&[wr("src/big.txt", &content), finish("t1")]));
                task_of(&go(&d, &mut c, &chat).await)
            }
            "close" => stopped_task(&d, &mut c, &chat, &[wr("src/big.txt", &content)]).await,
            _ => {
                d.tt.push_all([
                    calls(&[wr("src/big.txt", &content)]),
                    say("wrote"),
                    say("wrote it"),
                ]);
                task_of(&go(&d, &mut c, &chat).await)
            }
        };
        let note = match how {
            "fin" => None,
            "discard" => Some(("discard", "discarded", DISCARDED_NOTE)),
            "close" => Some(("close", "closed", CLOSED_NOTE)),
            _ => Some(("markDone", "closed", CLOSED_NOTE)),
        };
        if let Some((method, _, _)) = note {
            let (r, _) = act_read(&mut c, method, &chat).await;
            assert!(r.get("result").is_some(), "{how}: {r}");
        }
        let stub = json!(argstub(&display(&d, &chat, "write_file")));
        let n0 = d.tt.model_requests().len();
        d.tt.push(say("next"));
        let _ = go(&d, &mut c, &chat).await;
        let req = &d.tt.model_requests()[n0];
        assert_eq!(args_for(req, "src/big.txt")["content"], stub, "{how}");
        let handoffs = handoff_notes(&d, &chat, &t1);
        if let Some((_, kind, text)) = note {
            assert!(handoffs.is_empty(), "{how}: CH2");
            let q7: Vec<Value> = recs(&d, &chat, "harnessNote")
                .into_iter()
                .filter(|n| n["kind"] == kind)
                .collect();
            assert_eq!(q7.len(), 1, "{how}");
            assert_eq!(q7[0]["text"], text, "{how}");
            let sent = contents(req);
            assert_eq!(
                sent[sent.len() - 2],
                ("user".to_owned(), text.to_owned()),
                "{how}: the Q7 note in full"
            );
        } else {
            assert_eq!(handoffs.len(), 1, "fin: CH1");
        }
    }
}

/// T-CB-10 (CB6, CB-A2): within T2, a parallel turn, a layer 1 re-ask and a continue after `waiting` keep C3 byte for byte, T1's stub the same in all.
#[tokio::test]
async fn t10_within_a_task_byte_for_byte() {
    let w = world("cb10");
    let d = start(&w, "p25-cb10", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[wr("src/big.txt", &big(3000)), finish("t1")]));
    let _ = go(&d, &mut c, &chat).await;
    let n0 = d.tt.model_requests().len();
    d.tt.push_all([
        calls(&[rd("src/a.txt"), rd("src/b.txt"), rd("src/main.rs")]),
        one("read_file", &json!({})),
        say("waiting for you"),
    ]);
    let _ = go(&d, &mut c, &chat).await;
    d.tt.push(say("ok"));
    let _ = go(&d, &mut c, &chat).await;
    let reqs = d.tt.model_requests()[n0..].to_vec();
    assert_eq!(reqs.len(), 4);
    strict_prefix(&reqs);
    assert!(reqs.iter().all(stubbed));
}

/// T-CB-11, 14, 27 (CB6, H1, CN1): T1's finishing turn shares the check and `finish_task`; T2's first request is SHORT of T1's last one plus T1's later entries (C3+), the handoff note before the message; one request per model turn.
#[tokio::test]
async fn t11_t27_across_the_boundary() {
    let w = world("cb11");
    let d = start(&w, "p25-cb11", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let n0 = d.tt.model_requests().len();
    d.tt.push_all([
        calls(&[wr("a.txt", &big(3000)), print_x(5000)]),
        calls(&[wr("b.txt", &big(3000)), sh("exit 0"), finish("t1")]),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    let t1 = task_of(&ev);
    d.tt.push(say("ok"));
    let _ = go(&d, &mut c, &chat).await;
    let reqs = d.tt.model_requests()[n0..].to_vec();
    assert_eq!(reqs.len(), 3, "CN1: one request per model turn");
    prefix_rule(&reqs);
    let next = &reqs[2];
    let shown: Vec<String> = recs(&d, &chat, "toolResult")
        .iter()
        .filter_map(|r| r["display"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(
        args_for(next, "a.txt")["content"],
        json!(argstub(&shown[0]))
    );
    assert_eq!(
        args_for(next, "b.txt")["content"],
        json!(argstub(&shown[2])),
        "H1"
    );
    assert_eq!(
        responses(next, "run_shell")[0],
        json!({ "output": resstub(&shown[1]) })
    );
    assert!(
        !responses(next, "run_shell")[1]
            .to_string()
            .contains(SHORTENED_PREFIX)
    );
    let files = trecs(&d, &chat, "finished")[0]["files"].clone();
    let sent = contents(next);
    assert_eq!(
        sent[sent.len() - 2..],
        [
            ("user".to_owned(), handoff_text(&files)),
            ("user".to_owned(), "go".to_owned())
        ]
    );
    assert_eq!(handoff_notes(&d, &chat, &t1).len(), 1);
}

/// T-CB-15 a, b, e (CB7): a task left `waiting`, stopped by the user or by quota and then continued is never shortened.
#[tokio::test]
async fn t15_open_task_never_shortened() {
    let w = world("cb15");
    let d = start(&w, "p25-cb15", &Opts::default());
    let mut c = d.client().await;
    for end in ["waiting", "userStopped", "quotaExhausted"] {
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        let n0 = d.tt.model_requests().len();
        let work = [wr("a.txt", &big(3000)), print_x(5000)];
        match end {
            "waiting" => {
                d.tt.push_all([calls(&work), say("x"), say("y")]);
                let _ = go(&d, &mut c, &chat).await;
            }
            "userStopped" => {
                let _ = stopped_task(&d, &mut c, &chat, &work).await;
            }
            _ => {
                d.tt.push_all([calls(&work), Reply::fixture("synthetic-429-per-day")]);
                let ev = go(&d, &mut c, &chat).await;
                assert_eq!(end_state(&ev)["reason"], "quotaExhausted");
            }
        }
        d.tt.push(say("ok"));
        let _ = go(&d, &mut c, &chat).await;
        let reqs = d.tt.model_requests()[n0..].to_vec();
        assert!(!reqs.iter().any(stubbed), "{end}");
        prefix_rule(&reqs);
    }
}

/// T-CB-16 (CB7, P1.4 C5): the history budget is checked on the shortened history S: S passes, S − 1 stops with `contextLimit` before any call, F − 1 (what the unshortened history would need, minus one) passes.
#[tokio::test]
async fn t16_budget_on_what_is_sent() {
    let content = big(30_000);
    let script = [
        wr("a.txt", &content),
        wr("b.txt", &content),
        wr("c.txt", &content),
        finish("t1"),
    ];
    let w = world("cb16");
    let d = start(&w, "p25-cb16", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&script));
    let _ = go(&d, &mut c, &chat).await;
    let n0 = d.tt.model_requests().len();
    d.tt.push(say("ok"));
    let _ = go(&d, &mut c, &chat).await;
    let s = est(&d.tt.model_requests()[n0].body["contents"]);
    let upto = recs(&d, &chat, "userMessage")
        .last()
        .and_then(|r| r["seq"].as_u64())
        .expect("message two");
    let maps: Vec<Map<String, Value>> = d
        .messages(&chat)
        .iter()
        .filter(|r| r["seq"].as_u64().is_some_and(|q| q <= upto))
        .filter_map(|r| r.as_object().cloned())
        .collect();
    let full = request_body(&CallRequest {
        model: "gemini-4-hydrogen".to_owned(),
        system: String::new(),
        messages: ChatHistory::from_records(&maps).messages().to_vec(),
        tools: vec![],
        retry: svapna_provider::RetryPolicy::Standard,
        deadline: None,
        thinking_level: None,
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    });
    let f = est(&full["contents"]);
    assert!(f > s + 10_000, "S {s}, F {f}");
    drop(c);
    for (row, budget, called) in [("s", s, true), ("s-1", s - 1, false), ("f-1", f - 1, true)] {
        let w = world(&format!("cb16{row}"));
        let opts = with_config(&format!("[context.budget_tokens]\nhistory = {budget}\n"));
        let d = start(&w, &format!("p25-cb16{row}"), &opts);
        let mut c = d.client().await;
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(calls(&script));
        let _ = go(&d, &mut c, &chat).await;
        let n0 = d.tt.model_requests().len();
        if called {
            d.tt.push(cut_off("ok"));
        }
        let ev = go(&d, &mut c, &chat).await;
        assert_eq!(
            d.tt.model_requests().len(),
            n0 + usize::from(called),
            "{row}"
        );
        let end = end_state(&ev);
        if called {
            assert_eq!(end["state"], "waiting", "{row}");
        } else {
            assert_eq!(end["reason"], "contextLimit", "{row}");
        }
    }
}

/// T-CB-19 b, c, e and 20 a, c, d [D] (CH1, P2.8 W3): the note's paths end to end (deleted marked, none, odd names), right after `taskState finished` and before any bring-back record, after the `notRun`s of a finishing turn, and in a read-only chat.
type NoteRow<'a> = (&'a str, Vec<Value>, Vec<(&'a str, &'a str)>);

#[tokio::test]
async fn t19_t20_note_text_and_place() {
    let w = world("cb19");
    let d = start(&w, "p25-cb19", &Opts::default());
    let mut c = d.client().await;
    let rows: [NoteRow; 3] = [
        (
            "b",
            vec![
                ed("src/a.txt", "a2", "A2"),
                sh("rm docs/notes.md"),
                wr("src/new.txt", "n\n"),
            ],
            vec![
                ("src/a.txt", "modified"),
                ("docs/notes.md", "deleted"),
                ("src/new.txt", "added"),
            ],
        ),
        ("c", vec![rd("src/a.txt")], vec![]),
        (
            "e",
            vec![
                wr("dir with space/a b.txt", "1"),
                wr("ünï.txt", "2"),
                wr("日本.txt", "3"),
            ],
            vec![
                ("dir with space/a b.txt", "added"),
                ("ünï.txt", "added"),
                ("日本.txt", "added"),
            ],
        ),
    ];
    for (row, work, files) in rows {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        let mut turn = work;
        turn.push(finish(row));
        turn.push(wr("late.txt", "l"));
        d.tt.push(calls(&turn));
        let t = task_of(&go(&d, &mut c, &chat).await);
        closed(&d, &chat, Some(&clone), &t, "agent", "done", &files);
        let note = &handoff_notes(&d, &chat, &t)[0];
        let text = note["text"].as_str().unwrap_or_default();
        match row {
            "b" => assert!(text.contains("\"docs/notes.md\" (deleted)"), "{text}"),
            "c" => assert!(text.contains("Files it changed: none."), "{text}"),
            _ => assert!(
                text.contains("\"ünï.txt\"") && text.contains("\"日本.txt\""),
                "{text}"
            ),
        }
        let tf = seq_of(&d, &chat, |r| r["type"] == "taskFinished");
        let after = types_after(&d, &chat, tf);
        assert_eq!(
            after[after.len() - 2..],
            ["taskState".to_owned(), "harnessNote".to_owned()],
            "{row}: {after:?}"
        );
        assert_eq!(
            results_of(&d, &chat).last().map(|r| r.2.clone()),
            Some(NOT_RUN_FINISHING.to_owned())
        );
        let note_seq = note["seq"].as_u64().expect("seq");
        if files.is_empty() {
            continue;
        }
        eventually("the bring-back record", || {
            d.messages(&chat).iter().any(is_bring_back)
        })
        .await;
        let bb = d
            .messages(&chat)
            .iter()
            .filter(|r| is_bring_back(r))
            .filter_map(|r| r["seq"].as_u64())
            .min()
            .expect("bring-back");
        assert!(
            bb > note_seq,
            "{row}: the note comes before the bring-back records"
        );
    }
    let mid = mid_merge(&w);
    let (chat, _) = new_chat(&mut c, &mid).await;
    let _ = clone_of(&d, &chat).await;
    d.tt.push(fin("nothing"));
    let t = task_of(&go(&d, &mut c, &chat).await);
    closed(&d, &chat, None, &t, "agent", "done", &[]);
    assert_eq!(
        handoff_notes(&d, &chat, &t)[0]["text"],
        handoff_text(&json!([])),
        "20 c: read-only chat"
    );
}

/// T-CB-22 c, d, h (CH3, C7): a crash after `taskState finished` gets the note on repair, once; a crash after the note adds nothing; a task opened under version 3 gets none; a second start changes nothing.
#[tokio::test]
async fn t22_repair_adds_the_note_once() {
    let w = world("cb22");
    let opts = Opts::default();
    for row in ["c", "d", "h"] {
        let d = start(&w, &format!("p25-cb22{row}"), &opts);
        let mut c = d.client().await;
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(calls(&[wr("one.txt", "1"), finish("one")]));
        let t = task_of(&go(&d, &mut c, &chat).await);
        let state = seq_of(&d, &chat, |r| {
            r["type"] == "taskState" && r["state"] == "finished"
        });
        let files = trecs(&d, &chat, "finished")[0]["files"].clone();
        drop(c);
        let id = chat.clone();
        let d = crash_at(&w, d, &opts, |home: &Path| {
            let upto = if row == "d" { state + 1 } else { state };
            keep_messages(home, &id, |r| r["seq"].as_u64() <= Some(upto));
            if row == "h" {
                let p = home.join("chats").join(&id).join("tasks.jsonl");
                let text = std::fs::read_to_string(&p).expect("tasks");
                let old = text.replace("\"systemPromptVersion\":9", "\"systemPromptVersion\":3");
                assert_ne!(old, text);
                std::fs::write(&p, old).expect("version 3");
            }
        })
        .await;
        let notes = handoff_notes(&d, &chat, &t);
        if row == "h" {
            assert!(notes.is_empty(), "h: CH3, an old task gets no note");
        } else {
            assert_eq!(notes.len(), 1, "{row}");
            assert_eq!(notes[0]["seq"], json!(state + 1), "{row}");
            assert_eq!(notes[0]["text"], handoff_text(&files), "{row}");
        }
        let before = (d.messages(&chat), d.tasks(&chat));
        let d = restart(&w, d, &opts).await;
        assert_eq!(
            (d.messages(&chat), d.tasks(&chat)),
            before,
            "{row}: idempotent"
        );
    }
}

/// T-CB-23, 25 [D] (CH4, CH5, W5): after a restart, T2's first request has the note as its own user content between T1's last content and the message; `chat.get` and a replay carry `kind: "handoff"`.
#[tokio::test]
async fn t23_t25_note_in_history_and_on_the_wire() {
    let w = world("cb23");
    let opts = Opts::default();
    let d = start(&w, "p25-cb23", &opts);
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[wr("one.txt", "1"), finish("one")]));
    let t = task_of(&go(&d, &mut c, &chat).await);
    let text = handoff_text(&json!([{ "path": "one.txt", "status": "added" }]));
    drop(c);
    let d = restart(&w, d, &opts).await;
    let mut c = d.client().await;
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    assert!(
        got.to_string().contains("\"kind\":\"handoff\""),
        "chat.get: {got}"
    );
    let r = c
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let mut replayed = false;
    while let Some(n) = c.chat_event(&chat, std::time::Duration::from_secs(2)).await {
        if n["event"]["kind"] == "handoff" {
            assert_eq!(n["event"]["text"], text.as_str());
            assert_eq!(n["event"]["taskId"], t.as_str());
            replayed = true;
        }
    }
    assert!(replayed, "replay carries the note");
    let n0 = d.tt.model_requests().len();
    d.tt.push(say("ok"));
    let _ = go(&d, &mut c, &chat).await;
    let sent = contents(&d.tt.model_requests()[n0]);
    let n = sent.len();
    assert!(sent[n - 3].1.starts_with("response:"), "{sent:?}");
    assert_eq!(
        response_text(&d.tt.model_requests()[n0], "finish_task").len(),
        1
    );
    assert_eq!(sent[n - 2], ("user".to_owned(), text));
    assert_eq!(sent[n - 1], ("user".to_owned(), "go".to_owned()));
}
