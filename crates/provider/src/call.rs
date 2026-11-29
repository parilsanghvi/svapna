//! The provider trait (I1) and what a call returns: its event stream and
//! its usage handle (I8).

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use tokio::sync::mpsc;

use crate::types::{CallRequest, Event, ModelCapabilities, Usage};

/// One provider (I1). Every provider implements this trait.
pub trait Provider: Send + Sync {
    /// What `model` supports (I6), with any configured TPM override.
    fn capabilities(&self, model: &str) -> ModelCapabilities;

    /// Starts one logical call. Nothing happens until the stream is polled;
    /// dropping the stream aborts the call at once, including during a
    /// back-off wait (I1).
    fn call(&self, request: CallRequest) -> Call;
}

/// A started call: its events and its usage.
#[derive(Debug)]
pub struct Call {
    /// The events, in order (I4).
    pub events: EventStream,
    /// The call's usage, readable at any time, also after the stream is
    /// dropped (I8).
    pub usage: UsageHandle,
}

/// The usage of one call (I8). It holds the HTTP requests sent so far and
/// the last usage values seen, with `complete` false until Gemini's final
/// chunk arrives, so the caller can write the meter row even if the stream
/// was dropped before its `usage` event. Cheap to clone.
#[derive(Debug, Clone, Default)]
pub struct UsageHandle {
    usage: Arc<Mutex<Usage>>,
    sent: Arc<tokio::sync::Notify>,
}

impl UsageHandle {
    /// A handle with nothing sent yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The usage as it is now.
    #[must_use]
    pub fn get(&self) -> Usage {
        self.usage
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Changes the usage.
    pub(crate) fn update(&self, change: impl FnOnce(&mut Usage)) {
        let attempts = {
            let mut usage = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
            change(&mut usage);
            usage.attempts
        };
        if attempts > 0 {
            self.sent.notify_waiters();
        }
    }

    /// Completes once the call's first HTTP request is being sent (its
    /// pre-send checks passed, P1.4 H3), at once if it already was. The
    /// call only runs while its stream is polled, so a caller waits for
    /// this alongside the stream (P1.5 B1: the model message starts here).
    pub async fn sent(&self) {
        loop {
            let notified = self.sent.notified();
            let mut notified = std::pin::pin!(notified);
            notified.as_mut().enable();
            if self.get().attempts > 0 {
                return;
            }
            notified.await;
        }
    }
}

/// A boxed call driver.
type Driver = Pin<Box<dyn Future<Output = ()> + Send>>;

/// A call's stream of events. The call runs as the stream is polled and is
/// dropped with it, which aborts the HTTP request at once (I1, A11).
pub struct EventStream {
    events: mpsc::UnboundedReceiver<Event>,
    driver: Option<Driver>,
}

impl std::fmt::Debug for EventStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventStream")
            .field("running", &self.driver.is_some())
            .finish_non_exhaustive()
    }
}

impl EventStream {
    /// A stream that receives `events` while `driver` runs.
    pub(crate) fn new(events: mpsc::UnboundedReceiver<Event>, driver: Driver) -> Self {
        Self {
            events,
            driver: Some(driver),
        }
    }

    /// The next event, or `None` after the final one.
    pub async fn next(&mut self) -> Option<Event> {
        poll_fn(|cx| self.poll_next(cx)).await
    }

    /// Polls for the next event, driving the call.
    pub fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Option<Event>> {
        loop {
            if let Poll::Ready(Some(event)) = self.events.poll_recv(cx) {
                return Poll::Ready(Some(event));
            }
            let Some(driver) = self.driver.as_mut() else {
                // The driver is done and has dropped its sender: drain.
                return self.events.poll_recv(cx);
            };
            match driver.as_mut().poll(cx) {
                Poll::Ready(()) => self.driver = None,
                Poll::Pending => {
                    // The driver may have sent events before it paused.
                    return match self.events.poll_recv(cx) {
                        Poll::Ready(Some(event)) => Poll::Ready(Some(event)),
                        _ => Poll::Pending,
                    };
                }
            }
        }
    }

    /// Reads every remaining event.
    pub async fn collect(mut self) -> Vec<Event> {
        let mut events = Vec::new();
        while let Some(event) = self.next().await {
            events.push(event);
        }
        events
    }
}
