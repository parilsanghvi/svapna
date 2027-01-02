//! The plan before the card (E5): T-O3-29, 30 and 52's plan row.

use serde_json::{Value, json};

use crate::h::*;

/// The plan request's one addition to the agent's request (E5).
const NONE_MODE: &str = r#""toolConfig":{"functionCallingConfig":{"mode":"NONE"}},"#;

fn failing() -> svapna_protocol::ProjectConfig {
    planned(cfg(vec![fail("f")], vec![]))
}

fn plan_of(g: &G, chat: &Chat) -> Value {
    g.card(chat)["plan"].clone()
}

/// The text of every model message stored after `seq`.
fn said_after(g: &G, chat: &Chat, seq: u64) -> Vec<String> {
    g.d.messages(&chat.id)
        .iter()
        .filter(|r| r["type"] == "partEnd" && r["seq"].as_u64() > Some(seq))
        .map(|r| word(&r["text"]))
        .collect()
}

/// The raw request from its system instruction on: everything but `contents`, in the order it is sent.
fn fixed_part(request: &Req) -> String {
    let raw = String::from_utf8(request.raw.clone()).expect("utf-8");
    let at = raw
        .rfind(r#""systemInstruction""#)
        .expect("systemInstruction");
    raw[at..].to_owned()
}

/// T-O3-29 (E5, N10, Z11, O3-Q11, O3-A13): the plan request is the agent's next request byte for byte, with tool calls off and the note last; the note is stored first.
#[tokio::test]
async fn t29_the_plan_request() {
    let g = G::new("t29");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &allowing(0, failing())).await;
    let hold = gate();
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[finish("x"), rd("src/b.txt")]),
        say("plan: fix x").with_step(0, Step::Gate(hold.clone())),
    ]);
    let r = g.d.send(&mut c, &chat.id, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    let mut ev = Vec::new();
    while g.d.tt.model_requests().len() < 3 {
        let next = c
            .chat_event(&chat.id, std::time::Duration::from_millis(50))
            .await;
        let Some(next) = next else { continue };
        let e = next["event"].clone();
        if e["type"] == "permissionAsked" {
            answer(&mut c, &chat.id, &e, "allowOnce").await;
        }
        ev.push((next["seq"].as_u64().expect("seq"), e));
    }
    let note = g.d.messages(&chat.id).pop().expect("records");
    assert_eq!(note["type"], "harnessNote", "stored before the call");
    assert_eq!(note["kind"], "planRequest");
    assert_eq!(note["text"], PLAN);
    let mut other = g.d.client().await;
    let r = act(&mut other, "markDone", &chat.id).await;
    assert_eq!(reason(&r), Some("chatBusy"), "T-O3-52, M4: {r}");
    hold.add_permits(1);
    ev.extend(g.rest(&mut c, &chat).await);

    let sent = g.d.tt.model_requests();
    let (before, plan) = (&sent[1], &sent[2]);
    assert_eq!(before.path, plan.path, "the model");
    let body = fixed_part(plan);
    assert_eq!(body.matches(NONE_MODE).count(), 1, "{body}");
    assert_eq!(body.replace(NONE_MODE, ""), fixed_part(before));
    assert!(body.contains("\"tools\":["));
    let list = |r: &Req| r.body["contents"].as_array().expect("contents").clone();
    let (old, new) = (list(before), list(plan));
    assert_eq!(new[..old.len()], old[..]);
    let added: Vec<_> = contents(plan)[old.len()..].to_vec();
    let want = [
        ("model", "finish_task"),
        ("user", "response:finish_task"),
        ("user", PLAN),
    ]
    .map(|(a, b)| (a.to_owned(), b.to_owned()));
    assert_eq!(added, want);
    let answers = new[old.len() + 1]["parts"].as_array().expect("parts");
    assert_eq!(answers.len(), 2, "the failure and the trailing notRun");
    let mut same = sent.clone();
    for request in &mut same {
        let body = request.body.as_object_mut().expect("a body");
        body.remove("toolConfig");
    }
    prefix_rule(&same);
    assert_eq!(plan_of(&g, &chat), "shown");
    g.audit(&chat, &ev);
}

