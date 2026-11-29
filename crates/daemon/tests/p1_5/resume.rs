//! Resume (P1.5-A4, A11, R3 to R5, W4, W6, W7, W9, W21): T-P1.5-45 to 53,
//! 70, 71, 80 to 82.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::ResumeGate;

use crate::h::*;

/// The records of a resume that answers `say(text)` (R3, W4, W21).
fn resume_records(text: &str) -> Vec<String> {
    vec![
        "resumed".to_owned(),
        "taskState running".to_owned(),
        "harnessNote".to_owned(),
        "messageStarted".to_owned(),
        format!("textDelta {text}"),
        format!("partEnd {text}"),
        "messageEnded STOP".to_owned(),
        "taskState waiting".to_owned(),
    ]
}

/// `daemon.hello`'s `runningTasks` on a new connection.
async fn hello_tasks(d: &D) -> u64 {
    let mut c = Client::open(&svapna_ipc::home::pipe_name_for_home(d.home()).expect("pipe")).await;
    let token = std::fs::read_to_string(d.home().join("daemon").join("token")).expect("token");
    let r = c
        .call(
            "daemon.hello",
            json!({
                "protocolVersion": PROTO,
                "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
                "token": token.trim(),
            }),
        )
        .await;
    r["result"]["runningTasks"]
        .as_u64()
        .unwrap_or_else(|| panic!("hello: {r}"))
}

async fn state_in_list(c: &mut Client, chat: &str) -> Value {
    let list = c.call("chat.list", json!({})).await;
    list["result"]["chats"]
        .as_array()
        .and_then(|cs| cs.iter().find(|x| x["chatId"] == chat))
        .map_or(Value::Null, |x| x["state"].clone())
}

/// Checks a finished resume of RA cut at 10 that answered `say(text)`.
fn check_resumed(d: &D, r: &Ref, k: usize, text: &str, label: &str) {
    let recs = d.messages(&r.chat);
    let mut want = cutoff();
    want.extend(resume_records(text));
    assert_eq!(briefs(&recs[k..]), want, "{label}: {recs:#?}");
    let task = recs[k + 1]["taskId"].clone();
    for x in &recs[k..] {
        if x.get("taskId").is_some() {
            assert_eq!(x["taskId"], task, "{label}: same task: {x}");
        }
    }
    let note = &recs[k + 4];
    assert_eq!(note["text"], NOTE, "W4: {note}");
    let tasks = d.tasks(&r.chat);
    assert_eq!(
        tasks.last().expect("tasks")["type"],
        "resumed",
        "W21: {tasks:#?}"
    );
    assert_eq!(tasks.last().expect("tasks")["taskId"], task);
    assert_eq!(
        tasks.iter().filter(|t| t["type"].is_null()).count(),
        1,
        "no new task"
    );
    let reqs = bodies(d);
    assert_eq!(reqs.len(), 1, "{label}");
    let (role, last) = last_text(&reqs[0]);
    assert_eq!(
        (role.as_str(), last.as_str()),
        ("user", NOTE),
        "R3: the request ends on the note"
    );
    pairing(&reqs[0]).unwrap_or_else(|e| panic!("{label}: PV: {e}"));
    for prev in &r.reqs {
        c3(
            prev,
            &reqs[0],
            &format!("{label}: C3 against the reference"),
        );
    }
    assert_eq!(
        d.log(&r.chat)
            .iter()
            .filter(|l| l["type"] == "toolCall")
            .count(),
        2,
        "{label}: N1, no tool ran again"
    );
    ri(d, &r.chat);
}

/// T-P1.5-45, 70: a cut-off chat resumes by itself; the request ends on
/// the note; C3 holds; no tool runs again.
#[tokio::test]
async fn t45_auto_resume() {
    let r = ref_ra("p15t45").await;
    let tt = Tt::default();
    tt.push(say("Done."));
    let d = start_on(
        cut(&r, 10, Usage::Dropped, false),
        tt,
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        r.key.clone(),
        &Opts::default(),
    );
    settle(&d, &r.chat).await;
    check_resumed(&d, &r, 10, "Done.", "t45");
    assert_eq!(d.meta(&r.chat)["state"], "idle");
    let mut c = d.client().await;
    let r2 = subscribe(&mut c, &r.chat, 10).await;
    assert!(r2.get("result").is_some());
    let got = events_upto(&mut c, &r.chat, d.messages(&r.chat).len() as u64).await;
    check_sub(
        &d.messages(&r.chat),
        &got,
        10,
        "W4: resumed and harnessNote are events",
    );
}

