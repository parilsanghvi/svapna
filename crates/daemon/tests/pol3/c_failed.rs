//! `waitsFor` `failedCheck` (CE5): T-POL3-26 to 28.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::x::*;

/// T-POL3-26, 27: a run that ends waiting on a failed check waits until a new run, Mark done, Close task or Discard, and a run without a gate run doesn't bring it back.
#[tokio::test]
async fn t26_what_ends_it() {
    for end in ["run", "markDone", "close", "discard"] {
        let l = L::new(&format!("p26{end}")).await;
        let mut w = Watch::new(&l.g.d).await;
        fails(&l, &[m(APP)]).await;
        w.says(&l, 0, FAILED, end).await;
        drop(w);
        let l = stays(l, FAILED, "the check failed").await;

        let mut w = Watch::new(&l.g.d).await;
        let from = l.last_seq();
        let task = l.g.task_id(l.chat());
        if end == "run" {
            waiting(&l, vec![cut_off("stopping here")]).await;
        } else {
            l.act_ok(end).await;
        }
        if end == "markDone" {
            l.settled(&task).await;
        }
        w.says(&l, from, None, end).await;
        drop(w);
        let l = stays(l, None, end).await;
        l.audit().await;
    }
}

/// T-POL3-26 (CE5): while a run is at work the list has no `failedCheck`, and a run whose own check fails brings it back.
#[tokio::test]
async fn t26_while_it_runs_and_again() {
    let l = L::new("p26w").await;
    fails(&l, &[m(APP)]).await;
    let hold = gate();
    let mut c = l.listen().await;
    let reply = say("hm").with_step(0, Step::Gate(Arc::clone(&hold)));
    l.g.d.tt.push(reply);
    let r = l.g.d.send(&mut c, l.id(), "go on").await;
    assert!(r.get("result").is_some(), "{r}");
    until(&mut c, l.id(), "taskState").await;
    assert_eq!(listed(&l).await, None, "while it runs");
    hold.add_permits(1);
    l.g.d.collect(&mut c, l.id()).await;
    assert_eq!(listed(&l).await, None, "no gate run in it");
    fails(&l, &[]).await;
    drop(c);
    let l = stays(l, FAILED, "failed again").await;
    l.audit().await;
}

/// T-POL3-27 (CE5): the new run is told to every window as one without `failedCheck`, while it still runs.
#[tokio::test]
async fn t27_a_new_run_is_told() {
    let l = L::new("p27r").await;
    let mut w = Watch::new(&l.g.d).await;
    fails(&l, &[m(APP)]).await;
    w.says(&l, 0, FAILED, "failed").await;
    let hold = gate();
    let mut c = l.listen().await;
    let reply = say("hm").with_step(0, Step::Gate(Arc::clone(&hold)));
    l.g.d.tt.push(reply);
    let r = l.g.d.send(&mut c, l.id(), "go on").await;
    assert!(r.get("result").is_some(), "{r}");
    until(&mut c, l.id(), "taskState").await;
    w.told(l.id(), "the run began", |p| {
        p["state"] == "running" && waits(p).is_none()
    })
    .await;
    hold.add_permits(1);
    l.g.d.collect(&mut c, l.id()).await;
}

/// T-POL3-86 (CE5): the last gate run counts, not the last `finish_task`: one with arguments that never reach the checks leaves the failed check, also after a restart.
#[tokio::test]
async fn t86_a_call_without_a_gate_run() {
    let l = L::new("p86").await;
    break_check(&l);
    let bad = call("finish_task", &json!({ "summary": 5 }));
    let replies = vec![
        calls(&[m(APP), finish("x")]),
        calls(&[bad]),
        say("it failed"),
    ];
    waiting(&l, replies).await;
    assert_eq!(l.recs("gateFinished").len(), 1);
    let l = stays(l, FAILED, "the check failed").await;
    l.audit().await;
}

/// T-POL3-86 (CE5): a run the user stopped after its check failed didn't end waiting.
#[tokio::test]
async fn t86_a_stopped_run() {
    let l = L::new("p86s").await;
    l.mode("acceptEdits").await;
    break_check(&l);
    let hold = gate();
    l.g.d.tt.push_all([
        calls(&[m(APP), finish("x")]),
        say("hm").with_step(0, Step::Gate(Arc::clone(&hold))),
    ]);
    let mut c = l.listen().await;
    let asked = l.g.d.tt.model_requests().len();
    let r = l.g.d.send(&mut c, l.id(), "go").await;
    assert!(r.get("result").is_some(), "{r}");
    eventually("the answer after the failed check", || {
        !l.recs("gateFinished").is_empty() && l.g.d.tt.model_requests().len() == asked + 2
    })
    .await;
    l.g.stop(&mut c, l.chat()).await;
    l.g.d.wait_idle(l.id()).await;
    let last = l.recs("taskState").pop().expect("taskState");
    assert_eq!(last["state"], "stopped", "{last}");
    drop(c);
    let l = stays(l, None, "stopped").await;
    l.audit().await;
}

/// A chat whose failed check asked with a card.
async fn on_a_card(label: &str) -> L {
    let l = L::with(label, |c| c.gate_retries = 0).await;
    break_check(&l);
    waiting(&l, vec![calls(&[m(APP), finish("x")])]).await;
    l
}

/// T-POL3-28 (CE5): while the gate's card waits the chat has no `failedCheck`, also after a restart.
#[tokio::test]
async fn t28_a_card_waits() {
    let l = on_a_card("p28c").await;
    only_the_card(&l, "live").await;
    let l = l.restart().await;
    only_the_card(&l, "after a restart").await;
}

async fn only_the_card(l: &L, at: &str) {
    let mut c = l.g.d.client().await;
    let chat = info(&mut c, l.id()).await;
    let card = l.g.card(l.chat())["cardId"].clone();
    assert_eq!(chat["pendingGateCardId"], card, "{at}: {chat}");
    assert_eq!(waits(&chat), None, "{at}: {chat}");
}

/// T-POL3-28 (CE5): once the card is answered with Keep working, the failed check is what the chat waits for.
#[tokio::test]
async fn t28_after_keep_working() {
    let l = on_a_card("p28k").await;
    let mut w = Watch::new(&l.g.d).await;
    let mut c = l.g.d.client().await;
    let from = l.last_seq();
    let r = l.g.answer_card(&mut c, l.chat(), "keepWorking").await;
    assert_eq!(r["result"], json!({}), "{r}");
    w.says(&l, from, FAILED, "answered").await;
    let chat = info(&mut c, l.id()).await;
    assert_eq!(chat.get("pendingGateCardId"), None::<&Value>, "{chat}");
    drop((c, w));
    let l = stays(l, FAILED, "answered").await;
    l.audit().await;
}
