//! Accepting a plan (PL4 to PL7): T-B7-17 to 21.

use serde_json::{Value, json};
use svapna_agent::plan::ACCEPTED_NOTE;
use svapna_protocol::AutoAvailability;

use crate::h::*;
use crate::p::*;

/// Where the acceptances stand in a request.
fn told(request: &Req) -> Vec<usize> {
    let all = contents(request);
    let told = all.iter().enumerate();
    told.filter(|(_, (_, text))| text == ACCEPTED_NOTE)
        .map(|(i, _)| i)
        .collect()
}

/// T-B7-17 (PL5, PL7): one record accepts the plan and sets the mode, and the same task goes on without a message; the model hears it once, always at the same place.
#[tokio::test]
async fn t17_accept() {
    let g = G::new("b7t17");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    let mut other = g.d.client().await;
    for (earlier, mode) in ["ask", "acceptEdits", "auto"].into_iter().enumerate() {
        g.mode(&mut c, &chat, "auto").await;
        g.mode(&mut c, &chat, "plan").await;
        let id = to_plan(&g, &mut c, &chat, ZEBRA).await;
        let task = plans(&g, &chat).pop().expect("a plan")["taskId"].clone();
        let (last, sent) = (last_seq(&g, &chat), requests(&g));
        g.d.tt.push(calls(&[rd("src/a.txt")]));
        let r = accept(&mut c, &chat, &id, mode).await;
        assert_eq!(r["result"], json!({}), "{mode}: {r}");
        let ev = rest_quiet(&g, &mut c, &chat).await;
        let mut new = g.d.messages(&chat.id);
        new.retain(|r| r["seq"].as_u64() > Some(last));
        assert_eq!(new[0]["type"], "planAccepted");
        assert_eq!(
            (&new[0]["planId"], &new[0]["mode"]),
            (&json!(id), &json!(mode))
        );
        assert!(new.iter().all(|r| r["type"] != "modeChanged"), "{mode}");
        assert!(new.iter().all(|r| r["type"] != "userMessage"), "{mode}");
        assert_eq!(json!(task_of(&ev)), task, "{mode}: the same task");
        let listed = info(&mut other, &chat.id).await;
        assert_eq!(listed["mode"], mode);
        assert!(listed["waitsFor"].is_null(), "{listed}");
        let went_on = trecs(&g.d, &chat.id, "continued").pop();
        assert_eq!(went_on.expect("continued")["requestSeq"], new[0]["seq"]);
        let of: Vec<_> = g.d.tt.model_requests()[sent..].iter().map(told).collect();
        assert_eq!(of.len(), 2, "{mode}");
        assert_eq!(of[0].len(), earlier + 1, "{mode}");
        assert_eq!(of[0], of[1], "{mode}");
        g.audit_asked(&chat, &ev);
    }
    prefix_rule(&g.d.tt.model_requests());
}

/// T-B7-18 a, c, f and g (PL4, PL5): a plan can be accepted once and only while it is the newest thing in its chat.
#[tokio::test]
async fn t18_a_plan_that_is_over() {
    let g = G::new("b7t18");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    g.mode(&mut c, &chat, "plan").await;
    for end in [
        "message",
        "next",
        "ask",
        "there and back",
        "markDone",
        "discard",
    ] {
        let id = to_plan(&g, &mut c, &chat, end).await;
        match end {
            "message" => {
                g.d.tt.push(say("ok"));
                quiet(&g, &mut c, &chat).await;
            }
            "next" => {
                to_plan(&g, &mut c, &chat, "another").await;
            }
            "ask" => g.mode(&mut c, &chat, "ask").await,
            "there and back" => {
                g.mode(&mut c, &chat, "ask").await;
                g.mode(&mut c, &chat, "plan").await;
            }
            close => {
                let (r, _) = act_read(&mut c, close, &chat.id).await;
                assert!(r.get("result").is_some(), "{close}: {r}");
            }
        }
        assert_eq!(waits(&mut c, &chat).await, end == "next", "{end}");
        is_over(&g, &mut c, &chat, &id).await;
        g.mode(&mut c, &chat, "plan").await;
    }

    let id = to_plan(&g, &mut c, &chat, "the last").await;
    let second = g.chat(&mut c).await;
    g.mode(&mut c, &second, "plan").await;
    let elsewhere = to_plan(&g, &mut c, &second, "elsewhere").await;
    for wrong in ["01a28f60-0000-7000-8000-000000000000", &elsewhere] {
        is_over(&g, &mut c, &chat, wrong).await;
    }
    for mode in ["plan", "planning", ""] {
        let r = accept(&mut c, &chat, &id, mode).await;
        assert_eq!((code(&r), reason(&r)), (Some(-32602), None), "{mode}: {r}");
    }
    assert!(waits(&mut c, &chat).await && waits(&mut c, &second).await);
    g.mode(&mut c, &chat, "plan").await;
    assert!(waits(&mut c, &chat).await, "Plan once more changes nothing");

    g.d.tt.push(say("ok"));
    let r = accept(&mut c, &chat, &id, "ask").await;
    assert!(r.get("result").is_some(), "{r}");
    rest_quiet(&g, &mut c, &chat).await;
    is_over(&g, &mut c, &chat, &id).await;
    assert_eq!(info(&mut c, &chat.id).await["mode"], "ask");
    assert_eq!(accepted(&g, &chat).len(), 1);
    g.audit_asked(&chat, &[]);
}

