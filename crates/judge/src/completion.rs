//! The completion judge (O5): one chat call with no tools, asking whether a task's change does what the user asked.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use svapna_policy::Change;
use svapna_provider::clock::BoxFuture;
use svapna_provider::sizes::text_tokens;
use svapna_provider::{
    CallRequest, Clock, Event, Message, Part, Provider, ProviderError, RetryPolicy, Role, Usage,
    provider_of,
};

pub use crate::completion_input::{
    COMPLETION_INPUT_VERSION, COMPLETION_MESSAGE_CAP, COMPLETION_MESSAGES_TOTAL, CheckLayer,
    CheckResult, CompletionCheck, CompletionDiff, CompletionFile, CompletionSpan, CompletionTask,
    FileContent, PATCH_CAP, PATCHES_TOTAL, SpanOrigin, render_completion,
};

use crate::completion_input;
use crate::config::{ConfigWarning, DEFAULT_JUDGE_STRONG, role};
use crate::meter::{MeterHandle, Metered};
use crate::outcome::{JudgeRole, whole};
use crate::render::cut;

/// The fixed prompt, the system instruction byte for byte (L3, K1).
pub const COMPLETION_PROMPT: &str = include_str!("../data/completion-prompt.txt");
/// The `models.completionJudge` key (R1).
pub const COMPLETION_JUDGE_KEY: &str = "models.completionJudge";
/// The thinking level (R6), sent whenever the model lists it.
pub const COMPLETION_THINKING_LEVEL: &str = "medium";
/// The deadline per attempt (K2).
pub const COMPLETION_DEADLINE: Duration = Duration::from_secs(60);
/// The re-ask's note (K6).
pub const COMPLETION_REASK_NOTE: &str = "[svapna harness note] Answer with exactly one line: DONE, or NOT_DONE followed by one space and your reasons, or UNSURE.";
/// The most estimated input tokens one request may have, whatever the model takes (K9).
pub const COMPLETION_INPUT_CEILING: u64 = 100_000;
/// How far over the limit svapna's own estimate must be before a provider that counts isn't asked (Claude C1 N11).
const SURELY_OVER: usize = 4;
/// The longest reasons kept, in Unicode scalar values (V3).
pub const REASONS_CAP: usize = 1_000;
/// The longest answer text kept for the call log (D3).
pub const LOGGED_ANSWER_CAP: usize = 4_000;

/// Whether the user's own daily quota leaves room for a call (K10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuotaState {
    /// It does, or no quota is set.
    Open,
    /// It is used up.
    UsedUp,
    /// It couldn't be read; the implementation writes the diagnostics line.
    Unreadable,
}

/// The quota check the gate passes in, asked before every call (K10).
pub trait CompletionQuota: Send + Sync {
    /// The quota's state now for `provider`'s calls.
    fn check(&self, provider: &str) -> BoxFuture<'_, QuotaState>;
}

/// Takes each provider call as it returns, before the next one starts (D3).
pub trait CompletionCalls: Send {
    /// `call` has returned.
    fn returned(&mut self, call: CompletionCall) -> BoxFuture<'_, ()>;
}

impl CompletionCalls for Vec<CompletionCall> {
    fn returned(&mut self, call: CompletionCall) -> BoxFuture<'_, ()> {
        self.push(call);
        Box::pin(std::future::ready(()))
    }
}

/// Why the judge couldn't run (V6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompletionCause {
    /// A 429 the retry didn't clear.
    RateLimited,
    /// A per-day 429, or the user's own quota.
    QuotaExhausted,
    /// No response within the deadline.
    Timeout,
    /// A 5xx, a network failure, a cut stream or an unreadable quota.
    Transient,
    /// The key is missing or rejected.
    AuthFailed,
    /// The model doesn't exist.
    ModelNotFound,
    /// The provider rejected the request.
    InvalidRequest,
    /// The request is over the input limit.
    RequestTooLarge,
    /// A safety block or a blocked prompt.
    Blocked,
    /// Two malformed answers, a tool call, or an answer with no parts.
    MalformedVerdict,
    /// This build doesn't let the model do this check (Claude C3 J5).
    NotReady,
}

impl CompletionCause {
    const fn from_error(error: &ProviderError) -> Self {
        match error {
            ProviderError::RateLimited { .. } => Self::RateLimited,
            ProviderError::QuotaExhausted | ProviderError::CreditExhausted { .. } => {
                Self::QuotaExhausted
            }
            ProviderError::RequestTooLarge { .. } | ProviderError::ChatTooLong => {
                Self::RequestTooLarge
            }
            ProviderError::Transient | ProviderError::Overloaded => Self::Transient,
            ProviderError::InvalidRequest { .. }
            | ProviderError::ReasoningRejected { .. }
            | ProviderError::SettingRefused => Self::InvalidRequest,
            ProviderError::AuthFailed { .. } => Self::AuthFailed,
            ProviderError::Blocked { .. } | ProviderError::Declined { .. } => Self::Blocked,
            ProviderError::ModelNotFound => Self::ModelNotFound,
            ProviderError::Timeout => Self::Timeout,
            ProviderError::MalformedToolCall
            | ProviderError::MalformedDecision
            | ProviderError::MalformedAnswer => Self::MalformedVerdict,
        }
    }
}