/// T-O3-30 a to d (E5, Z19, N10, O3-A13): the answer's text is kept and shown; a tool call in it is neither run, stored nor sent back; an answer with no text is no plan.
#[tokio::test]
async fn t30_the_answer() {
    let g = G::new("t30");
    let mut c = g.d.client().await;
    let shell = || sh(&format!("touch {}", g.at("ran")));
    let all_tools = || {
        calls(&[
            shell(),
            wr("src/new.txt", "n\n"),
            ed("src/a.txt", "a3", "A3"),
            finish("again"),
        ])
    };
    let rows: Vec<(&str, Reply, &[&str])> = vec![
        ("text", say("plan"), &["plan"]),
        (
            "text, then a call",
            turn(&[text("plan"), shell()], "STOP"),
            &["plan"],
        ),
        (
            "a call, then text",
            turn(&[finish("again"), text("plan")], "STOP"),
            &["plan"],
        ),
        ("calls only", all_tools(), &[]),
        ("empty", say(""), &[]),
        ("blank", say(" \n"), &[]),
    ];
    for (row, reply, kept) in rows {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &allowing(0, failing())).await;
        let sent = g.d.tt.model_requests().len();
        let ev = g.task(&mut c, &chat, [reply]).await;
        assert_eq!(g.d.tt.model_requests().len() - sent, 3, "{row}");
        let end = g.finished(&chat)[0]["seq"].as_u64().expect("seq");
        assert_eq!(said_after(&g, &chat, end), kept, "{row}");
        let types = types_after(&g.d, &chat.id, end);
        let message: &[&str] = if kept.is_empty() {
            &[]
        } else {
            &["messageStarted", "textDelta", "partEnd", "messageEnded"]
        };
        let want = [
            &["toolResult", "harnessNote"],
            message,
            &["gateCard", "taskState"],
        ]
        .concat();
        assert_eq!(types, want, "{row}");
        let plan = if kept.is_empty() {
            "unavailable"
        } else {
            "shown"
        };
        assert_eq!(plan_of(&g, &chat), plan, "{row}");
        assert_eq!(end_state(&ev)["state"], "waiting", "{row}");
        assert!(!g.marked("ran"), "{row}");
        assert!(!chat.clone.join("src").join("new.txt").exists(), "{row}");
        assert_eq!(g.finished(&chat).len(), 1, "{row}");
        g.audit(&chat, &ev);

        // The run's second reply answers P2.5 R1's reminder.
        let next = g.try_again(&mut c, &chat, vec![say("ok"), say("ok")]).await;
        let request = g.d.tt.model_requests()[sent + 3].clone();
        assert!(request.body.get("toolConfig").is_none(), "{row}");
        assert_eq!(last_user(&request), RETRY, "{row}");
        let calls = contents(&request)
            .iter()
            .filter(|(role, what)| role == "model" && what != "plan" && !what.is_empty())
            .count();
        assert_eq!(calls, 2, "{row}: the edit and one finish_task only");
        g.audit(&chat, &next);
        g.d.wait_idle(&chat.id).await;
    }
}

