//! The usage meter: meter rows per UTC month are the truth, and per-provider totals are rebuilt from them when stale (U1 to U4, D3, S7, S40).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::PoisonError;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::chat::whole_file_json;
use crate::clock::{parse_rfc3339, rfc3339_utc, utc_month};
use crate::error::StoreError;
use crate::fsx;
use crate::ids::{ChatId, Provider, new_uuid_v7};
use crate::jsonl::{self, SCHEMA_VERSION};
use crate::layout::{meter_dir, meter_path, usage_totals_path};
use crate::store::Store;

/// One logical model call, as the caller reports it (U1, S11, S40).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCall {
    /// The provider called.
    pub provider: Provider,
    /// The model name.
    pub model: String,
    /// Logical calls; 1 per logical call (S40).
    pub calls: u64,
    /// HTTP requests actually sent for it (S40).
    pub attempts: u64,
    /// Input tokens, or `None` when unknown (never written as 0, S40).
    pub input_tokens: Option<u64>,
    /// Output tokens, or `None` when unknown.
    pub output_tokens: Option<u64>,
    /// Cached input tokens, or `None` when unknown (P1.5 C2).
    pub cached_input_tokens: Option<u64>,
    /// Input tokens written to the cache, `None` where the provider reports none (Claude C1 N12).
    pub cache_write_tokens: Option<u64>,
    /// False when the stream was dropped before final usage (S40).
    pub tokens_complete: bool,
    /// The role the model played, for example `wake`.
    pub role: String,
    /// The task id or dream run id the call belongs to.
    pub owner: String,
    /// The chat, absent for a dream run (S11).
    pub chat_id: Option<ChatId>,
    /// The price tier that served it, for a dream's calls only (D6 C9).
    pub tier: Option<String>,
}

/// One meter row as stored (U1, S11, S40).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterRow {
    /// The schema version.
    pub v: u64,
    /// The row id, a `UUIDv7` (S11).
    pub id: String,
    /// When it was recorded, RFC 3339 in UTC.
    pub at: String,
    /// The provider's name.
    pub provider: String,
    /// The model name.
    pub model: String,
    /// Logical calls.
    pub calls: u64,
    /// HTTP requests sent.
    pub attempts: u64,
    /// Input tokens, null when unknown.
    pub input_tokens: Option<u64>,
    /// Output tokens, null when unknown.
    pub output_tokens: Option<u64>,
    /// Null when unknown, including older rows (P1.5 C2).
    #[serde(default)]
    pub cached_input_tokens: Option<u64>,
    /// Absent where the provider reports none (Claude C1 N12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u64>,
    /// False when the stream was dropped before final usage.
    pub tokens_complete: bool,
    /// The role.
    pub role: String,
    /// The task id or dream run id.
    pub owner: String,
    /// The chat id; absent for a dream run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_id: Option<String>,
    /// Null for all but a dream's calls, and for older rows (D6 PV2).
    #[serde(default)]
    pub tier: Option<String>,
}

/// Totals for one role on one day (U1, S10, S40).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleTotals {
    /// Logical calls.
    pub calls: u64,
    /// HTTP requests sent, summed separately (S40).
    pub attempts: u64,
    /// Input tokens; unknown counts count as 0 (S40).
    pub input_tokens: u64,
    /// Output tokens; unknown counts count as 0.
    pub output_tokens: u64,
    /// Cached input tokens; unknown counts count as 0 (P1.5 C2).
    #[serde(default)]
    pub cached_input_tokens: u64,
    /// Input tokens written to the provider's cache; absent when no call said (Claude C5 U2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u64>,
    /// Calls whose input or output tokens are unknown (S40).
    pub unknown_token_calls: u64,
}

impl RoleTotals {
    fn add(&mut self, more: &Self) {
        self.calls += more.calls;
        self.attempts += more.attempts;
        self.input_tokens += more.input_tokens;
        self.output_tokens += more.output_tokens;
        self.cached_input_tokens += more.cached_input_tokens;
        self.cache_write_tokens = both(self.cache_write_tokens, more.cache_write_tokens);
        self.unknown_token_calls += more.unknown_token_calls;
    }
}

