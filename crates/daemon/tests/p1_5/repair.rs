//! Repair at start on seeded homes cut after record k (P1.5-A3, R1, R2, W1 to W3, W8, W19): T-P1.5-23 to 43, 85.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;
use crate::rewrite::{rewrite, without_marks, without_the_stop};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

fn cat(a: Vec<String>, b: Vec<String>) -> Vec<String> {
    a.into_iter().chain(b).collect()
}

/// Asserts a seeded start's appended records, RI and IDEM; returns the daemon (resume off).
async fn expect_repair(r: &Ref, k: usize, usage: Usage, want: &[String], label: &str) -> D {
    let d = seeded(r, k, usage, &Opts::no_resume());
    repaired(&d).await;
    assert_eq!(
        appended(&d, &r.chat, k),
        want,
        "{label}: {:#?}",
        d.messages(&r.chat)
    );
    ri(&d, &r.chat);
    let d = idem(d, label).await;
    assert_eq!(appended(&d, &r.chat, k), want, "{label} after IDEM");
    d
}

/// The repair meter row of a cut-off call (R2, W8, P1.2 S40).
#[track_caller]
fn repair_row(row: &Value, attempts: u64) {
    assert_eq!(row["calls"], 1, "{row}");
    assert_eq!(row["attempts"], attempts, "W8: {row}");
    for t in ["inputTokens", "outputTokens", "cachedInputTokens"] {
        assert!(row[t].is_null(), "{t}: {row}");
    }
    assert_eq!(row["tokensComplete"], false, "{row}");
    assert_eq!(row["role"], "wake");
}

/// T-P1.5-23: a terminal record is stored but meta says running: meta is fixed, nothing appended or resumed.
#[tokio::test]
async fn t23_terminal_stored_meta_running() {
    let ra = ref_ra("p15t23").await;
    let rq = ref_rq("p15t23").await;
    for (r, n, state) in [(&ra, 16, "idle"), (&rq, 6, "stopped")] {
        let d = seeded(r, n, Usage::Dropped, &Opts::default());
        repaired(&d).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(d.messages(&r.chat).len(), n, "nothing appended");
        let meta = d.meta(&r.chat);
        assert_eq!(meta["state"], state, "M3: {meta}");
        assert_eq!(meta["lastSeq"], json!(n));
        assert!(d.tt.requests().is_empty(), "nothing resumes");
        let _ = idem(d, "t23").await;
    }
}

/// T-P1.5-24: cut after the user message: `taskState running` stored, then cut off; no meter row.
#[tokio::test]
async fn t24_cut_after_user_message() {
    let r = ref_ra("p15t24").await;
    let want = cat(s(&["taskState running"]), cutoff());
    let d = expect_repair(&r, 1, Usage::Dropped, &want, "t24").await;
    assert_eq!(meter_of(&d, &r.chat), Vec::<Value>::new());
    let task = d.tasks(&r.chat)[0]["taskId"].clone();
    assert!(
        d.messages(&r.chat)[1..]
            .iter()
            .all(|x| x["taskId"].is_null() || x["taskId"] == task)
    );
}

/// T-P1.5-25: cut after `taskState running`.
#[tokio::test]
async fn t25_cut_after_running() {
    let r = ref_ra("p15t25").await;
    let d = expect_repair(&r, 2, Usage::Dropped, &cutoff(), "t25").await;
    assert_eq!(meter_of(&d, &r.chat), Vec::<Value>::new());
}