/// T-O3-30 e (E5, Z1, P1.4 L7): whatever error the plan call ends with, the card says there is no plan and the run ends `waiting`, not `stopped`.
#[tokio::test]
async fn t30_the_call_fails() {
    let g = G::new("t30e");
    let mut c = g.d.client().await;
    let error = |status: u16, name: &str| {
        Reply::error(
            status,
            &json!({ "error": { "code": status, "status": name, "message": "no" } }),
        )
    };
    let quota = |id: &str| {
        let body = json!({ "error": { "code": 429, "status": "RESOURCE_EXHAUSTED", "message": "quota",
            "details": [{ "@type": "type.googleapis.com/google.rpc.QuotaFailure",
                "violations": [{ "quotaId": id }] }] } });
        Reply::error(429, &body)
    };
    let blocked = Reply::sse(&[chunk(&[], Some("SAFETY"))]);
    let dropped = Reply::sse(&[chunk(&[text("half a plan")], None)]).with_step(1, Step::Fail);
    let rows: Vec<(&str, Reply, usize)> = vec![
        ("invalidRequest", error(400, "INVALID_ARGUMENT"), 1),
        ("authFailed", error(403, "PERMISSION_DENIED"), 1),
        ("modelNotFound", error(404, "NOT_FOUND"), 1),
        (
            "quotaExhausted",
            quota("GenerateRequestsPerDayPerProjectPerModel-FreeTier"),
            1,
        ),
        ("rateLimited", quick_429("0s"), 20),
        ("transient", quick_503(), 20),
        ("blocked", blocked, 1),
        ("cut mid-text", dropped, 1),
    ];
    for (row, reply, most) in rows {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &allowing(0, failing())).await;
        g.d.tt.route({
            let reply = reply.clone();
            move |body| body.get("toolConfig").map(|_| reply.clone())
        });
        let ev = g.task(&mut c, &chat, []).await;
        let tried =
            g.d.tt
                .model_requests()
                .iter()
                .rev()
                .take_while(|r| r.body.get("toolConfig").is_some())
                .count();
        assert!((1..=most).contains(&tried), "{row}: {tried}");
        assert_eq!(plan_of(&g, &chat), "unavailable", "{row}");
        assert_eq!(end_state(&ev)["state"], "waiting", "{row}");
        assert!(end_state(&ev).get("reason").is_none(), "{row}");
        assert_eq!(recs(&g.d, &chat.id, "error"), Vec::<Value>::new(), "{row}");
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
        let r = g.answer_card(&mut c, &chat, "keepWorking").await;
        assert_eq!(r["result"], json!({}), "{row}: {r}");
    }
}

/// T-USE-15: with no room left for the plan, nothing is asked or noted for it, and the card comes without one.
#[tokio::test]
async fn use15_no_room_for_the_plan() {
    let g = G::new("use15");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &allowing(0, failing())).await;
    let limit = json!({ "provider": "gemini", "unit": "calls", "value": 2 });
    let saved = c
        .call("usage.setLimits", json!({ "changes": [limit] }))
        .await;
    assert_eq!(saved["result"], json!({}), "{saved}");
    let ev = g.task(&mut c, &chat, []).await;
    assert_eq!(g.d.tt.requests().len(), 2, "no request for the plan");
    assert_eq!(plan_of(&g, &chat), "unavailable");
    assert_eq!(end_state(&ev)["state"], "waiting");
    assert!(end_state(&ev).get("reason").is_none());
    for kind in ["error", "harnessNote"] {
        assert_eq!(recs(&g.d, &chat.id, kind), Vec::<Value>::new(), "{kind}");
    }
    g.audit(&chat, &ev);
    g.d.wait_idle(&chat.id).await;
    let answered = g.answer_card(&mut c, &chat, "markDone").await;
    assert_eq!(answered["result"], json!({}), "{answered}");
}

/// T-O3-30 f, 60 e (E5, R7, P1.5 S2): a Stop during the plan call ends the run `userStopped` with no card, also after a restart, and the next message goes on.
#[tokio::test]
async fn t30_a_stop_during_the_plan() {
    let g = G::new("t30f");
    let mut c = g.d.client().await;
    let mut chats = Vec::new();
    for said in [false, true] {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &allowing(0, failing())).await;
        let hold = gate();
        let reply = say("half a plan").with_step(usize::from(said), Step::Gate(hold));
        g.begin(
            &mut c,
            &chat,
            vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x"), reply],
        )
        .await;
        let mut ev = Vec::new();
        let asked = |g: &G| {
            let records = g.d.messages(&chat.id);
            let last = records.last().expect("records");
            let kind = if said { "textDelta" } else { "harnessNote" };
            last["type"] == kind
        };
        while !asked(&g) || g.d.tt.remaining() > 0 {
            let wait = std::time::Duration::from_millis(50);
            let Some(n) = c.chat_event(&chat.id, wait).await else {
                continue;
            };
            let e = n["event"].clone();
            if e["type"] == "permissionAsked" {
                answer(&mut c, &chat.id, &e, "allowOnce").await;
            }
            ev.push((n["seq"].as_u64().expect("seq"), e));
        }
        g.stop(&mut c, &chat).await;
        ev.extend(g.rest(&mut c, &chat).await);
        assert_eq!(end_state(&ev)["state"], "stopped", "{said}");
        assert_eq!(end_state(&ev)["reason"], "userStopped", "{said}");
        assert_eq!(recs(&g.d, &chat.id, "gateCard"), Vec::<Value>::new());
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
        chats.push(chat);
    }
    drop(c);
    let before: Vec<_> = chats.iter().map(|chat| g.records(chat)).collect();
    let g = g.restart(|_| {}).await;
    for (chat, before) in chats.iter().zip(&before) {
        assert_eq!(&g.records(chat), before, "no card after a restart");
    }
    let mut c = g.d.client().await;
    for chat in &chats {
        let sent = g.d.tt.model_requests().len();
        g.d.tt.push_all([say("ok"), say("ok")]);
        let ev = g.go(&mut c, chat).await;
        let requests = g.d.tt.model_requests();
        assert_eq!(requests.len() - sent, 2, "no second plan call");
        assert!(requests[sent].body.get("toolConfig").is_none());
        assert_eq!(last_user(&requests[sent]), "go");
        assert_eq!(recs(&g.d, &chat.id, "gateCard"), Vec::<Value>::new());
        g.audit(chat, &ev);
    }
}

