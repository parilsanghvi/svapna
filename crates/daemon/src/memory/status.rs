//! Memory's status on the wire, and the one publisher that sends it (M4 ST).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError, Weak};
use std::thread;

use svapna_memory::{MemoryRepo, StateName, UnavailableReason};
use svapna_protocol::{MemoryReason, MemoryReasonKind, MemoryState, MemoryStatus, method};
use svapna_store::Store;

use super::problems::{cut_path, wire_problems};
use super::wire::{live_out, word};
use super::{MemorySeams, MemoryStep, locked};
use crate::chats::{ChatHub, notification_line};
use crate::outbox::Outbox;

/// Who a status is for.
enum Ask {
    Everyone,
    One(Weak<Outbox>),
}

/// Asks for a status to be sent; it is read only when it is queued (ST2).
#[derive(Clone)]
pub(super) struct Publisher {
    asks: Sender<Ask>,
    gate: Arc<Gate>,
}

impl Publisher {
    pub(super) fn new() -> (Self, Asks) {
        let (asks, asked) = channel();
        let gate = Arc::new(Gate::default());
        let asked = Asks(asked, Arc::clone(&gate));
        (Self { asks, gate }, asked)
    }

    /// To every connection.
    pub(super) fn everyone(&self) {
        let _ = self.asks.send(Ask::Everyone);
    }

    /// To one new connection, already listening for the others' statuses.
    pub(super) fn one(&self, outbox: &Arc<Outbox>) {
        let _ = self.asks.send(Ask::One(Arc::downgrade(outbox)));
    }

    /// Keeps every status but `known` back until the hold is dropped, which is after the answer to the change it was taken for is queued (SV2).
    pub(super) fn hold(&self, known: MemoryStatus) -> Hold {
        let known = Arc::new(known);
        locked(&self.gate.known).push(Arc::clone(&known));
        Hold {
            publisher: self.clone(),
            known,
            wrote: false,
        }
    }
}

/// The statuses that may go out while changes are still to be answered, one for each.
#[derive(Default)]
struct Gate {
    known: Mutex<Vec<Arc<MemoryStatus>>>,
    freed: Condvar,
}

impl Gate {
    /// The status now, once every change that made it is answered; `None` once memory is closed.
    fn status(&self, source: &Source) -> Option<MemoryStatus> {
        loop {
            let now = source.now()?;
            let known = locked(&self.known);
            if known.iter().all(|known| **known == now) {
                return Some(now);
            }
            drop(
                self.freed
                    .wait(known)
                    .unwrap_or_else(PoisonError::into_inner),
            );
        }
    }
}

/// A change to memory that isn't answered yet.
pub(super) struct Hold {
    publisher: Publisher,
    known: Arc<MemoryStatus>,
    wrote: bool,
}

impl Hold {
    /// Memory moved on without a change of state, of which its listener isn't told.
    pub(super) fn wrote(&mut self) {
        self.wrote = true;
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let gate = &self.publisher.gate;
        locked(&gate.known).retain(|known| !Arc::ptr_eq(known, &self.known));
        gate.freed.notify_all();
        if self.wrote {
            self.publisher.everyone();
        }
    }
}

/// What the publisher was asked for.
pub(super) struct Asks(Receiver<Ask>, Arc<Gate>);

/// Where a status is read.
pub(super) struct Source {
    started: Arc<AtomicBool>,
    repo: Weak<MemoryRepo>,
    store: Arc<Store>,
}

impl Source {
    pub(super) fn new(
        started: &Arc<AtomicBool>,
        repo: &Arc<MemoryRepo>,
        store: &Arc<Store>,
    ) -> Self {
        Self {
            started: Arc::clone(started),
            repo: Arc::downgrade(repo),
            store: Arc::clone(store),
        }
    }

    /// The status now, `starting` until the start steps have ended; `None` once memory is closed.
    pub(super) fn now(&self) -> Option<MemoryStatus> {
        let repo = self.repo.upgrade()?;
        if !self.started.load(Ordering::SeqCst) {
            return Some(starting());
        }
        Some(wire_status(&repo.status(), &self.store))
    }
}

