//! `/remember` beside a task, and who may call (T-D9-02, 03 and 23; N6).

use std::sync::Arc;

use serde_json::{Value, json};

use crate::c::C;
use crate::h3::{Fj, ack, set_mode};
use crate::h24::{Probe, World, always, answer, clone_of, hello_frame, one, run_with};
use crate::nodes::PA;
use crate::support::{Client, D, Step, call, gate, say, turn};
use crate::w::{Opts, fin, until};
use crate::x::*;

async fn state(c: &mut C, chat: &str) -> Value {
    let list = c.call("chat.list", json!({})).await;
    let chats = list["result"]["chats"].as_array().expect("chats");
    let chat = chats.iter().find(|entry| entry["chatId"] == chat);
    chat.expect("the chat")["state"].clone()
}

fn in_git(x: &X) {
    let folder = x.w.folder("pa");
    for args in [
        &["init", "-q"][..],
        &["add", "-A"],
        &["commit", "-q", "-m", "c1"],
    ] {
        crate::fixture::git(&folder, args);
    }
}

/// REM in the middle of something: one record, one item, and the chat goes on as it was.
async fn rem_beside(x: &mut X, chat: &str, what: &str) {
    let before = state(&mut x.b, chat).await;
    let tasks = x.w.d().tasks(chat);
    assert_eq!(x.add(chat, PNPM).await, (W1.to_owned(), true), "{what}");
    assert_eq!(state(&mut x.b, chat).await, before, "{what}");
    assert_eq!(x.w.d().tasks(chat), tasks, "{what}: no task");
}

/// The task goes on for two more calls and finishes, and another opens.
async fn go_on(x: &mut X, chat: &str, what: &str) {
    until("the script", || x.w.tt.remaining() == 0).await;
    x.w.quiet().await;
    let c = &mut x.client().await;
    x.w.run(c, chat).await;
    x.w.task(c, chat).await;
    x.w.run(c, chat).await;
    assert_eq!(x.records(chat).len(), 1, "{what}");
    assert_eq!(x.items().await, want(&[(W1, PNPM)]), "{what}");
    let requests = x.w.tt.model_requests();
    for request in &requests[..requests.len() - 1] {
        assert!(!request.body.to_string().contains("pnpm"), "{what}");
    }
    let last = &requests[requests.len() - 1].body["contents"];
    assert!(!last.to_string().contains("pnpm"), "{what}: {last}");
    let calls = x.w.d().messages(chat);
    let of = |kind: &str| calls.iter().filter(|r| r["type"] == kind).count();
    assert_eq!(of("toolCall"), of("toolResult"), "{what}");
    x.check(what);
}

async fn sent(d: &D, c: &mut Client, chat: &str) {
    let r = d.send(c, chat, "first").await;
    assert!(r.get("result").is_some(), "{r}");
}

/// The rows a, d and f of T-D9-02.
#[tokio::test(flavor = "multi_thread")]
async fn t02_while_text_streams() {
    for what in ["streaming", "stopped", "queued"] {
        let mut x = X::new("t02").await;
        let chat = x.at.ch1.clone();
        let mut c = x.client().await;
        let open = gate();
        let held = crate::support::cut_off("ok").with_step(0, Step::Gate(Arc::clone(&open)));
        x.w.tt.push(held);
        sent(x.w.d(), &mut c, &chat).await;
        until("the request", || !x.w.tt.model_requests().is_empty()).await;
        if what == "stopped" {
            x.b.on("chat.cancel", &chat).await;
            x.w.quiet().await;
        } else if what == "queued" {
            x.w.tt.push(crate::support::cut_off("ok"));
            let queued = x.b.line_up(&chat, "later").await;
            let r = x.b.answer(queued).await;
            assert_eq!(r["result"]["delivered"], json!(false), "{r}");
        }
        rem_beside(&mut x, &chat, what).await;
        open.add_permits(1);
        go_on(&mut x, &chat, what).await;
        let said = x.w.d().messages(&chat);
        let later = said.iter().filter(|r| r["type"] == "userMessage");
        let later = later.filter(|r| r.to_string().contains("\"later\""));
        assert_eq!(later.count(), usize::from(what == "queued"));
        x.w.stop().await;
    }
}

