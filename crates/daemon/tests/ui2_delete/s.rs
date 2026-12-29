//! SEAM-DELETE-STEP: a daemon that breaks off or waits at a step of a delete, and homes changed by hand between two starts.

use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::test_support::DeleteStep;
use tokio::sync::mpsc;

pub use crate::u::*;

/// Both ways of asking for a delete.
pub const KINDS: [bool; 2] = [true, false];

pub fn asking(chat: &str, unused: bool) -> Value {
    json!({ "chatId": chat, "ifUnused": unused })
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
    open: Arc<(Mutex<bool>, Condvar)>,
    reached: mpsc::UnboundedReceiver<()>,
}

const WAIT: Duration = Duration::from_secs(60);

impl Held {
    pub fn at(l: &L, step: DeleteStep) -> Self {
        let open: Arc<(Mutex<bool>, Condvar)> = Arc::default();
        let (tx, reached) = mpsc::unbounded_channel();
        let gate = Arc::clone(&open);
        l.d.daemon.on_delete_step(Arc::new(move |_, at| {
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
            assert!(!late.timed_out(), "SEAM-DELETE-STEP was never let go");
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
