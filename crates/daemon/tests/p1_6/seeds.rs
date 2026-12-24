//! Seeded homes (what a kill leaves): kill points of Q3, positional run starts (C14), resume with a queue (Q8), takeover (R5), damaged queue files (Q2, C15), start-up returns (C13) and resume-related state changes (T-P1.6-60 to 62, 83, 87, 106, 115, 124, 129 to 131, 178).

use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::ResumeGate;

use crate::h6::*;

// An upper bound for waits that end early; every run start now also waits for the workspace check (P2.2 W1, N2).
const WAIT: Duration = Duration::from_secs(60);

/// QA run to its end on its own daemon; returns the reference and its two queue ids.
async fn qa_ref(label: &str) -> (Ref, String, String) {
    let f = F0::new(&format!("{label}-qa"));
    let d = start(&format!("{label}-qa"), &Opts::default());
    let g = gate();
    push_qa_to(&d, &g, cut_off("Done."));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    let qb = qid(&queue(&mut c, &chat, b()).await, false);
    g.add_permits(1);
    settle(&d, &chat).await;
    assert_eq!(d.messages(&chat).len(), 15, "QA's records");
    (finish_ref(d, f, &chat).await, qa, qb)
}

fn seed_qa(r: &Ref, k: usize, pending: &[(&str, Value)]) -> Root {
    let home = copy_home(&r.home.path);
    cut_at(&home.path, &r.chat, k);
    if !pending.is_empty() {
        write_queue(&home.path, &r.chat, pending);
    }
    home
}

fn gated(gate: &ResumeGate) -> Opts {
    Opts::gated(gate)
}

type KillPoint<'a> = (usize, Vec<(&'a str, Value)>, Vec<&'a str>, Vec<String>);

/// T-P1.6-61, 117 (A15, Q3, Q6, Q8, C14): a crash between the record append and the queue rewrite delivers nothing twice; each kill point gives the exact repair and request.
#[tokio::test]
async fn t61_kill_points() {
    let (r, qa, qb) = qa_ref("p16t61").await;
    let both = [(qa.as_str(), a()), (qb.as_str(), b())];
    let cases: Vec<KillPoint> = vec![
        (
            8,
            both.to_vec(),
            vec![qa.as_str(), qb.as_str()],
            vec![
                "user fr list".into(),
                format!("user text {NOTE}"),
                "user text first".into(),
                "user text second PASTE".into(),
            ],
        ),
        (
            9,
            both.to_vec(),
            vec![qb.as_str()],
            vec![
                "user fr list".into(),
                "user text first".into(),
                format!("user text {NOTE}"),
                "user text second PASTE".into(),
            ],
        ),
        (
            10,
            both.to_vec(),
            vec![],
            vec![
                "user fr list".into(),
                "user text first".into(),
                "user text second PASTE".into(),
                format!("user text {NOTE}"),
            ],
        ),
        (
            10,
            vec![],
            vec![],
            vec![
                "user fr list".into(),
                "user text first".into(),
                "user text second PASTE".into(),
                format!("user text {NOTE}"),
            ],
        ),
    ];
    for (k, pending, left, want_tail) in cases {
        let gate = ResumeGate::new();
        let d = start_seed(seed_qa(&r, k, &pending), &r, &gated(&gate));
        repaired(&d).await;
        assert_eq!(
            ids(queue_file(&d, &r.chat).as_ref(), "pending"),
            left,
            "k {k}: queue after load"
        );
        assert_eq!(
            appended(&d, &r.chat, k),
            cutoff(),
            "k {k}: repair (no spurious taskState running)"
        );
        d.tt.push(say("ok"));
        gate.open();
        settle(&d, &r.chat).await;
        let recs = d.messages(&r.chat);
        for (id, word) in [(qa.as_str(), "first"), (qb.as_str(), "second PASTE")] {
            let n = users(&recs)
                .iter()
                .filter(|(q, t)| q == id && t == word)
                .count();
            assert_eq!(n, 1, "k {k}: {word} recorded once: {:#?}", briefs6(&recs));
        }
        let reqs = bodies(&d);
        assert_eq!(reqs.len(), 1, "k {k}");
        assert_eq!(tail(&reqs[0], 4), want_tail, "k {k}");
        assert!(queue_file(&d, &r.chat).is_none(), "k {k}: queue drained");
        let _ = stop(d).await;
    }
}