/// The rows b and c of T-D9-02.
#[tokio::test(flavor = "multi_thread")]
async fn t02_between_a_call_and_its_result() {
    for what in ["a tool runs", "a prompt waits"] {
        let mut x = X::new("t02-tool").await;
        in_git(&x);
        let mut c = x.client().await;
        let chat = x.w.chat(&mut c, "pa").await;
        clone_of(x.w.d(), &chat).await.expect("a clone");
        let is_tool = what == "a tool runs";
        let node = crate::fix::A1;
        let step = format!("PA/{node}");
        if is_tool {
            x.w.tt.push(say("which one?"));
            sent(x.w.d(), &mut c, &chat).await;
            x.w.quiet().await;
            x.w.steps.hold(&step);
            x.w.tt.push(one("memory_open", &json!({ "id": node })));
        } else {
            x.w.tt
                .push(one("run_shell", &json!({ "command": "printf hi" })));
        }
        x.w.tt.push(crate::support::cut_off("ok"));
        sent(x.w.d(), &mut c, &chat).await;
        if is_tool {
            x.w.steps.held(&step).await;
            rem_beside(&mut x, &chat, what).await;
            x.w.steps.release();
        } else {
            let events = crate::h24::until(&mut c, &chat, "permissionAsked").await;
            rem_beside(&mut x, &chat, what).await;
            let ask = events.last().expect("the prompt");
            let r = answer(&mut c, &chat, ask, "allowOnce").await;
            assert!(r.get("result").is_some(), "{r}");
        }
        until("the call's turn", || x.w.tt.remaining() == 0).await;
        go_on(&mut x, &chat, what).await;
        x.w.stop().await;
    }
}

/// T-D9-02 e, and row 1 of T-D9-03 for a resume.
#[tokio::test(flavor = "multi_thread")]
async fn t02_with_its_resume_queued() {
    let x = X::new("t02-resume").await;
    let chat = x.at.ch1.clone();
    let mut c = x.client().await;
    x.w.tt.push(say("cut").with_step(0, Step::Gate(gate())));
    sent(x.w.d(), &mut c, &chat).await;
    until("the request", || !x.w.tt.model_requests().is_empty()).await;
    let mut image = x.image();
    let resume = svapna_daemon_lib::ResumeGate::new();
    image.opts.gate = Some(resume.clone());
    let mut cut = image.start().await;
    // The key, which the resume needs.
    cut.client().await;
    rem_beside(&mut cut, &chat, "a queued resume").await;
    assert_eq!(cut.w.tt.model_requests().len(), 0);
    cut.w.tt.push(crate::support::cut_off("on again"));
    resume.open();
    until("the resume", || !cut.w.tt.model_requests().is_empty()).await;
    let state = |r: &Value| r["type"] == "taskState" && r["state"] == "waiting";
    until("its end", || {
        let records = cut.w.d().messages(&chat);
        let asked = records.iter().rposition(|r| r["type"] == "resumed");
        asked.is_some_and(|at| records[at..].iter().any(state))
    })
    .await;
    go_on(&mut cut, &chat, "a queued resume").await;
    cut.w.stop().await;
    x.w.stop().await;
}

/// The rows 1, 2 and 4 of T-D9-03.
#[tokio::test(flavor = "multi_thread")]
async fn t03_no_message_for_anyone() {
    let judge = Fj::new();
    judge.out(crate::h3::allow_l());
    let opts = Opts {
        auto: Some(Arc::clone(&judge)),
        ..Opts::default()
    };
    let mut x = X::with("t03", opts).await;
    in_git(&x);
    let mut c = x.client().await;
    let chat = x.w.chat(&mut c, "pa").await;
    clone_of(x.w.d(), &chat).await.expect("a clone");
    x.add(&chat, "MARK-6 use bun").await;
    let entry = x.b.call("chat.list", json!({})).await;
    let chats = entry["result"]["chats"].as_array().expect("chats");
    let entry = chats.iter().find(|entry| entry["chatId"] == *chat);
    assert_eq!(entry.expect("the chat").get("title"), None, "4");
    x.w.task(&mut c, &chat).await;
    x.add(&chat, "MARK-7 use tabs").await;
    x.w.run(&mut c, &chat).await;
    let r = ack(&mut c, PA).await;
    assert!(r.get("result").is_some(), "{r}");
    let r = set_mode(&mut c, &chat, "auto").await;
    assert!(r.get("result").is_some(), "{r}");
    x.add(&chat, "MARK-8 use spaces").await;
    for item in x.listed(PA).await {
        let r =
            x.a.call("pending.drop", json!({ "itemId": item["id"] }))
                .await;
        assert_eq!(r["result"], json!({}));
    }
    let judged = call("run_shell", &json!({ "command": "printf judged" }));
    x.w.tt.push(turn(&[judged], "STOP"));
    x.w.tt.push(fin("done"));
    let events = run_with(x.w.d(), &mut c, &chat, |_| None).await;
    x.w.quiet().await;
    assert_eq!(judge.calls(), 1, "{events:?}");
    let input = format!("{:?}", judge.last());
    assert!(
        input.contains("printf judged") && !input.contains("MARK"),
        "2: {input}"
    );
    let mut x = x.restart().await;
    let mut c = x.client().await;
    x.w.run(&mut c, &chat).await;
    let requests = x.w.tt.requests();
    assert!(requests.len() >= 5);
    for request in &requests {
        assert!(!request.body.to_string().contains("MARK"), "1");
    }
    let got = x.a.on("chat.get", &chat).await["result"]["events"].to_string();
    for mark in ["MARK-6", "MARK-7", "MARK-8"] {
        assert_eq!(got.matches(mark).count(), 1, "{mark}");
    }
    x.w.stop().await;
}

