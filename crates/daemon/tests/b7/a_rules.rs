//! What runs, asks and is refused in Plan (MD2, MD3, PL8): T-B7-01 to 05.

use serde_json::{Value, json};
use svapna_agent::plan::REFUSED;

use crate::h::*;
use crate::h3::allow_s;
use crate::p::*;

/// T-B7-01, 02 (MD2, V1): reading runs without a question; every file edit is refused at once, whatever the rules, the mode before or the folder are.
#[tokio::test]
async fn t02_edits_are_refused() {
    let g = G::new("b7t02");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    seed(&g, &chat);
    let before = still(&g, &chat);
    let mut ev = Ev::new();
    for mode in ["ask", "acceptEdits", "auto"] {
        g.mode(&mut c, &chat, mode).await;
        g.mode(&mut c, &chat, "plan").await;
        let known = result_count(&g, &chat);
        g.d.tt.push(calls(&[
            rd("src/a.txt"),
            call("list", &json!({ "path": "." })),
            call("search", &json!({ "pattern": "a2" })),
            ed("src/a.txt", "a2", "A2"),
            wr("new.txt", "x"),
            wr("docs/new.md", "x"),
            wr("locked/new.md", "x"),
        ]));
        ev.extend(quiet(&g, &mut c, &chat).await);
        let got = results_after(&g, &chat, known);
        assert_eq!(got.len(), 7, "{mode}: {got:#?}");
        assert!(got[..3].iter().all(|r| r.1 == "ok"), "{mode}: {got:#?}");
        let edits = ["edit_file", "write_file", "write_file", "write_file"];
        assert_eq!(got[3..], edits.map(|name| res(name, "error", REFUSED)));
        assert!(still(&g, &chat) == before, "{mode}: something changed");
    }
    assert_eq!(g.auto.fj.calls(), 0);
    g.audit_asked(&chat, &ev);

    let plain = plain_chat(&g, &mut c).await;
    g.mode(&mut c, &plain, "plan").await;
    g.d.tt.push(calls(&[wr("new.txt", "x")]));
    quiet(&g, &mut c, &plain).await;
    assert_eq!(last_result(&g, &plain), res("write_file", "error", REFUSED));
    assert!(!g.w.plain.join("new.txt").exists());
    assert!(!g.w.plain.join(".git").exists());
}

#[track_caller]
fn asks_in_plan(ask: &Value) {
    assert_eq!(ask["offers"], json!(TWO), "{ask}");
    assert_eq!(ask["reasons"][0], "planMode", "{ask}");
    assert!(ask["alwaysAllow"].is_null(), "{ask}");
    assert!(ask["stop"].is_null(), "{ask}");
}

/// T-B7-03 (MD3, V2): each command asks, also under an allow rule and right after the same yes; a deny rule refuses without a card; the order of a turn stays.
#[tokio::test]
async fn t03_commands_ask() {
    let g = G::new("b7t03");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    seed(&g, &chat);
    g.d.tt.push(calls(&[sh("echo zero")]));
    quiet(&g, &mut c, &chat).await;
    assert_eq!(last_result(&g, &chat).1, "ok", "the rule works in Ask");

    g.mode(&mut c, &chat, "plan").await;
    g.d.tt
        .push(calls(&[sh("git status"), sh("echo one"), sh("echo one")]));
    let mut ev = g.go(&mut c, &chat).await;
    assert_eq!(asked(&ev).len(), 3, "{ev:#?}");
    asked(&ev).iter().for_each(asks_in_plan);

    let last = last_seq(&g, &chat);
    g.d.tt.push(calls(&[
        sh("echo two"),
        ed("src/a.txt", "a2", "A2"),
        sh("echo three"),
    ]));
    ev = g.go(&mut c, &chat).await;
    let mut order = types_after(&g.d, &chat.id, last);
    order.retain(|t| t == "permissionAsked" || t == "toolResult");
    let (ask, result) = ("permissionAsked", "toolResult");
    assert_eq!(order, [ask, result, result, ask, result]);
    let got = results_of(&g.d, &chat.id);
    let outcomes: Vec<&str> = got[got.len() - 3..].iter().map(|r| r.1.as_str()).collect();
    assert_eq!(outcomes, ["ok", "error", "ok"]);
    g.audit_asked(&chat, &ev);

    let before = still(&g, &chat);
    let touch = format!("echo x >> {}", g.at("denied"));
    g.d.tt.push(calls(&[sh(&touch)]));
    run_with(&g.d, &mut c, &chat.id, always("deny")).await;
    assert!(!g.marked("denied"));
    g.d.tt.push(calls(&[sh("rm -f src/a.txt")]));
    quiet(&g, &mut c, &chat).await;
    let (_, outcome, text) = last_result(&g, &chat);
    assert_eq!(outcome, "error");
    assert_ne!(text, REFUSED, "the rule's own words");
    assert!(still(&g, &chat) == before);
}

