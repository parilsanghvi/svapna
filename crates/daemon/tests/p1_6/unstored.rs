//! A queued message that can't be stored in the middle of a run: T-430-01 to 06 of i426-repairs-tests.md.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_store::seams::{Fault, FileStep, Hooked, on_file_steps};

use crate::h6::*;

const WAIT: Duration = Duration::from_secs(60);
/// Words that only the message of this name has.
const A: &str = "first";
const B: &str = "PASTE";
const C: &str = "third";

/// A run whose first answer is held, with these messages queued behind it.
struct Q {
    d: D,
    _f: F0,
    windows: [Client; 2],
    chat: String,
    ids: Vec<String>,
    open: Arc<tokio::sync::Semaphore>,
}

fn all() -> Vec<Value> {
    vec![a(), b(), typed(C)]
}

async fn queued(label: &str, messages: &[Value]) -> Q {
    let f = F0::new(label);
    let d = start(label, &Opts::default());
    let open = gate();
    push_qa(&d, &open);
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let mut other = d.client().await;
    let _ = subscribe(&mut other, &chat, 0).await;
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let mut ids = Vec::new();
    for spans in messages {
        ids.push(qid(&queue(&mut c, &chat, spans.clone()).await, false));
    }
    Q {
        d,
        _f: f,
        windows: [c, other],
        chat,
        ids,
        open,
    }
}

/// Fails the append of the user's message with these words, once its first `written` bytes are there.
fn fail(home: &Path, words: &'static str, written: fn(&[u8]) -> usize) -> Hooked {
    fail_when(home, words, written, || {})
}

fn fail_when(
    home: &Path,
    words: &'static str,
    written: fn(&[u8]) -> usize,
    mut before: impl FnMut() + Send + 'static,
) -> Hooked {
    let hook = move |_: &Path, step: FileStep<'_>| {
        let FileStep::Write(bytes) = step else {
            return None;
        };
        let line = String::from_utf8_lossy(bytes);
        if !(line.contains(r#""type":"userMessage""#) && line.contains(words)) {
            return None;
        }
        before();
        Some(Fault {
            written: written(bytes),
            error: std::io::Error::other("the disk is full"),
        })
    };
    on_file_steps(home, Box::new(hook))
}

/// The append with these words, held until the test lets it fail.
struct Held {
    reached: Arc<AtomicBool>,
    go: mpsc::Sender<()>,
    _hook: Hooked,
}

fn hold(home: &Path, words: &'static str) -> Held {
    let reached = Arc::new(AtomicBool::new(false));
    let (go, wait) = mpsc::channel();
    let seen = Arc::clone(&reached);
    let before = move || {
        seen.store(true, Ordering::SeqCst);
        let _ = wait.recv();
    };
    let hook = fail_when(home, words, |_| 0, before);
    Held {
        reached,
        go,
        _hook: hook,
    }
}

impl Held {
    async fn wait(&self) {
        until("the append", || self.reached.load(Ordering::SeqCst)).await;
    }

    fn fails(&self) {
        self.go.send(()).expect("the append waits");
    }
}

async fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !is_so() {
        assert!(Instant::now() < deadline, "never: {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Others can read the file but not change or replace it while this is held.
fn no_writes(file: &Path) -> std::fs::File {
    let mut open = std::fs::OpenOptions::new();
    let open = open.read(true).share_mode(1);
    open.open(file).expect("hold the file")
}

/// Waits until this window was told that nothing is pending and just these are returned, each with its spans.
async fn told(c: &mut Client, chat: &str, returned: &[(String, Value)]) {
    let deadline = Instant::now() + WAIT;
    let mut last = Value::Null;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(note) = c.next_note(left).await else {
            panic!("never told of {returned:?}, last {last}");
        };
        if note["method"] == "chat.queueChanged" && note["params"]["chatId"] == chat {
            last = note["params"].clone();
            if last["pending"] == json!([]) && entries(&last, "returned") == returned {
                return;
            }
        }
    }
}

fn entries(queue: &Value, list: &str) -> Vec<(String, Value)> {
    let all = queue[list].as_array().cloned().unwrap_or_default();
    all.into_iter()
        .map(|one| {
            let id = one["queueId"].as_str().expect("an id").to_owned();
            (id, one["spans"].clone())
        })
        .collect()
}

/// Waits until the run is over and the file holds nothing but these, returned.
async fn returned(d: &D, chat: &str, want: &[(String, Value)]) {
    until("the run's end", || d.daemon.running_tasks() == 0).await;
    wait_queue(d, chat, |file| {
        let file = file.cloned().unwrap_or_default();
        entries(&file, "pending").is_empty() && entries(&file, "returned") == want
    })
    .await;
}

/// What the user said in the chat, in order.
fn said(d: &D, chat: &str) -> Vec<String> {
    let all = users(&d.messages(chat)).into_iter();
    all.map(|(_, text)| text).collect()
}

fn with_ids(ids: &[String], messages: &[Value]) -> Vec<(String, Value)> {
    ids.iter().cloned().zip(messages.iter().cloned()).collect()
}

/// Takes each back, which works once.
async fn take_back(c: &mut Client, chat: &str, all: &[(String, Value)]) {
    for (id, spans) in all {
        let got = unqueue(c, chat, id).await;
        assert_eq!(got["result"]["spans"], *spans, "{got}");
        let again = unqueue(c, chat, id).await;
        assert_eq!(reason(&again), Some("notQueued"), "{again}");
    }
}

const TEXTS: [&str; 3] = [A, "second PASTE", C];

/// The chat's texts when the first `n` queued ones were stored.
fn first(n: usize) -> Vec<&'static str> {
    [&["hi"], &TEXTS[..n]].concat()
}

