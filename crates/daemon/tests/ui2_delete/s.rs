//! SEAM-DELETE-STEP: a daemon that breaks off or waits at a step of a delete, and homes changed by hand between two starts.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::test_support::DeleteStep;
use tokio::sync::mpsc;

use crate::c::C;
pub use crate::u::*;

/// Both ways of asking for a delete.
pub const KINDS: [bool; 2] = [true, false];

pub fn asking(chat: &str, unused: bool) -> Value {
    json!({ "chatId": chat, "ifUnused": unused })
}

/// The parameters of any request about the chat; `chat.delete` is one by hand.
pub fn about(method: &str, chat: &str) -> Value {
    match method {
        "chat.send" => json!({ "chatId": chat, "message": spans("hello") }),
        "chat.queue" => json!({ "chatId": chat, "spans": spans("hello") }),
        "chat.subscribe" => json!({ "chatId": chat, "afterSeq": 0 }),
        "chat.setMode" => json!({ "chatId": chat, "mode": "acceptEdits" }),
        "chat.rename" => json!({ "chatId": chat, "name": "Mine" }),
        "chat.delete" => asking(chat, false),
        _ => json!({ "chatId": chat }),
    }
}

/// A chat with a copy that no window has open.
pub async fn left_alone(l: &L, c: &mut Client) -> (String, PathBuf) {
    let (chat, clone) = copied(l, c).await;
    went_well(&on_chat(c, "chat.unsubscribe", &chat).await);
    (chat, clone)
}

/// How often this window was told that the chat is gone.
pub fn times_gone(c: &C, chat: &str) -> usize {
    let lines = c.got().into_iter();
    lines
        .filter(|n| n["method"] == "chat.deleted" && n["params"]["chatId"] == chat)
        .count()
}

/// Waits until the daemon has read everything that this window sent: its answer comes after those of every request before it that doesn't wait.
pub async fn is_read(c: &mut C) {
    went_well(&c.call("chat.list", json!({})).await);
}

/// Breaks every delete off at `step`: it does nothing more, as if the daemon had died there.
pub fn break_at(l: &L, step: DeleteStep) {
    l.d.daemon.on_delete_step(Arc::new(move |chat, at| {
        assert!(at != step, "a delete of {} broken off", chat.as_str());
    }));
}

/// Stops the daemon, lets `change` at its home, and starts another on it.
pub async fn reopen(l: L, change: impl FnOnce(&Path)) -> L {
    let L { w, d } = l;
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let _ = daemon.stop().await.expect("stop");
    change(&home.path);
    let d = crate::h24::start_on(&w, home, tt, keys, key, &Opts::default());
    L { w, d }
}

/// Holds each delete at `step` until let go.
pub struct Held {
    /// How many deletes may still go past.
    open: Arc<(Mutex<usize>, Condvar)>,
    reached: mpsc::UnboundedReceiver<()>,
}

const WAIT: Duration = Duration::from_secs(60);

impl Held {
    pub fn at(l: &L, step: DeleteStep) -> Self {
        Self::at_any(l, vec![step], None)
    }

    /// Holds each delete at each of these steps in turn.
    pub fn at_each(l: &L, steps: &[DeleteStep]) -> Self {
        Self::at_any(l, steps.to_vec(), None)
    }

    /// The same for the delete of `chat` alone, when there is one.
    pub fn of(l: &L, step: DeleteStep, chat: Option<&str>) -> Self {
        Self::at_any(l, vec![step], chat)
    }

    fn at_any(l: &L, steps: Vec<DeleteStep>, chat: Option<&str>) -> Self {
        let only = chat.map(str::to_owned);
        let open: Arc<(Mutex<usize>, Condvar)> = Arc::default();
        let (tx, reached) = mpsc::unbounded_channel();
        let gate = Arc::clone(&open);
        l.d.daemon.on_delete_step(Arc::new(move |chat, at| {
            let is_it = only.as_ref().is_none_or(|only| only == chat.as_str());
            if !steps.contains(&at) || !is_it {
                return;
            }
            let _ = tx.send(());
            let (free, turn) = &*gate;
            let free = free.lock().unwrap_or_else(PoisonError::into_inner);
            let (mut free, late) = turn
                .wait_timeout_while(free, WAIT, |free| *free == 0)
                .unwrap_or_else(PoisonError::into_inner);
            let was_let_go = !late.timed_out();
            if was_let_go && *free != usize::MAX {
                *free -= 1;
            }
            drop(free);
            assert!(was_let_go, "SEAM-DELETE-STEP was never let go");
        }));
        Self { open, reached }
    }

    pub async fn reached(&mut self) {
        let got = tokio::time::timeout(WAIT, self.reached.recv()).await;
        got.expect("the delete reaches the step").expect("the hook");
    }

    pub fn let_go(&self) {
        self.let_past(usize::MAX);
    }

    /// Lets one delete go past, and holds what comes next.
    pub fn let_one_go(&self) {
        self.let_past(1);
    }

    /// Holds the next delete again, once none is under way.
    pub fn hold_again(&mut self) {
        self.let_past(0);
        while self.reached.try_recv().is_ok() {}
    }

    fn let_past(&self, count: usize) {
        let (free, turn) = &*self.open;
        *free.lock().unwrap_or_else(PoisonError::into_inner) = count;
        turn.notify_all();
    }
}

/// A turn that edits `src/a.js`, in a chat that may, and closes its task.
pub fn work() -> Reply {
    let edit = json!({ "path": "src/a.js", "oldString": "SENT-SRC", "newString": "CHANGED" });
    turn(
        &[
            call("edit_file", &edit),
            call("finish_task", &json!({ "summary": "changed it" })),
        ],
        "STOP",
    )
}

/// Runs [`work`] in the chat and waits until its commit was brought back or held.
pub async fn works(l: &L, c: &mut Client, chat: &str) {
    went_well(&set_mode(c, chat, "acceptEdits").await);
    l.d.tt.push(work());
    went_well(&send(c, chat, "change it").await);
    until(60, "the task closes", || {
        !of(&l.d.messages(chat), "taskFinished").is_empty()
    })
    .await;
    until(60, "its commit is dealt with", || {
        l.d.messages(chat).iter().any(|r| {
            matches!(
                kind(r),
                "taskBroughtBack" | "taskBringBackHeld" | "reviewCard"
            )
        })
    })
    .await;
    idle(c, chat).await;
}

/// Commits the same change in the user's checkout, so the copy holds nothing of its own.
pub fn brought(l: &L) {
    put(&l.w.repo, "src/a.js", "// CHANGED\n");
    git(&l.w.repo, &["add", "src/a.js"]);
    let commit = ["commit", "-q", "--allow-empty", "-m", "the same change"];
    git(&l.w.repo, &commit);
}
