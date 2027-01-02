//! The trait-level fake provider (A2 F2), test-only: scripted answers per call, every request recorded as it would be sent.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;
use svapna_store::{Looked, Pass};
use tokio::sync::mpsc;

use crate::call::{Call, Counted, EventStream, Provider, UsageHandle};
use crate::clock::Clock;
use crate::decide::{self, Decide, DecideAnswer, DecideRequest, DecideResponse};
use crate::gemini::{estimate_tokens, model, request, response};
use crate::sizes::request_tokens;
use crate::types::{
    AttemptFailure, CallRequest, Event, FinishKind, ModelCapabilities, Part, ProviderError, Usage,
};

/// One scripted answer to one call (A2 F2).
#[derive(Debug, Clone, PartialEq)]
pub enum FakeStep {
    /// A `decide` answer: `(id, pYes, confidence)` per question; checked against the request as the real client checks it (C3).
    Decide(Vec<(String, f64, Option<f64>)>),
    /// A chat answer; its finish reason is read as Gemini's.
    Chat(FakeChat),
    /// A chat answer that ended as this kind, whatever its finish reason says (Claude C1 N9).
    ChatEnded(FakeChat, FinishKind),
    /// The call ends with this error after `attempts` attempts.
    Error {
        /// The error.
        error: ProviderError,
        /// The attempts the call made.
        attempts: u32,
    },
    /// The call ends with this error after these failed attempts, which its usage names (Claude C1 N14).
    Failed(ProviderError, Vec<AttemptFailure>),
    /// The step after a wait on the injected clock; the request's deadline still applies.
    Delay(Duration, Box<FakeStep>),
    /// No answer until the request's deadline, or ever.
    Silent,
}

impl FakeStep {
    /// A chat answer of one text part with default usage.
    #[must_use]
    pub fn chat(text: &str) -> Self {
        Self::Chat(FakeChat::text(text))
    }

    /// An error after one attempt.
    #[must_use]
    pub const fn err(error: ProviderError) -> Self {
        Self::Error { error, attempts: 1 }
    }

    /// `step` after `wait`.
    #[must_use]
    pub fn delay(wait: Duration, step: Self) -> Self {
        Self::Delay(wait, Box::new(step))
    }

    /// A decide answer giving every id in `ids` the probability `p_yes`, with Google's confidence `max(p, 1 - p)`.
    #[must_use]
    pub fn decide_all(ids: &[&str], p_yes: f64) -> Self {
        Self::Decide(
            ids.iter()
                .map(|id| ((*id).to_owned(), p_yes, Some(p_yes.max(1.0 - p_yes))))
                .collect(),
        )
    }
}

/// A scripted chat response.
#[derive(Debug, Clone, PartialEq)]
pub struct FakeChat {
    /// The model message's parts, in order; a thought is an empty text part carrying its `provider` value.
    pub parts: Vec<Part>,
    /// The usage reported (attempts at least 1).
    pub usage: Usage,
    /// The finish reason.
    pub finish: String,
}

impl FakeChat {
    /// One text part, `STOP`, and small complete usage.
    #[must_use]
    pub fn text(text: &str) -> Self {
        Self {
            parts: vec![Part::Text {
                text: text.to_owned(),
                provider: None,
            }],
            usage: Usage {
                input_tokens: Some(100),
                output_tokens: Some(2),
                total_tokens: Some(102),
                cached_input_tokens: Some(0),
                cache_write_tokens: None,
                attempts: 1,
                model_version: None,
                complete: true,
                service_tier: None,
                failures: Vec::new(),
            },
            finish: "STOP".to_owned(),
        }
    }

    /// The same answer with a `thoughtSignature` on its first part.
    #[must_use]
    pub fn signed(mut self, signature: &str) -> Self {
        if let Some(Part::Text { provider, .. }) = self.parts.first_mut() {
            *provider = Some(serde_json::json!({ "thoughtSignature": signature }));
        }
        self
    }
}