/// T-P1.6-60 (A15, Q2, Q8): a queue survives a daemon kill: the resumed run delivers it right after its note, before its first model call.
#[tokio::test]
async fn t60_queue_survives_kill() {
    let f = F0::new("p16t60");
    let d = start("p16t60", &Opts::default());
    let g = gate();
    push_qa(&d, &g);
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let qa = qid(&queue(&mut c, &chat, a()).await, false);
    let qb = qid(&queue(&mut c, &chat, b()).await, false);
    let r = snapshot_ref(d, f, &chat).await;
    assert_eq!(
        ids(
            Some(
                &serde_json::from_str::<Value>(
                    &std::fs::read_to_string(queue_path(&r.home.path, &chat)).expect("q")
                )
                .expect("j")
            ),
            "pending"
        ),
        [qa.clone(), qb.clone()]
    );
    let home = copy_home(&r.home.path);
    let gate = ResumeGate::new();
    let d = start_seed(home, &r, &gated(&gate));
    repaired(&d).await;
    d.tt.push(say("resumed"));
    gate.open();
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    let got = briefs6(&recs);
    let note = got.iter().position(|x| x == "harnessNote").expect("note");
    assert_eq!(
        got[note + 1..note + 3],
        ["userMessage q first", "userMessage q second PASTE"],
        "{got:#?}"
    );
    assert_eq!(recs[note + 1]["queueId"], json!(qa));
    let reqs = bodies(&d);
    assert_eq!(
        tail(&reqs[0], 3),
        [
            format!("user text {NOTE}"),
            "user text first".into(),
            "user text second PASTE".into()
        ]
    );
    assert!(queue_file(&d, &chat).is_none());
}

