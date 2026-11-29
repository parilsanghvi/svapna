//! A connection's bounded outbound queue of notifications (P1.5 P5).
//!
//! Chat events and replayed events are queued here and written by the
//! connection's own loop as the pipe drains. The queue holds at most
//! [`MAX_EVENTS`] events or [`MAX_BYTES`] bytes; an event that does not fit
//! is refused ([`PushError::Full`]) and the chat hub ends that
//! subscription with `chat.subscriptionEnded`, which (like any control
//! notification) is queued past the bound so the client always learns of
//! it. A replay waits for room ([`Outbox::wait_room`]) instead of filling
//! the queue, so it never overflows it by itself.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use tokio::sync::Notify;

/// The most events a connection's queue holds (P5).
pub const MAX_EVENTS: usize = 1_000;
/// The most bytes a connection's queue holds (P5): 8 MB.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
/// A replay pushes only while the queue holds fewer events than this.
pub const REPLAY_EVENTS: usize = 256;
/// A replay pushes only while the queue holds fewer bytes than this.
pub const REPLAY_BYTES: usize = 1024 * 1024;

/// Why a push was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushError {
    /// The queue is at its bound.
    Full,
    /// The connection is gone.
    Closed,
}

/// One queued line.
#[derive(Debug)]
pub struct Queued {
    /// The notification's method, for the IPC log line (L5).
    pub method: &'static str,
    /// The serialised notification, without its `\n`.
    pub line: String,
    /// The subscription it belongs to (0 for none).
    sub: u64,
    /// For a latest-only notification, its key (P1.6 A3).
    key: Option<String>,
}

#[derive(Debug, Default)]
struct State {
    queue: VecDeque<Queued>,
    bytes: usize,
    closed: bool,
    /// The most events and bytes ever queued at once (W12).
    high_events: usize,
    high_bytes: usize,
}

impl State {
    fn push(&mut self, queued: Queued) {
        self.bytes += queued.line.len();
        self.queue.push_back(queued);
        self.high_events = self.high_events.max(self.queue.len());
        self.high_bytes = self.high_bytes.max(self.bytes);
    }
}

/// A connection's outbound queue.
#[derive(Debug, Default)]
pub struct Outbox {
    state: Mutex<State>,
    ready: Notify,
    drained: Notify,
}

impl Outbox {
    /// An empty queue.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues an event of subscription `sub`, within the bound.
    ///
    /// # Errors
    ///
    /// [`PushError::Full`] at the bound, [`PushError::Closed`] once the
    /// connection is gone.
    pub fn push_event(
        &self,
        sub: u64,
        method: &'static str,
        line: String,
    ) -> Result<(), PushError> {
        let mut state = self.lock();
        if state.closed {
            return Err(PushError::Closed);
        }
        if state.queue.len() >= MAX_EVENTS || state.bytes + line.len() > MAX_BYTES {
            return Err(PushError::Full);
        }
        state.push(Queued {
            method,
            line,
            sub,
            key: None,
        });
        drop(state);
        self.ready.notify_one();
        Ok(())
    }

    /// Queues a latest-only notification past the bound, replacing a queued one with the same key (P1.6 A3).
    pub fn push_latest(
        &self,
        key: String,
        method: &'static str,
        line: String,
    ) -> Result<(), PushError> {
        let mut state = self.lock();
        if state.closed {
            return Err(PushError::Closed);
        }
        if let Some(pos) = state
            .queue
            .iter()
            .position(|q| q.key.as_deref() == Some(key.as_str()))
            && let Some(old) = state.queue.remove(pos)
        {
            state.bytes -= old.line.len();
        }
        state.push(Queued {
            method,
            line,
            sub: 0,
            key: Some(key),
        });
        drop(state);
        self.ready.notify_one();
        Ok(())
    }

    /// The most events and bytes this queue ever held at once (W12).
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn high_water(&self) -> (usize, usize) {
        let state = self.lock();
        (state.high_events, state.high_bytes)
    }

    /// Queues a control notification past the bound.
    ///
    /// # Errors
    ///
    /// [`PushError::Closed`] once the connection is gone.
    pub fn push_control(&self, method: &'static str, line: String) -> Result<(), PushError> {
        let mut state = self.lock();
        if state.closed {
            return Err(PushError::Closed);
        }
        state.push(Queued {
            method,
            line,
            sub: 0,
            key: None,
        });
        drop(state);
        self.ready.notify_one();
        Ok(())
    }

    /// Drops the queued events of subscription `sub` (it was replaced).
    pub fn purge(&self, sub: u64) {
        let mut state = self.lock();
        let mut bytes = state.bytes;
        state.queue.retain(|q| {
            let keep = q.sub != sub;
            if !keep {
                bytes -= q.line.len();
            }
            keep
        });
        state.bytes = bytes;
        drop(state);
        self.drained.notify_waiters();
    }

    /// Takes every queued line, oldest first.
    pub fn take_all(&self) -> Vec<Queued> {
        let mut state = self.lock();
        state.bytes = 0;
        let out = state.queue.drain(..).collect();
        drop(state);
        self.drained.notify_waiters();
        out
    }

    /// Completes when something may be queued.
    pub async fn ready(&self) {
        self.ready.notified().await;
    }

    /// Waits until the queue has room for a replay to push more, or the
    /// connection is gone (then false).
    pub async fn wait_room(&self) -> bool {
        loop {
            let notified = self.drained.notified();
            let mut notified = std::pin::pin!(notified);
            notified.as_mut().enable();
            {
                let state = self.lock();
                if state.closed {
                    return false;
                }
                if state.queue.len() < REPLAY_EVENTS && state.bytes < REPLAY_BYTES {
                    return true;
                }
            }
            notified.await;
        }
    }

    /// Marks the connection gone: later pushes fail and waiters wake.
    pub fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        state.queue.clear();
        state.bytes = 0;
        drop(state);
        self.drained.notify_waiters();
    }

    /// Whether the connection is gone.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.lock().closed
    }
}
