//! EL-T30: the list of money (EL14): a line before every send, the real cost after it, and no send without a list that can be read and written.

use std::os::windows::fs::OpenOptionsExt as _;

use serde_json::{Value, json};

use crate::h::*;
use crate::live::{Ledger, cost, price};

/// EL-T30: the prices per token, and none for a model that isn't on the list.
#[test]
fn t30_a_prices() {
    for model in [CHAT, "gemini-4-hydrogen"] {
        let p = price(model).expect("a price");
        assert_eq!((p.input, p.cached, p.output), (IN, CACHED, OUT), "{model}");
    }
    for model in [JUDGE, "gemini-decision-1"] {
        let p = price(model).expect("a price");
        assert_eq!((p.input, p.cached, p.output), (100, 100, 0), "{model}");
    }
    for model in [
        "",
        "gemini",
        "gemini-helium-pro",
        "GEMINI-HELIUM",
        "models/",
    ] {
        assert_eq!(price(model), None, "{model}");
    }
}

/// EL-T30 and T-CW-14: the real cost, thinking included, fresh input as written to the cache (GV CW6), cached input at its own price, and never less because the counts look odd.
#[test]
fn t30_b_cost_of_counts() {
    let p = price(CHAT).expect("a price");
    let rows = [
        (usage(1_000, 0, 0, 0), Some(1_875_000)),
        (usage(1_000, 400, 0, 0), Some(600 * 1_875 + 400 * 75)),
        (usage(1_000, 0, 100, 0), Some(1_875_000 + 750_000)),
        (usage(1_000, 0, 100, 400), Some(1_875_000 + 3_750_000)),
        (usage(1_000, 0, 0, 400), Some(1_875_000 + 3_000_000)),
        (
            usage(5_000, 4_096, 10, 0),
            Some(904 * 1_875 + 4_096 * 75 + 75_000),
        ),
        (usage(1_000, 1_000, 0, 0), Some(75_000)),
        // More cached than sent can't be: every token at the cached price is the least it can cost.
        (usage(1_000, 9_000, 0, 0), Some(75_000)),
        (json!({ "promptTokenCount": 1_000 }), Some(1_875_000)),
        (
            json!({ "candidatesTokenCount": 9, "thoughtsTokenCount": 9 }),
            None,
        ),
        (json!({ "promptTokenCount": "1000" }), None),
        (json!({ "promptTokenCount": -1 }), None),
        (json!({}), None),
        (Value::Null, None),
    ];
    let mut bad = Vec::new();
    for (counts, want) in rows {
        let got = cost(p, &counts);
        if got != want {
            bad.push(format!("{counts}: {got:?}, expected {want:?}"));
        }
    }
    none(&bad);
}

/// EL-T30: the line is on the disk before the send, with the time, the task and the most the call can cost; afterwards the same line has the real cost.
#[tokio::test]
async fn t30_c_the_line_before_and_after() {
    let rig = Rig::new("t30c");
    // $0.02: 1,000 tokens in, 2,466 out, thinking included, and 2 cached.
    rig.fake.tt.push(answer("ok", &usage(1_002, 2, 66, 2_400)));
    let (status, body) = rig.chat().await.expect("sent");
    assert_eq!(status, 200);
    assert!(body.contains("ok"), "the answer goes on as it came: {body}");
    let want = json!({
        "at": "2026-12-25T10:00:00Z", "run": "this-run", "task": "explain-1", "model": CHAT,
        "mostNanoUsd": MOST, "costNanoUsd": null,
    });
    assert_eq!(rig.fake.lists_at_send(), [vec![want.clone()]]);
    let mut after = want;
    after["costNanoUsd"] = (1_000 * IN + 2 * CACHED + 2_466 * OUT).into();
    assert_eq!(rig.lines(), [after]);
    assert_eq!(rig.stop(), "");
}

