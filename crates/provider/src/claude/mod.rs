//! The Claude client (Claude C2): the Messages API behind [`Provider`].

mod errors;
pub mod format;
pub mod model;
pub mod request;
pub mod response;

use std::fmt;
use std::sync::Arc;

use serde_json::Value;
use svapna_protocol::{ProviderId, Secret};
use tokio::sync::mpsc;

use self::errors::{Private, Verdict};
use self::request::Fault;
use self::response::{Answer, Step};
use crate::attempt::{self, Opened, Waits};
use crate::call::{Call, Counted, EventStream, Provider, UsageHandle};
use crate::clock::{Clock, Jitter, RandomJitter, TokioClock};
use crate::decide::{Decide, DecideRequest};
use crate::gemini::model::is_valid_model_name;
use crate::keychain::{KeyEntry, KeyStore, read_key};
use crate::retry::{RetryClass, give_up};
use crate::secrets::Secrets;
use crate::sizes::pictures_tokens;
use crate::sse::SseReader;
use crate::timing::CallTiming;
use crate::transport::{Endpoint, HttpRequest, ReqwestTransport, ResponseBody, Transport};
use crate::types::{
    AttemptErrorKind, AttemptFailure, AuthCause, CallRequest, Event, FinishKind, ModelCapabilities,
    ProviderError,
};
use crate::wire::{FIRST_BYTE_TIMEOUT, before_deadline, failure};

pub use self::errors::KEY_PATTERN;

/// Claude's API (E1, E2).
pub const ENDPOINT: Endpoint = Endpoint {
    origin: "https://api.anthropic.com",
    key_header: "x-api-key",
    headers: &[("anthropic-version", "2026-10-21")],
};

/// The estimated tokens of a body of `bytes`, `format` of them the answer's format (K2).
#[must_use]
pub fn estimate_tokens(bytes: usize, format: usize) -> u64 {
    let rest = bytes.saturating_sub(format);
    u64::try_from(rest.div_ceil(2).saturating_add(format)).unwrap_or(u64::MAX)
}

/// Everything the client needs from outside, so tests can inject fakes.
#[derive(Clone)]
pub struct ClaudeParts {
    /// Sends the HTTP requests.
    pub transport: Arc<dyn Transport>,
    /// Holds the key.
    pub keys: Arc<dyn KeyStore>,
    /// The key's entry.
    pub entry: KeyEntry,
    /// The clock of waits and timeouts.
    pub clock: Arc<dyn Clock>,
    /// The jitter of the back-off.
    pub jitter: Arc<dyn Jitter>,
}

/// The Claude provider. Cheap to clone.
#[derive(Clone)]
pub struct ClaudeProvider {
    parts: Arc<ClaudeParts>,
    secrets: Secrets,
}

impl fmt::Debug for ClaudeProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClaudeProvider").finish_non_exhaustive()
    }
}

impl ClaudeProvider {
    /// A client that shares `secrets` with the other providers (C1 N5).
    #[must_use]
    pub fn new(parts: ClaudeParts, secrets: Secrets) -> Self {
        secrets.add_pattern(KEY_PATTERN);
        Self {
            parts: Arc::new(parts),
            secrets,
        }
    }

    /// The client a user gets.
    #[must_use]
    pub fn production(keys: Arc<dyn KeyStore>, entry: KeyEntry, secrets: Secrets) -> Self {
        let parts = ClaudeParts {
            transport: Arc::new(ReqwestTransport::new(ENDPOINT)),
            keys,
            entry,
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(RandomJitter),
        };
        Self::new(parts, secrets)
    }

    /// The key entry this client reads.
    #[must_use]
    pub fn key_entry(&self) -> &KeyEntry {
        &self.parts.entry
    }

    /// The store it reads the key from.
    #[must_use]
    pub fn key_store(&self) -> &Arc<dyn KeyStore> {
        &self.parts.keys
    }

    fn driver(
        &self,
        request: CallRequest,
        events: mpsc::UnboundedSender<Event>,
        usage: UsageHandle,
    ) -> Driver {
        let clock = Arc::clone(&self.parts.clock);
        let timing = CallTiming::new(clock, usage.clone(), request.model.clone());
        Driver {
            client: self.clone(),
            request,
            events,
            usage,
            timing,
        }
    }
}

