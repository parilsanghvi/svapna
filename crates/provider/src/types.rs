//! The normalised format shared by every provider (I2 to I4, I7, I8, E1).

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
pub use svapna_protocol::{AuthCause, PictureType};

/// Who a message is from (I2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// The user (or svapna speaking for the user).
    User,
    /// The model.
    Model,
    /// Tool results going back to the model.
    Tool,
}

/// One message of a conversation: a role and its parts, in order (I2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// Who the message is from.
    pub role: Role,
    /// The parts, in the order they arrived or were written.
    pub parts: Vec<Part>,
}

/// One message part (I2); `provider` holds what only the provider that made it reads: Claude's under the key `claude`, any other value is Gemini's (V11, Claude C1 N6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Part {
    /// Text; an empty one with a `provider` value keeps a lone or thought signature (G5, V10).
    Text {
        /// The text.
        text: String,
        /// Opaque provider data.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider: Option<Value>,
    },
    /// A complete tool call made by the model.
    ToolCall {
        /// svapna's own call id (I3, V19).
        call_id: String,
        /// The tool's name.
        name: String,
        /// The arguments: always a JSON object.
        args: Map<String, Value>,
        /// Opaque provider data.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider: Option<Value>,
    },
    /// The result of one tool call, going back to the model.
    ToolResult {
        /// The `callId` of the tool call this answers.
        call_id: String,
        /// The tool's name.
        name: String,
        /// What the tool produced.
        outcome: ToolOutcome,
        /// Opaque provider data.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider: Option<Value>,
    },
    /// A picture of a user message (b8 MG1).
    Picture {
        /// svapna's id for it.
        id: String,
        /// PNG or JPEG.
        media_type: PictureType,
        /// Its width in pixels.
        width: u32,
        /// Its height in pixels.
        height: u32,
        /// Its bytes, which are never part of a record (PN3).
        #[serde(skip)]
        data: PictureData,
    },
}

/// A picture's bytes in base64; never in a log (b8 PN3).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct PictureData(Arc<str>);

impl PictureData {
    /// Of bytes already in base64.
    #[must_use]
    pub fn new(base64: impl Into<Arc<str>>) -> Self {
        Self(base64.into())
    }

    /// The bytes, in base64.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PictureData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PictureData({} characters)", self.0.len())
    }
}

/// What a tool call produced (I2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ToolOutcome {
    /// The tool ran; `output` is any JSON value.
    Ok {
        /// The tool's output.
        output: Value,
    },
    /// The tool failed.
    Error {
        /// What went wrong.
        message: String,
    },
}

/// A tool the model may call (I1, G2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolDeclaration {
    /// The tool's name.
    pub name: String,
    /// What the tool does, for the model.
    pub description: String,
    /// The JSON schema of the tool's arguments, sent as given.
    pub parameters: Value,
}

/// One model call (I1).
#[derive(Debug, Clone, PartialEq)]
pub struct CallRequest {
    /// The model name, for example `gemini-helium`.
    pub model: String,
    /// The system instruction. Left out of the request when empty (V27).
    pub system: String,
    /// The conversation, oldest first.
    pub messages: Vec<Message>,
    /// The tools the model may call; left out of the request when empty (V27).
    pub tools: Vec<ToolDeclaration>,
    /// How failed attempts are retried (A2 C5, C7).
    pub retry: RetryPolicy,
    /// Each attempt's limit from sending to the parsed response (A2 C6); `None` keeps G7's timeouts.
    pub deadline: Option<Duration>,
    /// `generationConfig.thinkingConfig.thinkingLevel`; `None` sends no `generationConfig` (TH1).
    pub thinking_level: Option<String>,
    /// Asks for text only: `tools` is sent unchanged, and the model may call none (O3 E5).
    pub no_tool_calls: bool,
    /// What only a dream's calls set (D6 PV1).
    pub options: CallOptions,
}

/// A call's price tier (D6 C3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    /// The normal price.
    #[default]
    Standard,
    /// Half the price, slower, and refused when the provider is full.
    Flex,
}

impl CallRequest {
    fn has_pictures(&self) -> bool {
        let mut parts = self.messages.iter().flat_map(|message| &message.parts);
        parts.any(|part| matches!(part, Part::Picture { .. }))
    }

