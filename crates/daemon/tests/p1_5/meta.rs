//! Chat state and lazy `meta.json` writes (P1.5-A9, M1 to M3, W14): T-P1.5-75, 76, 83.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;

/// META watcher: polls `meta.json` every 2 ms; it can miss writes, so it only proves that none happened.
struct Watcher {
    seen: Arc<Mutex<Vec<Value>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watcher {
    fn start(path: std::path::PathBuf) -> Self {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (s, st) = (Arc::clone(&seen), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            while !st.load(Ordering::SeqCst) {
                if let Ok(text) = std::fs::read_to_string(&path)
                    && let Ok(v) = serde_json::from_str::<Value>(&text)
                {
                    let mut seen = s.lock().expect("seen");
                    if seen.last() != Some(&v) {
                        seen.push(v);
                    }
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        Self {
            seen,
            stop,
            thread: Some(thread),
        }
    }

    fn take(&self) -> Vec<Value> {
        std::mem::take(&mut *self.seen.lock().expect("seen"))
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// T-P1.5-75 (M3, W14): with a still clock, `meta.json` is written at run start, after the next clock second, and at the end.
#[tokio::test]
async fn t75_meta_at_most_once_a_second() {
    let f = F0::new("p15t75");
    let clock = ManualClock::default();
    let d = start("p15t75", &Opts::clock(&clock));
    for i in 0..20 {
        d.tt.push(turn(
            &[text(&format!("t{i}")), call("list", &json!({}))],
            "STOP",
        ));
    }
    let g = gate();
    d.tt.push(
        turn(&[text("held"), call("list", &json!({}))], "STOP")
            .with_step(0, Step::Gate(Arc::clone(&g))),
    );
    for i in 0..5 {
        d.tt.push(turn(
            &[text(&format!("u{i}")), call("list", &json!({}))],
            "STOP",
        ));
    }
    d.tt.push(say("end"));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let w = Watcher::start(d.chat_dir(&chat).join("meta.json"));
    let r = d.send(&mut c, &chat, "go").await;
    assert!(r.get("result").is_some());
    let deadline = Instant::now() + Duration::from_secs(30);
    while d.tt.model_requests().len() < 21 {
        assert!(
            Instant::now() < deadline,
            "the first 20 turns did not finish"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let stored = d.messages(&chat).len();
    assert!(stored > 100, "{stored} records");
    let meta = d.meta(&chat);
    assert_eq!(meta["state"], "running", "{meta}");
    let start_seq = meta["lastSeq"].as_u64().expect("lastSeq");
    assert_eq!(
        start_seq, 2,
        "W14: the run-start write is after `taskState running`"
    );
    let seen = w.take();
    let mid: Vec<&Value> = seen.iter().filter(|m| m["state"] == "running").collect();
    assert!(
        mid.iter().all(|m| m["lastSeq"] == json!(start_seq)),
        "M3: meta.json was written mid-run with the clock still: {mid:?}"
    );
    clock.advance(Duration::from_millis(1100));
    g.add_permits(1);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let m = d.meta(&chat);
        if m["lastSeq"].as_u64().is_some_and(|s| s > start_seq) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "no meta write after a second passed"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let _ = d.collect(&mut c, &chat).await;
    settle(&d, &chat).await;
    let m = d.meta(&chat);
    assert_eq!(m["state"], "idle");
    assert_eq!(m["lastSeq"], json!(d.messages(&chat).len()));
    let late: Vec<Value> = w
        .take()
        .into_iter()
        .filter(|m| m["state"] == "running")
        .collect();
    assert!(
        late.len() <= 2,
        "M3: {} mid-run writes within about one clock second: {late:?}",
        late.len()
    );
}

/// T-P1.5-76: a stale meta is fixed from the records with nothing resumed; a Quit with nothing running writes nothing.
#[tokio::test]
async fn t76_records_are_truth_and_exit_writes_nothing() {
    let r = ref_ra("p15t76").await;
    let home = cut(&r, 16, Usage::Dropped, false);
    let meta_path = home.path.join("chats").join(&r.chat).join("meta.json");
    let mut meta: Value =
        serde_json::from_str(&std::fs::read_to_string(&meta_path).expect("m")).expect("j");
    meta["state"] = json!("interrupted");
    meta["lastSeq"] = json!(3);
    std::fs::write(&meta_path, meta.to_string()).expect("write");
    let d = start_seed(home, &r, &Opts::default());
    let mut c = d.client().await;
    let list = c.call("chat.list", json!({})).await;
    let info = &list["result"]["chats"][0];
    assert_eq!(info["state"], "idle", "{list}");
    assert_eq!(info["lastSeq"], 16);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(d.tt.requests().is_empty());
    let before = snapshot(d.home());
    let (home, _, _, _) = stop(d).await;
    assert_eq!(snapshot(&home.path), before, "M3: the daemon wrote at exit");
}

/// T-P1.5-83: `meta.state` through a chat's life (M1, M2, T2 amended).
#[tokio::test]
async fn t83_states() {
    let f = F0::new("p15t83");
    let d = start("p15t83", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    assert_eq!(d.meta(&chat)["state"], "idle");
    let g = gate();
    d.tt.push(say("x").with_step(1, Step::Gate(Arc::clone(&g))));
    let _ = d.send(&mut c, &chat, "one").await;
    // P2.2 W1: the first run start waits for the chat's workspace, which is slow under parallel load.
    wait_record(&d, &chat, "messageStarted", Duration::from_secs(120)).await;
    assert_eq!(d.meta(&chat)["state"], "running");
    g.add_permits(1);
    let _ = d.collect(&mut c, &chat).await;
    settle(&d, &chat).await;
    assert_eq!(d.meta(&chat)["state"], "idle");
    d.tt.push(say("y").with_step(1, Step::Gate(gate())));
    let r = d.send(&mut c, &chat, "two").await;
    let sent = r["result"]["seq"].as_u64().unwrap_or_else(|| panic!("{r}"));
    // Stop only once this run streams, so its gated reply is taken and not left for the next run.
    let deadline = Instant::now() + Duration::from_secs(60);
    while !d
        .messages(&chat)
        .iter()
        .any(|m| m["type"] == "textDelta" && m["seq"].as_u64() > Some(sent))
    {
        assert!(Instant::now() < deadline, "the second run never streamed");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let mut b = d.client().await;
    let r = cancel(&mut b, &chat).await;
    assert!(r.get("result").is_some(), "chat.cancel: {r}");
    let _ = d.collect(&mut c, &chat).await;
    settle(&d, &chat).await;
    assert_eq!(d.meta(&chat)["state"], "stopped");
    assert_eq!(d.tt.remaining(), 0, "a reply was left for the next run");
    d.tt.push(Reply::fixture("synthetic-429-per-day"));
    let _ = d.run(&mut c, &chat, "three").await;
    settle(&d, &chat).await;
    assert_eq!(d.meta(&chat)["state"], "stopped");
    d.tt.push(say("z"));
    let _ = d.run(&mut c, &chat, "four").await;
    settle(&d, &chat).await;
    assert_eq!(d.meta(&chat)["state"], "idle");
}
