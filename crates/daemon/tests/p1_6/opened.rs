//! A chat opened while its queue changes shows the newest state: T-435-01, 04 and 05 of i426-repairs-tests.md.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_store::seams::{FileStep, Hooked, on_file_steps};

use crate::h6::*;
use crate::seeds::qa_ref;

const WAIT: Duration = Duration::from_secs(60);

/// The next tool result of this home, held before it is stored, and with it the chat's lock.
struct Held {
    reached: Arc<AtomicBool>,
    go: mpsc::Sender<()>,
    _hook: Hooked,
}

fn hold_result(home: &Path) -> Held {
    let reached = Arc::new(AtomicBool::new(false));
    let (go, wait) = mpsc::channel::<()>();
    let seen = Arc::clone(&reached);
    let hook = move |_: &Path, step: FileStep<'_>| {
        if let FileStep::Write(bytes) = step
            && String::from_utf8_lossy(bytes).contains(r#""type":"toolResult""#)
            && !seen.swap(true, Ordering::SeqCst)
        {
            let _ = wait.recv_timeout(WAIT);
        }
        None
    };
    Held {
        reached,
        go,
        _hook: on_file_steps(home, Box::new(hook)),
    }
}

impl Held {
    async fn wait(&self) {
        let deadline = Instant::now() + WAIT;
        while !self.reached.load(Ordering::SeqCst) {
            assert!(Instant::now() < deadline, "no tool result");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

/// An entry that has left the queue's pending list is in no later one.
fn never_older(states: &[Value]) {
    let mut left: HashSet<String> = HashSet::new();
    let mut before: Vec<String> = Vec::new();
    for state in states {
        let now = ids(Some(state), "pending");
        assert!(now.iter().all(|id| !left.contains(id)), "{states:#?}");
        left.extend(before.into_iter().filter(|id| !now.contains(id)));
        before = now;
    }
}

/// The window's last state of the queue gets to be what the file holds, and no older one came after a newer.
async fn ends_as_stored(d: &D, c: &mut Client, chat: &str, at: &str) {
    let lists = |state: Option<&Value>| (ids(state, "pending"), ids(state, "returned"));
    let deadline = Instant::now() + WAIT;
    let mut notes = Vec::new();
    loop {
        notes.extend(pull(c, Duration::from_millis(300)).await);
        let want = lists(queue_file(d, chat).as_ref());
        let states = of(&notes, "chat.queueChanged", Some(chat));
        never_older(&states);
        if !states.is_empty() && lists(states.last()) == want {
            return;
        }
        assert!(Instant::now() < deadline, "{at}: {want:?}, {states:#?}");
    }
}

/// T-435-01 a to d: the queue changes while the chat is being opened.
#[tokio::test]
async fn t435_01_while_it_is_opened() {
    for row in ["delivered", "queued", "swapped", "stopped"] {
        let f = F0::new("t435a");
        let d = start("t435a", &Opts::default());
        let open = gate();
        push_qa(&d, &open);
        d.tt.push(say("More."));
        let mut c = d.client().await;
        let chat = d.create(&mut c, &f.repo).await;
        let _ = d.send(&mut c, &chat, "hi").await;
        wait_record(&d, &chat, "messageStarted", WAIT).await;
        let first = qid(&queue(&mut c, &chat, a()).await, false);
        let mut window = d.client().await;
        let held = hold_result(d.home());
        open.add_permits(1);
        held.wait().await;
        let change = async {
            if row == "swapped" {
                let _ = unqueue(&mut c, &chat, &first).await;
            }
            if row == "queued" || row == "swapped" {
                let r = queue(&mut c, &chat, b()).await;
                assert!(r.get("result").is_some(), "{row}: {r}");
            }
            if row == "stopped" {
                let _ = cancel(&mut c, &chat).await;
            }
        };
        let release = async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            held.go.send(()).expect("the append waits");
        };
        let (r, (), ()) = tokio::join!(subscribe(&mut window, &chat, 0), change, release);
        assert!(r.get("result").is_some(), "{row}: {r}");
        // What a Stop returns is written after the run's last record.
        wait_queue(&d, &chat, |file| ids(file, "pending").is_empty()).await;
        settle(&d, &chat).await;
        ends_as_stored(&d, &mut window, &chat, row).await;
        let file = queue_file(&d, &chat);
        let is_back = ids(file.as_ref(), "returned").contains(&first);
        let is_said = users(&d.messages(&chat)).iter().any(|(id, _)| *id == first);
        if row != "swapped" {
            assert!(is_back != is_said, "{row}: {file:?}");
        }
    }
}

/// T-435-01 a to d: each change is over between the noting of the chat's state for the window and the sending of it.
#[tokio::test]
async fn t435_01_noted_then_changed() {
    for row in ["delivered", "queued", "swapped", "stopped"] {
        let f = F0::new("t435h");
        let d = start("t435h", &Opts::default());
        let open = gate();
        push_qa(&d, &open);
        let mut c = d.client().await;
        let chat = d.create(&mut c, &f.repo).await;
        let _ = d.send(&mut c, &chat, "hi").await;
        wait_record(&d, &chat, "messageStarted", WAIT).await;
        let first = qid(&queue(&mut c, &chat, a()).await, false);
        let mut window = d.client().await;
        let held = d.hold_opening();
        let change = async {
            match row {
                "delivered" => {
                    open.add_permits(1);
                    wait_queue(&d, &chat, |file| ids(file, "pending").is_empty()).await;
                }
                "stopped" => {
                    let _ = cancel(&mut c, &chat).await;
                    wait_queue(&d, &chat, |file| ids(file, "returned") == [first.clone()]).await;
                }
                _ => {
                    if row == "swapped" {
                        let back = unqueue(&mut c, &chat, &first).await;
                        assert_eq!(back["result"]["spans"], a(), "{back}");
                    }
                    let _ = qid(&queue(&mut c, &chat, b()).await, false);
                }
            }
        };
        let (r, ()) = tokio::join!(subscribe(&mut window, &chat, 0), held.during(change));
        assert!(r.get("result").is_some(), "{row}: {r}");
        ends_as_stored(&d, &mut window, &chat, row).await;
        let _ = cancel(&mut c, &chat).await;
        settle(&d, &chat).await;
    }
}

/// T-435-01 e: opened again and again while messages are queued and taken back.
#[tokio::test]
async fn t435_01_again_and_again() {
    let f = F0::new("t435e");
    let d = start("t435e", &Opts::default());
    let open = gate();
    d.tt.push(held_say(&open, "x"));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &chat, "hi").await;
    wait_record(&d, &chat, "messageStarted", WAIT).await;
    let mut window = d.client().await;
    for _ in 0..40 {
        let (r, queued) = tokio::join!(subscribe(&mut window, &chat, 0), queue(&mut c, &chat, a()));
        assert!(r.get("result").is_some(), "{r}");
        let id = qid(&queued, false);
        let (r, back) = tokio::join!(
            subscribe(&mut window, &chat, 0),
            unqueue(&mut c, &chat, &id)
        );
        assert!(r.get("result").is_some(), "{r}");
        assert_eq!(back["result"]["spans"], a(), "{back}");
    }
    let (_, queued) = tokio::join!(subscribe(&mut window, &chat, 0), queue(&mut c, &chat, b()));
    let last = qid(&queued, false);
    assert_eq!(ids(queue_file(&d, &chat).as_ref(), "pending"), [last]);
    ends_as_stored(&d, &mut window, &chat, "at the end").await;
    let _ = cancel(&mut c, &chat).await;
    settle(&d, &chat).await;
}

fn notices(states: &[Value]) -> usize {
    let all = states.iter();
    all.filter(|state| state["notice"] == "queueUnreadable")
        .count()
}

/// T-435-04: two windows open a chat with a damaged queue at once; one is told of it, once, and both have the newest state then and later.
#[tokio::test]
async fn t435_04_one_notice() {
    let (r, _, _) = qa_ref("t435n").await;
    for _ in 0..5 {
        let home = copy_home(&r.home.path);
        std::fs::write(queue_path(&home.path, &r.chat), "{ not json").expect("seed");
        let d = start_seed(home, &r, &Opts::default());
        repaired(&d).await;
        let (mut one, mut two) = (d.client().await, d.client().await);
        let _ = tokio::join!(
            subscribe(&mut one, &r.chat, 0),
            subscribe(&mut two, &r.chat, 0)
        );
        let mut told = 0;
        for window in [&mut one, &mut two] {
            let notes = pull(window, Duration::from_secs(1)).await;
            let states = of(&notes, "chat.queueChanged", Some(&r.chat));
            assert_eq!(states.len(), 1, "{states:?}");
            told += notices(&states);
        }
        assert_eq!(told, 1, "the notice goes to one window");
        let open = gate();
        d.tt.push(held_say(&open, "x"));
        let calls = |all: &[Value]| all.iter().filter(|r| r["type"] == "messageStarted").count();
        let before = calls(&d.messages(&r.chat));
        let _ = d.send(&mut one, &r.chat, "go").await;
        wait_until(&d, &r.chat, WAIT, |all| calls(all) > before).await;
        let id = qid(&queue(&mut one, &r.chat, a()).await, false);
        let _ = subscribe(&mut two, &r.chat, 0).await;
        for window in [&mut one, &mut two] {
            let notes = pull(window, Duration::from_secs(1)).await;
            let states = of(&notes, "chat.queueChanged", Some(&r.chat));
            assert_eq!(notices(&states), 0, "{states:?}");
            assert_eq!(ids(states.last(), "pending"), [id.as_str()]);
            let file = queue_file(&d, &r.chat);
            assert_eq!(ids(file.as_ref(), "pending"), [id.as_str()]);
        }
        let _ = cancel(&mut one, &r.chat).await;
        settle(&d, &r.chat).await;
        let _ = stop(d).await;
    }
}

/// T-435-05: each opening gets one state of the queue and one of the folder, whatever another chat does meanwhile, whose change arrives too.
#[tokio::test]
async fn t435_05_one_of_each() {
    let f = F0::new("t435o");
    let d = start("t435o", &Opts::default());
    let open = gate();
    d.tt.push(held_say(&open, "x"));
    let mut c = d.client().await;
    let quiet = d.create(&mut c, &f.repo).await;
    let busy = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &busy, "hi").await;
    wait_record(&d, &busy, "messageStarted", WAIT).await;
    let deadline = Instant::now() + WAIT;
    loop {
        let list = c.call("chat.list", json!({})).await;
        if !list.to_string().contains(r#""workspaceState":"preparing""#) {
            break;
        }
        assert!(Instant::now() < deadline, "{list}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut window = d.client().await;
    for turn in ["first", "again", "reconnected"] {
        if turn == "reconnected" {
            window = d.client().await;
        }
        let (r, queued) = tokio::join!(
            subscribe(&mut window, &quiet, 0),
            queue(&mut c, &busy, typed(turn))
        );
        assert!(r.get("result").is_some(), "{turn}: {r}");
        let id = qid(&queued, false);
        let notes = pull(&mut window, Duration::from_secs(1)).await;
        let states = of(&notes, "chat.queueChanged", Some(&quiet));
        assert_eq!(states.len(), 1, "{turn}: {notes:?}");
        assert_eq!(states[0]["pending"], json!([]), "{turn}");
        assert_eq!(states[0]["returned"], json!([]), "{turn}");
        let folders = of(&notes, "chat.workspace", Some(&quiet));
        assert_eq!(folders.len(), 1, "{turn}: {notes:?}");
        let other = of(&notes, "chat.queueChanged", Some(&busy));
        assert!(ids(other.last(), "pending").contains(&id), "{turn}");
    }
    let _ = cancel(&mut c, &busy).await;
    settle(&d, &busy).await;
}
