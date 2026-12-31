//! The `model call timing` diagnostics line, written when a call that sent a request ends or is dropped (perf Z0.4).

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::call::UsageHandle;
use crate::clock::Clock;

pub(crate) struct CallTiming {
    clock: Arc<dyn Clock>,
    usage: UsageHandle,
    model: String,
    first_sent: OnceLock<Duration>,
    sent: Duration,
    headers: Option<Duration>,
    first_byte: Option<Duration>,
    /// The answer's tokens, then its thinking's.
    output: (Option<u64>, Option<u64>),
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

impl CallTiming {
    pub(crate) fn new(clock: Arc<dyn Clock>, usage: UsageHandle, model: String) -> Self {
        Self {
            clock,
            usage,
            model,
            first_sent: OnceLock::new(),
            sent: Duration::ZERO,
            headers: None,
            first_byte: None,
            output: (None, None),
        }
    }

    /// Any request of the call, `countTokens` included, starts `total_ms`.
    pub(crate) fn request_sent(&self) {
        self.first_sent.get_or_init(|| self.clock.now());
    }

    pub(crate) fn sending(&mut self) {
        self.request_sent();
        self.sent = self.clock.now();
        self.headers = None;
        self.first_byte = None;
    }

    pub(crate) fn headers(&mut self) {
        self.headers = Some(self.clock.now().saturating_sub(self.sent));
    }

    pub(crate) fn first_byte(&mut self) {
        self.first_byte_at(Some(self.clock.now()));
    }

    pub(crate) fn first_byte_at(&mut self, at: Option<Duration>) {
        self.first_byte = at.map(|at| at.saturating_sub(self.sent));
    }

    pub(crate) fn output(&mut self, split: (Option<u64>, Option<u64>)) {
        self.output = split;
    }
}

impl Drop for CallTiming {
    fn drop(&mut self) {
        let Some(&first_sent) = self.first_sent.get() else {
            return;
        };
        let (candidates_tokens, thoughts_tokens) = self.output;
        tracing::info!(
            model = %self.model,
            attempts = self.usage.get().attempts,
            headers_ms = self.headers.map(millis),
            ttfb_ms = self.first_byte.map(millis),
            total_ms = millis(self.clock.now().saturating_sub(first_sent)),
            candidates_tokens,
            thoughts_tokens,
            "model call timing"
        );
    }
}