/// T-B7-03 b (MD3): "Allow for this task", given in Auto, has no weight in Plan and counts again in Auto; the judge isn't asked about what runs in Plan.
#[tokio::test]
async fn t03_allow_for_this_task() {
    let g = G::new("b7t03b");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.mode(&mut c, &chat, "auto").await;
    let (second, third) = (gate(), gate());
    let same = || calls(&[sh("printf task-1")]);
    g.auto.fj.out(ask("machineState"));
    let replies = vec![
        same(),
        behind(same(), &second),
        behind(same(), &third),
        say("ok"),
    ];
    g.begin(&mut c, &chat, replies).await;
    let first = card(&mut c, &chat, "permissionAsked").await;
    let r = answer(&mut c, &chat.id, &first, "allowForTask").await;
    assert!(r.get("result").is_some(), "{r}");
    request(&g, 2).await;
    g.mode(&mut c, &chat, "plan").await;
    second.add_permits(1);
    let again = card(&mut c, &chat, "permissionAsked").await;
    asks_in_plan(&again);
    assert_eq!(g.auto.fj.calls(), 1, "no judge in Plan");
    let r = answer(&mut c, &chat.id, &again, "allowOnce").await;
    assert!(r.get("result").is_some(), "{r}");
    request(&g, 3).await;
    g.mode(&mut c, &chat, "auto").await;
    g.auto.fj.out(allow_s("machineState"));
    third.add_permits(1);
    rest_quiet(&g, &mut c, &chat).await;
    assert_eq!(last_result(&g, &chat).1, "ok");
    g.auto.fj.done();
    g.audit_asked(&chat, &[]);
}

/// T-B7-04, 07 f (MD3, MD4): the daemon takes neither of the two lasting answers for a card raised in Plan, also after Plan is left; a card for reading is as in Ask.
#[tokio::test]
async fn t04_two_answers() {
    let g = G::new("b7t04");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    seed(&g, &chat);
    let rules = rules_text(&g.d, &chat.project);
    g.mode(&mut c, &chat, "plan").await;
    // A command that no rule covers: in Ask its card offers a rule too (T-B7-07).
    g.begin(&mut c, &chat, vec![calls(&[sh("printf hi")])])
        .await;
    let waiting = card(&mut c, &chat, "permissionAsked").await;
    asks_in_plan(&waiting);
    for mode in ["plan", "ask", "auto"] {
        g.mode(&mut c, &chat, mode).await;
        for more in ["alwaysAllow", "allowForTask"] {
            let r = answer(&mut c, &chat.id, &waiting, more).await;
            refused(&r, "notOffered");
        }
        let listed = info(&mut c, &chat.id).await;
        assert_eq!(listed["pendingAskId"], waiting["askId"], "{mode}");
    }
    let r = answer(&mut c, &chat.id, &waiting, "allowOnce").await;
    assert!(r.get("result").is_some(), "{r}");
    let ev = rest_quiet(&g, &mut c, &chat).await;
    assert_eq!(last_result(&g, &chat).1, "ok");
    assert_eq!(rules_text(&g.d, &chat.project), rules);
    assert_eq!(g.auto.fj.calls(), 0);
    g.audit_asked(&chat, &ev);

    // A file each: after a "Deny" the same file's next card offers no rule, in any mode.
    let mut cards = Vec::new();
    for (mode, name) in [("ask", "notes.txt"), ("plan", "other.txt")] {
        g.mode(&mut c, &chat, mode).await;
        let outside = g.w.victim.join(name).display().to_string();
        g.d.tt.push(calls(&[rd(&outside)]));
        let ev = run_with(&g.d, &mut c, &chat.id, always("deny")).await;
        let asks = asked(&ev);
        assert_eq!(asks.len(), 1, "{mode}");
        let rule = word(&asks[0]["alwaysAllow"]).replace(name, "");
        cards.push((asks[0]["offers"].clone(), asks[0]["reasons"].clone(), rule));
    }
    assert_eq!(cards[0], cards[1]);
}

/// T-B7-05 (PL8, MD3, V2): `finish_task` works in Plan; what an allowed command changed goes through the checks and the gate card, whose plan is no plan to accept.
#[tokio::test]
async fn t05_finishing() {
    let g = G::new("b7t05");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    g.mode(&mut c, &chat, "plan").await;
    g.d.tt.push(fin("nothing to do"));
    let ev = quiet(&g, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "finished");

    let own = std::fs::read(g.w.repo.join("src/a.txt")).expect("a");
    g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
    g.d.tt.push(calls(&[sh("echo x >> src/a.txt")]));
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(asked(&ev).len(), 1);
    g.d.tt.push(fin("did a"));
    let ev = quiet(&g, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "finished");
    assert_eq!(g.finished(&chat)[0]["result"], "passed");
    assert!(g.task_finished(&chat)["commit"].is_string());
    let copy = std::fs::read_to_string(chat.clone.join("src/a.txt")).expect("a");
    assert!(copy.ends_with("x\n"), "{copy}");
    assert_eq!(
        std::fs::read(g.w.repo.join("src/a.txt")).expect("a"),
        own,
        "the review comes first"
    );

    let failing = allowing(0, planned(cfg(vec![fail("f")], vec![])));
    g.set(&mut c, &chat, &failing).await;
    g.d.tt.push(calls(&[sh("echo y >> src/b.txt")]));
    g.go(&mut c, &chat).await;
    g.d.tt.push(fin("did b"));
    let ev = quiet(&g, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    let gate_card = g.card(&chat);
    assert_eq!(gate_card["plan"], "shown", "showPlan as before");
    assert!(!waits(&mut c, &chat).await);
    is_over(&g, &mut c, &chat, &word(&gate_card["cardId"])).await;
    g.d.tt.push(calls(&[ed("src/b.txt", "b1", "B1")]));
    quiet(&g, &mut c, &chat).await;
    assert_eq!(last_result(&g, &chat), res("edit_file", "error", REFUSED));
    assert_eq!(plans(&g, &chat), Vec::<Value>::new());
    g.audit_asked(&chat, &ev);
}
