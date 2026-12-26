//! Dreams switched off or stopped for tonight while something is under way (T-D10a-11, 55 and 80).

use std::time::Duration;

use serde_json::{Value, json};

use crate::tf::A;
use crate::w::*;
use crate::x::*;

const ALL: [&str; 5] = ["r1", "g1", "a1", "s1", "v1"];

async fn off(dd: &mut Dd) {
    set(dd, json!({ "enabled": false })).await;
    let now = settings(&mut dd.a).await;
    assert_eq!(
        (&now["enabled"], &now["ask"]),
        (&json!(false), &json!(false))
    );
}

/// Goes on until this step of the script holds the dream's thread, one second after `when`.
async fn held_at(dd: &Dd, step: &'static str, when: &str) {
    dd.to(when).await;
    dd.script.hold(step);
    dd.fc.advance(Duration::from_secs(1));
    until(step, || dd.script.is_held()).await;
}

/// What the newest run stored of its answers.
fn stored(dd: &Dd) -> String {
    let runs = dd.home().join("dreams").join("runs");
    let mut all: Vec<_> = std::fs::read_dir(runs)
        .expect("runs")
        .flatten()
        .map(|entry| entry.path())
        .collect();
    all.sort();
    let run = all.pop().expect("a run");
    let read = |name: &str| std::fs::read_to_string(run.join(name)).unwrap_or_default();
    read("observations.jsonl") + &read("debates.jsonl")
}

#[tokio::test(flavor = "multi_thread")]
async fn t11_switched_off_in_the_middle() {
    for row in ["a", "b", "c", "d", "e"] {
        let mut dd = Dd::new("t11", "22 22:50").await;
        let sent = match row {
            "a" => {
                held_at(&dd, "labels", "22 23:01:59").await;
                1
            }
            "b" => {
                dd.to("22 23:01").await;
                assert_eq!(dd.tf.in_flight(), 1, "a call is in flight");
                1
            }
            "c" => {
                // The reservation is the first line of this trace.
                let gate = dd.seam.gate("appended runs/R/debates.jsonl");
                dd.to("22 22:59:59").await;
                dd.fc.advance(Duration::from_secs(1));
                tokio::task::block_in_place(|| gate.wait());
                off(&mut dd).await;
                gate.open();
                0
            }
            "d" => {
                dd.script.calls(&[], &[], &[]);
                held_at(&dd, "build", "22 22:59:59").await;
                0
            }
            _ => {
                dd.tf.always(A::Status(503));
                dd.to("22 23:00:10").await;
                let sent = dd.tf.sent().len();
                assert_ne!(sent, 0);
                sent
            }
        };
        off(&mut dd).await;
        dd.script.release();
        dd.to("24 12:00").await;
        assert_eq!(dd.tf.sent().len(), sent, "{row}: {:?}", dd.tf.sent());
        let runs = dd.runs();
        assert_eq!(runs.len(), 1, "{row}: the run is kept");
        if row == "d" {
            assert_eq!(runs[0]["ended"]["why"], "applied", "d");
            dd.stop().await;
            continue;
        }
        assert!(runs[0]["ended"].is_null(), "{row}: {runs:?}");
        assert_eq!(stored(&dd).contains("\"r1\""), "ab".contains(row), "{row}");
        dd.tf.always(A::Good(120));
        say_yes(&mut dd, &["gemini"]).await;
        dd.to("24 14:00").await;
        let runs = dd.runs();
        assert_eq!(
            (runs.len(), &runs[0]["ended"]["why"]),
            (1, &json!("applied"))
        );
        let keys = dd.tf.keys();
        if "ab".contains(row) {
            assert_eq!(keys, ALL, "{row}: nothing is paid for twice");
        } else {
            assert_eq!(keys[keys.len() - 5..], ALL, "{row}");
        }
        dd.stop().await;
    }
}

/// T-D10a-11: after seven days the run isn't gone on with.
#[tokio::test(flavor = "multi_thread")]
async fn t11_a_yes_after_a_week() {
    let mut dd = Dd::new("t11w", "22 22:50").await;
    dd.to("22 23:01").await;
    off(&mut dd).await;
    dd.to("30 12:00").await;
    say_yes(&mut dd, &["gemini"]).await;
    dd.to("30 14:00").await;
    let runs = dd.runs();
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_ne!(runs[0]["ended"]["why"], "applied");
    assert!(!runs[0]["ended"].is_null());
    assert_eq!(dd.tf.times("r1"), 2, "read anew");
    dd.stop().await;
}

/// The runs as the user sees them, the oldest first.
async fn listed(dd: &mut Dd) -> Vec<Value> {
    let all = ok(&mut dd.a, "dream.runs", json!({ "limit": 50 })).await;
    let mut runs = all["runs"].as_array().expect("runs").clone();
    runs.reverse();
    runs
}

