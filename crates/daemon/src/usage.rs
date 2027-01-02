//! `usage.totals` pushed to every connection (P1.6 I4): after each hello, on change at most once a second with a final send at the end of a burst, and at local midnight; and the Usage page's two methods (b6 PR1, PR2).

use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::Value;
use svapna_agent::limit::unit_of;
use svapna_protocol::{
    LimitUnit as WireUnit, ProviderId, ProviderUsage, UsageConfig, UsageGetParams, UsageGetResult,
    UsageLimits, UsagePeriods, UsageProvider, UsageRole, UsageRoom, UsageSetLimitsParams,
    UsageSetLimitsResult, UsageTotalsParams, UsedToday, method,
};
use svapna_store::{
    DailyLimit, LIMITED, LimitChange, LimitUnit, LimitsFile, METER_RETRY, NoRoom, Provider, Roles,
    SaveLimitsError, Store, StoreError, Today, Unreadable,
};
use tokio::sync::{Notify, watch};

use crate::chats::{ChatError, ChatHub, USAGE_KEY, blocking, notification_line, params_as};
use crate::conn::Shared;

/// The shortest gap between two pushes caused by changes.
const MIN_GAP: Duration = Duration::from_secs(1);

/// The longest wait for midnight in one piece, so a changed clock or a sleep delays it no longer (b6 PR3).
const LONGEST_WAIT: Duration = Duration::from_hours(1);

/// What the check knows of a provider, as the window is told it.
struct Known {
    limits: UsageLimits,
    today: Option<Today>,
    room: UsageRoom,
}

fn known(store: &Store, provider: Provider) -> Known {
    let limits = store.daily_limits().of(provider);
    let at = |limit| match limit {
        DailyLimit::At(limit) => Some(limit),
        DailyLimit::None | DailyLimit::Damaged => None,
    };
    let damaged = LimitUnit::ALL.into_iter();
    let damaged = damaged.filter(|unit| limits.of(*unit) == DailyLimit::Damaged);
    Known {
        limits: UsageLimits {
            calls: at(limits.calls),
            tokens: at(limits.tokens),
            damaged: damaged.map(unit_of).collect(),
        },
        today: store.used_today(provider),
        room: match store.look(provider) {
            Ok(_) => UsageRoom::Open,
            Err(NoRoom::Reached { .. }) => UsageRoom::Reached,
            Err(NoRoom::Unreadable(_)) => UsageRoom::Unreadable,
        },
    }
}

const fn used_of(today: Today) -> UsedToday {
    UsedToday {
        calls: today.used.calls,
        tokens: today.used.tokens,
    }
}

/// Whether a provider but Gemini is told of: it was called, or a limit speaks of it (Claude C1 N13, b6 PR3).
fn is_told(store: &Store, provider: Provider, known: &Known) -> bool {
    let limits = store.daily_limits();
    let was_called = || {
        let totals = store.usage_totals(provider);
        totals.is_ok_and(|totals| totals.last_row_id.is_some())
    };
    limits.file != LimitsFile::Ok
        || limits.of(provider).is_set()
        || known.today.is_some_and(|today| today.used.calls > 0)
        || known.today.is_some() && was_called()
}

/// Today's totals with the limits. Gemini's always, another provider's once it has been called or has a limit.
pub fn usage_params(store: &Store) -> UsageTotalsParams {
    let day = store.clock().local_day(store.clock().now());
    let mut providers = Vec::new();
    for provider in LIMITED {
        let known = known(store, provider);
        if provider != Provider::Gemini && !is_told(store, provider, &known) {
            continue;
        }
        let totals = known.today.and_then(|_| {
            let read = store.usage_today(&[provider]);
            read.inspect_err(
                |e| tracing::warn!(error = %e, "today's usage totals could not be read"),
            )
            .ok()
        });
        let totals = totals.and_then(|(_, mut all)| all.pop());
        let used = known.today.filter(|_| totals.is_some()).map(used_of);
        let t = totals.map_or_default(|(_, totals)| totals);
        providers.push(ProviderUsage {
            provider: provider.as_str().to_owned(),
            calls: t.calls,
            input_tokens: t.input_tokens,
            cached_input_tokens: t.cached_input_tokens,
            cache_write_tokens: t.cache_write_tokens,
            output_tokens: t.output_tokens,
            limits: Some(known.limits),
            used,
            room: known.room,
        });
    }
    UsageTotalsParams { day, providers }
}

/// Whether a provider with a limit can't be called because the meter can't be read, so that it is worth another try (b6 L12).
pub fn waits_for_meter(store: &Store) -> bool {
    LIMITED
        .into_iter()
        .any(|provider| store.look(provider).err() == Some(METER_UNREADABLE))
}