/// T-P1.5-26, 27: cut after `messageStarted`: `messageEnded interruptedByRestart`, cut off (W2); a repair meter row only without a logged `modelCall` (W8).
#[tokio::test]
async fn t26_t27_cut_after_message_started() {
    let r = ref_ra("p15t26").await;
    let want = cat(s(&["messageEnded interruptedByRestart"]), cutoff());
    let d = expect_repair(&r, 3, Usage::Dropped, &want, "t26").await;
    let rows = meter_of(&d, &r.chat);
    assert_eq!(
        rows.len(),
        1,
        "one repair row, not two after IDEM: {rows:#?}"
    );
    repair_row(&rows[0], 1);
    let totals: Value = serde_json::from_str(
        &std::fs::read_to_string(d.home().join("usage").join("gemini.json")).expect("totals"),
    )
    .expect("json");
    let days = totals["days"].as_object().expect("days");
    let wake = &days.values().next().expect("a day")["wake"];
    assert_eq!(wake["calls"], 1, "{totals}");
    assert_eq!(wake["unknownTokenCalls"], 1, "S40: {totals}");
    let d2 = expect_repair(&r, 3, Usage::Kept, &want, "t27").await;
    let rows = meter_of(&d2, &r.chat);
    assert_eq!(
        rows.len(),
        1,
        "W8: usage was logged, no repair row: {rows:#?}"
    );
    assert!(
        !rows[0]["inputTokens"].is_null(),
        "the kept row is the call's own"
    );
}

/// T-P1.5-28: cut during a back-off: the repair row's attempts are 1 plus the stored `retrying` records (W8).
#[tokio::test]
async fn t28_cut_during_backoff() {
    let f = F0::new("p15t28");
    let clock = ManualClock::default();
    let d = start("p15t28", &Opts::clock(&clock));
    d.tt.push(quick_429("30s"));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "retrying", STORE_WAIT).await;
    let r = snapshot_ref(d, f, &chat).await;
    let k = r.records().len();
    assert_eq!(
        rtypes(&r.records()),
        ["userMessage", "taskState", "messageStarted", "retrying"]
    );
    let want = cat(s(&["messageEnded interruptedByRestart"]), cutoff());
    let d = expect_repair(&r, k, Usage::Dropped, &want, "t28").await;
    let rows = meter_of(&d, &r.chat);
    assert_eq!(rows.len(), 1);
    repair_row(&rows[0], 2);
}

/// T-P1.5-29, 30, 31: cut mid-deltas or after a `partEnd`: the open part ends with every stored delta's text; `interruptedByRestart`.
#[tokio::test]
async fn t29_t31_cut_mid_text() {
    let r = ref_ra("p15t29").await;
    let ended = || s(&["messageEnded interruptedByRestart"]);
    let d = expect_repair(
        &r,
        4,
        Usage::Dropped,
        &cat(cat(s(&["partEnd Looking."]), ended()), cutoff()),
        "t29",
    )
    .await;
    let pe = &d.messages(&r.chat)[4];
    assert!(
        pe.get("provider").is_none_or(Value::is_null),
        "no signature: {pe}"
    );
    for (k, text) in [(12, "It says"), (13, "It says hi.")] {
        let d = expect_repair(
            &r,
            k,
            Usage::Dropped,
            &cat(cat(vec![format!("partEnd {text}")], ended()), cutoff()),
            "t30",
        )
        .await;
        let rows = meter_of(&d, &r.chat);
        assert_eq!(rows.len(), 2, "M1's row kept, M2's repair row: {rows:#?}");
        repair_row(&rows[1], 1);
    }
    let _ = expect_repair(&r, 5, Usage::Dropped, &cat(ended(), cutoff()), "t31").await;
}

/// T-P1.5-32 to 35: tool calls with no result get `notRun` "not run: interrupted by a restart"; no tool runs again (N1).
#[tokio::test]
async fn t32_t35_tool_calls() {
    let r = ref_ra("p15t32").await;
    let nr = format!("toolResult notRun {NOT_RUN_RESTART}");
    let d = expect_repair(
        &r,
        6,
        Usage::Dropped,
        &cat(
            vec!["messageEnded interruptedByRestart".to_owned(), nr.clone()],
            cutoff(),
        ),
        "t32",
    )
    .await;
    assert!(!d.log(&r.chat).iter().any(|l| l["type"] == "toolCall"));
    let _ = expect_repair(
        &r,
        8,
        Usage::Dropped,
        &cat(vec![nr.clone(), nr.clone()], cutoff()),
        "t33",
    )
    .await;
    let d = expect_repair(&r, 9, Usage::Dropped, &cat(vec![nr], cutoff()), "t34").await;
    let logs: Vec<Value> = d
        .log(&r.chat)
        .into_iter()
        .filter(|l| l["type"] == "toolCall")
        .collect();
    assert_eq!(logs.len(), 1, "{logs:#?}");
    let _ = expect_repair(&r, 10, Usage::Dropped, &cutoff(), "t35").await;
}

