//! The mode changes while something goes on (MD4, PL2): T-B7-06 to 08.

use serde_json::json;
use svapna_agent::plan::{NOT_IN_PLAN, REFUSED};

use crate::h::*;
use crate::p::*;

/// T-B7-06 (MD4, PL2): the mode counts as it is when a call is about to run, and a plan is stored only if the chat is in Plan then.
#[tokio::test]
async fn t06_during_a_run() {
    let g = G::new("b7t06");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    let edit = || ed("src/a.txt", "a2", "A2");
    let no_edit = res("edit_file", "error", REFUSED);

    for (from, path) in [
        ("acceptEdits", vec!["plan"]),
        ("ask", vec!["plan", "ask", "plan"]),
    ] {
        g.mode(&mut c, &chat, from).await;
        let hold = held(&g, &mut c, &chat, calls(&[edit()])).await;
        for mode in path {
            g.mode(&mut c, &chat, mode).await;
        }
        hold.add_permits(1);
        rest_quiet(&g, &mut c, &chat).await;
        assert_eq!(last_result(&g, &chat), no_edit, "from {from}");
    }

    g.mode(&mut c, &chat, "ask").await;
    let known = result_count(&g, &chat);
    let hold = held(&g, &mut c, &chat, calls(&[edit(), plan("late")])).await;
    g.mode(&mut c, &chat, "plan").await;
    hold.add_permits(1);
    let ev = rest_quiet(&g, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    let want = [not_run("edit_file"), shown()];
    assert_eq!(results_after(&g, &chat, known), want);
    assert!(waits(&mut c, &chat).await);
    let id = plan_id(&g, &chat);
    g.mode(&mut c, &chat, "ask").await;
    assert!(!waits(&mut c, &chat).await, "the switch answers it");
    is_over(&g, &mut c, &chat, &id).await;

    for (mode, call, asks) in [
        ("acceptEdits", edit(), 0),
        ("ask", ed("src/b.txt", "b1", "B1"), 1),
    ] {
        g.mode(&mut c, &chat, "plan").await;
        let known = result_count(&g, &chat);
        let hold = held(&g, &mut c, &chat, calls(&[plan("too late"), call])).await;
        g.mode(&mut c, &chat, mode).await;
        hold.add_permits(1);
        let ev = g.rest(&mut c, &chat).await;
        assert_eq!(asked(&ev).len(), asks, "{mode}");
        let got = results_after(&g, &chat, known);
        assert_eq!(got[0], res("propose_plan", "error", NOT_IN_PLAN));
        assert_eq!((got.len(), got[1].1.as_str()), (2, "ok"), "{mode}");
    }
    assert_eq!(plans(&g, &chat).len(), 1, "only the one that waited");

    g.mode(&mut c, &chat, "acceptEdits").await;
    let parts = [sh(&g.waiting("w")), ed("src/b.txt", "b2", "B2")];
    g.begin(&mut c, &chat, vec![calls(&parts)]).await;
    g.started(&mut c, &chat, "w").await;
    g.mode(&mut c, &chat, "plan").await;
    g.release("w");
    rest_quiet(&g, &mut c, &chat).await;
    let got = results_of(&g.d, &chat.id);
    assert_eq!(got[got.len() - 2].1, "ok", "the command ended by itself");
    assert_eq!(got[got.len() - 1], no_edit);
    g.audit_asked(&chat, &[]);
}

/// T-B7-07 (MD4): the switch answers a waiting card for an edit, in every window; a command's card waits on with two answers, for good.
#[tokio::test]
async fn t07_while_a_card_waits() {
    let g = G::new("b7t07");
    let (mut c, mut other) = (g.d.client().await, g.d.client().await);
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    let before = still(&g, &chat);
    let replies = vec![calls(&[ed("src/a.txt", "a2", "A2")])];
    g.begin(&mut c, &chat, replies).await;
    let waiting = card(&mut c, &chat, "permissionAsked").await;
    let all = json!({ "chatId": chat.id, "afterSeq": 0 });
    let r = other.call("chat.subscribe", all).await;
    assert!(r.get("result").is_some(), "{r}");
    g.mode(&mut c, &chat, "plan").await;
    let ev = rest_quiet(&g, &mut c, &chat).await;
    let folded = card(&mut other, &chat, "permissionCancelled").await;
    assert_eq!(folded["askId"], waiting["askId"]);
    assert_eq!(last_result(&g, &chat), res("edit_file", "error", REFUSED));
    let r = answer(&mut other, &chat.id, &waiting, "allowOnce").await;
    refused(&r, "notPending");
    assert!(still(&g, &chat) == before);
    g.audit_asked(&chat, &ev);

    for mode in ["ask", "acceptEdits", "auto"] {
        g.mode(&mut c, &chat, mode).await;
        if mode == "auto" {
            g.auto.fj.out(ask("machineState"));
        }
        g.begin(&mut c, &chat, vec![calls(&[sh("echo hi")])]).await;
        let waiting = card(&mut c, &chat, "permissionAsked").await;
        let offers = waiting["offers"].as_array().map(Vec::len);
        assert!(offers > Some(2), "{mode}: {waiting}");
        g.mode(&mut c, &chat, "plan").await;
        if mode == "ask" {
            g.mode(&mut c, &chat, "ask").await;
        }
        for more in ["alwaysAllow", "allowForTask"] {
            let r = answer(&mut c, &chat.id, &waiting, more).await;
            refused(&r, "notOffered");
        }
        let r = answer(&mut c, &chat.id, &waiting, "allowOnce").await;
        assert!(r.get("result").is_some(), "{mode}: {r}");
        rest_quiet(&g, &mut c, &chat).await;
        assert_eq!(last_result(&g, &chat).1, "ok", "{mode}");
    }
    g.auto.fj.done();
    assert!(still(&g, &chat) == before, "no rule, no change");

    for round in 0..10 {
        g.mode(&mut c, &chat, "ask").await;
        let name = format!("n{round}.txt");
        g.begin(&mut c, &chat, vec![calls(&[wr(&name, "x")])]).await;
        let waiting = card(&mut c, &chat, "permissionAsked").await;
        tokio::join!(
            answer(&mut c, &chat.id, &waiting, "allowOnce"),
            g.mode(&mut other, &chat, "plan")
        );
        rest_quiet(&g, &mut c, &chat).await;
        let (_, outcome, text) = last_result(&g, &chat);
        let is_written = chat.clone.join(&name).exists();
        assert_eq!(outcome == "ok", is_written, "{round}: {text}");
        assert!(is_written || text == REFUSED, "{round}: {text}");
    }
}

/// T-B7-07 e (MD4): "Initialise git?" folds at the switch if an edit raised it, and waits on if a command did.
#[tokio::test]
async fn t07_initialise_git() {
    let g = G::new("b7t07e");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = plain_chat(&g, &mut c).await;
    let replies = vec![calls(&[wr("new.txt", "x")])];
    g.begin(&mut c, &chat, replies).await;
    let offer = card(&mut c, &chat, "initGitOffered").await;
    g.mode(&mut c, &chat, "plan").await;
    rest_quiet(&g, &mut c, &chat).await;
    let folded = recs(&g.d, &chat.id, "permissionCancelled");
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0]["askId"], offer["askId"]);
    assert_eq!(last_result(&g, &chat), res("write_file", "error", REFUSED));

    g.mode(&mut c, &chat, "ask").await;
    g.begin(&mut c, &chat, vec![calls(&[sh("echo hi")])]).await;
    let offer = card(&mut c, &chat, "initGitOffered").await;
    g.mode(&mut c, &chat, "plan").await;
    let r = answer(&mut c, &chat.id, &offer, "deny").await;
    assert!(r.get("result").is_some(), "it still waits: {r}");
    rest_quiet(&g, &mut c, &chat).await;
    let (_, outcome, text) = last_result(&g, &chat);
    assert_eq!(outcome, "error");
    assert_ne!(text, REFUSED);
    assert!(!g.w.plain.join(".git").exists());
    assert!(!g.w.plain.join("new.txt").exists());
}

/// T-B7-08 (MD4): a command that Auto's judge is thinking about at the switch asks, and the judge's answer is no longer waited for.
#[tokio::test]
async fn t08_while_the_judge_thinks() {
    let g = G::new("b7t08");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    g.mode(&mut c, &chat, "auto").await;
    g.auto.fj.push(crate::h3::Step::Hang);
    g.begin(&mut c, &chat, vec![calls(&[sh("echo hi")])]).await;
    g.auto.fj.wait_hang(1).await;
    g.mode(&mut c, &chat, "plan").await;
    let waiting = card(&mut c, &chat, "permissionAsked").await;
    assert_eq!(waiting["offers"], json!(TWO));
    assert_eq!(waiting["reasons"][0], "planMode");
    let r = answer(&mut c, &chat.id, &waiting, "allowOnce").await;
    assert!(r.get("result").is_some(), "{r}");
    let ev = rest_quiet(&g, &mut c, &chat).await;
    assert_eq!(last_result(&g, &chat).1, "ok");
    assert_eq!(g.auto.fj.calls(), 1);
    g.auto.fj.done();
    g.audit_asked(&chat, &ev);
}
