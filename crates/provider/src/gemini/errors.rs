//! Classifying Gemini's error responses and in-stream errors (E2, E3, E5, G4, V3 to V5, V13, V16, V30).

use serde_json::Value;

use crate::scrub;
use crate::types::{AuthCause, ProviderError};

/// The `@type` of a quota failure detail.
const QUOTA_FAILURE: &str = "type.googleapis.com/google.rpc.QuotaFailure";
/// The `@type` of a retry-info detail.
const RETRY_INFO: &str = "type.googleapis.com/google.rpc.RetryInfo";
/// The `@type` of an error-info detail.
const ERROR_INFO: &str = "type.googleapis.com/google.rpc.ErrorInfo";
/// The error-info reason for a bad key (E5).
const API_KEY_INVALID: &str = "API_KEY_INVALID";

/// What kind of back-off a failure gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryClass {
    /// A per-minute 429 (E2).
    PerMinute,
    /// A 429 that names no window (E2).
    Unclear,
    /// A 5xx or a network failure (E4).
    Transient,
    /// No first byte in time (pol1 `TA1a`).
    Silent,
}

/// How one failed response is handled.
#[derive(Debug, Clone, PartialEq)]
pub enum Classified {
    /// The call ends with this error.
    Final(ProviderError),
    /// Back off and retry, honouring the server's delay if it gave one.
    Retry {
        /// The kind of back-off.
        class: RetryClass,
        /// The server's delay in seconds (`RetryInfo`, else `Retry-After`).
        server_delay: Option<f64>,
    },
    /// A per-minute input-token 429 with a limit (E3 after the fact, V13), checked against the input.
    InputTokenLimit {
        /// The violation's quota value.
        limit: u64,
        /// The server's delay in seconds.
        server_delay: Option<f64>,
    },
}

/// Classifies a non-2xx HTTP response (E2, E5, V5, V16); `key` is redacted from Gemini's text (V30).
#[must_use]
pub fn classify_http(status: u16, retry_after: Option<&str>, body: &[u8], key: &str) -> Classified {
    let error = parse_error_body(body);
    classify(status, error.as_ref(), retry_after, key)
}

/// The Decisions API's string `error.code`s for a safety block (A2 G4).
pub const DECISION_BLOCK_CODES: [&str; 5] = [
    "safety",
    "prohibited_content",
    "blocklist",
    "image_safety",
    "content_blocked",
];

/// Classifies a Decisions API error response (A2 G4): a 400 safety block by its string `code`, the rest as `classify_http`.
#[must_use]
pub fn classify_decide_http(
    status: u16,
    retry_after: Option<&str>,
    body: &[u8],
    key: &str,
) -> Classified {
    let error = parse_error_body(body);
    if status == 400
        && !has_reason(error.as_ref(), API_KEY_INVALID)
        && let Some(code) = error
            .as_ref()
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
        && DECISION_BLOCK_CODES.contains(&code)
    {
        return Classified::Final(ProviderError::Blocked {
            reason: code.to_owned(),
        });
    }
    classify(status, error.as_ref(), retry_after, key)
}

/// The longest Gemini error message kept for diagnostics, in characters (P1.6 F1).
const MAX_DETAIL_CHARS: usize = 1000;

/// Gemini's error `status` and `message` from an error body, scrubbed (P1.6 F1, V23).
#[must_use]
pub fn http_error_detail(body: &[u8], key: &str) -> (Option<String>, Option<String>) {
    error_detail(parse_error_body(body).as_ref(), key)
}

/// An error object's `status` and `message`, scrubbed (P1.6 F1, V23).
#[must_use]
pub fn error_detail(error: Option<&Value>, key: &str) -> (Option<String>, Option<String>) {
    let field = |name: &str| {
        error
            .and_then(|e| e.get(name))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| {
                let clean = scrub::scrub(s, key);
                match clean.char_indices().nth(MAX_DETAIL_CHARS) {
                    Some((cut, _)) => format!("{}…", &clean[..cut]),
                    None => clean,
                }
            })
    };
    (field("status"), field("message"))
}

/// Classifies an in-stream error object (G4) by its `code`, else its `status` name.
#[must_use]
pub fn classify_stream_error(error: &Value, key: &str) -> Classified {
    let status = error
        .get("code")
        .and_then(Value::as_u64)
        .and_then(|c| u16::try_from(c).ok())
        .or_else(|| {
            error
                .get("status")
                .and_then(Value::as_str)
                .map(status_for_name)
        })
        .unwrap_or(500);
    classify(status, Some(error), None, key)
}

/// The HTTP status for a Google RPC status name.
fn status_for_name(name: &str) -> u16 {
    match name {
        "INVALID_ARGUMENT" | "FAILED_PRECONDITION" | "OUT_OF_RANGE" => 400,
        "UNAUTHENTICATED" => 401,
        "PERMISSION_DENIED" => 403,
        "NOT_FOUND" => 404,
        "RESOURCE_EXHAUSTED" => 429,
        "UNAVAILABLE" => 503,
        "DEADLINE_EXCEEDED" => 504,
        _ => 500,
    }
}

/// The error object of `{ "error": {...} }`, or of the same inside a one-element array.
fn parse_error_body(body: &[u8]) -> Option<Value> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let value = match value {
        Value::Array(mut items) if !items.is_empty() => items.swap_remove(0),
        other => other,
    };
    value.get("error").cloned()
}