/// T-P1.5-36: a `messageEnded` mapping to `waiting` with nothing after it: `taskState waiting`, nothing resumes (W2).
#[tokio::test]
async fn t36_finished_turn() {
    let r = ref_ra("p15t36").await;
    let d = expect_repair(&r, 15, Usage::Dropped, &s(&["taskState waiting"]), "t36").await;
    assert_eq!(d.meta(&r.chat)["state"], "idle");
    let d = restart(d, &Opts::default()).await;
    repaired(&d).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(d.tt.requests().is_empty(), "a finished run resumed");
}

/// T-P1.5-37, 38, 39: a `messageEnded error` without its `error` is cut off (W2); an `error` without `taskState` gets its stop, never resumed.
#[tokio::test]
async fn t37_t39_provider_errors() {
    let rq = ref_rq("p15t37").await;
    let _ = expect_repair(&rq, 4, Usage::Dropped, &cutoff(), "t37").await;
    let d = expect_repair(
        &rq,
        5,
        Usage::Dropped,
        &s(&["taskState stopped quotaExhausted"]),
        "t38 quota",
    )
    .await;
    assert_eq!(d.meta(&rq.chat)["state"], "stopped");
    let d = restart(d, &Opts::default()).await;
    repaired(&d).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(d.tt.requests().is_empty(), "R4: a quota stop resumed");
    let re = ref_re("p15t38").await;
    let _ = expect_repair(
        &re,
        7,
        Usage::Dropped,
        &s(&["taskState stopped transient"]),
        "t38 transient",
    )
    .await;
    let nr = format!("toolResult notRun {NOT_RUN_RESTART}");
    let _ = expect_repair(&re, 5, Usage::Dropped, &cat(vec![nr], cutoff()), "t39 at 5").await;
    let _ = expect_repair(&re, 6, Usage::Dropped, &cutoff(), "t39 at 6").await;
}

/// T-P1.5-40: a kill at every point of a Stop: once a Stop marker is stored it finishes as a user Stop (W1, N3); before that, a cut-off.
#[tokio::test]
async fn t40_cut_during_a_stop() {
    for r in [ref_rs("p15t40").await, ref_rt("p15t40").await] {
        let recs = r.records();
        let marker = recs
            .iter()
            .position(|x| x["type"] == "cancelRequested")
            .expect("cancelRequested");
        for k in marker + 1..=recs.len() {
            let gate = svapna_daemon_lib::ResumeGate::new();
            gate.open();
            let d = seeded(&r, k, Usage::Dropped, &Opts::gated(&gate));
            repaired(&d).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            let after = d.messages(&r.chat);
            assert!(
                !after.iter().any(|x| x["type"] == "resumed"),
                "N3 at {k}: {after:#?}"
            );
            assert!(d.tt.requests().is_empty(), "N3 at {k}: a model call");
            let tail = briefs(&after[after.len() - 2..]);
            if k < recs.len() {
                assert_eq!(tail, user_end(), "W1 at {k}: {after:#?}");
            }
            assert_eq!(
                after.iter().filter(|x| x["type"] == "error").count(),
                1,
                "at {k}"
            );
            for x in &after[k..] {
                if x["type"] == "toolResult" {
                    assert_eq!(x["modelCopy"]["message"], NOT_RUN_USER, "W1 at {k}: {x}");
                }
                if x["type"] == "messageEnded" {
                    assert_eq!(x["finishReason"], "interruptedByUser", "W1 at {k}");
                }
            }
            assert_eq!(d.meta(&r.chat)["state"], "stopped");
            ri(&d, &r.chat);
            let _ = idem(d, "t40").await;
        }
        let before = cut(&r, marker, Usage::Dropped, false);
        let d = start_seed(before, &r, &Opts::no_resume());
        repaired(&d).await;
        let after = d.messages(&r.chat);
        assert_eq!(
            briefs(&after[after.len() - 2..]),
            cutoff(),
            "before the marker: an ordinary cut-off"
        );
    }
}

