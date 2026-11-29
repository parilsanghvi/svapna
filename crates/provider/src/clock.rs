//! The injectable clock and jitter source (V15, V25). The provider measures
//! the first-byte and idle timeouts (G7) and waits out back-offs (E2, E4) on
//! the [`Clock`] it is given, and draws full jitter from the [`Jitter`] it
//! is given, so tests can drive both.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

/// A boxed, sendable future.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A monotonic clock with sleeps.
pub trait Clock: Send + Sync {
    /// The time since an arbitrary fixed origin. Never goes backwards.
    fn now(&self) -> Duration;

    /// A future that completes once `duration` has passed on this clock.
    /// Dropping it cancels the wait.
    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()>;
}

/// The real clock: tokio's timer. It also follows tokio's paused test time
/// (`tokio::time::pause` and `advance`).
#[derive(Debug, Clone, Copy)]
pub struct TokioClock {
    origin: tokio::time::Instant,
}

impl TokioClock {
    /// A clock whose origin is now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: tokio::time::Instant::now(),
        }
    }
}

impl Default for TokioClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for TokioClock {
    fn now(&self) -> Duration {
        tokio::time::Instant::now().saturating_duration_since(self.origin)
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(duration))
    }
}

/// A source of full jitter (E2, V25).
pub trait Jitter: Send + Sync {
    /// A value drawn uniformly from `0.0..=max_seconds`.
    fn sample(&self, max_seconds: f64) -> f64;
}

/// Jitter from the system random source.
#[derive(Debug, Clone, Copy, Default)]
pub struct RandomJitter;

impl Jitter for RandomJitter {
    fn sample(&self, max_seconds: f64) -> f64 {
        // 53 random bits make a uniform value in [0, 1). If the system
        // source fails, the wait is the full window: never shorter.
        let unit = getrandom::u64().map_or(1.0, |bits| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a 53-bit integer converts to f64 exactly"
            )]
            let value = (bits >> 11) as f64;
            value / 9_007_199_254_740_992.0
        });
        (unit * max_seconds).clamp(0.0, max_seconds.max(0.0))
    }
}
