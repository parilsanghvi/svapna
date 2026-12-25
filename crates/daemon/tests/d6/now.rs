//! What `/dream now` answers, and what it leaves of the night (T-D6-44 and 46).

use std::time::Duration;

use serde_json::json;
use svapna_winsys::power::PowerNotice;

use crate::h::put;
use crate::lab::Home;
use crate::script::End;
use crate::w::*;

/// T-D6-44 b, c, f, h, j, and l with several of them at once.
#[tokio::test(flavor = "multi_thread")]
async fn t44_refusals() {
    let no = format!("{YES}enabled = false\n").replace("enabled = true\n", "");
    let other = YES.replace("gemini", "another");
    let zero = format!("{YES}nightly_tokens = 0\n");
    for (config, held, want) in [
        ("", false, "notAnswered"),
        ("", true, "notAnswered"),
        (no.as_str(), false, "off"),
        (no.as_str(), true, "off"),
        (other.as_str(), false, "providerNotAgreed"),
        (other.as_str(), true, "providerNotAgreed"),
        (YES, true, "memoryHeld"),
        (zero.as_str(), true, "memoryHeld"),
        (zero.as_str(), false, "capUsed"),
    ] {
        let off = Off::new("t44", "22 15:00");
        off.pc.types("22 14:00", "22 23:00");
        let mut dd = off.start(&with(config)).await;
        if held {
            dd.memory_held().await;
        }
        assert_eq!(dd.now().await, want, "{config} {held}");
        dd.to("22 16:00").await;
        assert_eq!(dd.tf.all().len(), 0, "{want}");
        assert_eq!(dd.runs().len(), 0, "{want}: no run folder");
        dd.stop().await;
    }
}

/// T-D6-44 g and i, and l's last two.
#[tokio::test(flavor = "multi_thread")]
async fn t44_nothing_to_dream_on() {
    let home = Home::seeded("t44i");
    let ledger = home.text("ledger.jsonl");
    home.write("ledger.jsonl", ledger.replacen('{', "[", 1));
    let off = Off::on(home, "22 15:00");
    off.pc.types("22 14:00", "22 23:00");
    let mut dd = off.start(&How::default()).await;
    assert_eq!(dd.now().await, "dreamStateUnavailable");
    dd.memory_held().await;
    assert_eq!(
        dd.now().await,
        "memoryHeld",
        "it comes before a damaged state"
    );
    dd.stop().await;

    let off = Off::new("t44g", "22 15:00");
    off.pc.types("22 14:00", "22 23:00");
    put(&off.home.lab.planted(), "x");
    let mut dd = off.start(&How::default()).await;
    assert_eq!(dd.now().await, "memoryUnavailable");
    dd.to("22 16:00").await;
    assert_eq!((dd.tf.all().len(), dd.runs().len()), (0, 0));
    dd.stop().await;
}

/// T-D6-44 e: a run that waits for the user to leave goes on at once.
#[tokio::test(flavor = "multi_thread")]
async fn t44_a_paused_run_goes_on() {
    let mut dd = Dd::new("t44e", "22 21:55").await;
    dd.pc.types("22 22:06", "22 23:30");
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "paused input 27000");
    assert_eq!(dd.now().await, "started");
    until("the next question", || dd.tf.sent().len() == 2).await;
    dd.to("22 23:00").await;
    assert_eq!(dd.tf.sent()[1], "g1 22 22:30:00");
    let runs = dd.runs();
    assert_eq!((runs.len(), &runs[0]["trigger"]), (1, &json!("schedule")));
    assert_eq!(dd.script.built(), 1);
    dd.stop().await;
}

/// T-D6-44 m: two windows in the same moment, both before the dream's thread has looked.
#[tokio::test(flavor = "multi_thread")]
async fn t44_two_at_once() {
    let mut dd = Dd::n21_done("t44m", &How::default()).await;
    dd.pc.types("22 14:00", "22 21:00");
    dd.to("22 15:00").await;
    let mut b = dd.c().await;
    dd.fc.halt(true);
    dd.pc.tell(PowerNotice::Source);
    until("the dream's thread", || dd.fc.is_halted()).await;
    let one = dd.a.ask("dream.now", json!({})).await;
    let two = b.ask("dream.now", json!({})).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    dd.fc.halt(false);
    let mut both = [said(&dd.a.answer(one).await), said(&b.answer(two).await)];
    dd.to("22 15:20").await;
    assert_eq!((dd.tf.sent().len(), dd.runs().len()), (5, 2), "one run");
    dd.stop().await;
    both.sort();
    assert_eq!(both, ["alreadyRunning", "started"]);
}