/// T-P1.6-62, 124 (A15, Q6, C14, P1.5 R1, R4): a mid-task delivery inside a resumed run is no run start (a second cut-off waits); a queued message after a closing `taskState` is one (it resumes); a delivery cut later repairs with no `taskState` running.
#[tokio::test]
async fn t62_t124_positional_run_starts() {
    let (r, _qa, _qb) = qa_ref("p16t62").await;
    let gate = ResumeGate::new();
    let d = start_seed(seed_qa(&r, 11, &[]), &r, &gated(&gate));
    repaired(&d).await;
    let got = appended(&d, &r.chat, 11);
    assert_eq!(got[0], "messageEnded interruptedByRestart", "{got:?}");
    assert_eq!(
        got[1..],
        cutoff()[..],
        "T-124: no taskState running after the deliveries"
    );
    let list = d.client().await.call("chat.list", json!({})).await;
    assert_eq!(
        chat_state(&list, &r.chat),
        "interrupted",
        "T-124: the run started at hi resumes"
    );
    d.tt.push(say("ok"));
    gate.open();
    settle(&d, &r.chat).await;
    let req = bodies(&d)[0].to_string();
    assert_eq!(req.matches("\"first\"").count(), 1);
    assert_eq!(req.matches("second PASTE").count(), 1);
    let _ = stop(d).await;

    let gate = ResumeGate::new();
    let d = start_seed(seed_qa(&r, 8, &[("qx1", a())]), &r, &gated(&gate));
    repaired(&d).await;
    let g = gate_reply_held();
    d.tt.push(say("never").with_step(0, Step::Gate(g.clone())));
    gate.open();
    wait_until(&d, &r.chat, WAIT, |x| {
        x.iter().any(|y| y["queueId"] == "qx1")
    })
    .await;
    wait_until(&d, &r.chat, WAIT, |x| {
        x.last().is_some_and(|y| y["type"] == "messageStarted")
    })
    .await;
    let live = snapshot_ref(d, F0::new("p16t62b"), &r.chat).await;
    let gate = ResumeGate::new();
    let k = live.records().len();
    let d = start_seed(copy_home(&live.home.path), &live, &gated(&gate));
    repaired(&d).await;
    let added = appended(&d, &r.chat, k);
    assert!(
        !added.iter().any(|x| x == "taskState running"),
        "T-62 (a): {added:?}"
    );
    let list = d.client().await.call("chat.list", json!({})).await;
    assert_eq!(
        chat_state(&list, &r.chat),
        "stopped",
        "T-62 (a): a second cut-off waits"
    );
    gate.open();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        d.tt.model_requests().is_empty(),
        "T-62 (a): nothing resumed"
    );
    let _ = stop(d).await;

    let f = F0::new("p16t62c");
    let d0 = start("p16t62c", &Opts::default());
    let g = gate_reply_held();
    d0.tt.push(say("Hello").with_step(1, Step::Gate(g.clone())));
    let g2 = gate_reply_held();
    d0.tt
        .push(say("never").with_step(0, Step::Gate(g2.clone())));
    let mut c = d0.client().await;
    let chat = d0.create(&mut c, &f.repo).await;
    let _ = d0.send(&mut c, &chat, "hi").await;
    wait_record(&d0, &chat, "messageStarted", WAIT).await;
    let _ = qid(&queue(&mut c, &chat, a()).await, false);
    g.add_permits(1);
    wait_until(&d0, &chat, WAIT, |x| {
        x.iter().any(|y| y["queueId"].is_string())
    })
    .await;
    let live = snapshot_ref(d0, f, &chat).await;
    let recs = live.records();
    let k = recs
        .iter()
        .position(|y| y["queueId"].is_string())
        .expect("q")
        + 1;
    let home = copy_home(&live.home.path);
    cut_at(&home.path, &chat, k);
    let gate = ResumeGate::new();
    let d = start_seed(home, &live, &gated(&gate));
    repaired(&d).await;
    let added = appended(&d, &chat, k);
    assert_eq!(
        added[0], "taskState running",
        "T-62 (b): the queued message after a closing taskState is a run start: {added:?}"
    );
    assert_eq!(added[1..], cutoff()[..]);
    let list = d.client().await.call("chat.list", json!({})).await;
    assert_eq!(chat_state(&list, &chat), "interrupted");
    gate.open();
    let _ = stop(d).await;
}

fn gate_reply_held() -> std::sync::Arc<tokio::sync::Semaphore> {
    gate()
}

