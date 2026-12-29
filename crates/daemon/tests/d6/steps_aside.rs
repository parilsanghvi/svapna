//! What a run steps aside for, what doesn't bother it, and what lets it go on at once (T-D6-44, 45 and 62 through the daemon, X3, X5, X7, X8 and X10).

use std::time::Duration;

use serde_json::json;

use crate::lab::Home;
use crate::w::*;

/// T-D6-45 a and b, and T-D6-44 a: a wish on battery, with the user at the keys and a task in between.
#[tokio::test(flavor = "multi_thread")]
async fn t45_a_wish_pauses_only_for_a_task() {
    let mut dd = Dd::n21_done("t45", &awake()).await;
    dd.pc.types("22 14:00", "22 21:00");
    dd.to("22 14:59").await;
    dd.pc.plug(false);
    let before = dd.pc.log().len();
    dd.to("22 15:00:01").await;
    assert_eq!(dd.now().await, "started");
    until("the run", || dd.tf.sent().len() == 1).await;
    assert_eq!(dd.runs().last().expect("a run")["trigger"], "now");
    dd.to("22 15:01").await;
    dd.pc.plug(true);
    dd.to("22 15:02").await;
    dd.pc.plug(false);
    dd.to("22 15:05").await;
    let task = dd.task().await;
    dd.to("22 15:08").await;
    assert_eq!(dd.status().await, "paused task 39000");
    assert_eq!(dd.tf.sent()[2..], ["a1 22 15:04:01"]);
    dd.end(task).await;
    until("the next question", || dd.tf.sent().len() == 4).await;
    dd.to("22 15:20").await;
    assert_eq!(dd.tf.sent()[3..], ["s1 22 15:08:00", "v1 22 15:10:00"]);
    let mains = dd.pc.log()[before..].to_vec();
    assert_eq!(mains, ["22 15:01:00 taken", "22 15:02:00 dropped"], "PW");
    dd.stop().await;
}

/// T-D6-45 d, X3 and X11's first half: a wish that waits for a task, and what a no does to it.
#[tokio::test(flavor = "multi_thread")]
async fn t45_a_wish_waits_for_the_task() {
    for no in [false, true] {
        let mut dd = Dd::n21_done("t45d", &How::default()).await;
        dd.pc.types("22 14:00", "22 21:00");
        dd.to("22 15:00").await;
        let task = dd.task().await;
        assert_eq!(dd.now().await, "started");
        dd.to("22 15:05").await;
        assert_eq!(dd.status().await, "paused task 0");
        if no {
            dd.no();
            dd.settle().await;
            assert_eq!(dd.status().await, "idle 0");
            dd.yes();
        }
        dd.end(task).await;
        if no {
            dd.to("22 16:00").await;
            assert_eq!(dd.tf.all().len(), 0, "the old wish is gone");
        } else {
            until("the run", || dd.tf.sent().len() == 1).await;
            assert_eq!(dd.tf.sent(), ["r1 22 15:05:00"]);
        }
        dd.stop().await;
    }
}

/// T-D6-45 c, and X10: memory on hold, and `ok` again while a question is in flight.
#[tokio::test(flavor = "multi_thread")]
async fn t45_memory_on_hold() {
    let mut dd = Dd::n21_done("t45c", &How::default()).await;
    dd.pc.types("22 14:00", "22 21:00");
    dd.to("22 15:00").await;
    assert_eq!(dd.now().await, "started");
    dd.to("22 15:01").await;
    let live = dd.memory_held().await;
    dd.accept(live).await;
    dd.to("22 15:03").await;
    assert_eq!(
        dd.tf.sent()[1..],
        ["g1 22 15:02:00"],
        "it was only on hold in between"
    );
    let live = dd.memory_held().await;
    dd.to("22 15:20").await;
    assert_eq!(dd.status().await, "paused memory 32000");
    assert_eq!(dd.tf.sent().len(), 2);
    dd.seam.take();
    dd.accept(live).await;
    until("the next question", || dd.tf.sent().len() == 3).await;
    dd.to("22 15:40").await;
    assert_eq!(dd.tf.sent()[2], "a1 22 15:20:00");
    assert_eq!((dd.script.built(), dd.runs().len()), (2, 2));
    dd.stop().await;
}

