//! Subscribe and replay (P1.5-A2, A8, P1 to P6, W10 to W12): T-P1.5-13 to
//! 22, 72, 73.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;

/// A run of `turns` tool turns, each `say("t<n>")` in five chunks 20 ms
/// apart plus a `list` call, then `say("end")`.
fn long_script(tt: &Tt, turns: usize) {
    for n in 0..turns {
        let mut values: Vec<Value> = (0..5)
            .map(|i| chunk(&[text(&format!("t{n}.{i} "))], None))
            .collect();
        values.push(chunk(&[call("list", &json!({}))], None));
        values.push(chunk(&[], Some("STOP")));
        let mut r = Reply::sse(&values);
        for i in (1..r.steps.len()).rev() {
            r.steps.insert(i, Step::Wait(Duration::from_millis(20)));
        }
        tt.push(r);
    }
    tt.push(say("end"));
}

/// Reads a subscription to the end of the chat's records and checks SUB.
async fn finish_sub(d: &D, c: &mut Client, chat: &str, after: u64, label: &str) -> Vec<Value> {
    settle(d, chat).await;
    let recs = d.messages(chat);
    let got = events_upto(c, chat, recs.len() as u64).await;
    check_sub(&recs, &got, after, label);
    assert!(
        c.quiet(chat, Duration::from_millis(200)).await,
        "{label}: an extra event"
    );
    got
}

/// T-P1.5-13: a connection drops mid-answer; a new one subscribes with its
/// last seq and gets every later seq once, replay and live joined.
#[tokio::test]
async fn t13_reconnect_catches_up() {
    let f = F0::new("p15t13");
    let d = start("p15t13", &Opts::default());
    long_script(&d.tt, 10);
    let mut a = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let r = d.send(&mut a, &chat, "go").await;
    assert!(r.get("result").is_some());
    let mut s = 0;
    while s < 15 {
        s = next(&mut a, &chat, Duration::from_secs(10)).await["seq"]
            .as_u64()
            .expect("seq");
    }
    a.close();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut a2 = d.client().await;
    let r = subscribe(&mut a2, &chat, s).await;
    assert!(
        r["result"]["lastSeq"].as_u64().expect("lastSeq") >= s,
        "{r}"
    );
    assert_eq!(
        early_events(&a2, &chat),
        0,
        "P1: an event before the answer"
    );
    let _ = finish_sub(&d, &mut a2, &chat, s, "t13").await;
    let lists = d
        .log(&chat)
        .iter()
        .filter(|l| l["type"] == "toolCall")
        .count();
    assert_eq!(lists, 10, "H31: every tool ran once");
}

/// T-P1.5-14, 15: many connections subscribe at staggered points of a
/// running answer, from various seqs; each gets every later seq once.
#[tokio::test]
async fn t14_subscribe_races_production() {
    let f = F0::new("p15t14");
    let d = start("p15t14", &Opts::default());
    for round in 0..2 {
        long_script(&d.tt, 8);
        let mut a = d.client().await;
        let chat = d.create(&mut a, &f.repo).await;
        let _ = d.send(&mut a, &chat, "go").await;
        let mut subs: Vec<(Client, u64)> = Vec::new();
        for i in 0..12u64 {
            tokio::time::sleep(Duration::from_millis(40)).await;
            let stored = d.messages(&chat).len() as u64;
            let after = match i % 3 {
                0 => 0,
                1 => stored,
                _ => stored / 2,
            };
            let mut c = d.client().await;
            let r = subscribe(&mut c, &chat, after).await;
            if reason(&r) == Some("seqAhead") {
                continue;
            }
            assert!(r.get("result").is_some(), "{r}");
            assert_eq!(early_events(&c, &chat), 0);
            subs.push((c, after));
        }
        let mut lists: Vec<Vec<Value>> = Vec::new();
        for (mut c, after) in subs {
            let got = finish_sub(&d, &mut c, &chat, after, &format!("round {round}")).await;
            if after == 0 {
                lists.push(got);
            }
        }
        assert!(
            lists.windows(2).all(|w| w[0] == w[1]),
            "T-P1.5-15: connections differ"
        );
        let sender = d.collect(&mut a, &chat).await;
        assert_eq!(
            sender.last().map(|e| e.1["state"].clone()),
            Some(json!("waiting"))
        );
    }
}

