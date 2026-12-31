//! What Claude's errors mean to svapna (Claude C2 X1 to X4), and what of their text may be kept.

use std::collections::HashMap;

use serde_json::Value;
use uuid::Uuid;

use super::request::NOTES_BETA;
use crate::retry::{RetryClass, give_up};
use crate::scrub;
use crate::secrets::{Hide, KeyPattern, Secrets, merged};
use crate::types::{AuthCause, CreditCause, ProviderError};
use crate::wire::parse_seconds;

/// The shape of a Claude key or login token.
pub const KEY_PATTERN: KeyPattern = KeyPattern {
    prefix: "sk-ant-",
    at_least: 4,
    allowed: |b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'),
};

const fn id(prefix: &'static str) -> KeyPattern {
    KeyPattern {
        prefix,
        at_least: 8,
        allowed: |b| b.is_ascii_alphanumeric(),
    }
}

/// The shapes of request, organisation and workspace ids; an id may be a UUID too.
const IDS: [KeyPattern; 3] = [id("req_"), id("org_"), id("wrkspc_")];

/// A shorter reasoning text says nothing, and hiding it would tear other words apart.
const WORTH_HIDING: usize = 4;

/// So many bytes in a row that also stand in a reasoning text are a piece of it.
const PIECE: usize = 20;

/// What Claude's own text may not carry on: secrets, ids, and the reasoning of the answer it came with (X3, CN3).
pub(super) struct Private<'a> {
    pub(super) secrets: &'a Secrets,
    pub(super) reasoning: &'a [String],
}

impl Hide for Private<'_> {
    fn ranges(&self, text: &str) -> Vec<(usize, usize)> {
        let mut found = self.secrets.ranges(text);
        found.extend(IDS.iter().flat_map(|shape| shape.ranges(text)));
        found.extend(uuids(text));
        let thoughts = self.reasoning.iter();
        for thought in thoughts.filter(|text| text.trim().len() >= WORTH_HIDING) {
            let places = text.match_indices(thought.as_str());
            found.extend(places.map(|(at, _)| (at, at + thought.len())));
        }
        found.extend(pieces(text, self.reasoning));
        merged(found)
    }
}

/// Where `text` repeats a piece of one of the reasoning texts.
fn pieces(text: &str, reasoning: &[String]) -> Vec<(usize, usize)> {
    let mut places: HashMap<&[u8], Vec<usize>> = HashMap::new();
    for (at, piece) in text.as_bytes().windows(PIECE).enumerate() {
        if text.is_char_boundary(at) {
            places.entry(piece).or_default().push(at);
        }
    }
    let thoughts = reasoning.iter().flat_map(|t| t.as_bytes().windows(PIECE));
    let starts = thoughts.filter_map(|piece| places.remove(piece)).flatten();
    starts
        .map(|at| (at, text.ceil_char_boundary(at + PIECE)))
        .collect()
}

fn uuids(text: &str) -> impl Iterator<Item = (usize, usize)> {
    let is_part = |c: char| c.is_ascii_hexdigit() || c == '-';
    let runs = text.split(move |c| !is_part(c));
    runs.filter(|run| run.len() == 36 && Uuid::try_parse(run).is_ok())
        .map(move |run| {
            let start = run.as_ptr().addr() - text.as_ptr().addr();
            (start, start + run.len())
        })
}

/// How a failed answer is handled.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Verdict {
    /// The call ends with this error.
    End(ProviderError),
    /// It is tried again, after the server's delay if it gave one.
    Again(RetryClass, Option<f64>),
}

/// The error object of Claude's body or stream event.
pub(super) fn error_of(body: &[u8]) -> Option<Value> {
    let mut body: Value = serde_json::from_slice(body).ok()?;
    body.get_mut("error").map(Value::take)
}

/// The error's type and message as diagnostics keep them (P1.6 F1).
pub(super) fn detail(
    error: Option<&Value>,
    private: &Private<'_>,
) -> (Option<String>, Option<String>) {
    let field = |name: &str| {
        let text = error?.get(name)?.as_str().filter(|text| !text.is_empty())?;
        Some(scrub::detail(&clean(text, private), private))
    };
    (field("type"), field("message"))
}

/// Claude's words without what they may not carry on.
pub(super) fn clean(text: &str, private: &Private<'_>) -> String {
    scrub::replace_key(text, private, "[redacted]")
}