/// N3: while a task runs nothing works yet, so each `dream.now` answers `started`; one run follows.
#[tokio::test(flavor = "multi_thread")]
async fn n3_two_while_a_task_runs() {
    let mut dd = Dd::n21_done("n3", &How::default()).await;
    dd.pc.types("22 14:00", "22 21:00");
    dd.to("22 15:00").await;
    let mut b = dd.c().await;
    let task = dd.task().await;
    assert_eq!(dd.now().await, "started");
    assert_eq!(said(&b.call("dream.now", json!({})).await), "started");
    dd.settle().await;
    assert_eq!(dd.now().await, "started", "also once the worker has looked");
    dd.to("22 15:05").await;
    assert_eq!(dd.status().await, "paused task 0");
    assert_eq!((dd.tf.all().len(), dd.runs().len()), (0, 1));
    dd.end(task).await;
    until("the run", || dd.tf.sent().len() == 1).await;
    assert_eq!(
        said(&b.call("dream.now", json!({})).await),
        "alreadyRunning"
    );
    dd.to("22 21:59").await;
    assert_eq!(dd.tf.keys(), ["r1", "g1", "a1", "s1", "v1"]);
    assert_eq!((dd.script.built(), dd.runs().len()), (2, 2), "one run");
    dd.stop().await;
}

/// T-D6-44 n and o.
#[tokio::test(flavor = "multi_thread")]
async fn t44_on_mains() {
    for (how, want) in [
        (awake(), &["22 15:00:00 taken", "22 15:10:00 dropped"][..]),
        (How::default(), &[]),
    ] {
        let mut dd = Dd::n21_done("t44n", &how).await;
        dd.pc.types("22 14:00", "22 21:00");
        dd.to("22 15:00").await;
        let before = dd.pc.log().len();
        assert_eq!(dd.now().await, "started");
        dd.to("22 15:30").await;
        assert_eq!(dd.pc.log()[before..], *want);
        assert_eq!(dd.script.built(), 2);
        dd.stop().await;
    }
}

/// T-D6-46, story 1.
#[tokio::test(flavor = "multi_thread")]
async fn t46_after_a_full_night() {
    let mut dd = Dd::new("t46", "22 21:55").await;
    let debates = [
        ["a1", "s1", "v1"],
        ["a2", "s2", "v2"],
        ["a3", "s3", "v3"],
        ["a4", "s4", "v4"],
    ];
    dd.script
        .calls(&["r1", "r2", "r3", "r4"], &["g1"], &debates);
    dd.pc.types("23 21:00", "24 09:00");
    dd.to("22 23:30").await;
    assert_eq!(dd.status().await, "idle 138000");
    assert_eq!(dd.now().await, "capUsed");
    dd.to("23 10:00").await;
    let mut dd = dd.restart(&again()).await;
    assert_eq!(dd.now().await, "capUsed");
    dd.to("23 22:00:01").await;
    let sent = dd.tf.sent().len();
    assert_eq!((sent, dd.runs().len()), (10, 1));
    assert_eq!(dd.now().await, "started");
    dd.to("23 22:01").await;
    assert_eq!(dd.tf.sent()[sent..], ["r1 23 22:00:01"]);
    dd.stop().await;
}

/// T-D6-46, stories 2 and 3: a wish costs its night, and leaves the next one whole and its own run due.
#[tokio::test(flavor = "multi_thread")]
async fn t46_in_the_afternoon_and_just_before() {
    let mut dd = Dd::new("t46b", "22 10:00").await;
    dd.pc.types("22 14:00", "22 21:00");
    dd.to("22 15:00").await;
    assert_eq!(dd.status().await, "idle 58000", "N21's own run");
    assert_eq!(dd.now().await, "started");
    dd.to("22 21:59").await;
    assert_eq!(dd.status().await, "idle 116000");
    dd.pc.types("22 21:59", "22 22:03");
    dd.to("22 22:03").await;
    assert_eq!(dd.status().await, "waiting input 0", "a new night");
    assert_eq!(dd.now().await, "started");
    dd.to("22 22:12").await;
    assert_eq!(dd.status().await, "running debate 61000");
    dd.to("22 22:14").await;
    assert_eq!(dd.tf.sent()[15], "r1 22 22:13:00", "N22's own run");
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "idle 116000");
    let whys: Vec<_> = dd.runs().iter().map(|run| run["trigger"].clone()).collect();
    assert_eq!(whys, ["schedule", "now", "now", "schedule"]);
    dd.stop().await;
}

/// N2: the wish doesn't survive a run that failed.
#[tokio::test(flavor = "multi_thread")]
async fn n2_a_failed_wish_is_gone() {
    let mut dd = Dd::n21_done("n2", &How::default()).await;
    dd.pc.types("22 14:00", "22 21:00");
    dd.script.ends(End::Fails);
    dd.to("22 15:00").await;
    assert_eq!(dd.now().await, "started");
    dd.to("22 21:59").await;
    assert_eq!((dd.script.count("build "), dd.tf.sent().len()), (2, 5));
    dd.script.ends(End::Note);
    assert_eq!(dd.now().await, "started", "a new one");
    until("the build", || dd.script.built() == 2).await;
    assert_eq!(dd.tf.sent().len(), 5, "no answer is paid for again");
    dd.stop().await;
}