/// T-P1.5-16: subscribing again replaces the subscription; nothing of the
/// old one arrives after the new answer (W11).
#[tokio::test]
async fn t16_resubscribe_replaces() {
    let f = F0::new("p15t16");
    let d = start("p15t16", &Opts::default());
    long_script(&d.tt, 6);
    let mut a = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.send(&mut a, &chat, "go").await;
    let mut b = d.client().await;
    let r = subscribe(&mut b, &chat, 0).await;
    assert!(r.get("result").is_some());
    let _ = events_upto(&mut b, &chat, 8).await;
    let r = subscribe(&mut b, &chat, 5).await;
    assert!(r.get("result").is_some(), "{r}");
    forget(&mut b, &chat);
    let mut seen = 0;
    for _ in 0..5 {
        seen = next(&mut b, &chat, Duration::from_secs(10)).await["seq"]
            .as_u64()
            .expect("seq");
    }
    assert_eq!(
        seen, 10,
        "after a re-subscribe from 5, the events start at 6"
    );
    let r = subscribe(&mut b, &chat, seen).await;
    assert!(r.get("result").is_some(), "{r}");
    forget(&mut b, &chat);
    let _ = finish_sub(&d, &mut b, &chat, seen, "t16").await;
}

/// T-P1.5-17: the sender of `chat.send` is subscribed once, whether it
/// subscribed first or not (P4).
#[tokio::test]
async fn t17_sender_subscribed_once() {
    let f = F0::new("p15t17");
    let d = start("p15t17", &Opts::default());
    let mut a = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    long_script(&d.tt, 3);
    let _ = d.run(&mut a, &chat, "first").await;
    settle(&d, &chat).await;
    let last = d.messages(&chat).len() as u64;
    let mut b = d.client().await;
    let r = subscribe(&mut b, &chat, last).await;
    assert_eq!(r["result"]["lastSeq"], json!(last));
    long_script(&d.tt, 2);
    let r = d.send(&mut b, &chat, "second").await;
    assert!(r.get("result").is_some());
    let _ = finish_sub(&d, &mut b, &chat, last, "t17 (a)").await;
    let last = d.messages(&chat).len() as u64;
    let mut c = d.client().await;
    let r = subscribe(&mut c, &chat, 0).await;
    assert!(r.get("result").is_some());
    long_script(&d.tt, 1);
    let r = d.send(&mut c, &chat, "third").await;
    assert!(r.get("result").is_some(), "{r}");
    let got = finish_sub(&d, &mut c, &chat, 0, "t17 (b)").await;
    let pos = got
        .iter()
        .position(|e| e["seq"].as_u64() == Some(last + 1))
        .expect("new user message");
    assert_eq!(got[pos]["event"]["type"], "userMessage");
}

/// T-P1.5-18: `seqAhead` (P3).
#[tokio::test]
async fn t18_seq_ahead() {
    let f = F0::new("p15t18");
    let d = start("p15t18", &Opts::default());
    let mut a = d.client().await;
    let empty = d.create(&mut a, &f.repo).await;
    let r = subscribe(&mut a, &empty, 0).await;
    assert_eq!(r["result"], json!({ "lastSeq": 0 }), "H34: {r}");
    let chat = d.create(&mut a, &f.repo).await;
    d.tt.push(say("done"));
    let _ = d.run(&mut a, &chat, "hi").await;
    settle(&d, &chat).await;
    let last = d.messages(&chat).len() as u64;
    let mut b = d.client().await;
    for after in [last + 1, 1000] {
        let r = subscribe(&mut b, &chat, after).await;
        assert_eq!(code(&r), Some(-32602), "{r}");
        assert_eq!(reason(&r), Some("seqAhead"), "{r}");
        assert_eq!(r["error"]["data"]["lastSeq"], json!(last), "{r}");
    }
    d.tt.push(say("again"));
    let _ = d.run(&mut a, &chat, "again").await;
    assert!(
        b.quiet(&chat, Duration::from_millis(300)).await,
        "a refused subscription got events"
    );
    let now = d.messages(&chat).len() as u64;
    let r = subscribe(&mut b, &chat, now).await;
    assert_eq!(r["result"]["lastSeq"], json!(now));
    assert!(
        b.quiet(&chat, Duration::from_millis(300)).await,
        "a replay from lastSeq sent something"
    );
    d.tt.push(say("live"));
    let _ = d.send(&mut a, &chat, "live").await;
    let _ = finish_sub(&d, &mut b, &chat, now, "t18 live").await;
}

/// T-P1.5-19: after a power loss the client is ahead of the file: `seqAhead`
/// with the repaired last seq, then a full replay including the repair.
#[tokio::test]
async fn t19_power_loss() {
    let r = ref_ra("p15t19").await;
    let seed = cut(&r, 10, Usage::Dropped, false);
    let d = start_seed(seed, &r, &Opts::no_resume());
    let mut c = d.client().await;
    let res = subscribe(&mut c, &r.chat, 16).await;
    assert_eq!(reason(&res), Some("seqAhead"), "{res}");
    assert_eq!(
        res["error"]["data"]["lastSeq"],
        json!(12),
        "R8 after repair: {res}"
    );
    let res = subscribe(&mut c, &r.chat, 0).await;
    assert_eq!(res["result"]["lastSeq"], json!(12));
    let got = events_upto(&mut c, &r.chat, 12).await;
    check_sub(&d.messages(&r.chat), &got, 0, "t19");
    assert_eq!(got[10]["event"]["type"], "error");
    assert_eq!(got[11]["event"]["reason"], "interruptedByRestart");
}

