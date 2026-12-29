//! What waits for the repair at the start, and when the daemon starts, carries on and tries a run again (T-D6-01, 02, 07, 11, 12, 16, 28, 59 and 61).

use std::time::Duration;

use serde_json::{Value, json};

use crate::fc::at;
use crate::h::{junction, put};
use crate::h24::{answer, clone_of, one};
use crate::lab::Home;
use crate::nodes::PA;
use crate::script::End;
use crate::support::{cut_off, gate};
use crate::tf::A;
use crate::w::*;

/// A memory write of the user's: K3, which the fixture pinned, is let go.
fn pin(dd: &Dd, id: &str) -> Value {
    json!({
        "scope": { "kind": "project", "projectId": PA }, "id": id, "pinned": false,
        "base": dd.lab().live().to_string(),
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn t01_nothing_waits_for_the_repair_but_memory_and_dreams() {
    let home = Home::begun("t01");
    home.decide(false);
    let off = Off::on(home, "23 04:00");
    off.pc.types("23 03:00", "23 12:00");
    let closed = off.seam.gate("append ledger.jsonl");
    let how = How {
        waits: false,
        ..How::default()
    };
    let mut dd = off.start(&how).await;
    closed.wait();
    let base = dd.lab().live();
    let task = dd.task().await;
    let r = dd.a.on("chat.get", &task.chat).await;
    assert!(r.get("result").is_some(), "{r}");
    dd.end(task).await;
    let gone = dd.chat().await;
    let r = dd.a.on("chat.delete", &gone).await;
    assert!(r.get("result").is_some(), "{r}");
    let (mut b, mut c) = (dd.c().await, dd.c().await);
    let write = b.ask("memory.pin", pin(&dd, crate::lab::K3)).await;
    let wish = c.ask("dream.now", json!({})).await;
    dd.fc.advance(Duration::from_mins(5));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!((b.has(write), c.has(wish)), (None, None));
    assert_eq!(dd.lab().live(), base, "no write overtook the repair");
    let log = dd.seam.take();
    assert!(!log.iter().any(|line| line.starts_with("appended ledger")));
    assert_eq!(dd.tf.all().len(), 0);
    closed.open();
    let r = b.answer(write).await;
    assert!(r.get("result").is_some(), "{r}");
    assert_ne!(dd.lab().live(), base);
    assert_eq!(said(&c.answer(wish).await), "started");
    let log = dd.seam.take();
    let first = |what: &str| log.iter().position(|line| line.starts_with(what));
    let applied = first("appended ledger.jsonl").expect("the repair");
    let written = first("memory ").expect("the write");
    assert!(applied < written, "{log:?}");
    dd.settle().await;
    dd.to("23 04:16").await;
    assert_eq!(dd.tf.sent()[0], "r1 23 04:05:00");
    assert_eq!((dd.tf.sent().len(), dd.script.built()), (5, 1));
    let whole = dd.off().home.text("ledger.jsonl");
    let runs = whole.lines().collect::<std::collections::HashSet<_>>();
    assert_eq!(runs.len(), whole.lines().count(), "nothing happened twice");
    dd.stop().await;
}

type Damage = fn(&Home);

#[tokio::test(flavor = "multi_thread")]
async fn t02_a_failed_repair_stops_dreams_and_nothing_else() {
    let ledger: Damage = |home| {
        let text = home.text("ledger.jsonl");
        let mut lines: Vec<&str> = text.lines().collect();
        lines[0] = "{bad";
        home.write("ledger.jsonl", lines.join("\n") + "\n");
    };
    let newer: Damage = |home| {
        let text = home.text("runs/R/meta.json");
        assert!(text.contains("\"v\":1"), "{text}");
        home.write("runs/R/meta.json", text.replace("\"v\":1", "\"v\":2"));
    };
    let link: Damage = |home| {
        let candidates = home.d().join("candidates");
        std::fs::rename(&candidates, home.lab.dir.join("moved")).expect("the folder");
        junction(&candidates, &home.lab.dir.join("moved"));
    };
    for (what, damage) in [("ledger", ledger), ("newer", newer), ("link", link)] {
        let home = Home::begun("t02");
        let good = home.snap();
        damage(&home);
        let off = Off::on(home, "22 21:00");
        let before = off.runs();
        let mut dd = off.start(&awake()).await;
        dd.to("23 12:00").await;
        assert_eq!(dd.tf.all().len(), 0, "{what}");
        assert_eq!(dd.runs(), before, "{what}: no new run");
        assert_eq!(dd.now().await, "dreamStateUnavailable", "{what}");
        assert_eq!(dd.pc.log(), [""; 0], "{what}: PW");
        let task = dd.task().await;
        dd.end(task).await;
        let write = pin(&dd, crate::lab::K3);
        let r = dd.a.call("memory.pin", write).await;
        assert!(r.get("result").is_some(), "{what}: {r}");
        // Only a chat that held something has to be cleaned after.
        let task = dd.task().await;
        let gone = task.chat.clone();
        dd.end(task).await;
        let r = dd.a.on("chat.delete", &gone).await;
        assert!(r.get("result").is_some(), "{what}: {r}");
        let home = &dd.off().home;
        if what == "link" {
            std::fs::remove_dir(home.d().join("candidates")).expect("the junction");
            let moved = home.lab.dir.join("moved");
            std::fs::rename(moved, home.d().join("candidates")).expect("the folder");
        }
        for (name, (_, bytes)) in &good {
            let path = home.d().join(name);
            if !path.is_dir() {
                put(&path, bytes);
            }
        }
        // The chat deleted meanwhile is cleaned first, within ten minutes (V2.5 D10a CD4).
        assert_eq!(dd.now().await, "purgeWaiting", "{what}");
        dd.to("23 12:11").await;
        assert_eq!(dd.now().await, "started", "{what}: with no restart");
        dd.to("23 12:26").await;
        assert_eq!(dd.script.built(), 1, "{what}: {:?}", dd.script.log());
        dd.stop().await;
    }
}

/// T-D6-07 a, b and c: any chat at work counts, until the last one ends (X4).
#[tokio::test(flavor = "multi_thread")]
async fn t07_two_chats_at_work() {
    let mut dd = Dd::new("t07", "22 22:00").await;
    let (one, two) = (dd.task().await, dd.task().await);
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "waiting task 0");
    dd.end(one).await;
    dd.to("22 23:00").await;
    assert_eq!(dd.status().await, "waiting task 0", "the other still works");
    dd.end(two).await;
    dd.to("22 23:09:59").await;
    assert_eq!(dd.tf.all().len(), 0);
    dd.to("22 23:11").await;
    assert_eq!(dd.tf.sent(), ["r1 22 23:10:00"]);
    dd.stop().await;
}

/// T-D6-07 d.
#[tokio::test(flavor = "multi_thread")]
async fn t07_a_queued_resume_is_a_task() {
    let mut dd = Dd::new("t07d", "22 22:00").await;
    let _cut = dd.task().await;
    let image = dd.killed().await;
    let resume = svapna_daemon_lib::ResumeGate::new();
    let how = How {
        resume: Some(resume.clone()),
        ..again()
    };
    let mut dd = image.start(&how).await;
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "waiting task 0");
    assert_eq!(dd.tf.all().len(), 0);
    let before = dd.tf.tt.model_requests().len();
    dd.tf.tt.push(cut_off("on again"));
    resume.open();
    until("the resume", || dd.tf.tt.model_requests().len() > before).await;
    until("its end", || dd.running() == 0).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    dd.to("22 22:41").await;
    assert_eq!(dd.tf.sent(), ["r1 22 22:40:00"]);
    dd.stop().await;
}

/// T-D6-07 e and h: a task that waits for the user is none, and the answer makes it one again, though nobody touched this PC.
#[tokio::test(flavor = "multi_thread")]
async fn t07_a_prompt_and_its_answer() {
    let mut dd = Dd::new("t07e", "22 22:00").await;
    let chat = dd.git_chat().await;
    clone_of(dd.d(), &chat).await.expect("a clone");
    let shell = one("run_shell", &json!({ "command": "printf hi" }));
    dd.send(&chat, shell).await;
    let asked = |dd: &Dd| {
        let events = dd.a.events(&chat).into_iter();
        events.into_iter().find(|e| e["type"] == "permissionAsked")
    };
    until("the prompt", || asked(&dd).is_some()).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let ask = asked(&dd).expect("the prompt");
    dd.to("22 22:11").await;
    assert_eq!(dd.tf.sent(), ["r1 22 22:10:00"], "the prompt is no task");
    let open = gate();
    let step = crate::support::Step::Gate(std::sync::Arc::clone(&open));
    dd.tf.tt.push(cut_off("ok").with_step(0, step));
    let before = dd.tf.tt.model_requests().len();
    let mut b = dd.d().client().await;
    let r = answer(&mut b, &chat, &ask, "allowOnce").await;
    assert!(r.get("result").is_some(), "{r}");
    until("the next turn", || dd.tf.tt.model_requests().len() > before).await;
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "paused task 27000");
    open.add_permits(1);
    until("its end", || dd.running() == 0).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    dd.to("22 22:41").await;
    assert_eq!(dd.tf.sent()[1..], ["g1 22 22:40:00"]);
    dd.stop().await;
}