impl Provider for ClaudeProvider {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        model::capabilities(model)
    }

    fn call(&self, request: CallRequest) -> Call {
        let (events, received) = mpsc::unbounded_channel();
        let usage = UsageHandle::new();
        let driver = self.driver(request, events, usage.clone());
        Call {
            events: EventStream::new(received, Box::pin(driver.run())),
            usage,
        }
    }

    fn decide(&self, _request: DecideRequest) -> Decide {
        let refused = invalid("the model does not answer yes-or-no questions");
        Decide {
            future: Box::pin(std::future::ready(Err(refused))),
            usage: UsageHandle::new(),
        }
    }

    fn count(&self, request: CallRequest) -> Counted {
        let (events, _) = mpsc::unbounded_channel();
        let driver = self.driver(request, events, UsageHandle::new());
        Box::pin(async move { driver.count().await })
    }

    fn estimate(&self, request: &CallRequest) -> u64 {
        estimate(request)
    }

    fn counts_judged(&self, _model: &str) -> bool {
        true
    }
}

fn estimate(request: &CallRequest) -> u64 {
    let text = request.without_pictures();
    let body = request::body(&text);
    let bytes = serde_json::to_vec(&body).map_or(0, |bytes| bytes.len());
    estimate_tokens(bytes, body.format_bytes()) + pictures_tokens(request)
}

fn invalid(message: &str) -> ProviderError {
    ProviderError::InvalidRequest {
        message: message.to_owned(),
    }
}

type Ending = Result<(String, FinishKind), ProviderError>;

/// How one attempt of a call went.
enum Attempted {
    /// The call ends here.
    Ended(Ending),
    /// It failed before anything of the answer came, with the server's delay.
    Failed(RetryClass, Option<f64>),
}

/// Why a stream stopped being read.
enum Halt {
    Complete,
    Error(Value),
    Broken(AttemptErrorKind),
}

struct Driver {
    client: ClaudeProvider,
    request: CallRequest,
    events: mpsc::UnboundedSender<Event>,
    usage: UsageHandle,
    timing: CallTiming,
}

impl Driver {
    async fn run(mut self) {
        let ending = self.execute().await;
        let usage = self.usage.get();
        if usage.attempts > 0 {
            self.emit(Event::Usage(usage));
        }
        self.emit(match ending {
            Ok((reason, kind)) => Event::Finished { reason, kind },
            Err(error) => Event::Error(error),
        });
    }

    fn emit(&self, event: Event) {
        // A closed receiver means the stream was dropped; nothing to do.
        let _ = self.events.send(event);
    }

    fn clock(&self) -> &dyn Clock {
        self.client.parts.clock.as_ref()
    }

    fn read_key(&self) -> Result<Secret, ProviderError> {
        let parts = &self.client.parts;
        let keys = parts.keys.as_ref();
        read_key(ProviderId::Claude, keys, &parts.entry, &self.client.secrets)
    }