/// A request the fake received, with the body the real client would send for it.
#[derive(Debug, Clone, PartialEq)]
pub enum FakeRequest {
    /// A chat call.
    Call {
        /// The request as given.
        request: CallRequest,
        /// The `streamGenerateContent` body the Gemini client would send.
        body: Vec<u8>,
    },
    /// A `decide` call.
    Decide {
        /// The request as given.
        request: DecideRequest,
        /// The Decisions API body the Gemini client would send.
        body: Vec<u8>,
    },
}

impl FakeRequest {
    /// The body parsed as JSON.
    #[must_use]
    pub fn json(&self) -> Option<Value> {
        let body = match self {
            Self::Call { body, .. } | Self::Decide { body, .. } => body,
        };
        serde_json::from_slice(body).ok()
    }
}

type Estimate = Arc<dyn Fn(&CallRequest) -> u64 + Send + Sync>;
type Count = Arc<dyn Fn(&CallRequest) -> Result<u64, ProviderError> + Send + Sync>;

/// How the fake measures requests (Claude C1 N11); empty, it does as Gemini's client does.
#[derive(Default)]
struct Measures {
    estimate: Option<Estimate>,
    count: Option<Count>,
    counts_judged: bool,
    counted: Vec<CallRequest>,
}

impl std::fmt::Debug for Measures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Measures")
            .field("counted", &self.counted.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
struct State {
    script: VecDeque<FakeStep>,
    requests: Vec<FakeRequest>,
    capabilities: HashMap<String, ModelCapabilities>,
    measures: Measures,
}

/// The fake provider; clones share the script and the record.
#[derive(Clone)]
pub struct FakeProvider {
    state: Arc<Mutex<State>>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for FakeProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeProvider")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl FakeProvider {
    /// A fake with an empty script, waiting on `clock`.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            state: Arc::default(),
            clock,
        }
    }

    /// Adds steps at the end of the script.
    pub fn push(&self, steps: impl IntoIterator<Item = FakeStep>) {
        self.lock().script.extend(steps);
    }

    /// A test-only capability entry for `model`, over the shipped table (A2-A13).
    pub fn set_capabilities(&self, model: &str, capabilities: ModelCapabilities) {
        self.lock()
            .capabilities
            .insert(model.to_owned(), capabilities);
    }

    /// From now on this is the fake's own estimate of a request.
    pub fn estimate_with(&self, estimate: impl Fn(&CallRequest) -> u64 + Send + Sync + 'static) {
        self.lock().measures.estimate = Some(Arc::new(estimate));
    }

    /// From now on this is what the fake answers when it is asked to count a request.
    pub fn count_with(
        &self,
        count: impl Fn(&CallRequest) -> Result<u64, ProviderError> + Send + Sync + 'static,
    ) {
        self.lock().measures.count = Some(Arc::new(count));
    }

    /// From now on a judge's request is counted before it is sent.
    pub fn count_judged(&self) {
        self.lock().measures.counts_judged = true;
    }

    /// Every request the fake was asked to count, in order; none of them is in [`Self::requests`].
    #[must_use]
    pub fn counted(&self) -> Vec<CallRequest> {
        self.lock().measures.counted.clone()
    }

    /// Every request so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<FakeRequest> {
        self.lock().requests.clone()
    }

    /// How many scripted steps are left.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.lock().script.len()
    }

    /// Fails the test if a scripted step was never used.
    /// # Panics
    /// When steps are left.
    pub fn assert_done(&self) {
        let left = self.remaining();
        assert!(
            left == 0,
            "FakeProvider: {left} scripted step(s) never used"
        );
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records the request and takes its step; an unscripted call fails the test.
    fn take(&self, request: FakeRequest, what: &str) -> FakeStep {
        let mut state = self.lock();
        state.requests.push(request);
        let number = state.requests.len();
        let step = state.script.pop_front();
        drop(state);
        step.unwrap_or_else(|| panic!("FakeProvider: unscripted call #{number} ({what})"))
    }
}

