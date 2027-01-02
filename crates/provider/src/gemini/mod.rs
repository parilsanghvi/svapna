//! The Gemini provider (G1 to G7, E1 to E6, K3, K4); nothing is retried after a 2xx body byte (N3).

mod decision;
pub mod errors;
pub mod model;
pub mod request;
pub mod response;

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::{Deref, RangeInclusive};
use std::sync::Arc;

use serde_json::Value;
use svapna_protocol::{ProviderId, Secret};
use tokio::sync::mpsc;

use self::errors::Classified;
use self::response::{Assembler, ChunkResult, Ending};
use crate::attempt::{self, Opened, Waits};
use crate::call::{Call, Counted, EventStream, Provider, UsageHandle};
use crate::clock::{Clock, Jitter, RandomJitter, TokioClock};
use crate::decide::{Decide, DecideRequest};
use crate::keychain::{KeyEntry, KeyStore};
use crate::retry::{RetryClass, give_up};
use crate::secrets::Secrets;
use crate::sizes::{pictures_tokens, text_tokens};
use crate::sse::SseReader;
use crate::timing::CallTiming;
use crate::transport::{Endpoint, HttpRequest, ReqwestTransport, ResponseBody, Transport};
use crate::types::{
    AttemptErrorKind, AttemptFailure, AuthCause, CallRequest, Event, ModelCapabilities,
    ProviderError, Tier, TooLargeLimit,
};
use crate::wire::{FIRST_BYTE_TIMEOUT, before_deadline, failure};

/// Gemini's API (G1, N2).
pub const ENDPOINT: Endpoint = Endpoint {
    origin: "https://generativelanguage.googleapis.com",
    key_header: "x-goog-api-key",
    headers: &[],
};

/// The range `providers.gemini.input_tpm."<model>"` accepts (V27).
pub const INPUT_TPM_RANGE: RangeInclusive<u64> = 1..=100_000_000;
/// A decide response is read up to this size; a longer one is malformed (A2 C3).
const MAX_DECIDE_BODY: usize = 16 * 1024 * 1024;

/// Gemini takes at most 20 MB in one request, its pictures included (b8 MG6).
const MAX_BODY_WITH_PICTURES: usize = 20_000_000;

/// The pre-send input-token estimate (E3, V12): request body bytes divided by 3, rounded up.
#[must_use]
pub fn estimate_tokens(body_len: usize) -> u64 {
    text_tokens(body_len)
}