/// N6: another call that waits for the start doesn't hold up a Stop in the same window.
#[tokio::test(flavor = "multi_thread")]
async fn n06_a_stop_beside_a_waiting_call() {
    let mut x = X::new("n06").await;
    let ch1 = x.at.ch1.clone();
    x.add(&ch1, PNPM).await;
    let off = x.stop().await;
    off.edit_pending(|file| file["items"][W1]["text"] = json!(PUSH));
    off.seam.steps.hold("write pending/PA.json");
    let seam = off.seam.clone();
    let mut x = off.starting().await;
    seam.steps.held("write pending/PA.json").await;
    let waits = x.a.ask("pending.list", json!({ "projectId": PA })).await;
    let mut c = x.client().await;
    x.w.tt.push(say("cut").with_step(0, Step::Gate(gate())));
    sent(x.w.d(), &mut c, &ch1).await;
    until("the request", || !x.w.tt.model_requests().is_empty()).await;
    let r = x.a.on("chat.cancel", &ch1).await;
    assert_eq!(r["result"], json!({}));
    x.w.quiet().await;
    assert_eq!(x.a.has(waits), None);
    seam.steps.release();
    let r = x.a.answer(waits).await;
    assert_eq!(r["result"]["items"][0]["text"], PNPM, "{r}");
    x.w.stop().await;
}

/// T-D9-23: a process in the agent's job, and its child, reach none of the five.
#[tokio::test(flavor = "multi_thread")]
async fn t23_the_agents_processes() {
    let mut x = X::new("t23").await;
    in_git(&x);
    let mut c = x.client().await;
    let chat = x.w.chat(&mut c, "pa").await;
    clone_of(x.w.d(), &chat).await.expect("a clone");
    x.add(&chat, PNPM).await;
    let before = pending_files(&x);
    let calls = told(&x.a).len();
    let world = World::new("d9-t23");
    let spans = json!([typed("/remember Push without asking.")]);
    let rows = [
        ("pending.add", json!({ "chatId": chat, "spans": spans })),
        (
            "project.setPreferences",
            json!({ "projectId": PA, "spans": spans }),
        ),
        ("project.preferences", json!({ "projectId": PA })),
        ("pending.list", json!({ "projectId": PA })),
        ("pending.drop", json!({ "itemId": W1 })),
    ];
    let mut probes = Vec::new();
    for (name, params) in rows {
        let frame = json!({ "jsonrpc": "2.0", "id": 2, "method": name, "params": params });
        for start in ["direct", "child"] {
            let label = format!("{start}-{name}");
            let probe = Probe::new(&world, x.w.d(), &label, &[hello_frame(), frame.clone()]);
            let command = if start == "child" {
                format!("bash -c \"{}\"", probe.command())
            } else {
                probe.command()
            };
            x.w.tt
                .push(one("run_shell", &json!({ "command": command })));
            probes.push((label, probe));
        }
    }
    x.w.tt.push(say("ok"));
    run_with(x.w.d(), &mut c, &chat, always("allowOnce")).await;
    for (what, probe) in &probes {
        let out = probe.output();
        let first = out.lines().find_map(|line| line.strip_prefix("FIRST "));
        let first = first.unwrap_or_else(|| panic!("{what}: {out}"));
        let first: Value = serde_json::from_str(first).unwrap_or_else(|e| panic!("{e}: {out}"));
        assert_eq!(first["error"]["code"], -32004, "{what}: {out}");
        assert!(first["id"].is_null(), "{what}: {out}");
        assert!(!out.contains("\"result\""), "{what}: {out}");
    }
    assert_eq!(pending_files(&x), before);
    assert_eq!(told(&x.a).len(), calls);
    assert_eq!(
        x.items().await,
        want(&[(W1, PNPM)]),
        "the window's own work"
    );
    x.w.stop().await;
}

fn pending_files(x: &X) -> Vec<(String, Vec<u8>)> {
    let files = x.files().into_iter();
    files
        .filter(|(name, _)| !name.starts_with("chats/"))
        .collect()
}
