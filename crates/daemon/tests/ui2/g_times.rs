//! Stored times (TM): the daemon halves of U2-53, 56 to 58, and U2-95.

use std::io::Write as _;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_store::rfc3339_utc;

use crate::w::*;

/// Now as a stored time.
fn now() -> String {
    format!("{}Z", &rfc3339_utc(SystemTime::now())[..19])
}

#[track_caller]
fn in_form(at: &str) {
    let form: String = at
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect();
    assert_eq!(form, "0000-00-00T00:00:00Z", "{at}");
}

/// TM1 over a chat's records: every line but a `textDelta` has a time of the right form, from `from` to now, and `v` and `seq` are as before.
#[track_caller]
fn timed(records: &[Value], from: &str) {
    let to = now();
    for (i, r) in records.iter().enumerate() {
        assert_eq!(r["v"], 1, "{r}");
        assert_eq!(r["seq"], json!(i + 1), "{r}");
        if r["type"] == "textDelta" {
            assert!(r.get("storedAt").is_none(), "{r}");
            continue;
        }
        let at = r["storedAt"].as_str();
        let at = at.unwrap_or_else(|| panic!("no storedAt: {r}"));
        in_form(at);
        assert!(from <= at && at <= to.as_str(), "{from} {at} {to}");
    }
}

/// The (seq, storedAt) pairs of records, `chat.event` params or `chat.get` entries; never null, and never inside the event.
#[track_caller]
fn times(entries: &[Value]) -> Vec<(u64, Option<String>)> {
    entries
        .iter()
        .map(|e| {
            assert!(e["event"].get("storedAt").is_none(), "{e}");
            let at = e.get("storedAt").map(|at| {
                let at = at.as_str();
                at.unwrap_or_else(|| panic!("storedAt: {e}")).to_owned()
            });
            (e["seq"].as_u64().expect("seq"), at)
        })
        .collect()
}

/// Every event `c` gets for the chat up to record `last`: the whole params.
async fn heard(c: &mut Client, chat: &Chat, last: usize) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    while out.last().is_none_or(|n| n["seq"] != last) {
        let n = c.chat_event(&chat.id, Duration::from_secs(30)).await;
        out.push(n.unwrap_or_else(|| panic!("no event {last}: {out:#?}")));
    }
    out
}

