//! The Gemini provider (G1 to G7, E1 to E6, K3, K4); nothing is retried after a 2xx body byte (N3).

mod decision;
pub mod errors;
pub mod model;
pub mod request;
pub mod response;
pub mod retry;
mod timing;

use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use serde_json::Value;
use svapna_protocol::Secret;
use tokio::sync::mpsc;

use self::errors::{Classified, RetryClass};
use self::response::{Assembler, ChunkResult, Ending};
use self::retry::{Next, give_up};
use self::timing::CallTiming;
use crate::call::{Call, Counted, EventStream, Provider, UsageHandle};
use crate::clock::{Clock, Jitter, RandomJitter, TokioClock};
use crate::decide::{Decide, DecideRequest};
use crate::keychain::{KeyEntry, KeyStore};
use crate::sse::SseReader;
use crate::transport::{HttpRequest, ReqwestTransport, ResponseBody, Transport, TransportError};
use crate::types::{
    AttemptErrorKind, AttemptFailure, AuthCause, CallRequest, Event, ModelCapabilities,
    ProviderError, RetryPolicy, Tier, TooLargeLimit,
};

/// Time from sending a request to its first body byte (G7, V15).
pub const FIRST_BYTE_TIMEOUT: Duration = Duration::from_secs(300);
/// Longest gap with no bytes once a body is streaming (G7).
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(120);
/// Attempts in total when the latest failure is a 429 (E2, V1).
pub const MAX_ATTEMPTS_429: u32 = 5;
/// Attempts in total when the latest failure is a 5xx or network failure (E4, V1, pol1 TA1).
pub const MAX_ATTEMPTS_TRANSIENT: u32 = 5;
/// Attempts in total when the latest failure is an answer that never began (pol1 `TA1a`).
pub const MAX_ATTEMPTS_SILENT: u32 = 4;
/// The longest server delay honoured, in seconds (E2).
pub const MAX_SERVER_DELAY_SECONDS: f64 = 300.0;
/// The cap of the jittered back-off window, in seconds (E2).
pub const MAX_BACKOFF_SECONDS: f64 = 60.0;
/// The range `providers.gemini.input_tpm."<model>"` accepts (V27).
pub const INPUT_TPM_RANGE: std::ops::RangeInclusive<u64> = 1..=100_000_000;
/// Error bodies are read up to this size; the rest is dropped.
const MAX_ERROR_BODY: usize = 1024 * 1024;
/// A decide response is read up to this size; a longer one is malformed (A2 C3).
const MAX_DECIDE_BODY: usize = 16 * 1024 * 1024;

/// The pre-send input-token estimate (E3, V12): request body bytes divided by 3, rounded up.
#[must_use]
pub fn estimate_tokens(body_len: usize) -> u64 {
    u64::try_from(body_len.div_ceil(3)).unwrap_or(u64::MAX)
}

/// Whether to ask `countTokens` (E3, V12): estimate >= 0.8 x TPM.
#[must_use]
pub fn needs_count(estimate: u64, tpm: u64) -> bool {
    u128::from(estimate) * 5 >= u128::from(tpm) * 4
}

/// The jittered back-off window in seconds for retry `n` (1 for the second attempt) (E2).
#[must_use]
pub fn backoff_window(retry: u32) -> f64 {
    let exponent = i32::try_from(retry.clamp(1, 16)).unwrap_or(16);
    (2.0_f64 * 2.0_f64.powi(exponent - 1)).min(MAX_BACKOFF_SECONDS)
}

/// Plain-value configuration (until P1.2's config loader supplies it).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GeminiOptions {
    /// Per-model TPM overrides (I6, D3); values outside 1 to 100,000,000 are ignored, P1.2 warns (V27).
    pub input_tpm: HashMap<String, u64>,
}

/// Everything the Gemini provider is built from, so tests can inject fakes.
#[derive(Clone)]
pub struct GeminiParts {
    /// The HTTP transport (F1).
    pub transport: Arc<dyn Transport>,
    /// Where the key is read from (K1, K3).
    pub keys: Arc<dyn KeyStore>,
    /// The key's entry (K1).
    pub entry: KeyEntry,
    /// The clock for timeouts and back-off waits (V15).
    pub clock: Arc<dyn Clock>,
    /// The jitter source (V25).
    pub jitter: Arc<dyn Jitter>,
    /// Plain configuration values.
    pub options: GeminiOptions,
}