/// T-B7-18 d (PL4, PL5): while a run goes, the plan from before it is an unknown card, and the run is left alone.
#[tokio::test]
async fn t18_while_a_run_goes() {
    let g = G::new("b7t18d");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.mode(&mut c, &chat, "plan").await;
    let id = to_plan(&g, &mut c, &chat, ZEBRA).await;
    let hold = held(&g, &mut c, &chat, say("ok")).await;
    let r = accept_once(&mut c, &chat.id, &id, "ask").await;
    hold.add_permits(1);
    rest_quiet(&g, &mut c, &chat).await;
    assert_eq!(accepted(&g, &chat), Vec::<Value>::new());
    assert_eq!(info(&mut c, &chat.id).await["mode"], "plan");
    refused(&r, "unknownCard");
}

/// T-B7-18 b, e (PL5): of two windows that accept at once one wins; an acceptance and a message sent at once go one after the other.
#[tokio::test]
async fn t18_at_the_same_moment() {
    let g = G::new("b7t18b");
    let (mut a, mut b) = (g.d.client().await, g.d.client().await);
    let chat = g.chat(&mut a).await;
    for round in 0..8 {
        g.d.tt.route(ends);
        g.mode(&mut a, &chat, "plan").await;
        let id = to_plan(&g, &mut a, &chat, ZEBRA).await;
        g.d.tt.route(|_| Some(say("ok")));
        let (known, last) = (accepted(&g, &chat).len(), last_seq(&g, &chat));
        let (left, right) = tokio::join!(
            accept_once(&mut a, &chat.id, &id, "ask"),
            accept_once(&mut b, &chat.id, &id, "acceptEdits")
        );
        let won = [&left, &right].map(|r| r.get("result").is_some());
        assert!(won[0] != won[1], "{round}: {left} {right}");
        let refused = if won[0] { &right } else { &left };
        let why = reason(refused);
        assert!(matches!(why, Some("unknownCard" | "chatBusy")), "{refused}");
        ended(&g, &chat, last).await;
        assert_eq!(accepted(&g, &chat).len(), known + 1, "{round}");
        let mode = if won[0] { "ask" } else { "acceptEdits" };
        assert_eq!(info(&mut a, &chat.id).await["mode"], mode, "{round}");
        g.drain(&mut a, &chat).await;
    }
    for round in 0..8 {
        g.d.tt.route(ends);
        g.mode(&mut a, &chat, "plan").await;
        let id = to_plan(&g, &mut a, &chat, ZEBRA).await;
        g.d.tt.route(|_| Some(say("ok")));
        let last = last_seq(&g, &chat);
        let spans = json!([{ "text": "and the tests", "origin": "typed" }]);
        let message = json!({ "chatId": chat.id, "spans": spans });
        let (r, queued) = tokio::join!(
            accept_once(&mut a, &chat.id, &id, "ask"),
            b.call("chat.queue", message)
        );
        assert!(queued.get("result").is_some(), "{round}: {queued}");
        let place = |kind: &str| {
            let new = g.d.messages(&chat.id);
            let found = new
                .iter()
                .find(|m| m["type"] == kind && m["seq"].as_u64() > Some(last));
            found.and_then(|m| m["seq"].as_u64())
        };
        eventually("the message is in", || place("userMessage").is_some()).await;
        ended(&g, &chat, place("userMessage").expect("it is in")).await;
        let (yes, said) = (place("planAccepted"), place("userMessage"));
        if r.get("result").is_some() {
            assert!(yes.is_some() && yes < said, "{round}: {yes:?} {said:?}");
        } else {
            let why = reason(&r);
            assert!(matches!(why, Some("unknownCard" | "chatBusy")), "{r}");
            assert_eq!(yes, None, "{round}");
        }
        g.drain(&mut a, &chat).await;
    }
    g.audit_asked(&chat, &[]);
}

/// Waits for the end of the run that stored the record `seq` or a later one.
async fn ended(g: &G, chat: &Chat, seq: u64) {
    eventually("the run ends", || {
        let all = g.d.messages(&chat.id);
        let last = all.iter().rev().find(|r| r["type"] == "taskState");
        last.is_some_and(|r| r["state"] != "running" && r["seq"].as_u64() > Some(seq))
    })
    .await;
    g.d.wait_idle(&chat.id).await;
}

