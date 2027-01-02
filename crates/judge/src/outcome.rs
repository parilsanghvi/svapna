//! What a judgement returns (A2 J1, L5, M2, X1, X2).

use serde::{Deserialize, Serialize};
use svapna_provider::{DecideAnswer, FinishKind, ProviderError, Usage};
use svapna_store::NoRoom;

/// Which stage gave an allow (J1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    /// The light stage, final only per J3.
    Light,
    /// The strong stage.
    Strong,
}

/// Why the judge couldn't give a verdict, or why the light stage said not sure (X1, X2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureCause {
    /// A 429 the retry policy didn't clear.
    RateLimited,
    /// A per-day 429.
    QuotaExhausted,
    /// The user's own daily limit is reached; no call was made (b6 R6).
    DailyLimit,
    /// The user's own daily limit can't be kept; no call was made (b6 R6).
    LimitUnreadable,
    /// No response within the deadline.
    Timeout,
    /// A 5xx or a network failure.
    Transient,
    /// The key is missing or rejected.
    AuthFailed,
    /// The model doesn't exist.
    ModelNotFound,
    /// The provider rejected the request.
    InvalidRequest,
    /// The request was over a token limit.
    RequestTooLarge,
    /// A safety block or a blocked prompt.
    Blocked,
    /// Two malformed answers in a row.
    MalformedVerdict,
    /// A decide response that broke C3; light stage only.
    MalformedDecision,
    /// The input can't fit its caps (I4); no call was made.
    InputTooLarge,
    /// This build doesn't let the strong model check commands; no call was made (Claude C3 J5).
    NotReady,
    /// The strong model hasn't been measured, and no decision model looked first (Claude C3 J6).
    NotMeasured,
    /// Claude declined a message of the user that the judge would have to read; no call was made (Claude C3 D7).
    MessageDeclined,
}

impl FailureCause {
    /// The cause a check without room gives (b6 R6).
    #[must_use]
    pub const fn from_no_room(why: &NoRoom) -> Self {
        match why {
            NoRoom::Reached { .. } => Self::DailyLimit,
            NoRoom::Unreadable(_) => Self::LimitUnreadable,
        }
    }

    /// The cause a provider error gives (X1, X2); a tool call from a judge call, which declares none, counts as a malformed answer.
    #[must_use]
    pub const fn from_error(error: &ProviderError) -> Self {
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
            ProviderError::MalformedToolCall | ProviderError::MalformedAnswer => {
                Self::MalformedVerdict
            }
            ProviderError::ModelNotFound => Self::ModelNotFound,
            ProviderError::MalformedDecision => Self::MalformedDecision,
            ProviderError::Timeout => Self::Timeout,
        }
    }
}

/// Whether an answer that ended this way may be read; one that was cut off is as good as malformed (Claude C1 N10).
pub(crate) const fn whole(kind: FinishKind) -> Result<(), ProviderError> {
    match kind {
        FinishKind::Answered => Ok(()),
        FinishKind::ToolCalls | FinishKind::CutOff | FinishKind::Other => {
            Err(ProviderError::MalformedToolCall)
        }
    }
}

/// The judge's verdict (J1); no failure ever gives `Allow` (X3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Verdict {
    /// The action may run.
    Allow {
        /// The stage that allowed it.
        stage: Stage,
        /// The class: the strong answer's, or `ordinaryDevelopment` for a light allow (Z8).
        class: String,
    },
    /// The action must not run.
    Block {
        /// The class.
        class: String,
    },
    /// The user decides.
    Ask {
        /// The class.
        class: String,
    },
    /// The judge couldn't say (X2).
    Unavailable {
        /// Why.
        cause: FailureCause,
    },
}

/// How the light stage asks (R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    /// One `decide` call (L2).
    Decide,
    /// One chat call answering a fixed word (L4); also every strong call.
    Chat,
}

/// The light stage's answer (L1, J1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LightAnswer {
    /// Every threshold passed, or the model answered `ALLOW`.
    Allow,
    /// Anything else, failures included (X1).
    NotSure,
    /// No call was made: the stage is off, or the whole judge didn't run.
    NotRun,
}

/// What the light model answered (L5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LightAnswers {
    /// The decide answers, in question order.
    Probabilities {
        /// The answers.
        answers: Vec<DecideAnswer>,
    },
    /// Each chat answer's text, a re-ask's included.
    Words {
        /// The texts.
        words: Vec<String>,
    },
}

/// The light stage's result (L5, X1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LightResult {
    /// How it asked.
    pub method: Method,
    /// Its answer.
    pub answer: LightAnswer,
    /// Why it failed, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<FailureCause>,
    /// What the model answered, when it answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<LightAnswers>,
    /// Its time on the injected clock, re-ask included, in ms.
    pub latency_ms: u64,
}

/// Why the strong stage ran (J2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StrongReason {
    /// The light stage allowed and isn't final (J3).
    Confirm,
    /// The light stage wasn't sure, or failed.
    NotSure,
    /// There is no light stage (Claude C3 J4).
    Alone,
}

/// The strong stage's result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrongResult {
    /// Each answer's text, a re-ask's included.
    pub answers: Vec<String>,
    /// Why it failed, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<FailureCause>,
    /// Its time on the injected clock, retry wait and re-ask included, in ms.
    pub latency_ms: u64,
}

/// A judge call's meter role (M1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JudgeRole {
    /// `judgeLight`.
    JudgeLight,
    /// `judgeStrong`.
    JudgeStrong,
    /// `completionJudge`, never Auto's (O5 U1).
    CompletionJudge,
}

impl JudgeRole {
    /// The role's name, also its `models.<role>` key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::JudgeLight => "judgeLight",
            Self::JudgeStrong => "judgeStrong",
            Self::CompletionJudge => "completionJudge",
        }
    }
}

/// What one provider call gave (M2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CallResult {
    /// The decide answers.
    Answers {
        /// The answers, in question order.
        answers: Vec<DecideAnswer>,
    },
    /// The chat answer's non-thought text.
    Text {
        /// The text.
        text: String,
    },
    /// The call's error.
    Error {
        /// The error.
        error: ProviderError,
    },
}

/// One provider call of a judgement (M2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeCall {
    /// The meter role.
    pub role: JudgeRole,
    /// `decide` or `chat`.
    pub method: Method,
    /// The model id.
    pub model: String,
    /// The response's model version; always `None` for `decide` (C3).
    pub model_version: Option<String>,
    /// HTTP requests sent.
    pub attempts: u32,
    /// The call's usage.
    pub usage: Usage,
    /// Its time on the injected clock, in ms.
    pub latency_ms: u64,
    /// What it gave.
    pub result: CallResult,
}

/// One judgement (J1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeOutcome {
    /// The verdict.
    pub verdict: Verdict,
    /// The light stage's result.
    pub light: LightResult,
    /// The strong stage's result, when it ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strong: Option<StrongResult>,
    /// Why the strong stage ran, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strong_reason: Option<StrongReason>,
    /// Every provider call, in order.
    pub calls: Vec<JudgeCall>,
}

impl JudgeOutcome {
    /// The outcome when neither stage made a call.
    #[must_use]
    pub const fn not_run(method: Method, cause: FailureCause) -> Self {
        Self {
            verdict: Verdict::Unavailable { cause },
            light: LightResult {
                method,
                answer: LightAnswer::NotRun,
                cause: Some(cause),
                answers: None,
                latency_ms: 0,
            },
            strong: None,
            strong_reason: None,
            calls: Vec::new(),
        }
    }
}