/// The Gemini provider. Cheap to clone.
#[derive(Clone)]
pub struct GeminiProvider {
    inner: Arc<GeminiParts>,
}

impl std::fmt::Debug for GeminiProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeminiProvider")
            .field("entry", &self.inner.entry)
            .field("options", &self.inner.options)
            .finish_non_exhaustive()
    }
}

impl GeminiProvider {
    /// A provider built from injected parts.
    #[must_use]
    pub fn new(parts: GeminiParts) -> Self {
        Self {
            inner: Arc::new(parts),
        }
    }

    /// The production provider: reqwest over rustls, tokio's clock and system jitter.
    #[must_use]
    pub fn production(keys: Arc<dyn KeyStore>, entry: KeyEntry, options: GeminiOptions) -> Self {
        Self::new(GeminiParts {
            transport: Arc::new(ReqwestTransport::new()),
            keys,
            entry,
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(RandomJitter),
            options,
        })
    }

    /// The same provider with other configuration (the daemon's TPM overrides, P1.4 L4).
    #[must_use]
    pub fn with_options(&self, options: GeminiOptions) -> Self {
        let mut parts = (*self.inner).clone();
        parts.options = options;
        Self::new(parts)
    }

    /// The same provider with its key from another store.
    #[must_use]
    pub fn with_key_store(&self, keys: Arc<dyn KeyStore>) -> Self {
        let mut parts = (*self.inner).clone();
        parts.keys = keys;
        Self::new(parts)
    }

    fn driver(
        &self,
        request: CallRequest,
        tx: mpsc::UnboundedSender<Event>,
        usage: UsageHandle,
    ) -> CallDriver {
        let timing = CallTiming::new(
            Arc::clone(&self.inner.clock),
            usage.clone(),
            request.model.clone(),
        );
        CallDriver {
            parts: Arc::clone(&self.inner),
            request,
            tx,
            usage,
            stream_status: 0,
            timing,
        }
    }

    /// The key store this provider reads from.
    #[must_use]
    pub fn key_store(&self) -> &Arc<dyn KeyStore> {
        &self.inner.keys
    }

    /// The key entry this provider reads.
    #[must_use]
    pub fn key_entry(&self) -> &KeyEntry {
        &self.inner.entry
    }
}

fn capabilities_of(parts: &GeminiParts, name: &str) -> ModelCapabilities {
    let mut caps = model::capabilities(name);
    if let Some(tpm) = parts
        .options
        .input_tpm
        .get(name)
        .copied()
        .filter(|t| INPUT_TPM_RANGE.contains(t))
    {
        caps.input_tpm = Some(tpm);
    }
    caps
}

impl Provider for GeminiProvider {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        capabilities_of(&self.inner, model)
    }

    fn call(&self, request: CallRequest) -> Call {
        let usage = UsageHandle::new();
        let (tx, rx) = mpsc::unbounded_channel();
        let driver = self.driver(request, tx, usage.clone());
        Call {
            events: EventStream::new(rx, Box::pin(driver.run())),
            usage,
        }
    }

    fn decide(&self, request: DecideRequest) -> Decide {
        decision::start(Arc::clone(&self.inner), request)
    }

    fn count(&self, request: CallRequest) -> Counted {
        let (tx, _) = mpsc::unbounded_channel();
        let driver = self.driver(request, tx, UsageHandle::new());
        Box::pin(async move { driver.count().await })
    }
}

/// Reads the key for one request (K3, K4); a store failure is logged and treated as no key.
fn read_key(parts: &GeminiParts) -> Result<Secret, ProviderError> {
    let missing = ProviderError::AuthFailed {
        cause: AuthCause::KeyMissing,
    };
    match parts.keys.get(&parts.entry) {
        Ok(Some(key)) if !key.expose().is_empty() => Ok(key),
        Ok(_) => Err(missing),
        Err(e) => {
            tracing::warn!(error = %e, "the Gemini key could not be read");
            Err(missing)
        }
    }
}