    /// The request with its text alone, every message in its place: what is counted as text (b8 CO2, CO3).
    #[must_use]
    pub fn without_pictures(&self) -> Cow<'_, Self> {
        if !self.has_pictures() {
            return Cow::Borrowed(self);
        }
        let mut text = self.clone();
        for message in &mut text.messages {
            let is_text = |part: &Part| !matches!(part, Part::Picture { .. });
            message.parts.retain(is_text);
        }
        Cow::Owned(text)
    }
}

impl Tier {
    /// The tier's wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Flex => "flex",
        }
    }

    /// The tier the provider names, if svapna knows it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        [Self::Standard, Self::Flex]
            .into_iter()
            .find(|tier| tier.as_str() == name)
    }
}

/// Settings most calls leave alone (D6 PV1); the default asks for nothing more, and on Gemini for no cache writes (GV CW1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallOptions {
    /// The tier asked for; the standard one isn't sent.
    pub tier: Tier,
    /// The most tokens the answer may take, thinking included.
    pub max_output_tokens: Option<u32>,
    /// How long the first byte may take; `None` keeps G7's limit.
    pub first_byte: Option<Duration>,
    /// The input as the caller counted it, so that it isn't counted again.
    pub counted_input: Option<u64>,
    /// The JSON schema the whole answer must follow (V2.5 D4 CA1).
    pub answer_schema: Option<&'static str>,
    /// The message from which on the model's own reasoning may be sent back (Claude C2 Q10).
    pub reasoning_from: usize,
    /// The message from which on Gemini wants a signature on each step's first call, also on one another provider made (Claude C4 H4); `None` when it holds no such call.
    pub signed_from: Option<usize>,
    /// Asks for the model's notes between its tool calls, where it has them (Claude C2 Q9).
    pub notes: bool,
    /// What the provider may keep for the next request (Claude C2 Q12).
    pub cache: CacheUse,
}

/// What of a request comes again in the next one: Claude keeps only what it is told to (Claude C2 Q12), Gemini keeps nothing unless it is a conversation (GV CW1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CacheUse {
    /// Nothing.
    #[default]
    Once,
    /// The system instruction.
    FixedInstructions,
    /// Everything: a conversation that grows.
    Conversation {
        /// The first message of the task before the current one.
        previous_task: usize,
        /// The first message of the current task.
        current_task: usize,
    },
}

/// How a call's failed attempts are retried (A2 C5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RetryPolicy {
    /// P1.3 E2 and E4, for every agent call.
    #[default]
    Standard,
    /// At most 2 attempts, the second only after a per-minute 429 with a delay of 60 s or less.
    Judge,
    /// One attempt, never retried or waited on.
    None,
}

/// Why a back-off started (I4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RetryReason {
    /// A per-minute 429 (E2).
    RateLimited,
    /// A 429 that could not be classified (E2).
    QuotaUnclear,
    /// A 5xx, a network failure or a first-byte timeout (E4).
    Transient,
}

/// Usage of one logical call (I4, I7, I8).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// The whole input: fresh, written to and read from the cache; null if no usage arrived.
    pub input_tokens: Option<u64>,
    /// The whole output, thinking included; null if no usage arrived.
    pub output_tokens: Option<u64>,
    /// Both together; null if no usage arrived.
    pub total_tokens: Option<u64>,
    /// The part of the input read from the cache (P1.5 C1): 0 when the answer's usage lacks it, null if none arrived.
    #[serde(default)]
    pub cached_input_tokens: Option<u64>,
    /// The part of the input written to the cache; `None` where the provider reports none (Claude C1 N12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u64>,
    /// HTTP requests sent for this call (V9), not counting `countTokens` (E3).
    pub attempts: u32,
    /// The model that answered, as the answer names it.
    pub model_version: Option<String>,
    /// False whenever the answer's end never arrived (V7).
    pub complete: bool,
    /// The tier that served the call (D6 C6); `None` when the answer didn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<Tier>,
    /// Each failed attempt, in order (P1.6 F1); for diagnostics only, never the window or the model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failures: Vec<AttemptFailure>,
}

/// One failed HTTP attempt (P1.6 F1); its text has been through the scrubber (V23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptFailure {
    /// The attempt's number, from 1.
    pub attempt: u32,
    /// The response's HTTP status; `None` when no response arrived.
    pub http_status: Option<u16>,
    /// What failed when it was not an error response.
    pub error_kind: Option<AttemptErrorKind>,
    /// The provider's name for the error, when the body had one (Claude C1 N14).
    pub provider_status: Option<String>,
    /// The provider's error message, when the body had one.
    pub provider_message: Option<String>,
    /// The server's delay after a temporary failure, for a caller that does its own waiting (D6 C7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
}