/// T-P1.5-20: unsubscribe, several chats on one connection, a dropped
/// connection (P4, W10).
#[tokio::test]
async fn t20_unsubscribe_and_many_chats() {
    let f = F0::new("p15t20");
    let d = start("p15t20", &Opts::default());
    let mut a = d.client().await;
    let x = d.create(&mut a, &f.repo).await;
    let y = d.create(&mut a, &f.repo).await;
    d.tt.route(|body| {
        let parts = body["contents"].as_array()?.last()?["parts"]
            .as_array()?
            .clone();
        let first = parts.first()?;
        if first.get("functionResponse").is_some() {
            return Some(say("end"));
        }
        let mut values: Vec<Value> = (0..5)
            .map(|i| chunk(&[text(&format!("c{i} "))], None))
            .collect();
        values.push(chunk(&[call("list", &json!({}))], None));
        values.push(chunk(&[], Some("STOP")));
        let mut r = Reply::sse(&values);
        for i in (1..r.steps.len()).rev() {
            r.steps.insert(i, Step::Wait(Duration::from_millis(30)));
        }
        Some(r)
    });
    let mut b = d.client().await;
    for chat in [&x, &y] {
        let r = subscribe(&mut b, chat, 0).await;
        assert!(r.get("result").is_some());
    }
    let mut ax = d.client().await;
    let _ = d.send(&mut ax, &x, "go").await;
    let _ = d.send(&mut a, &y, "go").await;
    let _ = next(&mut b, &x, Duration::from_secs(5)).await;
    let r = b.call("chat.unsubscribe", json!({ "chatId": x })).await;
    assert_eq!(r["result"], json!({}), "{r}");
    forget(&mut b, &x);
    let _ = finish_sub(&d, &mut b, &y, 0, "t20 y").await;
    settle(&d, &x).await;
    assert!(
        b.quiet(&x, Duration::from_millis(300)).await,
        "an event after unsubscribe"
    );
    let r = b.call("chat.unsubscribe", json!({ "chatId": x })).await;
    assert_eq!(r["result"], json!({}), "W10: not subscribed: {r}");
    let mut c = d.client().await;
    let _ = subscribe(&mut c, &y, 0).await;
    c.close();
    let mut e = d.client().await;
    let _ = subscribe(&mut e, &y, 0).await;
    let _ = finish_sub(&d, &mut e, &y, 0, "t20 after a drop").await;
}

