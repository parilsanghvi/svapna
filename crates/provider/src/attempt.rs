//! One HTTP attempt and the wait after a failed one, the same for every provider's client (G7, V9, V15, E2, E4).

use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;

use crate::call::UsageHandle;
use crate::clock::{Clock, Jitter};
use crate::retry::{self, Next, RetryClass};
use crate::sse::{SseData, SseReader};
use crate::timing::CallTiming;
use crate::transport::{HttpRequest, HttpResponse, ResponseBody, Transport, header};
use crate::types::{AttemptErrorKind, AttemptFailure, Event, ProviderError, RetryPolicy};
use crate::wire::{
    FIRST_BYTE_TIMEOUT, IDLE_TIMEOUT, MAX_ERROR_BODY, failure, read_body, seconds_to_millis,
    transport_kind, whole_millis, within,
};

/// How one attempt went before its stream began.
pub(crate) enum Opened {
    /// A 2xx whose first body byte has arrived.
    Stream(u16, Box<dyn ResponseBody>, Vec<u8>),
    /// An error response.
    Refused(Refusal),
    /// A network failure, a first-byte timeout, or a 2xx with no body byte.
    Failed(AttemptFailure),
}

/// An error response; a redirect's body isn't read (V16).
pub(crate) struct Refusal {
    pub(crate) status: u16,
    headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

impl Refusal {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }
}

/// What an attempt that never began to answer counts as.
pub(crate) fn class_of(failure: &AttemptFailure) -> RetryClass {
    if failure.error_kind == Some(AttemptErrorKind::FirstByteTimeout) {
        RetryClass::Silent
    } else {
        RetryClass::Transient
    }
}

/// Sends one request and waits at most `limit` for its first body byte (2xx) or whole error body (G7, V9, V15).
pub(crate) async fn open(
    transport: &dyn Transport,
    clock: &dyn Clock,
    timing: &mut CallTiming,
    request: HttpRequest,
    limit: Duration,
    attempt: u32,
) -> Opened {
    let failed = |status, kind| Opened::Failed(failure(attempt, status, Some(kind)));
    let deadline = clock.now() + limit;
    let remaining = || deadline.saturating_sub(clock.now());
    let response = match within(clock, remaining(), transport.send(request)).await {
        Some(Ok(response)) => response,
        Some(Err(e)) => return failed(None, transport_kind(e)),
        None => return failed(None, AttemptErrorKind::FirstByteTimeout),
    };
    timing.headers();
    let HttpResponse {
        status,
        headers,
        mut body,
    } = response;
    if (200..300).contains(&status) {
        let kind = loop {
            match within(clock, remaining(), body.next_chunk()).await {
                Some(Ok(Some(chunk))) if chunk.is_empty() => {}
                Some(Ok(Some(chunk))) => {
                    timing.first_byte();
                    return Opened::Stream(status, body, chunk);
                }
                Some(Ok(None)) => break AttemptErrorKind::EmptyBody,
                Some(Err(e)) => break transport_kind(e),
                None => break AttemptErrorKind::FirstByteTimeout,
            }
        };
        return failed(Some(status), kind);
    }
    if (300..400).contains(&status) {
        return Opened::Refused(Refusal {
            status,
            headers,
            body: Vec::new(),
        });
    }
    let mut first_byte = None;
    let read = read_body(
        clock,
        body.as_mut(),
        deadline,
        &mut first_byte,
        MAX_ERROR_BODY,
    )
    .await;
    if first_byte.is_some() {
        timing.first_byte_at(first_byte);
    }
    match read {
        Ok(body) => Opened::Refused(Refusal {
            status,
            headers,
            body,
        }),
        Err(kind) => failed(Some(status), kind),
    }
}

/// Sends one small request, such as a count, and reads its whole answer; `None` when no response came, no bytes when they broke off.
pub(crate) async fn ask(
    transport: &dyn Transport,
    clock: &dyn Clock,
    request: HttpRequest,
) -> Option<(u16, Option<Vec<u8>>)> {
    let deadline = clock.now() + FIRST_BYTE_TIMEOUT;
    let response = within(clock, FIRST_BYTE_TIMEOUT, transport.send(request)).await?;
    let mut response = response.ok()?;
    let mut first_byte = None;
    let bytes = read_body(
        clock,
        response.body.as_mut(),
        deadline,
        &mut first_byte,
        MAX_ERROR_BODY,
    );
    let bytes = bytes.await.ok();
    Some((response.status, bytes))
}

/// The next events of a stream, and whether it ended with them; the failure's kind if it broke off or fell silent.
pub(crate) async fn read_events(
    clock: &dyn Clock,
    body: &mut dyn ResponseBody,
    sse: &mut SseReader,
) -> Result<(Vec<SseData>, bool), AttemptErrorKind> {
    match within(clock, IDLE_TIMEOUT, body.next_chunk()).await {
        Some(Ok(Some(chunk))) => Ok((sse.feed(&chunk), false)),
        Some(Ok(None)) => Ok((sse.finish(), true)),
        Some(Err(e)) => Err(transport_kind(e)),
        None => Err(AttemptErrorKind::IdleTimeout),
    }
}

/// One call's waits between its attempts.
pub(crate) struct Waits<'a> {
    pub(crate) policy: RetryPolicy,
    pub(crate) clock: &'a dyn Clock,
    pub(crate) jitter: &'a dyn Jitter,
    pub(crate) usage: &'a UsageHandle,
    pub(crate) events: &'a UnboundedSender<Event>,
}

impl Waits<'_> {
    /// Waits before the attempt after number `attempts`, which failed as `class` with the server's `delay`; an error ends the call.
    pub(crate) async fn after(
        &self,
        attempts: u32,
        class: RetryClass,
        delay: Option<f64>,
        last_delay: &mut Option<f64>,
    ) -> Result<(), ProviderError> {
        let step = retry::next(self.policy, class, delay, attempts, last_delay, self.jitter);
        let (wait, reason) = match step {
            Next::GiveUp(e) => {
                if self.policy == RetryPolicy::None
                    && matches!(class, RetryClass::Transient | RetryClass::Silent)
                {
                    self.usage.update(|u| {
                        if let Some(last) = u.failures.last_mut() {
                            last.retry_after_ms = delay.and_then(whole_millis);
                        }
                    });
                }
                return Err(e);
            }
            Next::Wait(wait, reason) => (wait, reason),
        };
        let wait_ms = seconds_to_millis(wait);
        #[expect(
            clippy::cast_precision_loss,
            reason = "waits are at most 300,000 ms, exact in f64"
        )]
        let wait_seconds = wait_ms as f64 / 1000.0;
        // A closed receiver means the stream was dropped; nothing to do.
        let _ = self.events.send(Event::Retrying {
            attempt: attempts + 1,
            wait_seconds,
            reason,
        });
        self.clock.sleep(Duration::from_millis(wait_ms)).await;
        Ok(())
    }
}