/// Why an attempt failed when no error response explains it (P1.6 F1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttemptErrorKind {
    /// The connection could not be made.
    Connect,
    /// The connection failed part way.
    Io,
    /// The request could not be built.
    Build,
    /// No response or first body byte within the first-byte timeout (G7).
    FirstByteTimeout,
    /// A 2xx whose body ended before its first byte.
    EmptyBody,
    /// No bytes for the idle timeout while streaming (G7).
    IdleTimeout,
    /// The stream ended before its final event (V7).
    StreamCut,
    /// The request's own deadline passed (A2 C6).
    Deadline,
    /// A stream data line that was not JSON (V26).
    BadStreamData,
    /// An error object inside the stream (G4).
    StreamError,
}

impl AttemptErrorKind {
    /// The kind's wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Connect => "connect",
            Self::Io => "io",
            Self::Build => "build",
            Self::FirstByteTimeout => "firstByteTimeout",
            Self::EmptyBody => "emptyBody",
            Self::IdleTimeout => "idleTimeout",
            Self::StreamCut => "streamCut",
            Self::Deadline => "deadline",
            Self::BadStreamData => "badStreamData",
            Self::StreamError => "streamError",
        }
    }
}

/// A stream event (I4): text, part ends, tool calls, `retrying`; `usage` once (V6); one `finished` or `error`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    /// Text belonging to the model message's part number `part_index`.
    TextDelta {
        /// The part this text belongs to.
        part_index: usize,
        /// The text.
        text: String,
    },
    /// Closes a text part with its `provider` value; with no `textDelta` first it is an empty part (V10).
    PartEnd {
        /// The part being closed.
        part_index: usize,
        /// Opaque provider data for the part.
        provider: Option<Value>,
    },
    /// A complete tool call; never partial arguments (N4).
    ToolCall {
        /// The part's position in the model message.
        part_index: usize,
        /// svapna's own call id.
        call_id: String,
        /// The tool's name.
        name: String,
        /// The arguments: always a JSON object.
        args: Map<String, Value>,
        /// Opaque provider data for the part.
        provider: Option<Value>,
    },
    /// A whole note of the model for the person watching; it is no part of the answer's text (Claude C2 S2).
    Note {
        /// The part it came as.
        part_index: usize,
        /// The note.
        text: String,
    },
    /// A back-off has started (V2).
    Retrying {
        /// The number of the attempt about to be sent (2 to 5).
        attempt: u32,
        /// How long the wait is, in seconds, to the millisecond.
        wait_seconds: f64,
        /// Why.
        reason: RetryReason,
    },
    /// The call's usage, just before the final event.
    Usage(Usage),
    /// The call ended normally.
    Finished {
        /// The provider's own word for how it ended (V21).
        reason: String,
        /// What that word means; code decides by this alone (Claude C1 N9, N10).
        kind: FinishKind,
    },
    /// The call failed.
    Error(ProviderError),
}

/// How an answer ended, the same for every provider (Claude C1 N9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FinishKind {
    /// A whole answer.
    Answered,
    /// The model wants its tool calls run.
    ToolCalls,
    /// The output limit cut it off.
    CutOff,
    /// Anything else.
    Other,
}

impl FinishKind {
    /// The kind's name in a record.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::ToolCalls => "toolCalls",
            Self::CutOff => "cutOff",
            Self::Other => "other",
        }
    }
}

/// What an account ran out of (Claude C2 X1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CreditCause {
    /// The spend limit its owner set.
    SpendLimit,
    /// The balance.
    Balance,
}

/// Which limit a too-large request hit (D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TooLargeLimit {
    /// The account's input tokens per minute for the model (TPM, I6).
    AccountTokensPerMinute,
}

