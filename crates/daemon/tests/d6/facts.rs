//! Each fact wakes the dream's thread by itself: in these cases nobody nudges it, and no time goes by (D6 S6, X1, X8).

use std::time::Duration;

use serde_json::json;

use crate::w::*;

async fn begins(dd: &Dd, what: &str) {
    until(what, || !dd.tf.sent().is_empty()).await;
}

/// By day with a window open and the user at the keys: the end of a task, and memory that can be used again.
#[tokio::test(flavor = "multi_thread")]
async fn s6_a_task_and_memory_by_day() {
    for what in ["a task", "memory"] {
        let off = Off::new("s6day", "23 09:00");
        off.pc.types("23 08:00", "23 21:00");
        let mut dd = off.start(&How::default()).await;
        let (task, live) = if what == "a task" {
            (Some(dd.task().await), None)
        } else {
            (None, Some(dd.memory_held().await))
        };
        dd.a.call("window.open", json!({})).await;
        dd.to("23 09:30").await;
        assert_eq!(dd.tf.all().len(), 0, "{what}");
        if let Some(task) = task {
            dd.end(task).await;
        }
        if let Some(live) = live {
            dd.accept(live).await;
        }
        begins(&dd, what).await;
        assert_eq!(dd.tf.sent(), ["r1 23 09:30:00"], "{what}");
        dd.stop().await;
    }
}

/// By night, long after the last input: a yes, and memory that can be used again.
#[tokio::test(flavor = "multi_thread")]
async fn s6_a_yes_and_memory_by_night() {
    let off = Off::new("s6yes", "22 22:00");
    off.tf.allow(false);
    let dd = off.start(&with("")).await;
    dd.to("22 23:00").await;
    dd.yes();
    begins(&dd, "a yes").await;
    assert_eq!(dd.tf.sent(), ["r1 22 23:00:00"]);
    dd.yes();
    dd.to("22 23:30").await;
    assert_eq!((dd.script.built(), dd.runs().len()), (1, 1), "a second yes");
    dd.no();
    dd.no();
    dd.to("23 21:00").await;
    assert_eq!(dd.tf.sent().len(), 5, "a second no");
    dd.stop().await;

    let mut dd = Dd::new("s6mem", "22 21:50").await;
    let live = dd.memory_held().await;
    dd.to("22 23:30").await;
    assert_eq!(dd.status().await, "waiting memory 0");
    assert_eq!((dd.tf.all().len(), dd.runs().len()), (0, 0));
    assert_eq!(dd.fc.naps().len(), 0, "no timer while memory is on hold");
    dd.accept(live).await;
    begins(&dd, "memory").await;
    assert_eq!(dd.tf.sent(), ["r1 22 23:30:00"]);
    dd.stop().await;
}

/// X1: a window that says twice that it is open is one window.
#[tokio::test(flavor = "multi_thread")]
async fn x01_a_window_that_says_it_twice() {
    let off = Off::new("x01", "23 04:00");
    off.pc.types("23 03:00", "23 21:00");
    let mut dd = off.start(&How::default()).await;
    let mut b = dd.c().await;
    for _ in 0..2 {
        let r = b.call("window.open", json!({})).await;
        assert_eq!(r["result"], json!({}));
    }
    dd.to("23 04:30").await;
    drop(b);
    tokio::time::sleep(Duration::from_millis(100)).await;
    dd.to("23 06:00").await;
    assert_eq!(dd.tf.all().len(), 0, "its connection is gone");
    dd.a.call("window.open", json!({})).await;
    begins(&dd, "a window").await;
    dd.stop().await;
}