/// The judge's answer (V5); only a well-formed `DONE` gives `Done` (V7).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CompletionVerdict {
    /// The change does what the user asked.
    Done,
    /// It doesn't.
    NotDone {
        /// The judge's own words, cleaned and capped (V3, V4).
        reasons: String,
    },
    /// The judge couldn't tell.
    Unsure,
    /// There is no answer.
    CouldNotRun {
        /// Why.
        cause: CompletionCause,
    },
}

/// What one provider call gave, as the call log keeps it (D3).
#[derive(Debug, Clone, PartialEq)]
pub enum CompletionCallResult {
    /// The answer's non-thought text, capped.
    Text {
        /// The text.
        text: String,
    },
    /// The call's error.
    Error {
        /// The error.
        error: ProviderError,
    },
    /// An answer with a tool call or no parts (K5, K6).
    MalformedVerdict,
}

/// One provider call that sent a request (D3).
#[derive(Debug, Clone, PartialEq)]
pub struct CompletionCall {
    /// Whether it was the re-ask.
    pub re_ask: bool,
    /// The model id.
    pub model: String,
    /// The response's model version, if one arrived.
    pub model_version: Option<String>,
    /// HTTP requests sent.
    pub attempts: u32,
    /// Its time on the injected clock, in ms.
    pub latency_ms: u64,
    /// Its usage.
    pub usage: Usage,
    /// What it gave.
    pub result: CompletionCallResult,
}

/// One judgement (V5).
#[derive(Debug, Clone, PartialEq)]
pub struct CompletionOutcome {
    /// The verdict.
    pub verdict: CompletionVerdict,
    /// The model id, the configured one when no call was made.
    pub model: String,
    /// The newest model version a call gave.
    pub model_version: Option<String>,
    /// Every call that sent a request, in order.
    pub calls: Vec<CompletionCall>,
}

/// An answer: its parts as received, its non-thought text, and the parts' bytes (K4, K6, K9).
struct Answer {
    parts: Vec<Part>,
    text: String,
    bytes: usize,
}

/// The completion judge, with its model fixed for its life (R4).
#[derive(Clone)]
pub struct CompletionJudge {
    provider: Arc<dyn Provider>,
    clock: Arc<dyn Clock>,
    model: String,
    thinking_level: Option<String>,
    input_limit: u64,
    /// Whether it may ask at all (Claude C3 J5).
    is_ready: bool,
}

impl fmt::Debug for CompletionJudge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompletionJudge")
            .field("model", &self.model)
            .field("thinking_level", &self.thinking_level)
            .field("input_limit", &self.input_limit)
            .finish_non_exhaustive()
    }
}

/// Unicode 16.0's format characters (Cf) and line and paragraph separators (Zl, Zp).
const fn is_format_or_separator(c: char) -> bool {
    matches!(
        c,
        '\u{AD}'
            | '\u{600}'..='\u{605}'
            | '\u{61C}'
            | '\u{6DD}'
            | '\u{70F}'
            | '\u{890}'..='\u{891}'
            | '\u{8E2}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{110BD}'
            | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
    )
}