/// How a step resolves once its delays are taken: the final step, or a timeout at the deadline.
async fn settle(
    clock: &dyn Clock,
    mut step: FakeStep,
    deadline: Option<Duration>,
) -> Option<FakeStep> {
    let mut left = deadline;
    loop {
        match step {
            FakeStep::Delay(wait, next) => {
                if let Some(limit) = left
                    && wait >= limit
                {
                    clock.sleep(limit).await;
                    return None;
                }
                clock.sleep(wait).await;
                left = left.map(|l| l.saturating_sub(wait));
                step = *next;
            }
            FakeStep::Silent => {
                match left {
                    Some(limit) => clock.sleep(limit).await,
                    None => std::future::pending::<()>().await,
                }
                return None;
            }
            other => return Some(other),
        }
    }
}

fn sent(usage: &UsageHandle) {
    usage.update(|u| u.attempts = 1);
}

fn failed(usage: &UsageHandle, failures: Vec<AttemptFailure>) {
    usage.update(|u| {
        u.attempts = u32::try_from(failures.len()).unwrap_or(u32::MAX);
        u.failures = failures;
    });
}

fn check_answers(
    request: &DecideRequest,
    answers: &[(String, f64, Option<f64>)],
) -> Result<DecideResponse, ProviderError> {
    let in_range = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
    let fits = answers.len() == request.questions.len()
        && answers
            .iter()
            .all(|(_, p, c)| in_range(*p) && c.is_none_or(in_range));
    let mut out = Vec::new();
    for q in &request.questions {
        let found = answers.iter().find(|(id, _, _)| *id == q.id);
        match (fits, found) {
            (true, Some((id, p_yes, confidence))) => out.push(DecideAnswer {
                id: id.clone(),
                p_yes: *p_yes,
                confidence: *confidence,
            }),
            _ => return Err(ProviderError::MalformedDecision),
        }
    }
    Ok(DecideResponse {
        answers: out,
        model_version: None,
    })
}

