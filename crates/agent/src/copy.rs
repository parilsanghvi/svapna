//! What the user is told when a run stops (P1.4 L7, V3, C5, K2, H5); `error.kind` = `taskState.reason`.

use svapna_protocol::{ProviderId, StopReason};
use svapna_provider::{AuthCause, CreditCause, ProviderError, provider_of};

/// The stop reason of a provider error (L7); `malformedToolCall` never stops a run, mapped for totality.
#[must_use]
pub fn provider_reason(error: &ProviderError) -> StopReason {
    match error {
        ProviderError::QuotaExhausted | ProviderError::CreditExhausted { .. } => {
            StopReason::QuotaExhausted
        }
        ProviderError::RateLimited { .. } => StopReason::RateLimited,
        ProviderError::RequestTooLarge { .. } => StopReason::RequestTooLarge,
        ProviderError::AuthFailed { .. } => StopReason::AuthFailed,
        ProviderError::ModelNotFound => StopReason::ModelNotFound,
        ProviderError::Blocked { .. } => StopReason::Blocked,
        ProviderError::Declined { .. } => StopReason::Declined,
        ProviderError::ChatTooLong => StopReason::ContextLimit,
        ProviderError::InvalidRequest { .. }
        | ProviderError::MalformedToolCall
        | ProviderError::MalformedDecision
        | ProviderError::MalformedAnswer
        | ProviderError::ReasoningRejected { .. }
        | ProviderError::SettingRefused => StopReason::InvalidRequest,
        ProviderError::Transient | ProviderError::Timeout | ProviderError::Overloaded => {
            StopReason::Transient
        }
    }
}

/// The plain copy for a provider error (L7, H5); `model` is the model that was called.
#[must_use]
pub fn provider_copy(error: &ProviderError, model: &str) -> String {
    let name = provider_of(model).name();
    match error {
        ProviderError::QuotaExhausted => "Gemini's quota for this key is used up. A per-day limit resets at midnight Pacific time; try again later.".to_owned(),
        ProviderError::RateLimited { .. } => {
            format!("{name} is rate-limiting this key. Finished steps are kept. Wait a minute, then press Try again or send a message.")
        }
        ProviderError::RequestTooLarge {
            input_tokens, max, ..
        } => format!(
            "This request is too big for your account's per-minute token limit ({input_tokens} tokens over {max}). Start a new chat or ask about a smaller part."
        ),
        ProviderError::AuthFailed {
            cause: AuthCause::KeyMissing | AuthCause::KeyRejected,
        } => format!("The {name} key is missing or was rejected. Set it again."),
        ProviderError::AuthFailed {
            cause: AuthCause::KeyUnreadable,
        } => format!(
            "svapna couldn't read the {name} key from Windows Credential Manager. Press Try again, or set it again."
        ),
        ProviderError::ModelNotFound => {
            format!("{name} doesn't know the model {model}. Check models.wake in your config.")
        }
        ProviderError::Blocked { reason } => format!("{name} blocked this response ({reason})."),
        ProviderError::InvalidRequest { message } => {
            format!("{name} rejected the request: {message}.")
        }
        ProviderError::MalformedToolCall => {
            format!("{name} rejected the request: malformed tool call.")
        }
        ProviderError::MalformedDecision => {
            format!("{name} rejected the request: malformed decision.")
        }
        ProviderError::CreditExhausted {
            cause: CreditCause::SpendLimit,
        } => "Your spend limit on the Claude Console is reached.".to_owned(),
        ProviderError::CreditExhausted {
            cause: CreditCause::Balance,
        } => "The Claude Console has no credit left.".to_owned(),
        ProviderError::ChatTooLong => CONTEXT_LIMIT.to_owned(),
        ProviderError::Declined {
            explanation: Some(why),
            ..
        } => format!("{name} declined this request: {why}"),
        ProviderError::Declined { .. } => format!("{name} declined this request."),
        ProviderError::MalformedAnswer
        | ProviderError::ReasoningRejected { .. }
        | ProviderError::SettingRefused => format!("{name} rejected the request: {error}."),
        ProviderError::Transient | ProviderError::Timeout | ProviderError::Overloaded => {
            format!("{name} had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.")
        }
    }
}

/// The copy of a request Claude declined, when its own words are lost (Claude C3 D1).
pub const DECLINED: &str = "Claude declined this request. Write a new message to go on.";

/// The copy of a declined request, with the ways to go on (Claude C3 D1); `needs_gemini` when no other Claude model may.
#[must_use]
pub fn declined(explanation: Option<&str>, needs_gemini: bool, has_gemini: bool) -> String {
    let said = match explanation.map(|why| why.trim().trim_end_matches('.')) {
        Some(why) if why.ends_with(['!', '?']) => format!("Claude declined this request: {why}"),
        Some(why) if !why.is_empty() => format!("Claude declined this request: {why}."),
        _ => "Claude declined this request.".to_owned(),
    };
    let ways = match (needs_gemini, has_gemini) {
        (false, _) => "Write a new message, or switch to another model and press Continue.",
        (true, true) => "Write a new message, or switch to Gemini and press Continue.",
        (true, false) => "Write a new message to go on.",
    };
    format!("{said} {ways}")
}

/// The copy for a model the user picked that its provider doesn't know (Claude C3 W3).
#[must_use]
pub fn picked_unknown(model: &str) -> String {
    let name = provider_of(model).name();
    format!("{name} doesn't know the model {model}. Pick another model.")
}

/// The copy of a chat that has no model for want of any key (Claude C3 K6).
pub const NO_KEY: &str = "svapna needs an API key to answer. Set one for Gemini or Claude.";

