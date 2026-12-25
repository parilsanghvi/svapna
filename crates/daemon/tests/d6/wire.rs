//! `dream.status`, its notifications, and who may ask (T-D6-47, X2 and X14).

use serde_json::json;
use svapna_store::parse_rfc3339;

use crate::c::C;
use crate::fc::label;
use crate::h24::{Probe, World, always, clone_of, hello_frame, one, run_with};
use crate::script::End;
use crate::support::{Client, say};
use crate::w::*;

/// What a window saw, without the tokens and without the steps that are over in no time, which a slow window may miss.
fn seen(c: &C) -> Vec<String> {
    let brief = ["lateFacts", "labels", "promotions", "build"];
    let mut all: Vec<String> = Vec::new();
    for status in told(c) {
        let words: Vec<&str> = status.split(' ').collect();
        let is_number = |word: &&str| !word.starts_with(|c: char| c.is_ascii_digit());
        let words: Vec<&str> = words.into_iter().filter(is_number).collect();
        let is_brief = words.get(1).is_some_and(|step| brief.contains(step));
        let line = words.join(" ");
        if !is_brief && all.last() != Some(&line) {
            all.push(line);
        }
    }
    all
}

/// Fails unless both windows were told the same, each change once, and the last word is what `dream.status` says.
async fn assert_told(dd: &mut Dd, b: &C) {
    let status = dd.status().await;
    let last = |c: &C| told(c).last().cloned();
    until("the last status", || {
        last(&dd.a).as_ref() == Some(&status) && last(b).as_ref() == Some(&status)
    })
    .await;
    for c in [&dd.a, b] {
        let all = told(c);
        let twice = all.windows(2).find(|two| two[0] == two[1]);
        assert_eq!(twice, None, "{all:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn t47_a_night() {
    let mut dd = Dd::n21_done("t47", &How::default()).await;
    dd.to("22 21:50").await;
    assert_eq!(dd.status().await, "idle 0");
    let from = seen(&dd.a).len();
    let b = dd.c().await;
    dd.pc.touched("22 21:58");
    dd.to("22 22:01").await;
    dd.pc.plug(false);
    dd.to("22 22:02").await;
    let task = dd.task().await;
    dd.to("22 22:03").await;
    dd.end(task).await;
    dd.to("22 22:04").await;
    dd.pc.plug(true);
    dd.pc.types("22 22:17", "22 22:20");
    dd.to("22 22:29").await;
    assert_eq!(dd.status().await, "paused input 32000");
    dd.to("22 22:45").await;
    assert_eq!(dd.status().await, "idle 58000");
    let want = [
        "waiting input",
        "waiting battery",
        "waiting task",
        "waiting battery",
        "running read",
        "running group",
        "paused input",
        "running read",
        "running group",
        "running debate",
        "idle",
    ];
    assert_told(&mut dd, &b).await;
    let quick = |line: &String| line != "running read" && line != "running group";
    let slow = |lines: &[String]| -> Vec<String> {
        lines.iter().filter(|line| quick(line)).cloned().collect()
    };
    let want: Vec<String> = want.map(str::to_owned).to_vec();
    assert_eq!(slow(&seen(&dd.a)[from..]), slow(&want));
    assert_eq!(slow(&seen(&b)), slow(&want));
    assert!(seen(&b).contains(&"running read".to_owned()));
    dd.stop().await;
}

/// The rest of the night's row: a run that failed, memory on hold, and a no.
#[tokio::test(flavor = "multi_thread")]
async fn t47_retry_memory_and_off() {
    let mut dd = Dd::new("t47r", "22 21:55").await;
    let b = dd.c().await;
    dd.script.ends(End::Fails);
    dd.to("22 22:20").await;
    let r = dd.a.call("dream.status", json!({})).await;
    assert_eq!(
        (&r["result"]["cap"], &r["result"]["tokens"]),
        (&json!(150_000), &json!(58_000))
    );
    let next = r["result"]["next"].as_str().expect("the next try");
    let next = parse_rfc3339(next).expect("a time");
    assert_eq!(label(next), "22 23:15:00");
    let first = dd.status().await;
    dd.to("22 22:50").await;
    assert_eq!(dd.status().await, first, "it doesn't move");
    let live = dd.memory_held().await;
    dd.settle().await;
    assert_eq!(dd.status().await, "waiting memory 58000");
    dd.accept(live).await;
    dd.settle().await;
    assert_eq!(dd.status().await, first);
    dd.no();
    assert_eq!(dd.status().await, "idle 58000");
    assert_told(&mut dd, &b).await;
    let want = ["waiting retry", "waiting memory", "waiting retry", "idle"];
    for c in [&dd.a, &b] {
        let all = seen(c);
        let last = all
            .iter()
            .map(|line| line.split(" 2026").next().unwrap_or(line));
        let last: Vec<&str> = last.collect();
        assert_eq!(last[last.len() - 4..], want, "{all:?}");
    }
    dd.stop().await;
}

/// The row by day: the typing pauses nothing while a window is there, and the last window but one doesn't matter.
#[tokio::test(flavor = "multi_thread")]
async fn t47_by_day() {
    let off = Off::new("t47d", "23 03:50");
    off.pc.types("23 03:00", "23 22:00");
    let mut dd = off.start(&How::default()).await;
    let (mut b, mut c) = (dd.c().await, dd.c().await);
    for window in [&mut b, &mut c] {
        window.call("window.open", json!({})).await;
    }
    dd.to("23 04:50").await;
    assert_eq!(dd.status().await, "waiting input 0");
    dd.to("23 05:01").await;
    assert_eq!(dd.status().await, "running read 34000");
    let task = dd.task().await;
    dd.to("23 05:03").await;
    assert_eq!(dd.status().await, "paused task 27000");
    dd.end(task).await;
    dd.to("23 05:04").await;
    assert_eq!(dd.status().await, "running group 39000");
    dd.pc.plug(false);
    dd.to("23 05:06").await;
    assert_eq!(dd.status().await, "paused battery 32000");
    dd.pc.plug(true);
    dd.settle().await;
    drop(b);
    dd.to("23 05:09").await;
    assert_eq!(dd.status().await, "running debate 51500");
    let all = seen(&c);
    assert!(!all.contains(&"paused input".to_owned()), "{all:?}");
    dd.stop().await;
}

/// X14: a window that comes late learns the state by asking, and hears of every later change.
#[tokio::test(flavor = "multi_thread")]
async fn x14_a_late_window() {
    let mut dd = Dd::new("x14", "22 21:55").await;
    dd.to("22 22:06").await;
    let mut late = dd.c().await;
    let r = late.call("dream.status", json!({})).await;
    assert_eq!(brief(&r["result"]), "running read 34000");
    dd.to("22 22:20").await;
    assert_told(&mut dd, &late).await;
    assert_eq!(told(&late).last().expect("a status"), "idle 58000");
    dd.stop().await;
}

/// X2, and T-D6-47's unknown field.
#[tokio::test(flavor = "multi_thread")]
async fn x02_who_may_ask_and_how() {
    let mut dd = Dd::new("x02", "23 12:00").await;
    let pipe = svapna_ipc::home::pipe_name_for_home(dd.home()).expect("pipe");
    for method in ["window.open", "dream.now", "dream.status"] {
        let r = dd.a.call(method, json!({ "extra": 1 })).await;
        assert_eq!(r["error"]["code"], -32602, "{method}: {r}");
        let mut raw = Client::open(&pipe).await;
        let r = raw.try_call(method, json!({})).await;
        assert!(
            r.is_none_or(|r| r.get("error").is_some()),
            "{method} before hello"
        );
    }
    dd.to("23 12:05").await;
    assert_eq!(dd.tf.all().len(), 0);
    let chat = dd.git_chat().await;
    let mut c = dd.d().client().await;
    clone_of(dd.d(), &chat).await.expect("a clone");
    let world = World::new("d6-x02");
    let mut probes = Vec::new();
    for method in ["window.open", "dream.now", "dream.status"] {
        let frame = json!({ "jsonrpc": "2.0", "id": 2, "method": method, "params": {} });
        let probe = Probe::new(&world, dd.d(), method, &[hello_frame(), frame]);
        let shell = json!({ "command": probe.command() });
        dd.tf.tt.push(one("run_shell", &shell));
        probes.push((method, probe));
    }
    dd.tf.tt.push(say("ok"));
    run_with(dd.d(), &mut c, &chat, always("allowOnce")).await;
    for (method, probe) in &probes {
        let out = probe.output();
        assert!(out.contains("-32004"), "{method}: {out}");
        assert!(!out.contains("\"result\""), "{method}: {out}");
    }
    assert_eq!(dd.tf.all().len(), 0);
    dd.stop().await;
}