/// X10: memory was on hold and is `ok` again before r1 is answered, so dream state is repaired before the next request, and the run goes on at once.
#[tokio::test(flavor = "multi_thread")]
async fn x10_on_hold_during_a_question() {
    let mut dd = Dd::new("x10", "22 21:55").await;
    dd.to("22 22:06").await;
    let live = dd.memory_held().await;
    dd.accept(live).await;
    assert_eq!((dd.tf.in_flight(), dd.tf.sent().len()), (1, 1));
    dd.seam.take();
    dd.to("22 22:08").await;
    assert_eq!(dd.tf.sent(), ["r1 22 22:05:00", "g1 22 22:07:00"]);
    assert_eq!(dd.status().await, "running group 39000");
    let log = dd.seam.take();
    let first = |what: &str| log.iter().position(|line| line.starts_with(what));
    let kept = first("appended runs/R/observations.jsonl").expect("r1's answer");
    let repaired = first("read ledger.jsonl @0").expect("dream state is read afresh");
    let reserved = log
        .iter()
        .rposition(|line| line.starts_with("append runs/R/"));
    assert!(
        kept < repaired && Some(repaired) < reserved,
        "the repair comes between r1's answer and g1: {log:#?}"
    );
    dd.to("22 22:40").await;
    assert_eq!(dd.tf.keys(), ["r1", "g1", "a1", "s1", "v1"]);
    assert_eq!((dd.script.built(), dd.runs().len()), (1, 1), "the same run");
    dd.stop().await;
}

/// T-D6-45 f: a restart forgets the wish.
#[tokio::test(flavor = "multi_thread")]
async fn t45_a_restart_forgets_the_wish() {
    let mut dd = Dd::n21_done("t45f", &How::default()).await;
    dd.pc.types("22 14:00", "22 21:00");
    dd.to("22 15:00").await;
    assert_eq!(dd.now().await, "started");
    dd.to("22 15:03").await;
    let dd = dd.restart(&again()).await;
    dd.to("22 21:59").await;
    assert_eq!(dd.tf.keys(), ["r1", "g1"]);
    dd.to("22 22:01").await;
    assert_eq!(dd.tf.sent()[2..], ["g1 22 22:00:00"]);
    assert_eq!(dd.runs().len(), 2, "the open run goes on");
    dd.stop().await;
}

/// T-D6-62 a, b, c, e, f and k through the daemon.
#[tokio::test(flavor = "multi_thread")]
async fn t62_by_day_with_a_window() {
    let off = Off::new("t62", "23 08:30");
    off.pc.types("23 08:00", "23 21:00");
    let mut dd = off.start(&How::default()).await;
    dd.script
        .calls(&["r1", "r2", "r3"], &["g1"], &[["a1", "s1", "v1"]]);
    let mut b = dd.c().await;
    dd.to("23 09:00").await;
    b.call("window.open", json!({})).await;
    until("the run", || dd.tf.sent().len() == 1).await;
    dd.to("23 09:03").await;
    let task = dd.task().await;
    dd.to("23 09:20").await;
    assert_eq!(dd.status().await, "paused task 57000");
    dd.end(task).await;
    until("r3", || dd.tf.sent().len() == 3).await;
    dd.to("23 09:21").await;
    dd.pc.plug(false);
    dd.to("23 09:40").await;
    assert_eq!(dd.status().await, "paused battery 81000");
    dd.pc.plug(true);
    dd.to("23 09:41").await;
    assert_eq!(dd.tf.sent()[2..], ["r3 23 09:20:00", "g1 23 09:40:00"]);
    let mut c = dd.c().await;
    c.call("window.open", json!({})).await;
    drop(b);
    dd.to("23 09:43").await;
    assert_eq!(dd.tf.sent()[4..], ["a1 23 09:42:00"], "one window is left");
    drop(c);
    tokio::time::sleep(Duration::from_millis(100)).await;
    dd.to("23 10:00").await;
    assert_eq!(dd.status().await, "paused input 93000");
    let mut b = dd.c().await;
    b.call("window.open", json!({})).await;
    until("s1", || dd.tf.sent().len() == 6).await;
    dd.to("23 10:10").await;
    assert_eq!(dd.tf.sent()[5..], ["s1 23 10:00:00", "v1 23 10:02:00"]);
    assert_eq!((dd.script.built(), dd.runs().len()), (1, 1));
    dd.stop().await;
}

/// P1: the plug is pulled at night in the middle of a call, with nobody at the keys.
#[tokio::test(flavor = "multi_thread")]
async fn p1_the_plug_is_pulled_at_night() {
    let mut dd = Dd::new("p1plug", "22 21:55").await;
    dd.to("22 22:06").await;
    dd.pc.plug(false);
    dd.to("22 22:30").await;
    assert_eq!(dd.tf.sent(), ["r1 22 22:05:00"], "its answer is kept");
    assert_eq!(dd.status().await, "paused battery 27000");
    dd.pc.plug(true);
    dd.to("22 22:39:59").await;
    assert_eq!(dd.tf.sent().len(), 1, "ten minutes anew");
    dd.to("22 23:00").await;
    assert_eq!(dd.tf.sent()[1], "g1 22 22:40:00");
    assert_eq!((dd.script.built(), dd.runs().len()), (1, 1));
    dd.stop().await;
}