/// A call's error (E1, D4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProviderError {
    /// A per-minute rate limit (E2, V3).
    RateLimited {
        /// The server's delay in seconds, or null when no response gave one.
        retry_after_seconds: Option<f64>,
    },
    /// The daily quota (or billing) is exhausted (E2, E5).
    QuotaExhausted,
    /// The request is too large for the limit named (E3, D4).
    RequestTooLarge {
        /// Which limit.
        limit: TooLargeLimit,
        /// The request's input tokens (counted, or estimated).
        input_tokens: u64,
        /// The limit's value.
        max: u64,
    },
    /// A temporary failure (E4, V7, V26).
    Transient,
    /// Gemini (or svapna's pre-send checks) refused the request (E5).
    InvalidRequest {
        /// What was wrong; never the request body, never the key (V30).
        message: String,
    },
    /// The key was missing or rejected (E1, K4).
    AuthFailed {
        /// Which.
        cause: AuthCause,
    },
    /// The model or the prompt was blocked (E6).
    Blocked {
        /// Gemini's reason, as Gemini named it.
        reason: String,
    },
    /// The model's tool call could not be used (E6, V20).
    MalformedToolCall,
    /// The model does not exist (E5).
    ModelNotFound,
    /// A decide response that doesn't answer exactly the questions asked, in range (A2 C3).
    MalformedDecision,
    /// The request's deadline passed (A2 C6).
    Timeout,
    /// The flex tier was asked for and is full (D6 C4).
    Overloaded,
    /// The account behind the key can't pay for more (Claude C2 X1).
    CreditExhausted {
        /// What ran out.
        cause: CreditCause,
    },
    /// The model's own earlier reasoning was refused (Claude C2 X1, C3 R3).
    ReasoningRejected {
        /// The message of the request that the provider named.
        message: Option<u32>,
    },
    /// The setting that asks for notes was refused (Claude C2 X1, C3 T2).
    SettingRefused,
    /// The request, or it and its answer, is over the model's context size (Claude C2 S4, X1).
    ChatTooLong,
    /// The model declined to answer (Claude C2 S4).
    Declined {
        /// The provider's name for the reason.
        category: Option<String>,
        /// The provider's own explanation.
        explanation: Option<String>,
    },
    /// The answer doesn't follow the asked format (Claude C2 S4).
    MalformedAnswer,
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RateLimited { .. } => f.write_str("rate limited"),
            Self::QuotaExhausted => f.write_str("quota exhausted"),
            Self::RequestTooLarge {
                input_tokens, max, ..
            } => write!(
                f,
                "request too large: {input_tokens} input tokens, limit {max}"
            ),
            Self::Transient => f.write_str("temporary provider failure"),
            Self::InvalidRequest { message } => write!(f, "invalid request: {message}"),
            Self::AuthFailed {
                cause: AuthCause::KeyMissing,
            } => f.write_str("no API key is stored"),
            Self::AuthFailed {
                cause: AuthCause::KeyRejected,
            } => f.write_str("the API key was rejected"),
            Self::AuthFailed {
                cause: AuthCause::KeyUnreadable,
            } => f.write_str("the API key could not be read"),
            Self::Blocked { reason } => write!(f, "blocked: {reason}"),
            Self::MalformedToolCall => f.write_str("malformed tool call"),
            Self::ModelNotFound => f.write_str("model not found"),
            Self::MalformedDecision => f.write_str("malformed decision"),
            Self::Timeout => f.write_str("the request timed out"),
            Self::Overloaded => f.write_str("the flex tier is full"),
            Self::CreditExhausted {
                cause: CreditCause::SpendLimit,
            } => f.write_str("the spend limit is reached"),
            Self::CreditExhausted {
                cause: CreditCause::Balance,
            } => f.write_str("the account has no credit left"),
            Self::ReasoningRejected { .. } => f.write_str("earlier reasoning was refused"),
            Self::SettingRefused => f.write_str("a setting was refused"),
            Self::ChatTooLong => f.write_str("the chat is too long for the model"),
            Self::Declined { .. } => f.write_str("the model declined"),
            Self::MalformedAnswer => f.write_str("the answer doesn't follow its format"),
        }
    }
}

impl std::error::Error for ProviderError {}

/// What a model supports, from the capability table (I6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags of the capability table (I6, A2 C4)"
)]
pub struct ModelCapabilities {
    /// Context size in tokens, if known.
    pub context_tokens: Option<u64>,
    /// Whether the model takes tool declarations.
    pub tools: bool,
    /// Whether the model takes image input.
    pub images: bool,
    /// Free-tier input tokens per minute, if known.
    pub input_tpm: Option<u64>,
    /// Whether the model answers `decide` calls (A2 C4).
    pub decide: bool,
    /// Whether the model answers chat calls (A2 C4).
    pub chat: bool,
    /// Whether the provider sells the half-price tier for it (Claude C1 N3).
    pub flex: bool,
    /// The most tokens one answer may take, if known (Claude C1 N3).
    pub max_output_tokens: Option<u32>,
    /// Its thinking levels, lowest first; empty when it has none (TH2).
    pub thinking_levels: &'static [&'static str],
    /// Its default thinking level (TH2).
    pub default_thinking_level: Option<&'static str>,
}
