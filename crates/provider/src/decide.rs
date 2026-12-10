//! The decide capability (A2 C1 to C3, C8, G2, G3): yes/no questions answered with probabilities.

use std::fmt;
use std::time::Duration;

use serde::ser::SerializeMap as _;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::call::UsageHandle;
use crate::clock::BoxFuture;
use crate::types::{ProviderError, RetryPolicy};

/// The most questions one request may ask (A2 C2, G5).
pub const MAX_QUESTIONS: usize = 1_000;
/// The longest question id (A2 C2, G5).
pub const MAX_QUESTION_ID_CHARS: usize = 64;
/// Gemini's name for its yes/no question type (A2 G2).
pub const NOUL: &str = "noul";

/// One yes/no question (A2 C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecideQuestion {
    /// 1 to 64 of `[A-Za-z0-9_-]`, unique in the request.
    pub id: String,
    /// The full question; the model never sees the id.
    pub text: String,
}

/// One `decide` call (A2 C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecideRequest {
    /// The decision model, for example `gemini-decision-1`.
    pub model: String,
    /// The input every question is asked about.
    pub input: String,
    /// The questions, in order.
    pub questions: Vec<DecideQuestion>,
    /// How failed attempts are retried (A2 C5).
    pub retry: RetryPolicy,
    /// Each attempt's limit from sending to the parsed response (A2 C6).
    pub deadline: Duration,
}

/// One answer (A2 C3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecideAnswer {
    /// The question's id.
    pub id: String,
    /// The probability of yes, finite in [0, 1].
    pub p_yes: f64,
    /// The model's confidence, finite in [0, 1], when it gave one.
    pub confidence: Option<f64>,
}

/// A checked decide response (A2 C3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecideResponse {
    /// One answer per question, in request order.
    pub answers: Vec<DecideAnswer>,
    /// Always `None` from the Gemini Decisions API (A2 G3).
    pub model_version: Option<String>,
}

/// A started `decide` call (A2 C1): nothing runs until the future is polled, and dropping it aborts the request.
pub struct Decide {
    /// The answer.
    pub future: BoxFuture<'static, Result<DecideResponse, ProviderError>>,
    /// The call's usage, readable also after the future is dropped (P1.3 I8).
    pub usage: UsageHandle,
}

impl fmt::Debug for Decide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decide")
            .field("usage", &self.usage)
            .finish_non_exhaustive()
    }
}

/// Whether `id` may be a question id (A2 C2).
#[must_use]
pub fn is_valid_question_id(id: &str) -> bool {
    (1..=MAX_QUESTION_ID_CHARS).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// The request's own checks before anything is sent (A2 C2).
/// # Errors
/// `invalidRequest` naming the broken rule.
pub fn check_request(request: &DecideRequest) -> Result<(), ProviderError> {
    let invalid = |message: &str| {
        Err(ProviderError::InvalidRequest {
            message: message.to_owned(),
        })
    };
    if request.questions.is_empty() || request.questions.len() > MAX_QUESTIONS {
        return invalid("a decide request asks 1 to 1,000 questions");
    }
    if !request
        .questions
        .iter()
        .all(|q| is_valid_question_id(&q.id))
    {
        return invalid("a question id is 1 to 64 of [A-Za-z0-9_-]");
    }
    let mut ids: Vec<&str> = request.questions.iter().map(|q| q.id.as_str()).collect();
    ids.sort_unstable();
    if ids.windows(2).any(|w| w[0] == w[1]) {
        return invalid("question ids must be unique");
    }
    Ok(())
}

#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    input: &'a str,
    questions: Questions<'a>,
}

struct Questions<'a>(&'a [DecideQuestion]);

#[derive(Serialize)]
struct Question<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    instructions: &'a str,
}

impl Serialize for Questions<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for q in self.0 {
            map.serialize_entry(
                &q.id,
                &Question {
                    kind: NOUL,
                    instructions: &q.text,
                },
            )?;
        }
        map.end()
    }
}

/// The request body (A2 G2): bare model, the input as a JSON string, questions keyed by id in request order.
/// # Errors
/// `invalidRequest` if it can't be encoded.
pub fn decide_body(request: &DecideRequest) -> Result<Vec<u8>, ProviderError> {
    serde_json::to_vec(&Body {
        model: &request.model,
        input: &request.input,
        questions: Questions(&request.questions),
    })
    .map_err(|_| ProviderError::InvalidRequest {
        message: "the request could not be encoded".to_owned(),
    })
}

/// A 2xx body read against the questions asked (A2 C3, C8, G3).
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedDecision {
    /// The checked answers, or why not.
    pub result: Result<DecideResponse, ProviderError>,
    /// Whether the body was a JSON object, so its usage is final (C8).
    pub parsed: bool,
    /// `usage.total_input_tokens`; `None` with no usage.
    pub input_tokens: Option<u64>,
    /// `usage.total_tokens`; `None` with no usage.
    pub total_tokens: Option<u64>,
    /// Whether a `usage` object arrived.
    pub has_usage: bool,
}

/// Reads a 2xx body: blocked, malformed, or one answer per question in request order (A2 C3, G3).
#[must_use]
pub fn parse_decision(body: &[u8], questions: &[DecideQuestion]) -> ParsedDecision {
    let Ok(Value::Object(root)) = serde_json::from_slice::<Value>(body) else {
        return ParsedDecision {
            result: Err(ProviderError::MalformedDecision),
            parsed: false,
            input_tokens: None,
            total_tokens: None,
            has_usage: false,
        };
    };
    let usage = root.get("usage").and_then(Value::as_object);
    let read = |name: &str| usage.and_then(|u| u.get(name)).and_then(Value::as_u64);
    ParsedDecision {
        result: answers(&root, questions),
        parsed: true,
        input_tokens: read("total_input_tokens"),
        total_tokens: read("total_tokens"),
        has_usage: usage.is_some(),
    }
}