/// EL-T30: an answer that breaks off, however it does, keeps the most it can cost, also when an early event already had counts.
#[tokio::test]
async fn t30_d_a_cut_stream_keeps_the_most() {
    let early = |u: &Value| {
        let mut c = chunk(&[text("half")], None);
        c["usageMetadata"] = u.clone();
        c
    };
    let some = early(&usage(1_000, 0, 3, 0));
    let error =
        json!({ "error": { "code": 503, "status": "UNAVAILABLE", "message": "overloaded" } });
    let mut unpriced = chunk(&[text("all")], Some("STOP"));
    unpriced["usageMetadata"] = Value::Null;
    let rows = [
        (
            "the connection fails after early counts",
            Reply::sse(&[some.clone(), chunk(&[text("more")], None)]).with_step(2, Step::Fail),
        ),
        (
            "the connection fails before the first byte",
            Reply::sse(&[]).with_step(0, Step::Fail),
        ),
        ("an empty body", Reply::sse(&[])),
        ("a finished answer without counts", Reply::sse(&[unpriced])),
        (
            "an error alone inside a 200",
            Reply::sse(std::slice::from_ref(&error)),
        ),
        (
            "a body that is no event",
            Reply::error(200, &json!("<html>")),
        ),
        ("a 400", Reply::error(400, &error)),
        ("a 500", Reply::error(500, &error)),
    ];
    let mut bad = Vec::new();
    for (what, reply) in rows {
        let rig = Rig::new("t30d");
        rig.fake.tt.push(reply);
        let _ = rig.chat().await.expect("sent");
        if rig.costs() != [Value::Null] {
            bad.push(format!(
                "{what}: the line says {:?}, expected null",
                rig.costs()
            ));
        }
    }
    none(&bad);
}

/// EL-T30: a stream that ends early without a connection error is cut too: no event has a finish reason, so counts seen on the way are not the call's.
#[tokio::test]
async fn t30_e_a_quiet_cut_keeps_the_most() {
    let mut early = chunk(&[text("half")], None);
    early["usageMetadata"] = usage(1_000, 0, 3, 0);
    let more = chunk(&[text(" of a long answer")], None);
    let error = json!({ "error": { "code": 500, "status": "INTERNAL", "message": "broken" } });
    let mut bad = Vec::new();
    for (what, events) in [
        (
            "counts in the first event, then the end",
            vec![early.clone(), more.clone()],
        ),
        (
            "counts in the first event, then an error event",
            vec![early, more, error],
        ),
    ] {
        let rig = Rig::new("t30e");
        rig.fake.tt.push(Reply::sse(&events));
        let _ = rig.chat().await.expect("sent");
        if rig.costs() != [Value::Null] {
            bad.push(format!(
                "{what}: the line says {:?}, expected null",
                rig.costs()
            ));
        }
    }
    none(&bad);
}

/// EL-T30: counts that come in pieces add up as svapna's own provider reads them (P1.3 I7): a field stays until a later event replaces it.
#[tokio::test]
async fn t30_f_counts_in_pieces() {
    let rig = Rig::new("t30f");
    let mut first = chunk(&[text("thought")], None);
    first["usageMetadata"] = json!({ "promptTokenCount": 1_000, "thoughtsTokenCount": 500 });
    let end = last(&json!({ "promptTokenCount": 1_000, "candidatesTokenCount": 50 }));
    rig.fake.tt.push(Reply::sse(&[first, end]));
    let _ = rig.chat().await.expect("sent");
    assert_eq!(rig.costs(), [json!(1_000 * IN + 550 * OUT)]);
}

/// EL-T30: a judge's answer has its counts in `usage.total_input_tokens` (docs/versions.md), so its line gets the real cost too.
#[tokio::test]
async fn t30_g_a_decision_gets_its_real_cost() {
    let rig = Rig::new("t30g");
    let body =
        json!({ "answers": {}, "usage": { "total_input_tokens": 321, "total_output_tokens": 0 } });
    rig.fake.tt.push(Reply::error(200, &body));
    let _ = drain(rig.send(decide("may it run?")).await.expect("sent")).await;
    assert_eq!(rig.costs(), [json!(321 * 100)]);
}

/// EL-T30: a process killed after the send leaves the most on the disk, and the next run counts it.
#[tokio::test]
async fn t30_h_killed_after_the_send() {
    let mut rig = Rig::with(
        "t30h",
        Setup {
            lines: vec![line(
                "2026-12-01T00:00:00Z",
                "r0",
                1,
                Some(MONTH - 2 * MOST + 1),
            )],
            ..Setup::default()
        },
    );
    rig.fake.tt.push(answer("never read", &usage(1, 0, 1, 0)));
    let mut response = rig.send(chat(CHAT, &json!({}))).await.expect("sent");
    let _ = response.body.next_chunk().await;
    drop(response);
    rig.next("next-run", "explain-1");
    assert_eq!(rig.costs()[1], Value::Null);
    assert!(rig.chat().await.is_none(), "the next run forgot the call");
    assert!(rig.stop().contains("$2"), "{}", rig.stop());
    assert_eq!(rig.fake.sent().len(), 1);
}