impl Provider for FakeProvider {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        self.lock()
            .capabilities
            .get(model)
            .copied()
            .unwrap_or_else(|| model::capabilities(model))
    }

    fn call(&self, request: CallRequest, pass: Pass) -> Call {
        let body = serde_json::to_vec(&request::request_body(&request)).unwrap_or_default();
        let deadline = request.deadline;
        let what = format!("call, model {}", request.model);
        let step = self.take(FakeRequest::Call { request, body }, &what);
        let usage = UsageHandle::of(pass);
        let (tx, rx) = mpsc::unbounded_channel();
        let clock = Arc::clone(&self.clock);
        let handle = usage.clone();
        let driver = async move {
            sent(&handle);
            let settled = settle(clock.as_ref(), step, deadline).await;
            let (settled, ended) = match settled {
                Some(FakeStep::ChatEnded(chat, kind)) => (Some(FakeStep::Chat(chat)), Some(kind)),
                other => (other, None),
            };
            let events = match settled {
                None => vec![Event::Error(ProviderError::Timeout)],
                Some(FakeStep::Chat(chat)) => {
                    let called = chat
                        .parts
                        .iter()
                        .any(|part| matches!(part, Part::ToolCall { .. }));
                    let mut events = Vec::new();
                    for (index, part) in chat.parts.into_iter().enumerate() {
                        match part {
                            Part::Text { text, provider } => {
                                if !text.is_empty() {
                                    events.push(Event::TextDelta {
                                        part_index: index,
                                        text,
                                    });
                                }
                                events.push(Event::PartEnd {
                                    part_index: index,
                                    provider,
                                });
                            }
                            Part::ToolCall {
                                call_id,
                                name,
                                args,
                                provider,
                            } => events.push(Event::ToolCall {
                                part_index: index,
                                call_id,
                                name,
                                args,
                                provider,
                            }),
                            Part::ToolResult { .. } => {}
                        }
                    }
                    let mut final_usage = chat.usage;
                    final_usage.attempts = final_usage.attempts.max(1);
                    handle.update(|u| *u = final_usage.clone());
                    events.push(Event::Usage(final_usage));
                    events.push(Event::Finished {
                        kind: ended.unwrap_or_else(|| response::finish_kind(&chat.finish, called)),
                        reason: chat.finish,
                    });
                    events
                }
                Some(FakeStep::Error { error, attempts }) => {
                    handle.update(|u| u.attempts = attempts);
                    vec![Event::Usage(handle.get()), Event::Error(error)]
                }
                Some(FakeStep::Failed(error, failures)) => {
                    failed(&handle, failures);
                    vec![Event::Usage(handle.get()), Event::Error(error)]
                }
                Some(other) => vec![Event::Error(ProviderError::InvalidRequest {
                    message: format!("FakeProvider: a call got {other:?}"),
                })],
            };
            for event in events {
                let _ = tx.send(event);
            }
        };
        Call {
            events: EventStream::new(rx, Box::pin(driver)),
            usage,
        }
    }

    fn count(&self, request: CallRequest, _looked: &Looked) -> Counted {
        let own = self.lock().measures.count.clone();
        let counted = own.map_or_else(
            || {
                let body = serde_json::to_vec(&request::request_body(&request));
                Ok(estimate_tokens(body.unwrap_or_default().len()))
            },
            |count| count(&request),
        );
        self.lock().measures.counted.push(request);
        Box::pin(std::future::ready(counted))
    }

    fn estimate(&self, request: &CallRequest) -> u64 {
        let own = self.lock().measures.estimate.clone();
        own.map_or_else(|| request_tokens(request), |estimate| estimate(request))
    }

    fn counts_judged(&self, _model: &str) -> bool {
        self.lock().measures.counts_judged
    }

    fn decide(&self, request: DecideRequest, pass: Pass) -> Decide {
        let usage = UsageHandle::of(pass);
        let body = decide::decide_body(&request).unwrap_or_default();
        let precheck = if self.capabilities(&request.model).decide {
            decide::check_request(&request)
        } else {
            Err(ProviderError::InvalidRequest {
                message: "model has no decide capability".to_owned(),
            })
        };
        if let Err(error) = precheck {
            self.lock()
                .requests
                .push(FakeRequest::Decide { request, body });
            return Decide {
                future: Box::pin(async move { Err(error) }),
                usage,
            };
        }
        let what = format!("decide, model {}", request.model);
        let deadline = Some(request.deadline);
        let step = self.take(
            FakeRequest::Decide {
                request: request.clone(),
                body,
            },
            &what,
        );
        let clock = Arc::clone(&self.clock);
        let handle = usage.clone();
        let future = async move {
            sent(&handle);
            match settle(clock.as_ref(), step, deadline).await {
                None => Err(ProviderError::Timeout),
                Some(FakeStep::Decide(answers)) => {
                    handle.update(|u| {
                        u.input_tokens = Some(100);
                        u.output_tokens = Some(0);
                        u.cached_input_tokens = Some(0);
                        u.total_tokens = Some(100);
                        u.complete = true;
                    });
                    check_answers(&request, &answers)
                }
                Some(FakeStep::Error { error, attempts }) => {
                    handle.update(|u| u.attempts = attempts);
                    Err(error)
                }
                Some(FakeStep::Failed(error, failures)) => {
                    failed(&handle, failures);
                    Err(error)
                }
                Some(other) => Err(ProviderError::InvalidRequest {
                    message: format!("FakeProvider: a decide call got {other:?}"),
                }),
            }
        };
        Decide {
            future: Box::pin(future),
            usage,
        }
    }
}