fn chat_state(list: &Value, chat: &str) -> String {
    list["result"]["chats"]
        .as_array()
        .and_then(|c| c.iter().find(|x| x["chatId"] == chat))
        .and_then(|x| x["state"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// T-P1.6-129, 178 (Q8, C13, P1.5 R4, W1): at start-up, pending entries of a chat that will not resume move to returned.
#[tokio::test]
async fn t129_t178_startup_returns() {
    let (r, _, _) = qa_ref("p16t129").await;
    let d = start_seed(seed_qa(&r, 8, &[("qw", a())]), &r, &Opts::no_resume());
    repaired(&d).await;
    let q = queue_file(&d, &r.chat);
    assert_eq!(
        (ids(q.as_ref(), "pending"), ids(q.as_ref(), "returned")),
        (vec![], vec!["qw".to_owned()]),
        "T-129 (a) resume waits"
    );
    let mut c = d.client().await;
    let _ = subscribe(&mut c, &r.chat, 0).await;
    let notes = pull(&mut c, Duration::from_millis(400)).await;
    assert_eq!(
        ids(
            of(&notes, "chat.queueChanged", Some(&r.chat)).first(),
            "returned"
        ),
        ["qw"]
    );
    let _ = stop(d).await;

    let d = start_seed(seed_qa(&r, 15, &[("qi", a())]), &r, &Opts::default());
    repaired(&d).await;
    let q = queue_file(&d, &r.chat);
    assert_eq!(ids(q.as_ref(), "returned"), ["qi"], "T-178 (a) idle chat");
    assert_eq!(ids(q.as_ref(), "pending"), Vec::<String>::new());
    assert!(d.tt.model_requests().is_empty());
    let _ = stop(d).await;

    let rq = ref_rq("p16t178").await;
    let home = copy_home(&rq.home.path);
    write_queue(&home.path, &rq.chat, &[("qq", a())]);
    let d = start_seed(home, &rq, &Opts::default());
    repaired(&d).await;
    assert_eq!(
        ids(queue_file(&d, &rq.chat).as_ref(), "returned"),
        ["qq"],
        "T-178 (b) quota stop"
    );
    let _ = stop(d).await;

    let f = F0::new("p16t129u");
    let d0 = start("p16t129u", &Opts::default());
    let g = gate();
    d0.tt.push(say("never").with_step(0, Step::Gate(g.clone())));
    let mut c = d0.client().await;
    let chat = d0.create(&mut c, &f.repo).await;
    let _ = d0.send(&mut c, &chat, "hi").await;
    wait_record(&d0, &chat, "messageStarted", WAIT).await;
    let _ = cancel(&mut c, &chat).await;
    settle(&d0, &chat).await;
    let user = finish_ref(d0, f, &chat).await;
    let k = user
        .records()
        .iter()
        .position(|x| x["type"] == "cancelRequested")
        .expect("cr")
        + 1;
    let home = copy_home(&user.home.path);
    cut_at(&home.path, &chat, k);
    write_queue(&home.path, &chat, &[("qu", a())]);
    let d = start_seed(home, &user, &Opts::default());
    repaired(&d).await;
    assert_eq!(
        ids(queue_file(&d, &chat).as_ref(), "returned"),
        ["qu"],
        "T-129 (b) a user Stop"
    );
    assert!(d.tt.model_requests().is_empty());
}

/// T-P1.6-130 (Q8, C14, P1.5 R5): chat.send taking over a queued resume delivers the pending entries first in the same turn; the first queued message is the run start.
#[tokio::test]
async fn t130_takeover_delivers_pending() {
    let (r, _, _) = qa_ref("p16t130").await;
    let gate = ResumeGate::new();
    let d = start_seed(seed_qa(&r, 8, &[("qt", a())]), &r, &gated(&gate));
    repaired(&d).await;
    d.tt.push(cut_off("ok"));
    let mut c = d.client().await;
    let res = d.send(&mut c, &r.chat, "now").await;
    settle(&d, &r.chat).await;
    let recs = d.messages(&r.chat);
    assert!(
        !recs
            .iter()
            .any(|x| x["type"] == "resumed" || x["type"] == "harnessNote"),
        "{:?}",
        briefs6(&recs)
    );
    let added = briefs6(&recs[10..]);
    assert_eq!(
        added[..3],
        [
            "userMessage q first",
            "userMessage now",
            "taskState running"
        ],
        "{added:#?}"
    );
    assert_eq!(
        res["result"]["seq"], recs[11]["seq"],
        "chat.send answers its own seq"
    );
    let t = d.tasks(&r.chat);
    let cont = t.last().expect("task");
    assert_eq!(cont["type"], "continued");
    assert_eq!(
        cont["requestSeq"], recs[10]["seq"],
        "C14: requestSeq is the run start's"
    );
    assert_eq!(
        tail(&bodies(&d)[0], 3),
        ["user fr list", "user text first", "user text now"]
    );
    assert!(queue_file(&d, &r.chat).is_none());
    gate.open();
}

/// T-P1.6-131 (Q8, Q7, P1.5 S1, W3): chat.cancel on a queued resume returns its pending entries.
#[tokio::test]
async fn t131_cancel_queued_resume_returns() {
    let (r, _, _) = qa_ref("p16t131").await;
    let gate = ResumeGate::new();
    let d = start_seed(seed_qa(&r, 8, &[("qc", a())]), &r, &gated(&gate));
    repaired(&d).await;
    let mut c = d.client().await;
    assert_eq!(cancel(&mut c, &r.chat).await["result"], json!({}));
    let recs = d.messages(&r.chat);
    assert_eq!(briefs(&recs[recs.len() - 2..]), user_end());
    wait_queue(&d, &r.chat, |q| ids(q, "returned") == ["qc"]).await;
    gate.open();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(d.tt.model_requests().is_empty());
}

/// T-P1.6-106 (seeded), 110 (Q1, P1.5 R5): chat.queue on an interrupted chat takes the queued resume over; on a stopped `interruptedByRestart` chat it continues the task; on a started resume it queues.
#[tokio::test]
async fn t106_seeded_states() {
    let (r, _, _) = qa_ref("p16t106s").await;
    let gate = ResumeGate::new();
    let d = start_seed(seed_qa(&r, 8, &[]), &r, &gated(&gate));
    repaired(&d).await;
    d.tt.push(say("ok"));
    let mut c = d.client().await;
    let q = qid(&queue(&mut c, &r.chat, a()).await, true);
    settle(&d, &r.chat).await;
    let recs = d.messages(&r.chat);
    assert!(
        !recs
            .iter()
            .any(|x| x["type"] == "resumed" || x["type"] == "harnessNote")
    );
    assert!(users(&recs).iter().any(|(id, _)| *id == q));
    assert_eq!(d.daemon.running_tasks(), 0);
    gate.open();
    let _ = stop(d).await;

    let d = start_seed(seed_qa(&r, 8, &[]), &r, &Opts::no_resume());
    repaired(&d).await;
    d.tt.push(cut_off("ok"));
    let mut c = d.client().await;
    let _ = qid(&queue(&mut c, &r.chat, a()).await, true);
    settle(&d, &r.chat).await;
    assert_eq!(d.tasks(&r.chat).last().expect("t")["type"], "continued");
    let _ = stop(d).await;

    let gate = ResumeGate::new();
    let d = start_seed(seed_qa(&r, 8, &[]), &r, &gated(&gate));
    repaired(&d).await;
    let g = gate_reply_held();
    d.tt.push(say("later").with_step(0, Step::Gate(g.clone())));
    gate.open();
    wait_until(&d, &r.chat, WAIT, |x| {
        x.iter().any(|y| y["type"] == "harnessNote")
    })
    .await;
    let mut c = d.client().await;
    let qs = qid(&queue(&mut c, &r.chat, a()).await, false);
    let busy = d.send_once(&mut c, &r.chat, "x").await;
    assert_eq!(
        reason(&busy),
        Some("chatBusy"),
        "a started resume is a running run: {busy}"
    );
    d.tt.push(say("after"));
    g.add_permits(1);
    settle(&d, &r.chat).await;
    assert!(users(&d.messages(&r.chat)).iter().any(|(id, _)| *id == qs));
}

/// T-P1.6-115, 179 daemon side (Q2, C15, P1.2 R1, S6): a damaged or newer queue.json is set aside; the chat opens; the next `queueChanged` carries the notice once; a new queue works.
#[tokio::test]
async fn t115_damaged_queue_file() {
    let (r, _, _) = qa_ref("p16t115").await;
    for (i, body) in [
        "{ not json",
        "{\"v\":2,\"pending\":[],\"returned\":[]}",
        "{\"v\":1,\"pending\":\"x\"}",
        "{\"v\":1,\"pending\":[{\"queueId\":5}],\"returned\":[]}",
        "",
    ]
    .iter()
    .enumerate()
    {
        let home = copy_home(&r.home.path);
        std::fs::write(queue_path(&home.path, &r.chat), body).expect("seed");
        let d = start_seed(home, &r, &Opts::default());
        repaired(&d).await;
        let dir = d.chat_dir(&r.chat);
        let aside: Vec<_> = std::fs::read_dir(&dir)
            .expect("dir")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("queue.json.damaged-"))
            })
            .collect();
        assert_eq!(aside.len(), 1, "case {i}: set aside once");
        assert_eq!(
            std::fs::read_to_string(&aside[0]).expect("bytes"),
            *body,
            "case {i}: bytes kept"
        );
        assert!(queue_file(&d, &r.chat).is_none(), "case {i}");
        let mut c = d.client().await;
        let list = c.call("chat.list", json!({})).await;
        assert_eq!(chat_state(&list, &r.chat), "idle", "case {i}: listed");
        let sub = subscribe(&mut c, &r.chat, 0).await;
        assert!(sub.get("result").is_some(), "case {i}: {sub}");
        let notes = pull(&mut c, Duration::from_millis(400)).await;
        let qc = of(&notes, "chat.queueChanged", Some(&r.chat));
        assert_eq!(qc.len(), 1, "case {i}: {notes:?}");
        assert_eq!(qc[0]["notice"], json!("queueUnreadable"), "case {i}");
        let mut c2 = d.client().await;
        let _ = subscribe(&mut c2, &r.chat, 0).await;
        let again = of(
            &pull(&mut c2, Duration::from_millis(300)).await,
            "chat.queueChanged",
            Some(&r.chat),
        );
        assert!(
            again
                .iter()
                .all(|x| x.get("notice").is_none_or(Value::is_null)),
            "case {i}: once: {again:?}"
        );
        let g = gate();
        d.tt.push(held_say(&g, "x"));
        let _ = d.send(&mut c, &r.chat, "go").await;
        wait_until(&d, &r.chat, WAIT, |x| {
            x.iter().filter(|y| y["type"] == "messageStarted").count() == 3
        })
        .await;
        let q = qid(&queue(&mut c, &r.chat, a()).await, false);
        assert_eq!(
            ids(queue_file(&d, &r.chat).as_ref(), "pending"),
            [q],
            "case {i}: fresh file"
        );
        let _ = cancel(&mut c, &r.chat).await;
        settle(&d, &r.chat).await;
        let _ = stop(d).await;
    }
}

