//! `usage.totals` pushed to every connection (P1.6 I4): after each hello, on change at most once a second with a final send at the end of a burst, and at local midnight.

use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use svapna_protocol::{ProviderUsage, UsageTotalsParams, method};
use svapna_store::{Provider, Store};
use tokio::sync::{Notify, watch};

use crate::chats::{ChatHub, USAGE_KEY, notification_line};

/// The shortest gap between two pushes caused by changes.
const MIN_GAP: Duration = Duration::from_secs(1);

/// Today's totals: Gemini's always, another provider's once it has been called (Claude C1 N13).
pub fn usage_params(store: &Store) -> Option<UsageTotalsParams> {
    let called = store
        .usage_totals(Provider::Claude)
        .is_ok_and(|totals| totals.last_row_id.is_some());
    let claude = called.then_some(Provider::Claude);
    let metered: Vec<Provider> = [Provider::Gemini].into_iter().chain(claude).collect();
    match store.usage_today(&metered) {
        Ok((day, totals)) => Some(UsageTotalsParams {
            day,
            providers: totals
                .into_iter()
                .map(|(provider, t)| ProviderUsage {
                    provider: provider.as_str().to_owned(),
                    calls: t.calls,
                    input_tokens: t.input_tokens,
                    cached_input_tokens: t.cached_input_tokens,
                    cache_write_tokens: t.cache_write_tokens,
                    output_tokens: t.output_tokens,
                })
                .collect(),
        }),
        Err(e) => {
            tracing::warn!(error = %e, "today's usage totals could not be read");
            None
        }
    }
}

/// How long until the next local midnight, from the store's clock and local offset (P1.2 S10), plus a second of slack.
fn until_midnight(store: &Store) -> Duration {
    let now = store.clock().now();
    let offset = i64::from(store.clock().local_offset_seconds(now));
    let secs = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let into_day = (secs + offset).rem_euclid(86_400);
    Duration::from_secs(u64::try_from(86_400 - into_day).unwrap_or(86_400) + 1)
}

/// Sends `usage.totals` to every connection whenever `kick` fires or the day rolls over, until shutdown.
pub async fn push_loop(
    store: Arc<Store>,
    clock: Arc<dyn svapna_provider::Clock>,
    hub: Arc<ChatHub>,
    kick: Arc<Notify>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        let wait = until_midnight(&store);
        tokio::select! {
            () = kick.notified() => {}
            () = clock.sleep(wait) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
        let reader = Arc::clone(&store);
        if let Ok(Some(params)) = tokio::task::spawn_blocking(move || usage_params(&reader)).await {
            let line = notification_line(method::USAGE_TOTALS, serde_json::to_value(params).ok());
            hub.broadcast(USAGE_KEY, method::USAGE_TOTALS, &line);
        }
        // A kick during this pause leaves a permit, so the burst's last totals go out next.
        tokio::select! {
            () = clock.sleep(MIN_GAP) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}
