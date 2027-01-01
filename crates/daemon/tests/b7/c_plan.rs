//! The plan tool, svapna's notes and a turn with a plan (PL1 to PL3): T-B7-10, 11 and 13 to 15.

use serde_json::{Value, json};
use svapna_agent::plan::{ACCEPTED_NOTE, BEGAN_NOTE, ENDED_NOTE, NOT_IN_PLAN};

use crate::h::*;
use crate::p::*;

/// The notes about Plan in the last request, in order.
fn notes(g: &G) -> Vec<&'static str> {
    let last = g.d.tt.model_requests().pop().expect("a request");
    let name = |(_, text): &(String, String)| match text.as_str() {
        BEGAN_NOTE => Some("began"),
        ENDED_NOTE => Some("ended"),
        ACCEPTED_NOTE => Some("accepted"),
        _ => None,
    };
    contents(&last).iter().filter_map(name).collect()
}

async fn queue(c: &mut Client, chat: &Chat, text: &str) -> String {
    let spans = json!([{ "text": text, "origin": "typed" }]);
    let params = json!({ "chatId": chat.id, "spans": spans });
    let r = c.call("chat.queue", params).await;
    r["result"]["queueId"]
        .as_str()
        .unwrap_or_else(|| panic!("chat.queue: {r}"))
        .to_owned()
}

/// T-B7-10, 11 (PL1): through every mode the tools are the same and each request goes on from the one before; the notes come after results, and only where the mode differs from the last one.
#[tokio::test]
async fn t10_the_notes_and_the_cache() {
    let g = G::new("b7t10");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    let read = || calls(&[rd("src/a.txt")]);
    let mut want = Vec::new();
    for (mode, note) in [
        ("plan", Some("began")),
        ("ask", Some("ended")),
        ("acceptEdits", None),
    ] {
        g.mode(&mut c, &chat, mode).await;
        g.d.tt.push(say("hi"));
        quiet(&g, &mut c, &chat).await;
        want.extend(note);
        assert_eq!(notes(&g), want, "{mode}");
    }

    let three = [rd("src/a.txt"), sh(&g.waiting("w")), rd("src/b.txt")];
    g.begin(&mut c, &chat, vec![calls(&three)]).await;
    g.started(&mut c, &chat, "w").await;
    g.mode(&mut c, &chat, "plan").await;
    g.release("w");
    rest_quiet(&g, &mut c, &chat).await;
    want.push("began");
    assert_eq!(notes(&g), want);
    let last = g.d.tt.model_requests().pop().expect("a request");
    let sent = last.body["contents"].as_array().expect("contents");
    let [.., told, note] = sent.as_slice() else {
        panic!("{sent:#?}");
    };
    assert_eq!(told["parts"].as_array().map(Vec::len), Some(3));
    assert_eq!(note["parts"][0]["text"], BEGAN_NOTE);

    let hold = held(&g, &mut c, &chat, read()).await;
    g.mode(&mut c, &chat, "ask").await;
    g.mode(&mut c, &chat, "plan").await;
    hold.add_permits(1);
    rest_quiet(&g, &mut c, &chat).await;
    assert_eq!(notes(&g), want, "there and back before the next place");

    g.mode(&mut c, &chat, "ask").await;
    let hold = held(&g, &mut c, &chat, read()).await;
    g.mode(&mut c, &chat, "plan").await;
    queue(&mut c, &chat, "and the tests").await;
    g.d.tt.push(say("ok"));
    hold.add_permits(1);
    rest_quiet(&g, &mut c, &chat).await;
    want.extend(["ended", "began"]);
    assert_eq!(notes(&g), want);
    let last = g.d.tt.model_requests().pop().expect("a request");
    let told = contents(&last);
    let told = told.iter().filter(|(_, text)| text == "and the tests");
    assert_eq!(told.count(), 1);

    let id = to_plan(&g, &mut c, &chat, ZEBRA).await;
    g.d.tt.push(read());
    let r = accept(&mut c, &chat, &id, "acceptEdits").await;
    assert_eq!(r["result"], json!({}), "{r}");
    rest_quiet(&g, &mut c, &chat).await;
    want.extend(["accepted", "ended"]);
    assert_eq!(notes(&g), want);
    g.mode(&mut c, &chat, "auto").await;
    g.d.tt.push(say("hi"));
    quiet(&g, &mut c, &chat).await;
    assert_eq!(notes(&g), want);

    let sent = g.d.tt.model_requests();
    let tools = sent[0].body["tools"].to_string();
    assert!(tools.contains("propose_plan") && tools.contains("Only in Plan mode"));
    for (i, request) in sent.iter().enumerate() {
        assert_eq!(request.body["tools"].to_string(), tools, "request {i}");
    }
    prefix_rule(&sent);
    g.audit_asked(&chat, &[]);
}