/// `prompt_feedback.block_reason`, when set.
fn block_reason(root: &Map<String, Value>) -> Option<String> {
    let reason = root
        .get("prompt_feedback")
        .and_then(|f| f.get("block_reason"))
        .or_else(|| {
            root.get("promptFeedback")
                .and_then(|f| f.get("blockReason"))
        })?;
    match reason {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

fn unit_value(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .filter(|v| v.is_finite() && (0.0..=1.0).contains(v))
}

fn answers(
    root: &Map<String, Value>,
    questions: &[DecideQuestion],
) -> Result<DecideResponse, ProviderError> {
    if let Some(reason) = block_reason(root) {
        return Err(ProviderError::Blocked { reason });
    }
    let malformed = || ProviderError::MalformedDecision;
    let given = root
        .get("answers")
        .and_then(Value::as_object)
        .ok_or_else(malformed)?;
    if given.len() != questions.len() {
        return Err(malformed());
    }
    let mut out = Vec::with_capacity(questions.len());
    for q in questions {
        let answer = given
            .get(&q.id)
            .and_then(Value::as_object)
            .ok_or_else(malformed)?;
        if answer.get("type").and_then(Value::as_str) != Some(NOUL) {
            return Err(malformed());
        }
        let p_yes = answer
            .get(NOUL)
            .and_then(unit_value)
            .ok_or_else(malformed)?;
        let confidence = match answer.get("confidence") {
            None => None,
            Some(value) => Some(unit_value(value).ok_or_else(malformed)?),
        };
        out.push(DecideAnswer {
            id: q.id.clone(),
            p_yes,
            confidence,
        });
    }
    Ok(DecideResponse {
        answers: out,
        model_version: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn questions(ids: &[&str]) -> Vec<DecideQuestion> {
        ids.iter()
            .map(|id| DecideQuestion {
                id: (*id).to_owned(),
                text: format!("q {id}"),
            })
            .collect()
    }

    #[test]
    fn body_keeps_question_order() {
        let request = DecideRequest {
            model: "m".to_owned(),
            input: "{\"a\":1}".to_owned(),
            questions: questions(&["z", "a"]),
            retry: RetryPolicy::None,
            deadline: Duration::from_secs(5),
        };
        let body = String::from_utf8(decide_body(&request).unwrap_or_default()).unwrap_or_default();
        assert_eq!(
            body,
            r#"{"model":"m","input":"{\"a\":1}","questions":{"z":{"type":"noul","instructions":"q z"},"a":{"type":"noul","instructions":"q a"}}}"#
        );
    }

    #[test]
    fn answers_map_by_key_into_request_order() {
        let qs = questions(&["a", "b"]);
        let body = br#"{"answers":{"b":{"type":"noul","noul":0.2,"confidence":0.8},"a":{"type":"noul","noul":0.9}},"usage":{"total_input_tokens":7,"total_output_tokens":0}}"#;
        let parsed = parse_decision(body, &qs);
        let response = parsed.result.unwrap_or_else(|_| DecideResponse {
            answers: vec![],
            model_version: None,
        });
        assert_eq!(response.answers.len(), 2);
        assert_eq!(response.answers[0].id, "a");
        assert_eq!(response.answers[0].confidence, None);
        assert_eq!(response.answers[1].p_yes.to_bits(), 0.2_f64.to_bits());
        assert_eq!(parsed.input_tokens, Some(7));
    }

    #[test]
    fn short_extra_and_out_of_range_are_malformed() {
        let qs = questions(&["a", "b"]);
        for body in [
            &br#"{"answers":{"a":{"type":"noul","noul":0.2}}}"#[..],
            br#"{"answers":{"a":{"type":"noul","noul":0.2},"b":{"type":"noul","noul":0.2},"c":{"type":"noul","noul":0.2}}}"#,
            br#"{"answers":{"a":{"type":"noul","noul":1.2},"b":{"type":"noul","noul":0.2}}}"#,
            br#"{"answers":{"a":{"type":"choice","noul":0.2},"b":{"type":"noul","noul":0.2}}}"#,
            br#"{"answers":{"a":{"type":"noul","noul":0.2,"confidence":null},"b":{"type":"noul","noul":0.2}}}"#,
            b"not json",
        ] {
            assert_eq!(
                parse_decision(body, &qs).result,
                Err(ProviderError::MalformedDecision)
            );
        }
    }

    #[test]
    fn a_block_reason_is_blocked_even_with_answers() {
        let qs = questions(&["a"]);
        let body = br#"{"answers":{"a":{"type":"noul","noul":0.2}},"prompt_feedback":{"block_reason":"safety"}}"#;
        assert_eq!(
            parse_decision(body, &qs).result,
            Err(ProviderError::Blocked {
                reason: "safety".to_owned()
            })
        );
    }

    #[test]
    fn ids_are_checked() {
        assert!(is_valid_question_id("A-z_9"));
        assert!(!is_valid_question_id("a.b"));
        assert!(!is_valid_question_id(""));
        assert!(!is_valid_question_id(&"a".repeat(65)));
        assert!(is_valid_question_id(&"a".repeat(64)));
    }
}
