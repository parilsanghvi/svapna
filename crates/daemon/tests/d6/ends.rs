//! Quit, an update and a crash while a dream works, and that no two daemons ever share a home (T-D6-22 and 23, X11).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::lab::{Home, night_lines};
use crate::own::Gate;
use crate::script::End;
use crate::tf::A;
use crate::w::*;

const LIMIT: Duration = Duration::from_secs(5);

/// How often this trace of the only run holds such a line.
fn lines(home: &Path, trace: &str, having: &str) -> usize {
    let runs = std::fs::read_dir(home.join("dreams").join("runs"));
    let files = runs.into_iter().flatten().flatten();
    files
        .filter_map(|run| std::fs::read_to_string(run.path().join(trace)).ok())
        .map(|text| text.lines().filter(|line| line.contains(having)).count())
        .sum()
}

/// A gate that shuts once the trace has two such lines.
fn at_the_second(dd: &Dd, trace: &'static str, having: &'static str) -> Gate {
    let gate = Gate::default();
    let (shut, home) = (gate.clone(), dd.home().to_owned());
    dd.seam.on(&format!("appended runs/R/{trace}"), move || {
        if lines(&home, trace, having) == 2 {
            shut.pass();
        }
    });
    gate
}

/// Goes to where the row wants the end.
async fn reach(dd: &Dd, row: &str) {
    match row {
        "a" => dd.to("22 22:08").await,
        "d" => {
            dd.to("22 22:06").await;
            dd.tf.count_takes(60);
            dd.to("22 22:07:30").await;
        }
        "e" => {
            dd.pc.types("22 22:06", "22 22:20");
            dd.to("22 22:10").await;
        }
        "f" => {
            dd.tf.script("r2", [A::Status(503)]);
            dd.to("22 22:07:10").await;
        }
        _ => unreachable!("{row}"),
    }
}

/// The same run goes on and is applied, and no stored answer is asked for again.
async fn goes_on(what: &str, off: Off, spent: u64, r2: usize) {
    off.tf.count_takes(0);
    let mut dd = off.start(&again()).await;
    let status = dd.status().await;
    assert!(status.ends_with(&format!(" {spent}")), "{what}: {status}");
    dd.to("22 23:30").await;
    assert_eq!((dd.tf.times("r1"), dd.tf.times("r2")), (1, r2), "{what}");
    let runs = dd.runs();
    assert_eq!(runs.len(), 1, "{what}");
    assert_eq!(runs[0]["ended"]["why"], "applied", "{what}: {runs:?}");
    let cost = dd.tf.cost(N22);
    let off = dd.stop().await;
    assert!(off.spent(N22) >= cost, "{what}: {cost}");
}

async fn begin(label: &str) -> Dd {
    let dd = Dd::new(label, "22 21:55").await;
    dd.script
        .calls(&["r1", "r2"], &["g1"], &[["a1", "s1", "v1"]]);
    dd
}

