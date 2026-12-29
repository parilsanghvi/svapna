//! Five attempts and Try again, over the pipe: T-POL1-04 and 07 to 09; 06 is in the P2.5 target.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::MemoryKeyStore;

use crate::h6::*;

const TW1: &str = "Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.";
const TRANSIENT: &str = "taskState stopped transient";

/// Five failures of one call, so it ends `transient`.
fn outage() -> Vec<Reply> {
    (0..5).map(|_| quick_503()).collect()
}

/// An answer that breaks off after these parts.
fn broken_off(parts: &[Value]) -> Reply {
    Reply::sse(&[chunk(parts, None)])
}

/// Try again on a chat whose run is over, with `replies` for the run it starts.
async fn press(d: &D, c: &mut Client, chat: &str, replies: Vec<Reply>) {
    d.tt.push_all(replies);
    let r = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert!(r["result"]["taskId"].is_string(), "chat.resume: {r}");
    settle(d, chat).await;
    assert_eq!(d.tt.remaining(), 0, "unused replies");
}

async fn say_in(d: &D, c: &mut Client, chat: &str, words: &str, replies: Vec<Reply>) {
    d.tt.push_all(replies);
    let r = d.send(c, chat, words).await;
    assert!(r.get("result").is_some(), "chat.send: {r}");
    settle(d, chat).await;
    assert_eq!(d.tt.remaining(), 0, "unused replies");
}

fn ends(d: &D, chat: &str) -> String {
    brief(d.messages(chat).last().expect("a record"))
}

/// The harness notes stored with `text`.
fn noted(d: &D, chat: &str, text: &str) -> usize {
    let notes = d.messages(chat);
    let is_it = |r: &&Value| r["type"] == "harnessNote" && r["text"] == text;
    notes.iter().filter(is_it).count()
}

/// The last request ends on `note` as the user's words, and holds it `times`.
#[track_caller]
fn asked_with(d: &D, note: &str, times: usize, row: &str) {
    let body = bodies(d).pop().expect("a request");
    assert_eq!(
        last_text(&body),
        ("user".to_owned(), note.to_owned()),
        "{row}"
    );
    let contents = body["contents"].as_array().expect("contents");
    let held = contents
        .iter()
        .filter(|x| x["parts"][0]["text"] == note)
        .count();
    assert_eq!(held, times, "{row}: {contents:#?}");
}

/// T-POL1-04 (TA2): Stop during each of the four waits ends the task while the clock stands still, and nothing more is sent.
#[tokio::test]
async fn pol1_t04_stop_during_each_wait() {
    let f = F0::new("pol1t04");
    let waits_30_s = || {
        let info =
            json!({ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "30s" });
        Reply::error(
            503,
            &json!({ "error": { "code": 503, "status": "UNAVAILABLE", "message": "overloaded",
                "details": [info] } }),
        )
    };
    for wait in 1..=4 {
        let clock = ManualClock::default();
        let d = start(&format!("pol1t04-{wait}"), &Opts::clock(&clock));
        d.tt.push_all((0..4).map(|_| waits_30_s()));
        d.tt.push(cut_off("never"));
        let mut c = d.client().await;
        let chat = d.create(&mut c, &f.repo).await;
        let r = d.send(&mut c, &chat, "hi").await;
        assert!(r.get("result").is_some(), "{r}");
        let waiting = |r: &[Value], n: usize| {
            let found = r.iter().filter(|x| x["type"] == "retrying").count();
            found == n
        };
        for n in 1..wait {
            wait_until(&d, &chat, STORE_WAIT, |r| waiting(r, n)).await;
            clock.advance(Duration::from_secs(30));
        }
        wait_until(&d, &chat, STORE_WAIT, |r| waiting(r, wait)).await;
        let said = d.messages(&chat).pop().expect("retrying");
        assert_eq!(said["attempt"], json!(wait + 1), "{said}");
        assert_eq!(said["waitSeconds"].as_f64(), Some(30.0), "{said}");
        let r = cancel(&mut c, &chat).await;
        assert_eq!(r["result"], json!({}), "{r}");
        settle(&d, &chat).await;
        let recs = d.messages(&chat);
        assert_eq!(ends(&d, &chat), "taskState stopped userStopped");
        assert_eq!(bodies(&d).len(), wait);
        clock.advance(Duration::from_hours(1));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(bodies(&d).len(), wait, "a request after the Stop");
        assert_eq!(d.messages(&chat), recs, "a record after the Stop");
        let r = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert_eq!(reason(&r), Some("notResumable"), "{r}");
    }
}

/// What happens between two presses, and whether the second one tells the agent again.
struct Between {
    row: &'static str,
    /// The replies of the first press's run, which end in a provider error.
    run: Vec<Reply>,
    is_told_again: bool,
}