/// Each role's totals over some days.
pub type Roles = BTreeMap<String, RoleTotals>;

/// A provider's totals for each period the Usage page shows (b6 G2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Periods {
    /// The first day with a call.
    pub since: Option<String>,
    /// Today.
    pub today: Roles,
    /// The calendar day before.
    pub yesterday: Roles,
    /// Monday to today.
    pub week: Roles,
    /// Everything.
    pub all_time: Roles,
}

/// A provider's running totals: `usage\<provider>.json` (U1).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    /// The schema version.
    pub v: u64,
    /// The id of the last meter row included, or null for none.
    pub last_row_id: Option<String>,
    /// Totals by local calendar day (`YYYY-MM-DD`), then by role.
    pub days: BTreeMap<String, BTreeMap<String, RoleTotals>>,
}

impl UsageTotals {
    fn empty() -> Self {
        Self {
            v: SCHEMA_VERSION,
            ..Self::default()
        }
    }

    /// The totals for `role` on `day` (`YYYY-MM-DD`), zero if none.
    #[must_use]
    pub fn for_day(&self, day: &str, role: &str) -> RoleTotals {
        self.days
            .get(day)
            .and_then(|roles| roles.get(role))
            .cloned()
            .unwrap_or_default()
    }

    fn add(&mut self, row: &MeterRow, day: String) {
        let t = self
            .days
            .entry(day)
            .or_default()
            .entry(row.role.clone())
            .or_default();
        t.calls += row.calls;
        t.attempts += row.attempts;
        t.input_tokens += row.input_tokens.unwrap_or(0);
        t.output_tokens += row.output_tokens.unwrap_or(0);
        t.cached_input_tokens += row.cached_input_tokens.unwrap_or(0);
        t.cache_write_tokens = both(t.cache_write_tokens, row.cache_write_tokens);
        if row.input_tokens.is_none() || row.output_tokens.is_none() {
            t.unknown_token_calls += row.calls;
        }
        self.last_row_id = Some(row.id.clone());
    }
}

/// The sum of two counts, absent only when both are.
fn both(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    a.zip(b).map(|(a, b)| a + b).or(a).or(b)
}

/// Every meter file, oldest month first.
fn meter_files(root: &Path) -> Result<Vec<std::path::PathBuf>, StoreError> {
    let dir = meter_dir(root);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(StoreError::io(&dir, e)),
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".jsonl"))
                .is_some_and(is_month)
        })
        .collect();
    files.sort();
    Ok(files)
}

fn is_month(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7
        && b[4] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || c.is_ascii_digit())
}

fn rows_of(checked: &jsonl::Checked, file: &Path) -> Result<Vec<MeterRow>, StoreError> {
    let parsed = jsonl::load(checked, file)?;
    parsed
        .lines
        .into_iter()
        .map(|line| {
            serde_json::from_value(Value::Object(line.record)).map_err(|_| {
                StoreError::CorruptLine {
                    file: file.to_path_buf(),
                    line: line.number,
                }
            })
        })
        .collect()
}

impl Store {
    /// Every stored meter row, oldest month first, in file order.
    /// # Errors
    /// Fails on a corrupt or newer-format meter file (R4, R1).
    pub fn meter_rows(&self) -> Result<Vec<MeterRow>, StoreError> {
        let mut rows = Vec::new();
        for file in meter_files(self.root())? {
            rows.extend(rows_of(&self.checked, &file)?);
        }
        Ok(rows)
    }

    /// How many calls each owner made in `role` in one UTC month; a month without a file has none.
    /// # Errors
    /// As for [`Store::meter_rows`], for that month's file alone.
    pub fn calls_in(&self, month: &str, role: &str) -> Result<BTreeMap<String, u64>, StoreError> {
        let mut calls = BTreeMap::new();
        for row in rows_of(&self.checked, &meter_path(self.root(), month))? {
            if row.role == role {
                *calls.entry(row.owner).or_default() += row.calls;
            }
        }
        Ok(calls)
    }