/// V3's reasons; `None` when nothing visible is left.
fn reasons(text: &str) -> Option<String> {
    let spaced: String = text
        .chars()
        .map(|c| {
            if c.is_control() || is_format_or_separator(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let trimmed = spaced.trim();
    (!trimmed.is_empty()).then(|| cut(trimmed, REASONS_CAP).0)
}

/// The verdict of a well-formed answer (V1); `None` when it is malformed (V2).
fn parse(text: &str) -> Option<CompletionVerdict> {
    let line = text.trim();
    if line.contains(['\n', '\r']) {
        return None;
    }
    match line {
        "DONE" => Some(CompletionVerdict::Done),
        "UNSURE" => Some(CompletionVerdict::Unsure),
        _ => line
            .strip_prefix("NOT_DONE ")
            .and_then(reasons)
            .map(|reasons| CompletionVerdict::NotDone { reasons }),
    }
}

fn is_thought(provider: Option<&Value>) -> bool {
    provider.and_then(|p| p.get("thought")) == Some(&Value::Bool(true))
}

fn user(text: &str) -> Message {
    Message {
        role: Role::User,
        parts: vec![Part::Text {
            text: text.to_owned(),
            provider: None,
        }],
    }
}

/// What a finished stream gave: the answer, or K5's and K6's malformed kinds as an error.
fn answer(
    parts: BTreeMap<usize, (String, Option<Value>)>,
    ending: Option<Result<(), ProviderError>>,
) -> Result<Answer, ProviderError> {
    ending.unwrap_or(Err(ProviderError::Transient))?;
    if parts.is_empty() {
        return Err(ProviderError::MalformedToolCall);
    }
    let text = parts
        .values()
        .filter(|(_, provider)| !is_thought(provider.as_ref()))
        .map(|(text, _)| text.as_str())
        .collect();
    let bytes = parts
        .values()
        .map(|(text, provider)| text.len() + provider.as_ref().map_or(0, |p| p.to_string().len()))
        .sum();
    Ok(Answer {
        parts: parts
            .into_values()
            .map(|(text, provider)| Part::Text { text, provider })
            .collect(),
        text,
        bytes,
    })
}

fn logged(answer: &Result<Answer, ProviderError>) -> CompletionCallResult {
    match answer {
        Ok(answer) => CompletionCallResult::Text {
            text: cut(&answer.text, LOGGED_ANSWER_CAP).0,
        },
        Err(ProviderError::MalformedToolCall) => CompletionCallResult::MalformedVerdict,
        Err(error) => CompletionCallResult::Error {
            error: error.clone(),
        },
    }
}

impl CompletionJudge {
    /// The judge for `models.completionJudge`'s set value, with its config warnings (R2, R3).
    #[must_use]
    pub fn from_config(
        model: Option<&str>,
        provider: Arc<dyn Provider>,
        clock: Arc<dyn Clock>,
    ) -> (Self, Vec<ConfigWarning>) {
        let mut warnings = Vec::new();
        let mut model = role(
            model,
            DEFAULT_JUDGE_STRONG,
            COMPLETION_JUDGE_KEY,
            &mut warnings,
        );
        if !provider.capabilities(&model).chat {
            warnings.push(ConfigWarning::NotAChatModel {
                key: COMPLETION_JUDGE_KEY.to_owned(),
            });
            DEFAULT_JUDGE_STRONG.clone_into(&mut model);
        }
        (Self::of(model, true, provider, clock), warnings)
    }

    /// The judge that asks `model`; one that isn't ready never does (Claude C3 J1, J5).
    #[must_use]
    pub fn of(
        model: String,
        is_ready: bool,
        provider: Arc<dyn Provider>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let capabilities = provider.capabilities(&model);
        Self {
            thinking_level: capabilities
                .thinking_levels
                .contains(&COMPLETION_THINKING_LEVEL)
                .then(|| COMPLETION_THINKING_LEVEL.to_owned()),
            input_limit: capabilities
                .context_tokens
                .map_or(COMPLETION_INPUT_CEILING, |t| {
                    t.min(COMPLETION_INPUT_CEILING)
                }),
            provider,
            clock,
            model,
            is_ready,
        }
    }

    /// The model the judge asks (R2).
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// K9's early check, before any blob is read: the outcome when the model may not be asked, or even the bare file list can't fit.
    #[must_use]
    pub fn too_large_early(
        &self,
        task: &CompletionTask,
        changes: &[Change],
    ) -> Option<CompletionOutcome> {
        if !self.is_ready {
            return Some(self.could_not_run(CompletionCause::NotReady));
        }
        self.over_limit(COMPLETION_PROMPT.len() + completion_input::least_bytes(task, changes))
            .then(|| self.could_not_run(CompletionCause::RequestTooLarge))
    }

    /// The outcome when no call was made (V5).
    #[must_use]
    pub fn could_not_run(&self, cause: CompletionCause) -> CompletionOutcome {
        self.outcome(CompletionVerdict::CouldNotRun { cause }, Vec::new())
    }

    /// The outcome `verdict` and the calls behind it make (V5).
    #[must_use]
    pub fn outcome(
        &self,
        verdict: CompletionVerdict,
        calls: Vec<CompletionCall>,
    ) -> CompletionOutcome {
        CompletionOutcome {
            verdict,
            model: self.model.clone(),
            model_version: calls.iter().rev().find_map(|c| c.model_version.clone()),
            calls,
        }
    }

    /// Judges one change (K); dropping the future cancels it, and a call already sent is still metered (K7, U1).
    pub async fn judge(
        &self,
        task: &CompletionTask,
        diff: &CompletionDiff,
        meter: &MeterHandle,
        quota: &dyn CompletionQuota,
    ) -> CompletionOutcome {
        let content = render_completion(task, diff);
        let mut calls = Vec::new();
        let verdict = self
            .judge_rendered(&content, meter, quota, &mut calls)
            .await;
        self.outcome(verdict, calls)
    }

    /// [`Self::judge`] on [`render_completion`]'s content; `calls` gets every call that returned, even when the future is dropped later (D3).
    pub async fn judge_rendered(
        &self,
        content: &str,
        meter: &MeterHandle,
        quota: &dyn CompletionQuota,
        calls: &mut dyn CompletionCalls,
    ) -> CompletionVerdict {
        self.ask(content, meter, quota, calls)
            .await
            .unwrap_or_else(|cause| CompletionVerdict::CouldNotRun { cause })
    }

    /// Whether this much text is over the limit without asking: for a provider that is asked for its count, only when it surely is.
    fn over_limit(&self, bytes: usize) -> bool {
        let least = if self.provider.counts_judged(&self.model) {
            bytes / SURELY_OVER
        } else {
            bytes
        };
        text_tokens(least) > self.input_limit
    }

    /// The call and its one re-ask (K6), each checked for size and quota first (K9, K10).
    async fn ask(
        &self,
        content: &str,
        meter: &MeterHandle,
        quota: &dyn CompletionQuota,
        calls: &mut dyn CompletionCalls,
    ) -> Result<CompletionVerdict, CompletionCause> {
        if !self.is_ready {
            return Err(CompletionCause::NotReady);
        }
        let mut messages = vec![user(content)];
        let mut bytes = COMPLETION_PROMPT.len() + content.len();
        for re_ask in [false, true] {
            if self.over_limit(bytes) {
                return Err(CompletionCause::RequestTooLarge);
            }
            match quota.check(provider_of(&self.model).as_str()).await {
                QuotaState::Open => {}
                QuotaState::UsedUp => return Err(CompletionCause::QuotaExhausted),
                QuotaState::Unreadable => return Err(CompletionCause::Transient),
            }
            let request = self.request(messages.clone());
            if self.provider.counts_judged(&self.model) {
                let counted = self.provider.count(request.clone()).await;
                let input = counted.map_err(|error| CompletionCause::from_error(&error))?;
                if input > self.input_limit {
                    return Err(CompletionCause::RequestTooLarge);
                }
            }
            let answer = self
                .call(request, re_ask, meter, calls)
                .await
                .map_err(|error| CompletionCause::from_error(&error))?;
            if let Some(verdict) = parse(&answer.text) {
                return Ok(verdict);
            }
            bytes += answer.bytes + COMPLETION_REASK_NOTE.len();
            messages.push(Message {
                role: Role::Model,
                parts: answer.parts,
            });
            messages.push(user(COMPLETION_REASK_NOTE));
        }
        Err(CompletionCause::MalformedVerdict)
    }

    fn request(&self, messages: Vec<Message>) -> CallRequest {
        CallRequest {
            model: self.model.clone(),
            system: COMPLETION_PROMPT.to_owned(),
            messages,
            tools: Vec::new(),
            retry: RetryPolicy::Judge,
            deadline: Some(COMPLETION_DEADLINE),
            thinking_level: self.thinking_level.clone(),
            no_tool_calls: false,
            options: svapna_provider::CallOptions::default(),
        }
    }

    /// One provider call, metered and listed (K1, K2, U1).
    async fn call(
        &self,
        request: CallRequest,
        re_ask: bool,
        meter: &MeterHandle,
        calls: &mut dyn CompletionCalls,
    ) -> Result<Answer, ProviderError> {
        let start = self.clock.now();
        let mut call = self.provider.call(request);
        let metered = Metered {
            handle: meter,
            role: JudgeRole::CompletionJudge,
            model: self.model.clone(),
            usage: call.usage.clone(),
        };
        let mut parts: BTreeMap<usize, (String, Option<Value>)> = BTreeMap::new();
        let mut ending = None;
        while let Some(event) = call.events.next().await {
            match event {
                Event::TextDelta { part_index, text } => {
                    parts.entry(part_index).or_default().0.push_str(&text);
                }
                Event::PartEnd {
                    part_index,
                    provider,
                } => parts.entry(part_index).or_default().1 = provider,
                Event::ToolCall { .. } => ending = Some(Err(ProviderError::MalformedToolCall)),
                Event::Finished { kind, .. } => {
                    ending.get_or_insert(whole(kind));
                }
                Event::Error(error) => ending = Some(Err(error)),
                Event::Note { .. } | Event::Retrying { .. } | Event::Usage(_) => {}
            }
        }
        drop(call);
        let latency = self.clock.now().saturating_sub(start);
        let usage = metered.usage.get();
        drop(metered);
        let answer = answer(parts, ending);
        if usage.attempts > 0 {
            let call = CompletionCall {
                re_ask,
                model: self.model.clone(),
                model_version: usage.model_version.clone(),
                attempts: usage.attempts,
                latency_ms: u64::try_from(latency.as_millis()).unwrap_or(u64::MAX),
                usage,
                result: logged(&answer),
            };
            calls.returned(call).await;
        }
        answer
    }
}