/// T-POL1-07 (TN1, TN3): the note is stored again only once something follows it in what the next request holds, and no request ends on the model's words.
#[tokio::test]
async fn pol1_t07_when_the_note_is_stored_again() {
    let f = F0::new("pol1t07");
    let d = start("pol1t07", &Opts::default());
    let mut c = d.client().await;
    let list = || call("list", &json!({}));
    let then_outage = |first: Reply| [vec![first], outage()].concat();
    let row = |row, run, is_told_again| Between {
        row,
        run,
        is_told_again,
    };
    let thinking = json!({ "text": "hm", "thought": true });
    let signed = json!({ "text": "hm", "thought": true, "thoughtSignature": "U0lH" });
    let rows = [
        row("nothing", outage(), false),
        row("some text", vec![broken_off(&[text("Hel")])], true),
        row(
            "a call and its result",
            then_outage(turn(&[list()], "STOP")),
            true,
        ),
        row("a call that never ran", vec![broken_off(&[list()])], true),
        row(
            "a re-ask",
            then_outage(turn(&[call("nope", &json!({}))], "STOP")),
            true,
        ),
        row("an empty answer", vec![broken_off(&[])], false),
        row("only thinking", vec![broken_off(&[thinking])], false),
        row("signed thinking", vec![broken_off(&[signed])], true),
    ];
    for Between {
        row,
        run,
        is_told_again,
    } in rows
    {
        let chat = d.create(&mut c, &f.repo).await;
        say_in(&d, &mut c, &chat, "hi", outage()).await;
        press(&d, &mut c, &chat, run).await;
        assert_eq!(ends(&d, &chat), TRANSIENT, "{row}");
        assert_eq!(noted(&d, &chat, PE_NOTE), 1, "{row}");
        press(&d, &mut c, &chat, vec![cut_off("on it")]).await;
        let times = 1 + usize::from(is_told_again);
        assert_eq!(noted(&d, &chat, PE_NOTE), times, "{row}");
        asked_with(&d, PE_NOTE, times, row);
        d.check_all(&chat, &[]);
    }
}