    /// The provider's last meter row id, searching from the newest month.
    fn last_row_id(&self, provider: Provider) -> Result<Option<String>, StoreError> {
        for file in meter_files(self.root())?.iter().rev() {
            if let Some(row) = rows_of(&self.checked, file)?
                .into_iter()
                .rev()
                .find(|r| r.provider == provider.as_str())
            {
                return Ok(Some(row.id));
            }
        }
        Ok(None)
    }

    fn day_of(&self, row: &MeterRow) -> String {
        let at = parse_rfc3339(&row.at).unwrap_or(std::time::UNIX_EPOCH);
        self.clock().local_day(at)
    }

    /// Rebuilds a provider's totals from its meter rows and writes them (U3).
    fn rebuild_totals(&self, provider: Provider) -> Result<UsageTotals, StoreError> {
        let mut totals = UsageTotals::empty();
        for row in self.meter_rows()? {
            if row.provider == provider.as_str() {
                let day = self.day_of(&row);
                totals.add(&row, day);
            }
        }
        let file = usage_totals_path(self.root(), provider);
        fsx::write_whole_file(&file, &whole_file_json(&totals))?;
        tracing::warn!(file = %file.display(), "usage totals rebuilt from the meter rows");
        Ok(totals)
    }

    /// Reads the totals file and checks it against the meter rows (U3, S7).
    pub(crate) fn verified_totals(&self, provider: Provider) -> Result<UsageTotals, StoreError> {
        let file = usage_totals_path(self.root(), provider);
        let stored = match fsx::read_file(&file)? {
            None => None,
            Some(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Err(_) => None,
                Ok(value) => {
                    if let Some(v) = value.get("v").and_then(Value::as_u64)
                        && v > SCHEMA_VERSION
                    {
                        return Err(StoreError::NewerFormat { file, version: v });
                    }
                    serde_json::from_value::<UsageTotals>(value)
                        .ok()
                        .filter(|t| t.v >= 1)
                }
            },
        };
        let last = self.last_row_id(provider)?;
        match stored {
            Some(totals) if totals.last_row_id == last => Ok(totals),
            // A provider never called has no file (Claude C1 NN3).
            None if last.is_none() && !file.exists() => Ok(UsageTotals::empty()),
            _ => self.rebuild_totals(provider),
        }
    }

    /// A provider's running totals, as of its last meter row (U2, U3).
    /// # Errors
    /// Fails on a newer-format totals file (S7), a bad meter file, or a write failure while rebuilding.
    pub fn usage_totals(&self, provider: Provider) -> Result<UsageTotals, StoreError> {
        let mut cache = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(totals) = cache.get(&provider) {
            return Ok(totals.clone());
        }
        let totals = self.verified_totals(provider)?;
        cache.insert(provider, totals.clone());
        Ok(totals)
    }

    /// Records one model call: a meter row, then the day's totals; a crash between is repaired by the rebuild (U1, U3).
    /// # Errors
    /// Fails if the meter row cannot be appended or the totals cannot be written.
    pub fn record_model_call(&self, call: &ModelCall) -> Result<MeterRow, StoreError> {
        let row = self.write_call(call, |is_written| {
            if !is_written {
                self.desk.count_beside(call);
            }
        });
        self.desk.notify();
        row
    }

    /// Writes a call's row; `then` hears whether it stands in the meter, before anyone else can ask for the totals.
    pub(crate) fn write_call(
        &self,
        call: &ModelCall,
        then: impl FnOnce(bool),
    ) -> Result<MeterRow, StoreError> {
        let mut cache = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        let appended = self.append_call(&mut cache, call);
        let written = appended.map(|(row, totals)| {
            let file = usage_totals_path(self.root(), call.provider);
            let written = fsx::write_whole_file(&file, &whole_file_json(&totals));
            (row, totals, written)
        });
        then(written.is_ok());
        let (row, totals, written) = written?;
        if written.is_ok() {
            cache.insert(call.provider, totals);
        }
        drop(cache);
        written.map(|()| row)
    }