    /// The body, once everything that can be known without Claude is right (Q8, Q9).
    fn body(&self) -> Result<request::Body<'_>, ProviderError> {
        if !is_valid_model_name(&self.request.model) {
            return Err(invalid("invalid model name"));
        }
        let body = request::body(&self.request);
        match body.fault() {
            None => {}
            Some(Fault::OpenCall(call_id)) => {
                tracing::error!(
                    call_id,
                    "a tool call without its result was about to be sent"
                );
                return Err(invalid("a tool call has no result"));
            }
            Some(Fault::NothingAsked) => {
                tracing::error!(
                    "a request without a last message of the user was about to be sent"
                );
                return Err(invalid("the last message is not the user's"));
            }
        }
        self.read_key()?;
        Ok(body)
    }

    fn http(&self, path: &str, api_key: Secret, body: Vec<u8>) -> HttpRequest {
        let beta = || (request::BETA_HEADER, request::NOTES_BETA);
        let headers = request::asks_for_notes(&self.request).then(beta);
        HttpRequest {
            method: "POST".to_owned(),
            path: path.to_owned(),
            api_key,
            headers: headers
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            body,
        }
    }

    /// The request's input as Claude counts it, else estimated (K1).
    async fn count(self) -> Result<u64, ProviderError> {
        self.body()?;
        let estimate = estimate(&self.request);
        let pictures = pictures_tokens(&self.request);
        let text = self.request.without_pictures();
        let Ok(bytes) = serde_json::to_vec(&request::body(&text).counted()) else {
            return Ok(estimate);
        };
        let http = self.http(request::COUNT_PATH, self.read_key()?, bytes);
        self.timing.request_sent();
        let transport = self.client.parts.transport.as_ref();
        let answer = attempt::ask(transport, self.clock(), http).await;
        let model = &self.request.model;
        let Some((status, bytes)) = answer else {
            tracing::info!(model, "count_tokens failed before a response");
            return Ok(estimate);
        };
        tracing::info!(model, status, "count_tokens");
        let counted = || {
            let answer: Value = serde_json::from_slice(&bytes?).ok()?;
            Some(answer.get("input_tokens")?.as_u64()? + pictures)
        };
        match status {
            200..=299 => Ok(counted().unwrap_or(estimate)),
            401 | 403 => Err(ProviderError::AuthFailed {
                cause: AuthCause::KeyRejected,
            }),
            404 => Err(ProviderError::ModelNotFound),
            _ => Ok(estimate),
        }
    }

    async fn execute(&mut self) -> Ending {
        let body = serde_json::to_vec(&self.body()?);
        let body = body.map_err(|_| invalid("the request could not be encoded"))?;
        let parts = Arc::clone(&self.client.parts);
        let mut attempts: u32 = 0;
        let mut last_delay = None;
        loop {
            let http = self.http(request::MESSAGES_PATH, self.read_key()?, body.clone());
            attempts += 1;
            self.usage.update(|u| u.attempts = attempts);
            self.timing.sending();
            let deadline = self.request.deadline;
            let attempt = self.attempt(http, attempts);
            let outcome = match deadline {
                Some(limit) => before_deadline(parts.clock.as_ref(), limit, attempt).await,
                None => Some(attempt.await),
            };
            let (class, delay) = match outcome {
                None => {
                    self.record(failure(attempts, None, Some(AttemptErrorKind::Deadline)));
                    return Err(ProviderError::Timeout);
                }
                Some(Attempted::Ended(ending)) => return ending,
                Some(Attempted::Failed(class, delay)) => (class, delay),
            };
            let waits = Waits {
                policy: self.request.retry,
                clock: parts.clock.as_ref(),
                jitter: parts.jitter.as_ref(),
                usage: &self.usage,
                events: &self.events,
            };
            waits.after(attempts, class, delay, &mut last_delay).await?;
        }
    }

    fn record(&self, failure: AttemptFailure) {
        self.usage.update(|u| u.failures.push(failure));
    }

    async fn attempt(&mut self, http: HttpRequest, number: u32) -> Attempted {
        let limit = self.request.options.first_byte;
        let opened = attempt::open(
            self.client.parts.transport.as_ref(),
            self.client.parts.clock.as_ref(),
            &mut self.timing,
            http,
            limit.unwrap_or(FIRST_BYTE_TIMEOUT),
            number,
        );
        let refusal = match opened.await {
            Opened::Stream(status, body, first) => {
                return self.stream(body, first, number, status).await;
            }
            Opened::Failed(failure) => {
                let class = attempt::class_of(&failure);
                self.record(failure);
                return Attempted::Failed(class, None);
            }
            Opened::Refused(refusal) => refusal,
        };
        let private = Private {
            secrets: &self.client.secrets,
            reasoning: &[],
        };
        let error = errors::error_of(&refusal.body);
        let (provider_status, provider_message) = errors::detail(error.as_ref(), &private);
        self.record(AttemptFailure {
            provider_status,
            provider_message,
            ..failure(number, Some(refusal.status), None)
        });
        let verdict = errors::classify(
            refusal.status,
            error.as_ref(),
            refusal.header("retry-after"),
            refusal.header("x-should-retry") == Some("false"),
            &private,
        );
        match verdict {
            Verdict::End(error) => Attempted::Ended(Err(error)),
            Verdict::Again(class, delay) => Attempted::Failed(class, delay),
        }
    }

    /// Reads a 2xx stream after its first byte.
    async fn stream(
        &mut self,
        mut body: Box<dyn ResponseBody>,
        first: Vec<u8>,
        number: u32,
        status: u16,
    ) -> Attempted {
        let mut sse = SseReader::new();
        let mut answer = Answer::new(request::asks_for_notes(&self.request));
        let mut datas = sse.feed(&first);
        let mut at_end = false;
        let halt = loop {
            let halt = self.take(&mut answer, &datas);
            if let Some(halt) = halt {
                break halt;
            }
            if at_end {
                break Halt::Broken(AttemptErrorKind::StreamCut);
            }
            match attempt::read_events(self.clock(), body.as_mut(), &mut sse).await {
                Ok(read) => (datas, at_end) = read,
                Err(kind) => break Halt::Broken(kind),
            }
        };
        drop(body);
        match halt {
            Halt::Complete => {
                let mut events = Vec::new();
                let ending = answer.finish(&mut events);
                self.emit_all(events);
                Attempted::Ended(ending.map_err(|error| self.scrubbed(error, &answer)))
            }
            Halt::Broken(kind) => {
                self.keep_open(&mut answer);
                self.record(failure(number, Some(status), Some(kind)));
                // Claude may already have been paid for its reasoning, so this is never tried again (CN4).
                Attempted::Ended(Err(ProviderError::Transient))
            }
            Halt::Error(error) => self.stream_error(&error, &mut answer, number, status),
        }
    }

    /// Takes the events that arrived together; `Some` when nothing more is to be read.
    fn take(&mut self, answer: &mut Answer, datas: &[Vec<u8>]) -> Option<Halt> {
        let mut events = Vec::new();
        let mut halt = None;
        for data in datas {
            halt = match serde_json::from_slice::<Value>(data)
                .map(|event| answer.event(&event, &mut events))
            {
                Ok(Step::More) => continue,
                Ok(Step::Complete) => Some(Halt::Complete),
                Ok(Step::Error(error)) => Some(Halt::Error(error)),
                Err(_) => Some(Halt::Broken(AttemptErrorKind::BadStreamData)),
            };
            break;
        }
        self.publish_usage(answer);
        self.emit_all(events);
        halt
    }

    /// An error inside a 200: tried again only while nothing of the answer has come (CN4).
    fn stream_error(
        &mut self,
        error: &Value,
        answer: &mut Answer,
        number: u32,
        status: u16,
    ) -> Attempted {
        let private = Private {
            secrets: &self.client.secrets,
            reasoning: &answer.reasoning(),
        };
        let (provider_status, provider_message) = errors::detail(Some(error), &private);
        let verdict = errors::classify_event(error, &private);
        self.record(AttemptFailure {
            provider_status,
            provider_message,
            ..failure(number, Some(status), Some(AttemptErrorKind::StreamError))
        });
        match verdict {
            Verdict::Again(class, delay) if !answer.has_begun() => {
                self.publish_usage(&Answer::default());
                Attempted::Failed(class, delay)
            }
            verdict => {
                self.keep_open(answer);
                Attempted::Ended(Err(match verdict {
                    Verdict::End(error) => error,
                    Verdict::Again(class, delay) => give_up(class, delay),
                }))
            }
        }
    }

    /// An error with Claude's own words in it, without what they may not carry on (X3).
    fn scrubbed(&self, error: ProviderError, answer: &Answer) -> ProviderError {
        let private = Private {
            secrets: &self.client.secrets,
            reasoning: &answer.reasoning(),
        };
        let clean = |text: Option<String>| text.map(|text| errors::clean(&text, &private));
        match error {
            ProviderError::Declined {
                category,
                explanation,
            } => ProviderError::Declined {
                category: clean(category),
                explanation: clean(explanation),
            },
            other => other,
        }
    }

    /// Keeps the text of an answer that broke off (S3).
    fn keep_open(&self, answer: &mut Answer) {
        let mut events = Vec::new();
        answer.close(&mut events);
        self.emit_all(events);
    }

    fn emit_all(&self, events: Vec<Event>) {
        for event in events {
            self.emit(event);
        }
    }

    fn publish_usage(&mut self, answer: &Answer) {
        let tokens = answer.tokens();
        self.timing.output(tokens.output_split());
        let (input, output) = (tokens.input(), tokens.output());
        let whole = input.map(|(whole, ..)| whole);
        self.usage.update(|u| {
            u.input_tokens = whole;
            u.output_tokens = output;
            u.total_tokens = whole
                .zip(output)
                .map(|(input, output)| input.saturating_add(output));
            u.cached_input_tokens = input.map(|(_, cached, _)| cached);
            u.cache_write_tokens = input.map(|(.., written)| written);
            u.model_version = answer.model().map(str::to_owned);
            u.complete = answer.is_complete();
            u.service_tier = answer.tier();
        });
    }
}