/// T-P1.6-83 (I7, C7, P1.5 R3, R5, S1, W6, W9): resume transitions announce running at the resumed record and the queued-resume cancel announces stopped.
#[tokio::test]
async fn t83_resume_state_changes() {
    let (r, _, _) = qa_ref("p16t83").await;
    let gate = ResumeGate::new();
    let d = start_seed(seed_qa(&r, 10, &[]), &r, &gated(&gate));
    let mut w = d.client().await;
    let list = w.call("chat.list", json!({})).await;
    assert_eq!(chat_state(&list, &r.chat), "interrupted");
    let _ = pull(&mut w, Duration::from_millis(100)).await;
    d.tt.push(say("ok"));
    let watched = r.chat.clone();
    let reader =
        tokio::spawn(
            async move { pull_until_settled(&mut w, &watched, Duration::from_secs(60)).await },
        );
    gate.open();
    settle(&d, &r.chat).await;
    let notes = reader.await.expect("reader");
    let recs = d.messages(&r.chat);
    let resumed = recs
        .iter()
        .find(|x| x["type"] == "resumed")
        .expect("resumed")["seq"]
        .clone();
    let states: Vec<(Value, Value)> = of(&notes, "chat.stateChanged", Some(&r.chat))
        .iter()
        .map(|s| (s["state"].clone(), s["lastSeq"].clone()))
        .collect();
    assert_eq!(
        states.first(),
        Some(&(json!("running"), resumed)),
        "{states:?}"
    );
    assert_eq!(states.last(), Some(&(json!("idle"), json!(recs.len()))));
    let _ = stop(d).await;

    let gate = ResumeGate::new();
    let d = start_seed(seed_qa(&r, 10, &[]), &r, &gated(&gate));
    let mut c = d.client().await;
    let mut w = d.client().await;
    let _ = pull(&mut w, Duration::from_millis(100)).await;
    let _ = cancel(&mut c, &r.chat).await;
    let notes = pull_until_settled(&mut w, &r.chat, Duration::from_secs(60)).await;
    let s = of(&notes, "chat.stateChanged", Some(&r.chat));
    let n = d.messages(&r.chat).len();
    assert_eq!(
        s.last().map(|x| (x["state"].clone(), x["lastSeq"].clone())),
        Some((json!("stopped"), json!(n)))
    );
    gate.open();
    let _ = stop(d).await;

    let d = start_seed(seed_qa(&r, 10, &[]), &r, &Opts::no_resume());
    let mut c = d.client().await;
    let mut w = d.client().await;
    let _ = pull(&mut w, Duration::from_millis(100)).await;
    d.tt.push(say("ok"));
    let watched = r.chat.clone();
    let reader =
        tokio::spawn(
            async move { pull_until_settled(&mut w, &watched, Duration::from_secs(60)).await },
        );
    let res = c.call("chat.resume", json!({ "chatId": r.chat })).await;
    assert!(res["result"]["taskId"].is_string(), "{res}");
    settle(&d, &r.chat).await;
    let notes = reader.await.expect("reader");
    let recs = d.messages(&r.chat);
    let resumed = recs
        .iter()
        .find(|x| x["type"] == "resumed")
        .expect("resumed")["seq"]
        .clone();
    let s = of(&notes, "chat.stateChanged", Some(&r.chat));
    assert_eq!(
        s.first()
            .map(|x| (x["state"].clone(), x["lastSeq"].clone())),
        Some((json!("running"), resumed))
    );
}