/// T-430-01 and 02: it comes back with those after it, both windows are told, and no later start brings one again.
#[tokio::test]
async fn t430_01_and_02_with_the_ones_after_it() {
    for (words, count, stored) in [(A, 3, 0), (B, 3, 1), (C, 3, 2), (A, 1, 0)] {
        let messages = &all()[..count];
        let mut q = queued("t430-01", messages).await;
        let hook = fail(q.d.home(), words, |_| 0);
        q.open.add_permits(1);
        let want = with_ids(&q.ids[stored..], &messages[stored..]);
        returned(&q.d, &q.chat, &want).await;
        drop(hook);
        for c in &mut q.windows {
            told(c, &q.chat, &want).await;
        }
        assert_eq!(said(&q.d, &q.chat), first(stored), "{words}");
        assert_eq!(q.d.tt.model_requests().len(), 1, "{words}: no model call");

        let mut d = q.d;
        for start in [2, 3] {
            d = restart(d, &Opts::default()).await;
            // The run that was cut off goes on once, with what was stored and nothing else.
            until("the resumed run", || d.tt.model_requests().len() == 2).await;
            settle(&d, &q.chat).await;
            returned(&d, &q.chat, &want).await;
            assert_eq!(said(&d, &q.chat), first(stored), "{words}, start {start}");
        }
        let sent = d.tt.model_requests()[1].body["contents"].to_string();
        for (n, text) in TEXTS.iter().enumerate() {
            let times = sent.matches(&format!("\"{text}\"")).count();
            assert_eq!(times, usize::from(n < stored), "{words}: {text} in {sent}");
        }
        let mut c = d.client().await;
        take_back(&mut c, &q.chat, &want).await;
        assert!(queue_file(&d, &q.chat).is_none(), "{words}");
        let _ = stop(d).await;
    }
}

/// T-430-03: a line that is on the disk after all counts as stored at the next start, and half a line doesn't.
#[tokio::test]
async fn t430_03_what_the_disk_has() {
    for (row, written, stored) in [
        ("all of it", <[u8]>::len as fn(&[u8]) -> usize, 2),
        ("half of it", |line: &[u8]| line.len() / 2, 1),
    ] {
        let q = queued("t430-03", &all()).await;
        let hook = fail(q.d.home(), B, written);
        q.open.add_permits(1);
        let want = with_ids(&q.ids, &all());
        returned(&q.d, &q.chat, &want[1..]).await;
        drop(hook);
        let d = restart(q.d, &Opts::no_resume()).await;
        repaired(&d).await;
        returned(&d, &q.chat, &want[stored..]).await;
        assert_eq!(said(&d, &q.chat), first(stored), "{row}");
        ri(&d, &q.chat);
        let _ = stop(d).await;
    }
}

/// T-430-04 a: the windows have them although the file can't be written; once taken back they are gone for good.
#[tokio::test]
async fn t430_04_no_queue_file() {
    let mut q = queued("t430-04", &all()).await;
    let hook = fail(q.d.home(), B, |_| 0);
    let lock = no_writes(&queue_path(q.d.home(), &q.chat));
    q.open.add_permits(1);
    let want = with_ids(&q.ids, &all()).split_off(1);
    for c in &mut q.windows {
        told(c, &q.chat, &want).await;
    }
    let file = queue_file(&q.d, &q.chat);
    assert_eq!(ids(file.as_ref(), "pending"), q.ids, "as it was");
    drop((lock, hook));
    take_back(&mut q.windows[1], &q.chat, &want).await;
    until("the run's end", || q.d.daemon.running_tasks() == 0).await;
    assert!(queue_file(&q.d, &q.chat).is_none());
    let d = restart(q.d, &Opts::default()).await;
    until("the resumed run", || d.tt.model_requests().len() == 2).await;
    settle(&d, &q.chat).await;
    assert_eq!(said(&d, &q.chat), first(1));
    assert!(queue_file(&d, &q.chat).is_none());
    let _ = stop(d).await;
}