async fn stop(dd: &mut Dd) {
    assert_eq!(ok(&mut dd.a, "dream.stop", json!({})).await, json!({}));
}

fn stops(dd: &Dd) -> usize {
    let file = dd.home().join("dreams").join("ledger.jsonl");
    let ledger = std::fs::read_to_string(file).unwrap_or_default();
    ledger.matches("\"kind\":\"stopped\"").count()
}

/// T-D10a-55 a and b.
#[tokio::test(flavor = "multi_thread")]
async fn t55_with_no_run() {
    let mut dd = Dd::n21_done("t55a", &How::default()).await;
    dd.to("22 15:00").await;
    let before = pushes(&mut dd.a).await;
    stop(&mut dd).await;
    assert_eq!((pushes(&mut dd.a).await, stops(&dd)), (before, 0), "a");
    dd.to("22 23:30").await;
    assert_eq!(dd.tf.keys(), ALL, "a: tonight's run starts as always");
    assert!(listed(&mut dd).await[1].get("stopped").is_none(), "a");
    dd.stop().await;

    let mut dd = Dd::n21_done("t55b", &How::default()).await;
    dd.pc.types("22 14:00", "22 22:40");
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "waiting input 0");
    let before = pushes(&mut dd.a).await;
    stop(&mut dd).await;
    assert_eq!((pushes(&mut dd.a).await, stops(&dd)), (before + 1, 1), "b");
    stop(&mut dd).await;
    assert_eq!((pushes(&mut dd.a).await, stops(&dd)), (before + 1, 1), "b");
    dd.to("22 23:30").await;
    let mut dd = dd.restart(&next_start()).await;
    dd.to("23 21:59").await;
    assert_eq!(dd.tf.all().len(), 0, "b: no run in this night");
    let runs = listed(&mut dd).await;
    assert_eq!((runs.len(), dd.runs().len()), (1, 1), "b: no entry");
    let now = settings(&mut dd.a).await;
    assert_eq!(
        (&now["enabled"], &now["ask"]),
        (&json!(true), &json!(false))
    );
    dd.to("23 23:00").await;
    assert_eq!(dd.tf.keys(), ALL, "b: the next night runs");
    assert!(listed(&mut dd).await[1].get("stopped").is_none(), "b");
    dd.stop().await;
}

/// T-D10a-55 c to i, with `/dream now` after each.
#[tokio::test(flavor = "multi_thread")]
async fn t55_with_a_run_under_way() {
    for row in ["c", "d", "e", "f", "g", "h", "i"] {
        let mut dd = Dd::new("t55", "22 22:50").await;
        let mut b = dd.c().await;
        let sent: usize = match row {
            "c" => {
                dd.pc.types("22 23:01", "22 23:20");
                dd.to("22 23:10").await;
                assert_eq!(dd.status().await, "paused input 27000");
                1
            }
            "e" => {
                dd.to("22 23:07").await;
                assert_eq!(dd.tf.keys(), ALL[..4]);
                4
            }
            "f" => {
                dd.tf.always(A::Status(503));
                dd.to("22 23:00:10").await;
                dd.tf.sent().len()
            }
            "g" => {
                held_at(&dd, "build", "22 23:09:59").await;
                5
            }
            _ => {
                dd.to("22 23:01").await;
                assert_eq!(dd.tf.in_flight(), 1);
                1
            }
        };
        if row == "h" {
            let one = dd.a.ask("dream.stop", json!({})).await;
            let two = b.ask("dream.stop", json!({})).await;
            assert_eq!(result(dd.a.answer(one).await), json!({}));
            assert_eq!(result(b.answer(two).await), json!({}));
        } else {
            stop(&mut dd).await;
        }
        assert_eq!(stops(&dd), usize::from(row != "g"), "{row}");
        drop(b);
        if row == "i" {
            let len = dd.tf.all().len();
            let off = dd.killed().await;
            off.tf.cut_at(len);
            dd = off.start(&again()).await;
        }
        dd.script.release();
        dd.tf.always(A::Good(120));
        dd.to("23 09:00").await;
        assert_eq!(dd.tf.sent().len(), sent, "{row}: {:?}", dd.tf.sent());
        let runs = listed(&mut dd).await;
        assert_eq!((runs.len(), dd.runs().len()), (1, 1), "{row}: {runs:?}");
        assert_eq!(runs[0]["end"], "applied", "{row}");
        let want = (row != "g").then_some(true);
        assert_eq!(runs[0]["stopped"].as_bool(), want, "{row}");
        if row != "f" && row != "i" {
            let (input, output) = (runs[0]["input"].as_u64(), runs[0]["output"].as_u64());
            let cost = dd.tf.cost(N22);
            assert_eq!(input.zip(output).map(|(i, o)| i + o), Some(cost), "{row}");
        }
        if row == "d" {
            assert!(stored(&dd).contains("\"r1\""), "the answer is stored");
        }
        let now = settings(&mut dd.a).await;
        assert_eq!(
            (&now["enabled"], &now["ask"]),
            (&json!(true), &json!(false))
        );
        assert_eq!(dd.now().await, "started", "{row}: {}", stored(&dd));
        dd.to("23 11:00").await;
        let keys = dd.tf.keys();
        let runs = listed(&mut dd).await;
        assert_eq!(keys[sent..], ALL, "{row}: {keys:?} {runs:?}");
        assert_eq!(runs.len(), 2, "{row}");
        assert!(runs[1].get("stopped").is_none(), "{row}: {runs:?}");
        dd.to("23 21:59").await;
        assert_eq!(dd.runs().len(), 2, "{row}: none by itself before 22:00");
        dd.to("23 23:30").await;
        assert_eq!(dd.runs().len(), 3, "{row}: the next night");
        dd.stop().await;
    }
}