/// T-P1.5-70: C3 holds inside a resumed run with a tool turn.
#[tokio::test]
async fn t70_c3_inside_a_resume() {
    let r = ref_ra("p15t70").await;
    let tt = Tt::default();
    tt.push(turn(&[call("list", &json!({}))], "STOP"));
    tt.push(say("ok"));
    let d = start_on(
        cut(&r, 4, Usage::Dropped, false),
        tt,
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        r.key.clone(),
        &Opts::default(),
    );
    settle(&d, &r.chat).await;
    let reqs = bodies(&d);
    assert_eq!(reqs.len(), 2);
    c3(&r.reqs[0], &reqs[0], "t70: reference to resume");
    c3_all(
        &reqs,
        "t70: inside the resume (W4: the note stays at its place)",
    );
    let first = &reqs[0]["contents"];
    assert_eq!(first[1]["role"], "model");
    assert_eq!(
        first[1]["parts"][0]["text"], "Looking.",
        "the repaired part is history"
    );
    assert_eq!(first[2]["parts"][0]["text"], NOTE);
    ri(&d, &r.chat);
}

/// T-P1.5-46: with `resume_after_restart = false` it stays stopped.
#[tokio::test]
async fn t46_setting_off() {
    let r = ref_ra("p15t46").await;
    let d = seeded(&r, 10, Usage::Dropped, &Opts::no_resume());
    repaired(&d).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(d.tt.requests().is_empty());
    assert_eq!(d.meta(&r.chat)["state"], "stopped");
    assert_eq!(d.daemon.running_tasks(), 0);
    assert!(!d.messages(&r.chat).iter().any(|x| x["type"] == "resumed"));
    let mut c = d.client().await;
    assert_eq!(state_in_list(&mut c, &r.chat).await, "stopped");
}

/// T-P1.5-47: no automatic resume after a user Stop, a quota stop, an
/// error-only cut or a finished turn (R4).
#[tokio::test]
async fn t47_not_resumed() {
    let rs = ref_rs("p15t47").await;
    let rt = ref_rt("p15t47").await;
    let rq = ref_rq("p15t47").await;
    let re = ref_re("p15t47").await;
    let ra = ref_ra("p15t47").await;
    let cases: [(&Ref, usize); 6] = [
        (&rs, rs.records().len()),
        (&rt, rt.records().len()),
        (&rq, 6),
        (&rq, 5),
        (&re, 8),
        (&ra, 15),
    ];
    for (r, k) in cases {
        let d = seeded(r, k, Usage::Dropped, &Opts::default());
        repaired(&d).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(d.tt.requests().is_empty(), "R4: {k} resumed");
        assert_eq!(d.daemon.running_tasks(), 0);
        let d = restart(d, &Opts::default()).await;
        repaired(&d).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(d.tt.requests().is_empty(), "R4 after a second start: {k}");
    }
}