/// T-B7-13 (PL1, PL2): what counts as a plan, and when.
#[tokio::test]
async fn t13_what_is_a_plan() {
    let g = G::new("b7t13");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    for mode in ["ask", "acceptEdits", "auto"] {
        g.mode(&mut c, &chat, mode).await;
        g.d.tt.push(proposes("x"));
        let ev = quiet(&g, &mut c, &chat).await;
        let want = res("propose_plan", "error", NOT_IN_PLAN);
        assert_eq!(last_result(&g, &chat), want, "{mode}");
        assert_eq!(end_state(&ev)["state"], "finished", "{mode}");
    }
    g.mode(&mut c, &chat, "plan").await;
    let long = "x".repeat(20_001);
    for (text, why) in [("", "empty"), (" \n\t ", "empty"), (long.as_str(), "20000")] {
        g.d.tt.push(proposes(text));
        let ev = quiet(&g, &mut c, &chat).await;
        let (_, outcome, said) = last_result(&g, &chat);
        assert_eq!(outcome, "error", "{why}");
        assert!(said.contains(why), "{said}");
        assert_eq!(end_state(&ev)["state"], "finished", "{why}");
    }
    assert_eq!(plans(&g, &chat), Vec::<Value>::new());
    for text in ["x".to_owned(), "\u{1F600}".repeat(20_000)] {
        to_plan(&g, &mut c, &chat, &text).await;
        let stored = plans(&g, &chat).pop().expect("a plan");
        assert!(stored["text"] == *text, "stored as it was written");
    }
    g.d.tt.route(|_| None);
    g.d.tt.push_all([proposes(&long), proposes("shorter")]);
    let ev = quiet(&g, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    assert_eq!(plans(&g, &chat).pop().expect("a plan")["text"], "shorter");
    g.audit_asked(&chat, &ev);
}

/// T-B7-14 (PL2): with a valid plan in the turn nothing else of it runs or asks, each call has its result, and no model call follows; an invalid call has the whole turn asked again.
#[tokio::test]
async fn t14_a_turn_with_a_plan() {
    let g = G::new("b7t14");
    let mut c = g.d.client().await;
    g.d.tt.route(ends);
    let chat = g.chat(&mut c).await;
    seed(&g, &chat);
    g.mode(&mut c, &chat, "plan").await;
    let before = still(&g, &chat);
    let echo = || sh("echo hi");
    let long = "x".repeat(20_001);
    let rows = [
        (vec![echo(), plan("b1")], vec!["run_shell", ""], "b1"),
        (vec![plan("b2"), echo()], vec!["", "run_shell"], "b2"),
        (
            vec![
                rd("src/a.txt"),
                plan("b3"),
                ed("src/a.txt", "a2", "A2"),
                finish("x"),
            ],
            vec!["read_file", "", "edit_file", "finish_task"],
            "b3",
        ),
        (
            vec![plan("one"), rd("src/a.txt"), plan("two")],
            vec!["propose_plan", "read_file", ""],
            "two",
        ),
        (
            vec![plan("good"), plan(&long)],
            vec!["", "propose_plan"],
            "good",
        ),
    ];
    for (parts, want, text) in rows {
        let (known, sent) = (result_count(&g, &chat), requests(&g));
        to_plan_by(&g, &mut c, &chat, &parts).await;
        let name = |name: &&str| {
            if name.is_empty() {
                shown()
            } else {
                not_run(name)
            }
        };
        let want: Vec<Res> = want.iter().map(name).collect();
        assert_eq!(results_after(&g, &chat, known), want, "{text}");
        assert_eq!(requests(&g), sent + 1, "{text}: no model call follows");
        let stored = plans(&g, &chat).pop().expect("a plan");
        assert_eq!(stored["text"], text);
        let seq = stored["seq"].as_u64().expect("seq");
        let mut after = vec!["toolResult"; parts.len()];
        after.push("taskState");
        assert_eq!(types_after(&g.d, &chat.id, seq), after, "{text}");
    }
    let stored = plans(&g, &chat).len();

    let known = result_count(&g, &chat);
    g.d.tt.push(calls(&[plan(&long), rd("src/a.txt")]));
    let ev = quiet(&g, &mut c, &chat).await;
    let got = results_after(&g, &chat, known);
    assert_eq!((got[0].1.as_str(), got[1].1.as_str()), ("error", "ok"));
    assert_ne!(end_state(&ev)["state"], "waiting", "the run went on");

    let known = result_count(&g, &chat);
    g.d.tt
        .push(calls(&[plan("good"), call("read_file", &json!({}))]));
    quiet(&g, &mut c, &chat).await;
    let got = results_after(&g, &chat, known);
    assert_eq!((got[0].1.as_str(), got[1].1.as_str()), ("notRun", "error"));
    assert_eq!(plans(&g, &chat).len(), stored);
    assert!(still(&g, &chat) == before);
    g.audit_asked(&chat, &ev);
}

/// T-B7-15 (PL3, V7): a message queued while the plan is written goes in instead of the wait, after the results; one taken back doesn't. Stop stores no plan.
#[tokio::test]
async fn t15_a_queued_message() {
    let g = G::new("b7t15");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.mode(&mut c, &chat, "plan").await;
    let after = |id: &str| {
        let plans = plans(&g, &chat);
        let of = plans.iter().find(|p| p["planId"] == id).expect("the plan");
        types_after(&g.d, &chat.id, of["seq"].as_u64().expect("seq"))
    };

    let hold = held(&g, &mut c, &chat, proposes("one")).await;
    queue(&mut c, &chat, "leave it").await;
    g.d.tt.push(say("as you say"));
    hold.add_permits(1);
    let ev = rest_quiet(&g, &mut c, &chat).await;
    assert_ne!(end_state(&ev)["state"], "waiting");
    let id = plan_id(&g, &chat);
    assert_eq!(after(&id)[..2], ["toolResult", "userMessage"]);
    assert!(!waits(&mut c, &chat).await);
    is_over(&g, &mut c, &chat, &id).await;
    let last = g.d.tt.model_requests().pop().expect("a request");
    assert_eq!(last_user(&last), "leave it");

    let hold = held(&g, &mut c, &chat, proposes("two")).await;
    queue(&mut c, &chat, "m1").await;
    queue(&mut c, &chat, "m2").await;
    g.d.tt.push(proposes("three"));
    hold.add_permits(1);
    let ev = rest_quiet(&g, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    let two = word(&plans(&g, &chat)[1]["planId"]);
    let order = ["toolResult", "userMessage", "userMessage"];
    assert_eq!(after(&two)[..3], order);
    is_over(&g, &mut c, &chat, &two).await;
    assert!(waits(&mut c, &chat).await, "the next plan waits");

    let hold = held(&g, &mut c, &chat, proposes("four")).await;
    let taken = queue(&mut c, &chat, "no").await;
    let params = json!({ "chatId": chat.id, "queueId": taken });
    let r = c.call("chat.unqueue", params).await;
    assert!(r.get("result").is_some(), "{r}");
    hold.add_permits(1);
    rest_quiet(&g, &mut c, &chat).await;
    assert!(waits(&mut c, &chat).await);
    assert_eq!(plans(&g, &chat).len(), 4);

    let hold = held(&g, &mut c, &chat, proposes("five")).await;
    g.stop(&mut c, &chat).await;
    hold.add_permits(1);
    let ev = rest_quiet(&g, &mut c, &chat).await;
    assert_eq!(end_state(&ev)["reason"], "userStopped");
    assert_eq!(plans(&g, &chat).len(), 4, "no plan from a stopped turn");
    assert!(!waits(&mut c, &chat).await);
    g.audit_asked(&chat, &ev);
}
