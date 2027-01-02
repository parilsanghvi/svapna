//! One day of one home with limits, whose places the judges take.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

use svapna_judge::{JudgeRole, Meter, MeterHandle, MeterRow};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{ProviderId, provider_of};
use svapna_store::layout::{config_path, usage_totals_path};
use svapna_store::{LimitChange, LimitUnit, ModelCall, NoRoom, Pass, Place, Store};

use crate::a2::{CHAT, TASK};

pub const BOTH: [ProviderId; 2] = [ProviderId::Gemini, ProviderId::Claude];

/// A clock that stands still, so that no midnight falls into a test.
struct Noon;

impl svapna_store::Clock for Noon {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_hours(499_764)
    }

    fn local_offset_seconds(&self, _: SystemTime) -> i32 {
        0
    }
}

pub struct Day {
    folder: PathBuf,
    store: Store,
}

impl Drop for Day {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Meter for Day {
    fn place(
        &self,
        provider: ProviderId,
        _: JudgeRole,
    ) -> BoxFuture<'_, Result<(Place, Pass), NoRoom>> {
        Box::pin(std::future::ready(self.store.take_place(provider.into())))
    }

    fn record(&self, row: MeterRow, place: Place) {
        let call = ModelCall {
            provider: provider_of(&row.model).into(),
            model: row.model,
            calls: 1,
            attempts: row.attempts.into(),
            input_tokens: Some(10),
            output_tokens: Some(0),
            cached_input_tokens: None,
            cache_write_tokens: None,
            tokens_complete: true,
            role: row.role.as_str().to_owned(),
            owner: row.owner,
            chat_id: None,
            tier: None,
        };
        // Each case looks at the rows it expects; over a broken meter there is none.
        let _ = self.store.record_placed_call(&call, place);
    }
}

impl Day {
    /// With this `config.toml`.
    fn with(config: &str) -> Arc<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("svapna-b6-judge-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).expect("a temp folder");
        std::fs::write(config_path(&folder), config).expect("config.toml");
        let store = Store::with_clock(folder.clone(), Arc::new(Noon));
        let config = store.load_config().config;
        store.set_daily_limits(config.daily_limits().clone());
        Arc::new(Self { folder, store })
    }

    /// At most this many calls to one provider, of which some are used.
    pub fn of(provider: ProviderId, calls: u64, used: u64) -> Arc<Self> {
        let day = Self::with("");
        for _ in 0..used {
            let (place, pass) = day.store.take_place(provider.into()).expect("no limit yet");
            pass.mark_sent();
            drop(place);
        }
        let change = LimitChange {
            provider: provider.into(),
            unit: LimitUnit::Calls,
            value: Some(calls),
        };
        day.store.save_daily_limits(&[change]).expect("saved");
        day
    }

    /// The states in which a limit can't be kept.
    pub fn unreadable(provider: ProviderId) -> Vec<(&'static str, Arc<Self>)> {
        let calls = format!("{}_calls", provider.as_str());
        let damaged = Self::with(&format!("[daily_limits]\n{calls} = \"5\"\n"));
        let no_table = Self::with("daily_limits = 5\n");
        let no_file = Self::with("[daily_limits\n");
        let limit = format!("[daily_limits]\n{calls} = 5\n");
        let no_meter = Self::without_meter(provider, &limit);
        vec![
            ("damaged", damaged),
            ("no table", no_table),
            ("no file", no_file),
            ("no meter", no_meter),
        ]
    }

    /// Something else stands where the day's totals belong.
    pub fn without_meter(provider: ProviderId, config: &str) -> Arc<Self> {
        let day = Self::with(config);
        let totals = usage_totals_path(&day.folder, provider.into());
        std::fs::create_dir_all(totals).expect("a folder in its place");
        day
    }

    pub fn handle(self: &Arc<Self>) -> MeterHandle {
        MeterHandle {
            owner: TASK.to_owned(),
            chat_id: Some(CHAT.to_owned()),
            meter: self.clone(),
        }
    }

    /// The day's calls, and how many of them have no row.
    pub fn used(&self, provider: ProviderId) -> (u64, u64) {
        let today = self.store.used_today(provider.into());
        let today = today.expect("the meter can be read");
        (today.used.calls, today.not_recorded)
    }

    /// The day's calls of this role that have a row.
    pub fn rows(&self, provider: ProviderId, role: JudgeRole) -> u64 {
        let totals = self.store.usage_totals(provider.into()).expect("totals");
        let day = self.store.clock().local_day(self.store.clock().now());
        totals.for_day(&day, role.as_str()).calls
    }
}
