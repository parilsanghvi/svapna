//! The `model call timing` diagnostics line, written when a call that sent a request ends or is dropped (perf Z0.4).

use std::sync::Arc;
use std::time::Duration;

use super::response::UsageFields;
use crate::call::UsageHandle;
use crate::clock::Clock;

pub(super) struct CallTiming {
    clock: Arc<dyn Clock>,
    usage: UsageHandle,
    model: String,
    first_sent: Option<Duration>,
    sent: Duration,
    headers: Option<Duration>,
    first_byte: Option<Duration>,
    output: UsageFields,
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

impl CallTiming {
    pub(super) fn new(clock: Arc<dyn Clock>, usage: UsageHandle) -> Self {
        Self {
            clock,
            usage,
            model: String::new(),
            first_sent: None,
            sent: Duration::ZERO,
            headers: None,
            first_byte: None,
            output: UsageFields::default(),
        }
    }

    pub(super) fn sending(&mut self, model: &str) {
        let now = self.clock.now();
        if self.first_sent.is_none() {
            self.first_sent = Some(now);
            model.clone_into(&mut self.model);
        }
        self.sent = now;
        self.headers = None;
        self.first_byte = None;
    }

    pub(super) fn headers(&mut self) {
        self.headers = Some(self.clock.now().saturating_sub(self.sent));
    }

    pub(super) fn first_byte(&mut self) {
        self.first_byte_at(Some(self.clock.now()));
    }

    pub(super) fn first_byte_at(&mut self, at: Option<Duration>) {
        self.first_byte = at.map(|at| at.saturating_sub(self.sent));
    }

    pub(super) fn output(&mut self, usage: UsageFields) {
        self.output = usage;
    }
}

impl Drop for CallTiming {
    fn drop(&mut self) {
        let Some(first_sent) = self.first_sent else {
            return;
        };
        let (candidates_tokens, thoughts_tokens) = self.output.output_split();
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