/// T-D10a-55's end: with nothing left of the night, and while the stopped run still works.
#[tokio::test(flavor = "multi_thread")]
async fn t55_dream_now_after_it() {
    let mut dd = Dd::new("t55n", "22 22:50").await;
    dd.to("22 23:01").await;
    stop(&mut dd).await;
    held_at(&dd, "build", "22 23:01:59").await;
    assert_eq!(dd.now().await, "alreadyRunning");
    dd.script.release();
    dd.to("22 23:30").await;
    assert_eq!(dd.tf.keys(), ["r1"], "no request follows");
    set(&mut dd, json!({ "nightlyTokens": 27_000 })).await;
    assert_eq!(dd.now().await, "capUsed");
    dd.stop().await;

    let mut dd = Dd::new("t55p", "22 22:50").await;
    dd.pc.types("22 23:01", "22 23:20");
    dd.to("22 23:10").await;
    stop(&mut dd).await;
    let said = dd.now().await;
    dd.to("23 09:00").await;
    if said == "started" {
        assert_eq!(dd.tf.keys(), ALL, "the wish carries the paused run on");
    }
    assert_ne!(said, "off");
    dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t80_a_stop_and_dream_now() {
    for row in ["a", "b", "c", "d", "e", "restart"] {
        let mut dd = Dd::n21_done("t80", &How::default()).await;
        dd.pc.types("22 14:00", "22 22:40");
        // Each run that must be there after N21's, with whether it was stopped.
        let want: &[bool] = match row {
            "a" => {
                dd.to("22 15:00").await;
                assert_eq!(dd.now().await, "started");
                dd.to("22 15:01").await;
                assert_eq!(dd.tf.in_flight(), 1);
                stop(&mut dd).await;
                dd.to("22 21:00").await;
                assert_eq!(dd.tf.keys(), ["r1"], "a");
                &[true]
            }
            "b" | "d" | "restart" => {
                dd.to("22 22:30").await;
                stop(&mut dd).await;
                dd.to("22 22:30:01").await;
                assert_eq!(dd.now().await, "started", "{row}");
                dd.to("22 22:31").await;
                if row == "d" {
                    stop(&mut dd).await;
                }
                if row == "restart" {
                    dd.script.hold("build");
                    stop(&mut dd).await;
                    // The call in flight is answered first.
                    dd.fc.advance(Duration::from_mins(3));
                    until("the last step", || dd.script.is_held()).await;
                    let len = dd.tf.all().len();
                    let off = dd.killed().await;
                    off.tf.cut_at(len);
                    let open = runs(&off.home.lab.home).pop().expect("a run");
                    assert!(open["ended"].is_null(), "{open}");
                    dd = off.start(&again()).await;
                }
                dd.to("23 21:59").await;
                let keys = if row == "b" { &ALL[..] } else { &ALL[..1] };
                assert_eq!(dd.tf.keys(), keys, "{row}");
                if row == "b" { &[false] } else { &[true] }
            }
            "c" => {
                dd.to("22 22:51").await;
                assert_eq!(dd.tf.in_flight(), 1, "c");
                stop(&mut dd).await;
                dd.to("22 23:30").await;
                assert_eq!(dd.now().await, "started", "c");
                dd.to("23 21:59").await;
                assert_eq!(dd.tf.keys()[1..], ALL, "c");
                &[true, false]
            }
            _ => {
                dd.to("22 23:30").await;
                assert_eq!(dd.tf.keys(), ALL, "e");
                let before = pushes(&mut dd.a).await;
                stop(&mut dd).await;
                assert_eq!((pushes(&mut dd.a).await, stops(&dd)), (before, 0), "e");
                dd.to("23 21:59").await;
                &[false]
            }
        };
        let runs = listed(&mut dd).await;
        let got: Vec<bool> = runs[1..]
            .iter()
            .map(|run| run["stopped"].as_bool().unwrap_or_default())
            .collect();
        assert_eq!(got, want, "{row}: {runs:?}");
        assert!(runs.iter().all(|run| run["stopped"] != false), "{runs:?}");
        dd.stop().await;
    }
}