    fn append_call(
        &self,
        cache: &mut HashMap<Provider, UsageTotals>,
        call: &ModelCall,
    ) -> Result<(MeterRow, UsageTotals), StoreError> {
        let mut totals = match cache.remove(&call.provider) {
            Some(totals) => totals,
            None => self.verified_totals(call.provider)?,
        };
        let now = self.now();
        let row = MeterRow {
            v: SCHEMA_VERSION,
            id: new_uuid_v7(now).map_err(|e| StoreError::io(self.root(), e))?,
            at: rfc3339_utc(now),
            provider: call.provider.as_str().to_owned(),
            model: call.model.clone(),
            calls: call.calls,
            attempts: call.attempts,
            input_tokens: call.input_tokens,
            output_tokens: call.output_tokens,
            cached_input_tokens: call.cached_input_tokens,
            cache_write_tokens: call.cache_write_tokens,
            tokens_complete: call.tokens_complete,
            role: call.role.clone(),
            owner: call.owner.clone(),
            chat_id: call.chat_id.as_ref().map(|c| c.as_str().to_owned()),
            tier: call.tier.clone(),
        };
        let meter = meter_path(self.root(), &utc_month(now));
        jsonl::append(&self.checked, &meter, &row, now)?;
        totals.add(&row, self.clock().local_day(now));
        Ok((row, totals))
    }

    /// Calls `listener` whenever a provider's use or limits may have changed (P1.6 I4, b6 PR3).
    pub fn set_usage_listener(&self, listener: UsageListener) {
        self.desk.listen(listener);
    }

    /// The current local day and the provider's totals for each period that ends with it, or with the day before (b6 W4).
    #[expect(clippy::missing_errors_doc, reason = "as for usage_totals")]
    pub fn usage_periods(&self, provider: Provider) -> Result<(String, Periods), StoreError> {
        let day = self.clock().local_day(self.now());
        let totals = self.usage_totals(provider)?;
        let (yesterday, monday) = day_before_and_monday(&day).unwrap_or_default();
        let sum = |from: &str, to: &str| {
            let mut sums = Roles::new();
            let days = totals.days.iter();
            for (_, roles) in days.filter(|(d, _)| from <= d.as_str() && d.as_str() <= to) {
                for (role, totals) in roles {
                    sums.entry(role.clone()).or_default().add(totals);
                }
            }
            sums
        };
        let periods = Periods {
            since: totals.days.keys().next().cloned(),
            today: sum(&day, &day),
            yesterday: sum(&yesterday, &yesterday),
            week: sum(&monday, &day),
            all_time: sum("", "~"),
        };
        Ok((day, periods))
    }

    /// The current local day and each provider's totals for it, all roles summed (P1.6 I4).
    #[expect(clippy::missing_errors_doc, reason = "as for usage_totals")]
    pub fn usage_today(
        &self,
        providers: &[Provider],
    ) -> Result<(String, Vec<(Provider, RoleTotals)>), StoreError> {
        let now = self.now();
        let day = self.clock().local_day(now);
        let mut out = Vec::new();
        for &provider in providers {
            let totals = self.usage_totals(provider)?;
            let mut sum = RoleTotals::default();
            for t in totals.days.get(&day).into_iter().flat_map(BTreeMap::values) {
                sum.add(t);
            }
            out.push((provider, sum));
        }
        Ok((day, out))
    }
}

/// The day before `day` and the Monday of its week.
fn day_before_and_monday(day: &str) -> Option<(String, String)> {
    let mut parts = day.splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let date = parts.next()?.parse().ok()?;
    let date = time::Date::from_calendar_date(year, month.try_into().ok()?, date).ok()?;
    let into_week = date.weekday().number_days_from_monday();
    let text = |d: time::Date| format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day());
    let monday = date.checked_sub(time::Duration::days(i64::from(into_week)))?;
    Some((text(date.previous_day()?), text(monday)))
}

/// Called when a provider's use or limits may have changed (P1.6 I4, b6 PR3).
pub type UsageListener = std::sync::Arc<dyn Fn() + Send + Sync>;
