//! A home with limits, in a zone of +05:30, and what is asked of it.

use std::fs;
use std::path::{Path, PathBuf};

use svapna_store::layout::{config_path, meter_dir, usage_totals_path};
use svapna_store::seams::{Fault, FileStep, Hooked, on_file_steps};
use svapna_store::{
    LimitChange, LimitUnit, ModelCall, NoRoom, Provider, RoleTotals, Roles, SaveLimitsError, Store,
    Today, Used,
};

use crate::support::Home;

pub const BOTH: [Provider; 2] = [Provider::Gemini, Provider::Claude];
pub const WAKE: &str = "wake";
pub const DREAM: &str = "dream";
pub const T0: &str = "2027-01-05T04:30:00Z";
pub const HALF_PAST_FIVE: i32 = 5 * 3600 + 1800;

pub fn other(provider: Provider) -> Provider {
    match provider {
        Provider::Gemini => Provider::Claude,
        _ => Provider::Gemini,
    }
}

pub fn used(calls: u64, tokens: u64) -> Used {
    Used { calls, tokens }
}

/// One row that stands for some calls and their tokens.
pub fn call(provider: Provider, role: &str, calls: u64, tokens: u64) -> ModelCall {
    ModelCall {
        provider,
        model: "m1".to_owned(),
        calls,
        attempts: calls,
        input_tokens: Some(tokens),
        output_tokens: Some(0),
        cached_input_tokens: None,
        cache_write_tokens: None,
        tokens_complete: true,
        role: role.to_owned(),
        owner: "task-1".to_owned(),
        chat_id: None,
        tier: None,
    }
}

pub fn change(provider: Provider, unit: LimitUnit, value: Option<u64>) -> LimitChange {
    LimitChange {
        provider,
        unit,
        value,
    }
}

pub struct Lab {
    pub home: Home,
}

impl Lab {
    /// An empty home at T0.
    pub fn new(label: &str) -> Self {
        let home = Home::new(label);
        home.clock.set_offset_fn(|_| HALF_PAST_FIVE);
        home.clock.set(T0);
        Self { home }
    }

    pub fn store(&self) -> &Store {
        &self.home.store
    }

    pub fn at(&self, utc: &str) {
        self.home.clock.set(utc);
    }

    /// Sets both limits of a provider, or takes them out.
    pub fn limit(&self, provider: Provider, calls: Option<u64>, tokens: Option<u64>) {
        self.save(&[
            change(provider, LimitUnit::Calls, calls),
            change(provider, LimitUnit::Tokens, tokens),
        ])
        .expect("the limits are saved");
    }

    pub fn save(&self, changes: &[LimitChange]) -> Result<(), SaveLimitsError> {
        self.store().save_daily_limits(changes)
    }

    /// Calls that ended now.
    pub fn use_up(&self, provider: Provider, role: &str, calls: u64, tokens: u64) {
        let call = call(provider, role, calls, tokens);
        self.store().record_model_call(&call).expect("a row");
    }

    /// One whole call with a place; false when there is no room.
    pub fn sends(&self, provider: Provider, tokens: u64) -> bool {
        self.asks(provider, tokens).is_ok()
    }

    /// As [`Lab::sends`], with why there is no room.
    pub fn asks(&self, provider: Provider, tokens: u64) -> Result<(), NoRoom> {
        let (place, pass) = self.store().take_place(provider)?;
        pass.mark_sent();
        let call = call(provider, WAKE, 1, tokens);
        let row = self.store().record_placed_call(&call, place);
        row.expect("a row");
        Ok(())
    }

    /// The day's use, which has to be readable.
    pub fn today(&self, provider: Provider) -> Today {
        let today = self.store().used_today(provider);
        today.expect("the meter can be read")
    }

    pub fn calls_today(&self, provider: Provider) -> u64 {
        self.today(provider).used.calls
    }

    /// The day's calls that stand in rows.
    pub fn rows_on(&self, provider: Provider, day: &str) -> u64 {
        let totals = self.store().usage_totals(provider).expect("totals");
        totals.days.get(day).map_or(0, calls_of)
    }

    pub fn config(&self) -> PathBuf {
        config_path(self.home.root())
    }

    pub fn totals(&self, provider: Provider) -> PathBuf {
        usage_totals_path(self.home.root(), provider)
    }

    /// January's meter file.
    pub fn meter(&self) -> PathBuf {
        meter_dir(self.home.root()).join("2027-01.jsonl")
    }

    /// Writes `config.toml` as a user would.
    pub fn type_config(&self, text: &str) {
        fs::write(self.config(), text).expect("write config.toml");
    }

    /// What the daemon does with `config.toml` when it starts; gives the keys warned of.
    pub fn start(&mut self) -> Vec<Option<String>> {
        self.home.reopen();
        let loaded = self.store().load_config();
        self.store()
            .set_daily_limits(loaded.config.daily_limits().clone());
        let keys = loaded.warnings.iter().map(|w| w.key().map(str::to_owned));
        keys.collect()
    }

    /// Starts with this `config.toml`.
    pub fn start_with(&mut self, text: &str) -> Vec<Option<String>> {
        self.type_config(text);
        self.start()
    }
}

pub fn calls_of(roles: &Roles) -> u64 {
    roles.values().map(|totals: &RoleTotals| totals.calls).sum()
}

/// A file that can be read and not written, until dropped.
pub struct ReadOnly(PathBuf);

impl ReadOnly {
    pub fn new(path: &Path) -> Self {
        set_read_only(path, true);
        Self(path.to_owned())
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        set_read_only(&self.0, false);
    }
}

fn set_read_only(path: &Path, is_read_only: bool) {
    let mut rights = fs::metadata(path).expect("the file").permissions();
    rights.set_readonly(is_read_only);
    fs::set_permissions(path, rights).expect("its rights");
}

/// Makes every append under the lab's home fail after some bytes, until dropped.
pub fn no_appends(lab: &Lab, written: usize) -> Hooked {
    let hook = move |_: &Path, step: FileStep<'_>| {
        matches!(step, FileStep::Write(_)).then(|| Fault {
            written,
            error: std::io::Error::other("no room on the disk"),
        })
    };
    on_file_steps(lab.home.root(), Box::new(hook))
}