/// T-D6-11: another time zone changes which night it is, and no night's tokens.
#[tokio::test(flavor = "multi_thread")]
async fn t11_the_zone_changes() {
    let mut dd = Dd::new("t11", "22 21:55").await;
    dd.to("22 23:00").await;
    assert_eq!(dd.status().await, "idle 58000");
    dd.fc.set_offset(3_600);
    dd.settle().await;
    assert_eq!(dd.status().await, "idle 0", "N21 in Berlin");
    dd.to("23 02:29").await;
    assert_eq!(dd.tf.sent().len(), 5);
    dd.to("23 02:31").await;
    assert_eq!(dd.tf.sent()[5..], ["r1 23 02:30:00"], "Tue 22:00 in Berlin");
    assert_eq!(dd.status().await, "running read 92000");
    dd.to("23 02:41").await;
    assert_eq!(dd.status().await, "idle 116000");
    dd.stop().await;
}

/// T-D6-12 c: a build that fails is tried three times a night, and no answer is paid for again.
#[tokio::test(flavor = "multi_thread")]
async fn t12_a_build_that_fails() {
    let mut dd = Dd::with("t12c", "22 21:55", &awake()).await;
    dd.script.ends(End::Fails);
    dd.to("22 22:30").await;
    let retry = "2026-12-22T17:45:00";
    let status = dd.status().await;
    assert!(
        status.starts_with(&format!("waiting retry 58000 {retry}")),
        "{status}"
    );
    assert_eq!(dd.pc.held(), 0, "PW between the tries");
    dd.to("23 22:05").await;
    let log = dd.script.log().into_iter();
    let builds: Vec<String> = log.filter(|line| line.starts_with("build ")).collect();
    let want = ["22 22:15:00", "22 23:15:00", "23 02:15:00", "23 22:00:00"];
    assert_eq!(builds, want.map(|at| format!("build {at}")));
    assert_eq!(dd.tf.requests().len(), 5);
    assert_eq!(dd.runs().len(), 1, "one run all the time");
    dd.stop().await;
}