fn classify(
    status: u16,
    error: Option<&Value>,
    retry_after: Option<&str>,
    key: &str,
) -> Classified {
    // A 3xx (no redirects are followed, V16) and any unlisted status are `invalidRequest`.
    match status {
        400 if has_reason(error, API_KEY_INVALID) => key_rejected(),
        400 => Classified::Final(ProviderError::InvalidRequest {
            message: error
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
                .filter(|m| !m.is_empty())
                .map_or_else(|| "HTTP 400".to_owned(), |m| redact(m, key)),
        }),
        401 | 403 => key_rejected(),
        402 => Classified::Final(ProviderError::QuotaExhausted),
        404 => Classified::Final(ProviderError::ModelNotFound),
        429 => classify_429(error, retry_after),
        500 | 502 | 503 | 504 => Classified::Retry {
            class: RetryClass::Transient,
            server_delay: server_delay(error, retry_after),
        },
        _ => Classified::Final(unexpected_status(status)),
    }
}

fn key_rejected() -> Classified {
    Classified::Final(ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    })
}

fn unexpected_status(status: u16) -> ProviderError {
    ProviderError::InvalidRequest {
        message: format!("unexpected HTTP status {status}"),
    }
}

/// Replaces the key, literally or with any of its bytes encoded, with `[redacted]` (V30).
#[must_use]
pub fn redact(text: &str, key: &str) -> String {
    scrub::replace_key(text, key, "[redacted]")
}

fn details(error: Option<&Value>) -> impl Iterator<Item = &Value> {
    error
        .and_then(|e| e.get("details"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn detail_type(detail: &Value) -> Option<&str> {
    detail.get("@type").and_then(Value::as_str)
}

fn has_reason(error: Option<&Value>, reason: &str) -> bool {
    details(error).any(|d| {
        detail_type(d) == Some(ERROR_INFO)
            && d.get("reason").and_then(Value::as_str) == Some(reason)
    })
}

/// The server's delay: `RetryInfo.retryDelay` in the body, else `Retry-After` in seconds (V5).
fn server_delay(error: Option<&Value>, retry_after: Option<&str>) -> Option<f64> {
    details(error)
        .filter(|d| detail_type(d) == Some(RETRY_INFO))
        .find_map(|d| d.get("retryDelay").and_then(parse_duration))
        .or_else(|| retry_after.and_then(parse_seconds))
}

/// A protobuf JSON duration such as `"1.5s"`, in seconds to the millisecond (V2).
fn parse_duration(value: &Value) -> Option<f64> {
    match value {
        Value::String(s) => parse_seconds(s.trim().strip_suffix('s').unwrap_or(s)),
        Value::Number(n) => n
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(to_millis),
        _ => None,
    }
}

/// Non-negative seconds to the millisecond; HTTP dates are not read.
fn parse_seconds(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(to_millis)
}

fn to_millis(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0
}

/// Which window a quota name names.
fn names(text: &str, words: &[&str]) -> bool {
    let lower = text.to_ascii_lowercase();
    words.iter().any(|w| lower.contains(w))
}

fn names_day(text: &str) -> bool {
    names(text, &["perday", "per_day", "per-day"])
}

fn names_minute(text: &str) -> bool {
    names(text, &["perminute", "per_minute", "per-minute"])
}

fn names_input_tokens(text: &str) -> bool {
    names(text, &["inputtoken", "input_token", "input-token"])
}

/// A 429 (E2, E3, V4, V13): per-day beats per-minute; an input-token limit is checked against the input.
fn classify_429(error: Option<&Value>, retry_after: Option<&str>) -> Classified {
    let delay = server_delay(error, retry_after);
    let mut per_day = false;
    let mut per_minute = false;
    let mut input_limit: Option<Option<u64>> = None;
    for detail in details(error).filter(|d| detail_type(d) == Some(QUOTA_FAILURE)) {
        let violations = detail.get("violations").and_then(Value::as_array);
        for violation in violations.into_iter().flatten() {
            let id = violation
                .get("quotaId")
                .and_then(Value::as_str)
                .unwrap_or("");
            let metric = violation
                .get("quotaMetric")
                .and_then(Value::as_str)
                .unwrap_or("");
            if names_day(id) || names_day(metric) {
                per_day = true;
            }
            if names_minute(id) || names_minute(metric) {
                per_minute = true;
                if names_input_tokens(id) || names_input_tokens(metric) {
                    let limit = violation.get("quotaValue").and_then(quota_value);
                    input_limit = Some(match (input_limit.flatten(), limit) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    });
                }
            }
        }
    }
    if per_day {
        return Classified::Final(ProviderError::QuotaExhausted);
    }
    if let Some(Some(limit)) = input_limit {
        return Classified::InputTokenLimit {
            limit,
            server_delay: delay,
        };
    }
    Classified::Retry {
        class: if per_minute {
            RetryClass::PerMinute
        } else {
            RetryClass::Unclear
        },
        server_delay: delay,
    }
}

/// A quota value: a JSON integer, or an int64 as a string (proto3 JSON).
fn quota_value(value: &Value) -> Option<u64> {
    match value {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}