/// EL-T30: a list that can't be written sends nothing and counts nothing; once it can, the call goes out.
#[tokio::test]
async fn t30_i_no_list_no_send() {
    let rig = Rig::with(
        "t30i",
        Setup {
            lines: vec![line("2026-12-01T00:00:00Z", "r0", 5, Some(5))],
            ..Setup::default()
        },
    );
    let before = std::fs::read(&rig.list).expect("list");
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&rig.list)
        .expect("held");
    assert!(rig.chat().await.is_none());
    assert_eq!(rig.fake.sent().len(), 0);
    assert!(rig.stop().contains("can't be written"), "{}", rig.stop());
    drop(held);
    assert_eq!(std::fs::read(&rig.list).expect("list"), before);
    rig.fake.tt.push(answer("ok", &usage(1, 0, 0, 0)));
    assert!(rig.chat().await.is_some());
    assert_eq!(rig.lines().len(), 2);

    let nowhere = rig.root.path.join("no-such-folder").join("spend.jsonl");
    let now = Box::new(|| "2026-12-25T10:00:00Z".to_owned());
    assert!(Ledger::open(&nowhere, "r", "t", now).is_err());
}

fn refused(text: &str) -> Result<(), String> {
    let root = temp("t30j");
    let list = root.write("spend.jsonl", text);
    let now = Box::new(|| "2026-12-25T10:00:00Z".to_owned());
    let said = Ledger::open(&list, "r", "t", now).err();
    let same = std::fs::read_to_string(&list).expect("list") == text;
    match said {
        Some(why) if why.contains("line 2") && same => Ok(()),
        other => Err(format!("{other:?}, the list unchanged: {same}")),
    }
}

/// EL-T30: a line that can't be read refuses the list, says which line, and leaves the file alone.
#[test]
fn t30_j_a_line_that_cant_be_read() {
    let good = line("2026-12-01T00:00:00Z", "r0", 5, Some(5)).to_string();
    let with = |k: &str, v: Value| {
        let mut l = line("2026-12-01T00:00:00Z", "r0", 5, None);
        l[k] = v;
        l.to_string()
    };
    let mut bad = Vec::new();
    for (what, second) in [
        ("a torn last line", good[..good.len() - 9].to_owned()),
        ("an empty line", format!("\n{good}")),
        ("no JSON", "spent $0.10".to_owned()),
        ("the most as text", with("mostNanoUsd", json!("5"))),
        ("a negative most", with("mostNanoUsd", json!(-5))),
        ("no most", with("mostNanoUsd", Value::Null)),
        ("a cost with a fraction", with("costNanoUsd", json!(0.02))),
        ("a negative cost", with("costNanoUsd", json!(-20))),
        ("a cost as text", with("costNanoUsd", json!("20"))),
        ("no time", with("at", Value::Null)),
        ("a short time", with("at", json!("2026"))),
        ("no run", with("run", Value::Null)),
        ("no task", with("task", Value::Null)),
    ] {
        if let Err(e) = refused(&format!("{good}\n{second}")) {
            bad.push(format!("{what}: {e}"));
        }
    }
    none(&bad);
}

/// EL-T30: a time that names no month can't be read either: the line would count in no month, so its money would be forgotten.
#[test]
fn t30_k_a_time_that_is_none() {
    let good = line("2026-12-01T00:00:00Z", "r0", 5, Some(5)).to_string();
    let mut bad = Vec::new();
    for at in [
        "25/12/2026",
        "yesterday",
        "2026-13-01T00:00:00Z",
        "       ",
        "12-2026-25",
    ] {
        let second = line(at, "r0", MONTH, Some(MONTH));
        if let Err(e) = refused(&format!("{good}\n{second}\n")) {
            bad.push(format!("'{at}': {e}"));
        }
    }
    none(&bad);
}

/// EL-T30: two runs at once: the second refuses while the first has the list, and works after it.
#[test]
fn t30_l_two_runs_at_once() {
    let rig = Rig::new("t30l");
    let open = || {
        let now = Box::new(|| "2026-12-25T10:00:00Z".to_owned());
        Ledger::open(&rig.list, "second", "t", now).err()
    };
    let why = open().expect("the second run got the list");
    assert!(why.contains("another run"), "{why}");
    let Rig { live, list, .. } = rig;
    drop(live);
    let now = Box::new(|| "2026-12-25T10:00:00Z".to_owned());
    assert!(Ledger::open(&list, "second", "t", now).is_ok());
}