/// T-D6-12 e: a restart forgets the failures.
#[tokio::test(flavor = "multi_thread")]
async fn t12_a_restart_counts_anew() {
    let dd = Dd::new("t12e", "22 21:55").await;
    dd.tf.always(A::Status(500));
    dd.to("22 22:20").await;
    let first = dd.tf.sent().len();
    assert!(first >= 1, "{:?}", dd.tf.sent());
    let dd = dd.restart(&again()).await;
    dd.tf.always(A::Good(120));
    dd.to("22 22:31").await;
    assert_eq!(dd.tf.sent()[first], "r1 22 22:30:00");
    dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t16_begun_on_monday_finished_on_tuesday() {
    let dd = Dd::new("t16", "21 21:55").await;
    dd.script
        .calls(&["r1", "r2", "r3"], &["g1"], &[["a1", "s1", "v1"]]);
    dd.pc.types("21 22:08", "21 22:40");
    dd.to("21 22:40").await;
    let monday = ["r1 21 22:05:00", "r2 21 22:07:00"];
    assert_eq!(dd.tf.sent(), monday);
    let mut dd = dd;
    assert_eq!(dd.status().await, "paused input 57000");
    let off = dd.stop().await;
    let away = at("22 22:30").duration_since(off.fc.wall()).expect("later");
    off.fc.advance(away);
    off.pc.types("22 22:30", "22 22:41");
    let dd = off.start(&again()).await;
    dd.to("22 23:30").await;
    assert_eq!(dd.tf.sent()[2], "r3 22 22:51:00");
    assert_eq!(dd.tf.keys(), ["r1", "r2", "r3", "g1", "a1", "s1", "v1"]);
    assert_eq!(dd.script.log().last().expect("steps"), "built 22 23:01:00");
    assert_eq!(dd.runs().len(), 1);
    dd.to("23 21:59").await;
    assert_eq!(dd.tf.sent().len(), 7, "N22 has had its run");
    let off = dd.stop().await;
    assert_eq!((off.spent(N21), off.spent(N22)), (57_000, 55_000));
}

/// T-D6-16's row: the call in flight at ten o'clock counts for the night it was sent in.
#[tokio::test(flavor = "multi_thread")]
async fn t16_at_work_at_ten() {
    let mut dd = Dd::new("t16ten", "22 21:49:50").await;
    dd.tf.script("r1", [A::Good(50)]);
    dd.to("22 22:00:30").await;
    assert_eq!(dd.tf.sent(), ["r1 22 21:59:50"]);
    dd.to("22 22:20").await;
    assert_eq!(dd.tf.sent()[1], "g1 22 22:00:40");
    assert_eq!(dd.status().await, "idle 31000");
    let off = dd.stop().await;
    assert_eq!((off.spent(N21), off.spent(N22)), (27_000, 31_000));
}

const PROGRAM: &str = r"C:\Users\A B\AppData\Local\svapna\svapna-daemon.exe";

/// T-D6-28, steps 1 and 2.
#[tokio::test(flavor = "multi_thread")]
async fn t28_a_yes_works_at_once() {
    let off = Off::new("t28", "22 20:00");
    off.pc.install(PROGRAM);
    off.pc.types("22 20:00", "22 21:00");
    off.tf.allow(false);
    let mut dd = off.start(&with("")).await;
    dd.to("22 21:00").await;
    assert_eq!(
        (dd.now().await.as_str(), dd.pc.entry()),
        ("notAnswered", None)
    );
    dd.yes();
    let file = std::fs::read_to_string(dd.off().config_file()).expect("the config");
    for line in [
        "enabled = true",
        "agreed = [\"gemini\"]",
        "agreed_at = \"2026-12-22T15:30:00",
        MODELS,
    ] {
        assert!(file.contains(line), "{line}: {file}");
    }
    assert_eq!(dd.pc.entry(), Some(format!("\"{PROGRAM}\"")));
    dd.to("22 22:03").await;
    let sent = dd.tf.sent();
    assert_eq!(sent[0], "r1 22 21:10:00");
    assert_eq!(sent[5..], ["r1 22 22:00:00", "g1 22 22:02:00"]);
    dd.no();
    assert_eq!(dd.pc.entry(), None);
    dd.to("22 23:00").await;
    assert_eq!(dd.status().await, "paused off 32000");
    assert_eq!(dd.tf.sent().len(), 7);
    dd.pc.touched("22 23:00");
    dd.yes();
    dd.to("22 23:30").await;
    assert_eq!(dd.tf.sent()[7], "a1 22 23:10:00");
    assert_eq!((dd.tf.sent().len(), dd.runs().len()), (10, 2));
    dd.stop().await;
}

/// T-D6-28 step 3: a yes that can't be stored is none.
#[tokio::test(flavor = "multi_thread")]
async fn t28_a_yes_that_cant_be_stored() {
    let off = Off::new("t28lock", "22 21:00");
    off.pc.install(PROGRAM);
    off.tf.allow(false);
    let mut dd = off.start(&with("keep_awake = false\n")).await;
    let r = dd.a.call("window.open", json!({})).await;
    assert_eq!(r["result"], json!({}));
    let locked = lock(&dd.off().config_file());
    let yes = svapna_daemon_lib::DreamChoice::Yes(vec!["gemini".to_owned()]);
    assert!(dd.d().daemon.choose(&yes).is_err());
    drop(locked);
    assert_eq!(dd.pc.writes(), [""; 0]);
    dd.to("24 12:00").await;
    assert_eq!(
        (dd.status().await.as_str(), dd.tf.all().len()),
        ("idle 0", 0)
    );
    assert_eq!(dd.now().await, "notAnswered");
    dd.stop().await;
}

/// T-D6-28 step 4, and T-D6-61 u: the night of the yes, also after a restart.
#[tokio::test(flavor = "multi_thread")]
async fn t28_t61_the_night_of_the_yes() {
    for (yes, restart) in [("22 23:00", None), ("23 14:00", Some("23 16:00"))] {
        let off = Off::new("t61u", "22 22:50");
        off.pc.types("22 20:00", "24 06:00");
        off.tf.allow(false);
        let mut dd = off.start(&with("")).await;
        dd.a.call("window.open", json!({})).await;
        dd.to(yes).await;
        dd.yes();
        if let Some(at) = restart {
            dd.to(at).await;
            dd = dd.restart(&again()).await;
            dd.a.call("window.open", json!({})).await;
        }
        dd.to("24 04:59:59").await;
        assert_eq!(dd.tf.all().len(), 0, "{yes}");
        dd.to("24 05:01").await;
        assert_eq!(dd.tf.sent(), ["r1 24 05:00:00"], "{yes}");
        dd.stop().await;
    }
}

/// T-D6-61 y: a command's connection is no window, and a window starts it in that moment.
#[tokio::test(flavor = "multi_thread")]
async fn t61_only_a_window_counts() {
    let off = Off::new("t61y", "23 09:00");
    off.pc.types("23 08:00", "23 21:00");
    let mut dd = off.start(&How::default()).await;
    let other = dd.c().await;
    dd.to("23 12:00").await;
    assert_eq!(dd.status().await, "waiting input 0");
    drop(other);
    let r = dd.a.call("window.open", json!({})).await;
    assert_eq!(r["result"], json!({}));
    until("the run", || dd.tf.sent().len() == 1).await;
    dd.to("23 12:15").await;
    assert_eq!(dd.tf.sent()[0], "r1 23 12:00:00");
    assert_eq!(dd.script.built(), 1, "the typing pauses nothing");
    dd.stop().await;
}

/// T-D6-59 d: killed after `/dream now` took over the night's run.
#[tokio::test(flavor = "multi_thread")]
async fn t59_killed_after_the_wish() {
    let mut dd = Dd::with("t59d", "22 21:55", &awake()).await;
    dd.pc.types("22 22:08", "22 23:00");
    dd.to("22 22:08").await;
    assert_eq!(dd.now().await, "alreadyRunning");
    dd.to("22 22:10").await;
    assert_eq!(
        dd.tf.sent()[2],
        "a1 22 22:09:00",
        "the typing pauses nothing"
    );
    let mut dd = dd.killed().await.start(&again()).await;
    dd.to("22 23:09").await;
    assert_eq!(dd.status().await, "waiting input 43000");
    dd.to("22 23:30").await;
    assert_eq!(dd.tf.sent()[3], "a1 22 23:10:00");
    assert_eq!(dd.status().await, "idle 69000");
    assert_eq!(dd.runs().len(), 1);
    dd.stop().await;
}

/// A sleep that is only the jitter of two readings is none, and the wall clock alone moves no ten minutes (X6, X13).
#[tokio::test(flavor = "multi_thread")]
async fn x06_x13_jitter_and_a_changed_clock() {
    let dd = Dd::new("x06", "22 22:00").await;
    dd.to("22 22:05").await;
    dd.fc.sleep_through(Duration::from_millis(400));
    dd.to("22 22:11").await;
    assert_eq!(dd.tf.sent(), ["r1 22 22:10:00"]);
    dd.stop().await;
    let dd = Dd::new("x13", "22 22:00").await;
    dd.to("22 22:05").await;
    dd.fc.set_wall("23 01:05");
    dd.to("23 01:09:59").await;
    assert_eq!(dd.tf.all().len(), 0);
    dd.to("23 01:11").await;
    assert_eq!(dd.tf.sent(), ["r1 23 01:10:00"]);
    dd.stop().await;
}