/// Classifies an error response; `no_retry` is Claude's own word against trying again (X1, X2).
pub(super) fn classify(
    status: u16,
    error: Option<&Value>,
    retry_after: Option<&str>,
    no_retry: bool,
    private: &Private<'_>,
) -> Verdict {
    let class = match status {
        429 if is_spend_cap(error) => return Verdict::End(credit(CreditCause::SpendLimit)),
        429 => RetryClass::PerMinute,
        408 | 409 | 500 | 502 | 503 | 504 | 529 => RetryClass::Transient,
        _ => return Verdict::End(refusal(status, message_of(error), private)),
    };
    let delay = retry_after.and_then(parse_seconds);
    if no_retry {
        Verdict::End(give_up(class, delay))
    } else {
        Verdict::Again(class, delay)
    }
}

/// Classifies an error event inside a stream by its type (X1).
pub(super) fn classify_event(error: &Value, private: &Private<'_>) -> Verdict {
    let status = match error.get("type").and_then(Value::as_str) {
        Some("invalid_request_error") => 400,
        Some("authentication_error") => 401,
        Some("billing_error") => 402,
        Some("permission_error") => 403,
        Some("not_found_error") => 404,
        Some("request_too_large") => 413,
        Some("rate_limit_error") => 429,
        _ => 529,
    };
    classify(status, Some(error), None, false, private)
}

fn message_of(error: Option<&Value>) -> &str {
    let message = error.and_then(|error| error.get("message"));
    message.and_then(Value::as_str).unwrap_or_default()
}

fn is_spend_cap(error: Option<&Value>) -> bool {
    let code = error.and_then(|error| error.pointer("/details/error_code"));
    code.and_then(Value::as_str) == Some("enforced_spend_limit_reached")
}

const fn credit(cause: CreditCause) -> ProviderError {
    ProviderError::CreditExhausted { cause }
}

/// An answer that stays the same however often it is asked for; the rows of a 400 are tried in the spec's order (X1a).
fn refusal(status: u16, message: &str, private: &Private<'_>) -> ProviderError {
    const NO_BALANCE: &str = "Your credit balance is too low";
    const SPEND_LIMITS: [&str; 2] = [
        "You have reached your specified API usage limits",
        "You have reached your specified workspace API usage limits",
    ];
    match status {
        400 => {
            if let Some(message) = rejected_reasoning(message) {
                return ProviderError::ReasoningRejected { message };
            }
            if SPEND_LIMITS.iter().any(|start| message.starts_with(start)) {
                return credit(CreditCause::SpendLimit);
            }
            if message.starts_with(NO_BALANCE) {
                return credit(CreditCause::Balance);
            }
            if is_too_long(message) {
                return ProviderError::ChatTooLong;
            }
            if is_refused_setting(message) {
                return ProviderError::SettingRefused;
            }
            ProviderError::InvalidRequest {
                message: if message.is_empty() {
                    "HTTP 400".to_owned()
                } else {
                    clean(message, private)
                },
            }
        }
        401 | 403 => ProviderError::AuthFailed {
            cause: AuthCause::KeyRejected,
        },
        402 => credit(CreditCause::Balance),
        404 => ProviderError::ModelNotFound,
        413 => ProviderError::ChatTooLong,
        _ => ProviderError::InvalidRequest {
            message: format!("unexpected HTTP status {status}"),
        },
    }
}

/// `messages.N…: what is wrong` in its parts: the number, the rest of the path, and the text.
fn at_message(message: &str) -> Option<(u32, &str, &str)> {
    let (path, text) = message.strip_prefix("messages.")?.split_once(": ")?;
    let (number, rest) = path.split_once('.').unwrap_or((path, ""));
    Some((number.parse().ok()?, rest, text))
}

/// The message whose reasoning Claude refused, if that is what it says (X1, first row); the outer `None` is any other error.
#[expect(
    clippy::option_option,
    reason = "whether it is this error, and then which message it names"
)]
fn rejected_reasoning(message: &str) -> Option<Option<u32>> {
    let (number, path, text) = match at_message(message) {
        Some((number, path, text)) => (Some(number), path, text),
        None => (None, "", message),
    };
    let unquoted = text.split('"').next().unwrap_or_default();
    let is_modified = unquoted.contains("thinking`") && unquoted.contains("cannot be modified");
    let is_rejected = path.ends_with(".signature")
        || text.starts_with("Invalid `signature`")
        || text.starts_with("Invalid `data` in `redacted_thinking` block")
        || unquoted.contains("bound to a different conversation")
        || is_modified;
    is_rejected.then_some(number)
}

fn is_too_long(message: &str) -> bool {
    message.starts_with("prompt is too long")
        || message.starts_with("input length and `max_tokens` exceed context limit")
}

/// Whether Claude refused the setting or the beta that asks for notes.
fn is_refused_setting(message: &str) -> bool {
    let is_display = message.starts_with("thinking.") && message.contains("display");
    is_display || (at_message(message).is_none() && message.contains(NOTES_BETA))
}