/// T-P1.5-48: a resume itself cut off is not resumed again by itself (R4,
/// W21); `chat.resume` accepts it (W9); a send continues it; a later cut of
/// that user run resumes again.
#[tokio::test]
async fn t48_two_cut_offs() {
    let ra = ref_ra("p15t48").await;
    let tt = Tt::default();
    tt.push(say("partial").with_step(1, Step::Gate(gate())));
    let d = start_on(
        cut(&ra, 10, Usage::Dropped, false),
        tt,
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        ra.key.clone(),
        &Opts::default(),
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while !d
        .messages(&ra.chat)
        .iter()
        .any(|x| x["type"] == "textDelta" && x["text"] == "partial")
    {
        assert!(Instant::now() < deadline, "{:#?}", d.messages(&ra.chat));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let rr = snapshot_ref(d, ra.f, &ra.chat).await;
    let n = rr.records().len();
    assert_eq!(
        rtypes(&rr.records()[12..]),
        [
            "resumed",
            "taskState",
            "harnessNote",
            "messageStarted",
            "textDelta"
        ]
    );
    let d = seeded(&rr, n, Usage::Dropped, &Opts::default());
    repaired(&d).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(
        appended(&d, &rr.chat, n),
        [
            vec![
                "partEnd partial".to_owned(),
                "messageEnded interruptedByRestart".to_owned()
            ],
            cutoff()
        ]
        .concat(),
        "repaired, not resumed"
    );
    assert!(
        d.tt.requests().is_empty(),
        "R4: two cut-offs resumed by itself"
    );
    assert_eq!(d.meta(&rr.chat)["state"], "stopped");
    let d = restart(d, &Opts::default()).await;
    repaired(&d).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(d.messages(&rr.chat).len(), n + 4, "IDEM");
    assert!(d.tt.requests().is_empty());
    d.tt.push(say("again"));
    let mut c = d.client().await;
    let res = c.call("chat.resume", json!({ "chatId": rr.chat })).await;
    assert!(res["result"]["taskId"].is_string(), "W9: {res}");
    settle(&d, &rr.chat).await;
    let reqs = bodies(&d);
    assert_eq!(reqs.len(), 1);
    let notes = reqs[0]["contents"]
        .as_array()
        .expect("contents")
        .iter()
        .filter(|x| x["parts"][0]["text"] == NOTE)
        .count();
    assert_eq!(notes, 2, "W4: each resume adds a note");
    ri(&d, &rr.chat);
    // A send continues the task; a cut of that run resumes by itself.
    d.tt.push(say("sent").with_step(1, Step::Gate(gate())));
    let r = d.send(&mut c, &rr.chat, "please continue").await;
    assert!(r.get("result").is_some(), "{r}");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !d
        .messages(&rr.chat)
        .iter()
        .any(|x| x["type"] == "textDelta" && x["text"] == "sent")
    {
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let (role, last) = last_text(&bodies(&d)[1]);
    assert_eq!((role.as_str(), last.as_str()), ("user", "please continue"));
    let rc = snapshot_ref(d, rr.f, &rr.chat).await;
    let tt = Tt::default();
    tt.push(say("third"));
    let k = rc.records().len();
    let d = start_on(
        cut(&rc, k, Usage::Dropped, false),
        tt,
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        rc.key.clone(),
        &Opts::default(),
    );
    settle(&d, &rc.chat).await;
    assert_eq!(bodies(&d).len(), 1, "a cut user run resumes again");
    ri(&d, &rc.chat);
}

/// T-P1.5-49, 71: a queued resume (held by the W6 gate) shows
/// `interrupted`, counts in `runningTasks`, and a `chat.send` takes it
/// over: the task continues with the message and never resumes.
#[tokio::test]
async fn t49_send_takes_over_a_queued_resume() {
    let r = ref_ra("p15t49").await;
    let gate = ResumeGate::new();
    let tt = Tt::default();
    tt.push(say("ok"));
    let d = start_on(
        cut(&r, 10, Usage::Dropped, false),
        tt,
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        r.key.clone(),
        &Opts::gated(&gate),
    );
    assert_eq!(
        hello_tasks(&d).await,
        1,
        "W7: the first hello counts the queued resume"
    );
    let mut c = d.client().await;
    assert_eq!(state_in_list(&mut c, &r.chat).await, "interrupted", "M1");
    assert_eq!(d.meta(&r.chat)["state"], "interrupted", "W14");
    let task = d.tasks(&r.chat)[0]["taskId"].clone();
    let res = d.send(&mut c, &r.chat, "actually do X").await;
    assert_eq!(res["result"]["taskId"], task, "R5: {res}");
    settle(&d, &r.chat).await;
    gate.open();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let recs = d.messages(&r.chat);
    assert!(
        !recs.iter().any(|x| x["type"] == "resumed"),
        "R5: it resumed too: {recs:#?}"
    );
    assert_eq!(d.tasks(&r.chat).last().expect("task")["type"], "continued");
    let reqs = bodies(&d);
    assert_eq!(reqs.len(), 1);
    let (role, last) = last_text(&reqs[0]);
    assert_eq!((role.as_str(), last.as_str()), ("user", "actually do X"));
    assert!(
        !reqs[0].to_string().contains("svapna harness note"),
        "no note"
    );
    c3(&r.reqs[0], &reqs[0], "t71");
    assert_eq!(d.daemon.running_tasks(), 0);
    assert_eq!(d.meta(&r.chat)["state"], "idle");
    ri(&d, &r.chat);
}

/// T-P1.5-50, 78: cancelling a queued resume stops it as the user's Stop
/// (W3) and it never resumes (N3); Quit does the same.
#[tokio::test]
async fn t50_t78_cancel_or_quit_a_queued_resume() {
    for quit in [false, true] {
        let r = ref_ra(&format!("p15t50{quit}")).await;
        let gate = ResumeGate::new();
        let d = seeded(&r, 10, Usage::Dropped, &Opts::gated(&gate));
        repaired(&d).await;
        let d = if quit {
            restart(d, &Opts::gated(&gate)).await
        } else {
            let mut c = d.client().await;
            let res = cancel(&mut c, &r.chat).await;
            assert_eq!(res["result"], json!({}), "{res}");
            d
        };
        let recs = d.messages(&r.chat);
        let mut want = cutoff();
        want.extend(user_end());
        assert_eq!(briefs(&recs[10..14]), want, "W3 (quit {quit}): {recs:#?}");
        gate.open();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(d.tt.requests().is_empty(), "N3 (quit {quit})");
        assert_eq!(d.meta(&r.chat)["state"], "stopped", "W14");
        let d = restart(d, &Opts::default()).await;
        repaired(&d).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(
            d.tt.requests().is_empty(),
            "N3 after a restart (quit {quit})"
        );
        assert!(!d.messages(&r.chat).iter().any(|x| x["type"] == "resumed"));
    }
}

/// T-P1.5-51: resumes start all at once (no cap), after repair, once
/// listening (R3, W7).
#[tokio::test]
async fn t51_parallel_resumes() {
    let main = ref_ra("p15t51").await;
    let home = cut(&main, 10, Usage::Dropped, false);
    let mut cut_off = vec![main.chat.clone()];
    let mut keep = Vec::new();
    for i in 0..5 {
        let r = ref_ra(&format!("p15t51-{i}")).await;
        add_chat(&home, &r, 10);
        cut_off.push(r.chat.clone());
        keep.push(r);
    }
    let rs = ref_rs("p15t51").await;
    add_chat(&home, &rs, rs.records().len());
    let done = ref_ra("p15t51-done").await;
    add_chat(&home, &done, 15);
    let gate = ResumeGate::new();
    let replies = gate_reply();
    let tt = Tt::default();
    let g = std::sync::Arc::clone(&replies);
    tt.route(move |_| Some(say("x").with_step(1, Step::Gate(std::sync::Arc::clone(&g)))));
    let d = start_on(
        home,
        tt,
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        main.key.clone(),
        &Opts::gated(&gate),
    );
    assert_eq!(hello_tasks(&d).await, 6);
    let mut c = d.client().await;
    for chat in &cut_off {
        assert_eq!(state_in_list(&mut c, chat).await, "interrupted");
    }
    assert_eq!(state_in_list(&mut c, &rs.chat).await, "stopped");
    assert_eq!(state_in_list(&mut c, &done.chat).await, "idle");
    gate.open();
    let deadline = Instant::now() + Duration::from_secs(10);
    while d.tt.model_requests().len() < 6 {
        assert!(
            Instant::now() < deadline,
            "only {} resumes started at once",
            d.tt.model_requests().len()
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(d.daemon.running_tasks(), 6);
    replies.add_permits(6);
    for chat in &cut_off {
        settle(&d, chat).await;
    }
    assert_eq!(d.daemon.running_tasks(), 0);
}

fn gate_reply() -> std::sync::Arc<tokio::sync::Semaphore> {
    gate()
}

/// T-P1.5-52: a resume that ends in a quota error stops with it and is
/// not resumed again.
#[tokio::test]
async fn t52_resume_meets_quota() {
    let r = ref_ra("p15t52").await;
    let tt = Tt::default();
    tt.push(Reply::fixture("synthetic-429-per-day"));
    let d = start_on(
        cut(&r, 10, Usage::Dropped, false),
        tt,
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        r.key.clone(),
        &Opts::default(),
    );
    settle(&d, &r.chat).await;
    let recs = d.messages(&r.chat);
    let tail = briefs(&recs[12..]);
    assert_eq!(
        &tail[..4],
        [
            "resumed",
            "taskState running",
            "harnessNote",
            "messageStarted"
        ]
    );
    assert_eq!(tail[4], "messageEnded error");
    assert_eq!(tail[6], "taskState stopped quotaExhausted");
    let d = restart(d, &Opts::default()).await;
    repaired(&d).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(bodies(&d).len(), 1, "a quota stop resumed");
}

/// T-P1.5-53: an invalid `resume_after_restart` falls back to true with a
/// config warning (P1.2 C3).
#[tokio::test]
async fn t53_invalid_setting() {
    let r = ref_ra("p15t53").await;
    let tt = Tt::default();
    tt.push(say("Done."));
    let d = start_on(
        cut(&r, 10, Usage::Dropped, false),
        tt,
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        r.key.clone(),
        &Opts::config("[tasks]\nresume_after_restart = \"yes\"\n"),
    );
    settle(&d, &r.chat).await;
    assert_eq!(bodies(&d).len(), 1, "the default (true) applies");
    let mut c = d.client().await;
    let _ = c.call("chat.list", json!({})).await;
    let warned = c.notes.iter().any(|n| {
        n["method"] == "daemon.configWarning"
            && n["params"]["keys"]
                .to_string()
                .contains("tasks.resume_after_restart")
    });
    assert!(warned, "no config warning: {:?}", c.notes);
}

/// T-P1.5-80, 71: `chat.resume` resumes a cut-off task when automatic
/// resume is off; a second one is refused.
#[tokio::test]
async fn t80_chat_resume() {
    let r = ref_ra("p15t80").await;
    let d = seeded(&r, 10, Usage::Dropped, &Opts::no_resume());
    d.tt.push(say("Done."));
    let mut c = d.client().await;
    let res = c.call("chat.resume", json!({ "chatId": r.chat })).await;
    let task = d.tasks(&r.chat)[0]["taskId"].clone();
    assert_eq!(res["result"], json!({ "taskId": task }), "W9: {res}");
    settle(&d, &r.chat).await;
    check_resumed(&d, &r, 10, "Done.", "t80");
    let res = c.call("chat.resume", json!({ "chatId": r.chat })).await;
    assert_eq!(reason(&res), Some("notResumable"), "{res}");
}

/// T-P1.5-81: typing instead of Enter continues the same task.
#[tokio::test]
async fn t81_typing_continues() {
    let r = ref_ra("p15t81").await;
    let d = seeded(&r, 10, Usage::Dropped, &Opts::no_resume());
    d.tt.push(say("ok"));
    let mut c = d.client().await;
    let task = d.tasks(&r.chat)[0]["taskId"].clone();
    let res = d.send(&mut c, &r.chat, "keep going").await;
    assert_eq!(res["result"]["taskId"], task);
    settle(&d, &r.chat).await;
    assert!(!d.messages(&r.chat).iter().any(|x| x["type"] == "resumed"));
    assert_eq!(d.tasks(&r.chat).last().expect("t")["type"], "continued");
    let reqs = bodies(&d);
    let (role, last) = last_text(&reqs[0]);
    assert_eq!((role.as_str(), last.as_str()), ("user", "keep going"));
    assert!(!reqs[0].to_string().contains("svapna harness note"));
}

/// T-P1.5-82: `chat.resume` is refused on every other chat, and nothing
/// runs (R3, W9, W10).
#[tokio::test]
async fn t82_resume_refused() {
    let ra = ref_ra("p15t82").await;
    let rs = ref_rs("p15t82").await;
    let rq = ref_rq("p15t82").await;
    let queued = ref_ra("p15t82q").await;
    let home = cut(&ra, 16, Usage::Dropped, false);
    add_chat(&home, &rs, rs.records().len());
    add_chat(&home, &rq, 6);
    add_chat(&home, &queued, 10);
    let gate = ResumeGate::new();
    let d = start_on(
        home,
        Tt::default(),
        svapna_daemon_lib::provider::MemoryKeyStore::new(),
        ra.key.clone(),
        &Opts::gated(&gate),
    );
    let mut c = d.client().await;
    let fresh = d.create(&mut c, &ra.f.repo).await;
    let running = d.create(&mut c, &ra.f.repo).await;
    d.tt.push(say("x").with_step(1, Step::Gate(gate_reply())));
    let _ = d.send(&mut c, &running, "hold").await;
    wait_record(&d, &running, "messageStarted", Duration::from_secs(5)).await;
    let requests = d.tt.requests().len();
    // P1.6 I8: a quota stop (rq) is now resumable, so it left this list (T-P1.6-85 covers it).
    for chat in [&fresh, &ra.chat, &rs.chat, &running, &queued.chat] {
        let before = d.messages(chat);
        let res = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert_eq!(reason(&res), Some("notResumable"), "{chat}: {res}");
        assert_eq!(d.messages(chat), before);
    }
    assert_eq!(d.tt.requests().len(), requests, "a refused resume ran");
    let res = c
        .call(
            "chat.resume",
            json!({ "chatId": "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b" }),
        )
        .await;
    assert_eq!(reason(&res), Some("unknownChat"), "{res}");
    let res = c.call("chat.resume", json!({ "chatId": "nope" })).await;
    assert_eq!(code(&res), Some(-32602));
    assert!(res["error"]["data"]["reason"].is_null(), "{res}");
}
