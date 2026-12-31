//! What the cases share on top of O6's harness: what a chat waits for as the list and the notifications say it, failed runs, renames, and deletes held at a step.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::test_support::DeleteStep;
use tokio::sync::mpsc;

pub use crate::l::*;

pub const APP: &str = "src/app.rs";
pub const README: &str = "README.md";
pub const BRING: Option<&str> = Some("bringBack");
pub const FAILED: Option<&str> = Some("failedCheck");
/// A name no other text of a test holds.
pub const NAME: &str = "Zebra 7f3a quarterly";

const WAIT: Duration = Duration::from_secs(60);

/// `waitsFor`, absent and never null when there is nothing.
#[track_caller]
pub fn waits(v: &Value) -> Option<String> {
    match v.get("waitsFor") {
        None => None,
        Some(Value::String(word)) => Some(word.clone()),
        Some(other) => panic!("CE5: waitsFor is {other}: {v}"),
    }
}

/// What `chat.list` says the chat waits for.
pub async fn listed(l: &L) -> Option<String> {
    let mut c = l.g.d.client().await;
    waits(&info(&mut c, l.id()).await)
}

/// The list says `want`, now and after a restart.
pub async fn stays(l: L, want: Option<&str>, at: &str) -> L {
    assert_eq!(listed(&l).await.as_deref(), want, "{at}");
    let l = l.restart().await;
    assert_eq!(listed(&l).await.as_deref(), want, "{at}, after a restart");
    l
}

/// A window that never subscribes, and every `chat.stateChanged` it got.
pub struct Watch {
    c: Client,
    pub seen: Vec<Value>,
}

impl Watch {
    pub async fn new(d: &D) -> Self {
        Self {
            c: d.client().await,
            seen: Vec::new(),
        }
    }

    /// The next `chat.stateChanged` of `chat` that `fits`.
    pub async fn told(&mut self, chat: &str, at: &str, fits: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + WAIT;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let Some(n) = self.c.next_note(left).await else {
                panic!("{at}: never told: {:#?}", self.seen);
            };
            if n["method"] != "chat.stateChanged" {
                continue;
            }
            let p = n["params"].clone();
            self.seen.push(p.clone());
            if p["chatId"] == chat && fits(&p) {
                return p;
            }
        }
    }

    /// The first change after record `seq` that isn't about a run at work and says `want`.
    pub async fn says(&mut self, l: &L, seq: u64, want: Option<&str>, at: &str) {
        self.told(l.id(), at, |p| {
            p["state"] != "running"
                && p["lastSeq"].as_u64() > Some(seq)
                && waits(p).as_deref() == want
        })
        .await;
    }
}

/// Makes the project's check fail from now on.
pub fn break_check(l: &L) {
    std::fs::write(l.g.mark("fail"), "").expect("fail");
}

/// A run that makes `parts`, whose `finish_task` the check fails, and which ends waiting.
pub async fn fails(l: &L, parts: &[Value]) {
    break_check(l);
    let mut turn = parts.to_vec();
    turn.push(finish("x"));
    waiting(l, vec![calls(&turn), say("it failed")]).await;
}

/// A run on `replies` that ends waiting.
pub async fn waiting(l: &L, replies: Vec<Reply>) {
    let ev = l.run(replies).await;
    assert_eq!(end_state(&ev)["state"], "waiting", "{ev:#?}");
}

pub async fn rename(c: &mut Client, chat: &str, name: &str) -> Value {
    let params = json!({ "chatId": chat, "name": name });
    c.call("chat.rename", params).await
}

/// `chat.delete` of an unused chat, as its result.
pub async fn leave(c: &mut Client, chat: &str) -> Value {
    let params = json!({ "chatId": chat, "ifUnused": true });
    let r = c.call("chat.delete", params).await;
    assert!(r.get("result").is_some(), "chat.delete: {r}");
    r["result"].clone()
}

/// `chat.list`'s chats, in its order.
pub async fn chats(c: &mut Client) -> Vec<Value> {
    let r = c.call("chat.list", json!({})).await;
    let list = r["result"]["chats"].as_array();
    list.unwrap_or_else(|| panic!("{r}")).clone()
}

/// A chat that reads the plain folder and has no copy.
pub async fn read_only(g: &G, c: &mut Client) -> String {
    let (chat, _) = new_chat(c, &g.w.plain).await;
    assert_eq!(clone_of(&g.d, &chat).await, None, "no copy");
    chat
}

/// Holds each delete of the daemon at `step` until let go.
pub struct Held {
    open: Arc<(Mutex<bool>, Condvar)>,
    reached: mpsc::UnboundedReceiver<()>,
}

impl Held {
    pub fn at(g: &G, step: DeleteStep) -> Self {
        let open: Arc<(Mutex<bool>, Condvar)> = Arc::default();
        let (tx, reached) = mpsc::unbounded_channel();
        let gate = Arc::clone(&open);
        g.d.daemon.on_delete_step(Arc::new(move |_, at| {
            if at != step {
                return;
            }
            let _ = tx.send(());
            let (free, turn) = &*gate;
            let free = free.lock().unwrap_or_else(PoisonError::into_inner);
            let (free, late) = turn
                .wait_timeout_while(free, WAIT, |free| !*free)
                .unwrap_or_else(PoisonError::into_inner);
            drop(free);
            assert!(!late.timed_out(), "the delete was never let go");
        }));
        Self { open, reached }
    }

    pub async fn reached(&mut self) {
        let got = tokio::time::timeout(WAIT, self.reached.recv()).await;
        got.expect("the delete reaches the step").expect("the hook");
    }

    pub fn let_go(&self) {
        let (free, turn) = &*self.open;
        *free.lock().unwrap_or_else(PoisonError::into_inner) = true;
        turn.notify_all();
    }
}
