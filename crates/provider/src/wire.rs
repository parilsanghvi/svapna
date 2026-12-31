//! What every provider's client shares about one HTTP attempt: its timeouts, its body and how it failed (G7, P1.6 F1).

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use crate::clock::Clock;
use crate::retry::MAX_SERVER_DELAY_SECONDS;
use crate::transport::{ResponseBody, TransportError};
use crate::types::{AttemptErrorKind, AttemptFailure};

/// Time from sending a request to its first body byte (G7, V15).
pub const FIRST_BYTE_TIMEOUT: Duration = Duration::from_secs(300);
/// Longest gap with no bytes once a body is streaming (G7).
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(120);
/// Error bodies are read up to this size; the rest is dropped.
pub(crate) const MAX_ERROR_BODY: usize = 1024 * 1024;

/// Runs `future` for at most `limit` on `clock`; `None` on timeout.
pub(crate) async fn within<F: Future>(
    clock: &dyn Clock,
    limit: Duration,
    future: F,
) -> Option<F::Output> {
    let mut future = pin!(future);
    let mut sleep = clock.sleep(limit);
    poll_fn(|cx| {
        if let Poll::Ready(out) = future.as_mut().poll(cx) {
            return Poll::Ready(Some(out));
        }
        if sleep.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        Poll::Pending
    })
    .await
}

/// `future`'s output, or `None` once `limit` has passed; unlike `within`, an output due exactly at the limit counts as late (A2 C6).
pub(crate) async fn before_deadline<F: Future>(
    clock: &dyn Clock,
    limit: Duration,
    future: F,
) -> Option<F::Output> {
    let mut future = pin!(future);
    let mut sleep = clock.sleep(limit);
    poll_fn(|cx| {
        if sleep.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        future.as_mut().poll(cx).map(Some)
    })
    .await
}

/// The kind of a transport failure (P1.6 F1).
pub(crate) const fn transport_kind(error: TransportError) -> AttemptErrorKind {
    match error {
        TransportError::Connect => AttemptErrorKind::Connect,
        TransportError::Io => AttemptErrorKind::Io,
        TransportError::Build => AttemptErrorKind::Build,
    }
}

/// A failed attempt with no text of the provider.
pub(crate) const fn failure(
    attempt: u32,
    http_status: Option<u16>,
    error_kind: Option<AttemptErrorKind>,
) -> AttemptFailure {
    AttemptFailure {
        attempt,
        http_status,
        error_kind,
        provider_status: None,
        provider_message: None,
        retry_after_ms: None,
    }
}

/// Reads a whole body within `deadline` and the idle timeout, up to `max` bytes, noting when its first byte came; the failure's kind if it fails or times out.
pub(crate) async fn read_body(
    clock: &dyn Clock,
    body: &mut dyn ResponseBody,
    deadline: Duration,
    first_byte: &mut Option<Duration>,
    max: usize,
) -> Result<Vec<u8>, AttemptErrorKind> {
    let mut bytes = Vec::new();
    let mut first = true;
    loop {
        let (limit, timeout) = if first {
            (
                deadline.saturating_sub(clock.now()),
                AttemptErrorKind::FirstByteTimeout,
            )
        } else {
            (IDLE_TIMEOUT, AttemptErrorKind::IdleTimeout)
        };
        match within(clock, limit, body.next_chunk()).await {
            Some(Ok(Some(chunk))) => {
                if first && !chunk.is_empty() {
                    *first_byte = Some(clock.now());
                }
                first &= chunk.is_empty();
                bytes.extend_from_slice(&chunk);
                if bytes.len() >= max {
                    bytes.truncate(max);
                    return Ok(bytes);
                }
            }
            Some(Ok(None)) => return Ok(bytes),
            Some(Err(e)) => return Err(transport_kind(e)),
            None => return Err(timeout),
        }
    }
}

/// The server's delay in milliseconds, however long it is.
pub(crate) fn whole_millis(seconds: f64) -> Option<u64> {
    let wait = Duration::try_from_secs_f64(seconds).ok()?;
    u64::try_from(wait.as_millis()).ok()
}

/// Seconds to whole milliseconds, rounded; negative or invalid is 0.
pub(crate) fn seconds_to_millis(seconds: f64) -> u64 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is finite, positive and at most 300,000"
    )]
    let millis = (seconds.min(MAX_SERVER_DELAY_SECONDS) * 1000.0).round() as u64;
    millis
}

/// Non-negative seconds to the millisecond; HTTP dates are not read.
pub(crate) fn parse_seconds(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(to_millis)
}

pub(crate) fn to_millis(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0
}