/// T-POL1-07, a message of the user between two presses: the note is stored again, after it.
#[tokio::test]
async fn pol1_t07_after_a_message() {
    let f = F0::new("pol1t07m");
    let d = start("pol1t07m", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    say_in(&d, &mut c, &chat, "hi", outage()).await;
    press(&d, &mut c, &chat, outage()).await;
    say_in(&d, &mut c, &chat, "and now?", outage()).await;
    assert_eq!(noted(&d, &chat, PE_NOTE), 1);
    press(&d, &mut c, &chat, vec![cut_off("on it")]).await;
    assert_eq!(noted(&d, &chat, PE_NOTE), 2);
    asked_with(&d, PE_NOTE, 2, "a message");
    let last = bodies(&d).pop().expect("a request");
    let want = [
        format!("user text {PE_NOTE}"),
        "user text and now?".to_owned(),
        format!("user text {PE_NOTE}"),
    ];
    assert_eq!(tail(&last, 3), want);
}

/// T-POL1-07: the kind of the stop doesn't matter: the note of a Continue after a rejected key counts too.
#[tokio::test]
async fn pol1_t07_after_a_rejected_key() {
    let f = F0::new("pol1t07k");
    let d = start("pol1t07k", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let rejected = vec![Reply::fixture("synthetic-400-api-key-invalid")];
    say_in(&d, &mut c, &chat, "hi", rejected).await;
    assert_eq!(ends(&d, &chat), "taskState stopped authFailed");
    press(&d, &mut c, &chat, outage()).await;
    assert_eq!(noted(&d, &chat, PE_NOTE), 1);
    press(&d, &mut c, &chat, vec![cut_off("on it")]).await;
    assert_eq!(noted(&d, &chat, PE_NOTE), 1);
    asked_with(&d, PE_NOTE, 1, "a rejected key");
}

/// A daemon on `r` cut after `k` records, its transport holding `replies`.
fn killed_at(r: &Ref, k: usize, replies: Vec<Reply>) -> D {
    let tt = Tt::default();
    tt.push_all(replies);
    let home = cut(r, k, Usage::Dropped, false);
    start_on(
        home,
        tt,
        MemoryKeyStore::new(),
        r.key.clone(),
        &Opts::default(),
    )
}

/// An answer that stays open after its first words.
fn held() -> Reply {
    say("partial").with_step(1, Step::Gate(gate()))
}

/// Waits until the held answer's first words are stored, after the first `n` records.
async fn until_held(d: &D, chat: &str, n: usize) {
    let is_held = |r: &[Value]| {
        let last = r.last().filter(|_| r.len() > n);
        last.is_some_and(|x| x["type"] == "textDelta" && x["text"] == "partial")
    };
    wait_until(d, chat, STORE_WAIT, is_held).await;
}

/// T-POL1-07, a restart between two presses: its own note is stored, and the provider error's again after it.
#[tokio::test]
async fn pol1_t07_after_a_restart() {
    let f = F0::new("pol1t07r");
    let d = start("pol1t07r", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    say_in(&d, &mut c, &chat, "hi", outage()).await;
    let before = d.messages(&chat).len();
    d.tt.push(held());
    let r = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    until_held(&d, &chat, before).await;
    let live = snapshot_ref(d, f, &chat).await;
    let begun = ["resumed", "taskState", "harnessNote"];
    assert_eq!(rtypes(&live.records()[before..before + 3]), begun);

    let d = killed_at(&live, before + 3, outage());
    settle(&d, &chat).await;
    assert_eq!(ends(&d, &chat), TRANSIENT);
    assert_eq!(noted(&d, &chat, NOTE), 1);
    let mut c = d.client().await;
    press(&d, &mut c, &chat, vec![cut_off("on it")]).await;
    let last = bodies(&d).pop().expect("a request");
    let want = [PE_NOTE, NOTE, PE_NOTE].map(|n| format!("user text {n}"));
    assert_eq!(tail(&last, 3), want);
    assert_eq!(noted(&d, &chat, PE_NOTE), 2);
}

/// T-POL1-08 (TN2, P1.5 R2, R4): a press cut off at each point resumes by itself with the restart's note, for the presses before it are no restarts; cut off once more it waits for the user.
#[tokio::test]
async fn pol1_t08_a_press_that_is_cut_off() {
    let f = F0::new("pol1t08");
    let d = start("pol1t08", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    say_in(&d, &mut c, &chat, "hi", outage()).await;
    press(&d, &mut c, &chat, outage()).await;
    let before = d.messages(&chat).len();
    d.tt.push(held());
    let r = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    until_held(&d, &chat, before).await;
    let live = snapshot_ref(d, f, &chat).await;
    let begun = ["resumed", "taskState", "messageStarted", "textDelta"];
    assert_eq!(rtypes(&live.records()[before..]), begun, "no second note");

    for (row, k) in [
        ("resumed", before + 1),
        ("running", before + 2),
        ("the call", before + 4),
    ] {
        let d = killed_at(&live, k, vec![held()]);
        until_held(&d, &chat, k).await;
        let recs = d.messages(&chat);
        let resumed = recs.iter().rfind(|x| x["type"] == "resumed");
        let cause = &resumed.expect("resumed")["cause"];
        assert!(
            cause.is_null() || cause == "restart",
            "{row}: by itself: {cause}"
        );
        assert_eq!(noted(&d, &chat, PE_NOTE), 1, "{row}");
        assert_eq!(noted(&d, &chat, NOTE), 1, "{row}");
        asked_with(&d, NOTE, 1, row);

        let again = snapshot_ref(d, F0::new("pol1t08-again"), &chat).await;
        let d = killed_at(&again, again.records().len(), Vec::new());
        settle(&d, &chat).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(ends(&d, &chat), "taskState stopped interruptedByRestart");
        assert!(d.tt.requests().is_empty(), "{row}: it waits for the user");
        ri(&d, &chat);
        idem(d, row).await;
    }
}

/// T-POL1-09 (TW1, TN1): an answer that broke off keeps its words, and Try again puts one note after them.
#[tokio::test]
async fn pol1_t09_the_answer_broke_off() {
    let f = F0::new("pol1t09");
    let d = start("pol1t09", &Opts::default());
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    say_in(&d, &mut c, &chat, "hi", vec![broken_off(&[text("Hel")])]).await;
    assert_eq!(
        bodies(&d).len(),
        1,
        "nothing is retried after the first byte"
    );
    let stopped = briefs(&d.messages(&chat));
    assert_eq!(
        stopped[3..],
        [
            "textDelta Hel".to_owned(),
            "partEnd Hel".to_owned(),
            "messageEnded error".to_owned(),
            format!("error transient {TW1}"),
            TRANSIENT.to_owned(),
        ]
    );
    press(&d, &mut c, &chat, vec![cut_off("lo")]).await;
    let recs = d.messages(&chat);
    assert_eq!(briefs(&recs[..stopped.len()]), stopped);
    assert_eq!(noted(&d, &chat, PE_NOTE), 1);
    let last = bodies(&d).pop().expect("a request");
    assert_eq!(
        tail(&last, 2),
        ["model text Hel".to_owned(), format!("user text {PE_NOTE}")]
    );
    ri(&d, &chat);
}