/// T-P1.6-87 (a) (I8, R4 counts restart resumes only): a provider-error resume that is itself cut off resumes by itself at the next start.
#[tokio::test]
async fn t87_provider_error_resume_cut_resumes() {
    let f = F0::new("p16t87");
    let d0 = start("p16t87", &Opts::default());
    let mut c = d0.client().await;
    let chat = d0.create(&mut c, &f.repo).await;
    d0.tt
        .push_all([quick_503(), quick_503(), quick_503(), quick_503()]);
    let _ = d0.run(&mut c, &chat, "hi").await;
    settle(&d0, &chat).await;
    let g = gate();
    d0.tt.push(say("never").with_step(0, Step::Gate(g.clone())));
    let res = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert!(res.get("result").is_some(), "{res}");
    wait_until(&d0, &chat, WAIT, |x| {
        x.last().is_some_and(|y| y["type"] == "messageStarted")
    })
    .await;
    let live = snapshot_ref(d0, f, &chat).await;
    let gate = ResumeGate::new();
    let d = start_seed(copy_home(&live.home.path), &live, &gated(&gate));
    let list = d.client().await.call("chat.list", json!({})).await;
    assert_eq!(
        chat_state(&list, &chat),
        "interrupted",
        "a provider-error resume does not count for R4"
    );
    d.tt.push(say("done"));
    gate.open();
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    let resumes: Vec<&Value> = recs.iter().filter(|x| x["type"] == "resumed").collect();
    assert_eq!(resumes.len(), 2);
    assert_eq!(resumes[0]["cause"], json!("providerError"));
    assert!(
        resumes[1].get("cause").is_none_or(|c| c == "restart"),
        "{}",
        resumes[1]
    );
    let notes: Vec<&Value> = recs.iter().filter(|x| x["type"] == "harnessNote").collect();
    assert_eq!(notes.last().expect("n")["text"], json!(NOTE));
}