/// T-431-03 d and i, and 04 (i426-repairs-tests.md): a search or an answer that the user stopped, with no other trace of the Stop than its own record, also from an earlier version.
#[tokio::test]
async fn t431_03_no_other_trace_of_the_stop() {
    for (r, kind) in [
        (ref_rs("t431e").await, "toolResult"),
        (ref_rt("t431e").await, "messageEnded"),
    ] {
        let recs = r.records();
        let first = recs.iter().rposition(|x| x["type"] == "cancelRequested");
        let after = first.expect("cancelRequested");
        let trace = recs[after..].iter().position(|x| x["type"] == kind);
        let trace = after + trace.expect("its own record") + 1;
        for k in trace..=recs.len() {
            for has_mark in [true, false] {
                let home = cut(&r, k, Usage::Dropped, false);
                rewrite(&home.path, &r.chat, |all| {
                    without_the_stop(all);
                    if !has_mark {
                        without_marks(all);
                    }
                });
                let d = start_seed(home, &r, &Opts::default());
                repaired(&d).await;
                let after = d.messages(&r.chat);
                let at = format!("{kind} at {k}, mark: {has_mark}");
                assert_eq!(briefs(&after[after.len() - 2..]), user_end(), "{at}");
                let d = restart(d, &Opts::default()).await;
                repaired(&d).await;
                assert_eq!(d.messages(&r.chat), after, "{at}: a second start");
                assert!(d.tt.requests().is_empty(), "{at}: a model call");
                let _ = stop(d).await;
            }
        }
    }
}

/// T-P1.5-41: cut after a layer 1 re-ask, and after the next call started.
#[tokio::test]
async fn t41_cut_after_layer1() {
    let f = F0::new("p15t41");
    let d = start("p15t41", &Opts::default());
    d.tt.push(turn(&[call("no_such_tool", &json!({}))], "STOP"));
    d.tt.push(say("x").with_step(1, Step::Gate(gate())));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "hi").await;
    let deadline = Instant::now() + STORE_WAIT;
    while !d.messages(&chat).iter().any(|x| x["type"] == "textDelta") {
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let r = snapshot_ref(d, f, &chat).await;
    let recs = r.records();
    let reask = recs
        .iter()
        .position(|x| x["type"] == "layer1Reask")
        .expect("reask")
        + 1;
    let _ = expect_repair(&r, reask, Usage::Dropped, &cutoff(), "t41 reask").await;
    let d = expect_repair(
        &r,
        reask + 1,
        Usage::Dropped,
        &cat(s(&["messageEnded interruptedByRestart"]), cutoff()),
        "t41 next call",
    )
    .await;
    let rows = meter_of(&d, &r.chat);
    assert_eq!(rows.len(), 2, "{rows:#?}");
    repair_row(&rows[1], 1);
}