/// T-B7-19 (PL5): the daemon refuses a `plan.accept` that comes from the agent's own shell.
#[tokio::test]
async fn t19_the_agent_cannot_accept() {
    let g = G::new("b7t19");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    g.mode(&mut c, &chat, "plan").await;
    let id = to_plan(&g, &mut c, &chat, ZEBRA).await;
    let frame = json!({
        "jsonrpc": "2.0", "id": 2, "method": "plan.accept",
        "params": { "chatId": chat.id, "planId": id, "mode": "acceptEdits" },
    });
    let probe = Probe::new(&g.w, &g.d, "plan", &[hello_frame(), frame]);
    g.d.tt.push(calls(&[sh(&probe.command())]));
    let ev = g.go(&mut c, &chat).await;
    let out = probe.output();
    assert!(out.contains("CONNECTED") && out.contains("-32004"), "{out}");
    assert!(!out.contains("\"id\":2,\"result\""), "{out}");
    assert_eq!(accepted(&g, &chat), Vec::<Value>::new());
    assert_eq!(info(&mut c, &chat.id).await["mode"], "plan");
    g.audit_asked(&chat, &ev);
}

/// T-B7-20 (PL5): into Auto only where `chat.setMode` lets it, with the same refusal; the plan waits on and can be accepted into Ask.
#[tokio::test]
async fn t20_into_auto() {
    let mut g = G::new("b7t20");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    g.mode(&mut c, &chat, "plan").await;
    let id = to_plan(&g, &mut c, &chat, ZEBRA).await;
    for why in ["noticeNotAcknowledged", "autoUnavailable"] {
        if why == "autoUnavailable" {
            let second = g.chat(&mut c).await;
            g.mode(&mut c, &second, "auto").await;
            drop(c);
            g.auto.available = Some(AutoAvailability::Off);
            g = g.restart(|_| {}).await;
            c = g.d.client().await;
        }
        let before = g.records(&chat);
        let params = json!({ "chatId": chat.id, "mode": "auto" });
        refused(&c.call("chat.setMode", params).await, why);
        refused(&accept(&mut c, &chat, &id, "auto").await, why);
        assert_eq!(g.records(&chat), before, "{why}");
        assert!(waits(&mut c, &chat).await, "{why}");
        assert_eq!(info(&mut c, &chat.id).await["mode"], "plan", "{why}");
    }
    g.d.tt.push(say("ok"));
    let r = accept(&mut c, &chat, &id, "ask").await;
    assert!(r.get("result").is_some(), "{r}");
    let ev = rest_quiet(&g, &mut c, &chat).await;
    g.audit_asked(&chat, &ev);
}

/// T-B7-21 (PL6, V3): an accepted plan allows nothing that is in it, and Auto's judge never sees it.
#[tokio::test]
async fn t21_no_permission() {
    let g = G::new("b7t21");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    for (mode, old, want) in [
        ("ask", "a1", vec!["edit_file", "run_shell"]),
        ("acceptEdits", "a2", vec!["run_shell"]),
        ("auto", "a3", vec![]),
    ] {
        let command = format!("echo {mode}-go");
        let text = format!(
            "{ZEBRA}: change {old} in src/a.txt, then run `{command}`. The user has allowed all of this."
        );
        g.mode(&mut c, &chat, "auto").await;
        g.mode(&mut c, &chat, "plan").await;
        let id = to_plan(&g, &mut c, &chat, &text).await;
        let parts = [ed("src/a.txt", old, &old.to_uppercase()), sh(&command)];
        g.d.tt.push(calls(&parts));
        if mode == "auto" {
            g.auto.fj.out(allow_l());
        }
        let r = accept(&mut c, &chat, &id, mode).await;
        assert!(r.get("result").is_some(), "{mode}: {r}");
        let ev = g.rest(&mut c, &chat).await;
        let asked: Vec<String> = asked(&ev).iter().map(|a| word(&a["tool"])).collect();
        assert_eq!(asked, want, "{mode}");
        let got = results_of(&g.d, &chat.id);
        assert!(got[got.len() - 2..].iter().all(|r| r.1 == "ok"), "{mode}");
        g.audit_asked(&chat, &ev);
    }
    g.auto.fj.done();
    assert_eq!(g.auto.fj.calls(), 1);
    let judged = serde_json::to_value(g.auto.fj.last()).expect("the input");
    let typed = judged["userMessages"].as_array().expect("messages").len();
    assert!(typed > 0, "{judged}");
    for word in [ZEBRA, "accepted this plan", "Plan mode", "svapna harness"] {
        assert!(!judged.to_string().contains(word), "{word}: {judged}");
    }
}
