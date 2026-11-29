//! Classifying Gemini's error responses and in-stream error objects (E2,
//! E3 after the fact, E5, G4, V3 to V5, V13, V16, V30).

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
    /// A per-minute input-token 429 with a limit (E3 after the fact, V13):
    /// `requestTooLarge` if the limit is below the request's input,
    /// otherwise a per-minute rate limit.
    InputTokenLimit {
        /// The violation's quota value.
        limit: u64,
        /// The server's delay in seconds.
        server_delay: Option<f64>,
    },
}

/// Classifies a non-2xx HTTP response (E2, E5, V5, V16). `retry_after` is
/// the `Retry-After` header, `body` the full error body, `key` the key to
/// redact from Gemini's text (V30).
#[must_use]
pub fn classify_http(status: u16, retry_after: Option<&str>, body: &[u8], key: &str) -> Classified {
    let error = parse_error_body(body);
    classify(status, error.as_ref(), retry_after, key)
}

/// Classifies an error object that arrived inside a stream (G4), by its
/// `code`, or its `status` name when it has no code.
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

/// The error object of an error body: `{ "error": {...} }`, or the same
/// inside a one-element array.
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
    // A 3xx (no redirects are followed, V16) and any status not listed
    // below are `invalidRequest` with the status code.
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

/// Replaces the key, in any of its encoded forms, with `[redacted]` (V30).
#[must_use]
pub fn redact(text: &str, key: &str) -> String {
    let mut out = text.to_owned();
    for form in scrub::key_forms(key) {
        out = out.replace(form.as_str(), "[redacted]");
    }
    out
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

/// The server's delay: `RetryInfo.retryDelay` in the body, else the
/// `Retry-After` header in seconds (V5).
fn server_delay(error: Option<&Value>, retry_after: Option<&str>) -> Option<f64> {
    details(error)
        .filter(|d| detail_type(d) == Some(RETRY_INFO))
        .find_map(|d| d.get("retryDelay").and_then(parse_duration))
        .or_else(|| retry_after.and_then(parse_seconds))
}

/// A protobuf JSON duration such as `"1.5s"` or `"30s"`, in seconds to the
/// millisecond (V2).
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

/// A non-negative number of seconds, to the millisecond. HTTP dates are not
/// read.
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

/// A 429 (E2, E3, V4, V13): per-day wins over per-minute; a per-minute
/// input-token violation with a limit is checked against the request's
/// input; a per-minute one backs off; anything else is unclear.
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