/// A short phrase for a stop on a provider, completing "not run: the task stopped because" (L3).
#[must_use]
pub fn stop_phrase(reason: StopReason, provider: ProviderId) -> String {
    let name = provider.name();
    let phrase = match reason {
        StopReason::QuotaExhausted => return format!("{name}'s quota for this key is used up"),
        StopReason::RateLimited => return format!("{name} is rate-limiting this key"),
        StopReason::AuthFailed => return format!("the {name} key is missing or was rejected"),
        StopReason::ModelNotFound => return format!("{name} doesn't know the model"),
        StopReason::Blocked => return format!("{name} blocked the response"),
        StopReason::Declined => return format!("{name} declined the request"),
        StopReason::InvalidRequest => return format!("{name} rejected the request"),
        StopReason::Transient => {
            return format!("{name} had a problem or the connection dropped");
        }
        StopReason::RequestTooLarge => "the request was too big",
        StopReason::Layer1RetriesExhausted => "the model's tool calls kept failing validation",
        StopReason::ContextLimit => "the chat is too long",
        StopReason::RepeatedToolFailure => "the same tool call failed three times in a row",
        StopReason::UserStopped => "the user stopped it",
        StopReason::InterruptedByRestart => "svapna was restarted",
        StopReason::CommitFailed => "the task's commit failed",
        StopReason::OnboardingLimit => "the setup run reached its limit",
        StopReason::DailyLimit => return format!("the user's daily limit for {name} is reached"),
        StopReason::LimitUnreadable => {
            return format!("the user's daily limit for {name} can't be read");
        }
    };
    phrase.to_owned()
}

/// The `notRun` text for a call left unanswered by a stop (L3).
#[must_use]
pub fn not_run_stopped(reason: StopReason, provider: ProviderId) -> String {
    let phrase = stop_phrase(reason, provider);
    format!("not run: the task stopped because {phrase}")
}

/// The `notRun` text for a valid call of a turn that failed layer 1 (V2, G5).
#[must_use]
pub fn not_run_invalid_turn(malformation: Option<&str>) -> String {
    match malformation {
        Some(error) => format!("not run: another call in this turn was invalid ({error})"),
        None => "not run: another call in this turn was invalid".to_owned(),
    }
}

/// The layer 1 error for a turn the provider reported as malformed (V1, E6, V20).
#[must_use]
pub fn malformed_tool_call(provider: ProviderId) -> String {
    format!(
        "malformed tool call: {} could not read the call's name or arguments (for example, the arguments were not a JSON object)",
        provider.name()
    )
}

/// The copy of a user's Stop (P1.5 S4, T3).
pub const USER_STOPPED: &str = "You stopped this answer.";

/// The `notRun` text for a call a Stop left unanswered (P1.5 S3, D21).
pub const NOT_RUN_USER_STOPPED: &str = "not run: interrupted by the user";

/// The `notRun` text for a call a restart left unanswered (P1.5 R2).
pub const NOT_RUN_RESTART: &str = "not run: interrupted by a restart";

/// The copy of a `finish_task` whose commit failed (P2.5 C5); the task stays open.
#[must_use]
pub fn commit_failed(reason: &str) -> String {
    format!(
        "svapna couldn't commit this task's changes ({reason}). The task is still open: use Mark done or Close task to try again."
    )
}

/// The copy for the context limit (C5, H10).
pub const CONTEXT_LIMIT: &str = "This chat is too long to continue. Start a new chat.";

/// The copy of a setup run that reached a limit with no proposal (O7 R9).
pub const ONBOARDING_LIMIT: &str =
    "The setup run ended without a draft. You can run it again from this project's settings.";

/// The copy of a setup run that could not start (O7 H10).
pub const ONBOARDING_NOT_STARTED: &str =
    "The setup run couldn't start. You can run it again from this project's settings.";

/// As [`provider_copy`], for a setup run, whose chat takes no message (O7 R9).
#[must_use]
pub fn onboarding_provider_copy(error: &ProviderError, model: &str) -> String {
    let name = provider_of(model).name();
    match error {
        ProviderError::RateLimited { .. } => {
            format!(
                "{name} is rate-limiting this key. Wait a minute, then run the setup again from this project's settings."
            )
        }
        ProviderError::RequestTooLarge {
            input_tokens, max, ..
        } => format!(
            "The setup run's request was too big for your account's per-minute token limit ({input_tokens} tokens over {max}). You can run it again from this project's settings."
        ),
        ProviderError::Transient | ProviderError::Timeout | ProviderError::Overloaded => {
            format!(
                "{name} had a problem or the connection dropped, so the setup run stopped. You can run it again from this project's settings."
            )
        }
        _ => provider_copy(error, model),
    }
}

/// As [`layer1_exhausted`], for a setup run (O7 R9).
#[must_use]
pub fn onboarding_layer1_exhausted(error: &str) -> String {
    format!(
        "The model's tool calls kept failing validation, so the setup run stopped. The last error was: {error}. You can run it again from this project's settings."
    )
}

/// As [`repeated_failure`], for a setup run (O7 R9).
#[must_use]
pub fn onboarding_repeated_failure(name: &str, args: &str) -> String {
    format!(
        "The same tool call failed three times in a row ({name} {args}), so the setup run stopped. You can run it again from this project's settings."
    )
}

/// The copy for layer 1 exhaustion, naming the last validation error (V3).
#[must_use]
pub fn layer1_exhausted(error: &str) -> String {
    format!(
        "The model's tool calls kept failing validation, so svapna stopped. The last error was: {error}. Send a message to try again."
    )
}

/// The copy for the repeated-failure breaker, naming the call (K2).
#[must_use]
pub fn repeated_failure(name: &str, args: &str) -> String {
    format!(
        "The same tool call failed three times in a row ({name} {args}), so svapna stopped. Send a message to keep going."
    )
}
