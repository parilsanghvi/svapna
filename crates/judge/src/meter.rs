//! Metering judge calls through a handle A3 passes in (A2 M1): one row per call that sent a request.

use std::fmt;
use std::sync::Arc;

use svapna_provider::clock::BoxFuture;
use svapna_provider::{ProviderId, UsageHandle, provider_of};
use svapna_store::{NoRoom, Pass, Place};

use crate::outcome::JudgeRole;

/// One meter row, as P1.2 U1 records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterRow {
    /// The role that made the call.
    pub role: JudgeRole,
    /// The model id.
    pub model: String,
    /// HTTP requests sent.
    pub attempts: u32,
    /// Input tokens, or `None` when unknown.
    pub input_tokens: Option<u64>,
    /// Output tokens, or `None` when unknown.
    pub output_tokens: Option<u64>,
    /// Cached input tokens, or `None` when unknown.
    pub cached_input_tokens: Option<u64>,
    /// Input tokens written to the cache, where the provider reports them.
    pub cache_write_tokens: Option<u64>,
    /// False when the call ended before its final usage.
    pub tokens_complete: bool,
    /// The task id.
    pub owner: String,
    /// The chat id.
    pub chat_id: Option<String>,
}

/// Where places come from and meter rows go; A3 writes them through P1.2 U1.
pub trait Meter: Send + Sync {
    /// A place for one call to this provider, or why there is none (b6 L5, L6).
    fn place(
        &self,
        provider: ProviderId,
        role: JudgeRole,
    ) -> BoxFuture<'_, Result<(Place, Pass), NoRoom>>;

    /// Records one row in its place; it must not block for long, since a cut-off call records from a drop.
    fn record(&self, row: MeterRow, place: Place);
}

/// The task a judgement is metered to (M1).
#[derive(Clone)]
pub struct MeterHandle {
    /// The task id, the rows' owner.
    pub owner: String,
    /// The chat id.
    pub chat_id: Option<String>,
    /// The sink.
    pub meter: Arc<dyn Meter>,
}

impl fmt::Debug for MeterHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MeterHandle")
            .field("owner", &self.owner)
            .field("chat_id", &self.chat_id)
            .finish_non_exhaustive()
    }
}

impl MeterHandle {
    /// A place for one call to this model.
    pub(crate) async fn place(
        &self,
        model: &str,
        role: JudgeRole,
    ) -> Result<(Place, Pass), NoRoom> {
        self.meter.place(provider_of(model), role).await
    }
}

/// Writes a call's row when dropped, so a call cut off by a Stop still writes one (M1, P1.3 I8).
pub(crate) struct Metered<'a> {
    pub(crate) handle: &'a MeterHandle,
    pub(crate) place: Option<Place>,
    pub(crate) role: JudgeRole,
    pub(crate) model: String,
    pub(crate) usage: UsageHandle,
}

impl Drop for Metered<'_> {
    fn drop(&mut self) {
        let usage = self.usage.get();
        let Some(place) = self.place.take().filter(|_| usage.attempts > 0) else {
            return;
        };
        let row = MeterRow {
            role: self.role,
            model: std::mem::take(&mut self.model),
            attempts: usage.attempts,
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            cached_input_tokens: usage.cached_input_tokens,
            cache_write_tokens: usage.cache_write_tokens,
            tokens_complete: usage.complete,
            owner: self.handle.owner.clone(),
            chat_id: self.handle.chat_id.clone(),
        };
        self.handle.meter.record(row, place);
    }
}