/// Starts the publisher, which ends when nothing can ask it any more.
pub(super) fn start(asks: Asks, source: Source, chats: Arc<ChatHub>, seams: MemorySeams) {
    thread::spawn(move || {
        while let Ok(first) = asks.0.recv() {
            seams.step(MemoryStep::Publishing);
            let asked: Vec<Ask> = std::iter::once(first).chain(asks.0.try_iter()).collect();
            let Some(status) = asks.1.status(&source) else {
                return;
            };
            let line = notification_line(method::MEMORY_STATUS, serde_json::to_value(status).ok());
            publish(&asked, &chats, &line);
        }
    });
}

fn publish(asked: &[Ask], chats: &ChatHub, line: &str) {
    let key = method::MEMORY_STATUS;
    if asked.iter().any(|ask| matches!(ask, Ask::Everyone)) {
        chats.broadcast(key, key, line);
        return;
    }
    for ask in asked {
        if let Ask::One(outbox) = ask
            && let Some(outbox) = outbox.upgrade()
        {
            let _ = outbox.push_latest(key.to_owned(), key, line.to_owned());
        }
    }
}

/// The status before the start steps end (ST1).
pub(super) fn starting() -> MemoryStatus {
    MemoryStatus {
        state: MemoryState::Starting,
        reason: None,
        commit: None,
        live: None,
        can_revert: false,
        can_acknowledge: false,
        can_start_fresh: false,
        data_folder: None,
    }
}

/// M1's status as ST1 sends it.
pub(super) fn wire_status(status: &svapna_memory::MemoryStatus, store: &Store) -> MemoryStatus {
    let held = status.state == StateName::Held;
    MemoryStatus {
        state: match status.state {
            StateName::Ok => MemoryState::Ok,
            StateName::Held => MemoryState::Held,
            StateName::Unavailable => MemoryState::Unavailable,
        },
        reason: status.reason.as_ref().map(|r| wire_reason(r, store)),
        commit: status
            .last
            .filter(|_| status.state != StateName::Unavailable)
            .map(|commit| commit.to_string()),
        live: held.then(|| live_out(status.live)),
        can_revert: held && status.last.is_some(),
        can_acknowledge: held && matches!(status.live, svapna_memory::LiveRef::At(_)),
        can_start_fresh: status.can_start_fresh,
        data_folder: status
            .can_start_fresh
            .then(|| store.root().display().to_string()),
    }
}

/// A path on disk as text, and whether that isn't all of it (ST1).
fn found_path(path: &Path) -> (String, bool) {
    let (text, cut) = cut_path(&path.to_string_lossy());
    (text, cut || path.to_str().is_none())
}

fn wire_reason(reason: &UnavailableReason, store: &Store) -> MemoryReason {
    let plain = |kind| MemoryReason {
        kind,
        check: None,
        path: None,
        found: None,
        path_cut: None,
        problems: None,
        more: None,
    };
    match reason {
        UnavailableReason::GitMissing => plain(MemoryReasonKind::GitMissing),
        UnavailableReason::GitTooOld => plain(MemoryReasonKind::GitTooOld),
        UnavailableReason::GuardFailed { check, found, .. } => {
            let path = found.as_ref().map(|f| found_path(&f.path));
            MemoryReason {
                check: word(&check.to_string()),
                found: found.as_ref().and_then(|f| word(f.what.name())),
                path_cut: path.as_ref().is_some_and(|(_, cut)| *cut).then_some(true),
                path: path.map(|(path, _)| path),
                ..plain(MemoryReasonKind::GuardFailed)
            }
        }
        UnavailableReason::RepoMissing => plain(MemoryReasonKind::RepoMissing),
        UnavailableReason::NewerFormat { path } => MemoryReason {
            path: Some(cut_path(path).0),
            ..plain(MemoryReasonKind::NewerFormat)
        },
        UnavailableReason::CorruptObject => plain(MemoryReasonKind::CorruptObject),
        UnavailableReason::ReaderFailed => plain(MemoryReasonKind::ReaderFailed),
        UnavailableReason::StartCheckFailed { problems } => {
            let (mut problems, more) = wire_problems(problems, store);
            for problem in &mut problems {
                problem.title = None;
            }
            MemoryReason {
                problems: Some(problems),
                more: Some(more),
                ..plain(MemoryReasonKind::StartCheckFailed)
            }
        }
        UnavailableReason::IoFailed => plain(MemoryReasonKind::IoFailed),
    }
}