#[tokio::test(flavor = "multi_thread")]
async fn t22_quit_and_update() {
    for (row, spent, r2) in [
        ("a", 63_000, 2),
        ("d", 27_000, 1),
        ("e", 27_000, 1),
        ("f", 27_000, 2),
    ] {
        for reason in ["userQuit", "replace"] {
            let what = format!("{row} {reason}");
            let mut dd = begin("t22").await;
            reach(&dd, row).await;
            assert_eq!(dd.running(), 0, "{what}: a dream is no task");
            let asked = dd.shut(reason).await;
            until("the end", || !dd.is_running()).await;
            let took = asked.elapsed();
            assert!(took < LIMIT, "{what}: {took:?}");
            assert_eq!(dd.tf.in_flight(), 0, "{what}: the connection is dropped");
            assert_eq!(dd.exits.load(Ordering::SeqCst), 0, "{what}");
            let off = dd.stop().await;
            goes_on(&what, off, spent, r2).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn t22_killed() {
    for (row, spent, r2) in [
        ("a", 63_000, 2),
        ("d", 27_000, 1),
        ("e", 27_000, 1),
        ("f", 27_000, 2),
    ] {
        let dd = begin("t22k").await;
        reach(&dd, row).await;
        goes_on(row, dd.killed().await, spent, r2).await;
    }
}

/// T-D6-22 b and c: killed after the reservation and before the request, and after the answer and before its settling.
#[tokio::test(flavor = "multi_thread")]
async fn t22_killed_between_two_lines() {
    for (row, trace, having, at) in [
        ("b", "debates.jsonl", "\"reserved\"", "22 22:06:59"),
        ("c", "observations.jsonl", "\"key\"", "22 22:08:59"),
    ] {
        let dd = begin("t22b").await;
        dd.to(at).await;
        let gate = at_the_second(&dd, trace, having);
        dd.fc.advance(Duration::from_secs(1));
        gate.wait();
        let (image, sent) = (dd.image(), dd.tf.all().len());
        gate.open();
        dd.seam.calm();
        let tf = dd.tf.clone();
        dd.drop_daemon().await;
        tf.cut_at(sent);
        goes_on(row, image, 63_000, 1).await;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stuck {
    /// In the last step of its own.
    Build,
    /// In memory's write.
    Memory,
    /// In memory's write, for ever.
    MemoryForEver,
    /// In a step that doesn't end.
    StepForEver,
}

/// Fails unless the night happened as a whole or not at all.
fn assert_whole(what: &str, off: &Off) {
    let text = off.home.text("ledger.jsonl");
    let all: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("a whole line"))
        .collect();
    let own = |line: &&Value| !matches!(line["by"].as_str(), Some("user" | "svapna"));
    let is_after = off.home.lab.live() != off.home.lab.mem.commit;
    let want = if is_after {
        night_lines("x", "y").lines().count()
    } else {
        0
    };
    assert_eq!(all.iter().filter(own).count(), want, "{what}: {text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn t23_quit_during_the_commit() {
    for stuck in [
        Stuck::Build,
        Stuck::Memory,
        Stuck::MemoryForEver,
        Stuck::StepForEver,
    ] {
        let what = format!("{stuck:?}");
        let off = Off::on(Home::seeded("t23"), "22 21:55");
        off.script.nothing();
        off.script.ends(End::Night);
        let mut dd = off.start(&How::default()).await;
        dd.to("22 22:04:59").await;
        let gate = match stuck {
            Stuck::Memory | Stuck::MemoryForEver => Some(dd.seam.gate("memory RefMoved")),
            Stuck::Build => {
                dd.script.hold("build");
                None
            }
            Stuck::StepForEver => {
                dd.script.hold("labels");
                None
            }
        };
        dd.fc.advance(Duration::from_secs(1));
        match &gate {
            Some(gate) => gate.wait(),
            None => until("the step", || dd.script.is_held()).await,
        }
        let asked = dd.shut("userQuit").await;
        let is_for_ever = matches!(stuck, Stuck::MemoryForEver | Stuck::StepForEver);
        let mut freed = None;
        let others = Arc::default();
        let second = loop {
            match dd.off().try_start(&again(), &others) {
                Ok(second) => break Some(second),
                Err(_) if dd.exits.load(Ordering::SeqCst) > 0 => break None,
                Err(error) => assert!(asked.elapsed() < LIMIT * 2, "{what}: {error}"),
            }
            if !is_for_ever && freed.is_none() && asked.elapsed() > Duration::from_secs(2) {
                freed = Some(Instant::now());
                dd.script.release();
                if let Some(gate) = &gate {
                    gate.open();
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        let took = asked.elapsed();
        if is_for_ever {
            assert!(
                second.is_none(),
                "{what}: it came before the first one's end"
            );
            assert!(
                took > Duration::from_secs(4) && took < LIMIT + Duration::from_millis(700),
                "{what}: {took:?}"
            );
            let image = dd.image();
            dd.script.release();
            if let Some(gate) = &gate {
                gate.open();
            }
            dd.drop_daemon().await;
            let dd = image.start(&again()).await;
            assert_whole(&what, dd.off());
            dd.to("22 22:20").await;
            assert_eq!(dd.runs().last().expect("a run")["ended"]["why"], "applied");
            assert_whole(&what, dd.off());
            dd.stop().await;
            continue;
        }
        assert!(freed.is_some(), "{what}: two daemons at once");
        assert!(took < LIMIT, "{what}: {took:?}");
        assert_eq!(dd.exits.load(Ordering::SeqCst), 0, "{what}");
        let second = second.expect("the next daemon");
        let _ = second.stop().await.expect("stop");
        assert_eq!(dd.script.built(), 1, "{what}: the first one's step ended");
        assert_whole(&what, dd.off());
        dd.stop().await;
    }
}

/// X11: a wish that waits for a task holds up no exit.
#[tokio::test(flavor = "multi_thread")]
async fn x11_quit_while_a_wish_waits() {
    let mut dd = Dd::n21_done("x11", &How::default()).await;
    dd.pc.types("22 14:00", "22 21:00");
    dd.to("22 15:00").await;
    let _task = dd.task().await;
    assert_eq!(dd.now().await, "started");
    let version = json!({ "semver": env!("CARGO_PKG_VERSION"), "buildId": "x" });
    let quit = json!({ "reason": "userQuit", "clientVersion": version });
    let r = dd.a.call("daemon.shutdown", quit).await;
    let asked = Instant::now();
    assert!(r.get("result").is_some(), "{r}");
    until("the end", || !dd.is_running()).await;
    assert!(asked.elapsed() < LIMIT);
    assert_eq!(dd.tf.all().len(), 0);
    dd.stop().await;
}