/// T-430-04 b and c: cut off while the file still has all three, with and without a run that goes on.
#[tokio::test]
async fn t430_04_cut_off_then() {
    let mut q = queued("t430-04b", &all()).await;
    let hook = fail(q.d.home(), B, |_| 0);
    let lock = no_writes(&queue_path(q.d.home(), &q.chat));
    q.open.add_permits(1);
    let want = with_ids(&q.ids, &all()).split_off(1);
    told(&mut q.windows[0], &q.chat, &want).await;
    until("the run's end", || q.d.daemon.running_tasks() == 0).await;
    let homes = [true, false].map(|goes_on| (goes_on, copy_home(q.d.home())));
    drop((lock, hook));
    let _ = stop(q.d).await;
    for (goes_on, home) in homes {
        let opts = if goes_on {
            Opts::default()
        } else {
            Opts::no_resume()
        };
        let tt = Tt::default();
        tt.push(say("Done."));
        let keys = svapna_daemon_lib::provider::MemoryKeyStore::new();
        let d = start_on(home, tt, keys, canary_key(), &opts);
        repaired(&d).await;
        if goes_on {
            wait_until(&d, &q.chat, WAIT, |all| users(all).len() == 4).await;
            settle(&d, &q.chat).await;
            assert_eq!(said(&d, &q.chat), first(3));
            assert!(queue_file(&d, &q.chat).is_none());
            assert_eq!(d.tt.model_requests().len(), 1);
        } else {
            returned(&d, &q.chat, &want).await;
            assert_eq!(said(&d, &q.chat), first(1));
            assert_eq!(d.tt.model_requests().len(), 0);
        }
        let _ = stop(d).await;
    }
}

/// T-430-05 a: what is queued at that moment comes back behind them, or is the next turn when it came after the run.
#[tokio::test]
async fn t430_05_one_more_is_queued() {
    let mut q = queued("t430-05a", &all()).await;
    let held = hold(q.d.home(), B);
    q.open.add_permits(1);
    held.wait().await;
    let more = typed("fourth");
    let (answer, ()) = tokio::join!(queue(&mut q.windows[0], &q.chat, more.clone()), async {
        held.fails();
    });
    let mut want = with_ids(&q.ids, &all()).split_off(1);
    let is_delivered = answer["result"]["delivered"] == true;
    let id = qid(&answer, is_delivered);
    let mut texts = first(1);
    if is_delivered {
        texts.push("fourth");
        settle(&q.d, &q.chat).await;
    } else {
        want.push((id, more));
    }
    returned(&q.d, &q.chat, &want).await;
    assert_eq!(said(&q.d, &q.chat), texts);
    let _ = stop(q.d).await;
}

/// T-430-05 b: one that is taken back then is with the one who took it or returned, never both and never neither.
#[tokio::test]
async fn t430_05_one_is_taken_back() {
    let mut q = queued("t430-05b", &all()).await;
    let held = hold(q.d.home(), B);
    q.open.add_permits(1);
    held.wait().await;
    let (answer, ()) = tokio::join!(unqueue(&mut q.windows[0], &q.chat, &q.ids[2]), async {
        held.fails();
    });
    let mut want = with_ids(&q.ids, &all()).split_off(1);
    if answer.get("result").is_some() {
        assert_eq!(answer["result"]["spans"], typed(C), "{answer}");
        want.pop();
    } else {
        assert_eq!(reason(&answer), Some("notQueued"), "{answer}");
    }
    returned(&q.d, &q.chat, &want).await;
    assert_eq!(said(&q.d, &q.chat), first(1));
    let _ = stop(q.d).await;
}

/// T-430-05 c and d: a Stop or a Quit at that moment changes nothing about it.
#[tokio::test]
async fn t430_05_a_stop_and_a_quit() {
    for is_quit in [false, true] {
        let mut q = queued("t430-05c", &all()).await;
        let held = hold(q.d.home(), B);
        q.open.add_permits(1);
        held.wait().await;
        let want = with_ids(&q.ids, &all()).split_off(1);
        let d = if is_quit {
            let opts = Opts::no_resume();
            let (d, ()) = tokio::join!(restart(q.d, &opts), async {
                held.fails();
            });
            d
        } else {
            let (answer, ()) = tokio::join!(cancel(&mut q.windows[0], &q.chat), async {
                held.fails();
            });
            assert!(answer.get("id").is_some(), "{answer}");
            q.d
        };
        returned(&d, &q.chat, &want).await;
        assert_eq!(said(&d, &q.chat), first(1), "quit: {is_quit}");
        assert_eq!(d.tt.model_requests().len(), 1, "quit: {is_quit}");
        let _ = stop(d).await;
    }
}

/// T-430-06 a and b: with no failure, and with a file that is only locked for a moment, all are delivered in order.
#[tokio::test]
async fn t430_06_what_stays() {
    for is_locked in [false, true] {
        let q = queued("t430-06", &all()).await;
        let file =
            q.d.home()
                .join("chats")
                .join(&q.chat)
                .join("messages.jsonl");
        let lock = is_locked.then(|| no_writes(&file));
        q.open.add_permits(1);
        if let Some(lock) = lock {
            tokio::time::sleep(Duration::from_millis(300)).await;
            drop(lock);
        }
        wait_until(&q.d, &q.chat, WAIT, |all| users(all).len() == 4).await;
        settle(&q.d, &q.chat).await;
        assert_eq!(said(&q.d, &q.chat), first(3), "locked: {is_locked}");
        assert!(queue_file(&q.d, &q.chat).is_none(), "locked: {is_locked}");
        assert_eq!(q.d.tt.model_requests().len(), 2, "locked: {is_locked}");
        let _ = stop(q.d).await;
    }
}