/// Runs `future` for at most `limit` on `clock`; `None` on timeout.
async fn within<F: Future>(clock: &dyn Clock, limit: Duration, future: F) -> Option<F::Output> {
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

/// How one attempt of a call ended.
enum Attempted {
    /// The call ends here.
    Ended(Ending),
    /// It failed before a 2xx body byte, with the server's delay.
    Failed(RetryClass, Option<f64>),
}

/// How one attempt went before its stream began.
enum Sent {
    /// A 2xx whose first body byte has arrived.
    Stream(u16, Box<dyn ResponseBody>, Vec<u8>),
    /// An error response, classified, and what it said (P1.6 F1).
    Http(Classified, AttemptFailure),
    /// A network failure, a first-byte timeout, or a 2xx with no body byte.
    Network(AttemptFailure),
}

/// The kind of a transport failure (P1.6 F1).
const fn transport_kind(error: TransportError) -> AttemptErrorKind {
    match error {
        TransportError::Connect => AttemptErrorKind::Connect,
        TransportError::Io => AttemptErrorKind::Io,
        TransportError::Build => AttemptErrorKind::Build,
    }
}

/// A failed attempt with no Gemini text.
const fn failure(
    attempt: u32,
    http_status: Option<u16>,
    error_kind: Option<AttemptErrorKind>,
) -> AttemptFailure {
    AttemptFailure {
        attempt,
        http_status,
        error_kind,
        gemini_status: None,
        gemini_message: None,
        retry_after_ms: None,
    }
}

/// Why `countTokens` gave no count.
enum CountFailure {
    /// It ends the call (V12: 401, 403, 404; or no key).
    End(ProviderError),
    /// Anything else: the estimate decides.
    Failed,
}

struct CallDriver {
    parts: Arc<GeminiParts>,
    request: CallRequest,
    tx: mpsc::UnboundedSender<Event>,
    usage: UsageHandle,
    /// The status of the 2xx being streamed (P1.6 F1).
    stream_status: u16,
    timing: CallTiming,
}

impl CallDriver {
    async fn run(mut self) {
        let ending = self.execute().await;
        let usage = self.usage.get();
        if usage.attempts > 0 {
            self.emit(Event::Usage(usage));
        }
        self.emit(match ending {
            Ending::Finished(reason) => Event::Finished { reason },
            Ending::Error(error) => Event::Error(error),
        });
    }

    fn emit(&self, event: Event) {
        // A closed receiver means the stream was dropped; nothing to do.
        let _ = self.tx.send(event);
    }

    fn clock(&self) -> &dyn Clock {
        self.parts.clock.as_ref()
    }

    /// Keeps a failed attempt for the call's diagnostics (P1.6 F1).
    fn record_failure(&self, failure: AttemptFailure) {
        self.usage.update(|u| u.failures.push(failure));
    }

    fn read_key(&self) -> Result<Secret, ProviderError> {
        read_key(&self.parts)
    }

    /// What is checked before anything is sent: the model's capabilities and the request's body.
    fn prepare(&self) -> Result<(ModelCapabilities, Value, Vec<u8>), ProviderError> {
        let invalid = |message: &str| ProviderError::InvalidRequest {
            message: message.to_owned(),
        };
        let name = &self.request.model;
        if !model::is_valid_model_name(name) {
            return Err(invalid("invalid model name"));
        }
        let caps = capabilities_of(&self.parts, name);
        if !self.request.tools.is_empty() && !caps.tools {
            return Err(invalid("the model does not support tools"));
        }
        self.read_key()?;
        let body_value = request::request_body(&self.request);
        let body = serde_json::to_vec(&body_value)
            .map_err(|_| invalid("the request could not be encoded"))?;
        Ok((caps, body_value, body))
    }

    /// The request's input, counted or else estimated (D6 B2).
    async fn count(self) -> Result<u64, ProviderError> {
        let (caps, body_value, body) = self.prepare()?;
        let input = match self.count_tokens(&self.request.model, &body_value).await {
            Ok(count) => count,
            Err(CountFailure::End(e)) => return Err(e),
            Err(CountFailure::Failed) => estimate_tokens(body.len()),
        };
        match caps.input_tpm {
            Some(max) if input > max => Err(ProviderError::RequestTooLarge {
                limit: TooLargeLimit::AccountTokensPerMinute,
                input_tokens: input,
                max,
            }),
            _ => Ok(input),
        }
    }

    async fn execute(&mut self) -> Ending {
        let name = self.request.model.clone();
        let (caps, body_value, body) = match self.prepare() {
            Ok(ready) => ready,
            Err(e) => return Ending::Error(e),
        };
        let estimate = estimate_tokens(body.len());
        let mut counted = self.request.options.counted_input;
        if counted.is_none()
            && let Some(tpm) = caps.input_tpm
            && needs_count(estimate, tpm)
        {
            match self.count_tokens(&name, &body_value).await {
                Ok(count) => {
                    counted = Some(count);
                    if count > tpm {
                        return too_large(count, tpm);
                    }
                }
                Err(CountFailure::End(e)) => return Ending::Error(e),
                Err(CountFailure::Failed) => {
                    if estimate > tpm {
                        return too_large(estimate, tpm);
                    }
                }
            }
        }
        self.attempts(&name, &body_value, body, estimate, counted)
            .await
    }

    async fn attempts(
        &mut self,
        name: &str,
        body_value: &Value,
        body: Vec<u8>,
        estimate: u64,
        mut counted: Option<u64>,
    ) -> Ending {
        let path = request::stream_path(name);
        let clock = Arc::clone(&self.parts.clock);
        let mut attempts: u32 = 0;
        let mut last_server_delay: Option<f64> = None;
        loop {
            let key = match self.read_key() {
                Ok(key) => key,
                Err(e) => return Ending::Error(e),
            };
            attempts += 1;
            self.usage.update(|u| u.attempts = attempts);
            self.timing.sending();
            let http = HttpRequest {
                method: "POST".to_owned(),
                path: path.clone(),
                api_key: key,
                body: body.clone(),
            };
            let deadline = self.request.deadline;
            let attempt = self.attempt(http, attempts, name, body_value, estimate, &mut counted);
            let outcome = match deadline {
                Some(limit) => before_deadline(clock.as_ref(), limit, attempt).await,
                None => Some(attempt.await),
            };
            let (class, delay) = match outcome {
                None => {
                    self.record_failure(failure(attempts, None, Some(AttemptErrorKind::Deadline)));
                    return Ending::Error(ProviderError::Timeout);
                }
                Some(Attempted::Ended(ending)) => return ending,
                Some(Attempted::Failed(class, delay)) => (class, delay),
            };
            let step = retry::next(
                self.request.retry,
                class,
                delay,
                attempts,
                &mut last_server_delay,
                self.parts.jitter.as_ref(),
            );
            let (wait, reason) = match step {
                Next::GiveUp(e) => {
                    if self.request.retry == RetryPolicy::None
                        && matches!(class, RetryClass::Transient | RetryClass::Silent)
                    {
                        self.usage.update(|u| {
                            if let Some(last) = u.failures.last_mut() {
                                last.retry_after_ms = delay.and_then(whole_millis);
                            }
                        });
                    }
                    return Ending::Error(e);
                }
                Next::Wait(wait, reason) => (wait, reason),
            };
            let wait_ms = seconds_to_millis(wait);
            #[expect(
                clippy::cast_precision_loss,
                reason = "waits are at most 300,000 ms, exact in f64"
            )]
            let wait_seconds = wait_ms as f64 / 1000.0;
            self.emit(Event::Retrying {
                attempt: attempts + 1,
                wait_seconds,
                reason,
            });
            clock.sleep(Duration::from_millis(wait_ms)).await;
        }
    }

    /// One attempt: the stream's ending, or how it failed before a 2xx body byte.
    async fn attempt(
        &mut self,
        http: HttpRequest,
        attempt: u32,
        name: &str,
        body_value: &Value,
        estimate: u64,
        counted: &mut Option<u64>,
    ) -> Attempted {
        let redact_key = http.api_key.clone();
        let sent = self.send_once(http, &redact_key, attempt).await;
        drop(redact_key);
        let classified = match sent {
            Sent::Stream(status, response, first) => {
                self.stream_status = status;
                return Attempted::Ended(
                    self.stream(response, first, name, body_value, estimate, *counted)
                        .await,
                );
            }
            Sent::Network(failure) => {
                let class = if failure.error_kind == Some(AttemptErrorKind::FirstByteTimeout) {
                    RetryClass::Silent
                } else {
                    RetryClass::Transient
                };
                self.record_failure(failure);
                Classified::Retry {
                    class,
                    server_delay: None,
                }
            }
            Sent::Http(classified, failure) => {
                self.record_failure(failure);
                classified
            }
        };
        match classified {
            Classified::Final(e) => Attempted::Ended(Ending::Error(e)),
            Classified::Retry { class, .. } if self.refused_for_load(class) => {
                Attempted::Ended(Ending::Error(ProviderError::Overloaded))
            }
            Classified::InputTokenLimit {
                limit,
                server_delay,
            } => match self
                .input_for_limit(name, body_value, estimate, counted)
                .await
            {
                Err(e) => Attempted::Ended(Ending::Error(e)),
                Ok(input) if limit < input => Attempted::Ended(too_large(input, limit)),
                Ok(_) => Attempted::Failed(RetryClass::PerMinute, server_delay),
            },
            Classified::Retry {
                class,
                server_delay,
            } => Attempted::Failed(class, server_delay),
        }
    }

    /// Whether the attempt that just failed as `class` was turned away because flex is full: a 503, or a 429 that names no quota (D6 C4).
    fn refused_for_load(&self, class: RetryClass) -> bool {
        let status = || self.usage.get().failures.last()?.http_status;
        self.request.options.tier == Tier::Flex
            && match class {
                RetryClass::Unclear => true,
                RetryClass::PerMinute | RetryClass::Silent => false,
                RetryClass::Transient => status() == Some(503),
            }
    }

    /// Sends one request and waits for its first body byte (2xx) or whole error body (G7, V9, V15).
    async fn send_once(&mut self, request: HttpRequest, key: &Secret, attempt: u32) -> Sent {
        let limit = self.request.options.first_byte;
        let deadline = self.clock().now() + limit.unwrap_or(FIRST_BYTE_TIMEOUT);
        let remaining = |clock: &dyn Clock| deadline.saturating_sub(clock.now());
        let send = self.parts.transport.send(request);
        let response = match within(self.clock(), remaining(self.clock()), send).await {
            Some(Ok(response)) => response,
            Some(Err(e)) => return Sent::Network(failure(attempt, None, Some(transport_kind(e)))),
            None => {
                return Sent::Network(failure(
                    attempt,
                    None,
                    Some(AttemptErrorKind::FirstByteTimeout),
                ));
            }
        };
        self.timing.headers();
        let status = response.status;
        let retry_after = response.header("retry-after").map(str::to_owned);
        let mut body = response.body;
        if (200..300).contains(&status) {
            let kind = loop {
                match within(self.clock(), remaining(self.clock()), body.next_chunk()).await {
                    Some(Ok(Some(chunk))) if chunk.is_empty() => {}
                    Some(Ok(Some(chunk))) => {
                        self.timing.first_byte();
                        return Sent::Stream(status, body, chunk);
                    }
                    Some(Ok(None)) => break AttemptErrorKind::EmptyBody,
                    Some(Err(e)) => break transport_kind(e),
                    None => break AttemptErrorKind::FirstByteTimeout,
                }
            };
            return Sent::Network(failure(attempt, Some(status), Some(kind)));
        }
        if (300..400).contains(&status) {
            return Sent::Http(
                errors::classify_http(status, None, &[], key.expose()),
                failure(attempt, Some(status), None),
            );
        }
        let mut first_byte = None;
        let read = read_body(
            self.clock(),
            body.as_mut(),
            deadline,
            &mut first_byte,
            MAX_ERROR_BODY,
        )
        .await;
        if first_byte.is_some() {
            self.timing.first_byte_at(first_byte);
        }
        match read {
            Ok(bytes) => {
                let (gemini_status, gemini_message) =
                    errors::http_error_detail(&bytes, key.expose());
                Sent::Http(
                    errors::classify_http(status, retry_after.as_deref(), &bytes, key.expose()),
                    AttemptFailure {
                        attempt,
                        http_status: Some(status),
                        error_kind: None,
                        gemini_status,
                        gemini_message,
                        retry_after_ms: None,
                    },
                )
            }
            Err(kind) => Sent::Network(failure(attempt, Some(status), Some(kind))),
        }
    }

    /// `countTokens` for the request (E3, V12): no attempt, no meter row, a diagnostics line only.
    async fn count_tokens(&self, name: &str, body_value: &Value) -> Result<u64, CountFailure> {
        let key = self.read_key().map_err(CountFailure::End)?;
        let Ok(body) = serde_json::to_vec(&request::count_tokens_body(name, body_value)) else {
            return Err(CountFailure::Failed);
        };
        let request = HttpRequest {
            method: "POST".to_owned(),
            path: request::count_tokens_path(name),
            api_key: key,
            body,
        };
        let deadline = self.clock().now() + FIRST_BYTE_TIMEOUT;
        self.timing.request_sent();
        let send = self.parts.transport.send(request);
        let Some(Ok(response)) = within(self.clock(), FIRST_BYTE_TIMEOUT, send).await else {
            tracing::info!(model = name, "countTokens failed before a response");
            return Err(CountFailure::Failed);
        };
        let status = response.status;
        let mut body = response.body;
        let bytes = read_body(
            self.clock(),
            body.as_mut(),
            deadline,
            &mut None,
            MAX_ERROR_BODY,
        )
        .await
        .ok();
        tracing::info!(model = name, status, "countTokens");
        match status {
            200..=299 => bytes
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .and_then(|v| v.get("totalTokens").and_then(Value::as_u64))
                .ok_or(CountFailure::Failed),
            401 | 403 => Err(CountFailure::End(ProviderError::AuthFailed {
                cause: AuthCause::KeyRejected,
            })),
            404 => Err(CountFailure::End(ProviderError::ModelNotFound)),
            _ => Err(CountFailure::Failed),
        }
    }

    /// The input for an input-token limit (E3, V12): pre-send count, else `countTokens` now, else the estimate.
    async fn input_for_limit(
        &self,
        name: &str,
        body_value: &Value,
        estimate: u64,
        counted: &mut Option<u64>,
    ) -> Result<u64, ProviderError> {
        if let Some(count) = *counted {
            return Ok(count);
        }
        match self.count_tokens(name, body_value).await {
            Ok(count) => {
                *counted = Some(count);
                Ok(count)
            }
            Err(CountFailure::End(e)) => Err(e),
            Err(CountFailure::Failed) => Ok(estimate),
        }
    }

    /// Reads a 2xx stream after its first byte; nothing here is retried (E4, N3).
    async fn stream(
        &mut self,
        mut body: Box<dyn ResponseBody>,
        first: Vec<u8>,
        name: &str,
        body_value: &Value,
        estimate: u64,
        mut counted: Option<u64>,
    ) -> Ending {
        let mut sse = SseReader::new();
        let mut assembler = Assembler::new();
        let mut pending = Some(first);
        let mut failed = None;
        let ending = loop {
            let (datas, at_end) = if let Some(chunk) = pending.take() {
                (sse.feed(&chunk), false)
            } else {
                match within(self.clock(), IDLE_TIMEOUT, body.next_chunk()).await {
                    Some(Ok(Some(chunk))) => (sse.feed(&chunk), false),
                    Some(Ok(None)) => (sse.finish(), true),
                    // A failure or an idle timeout after output: no retry.
                    Some(Err(e)) => {
                        failed = Some(transport_kind(e));
                        break None;
                    }
                    None => {
                        failed = Some(AttemptErrorKind::IdleTimeout);
                        break None;
                    }
                }
            };
            let mut events = Vec::new();
            let mut ended = None;
            let mut stream_error = None;
            for data in datas {
                let result = if let Ok(value) = serde_json::from_slice::<Value>(&data) {
                    assembler.chunk(&value, &mut events)
                } else {
                    // V26: a data line that is not JSON (or not UTF-8).
                    failed = Some(AttemptErrorKind::BadStreamData);
                    ChunkResult::End(Ending::Error(ProviderError::Transient))
                };
                match result {
                    ChunkResult::Continue => {}
                    ChunkResult::End(ending) => {
                        ended = Some(ending);
                        break;
                    }
                    ChunkResult::StreamError(error) => {
                        stream_error = Some(error);
                        break;
                    }
                }
            }
            if let Some(error) = stream_error {
                let error = self
                    .stream_error(&error, name, body_value, estimate, &mut counted)
                    .await;
                ended = Some(Ending::Error(error));
            }
            self.publish_usage(&assembler);
            for event in events {
                self.emit(event);
            }
            if ended.is_some() {
                break ended;
            }
            if at_end {
                break None;
            }
        };
        let mut events = Vec::new();
        assembler.close(&mut events);
        for event in events {
            self.emit(event);
        }
        self.publish_usage(&assembler);
        let ending = ending.or_else(|| assembler.ending().cloned());
        if ending.is_none() {
            failed = failed.or(Some(AttemptErrorKind::StreamCut));
        }
        if let Some(kind) = failed {
            let attempt = self.usage.get().attempts;
            self.record_failure(failure(attempt, Some(self.stream_status), Some(kind)));
        }
        // V7: the body ended (or failed) before Gemini's final chunk.
        ending.unwrap_or(Ending::Error(ProviderError::Transient))
    }

    /// An in-stream error, mapped like its HTTP equivalent but never retried (G4, E4, E3).
    async fn stream_error(
        &self,
        error: &Value,
        name: &str,
        body_value: &Value,
        estimate: u64,
        counted: &mut Option<u64>,
    ) -> ProviderError {
        // The key is read again only to redact it (V30).
        let classified = {
            let key = self.read_key().ok();
            let key = key.as_ref().map_or("", Secret::expose);
            let (gemini_status, gemini_message) = errors::error_detail(Some(error), key);
            self.record_failure(AttemptFailure {
                attempt: self.usage.get().attempts,
                http_status: Some(self.stream_status),
                error_kind: Some(AttemptErrorKind::StreamError),
                gemini_status,
                gemini_message,
                retry_after_ms: None,
            });
            errors::classify_stream_error(error, key)
        };
        match classified {
            Classified::Final(e) => e,
            Classified::InputTokenLimit {
                limit,
                server_delay,
            } => match self
                .input_for_limit(name, body_value, estimate, counted)
                .await
            {
                Err(e) => e,
                Ok(input) if limit < input => ProviderError::RequestTooLarge {
                    limit: TooLargeLimit::AccountTokensPerMinute,
                    input_tokens: input,
                    max: limit,
                },
                Ok(_) => ProviderError::RateLimited {
                    retry_after_seconds: server_delay,
                },
            },
            Classified::Retry {
                class,
                server_delay,
            } => give_up(class, server_delay),
        }
    }

    fn publish_usage(&mut self, assembler: &Assembler) {
        self.timing.output(assembler.usage());
        let (input, output, total) = assembler.usage().tokens();
        let cached = assembler.usage().cached_input_tokens();
        let version = assembler.model_version().map(str::to_owned);
        let complete = assembler.ending().is_some();
        let tier = assembler.usage().service_tier();
        self.usage.update(|u| {
            u.input_tokens = input;
            u.output_tokens = output;
            u.total_tokens = total;
            u.cached_input_tokens = cached;
            if version.is_some() {
                u.model_version = version;
            }
            u.complete = complete;
            u.service_tier = tier;
        });
    }
}

/// Reads a whole body within `deadline` and the idle timeout, up to `max` bytes, noting when its first byte came; the failure's kind if it fails or times out.
async fn read_body(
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

fn too_large(input_tokens: u64, max: u64) -> Ending {
    Ending::Error(ProviderError::RequestTooLarge {
        limit: TooLargeLimit::AccountTokensPerMinute,
        input_tokens,
        max,
    })
}

/// The server's delay in milliseconds, however long it is.
fn whole_millis(seconds: f64) -> Option<u64> {
    let wait = Duration::try_from_secs_f64(seconds).ok()?;
    u64::try_from(wait.as_millis()).ok()
}

/// Seconds to whole milliseconds, rounded; negative or invalid is 0.
fn seconds_to_millis(seconds: f64) -> u64 {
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
