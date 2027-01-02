//! The provider trait (I1) and a call's event stream and usage handle (I8).

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use svapna_store::{Looked, Pass};
use tokio::sync::mpsc;

use crate::decide::{Decide, DecideRequest};
use crate::sizes::request_tokens;
use crate::types::{CallRequest, Event, ModelCapabilities, ProviderError, Usage};

/// A request's input tokens, once counted (D6 PV1).
pub type Counted = Pin<Box<dyn Future<Output = Result<u64, ProviderError>> + Send>>;

/// One provider (I1). Every provider implements this trait.
pub trait Provider: Send + Sync {
    /// What `model` supports (I6), with any configured TPM override.
    fn capabilities(&self, model: &str) -> ModelCapabilities;

    /// Starts one logical call with the pass of its place (b6 L6); nothing runs until polled, and dropping the stream aborts it at once (I1).
    fn call(&self, request: CallRequest, pass: Pass) -> Call;

    /// Starts one `decide` call (A2 C1) with the pass of its place; nothing runs until polled, and dropping the future aborts it at once.
    fn decide(&self, request: DecideRequest, pass: Pass) -> Decide;

    /// Counts a request's input, or estimates it when counting fails (D6 B2); an error means the call itself couldn't work either.
    fn count(&self, request: CallRequest, looked: &Looked) -> Counted;

    /// The request's input by the provider's own estimate, without the network: what is held against the model's context size (Claude C1 N11).
    fn estimate(&self, request: &CallRequest) -> u64 {
        request_tokens(request)
    }

    /// Whether a judge's request to `model` is counted before it is sent (Claude C1 N11, O5 K9); if not, its bytes decide.
    fn counts_judged(&self, _model: &str) -> bool {
        false
    }
}

/// A started call: its events and its usage.
#[derive(Debug)]
pub struct Call {
    /// The events, in order (I4).
    pub events: EventStream,
    /// The call's usage, readable at any time, also after the stream is dropped (I8).
    pub usage: UsageHandle,
}

/// A call's usage so far (I8), so the meter row can be written even if the stream was dropped early.
#[derive(Debug, Clone, Default)]
pub struct UsageHandle {
    usage: Arc<Mutex<Usage>>,
    sent: Arc<tokio::sync::Notify>,
    pass: Arc<Option<Pass>>,
}

impl UsageHandle {
    /// A handle with nothing sent yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The handle of a call, whose place is marked as sent with its first request (b6 L6).
    #[must_use]
    pub fn of(pass: Pass) -> Self {
        Self {
            pass: Arc::new(Some(pass)),
            ..Self::default()
        }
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
            if let Some(pass) = self.pass.as_ref() {
                pass.mark_sent();
            }
            self.sent.notify_waiters();
        }
    }

    /// Completes once the first HTTP request is being sent (P1.4 H3, P1.5 B1); await it alongside the stream.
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

/// A call's events; dropping the stream aborts the HTTP request at once (I1, A11).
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
    #[must_use]
    pub fn new(events: mpsc::UnboundedReceiver<Event>, driver: Driver) -> Self {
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
