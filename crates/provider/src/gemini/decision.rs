//! The Gemini Decisions client (A2 C1 to C8, G1 to G4): one JSON request, no streaming, retried as its policy says.

use std::sync::Arc;
use std::time::Duration;

use super::errors::{self, Classified, RetryClass};
use super::retry::{self, Next};
use super::{
    FIRST_BYTE_TIMEOUT, GeminiParts, MAX_DECIDE_BODY, MAX_ERROR_BODY, before_deadline,
    capabilities_of, failure, model, read_body, read_key, request, seconds_to_millis,
    transport_kind, within,
};
use crate::call::UsageHandle;
use crate::decide::{self, Decide, DecideRequest, DecideResponse};
use crate::transport::HttpRequest;
use crate::types::{AttemptErrorKind, AttemptFailure, ProviderError};

/// Starts one `decide` call; nothing is sent until the future is polled.
pub(super) fn start(parts: Arc<GeminiParts>, request: DecideRequest) -> Decide {
    let usage = UsageHandle::new();
    let driver = Driver {
        parts,
        request,
        usage: usage.clone(),
    };
    Decide {
        future: Box::pin(driver.run()),
        usage,
    }
}

struct Driver {
    parts: Arc<GeminiParts>,
    request: DecideRequest,
    usage: UsageHandle,
}

/// How one attempt ended.
enum Attempted {
    /// The call ends here.
    Ended(Result<DecideResponse, ProviderError>),
    /// It failed in a way a retry policy may retry, with the server's delay.
    Failed(RetryClass, Option<f64>),
}

fn invalid(message: &str) -> ProviderError {
    ProviderError::InvalidRequest {
        message: message.to_owned(),
    }
}

const fn transient() -> Attempted {
    Attempted::Failed(RetryClass::Transient, None)
}

/// A classified error response; G4 has no pre-send TPM check, so an input-token 429 is a per-minute one.
fn from_classified(classified: Classified) -> Attempted {
    match classified {
        Classified::Final(e) => Attempted::Ended(Err(e)),
        Classified::Retry {
            class,
            server_delay,
        } => Attempted::Failed(class, server_delay),
        Classified::InputTokenLimit { server_delay, .. } => {
            Attempted::Failed(RetryClass::PerMinute, server_delay)
        }
    }
}

impl Driver {
    fn record(&self, failure: AttemptFailure) {
        self.usage.update(|u| u.failures.push(failure));
    }

    async fn run(self) -> Result<DecideResponse, ProviderError> {
        let name = self.request.model.as_str();
        if !model::is_valid_model_name(name) {
            return Err(invalid("invalid model name"));
        }
        if !capabilities_of(&self.parts, name).decide {
            return Err(invalid("model has no decide capability"));
        }
        decide::check_request(&self.request)?;
        read_key(&self.parts)?;
        let body = decide::decide_body(&self.request)?;
        let clock = Arc::clone(&self.parts.clock);
        let mut attempts: u32 = 0;
        let mut last_delay = None;
        loop {
            let key = read_key(&self.parts)?;
            attempts += 1;
            self.usage.update(|u| u.attempts = attempts);
            let http = HttpRequest {
                method: "POST".to_owned(),
                path: request::DECISIONS_PATH.to_owned(),
                api_key: key,
                body: body.clone(),
            };
            let attempt = self.attempt(http, attempts);
            let (class, delay) =
                match before_deadline(clock.as_ref(), self.request.deadline, attempt).await {
                    None => {
                        self.record(failure(attempts, None, Some(AttemptErrorKind::Deadline)));
                        return Err(ProviderError::Timeout);
                    }
                    Some(Attempted::Ended(result)) => return result,
                    Some(Attempted::Failed(class, delay)) => (class, delay),
                };
            let step = retry::next(
                self.request.retry,
                class,
                delay,
                attempts,
                &mut last_delay,
                self.parts.jitter.as_ref(),
            );
            match step {
                Next::GiveUp(e) => return Err(e),
                Next::Wait(wait, _) => {
                    clock
                        .sleep(Duration::from_millis(seconds_to_millis(wait)))
                        .await;
                }
            }
        }
    }

    /// Sends one request and reads its whole response (G7's first-byte and idle timeouts still apply).
    async fn attempt(&self, http: HttpRequest, attempt: u32) -> Attempted {
        let key = http.api_key.clone();
        let clock = self.parts.clock.as_ref();
        let first_byte_deadline = clock.now() + FIRST_BYTE_TIMEOUT;
        let response =
            match within(clock, FIRST_BYTE_TIMEOUT, self.parts.transport.send(http)).await {
                Some(Ok(response)) => response,
                Some(Err(e)) => {
                    self.record(failure(attempt, None, Some(transport_kind(e))));
                    return transient();
                }
                None => {
                    self.record(failure(
                        attempt,
                        None,
                        Some(AttemptErrorKind::FirstByteTimeout),
                    ));
                    return transient();
                }
            };
        let status = response.status;
        let retry_after = response.header("retry-after").map(str::to_owned);
        let mut body = response.body;
        if (300..400).contains(&status) {
            self.record(failure(attempt, Some(status), None));
            return from_classified(errors::classify_decide_http(
                status,
                None,
                &[],
                key.expose(),
            ));
        }
        let ok = (200..300).contains(&status);
        let max = if ok { MAX_DECIDE_BODY } else { MAX_ERROR_BODY };
        let mut first_byte = None;
        let bytes = match read_body(
            clock,
            body.as_mut(),
            first_byte_deadline,
            &mut first_byte,
            max,
        )
        .await
        {
            Ok(bytes) => bytes,
            Err(kind) => {
                self.record(failure(attempt, Some(status), Some(kind)));
                // N3: a 2xx body cut after its first byte is never retried.
                if ok && first_byte.is_some() {
                    return Attempted::Ended(Err(ProviderError::Transient));
                }
                return transient();
            }
        };
        if ok {
            if bytes.is_empty() {
                self.record(failure(
                    attempt,
                    Some(status),
                    Some(AttemptErrorKind::EmptyBody),
                ));
                return transient();
            }
            let parsed = decide::parse_decision(&bytes, &self.request.questions);
            self.usage.update(|u| {
                u.complete = parsed.parsed;
                if parsed.has_usage {
                    u.input_tokens = parsed.input_tokens;
                    u.output_tokens = Some(0);
                    u.cached_input_tokens = Some(0);
                    u.total_tokens = parsed.total_tokens.or(parsed.input_tokens);
                } else {
                    u.input_tokens = None;
                    u.output_tokens = None;
                    u.cached_input_tokens = None;
                    u.total_tokens = None;
                }
            });
            return Attempted::Ended(parsed.result);
        }
        let (gemini_status, gemini_message) = errors::http_error_detail(&bytes, key.expose());
        self.record(AttemptFailure {
            attempt,
            http_status: Some(status),
            error_kind: None,
            gemini_status,
            gemini_message,
            retry_after_ms: None,
        });
        from_classified(errors::classify_decide_http(
            status,
            retry_after.as_deref(),
            &bytes,
            key.expose(),
        ))
    }
}
