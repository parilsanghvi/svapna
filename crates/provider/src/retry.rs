//! What follows a failed attempt under each retry policy (E2, E4, V1 to V4; A2 C5).

use crate::clock::Jitter;
use crate::types::{ProviderError, RetryPolicy, RetryReason};

/// Attempts in total when the latest failure is a 429 (E2, V1).
pub const MAX_ATTEMPTS_429: u32 = 5;
/// Attempts in total when the latest failure is a 5xx or network failure (E4, V1, pol1 TA1).
pub const MAX_ATTEMPTS_TRANSIENT: u32 = 5;
/// Attempts in total when the latest failure is an answer that never began (pol1 `TA1a`).
pub const MAX_ATTEMPTS_SILENT: u32 = 4;
/// The longest server delay honoured, in seconds (E2).
pub const MAX_SERVER_DELAY_SECONDS: f64 = 300.0;
/// The cap of the jittered back-off window, in seconds (E2).
pub const MAX_BACKOFF_SECONDS: f64 = 60.0;
/// The judge policy's attempts in total (A2 C5).
pub const JUDGE_MAX_ATTEMPTS: u32 = 2;
/// The longest server delay the judge policy waits, and its wait when none was given, in seconds (A2 C5).
pub const JUDGE_MAX_WAIT_SECONDS: f64 = 60.0;

/// The jittered back-off window in seconds for retry `n` (1 for the second attempt) (E2).
#[must_use]
pub fn backoff_window(retry: u32) -> f64 {
    let exponent = i32::try_from(retry.clamp(1, 16)).unwrap_or(16);
    (2.0_f64 * 2.0_f64.powi(exponent - 1)).min(MAX_BACKOFF_SECONDS)
}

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

/// The step after a failed attempt.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// The call ends with this error.
    GiveUp(ProviderError),
    /// Wait this many seconds, then send attempt `attempts + 1`.
    Wait(f64, RetryReason),
}

/// The error when retries for `class` run out under the standard policy (E2, E4, V3, V4).
#[must_use]
pub fn give_up(class: RetryClass, server_delay: Option<f64>) -> ProviderError {
    match class {
        RetryClass::PerMinute => ProviderError::RateLimited {
            retry_after_seconds: server_delay,
        },
        RetryClass::Unclear => ProviderError::QuotaExhausted,
        RetryClass::Transient | RetryClass::Silent => ProviderError::Transient,
    }
}

/// What follows attempt number `attempts`, which failed as `class` with the server's `delay`.
pub fn next(
    policy: RetryPolicy,
    class: RetryClass,
    delay: Option<f64>,
    attempts: u32,
    last_delay: &mut Option<f64>,
    jitter: &dyn Jitter,
) -> Next {
    if delay.is_some() {
        *last_delay = delay;
    }
    let rate_limited = |seconds: Option<f64>| {
        Next::GiveUp(ProviderError::RateLimited {
            retry_after_seconds: seconds,
        })
    };
    match (policy, class) {
        (RetryPolicy::Standard, _) => {
            let (cap, reason) = match class {
                RetryClass::PerMinute => (MAX_ATTEMPTS_429, RetryReason::RateLimited),
                RetryClass::Unclear => (MAX_ATTEMPTS_429, RetryReason::QuotaUnclear),
                RetryClass::Transient => (MAX_ATTEMPTS_TRANSIENT, RetryReason::Transient),
                RetryClass::Silent => (MAX_ATTEMPTS_SILENT, RetryReason::Transient),
            };
            if attempts >= cap {
                return Next::GiveUp(give_up(class, *last_delay));
            }
            match delay {
                Some(d) if d > MAX_SERVER_DELAY_SECONDS => Next::GiveUp(give_up(class, Some(d))),
                Some(d) => Next::Wait(d, reason),
                None => Next::Wait(jitter.sample(backoff_window(attempts)), reason),
            }
        }
        (_, RetryClass::Transient | RetryClass::Silent) => Next::GiveUp(ProviderError::Transient),
        (RetryPolicy::Judge, RetryClass::PerMinute) => {
            if attempts >= JUDGE_MAX_ATTEMPTS {
                return rate_limited(*last_delay);
            }
            match delay {
                Some(d) if d > JUDGE_MAX_WAIT_SECONDS => rate_limited(Some(d)),
                Some(d) => Next::Wait(d, RetryReason::RateLimited),
                None => Next::Wait(JUDGE_MAX_WAIT_SECONDS, RetryReason::RateLimited),
            }
        }
        (RetryPolicy::Judge | RetryPolicy::None, _) => rate_limited(delay),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::RandomJitter;

    fn step(policy: RetryPolicy, class: RetryClass, delay: Option<f64>, attempts: u32) -> Next {
        next(policy, class, delay, attempts, &mut None, &RandomJitter)
    }

    #[test]
    fn judge_waits_once_for_a_minute_at_most() {
        let p = RetryPolicy::Judge;
        assert_eq!(
            step(p, RetryClass::PerMinute, Some(20.0), 1),
            Next::Wait(20.0, RetryReason::RateLimited)
        );
        assert_eq!(
            step(p, RetryClass::PerMinute, None, 1),
            Next::Wait(60.0, RetryReason::RateLimited)
        );
        assert_eq!(
            step(p, RetryClass::PerMinute, Some(60.5), 1),
            Next::GiveUp(ProviderError::RateLimited {
                retry_after_seconds: Some(60.5)
            })
        );
        assert!(matches!(
            step(p, RetryClass::PerMinute, Some(1.0), 2),
            Next::GiveUp(ProviderError::RateLimited { .. })
        ));
        assert!(matches!(
            step(p, RetryClass::Unclear, None, 1),
            Next::GiveUp(ProviderError::RateLimited { .. })
        ));
        assert_eq!(
            step(p, RetryClass::Transient, None, 1),
            Next::GiveUp(ProviderError::Transient)
        );
    }

    #[test]
    fn none_never_waits() {
        let p = RetryPolicy::None;
        assert!(matches!(
            step(p, RetryClass::PerMinute, Some(1.0), 1),
            Next::GiveUp(ProviderError::RateLimited { .. })
        ));
        assert_eq!(
            step(p, RetryClass::Transient, None, 1),
            Next::GiveUp(ProviderError::Transient)
        );
    }
}