/// T-O3-30 g (E5, E9, Z19, P1.6 Q5): a message queued during the plan call is delivered when it ends, with no card.
#[tokio::test]
async fn t30_a_message_during_the_plan() {
    let g = G::new("t30g");
    let mut c = g.d.client().await;
    for plan in ["plan", ""] {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &allowing(0, failing())).await;
        let hold = gate();
        g.begin(
            &mut c,
            &chat,
            vec![
                calls(&[ed("src/a.txt", "a2", "A2")]),
                fin("x"),
                say(plan).with_step(0, Step::Gate(hold.clone())),
                say("as you say"),
            ],
        )
        .await;
        let mut ev = Vec::new();
        while g.d.tt.remaining() > 1 {
            let wait = std::time::Duration::from_millis(50);
            let Some(n) = c.chat_event(&chat.id, wait).await else {
                continue;
            };
            let e = n["event"].clone();
            if e["type"] == "permissionAsked" {
                answer(&mut c, &chat.id, &e, "allowOnce").await;
            }
            ev.push((n["seq"].as_u64().expect("seq"), e));
        }
        let spans = json!([{ "text": "leave it", "origin": "typed" }]);
        let r = c
            .call("chat.queue", json!({ "chatId": chat.id, "spans": spans }))
            .await;
        assert!(r.get("result").is_some(), "{r}");
        hold.add_permits(1);
        ev.extend(g.rest(&mut c, &chat).await);
        assert_eq!(recs(&g.d, &chat.id, "gateCard"), Vec::<Value>::new());
        let request = g.d.tt.model_requests().pop().expect("a request");
        assert_eq!(last_user(&request), "leave it");
        assert!(request.body.get("toolConfig").is_none());
        assert_eq!(end_state(&ev)["state"], "waiting");
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;

        g.set(&mut c, &chat, &allowing(0, cfg(vec![fail("f")], vec![])))
            .await;
        g.calls_finish(&mut c, &chat, &["y"], None).await;
        let card = g.card(&chat);
        assert_eq!(card["failedRuns"], 2, "{card}");
        g.d.wait_idle(&chat.id).await;
    }
}

/// T-O3-30 (E5, Z1, P1.4 L5): after 60 model calls the plan is still asked for, and its one meter row is as the agent's, owned by the task.
#[tokio::test]
async fn t30_the_plan_is_metered() {
    let g = G::new("t30m");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &allowing(0, failing())).await;
    g.d.tt.push_all((0..60).map(|_| calls(&[rd("src/b.txt")])));
    g.task(&mut c, &chat, [say("plan")]).await;
    assert_eq!(plan_of(&g, &chat), "shown");
    let rows = g.d.meter();
    assert_eq!(rows.len(), 63, "{rows:#?}");
    for row in &rows {
        for key in ["role", "owner", "chatId", "model"] {
            assert_eq!(row[key], rows[0][key], "{key}: {row}");
        }
    }
    assert_eq!(rows[62]["role"], "wake");
    assert_eq!(rows[62]["owner"], g.task_id(&chat));
}