/// U2-53, 58: every kind of record a chat can store here has its time, one that start-up repair writes too; the task's records, the log and the chat's meta gain none.
#[tokio::test]
async fn u53_u58_every_stored_event_and_only_there() {
    let from = now();
    let g = G::with("u53", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    unreminded(&g);
    let chat = g.chat(&mut c).await;
    g.to_card(&mut c, &chat, cfg(vec![fail("lint")], vec![]))
        .await;
    g.answer_card(&mut c, &chat, "keepWorking").await;
    g.mode(&mut c, &chat, "acceptEdits").await;
    g.d.tt.push_all([
        calls(&[call("read_file", &json!({}))]),
        quick_503(),
        say("ok"),
    ]);
    g.go(&mut c, &chat).await;
    idle(&mut c, &chat.id).await;
    let r = sent(&mut c, "task.discard", &json!({ "chatId": chat.id })).await;
    assert!(r.get("result").is_some(), "{r}");
    g.set(&mut c, &chat, &cfg(vec![pass("unit")], vec![])).await;
    g.task(&mut c, &chat, []).await;
    g.settled(&chat).await;
    let hold = gate();
    let held = say("never").with_step(1, Step::Gate(hold));
    g.begin(&mut c, &chat, vec![held]).await;
    let shown = || {
        let records = g.d.messages(&chat.id);
        records
            .iter()
            .any(|r| r["type"] == "messageStarted" && r["seq"].as_u64() > done(&records))
    };
    eventually("the third task's first words", shown).await;
    let before = g.d.messages(&chat.id).len();
    drop(c);
    let g = g.crash("u53").await;
    let records = g.d.messages(&chat.id);
    assert!(records.len() > before, "repair wrote its records");
    timed(&records, &from);
    for kind in [
        "userMessage",
        "taskState",
        "toolCall",
        "toolResult",
        "messageEnded",
        "layer1Reask",
        "gateStarted",
        "gateFinished",
        "gateCard",
        "gateCardAnswered",
        "modeChanged",
        "taskDiscarded",
        "taskFinished",
        "textDelta",
    ] {
        assert!(records.iter().any(|r| r["type"] == kind), "no {kind}");
    }

    for r in g.d.tasks(&chat.id).iter().chain(&g.d.log(&chat.id)) {
        assert!(!r.to_string().contains("\"storedAt\""), "{r}");
    }
    let meta = g.d.meta(&chat.id).to_string();
    assert!(!meta.contains("\"storedAt\""), "{meta}");
}

/// The last closed task's `seq`.
fn done(records: &[Value]) -> Option<u64> {
    let last = records.iter().rfind(|r| r["type"] == "taskFinished");
    last.and_then(|r| r["seq"].as_u64())
}

/// U2-56: an event's time is beside its `seq`, never in it, and the same live, on a second connection, on a replay, in `chat.get` and on disk; an older event has none.
#[tokio::test]
async fn u56_on_the_wire() {
    let g = G::new("u56");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let mut other = g.d.client().await;
    let p = json!({ "chatId": chat.id, "afterSeq": 0 });
    for conn in [&mut c, &mut other] {
        let r = conn.call("chat.subscribe", p.clone()).await;
        assert!(r.get("result").is_some(), "{r}");
    }
    g.mode(&mut c, &chat, "acceptEdits").await;
    let slow = say("two words").with_step(1, Step::Wait(Duration::from_millis(1_200)));
    let edit = calls(&[ed("src/a.txt", "a2", "A2")]);
    g.begin(&mut c, &chat, vec![edit, slow, fin("done")]).await;
    eventually_within(60, "the task closes", || {
        !recs(&g.d, &chat.id, "taskFinished").is_empty()
            || g.d
                .messages(&chat.id)
                .iter()
                .any(|r| r["state"] == "waiting")
    })
    .await;
    still(&g, &[&chat]).await;
    let records = g.d.messages(&chat.id);
    let stored = times(&records);
    assert!(stored.iter().any(|(_, at)| at.is_none()), "a textDelta");
    let mut kinds: Vec<&String> = stored.iter().filter_map(|(_, at)| at.as_ref()).collect();
    kinds.dedup();
    assert!(kinds.len() > 1, "the run took over a second: {stored:?}");

    assert_eq!(times(&heard(&mut c, &chat, records.len()).await), stored);
    assert_eq!(
        times(&heard(&mut other, &chat, records.len()).await),
        stored
    );
    assert_eq!(times(&replayed(&g, &chat).await), stored, "a replay");
    let got = get(&mut c, &chat.id).await;
    let events = got["events"].as_array().expect("events");
    assert_eq!(times(events), stored, "chat.get");

    drop((c, other));
    let g = g.restart(|home| aged(home, &chat.id)).await;
    let mut c = g.d.client().await;
    let old: Vec<_> = stored.iter().map(|(seq, _)| (*seq, None)).collect();
    assert_eq!(times(&replayed(&g, &chat).await)[..old.len()], old);
    let got = get(&mut c, &chat.id).await;
    let events = got["events"].as_array().expect("events");
    assert_eq!(times(events)[..old.len()], old);
}

/// U2-57: a chat from before goes on: its old lines stay byte for byte, a last line torn inside its time is cut, new lines have times, and the chat's title and last activity are as they were.
#[tokio::test]
async fn u57_an_old_chat_goes_on() {
    let g = G::new("u57");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.task(&mut c, &chat, []).await;
    g.settled(&chat).await;
    idle(&mut c, &chat.id).await;
    drop(c);
    let file = |home: &std::path::Path| home.join("chats").join(&chat.id).join("messages.jsonl");
    let (mut old, mut was) = (Vec::new(), Value::Null);
    let g = g
        .restart(|home| {
            aged(home, &chat.id);
            let meta = file(home).with_file_name("meta.json");
            let meta = std::fs::read(meta).expect("meta.json");
            was = serde_json::from_slice(&meta).expect("json");
            was["lastSeq"] = json!(jsonl(&file(home)).len());
            old = std::fs::read(file(home)).expect("the records");
            let next = jsonl(&file(home)).len() + 1;
            let torn = format!("{{\"v\":1,\"seq\":{next},\"storedAt\":\"2026-12-2");
            let open = std::fs::OpenOptions::new().append(true).open(file(home));
            open.expect("open")
                .write_all(torn.as_bytes())
                .expect("torn");
        })
        .await;
    let mut c = g.d.client().await;
    let is = info(&mut c, &chat.id).await;
    for key in ["title", "lastActivityAt", "lastSeq"] {
        assert_eq!(is[key], was[key], "{key}");
    }
    let from = now();
    g.d.tt.push(say("hello"));
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
    let bytes = std::fs::read(file(g.d.home())).expect("the records");
    assert!(bytes.starts_with(&old), "an old line changed");
    let records = g.d.messages(&chat.id);
    let first = String::from_utf8_lossy(&old).lines().count();
    for (i, r) in records.iter().enumerate() {
        assert_eq!(r["seq"], json!(i + 1), "{r}");
        let timed = i >= first && r["type"] != "textDelta";
        assert_eq!(r["storedAt"].is_string(), timed, "{r}");
        if timed {
            assert!(word(&r["storedAt"]) >= from, "{r}");
        }
    }
    let seen = times(&replayed(&g, &chat).await);
    assert_eq!(seen, times(&records));
}

async fn queue(c: &mut Client, chat: &Chat, text: &str) {
    let p = json!({ "chatId": chat.id, "spans": typed(text) });
    let r = c.call("chat.queue", p).await;
    assert!(r.get("result").is_some(), "chat.queue: {r}");
}

/// The queued messages as stored once delivered: (text, time).
fn delivered(g: &G, chat: &Chat) -> Vec<(String, String)> {
    recs(&g.d, &chat.id, "userMessage")
        .iter()
        .filter(|r| r["queueId"].is_string())
        .map(|r| (word(&r["spans"][0]["text"]), word(&r["storedAt"])))
        .collect()
}

/// The queue's file, which has the messages and no time of theirs under TM's name.
#[track_caller]
fn waiting(g: &G, chat: &Chat, n: usize) {
    let path = g.d.chat_dir(&chat.id).join("queue.json");
    let text = std::fs::read_to_string(path).expect("queue.json");
    assert!(!text.contains("storedAt"), "{text}");
    let file: Value = serde_json::from_str(&text).expect("json");
    let pending = file["pending"].as_array().expect("pending");
    assert_eq!(pending.len(), n, "{text}");
}

const PAUSE: Duration = Duration::from_millis(2_100);

/// U2-95: a queued message's time is when it was delivered, not when it was queued, live and stored, at a run's boundary and after a restart.
#[tokio::test]
async fn u95_a_queued_message() {
    let g = G::new("u95");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let hold = gate();
    let read = calls(&[rd("src/a.txt")]).with_step(0, Step::Gate(hold.clone()));
    g.begin(&mut c, &chat, vec![read, say("ok")]).await;
    let asked = |n: usize| g.d.tt.model_requests().len() == n;
    eventually("the held request", || asked(1)).await;
    queue(&mut c, &chat, "one").await;
    queue(&mut c, &chat, "two").await;
    waiting(&g, &chat, 2);
    tokio::time::sleep(PAUSE).await;
    let from = now();
    hold.add_permits(1);
    let live = g.rest(&mut c, &chat).await;
    let got = delivered(&g, &chat);
    assert_eq!(got.len(), 2, "{live:#?}");
    for ((text, at), want) in got.iter().zip(["one", "two"]) {
        assert_eq!(text, want);
        assert!(*at >= from, "{text} at {at}, delivered from {from}");
    }
    let stored = times(&g.d.messages(&chat.id));
    assert_eq!(times(&replayed(&g, &chat).await), stored);

    let chat = g.chat(&mut c).await;
    let before = g.d.tt.model_requests().len();
    let read = calls(&[rd("src/a.txt")]).with_step(0, Step::Gate(gate()));
    g.begin(&mut c, &chat, vec![read]).await;
    eventually("the held request", || asked(before + 1)).await;
    queue(&mut c, &chat, "later").await;
    waiting(&g, &chat, 1);
    let image = crash_image(&g.d, "u95");
    tokio::time::sleep(PAUSE).await;
    let from = now();
    let d = start_image(&g.w, image, &g.d, &Opts::default());
    d.tt.push_all([calls(&[rd("src/a.txt")]), say("ok"), say("ok")]);
    let mut c = d.client().await;
    let later = || {
        let sent = recs(&d, &chat.id, "userMessage");
        sent.iter().find(|r| r["queueId"].is_string()).cloned()
    };
    eventually_within(60, "the message is delivered", || later().is_some()).await;
    let record = later().expect("the message");
    assert!(word(&record["storedAt"]) >= from, "{record} from {from}");
    let got = get(&mut c, &chat.id).await;
    let events = got["events"].as_array().expect("events");
    let entry = events.iter().find(|e| e["seq"] == record["seq"]);
    assert_eq!(entry.expect("the event")["storedAt"], record["storedAt"]);
    drop(c);
    let _ = d.daemon.stop().await.expect("stop");
}