/// T-P1.5-42 (H38, W19): a store failure mid-run leaves the chat `stopped`; the next `chat.send` repairs it first.
#[tokio::test]
async fn t42_store_failure() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let f = F0::new("p15t42");
    let d = start("p15t42", &Opts::default());
    let g = gate();
    d.tt.push(
        Reply::sse(&[
            chunk(&[text("a")], None),
            chunk(&[text("b")], None),
            chunk(&[], Some("STOP")),
        ])
        .with_step(1, Step::Gate(std::sync::Arc::clone(&g))),
    );
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "go").await;
    wait_record(&d, &chat, "textDelta", STORE_WAIT).await;
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(d.chat_dir(&chat).join("messages.jsonl"))
        .expect("lock");
    g.add_permits(1);
    let deadline = Instant::now() + Duration::from_secs(10);
    while d.daemon.running_tasks() != 0 {
        assert!(
            Instant::now() < deadline,
            "W19: the failed run still counts"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let r = cancel(&mut c, &chat).await;
    assert_eq!(reason(&r), Some("notRunning"), "W19: {r}");
    let list = c.call("chat.list", json!({})).await;
    drop(lock);
    let state = list["result"]["chats"]
        .as_array()
        .and_then(|cs| cs.iter().find(|x| x["chatId"] == chat.as_str()))
        .map(|x| x["state"].clone());
    assert_eq!(state, Some(json!("stopped")), "W19: {list}");
    forget(&mut c, &chat);
    let k = d.messages(&chat).len();
    d.tt.push(cut_off("later"));
    let r = d.send(&mut c, &chat, "again").await;
    assert!(r.get("result").is_some(), "{r}");
    let recs = d.messages(&chat);
    let user = recs[k..]
        .iter()
        .position(|x| x["type"] == "userMessage")
        .expect("user")
        + k;
    let repair = briefs(&recs[k..user]);
    assert!(
        repair.ends_with(&cutoff()),
        "R2 before the send: {repair:?}"
    );
    assert!(
        repair.contains(&"messageEnded interruptedByRestart".to_owned()),
        "{repair:?}"
    );
    settle(&d, &chat).await;
    ri(&d, &chat);
    assert_eq!(d.tasks(&chat).last().expect("task")["type"], "continued");
}

/// T-P1.5-43: every cut of RA, RQ and RE, torn or not, repairs to the invariants, idempotently.
#[tokio::test]
async fn t43_prefix_sweep() {
    let refs = [
        ref_ra("p15t43").await,
        ref_rq("p15t43").await,
        ref_re("p15t43").await,
    ];
    for r in &refs {
        let n = r.records().len();
        for k in 1..=n {
            for torn in [false, true] {
                let d = start_seed(cut(r, k, Usage::Dropped, torn), r, &Opts::no_resume());
                repaired(&d).await;
                ri(&d, &r.chat);
                let recs = d.messages(&r.chat);
                assert_eq!(
                    rtypes(&recs[..k]),
                    rtypes(&r.records()[..k]),
                    "the seeded prefix changed at {k}"
                );
                if torn && k < n {
                    let torn_file = d.chat_dir(&r.chat).join("messages.jsonl.torn");
                    assert!(torn_file.exists(), "P1.2 R3-1: no .torn at {k}");
                }
                if !torn {
                    let _ = idem(d, &format!("t43 k={k}")).await;
                }
            }
        }
    }
}

/// T-P1.5-85: every chat is repaired before any request is served (W7).
#[tokio::test]
async fn t85_repair_before_methods() {
    let ra = ref_ra("p15t85").await;
    let home = cut(&ra, 10, Usage::Dropped, false);
    let mut others = Vec::new();
    for i in 0..12 {
        let r = ref_ra(&format!("p15t85-{i}")).await;
        add_chat(&home, &r, 3 + i % 8);
        others.push(r);
    }
    let d = start_seed(home, &ra, &Opts::no_resume());
    let mut c = d.client().await;
    let list = c.call("chat.list", json!({})).await;
    let chats = list["result"]["chats"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(chats.len(), 13, "{list}");
    for x in &chats {
        assert_eq!(x["state"], "stopped", "{x}");
    }
    for r in &others {
        let got = c.call("chat.get", json!({ "chatId": r.chat })).await;
        let events = got["result"]["events"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let last = events.last().expect("events");
        assert_eq!(last["event"]["reason"], "interruptedByRestart", "{got}");
        let r2 = cancel(&mut c, &r.chat).await;
        assert_eq!(reason(&r2), Some("notRunning"));
    }
}