/// Whether to ask `countTokens` (E3, V12): estimate >= 0.8 x TPM.
#[must_use]
pub fn needs_count(estimate: u64, tpm: u64) -> bool {
    u128::from(estimate) * 5 >= u128::from(tpm) * 4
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

/// The parts, and what must stay hidden.
struct Client {
    parts: GeminiParts,
    secrets: Secrets,
}

impl Deref for Client {
    type Target = GeminiParts;

    fn deref(&self) -> &GeminiParts {
        &self.parts
    }
}

/// The Gemini provider. Cheap to clone.
#[derive(Clone)]
pub struct GeminiProvider {
    inner: Arc<Client>,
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
        Self::with_secrets(parts, Secrets::default())
    }

    /// The same, with a list of secrets it shares with other providers (Claude C1 N5).
    #[must_use]
    pub fn with_secrets(parts: GeminiParts, secrets: Secrets) -> Self {
        Self {
            inner: Arc::new(Client { parts, secrets }),
        }
    }

    /// The production provider: reqwest over rustls, tokio's clock and system jitter.
    #[must_use]
    pub fn production(keys: Arc<dyn KeyStore>, entry: KeyEntry, options: GeminiOptions) -> Self {
        Self::new(GeminiParts {
            transport: Arc::new(ReqwestTransport::new(ENDPOINT)),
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
        let mut parts = self.inner.parts.clone();
        parts.options = options;
        Self::with_secrets(parts, self.inner.secrets.clone())
    }

    /// The same provider with its key from another store.
    #[must_use]
    pub fn with_key_store(&self, keys: Arc<dyn KeyStore>) -> Self {
        let mut parts = self.inner.parts.clone();
        parts.keys = keys;
        Self::with_secrets(parts, self.inner.secrets.clone())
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
            called: false,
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

    /// What must stay hidden, each key it read included (Claude C1 N5).
    #[must_use]
    pub fn secrets(&self) -> &Secrets {
        &self.inner.secrets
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

    fn estimate(&self, request: &CallRequest) -> u64 {
        estimate(request)
    }
}

fn estimate(request: &CallRequest) -> u64 {
    let text = request::request_body(&request.without_pictures());
    let length = serde_json::to_vec(&text).map_or(0, |body| body.len());
    estimate_tokens(length) + pictures_tokens(request)
}

fn read_key(client: &Client) -> Result<Secret, ProviderError> {
    let keys = client.keys.as_ref();
    crate::keychain::read_key(ProviderId::Gemini, keys, &client.entry, &client.secrets)
}

/// How one attempt of a call ended.
enum Attempted {
    /// The call ends here.
    Ended(Ending),
    /// It failed before a 2xx body byte, with the server's delay.
    Failed(RetryClass, Option<f64>),
}

/// Why `countTokens` gave no count.
enum CountFailure {
    /// It ends the call (V12: 401, 403, 404; or no key).
    End(ProviderError),
    /// Anything else: the estimate decides.
    Failed,
}

struct CallDriver {
    parts: Arc<Client>,
    /// Whether the answer holds a tool call.
    called: bool,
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
            Ending::Finished(reason) => Event::Finished {
                kind: response::finish_kind(&reason, self.called),
                reason,
            },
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

    /// What is checked before anything is sent: the model's capabilities, the request's text to count, and its body.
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
        let body = serde_json::to_vec(&request::request_body(&self.request))
            .map_err(|_| invalid("the request could not be encoded"))?;
        let text = self.request.without_pictures();
        if matches!(text, Cow::Owned(_)) && body.len() > MAX_BODY_WITH_PICTURES {
            return Err(ProviderError::ChatTooLong);
        }
        Ok((caps, request::request_body(&text), body))
    }

    /// The request's input, counted or else estimated (D6 B2).
    async fn count(self) -> Result<u64, ProviderError> {
        let (caps, body_value, _) = self.prepare()?;
        let input = match self.count_tokens(&self.request.model, &body_value).await {
            Ok(count) => count,
            Err(CountFailure::End(e)) => return Err(e),
            Err(CountFailure::Failed) => estimate(&self.request),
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
        let estimate = estimate(&self.request);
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
                headers: Vec::new(),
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
            let waits = Waits {
                policy: self.request.retry,
                clock: clock.as_ref(),
                jitter: self.parts.jitter.as_ref(),
                usage: &self.usage,
                events: &self.tx,
            };
            let waited = waits.after(attempts, class, delay, &mut last_server_delay);
            if let Err(e) = waited.await {
                return Ending::Error(e);
            }
        }
    }

    /// One attempt: the stream's ending, or how it failed before a 2xx body byte.
    async fn attempt(
        &mut self,
        http: HttpRequest,
        number: u32,
        name: &str,
        body_value: &Value,
        estimate: u64,
        counted: &mut Option<u64>,
    ) -> Attempted {
        let limit = self.request.options.first_byte;
        let opened = attempt::open(
            self.parts.transport.as_ref(),
            self.parts.clock.as_ref(),
            &mut self.timing,
            http,
            limit.unwrap_or(FIRST_BYTE_TIMEOUT),
            number,
        );
        let classified = match opened.await {
            Opened::Stream(status, response, first) => {
                self.stream_status = status;
                return Attempted::Ended(
                    self.stream(response, first, name, body_value, estimate, *counted)
                        .await,
                );
            }
            Opened::Failed(failure) => {
                let class = attempt::class_of(&failure);
                self.record_failure(failure);
                Classified::Retry {
                    class,
                    server_delay: None,
                }
            }
            Opened::Refused(refusal) => {
                let secrets = &self.parts.secrets;
                let (status, body) = (refusal.status, &refusal.body);
                let (provider_status, provider_message) = errors::http_error_detail(body, secrets);
                self.record_failure(AttemptFailure {
                    provider_status,
                    provider_message,
                    ..failure(number, Some(status), None)
                });
                errors::classify_http(status, refusal.header("retry-after"), body, secrets)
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
            headers: Vec::new(),
            body,
        };
        self.timing.request_sent();
        let Some((status, bytes)) =
            attempt::ask(self.parts.transport.as_ref(), self.clock(), request).await
        else {
            tracing::info!(model = name, "countTokens failed before a response");
            return Err(CountFailure::Failed);
        };
        tracing::info!(model = name, status, "countTokens");
        match status {
            200..=299 => bytes
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .and_then(|v| v.get("totalTokens").and_then(Value::as_u64))
                .map(|text| text + pictures_tokens(&self.request))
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
                match attempt::read_events(self.clock(), body.as_mut(), &mut sse).await {
                    Ok(read) => read,
                    // A failure or an idle timeout after output: no retry.
                    Err(kind) => {
                        failed = Some(kind);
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
                self.called |= matches!(event, Event::ToolCall { .. });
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
        let secrets = &self.parts.secrets;
        let (provider_status, provider_message) = errors::error_detail(Some(error), secrets);
        self.record_failure(AttemptFailure {
            attempt: self.usage.get().attempts,
            http_status: Some(self.stream_status),
            error_kind: Some(AttemptErrorKind::StreamError),
            provider_status,
            provider_message,
            retry_after_ms: None,
        });
        match errors::classify_stream_error(error, secrets) {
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
        self.timing.output(assembler.usage().output_split());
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

fn too_large(input_tokens: u64, max: u64) -> Ending {
    Ending::Error(ProviderError::RequestTooLarge {
        limit: TooLargeLimit::AccountTokensPerMinute,
        input_tokens,
        max,
    })
}