const METER_UNREADABLE: NoRoom = NoRoom::Unreadable(Unreadable::Meter);

fn roles_of(roles: Roles) -> Vec<UsageRole> {
    let roles = roles.into_iter();
    roles
        .map(|(role, t)| UsageRole {
            role,
            calls: t.calls,
            input_tokens: t.input_tokens,
            cached_input_tokens: t.cached_input_tokens,
            cache_write_tokens: t.cache_write_tokens,
            output_tokens: t.output_tokens,
            unknown_calls: t.unknown_token_calls,
        })
        .collect()
}

/// `usage.get` (b6 PR1).
pub async fn get(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let UsageGetParams {} = params_as(params)?;
    let shared = Arc::clone(shared);
    let result = blocking(move || {
        let store = &shared.store;
        let mut since = None;
        let mut providers = Vec::new();
        for id in [ProviderId::Gemini, ProviderId::Claude] {
            let known = known(store, id.into());
            let periods = known
                .today
                .and_then(|_| store.usage_periods(id.into()).ok())
                .map(|(_, periods)| periods);
            let first = periods.as_ref().and_then(|p| p.since.clone());
            since = since.into_iter().chain(first).min();
            let has_key = shared.services.provider.key(id);
            providers.push(UsageProvider {
                provider: id,
                has_key: has_key.is_ok_and(|key| key.is_some()),
                room: known.room,
                limits: Some(known.limits),
                used: known.today.map(used_of),
                not_recorded: known.today.map(|today| today.not_recorded),
                periods: periods.map(|p| UsagePeriods {
                    today: roles_of(p.today),
                    yesterday: roles_of(p.yesterday),
                    week: roles_of(p.week),
                    all_time: roles_of(p.all_time),
                }),
            });
        }
        UsageGetResult {
            day: store.clock().local_day(store.clock().now()),
            since,
            config: match store.daily_limits().file {
                LimitsFile::Ok => UsageConfig::Ok,
                LimitsFile::Unreadable => UsageConfig::Unreadable,
                LimitsFile::NotATable => UsageConfig::LimitsNotATable,
            },
            providers,
        }
    });
    serde_json::to_value(result.await?).map_err(|_| ChatError::Internal)
}

/// `usage.setLimits` (b6 PR2): holds from the next check on, in every chat, or changes nothing.
pub async fn set_limits(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let has_values = params
        .and_then(|params| params.get("changes"))
        .and_then(Value::as_array)
        .is_some_and(|changes| changes.iter().all(|change| change.get("value").is_some()));
    if !has_values {
        return Err(ChatError::InvalidParams);
    }
    let UsageSetLimitsParams { changes } = params_as(params)?;
    let changes: Vec<_> = changes
        .into_iter()
        .map(|change| LimitChange {
            provider: change.provider.into(),
            unit: match change.unit {
                WireUnit::Calls => LimitUnit::Calls,
                WireUnit::Tokens => LimitUnit::Tokens,
            },
            value: change.value,
        })
        .collect();
    let store = Arc::clone(&shared.store);
    let saved = blocking(move || store.save_daily_limits(&changes)).await?;
    saved.map_err(|error| {
        tracing::warn!(?error, "the daily limits couldn't be saved");
        match error {
            SaveLimitsError::Invalid => ChatError::InvalidParams,
            SaveLimitsError::Unreadable => ChatError::Store(StoreError::Damaged {
                file: shared.store.root().join("config.toml"),
                reason: "its daily limits can't be read",
            }),
            SaveLimitsError::Failed(_) => ChatError::Internal,
        }
    })?;
    shared.dreams.limits_moved();
    serde_json::to_value(UsageSetLimitsResult {}).map_err(|_| ChatError::Internal)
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
    let mut waits = false;
    let mut last = None;
    loop {
        let wait = if waits && hub.has_listeners() {
            METER_RETRY
        } else {
            until_midnight(&store).min(LONGEST_WAIT)
        };
        let is_kicked = tokio::select! {
            () = kick.notified() => true,
            () = clock.sleep(wait) => false,
            _ = shutdown.wait_for(|stop| *stop) => return,
        };
        let reader = Arc::clone(&store);
        let read =
            tokio::task::spawn_blocking(move || (usage_params(&reader), waits_for_meter(&reader)));
        let Ok((params, still_waits)) = read.await else {
            continue;
        };
        waits = still_waits;
        if is_kicked || last.as_ref() != Some(&params) {
            let value = serde_json::to_value(&params).ok();
            let line = notification_line(method::USAGE_TOTALS, value);
            hub.broadcast(USAGE_KEY, method::USAGE_TOTALS, &line);
            last = Some(params);
        }
        // A kick during this pause leaves a permit, so the burst's last totals go out next.
        tokio::select! {
            () = clock.sleep(MIN_GAP) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}