/// P1 and P4: a run that worked when the lid was closed, and that nobody touched on waking, goes on at once (X7).
#[tokio::test(flavor = "multi_thread")]
async fn x07_asleep_in_the_middle() {
    let dd = Dd::with("x07", "22 22:00", &awake()).await;
    dd.to("22 22:11").await;
    assert_eq!(dd.pc.held(), 1);
    dd.pc.sleeps_for(Duration::from_hours(7));
    until("the request", || dd.pc.held() == 1).await;
    dd.to("23 05:30").await;
    let sent = dd.tf.sent();
    assert_eq!(sent[..2], ["r1 22 22:10:00", "g1 23 05:12:00"]);
    assert_eq!(sent.len(), 5);
    let want = [
        "22 22:00:00 taken",
        "22 22:11:00 dropped",
        "23 05:11:00 taken",
        "23 05:20:00 dropped",
    ];
    assert_eq!(dd.pc.log(), want);
    dd.stop().await;
}

/// The PC wakes while a run waits, and by day a window is enough at once.
#[tokio::test(flavor = "multi_thread")]
async fn t61_l_awake_again_by_day() {
    let off = Off::new("t61l", "22 22:50");
    off.pc.types("22 20:00", "22 23:00");
    let mut dd = off.start(&How::default()).await;
    dd.a.call("window.open", json!({})).await;
    dd.to("22 23:05").await;
    dd.pc.sleeps_for(Duration::from_hours(10));
    until("the run", || dd.tf.sent().len() == 1).await;
    assert_eq!(dd.tf.sent(), ["r1 23 09:05:00"]);
    let dd = dd.stop().await;
    drop(dd);
    let off = Off::new("s3wake", "22 22:50");
    off.pc.types("22 20:00", "22 23:00");
    let dd = off.start(&How::default()).await;
    dd.to("22 23:05").await;
    dd.pc.sleeps_for(Duration::from_hours(3));
    dd.to("23 02:14:59").await;
    assert_eq!(dd.tf.all().len(), 0, "ten minutes after waking");
    dd.to("23 02:16").await;
    assert_eq!(dd.tf.sent(), ["r1 23 02:15:00"]);
    dd.stop().await;
}

/// A choice counts at once, in both directions, with a question in flight (T-D6-21's row, T-D6-62 m, T-D6-10 w).
#[tokio::test(flavor = "multi_thread")]
async fn t21_keep_awake_counts_at_once() {
    let dd = Dd::with("t21", "22 21:55", &awake()).await;
    dd.to("22 22:06").await;
    assert_eq!(dd.pc.held(), 1);
    dd.keep_awake(false);
    assert_eq!(dd.pc.held(), 0, "in that moment");
    dd.to("22 22:06:30").await;
    dd.keep_awake(true);
    until("the request", || dd.pc.held() == 1).await;
    let file = std::fs::read_to_string(dd.off().config_file()).expect("the config");
    assert!(file.contains("keep_awake = true"), "{file}");
    dd.stop().await;
    let off = Off::new("t10w", "23 09:00");
    off.pc.types("23 08:00", "23 21:00");
    let mut dd = off.start(&awake()).await;
    dd.a.call("window.open", json!({})).await;
    dd.to("23 10:00").await;
    assert_eq!((dd.tf.all().len(), dd.pc.held()), (0, 1));
    dd.keep_awake(false);
    until("the run", || dd.tf.sent().len() == 1).await;
    assert_eq!(dd.pc.held(), 0);
    let off = dd.drop_daemon().await;
    off.tf.check(CAP);
}

/// P4: a task, the plug and memory on hold end the power request in that moment, not when the answer comes.
#[tokio::test(flavor = "multi_thread")]
async fn t21_the_request_ends_at_once() {
    let mut dd = Dd::with("t21now", "22 21:55", &awake()).await;
    dd.script.calls(&["r1", "r2", "r3"], &["g1"], &[]);
    dd.to("22 22:06").await;
    let task = dd.task().await;
    assert_eq!(dd.pc.held(), 0, "a task");
    dd.end(task).await;
    until("the request", || dd.pc.held() == 1).await;
    dd.pc.plug(false);
    assert_eq!(dd.pc.held(), 0, "the battery");
    dd.pc.plug(true);
    until("the request", || dd.pc.held() == 1).await;
    dd.memory_held().await;
    until("memory's hold", || dd.pc.held() == 0).await;
    assert_eq!(dd.tf.in_flight(), 1, "all the time");
    dd.stop().await;
}

/// O2 and ST1: a yes and a wish while the repair still works count, and nothing starts before it is over (X5).
#[tokio::test(flavor = "multi_thread")]
async fn x05_a_yes_during_the_repair() {
    let home = Home::begun("x05");
    home.decide(false);
    let off = Off::on(home, "23 04:00");
    off.pc.types("23 03:00", "23 12:00");
    off.tf.allow(false);
    let closed = off.seam.gate("append ledger.jsonl");
    let how = How {
        waits: false,
        ..with("")
    };
    let mut dd = off.start(&how).await;
    closed.wait();
    dd.yes();
    let wish = dd.a.ask("dream.now", json!({})).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!((dd.a.has(wish), dd.tf.all().len()), (None, 0));
    closed.open();
    assert_eq!(said(&dd.a.answer(wish).await), "started");
    until("the run", || dd.tf.sent().len() == 1).await;
    dd.stop().await;
}