/// T-P1.5-21: subscribe and unsubscribe errors (W10, H40, K11).
#[tokio::test]
async fn t21_subscribe_errors() {
    let f = F0::new("p15t21");
    let d = start("p15t21", &Opts::default());
    let mut a = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let unknown = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    let r = subscribe(&mut a, unknown, 0).await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    let r = a
        .call("chat.unsubscribe", json!({ "chatId": unknown }))
        .await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    for params in [
        json!({ "chatId": "NOT-A-UUID", "afterSeq": 0 }),
        json!({ "afterSeq": 0 }),
        json!({ "chatId": chat, "afterSeq": -1 }),
        json!({ "chatId": chat, "afterSeq": 1.5 }),
        json!({ "chatId": chat, "afterSeq": "0" }),
        json!({ "chatId": chat }),
    ] {
        let r = a.call("chat.subscribe", params.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{params}: {r}");
        assert!(r["error"]["data"]["reason"].is_null(), "H40: {params}: {r}");
    }
    let r = a
        .call(
            "chat.subscribe",
            json!({ "chatId": chat, "afterSeq": 0, "future": 1 }),
        )
        .await;
    assert_eq!(r["result"], json!({ "lastSeq": 0 }), "K11: {r}");
}

/// T-P1.5-22: a replay carries no stored-only field (P1, G1, H13).
#[tokio::test]
async fn t22_replay_strips_stored_only() {
    let f = F0::new("p15t22");
    let d = start("p15t22", &Opts::default());
    d.tt.push(turn(
        &[call_signed("list", &json!({}), "SIG-S1", "GID-G1")],
        "STOP",
    ));
    d.tt.push(Reply::fixture("synthetic-text-signed-final"));
    let mut a = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.run(&mut a, &chat, "hi").await;
    settle(&d, &chat).await;
    let recs = d.messages(&chat);
    assert!(
        recs.iter()
            .any(|r| r["provider"].to_string().contains("SIG-S1"))
    );
    let mut b = d.client().await;
    let _ = subscribe(&mut b, &chat, 0).await;
    let got = events_upto(&mut b, &chat, recs.len() as u64).await;
    check_sub(&recs, &got, 0, "t22");
    for e in &got {
        let s = e.to_string();
        assert!(
            !s.contains("SIG-S1") && !s.contains("GID-G1"),
            "a signature was replayed: {s}"
        );
        assert!(
            !s.contains("\"author\"") && !s.contains("\"modelCopy\""),
            "{s}"
        );
    }
}

/// T-P1.5-72: a client that stops reading overflows its bounded queue into
/// `chat.subscriptionEnded slowClient`; the queue never passes 1,000 events
/// (W12); the run isn't held up; the client catches up by subscribing
/// again; another subscriber is unaffected.
#[tokio::test]
async fn t72_slow_client_events() {
    let f = F0::new("p15t72");
    let d = start("p15t72", &Opts::default());
    // 600 signed text parts of 1 KB: each its own part (P1.3 I5), so two
    // records each, about 1,200 events from one model call; at 1 KB the
    // pipe's own buffer holds only a few dozen of them.
    let parts: Vec<Value> = (0..600)
        .map(|i| json!({ "text": format!("p{i:04}{}", "x".repeat(1000)), "thoughtSignature": format!("s{i}") }))
        .collect();
    let mut a = d.client().await;
    // The same run with no slow client, for the time it takes.
    let base = d.create(&mut a, &f.repo).await;
    d.tt.push(turn(&parts, "STOP"));
    let t0 = Instant::now();
    let _ = d.run(&mut a, &base, "go").await;
    let baseline = t0.elapsed();
    d.tt.push(turn(&parts, "STOP"));
    let chat = d.create(&mut a, &f.repo).await;
    let mut s = d.client().await;
    let mut fast = d.client().await;
    let _ = subscribe(&mut s, &chat, 0).await;
    let _ = subscribe(&mut fast, &chat, 0).await;
    let t0 = Instant::now();
    let r = d.send(&mut a, &chat, "go").await;
    assert!(r.get("result").is_some());
    let fast_chat = chat.clone();
    let fast_task = tokio::spawn(async move {
        let mut got = Vec::new();
        loop {
            let Some(e) = fast.chat_event(&fast_chat, Duration::from_secs(30)).await else {
                break;
            };
            let end = e["event"]["type"] == "taskState" && e["event"]["state"] == "waiting";
            got.push(e);
            if end {
                break;
            }
        }
        got
    });
    let _ = d.collect(&mut a, &chat).await;
    settle(&d, &chat).await;
    let took = t0.elapsed();
    assert!(
        took < baseline * 2 + Duration::from_secs(2),
        "the slow client held the run up: {took:?} against {baseline:?}"
    );
    let marks = d.daemon.outbox_high_water();
    for (conn, events, bytes) in &marks {
        assert!(
            // P1.6 A3: latest-only notifications sit past the bound, one per key (usage, two chats × state and queue).
            *events <= 1_001 + 5,
            "W12: connection {conn} queued {events} events"
        );
        assert!(
            *bytes <= 8 * 1024 * 1024 + 4096,
            "W12: connection {conn} queued {bytes} bytes"
        );
    }
    assert!(
        marks.iter().any(|(_, e, _)| *e >= 900),
        "the slow client never filled its queue: {marks:?}"
    );
    let recs = d.messages(&chat);
    let fast_got = fast_task.await.expect("fast");
    check_sub(&recs, &fast_got, 0, "t72 fast");
    let mut got: Vec<Value> = Vec::new();
    let mut ended = false;
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        let Some(line) = s.next_note(Duration::from_secs(2)).await else {
            break;
        };
        if line["method"] == "chat.subscriptionEnded" {
            assert_eq!(
                line["params"],
                json!({ "chatId": chat, "reason": "slowClient" })
            );
            ended = true;
            break;
        }
        if line["method"] == "chat.event" {
            got.push(line["params"].clone());
        }
    }
    assert!(
        ended,
        "no chat.subscriptionEnded after {} events",
        got.len()
    );
    let n = got.len() as u64;
    assert!(n < recs.len() as u64);
    let seqs: Vec<u64> = got.iter().filter_map(|e| e["seq"].as_u64()).collect();
    assert_eq!(seqs, (1..=n).collect::<Vec<_>>(), "a prefix, in order");
    assert!(
        s.quiet(&chat, Duration::from_millis(300)).await,
        "events after subscriptionEnded"
    );
    let r = subscribe(&mut s, &chat, n).await;
    assert!(r.get("result").is_some(), "{r}");
    let rest = events_upto(&mut s, &chat, recs.len() as u64).await;
    check_sub(&recs, &rest, n, "t72 resubscribed");
}
