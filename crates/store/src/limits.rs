//! The daily limits of a provider's calls and tokens, and the one check before every model call (b6 L).

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use toml_edit::TableLike;

use crate::clock::Clock;
use crate::config::{ConfigValue, SetConfigError};
use crate::ids::Provider;
use crate::store::Store;
use crate::usage::{MeterRow, ModelCall, RoleTotals, UsageListener, UsageTotals};

/// The table of the limits in `config.toml` (b6 L1).
pub const DAILY_LIMITS: &str = "daily_limits";

/// The allowed range of a limit of calls (b6 L1).
pub const CALLS_LIMIT_RANGE: std::ops::RangeInclusive<i64> = 1..=1_000_000;

/// The allowed range of a limit of tokens (b6 L1).
pub const TOKENS_LIMIT_RANGE: std::ops::RangeInclusive<i64> = 1..=10_000_000_000;

/// The meter roles of a dream's calls, whose use has a share of its own (b6 D1).
pub const DREAM_ROLES: [&str; 2] = ["dream", "dreamSkeptic"];

/// How long a meter that couldn't be read is left alone (b6 L12).
pub const METER_RETRY: Duration = Duration::from_secs(5);

/// The providers that can have a limit (b6 L2).
pub const LIMITED: [Provider; 2] = [Provider::Gemini, Provider::Claude];

/// What a limit counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LimitUnit {
    /// Model calls.
    Calls,
    /// Input plus output tokens.
    Tokens,
}

impl LimitUnit {
    /// Both, in the order in which a stop names them.
    pub const ALL: [Self; 2] = [Self::Calls, Self::Tokens];

    /// The values a limit of this unit may have.
    #[must_use]
    pub const fn range(self) -> std::ops::RangeInclusive<i64> {
        match self {
            Self::Calls => CALLS_LIMIT_RANGE,
            Self::Tokens => TOKENS_LIMIT_RANGE,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Calls => "calls",
            Self::Tokens => "tokens",
        }
    }
}

/// One limit as `config.toml` has it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DailyLimit {
    /// None is set.
    #[default]
    None,
    /// At most this much a day.
    At(u64),
    /// Something else stands there, so nothing may be called (b6 L10).
    Damaged,
}

/// The limits of one provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProviderLimits {
    /// Calls a day.
    pub calls: DailyLimit,
    /// Tokens a day.
    pub tokens: DailyLimit,
}

impl ProviderLimits {
    /// The limit of one unit.
    #[must_use]
    pub const fn of(&self, unit: LimitUnit) -> DailyLimit {
        match unit {
            LimitUnit::Calls => self.calls,
            LimitUnit::Tokens => self.tokens,
        }
    }

    const fn slot(&mut self, unit: LimitUnit) -> &mut DailyLimit {
        match unit {
            LimitUnit::Calls => &mut self.calls,
            LimitUnit::Tokens => &mut self.tokens,
        }
    }

    /// Whether either is set, a damaged one included.
    #[must_use]
    pub fn is_set(&self) -> bool {
        *self != Self::default()
    }
}

/// Whether the limits could be read at all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LimitsFile {
    /// They could, or there is no file.
    #[default]
    Ok,
    /// `config.toml` can't be read (b6 L11).
    Unreadable,
    /// `daily_limits` in it isn't a table (b6 L10).
    NotATable,
}

/// Every provider's limits, as read at the start or with the last save (b6 L8).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DailyLimits {
    /// Whether they could be read; while not, no provider that can have one is called.
    pub file: LimitsFile,
    limits: BTreeMap<Provider, ProviderLimits>,
}

impl DailyLimits {
    /// The limits when `config.toml` can't be read.
    #[must_use]
    pub const fn unreadable(file: LimitsFile) -> Self {
        Self {
            file,
            limits: BTreeMap::new(),
        }
    }

    /// One provider's limits.
    #[must_use]
    pub fn of(&self, provider: Provider) -> ProviderLimits {
        self.limits.get(&provider).copied().unwrap_or_default()
    }

    /// The table's limits; each key that is wrong or unknown goes to `warn` (b6 L10).
    pub(crate) fn read(table: &dyn TableLike, warn: &mut impl FnMut(String)) -> Self {
        let mut limits = Self::default();
        for (key, item) in table.iter() {
            let Some((provider, unit)) = field_of(key) else {
                warn(format!("{DAILY_LIMITS}.{key}"));
                continue;
            };
            let value = item.as_integer().filter(|v| unit.range().contains(v));
            let limit = value.and_then(|v| u64::try_from(v).ok());
            if limit.is_none() {
                warn(format!("{DAILY_LIMITS}.{key}"));
            }
            let limit = limit.map_or(DailyLimit::Damaged, DailyLimit::At);
            *limits.limits.entry(provider).or_default().slot(unit) = limit;
        }
        limits
    }

    fn blocks(&self, provider: Provider) -> Option<Unreadable> {
        if !LIMITED.contains(&provider) {
            return None;
        }
        let limits = self.of(provider);
        let is_damaged = LimitUnit::ALL.map(|unit| limits.of(unit)).into_iter();
        match self.file {
            LimitsFile::Unreadable => Some(Unreadable::File),
            LimitsFile::NotATable => Some(Unreadable::Table),
            LimitsFile::Ok => is_damaged
                .into_iter()
                .any(|limit| limit == DailyLimit::Damaged)
                .then_some(Unreadable::Limit),
        }
    }
}

/// The key of one limit in its table.
#[must_use]
pub fn limit_key(provider: Provider, unit: LimitUnit) -> String {
    format!("{}_{}", provider.as_str(), unit.as_str())
}

/// The limit a key of the table stands for.
pub(crate) fn field_of(key: &str) -> Option<(Provider, LimitUnit)> {
    let fields = LIMITED
        .into_iter()
        .flat_map(|provider| LimitUnit::ALL.map(|unit| (provider, unit)));
    fields
        .into_iter()
        .find(|(provider, unit)| limit_key(*provider, *unit) == key)
}

/// What can't be read, so that svapna can't keep a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unreadable {
    /// `config.toml` (b6 L11).
    File,
    /// Its table of limits (b6 L10).
    Table,
    /// This provider's limit (b6 L10).
    Limit,
    /// The meter (b6 L12).
    Meter,
}

/// Why a provider may not be called now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoRoom {
    /// Today's use has reached the limit.
    Reached {
        /// What ran out; calls when both did.
        unit: LimitUnit,
        /// The limit.
        limit: u64,
        /// Today's use.
        used: u64,
    },
    /// The limit can't be kept.
    Unreadable(Unreadable),
}

/// Why a dream may not ask now (b6 D1, D2, D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoDreamRoom {
    /// Dreams have used their fifth of this limit.
    Share(LimitUnit),
    /// The day is nearly used up, and the last tenth of this limit is the user's.
    Day(LimitUnit),
    /// It wouldn't fit on an empty day either.
    TooSmall {
        /// The tokens it needs and a fifth of the limit, when tokens are the reason.
        tokens: Option<(u64, u64)>,
    },
    /// The limit can't be kept.
    Unreadable(Unreadable),
}

/// Calls and tokens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Used {
    /// Model calls.
    pub calls: u64,
    /// Input plus output tokens.
    pub tokens: u64,
}

impl Used {
    const fn of(self, unit: LimitUnit) -> u64 {
        match unit {
            LimitUnit::Calls => self.calls,
            LimitUnit::Tokens => self.tokens,
        }
    }

    const fn add(&mut self, more: Self) {
        self.calls = self.calls.saturating_add(more.calls);
        self.tokens = self.tokens.saturating_add(more.tokens);
    }

    const fn of_role(totals: &RoleTotals) -> Self {
        Self {
            calls: totals.calls,
            tokens: totals.input_tokens.saturating_add(totals.output_tokens),
        }
    }
}

/// What everything used, and the part of it that dreams used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Split {
    all: Used,
    dreams: Used,
}

impl Split {
    const fn add(&mut self, is_dream: bool, more: Used) {
        self.all.add(more);
        if is_dream {
            self.dreams.add(more);
        }
    }
}

/// The day's use as the check counts it: calls under way and calls without a row included (b6 G6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Today {
    /// The use.
    pub used: Used,
    /// The calls of it that ended without a row.
    pub not_recorded: u64,
}

/// What is left of the dreams' fifth, for each limit that is set (b6 D3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DreamShare {
    /// Calls.
    pub calls: Option<u64>,
    /// Tokens.
    pub tokens: Option<u64>,
}

/// One provider's places and the calls that only memory knows.
#[derive(Debug, Default)]
struct Under {
    places: u64,
    dream_places: u64,
    /// Calls that ended without a row, by the day they count for (b6 L3, L12).
    beside: BTreeMap<String, Split>,
    /// When the meter last couldn't be read.
    failed: Option<SystemTime>,
}

#[derive(Debug, Default)]
struct Book {
    limits: DailyLimits,
    of: HashMap<Provider, Under>,
}

/// What the check keeps in memory; a lock on it is only ever taken after the one on the totals.
pub(crate) struct Desk {
    clock: Arc<dyn Clock>,
    book: Mutex<Book>,
    listener: Mutex<Option<UsageListener>>,
}

impl Desk {
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            book: Mutex::default(),
            listener: Mutex::default(),
        })
    }

    fn book(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn listen(&self, listener: UsageListener) {
        let mut slot = self.listener.lock().unwrap_or_else(PoisonError::into_inner);
        *slot = Some(listener);
    }

    pub(crate) fn notify(&self) {
        let slot = self.listener.lock().unwrap_or_else(PoisonError::into_inner);
        let listener = slot.clone();
        drop(slot);
        if let Some(listener) = listener {
            listener();
        }
    }

    /// Ends a place, and counts `beside` the totals what has no row to stand in them.
    fn end(&self, place: &mut Place, beside: Option<Used>) {
        if !std::mem::take(&mut place.is_open) {
            return;
        }
        let mut book = self.book();
        let under = book.of.entry(place.provider).or_default();
        under.places = under.places.saturating_sub(1);
        if place.is_dream {
            under.dream_places = under.dream_places.saturating_sub(1);
        }
        if let Some(used) = beside {
            let day = self.clock.local_day(self.clock.now());
            let split = under.beside.entry(day).or_default();
            split.add(place.is_dream, used);
        }
    }

    /// Counts a call that had no place and got no row.
    pub(crate) fn count_beside(&self, call: &ModelCall) {
        let day = self.clock.local_day(self.clock.now());
        let mut book = self.book();
        let under = book.of.entry(call.provider).or_default();
        let is_dream = DREAM_ROLES.contains(&call.role.as_str());
        let split = under.beside.entry(day).or_default();
        split.add(is_dream, used_by(call));
    }

    fn open(
        self: &Arc<Self>,
        book: &mut Book,
        provider: Provider,
        is_dream: bool,
    ) -> (Place, Pass) {
        let under = book.of.entry(provider).or_default();
        under.places += 1;
        under.dream_places += u64::from(is_dream);
        place_and_pass(Arc::clone(self), provider, is_dream)
    }
}

fn place_and_pass(desk: Arc<Desk>, provider: Provider, is_dream: bool) -> (Place, Pass) {
    let sent = Arc::new(AtomicBool::new(false));
    let pass = Pass {
        sent: Arc::clone(&sent),
    };
    let place = Place {
        desk,
        provider,
        is_dream,
        sent,
        is_open: true,
    };
    (place, pass)
}

/// The place of one call under way, which its caller keeps until the call is over (b6 L3). Dropped after it was sent, it counts as one call.
pub struct Place {
    desk: Arc<Desk>,
    provider: Provider,
    is_dream: bool,
    sent: Arc<AtomicBool>,
    is_open: bool,
}

impl std::fmt::Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Place")
            .field("provider", &self.provider)
            .field("sent", &self.sent)
            .finish_non_exhaustive()
    }
}

impl Place {
    /// Hands it back, for a call that the meter's rules give no row.
    pub fn give_back(mut self) {
        let desk = Arc::clone(&self.desk);
        desk.end(&mut self, None);
        desk.notify();
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if !self.is_open {
            return;
        }
        let call = Used {
            calls: 1,
            tokens: 0,
        };
        let desk = Arc::clone(&self.desk);
        desk.end(self, self.sent.load(Ordering::SeqCst).then_some(call));
        desk.notify();
    }
}

/// What a provider takes to make one call (b6 L6).
#[derive(Debug)]
pub struct Pass {
    sent: Arc<AtomicBool>,
}

impl Pass {
    /// The call's first request is being sent.
    pub fn mark_sent(&self) {
        self.sent.store(true, Ordering::SeqCst);
    }

    /// Room was found, so the request may be counted too.
    #[must_use]
    pub const fn looked(&self) -> Looked {
        Looked(())
    }
}

/// The answer of a look that found room, without which nothing is sent to be counted (b6 L6).
#[derive(Debug)]
pub struct Looked(());

/// A place and its pass that no check gave, for tests alone.
#[cfg(feature = "test-support")]
#[must_use]
pub fn unchecked_place_for_tests() -> (Place, Pass) {
    let desk = Desk::new(Arc::new(crate::clock::SystemClock));
    let book = &mut desk.book();
    desk.open(book, Provider::Fake, false)
}

/// What the page sets or clears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitChange {
    /// The provider.
    pub provider: Provider,
    /// Which of its limits.
    pub unit: LimitUnit,
    /// The new limit; `None` for no limit.
    pub value: Option<u64>,
}

/// Why no limit was saved.
#[derive(Debug)]
pub enum SaveLimitsError {
    /// The changes themselves are wrong, so the file wasn't looked at.
    Invalid,
    /// `config.toml` or its table can't be read.
    Unreadable,
    /// The file couldn't be written.
    Failed(SetConfigError),
}

/// Who asks for a place.
#[derive(Clone, Copy)]
enum Want {
    /// One more call fits.
    One,
    /// One more call would still fit after it (b6 R7a).
    NotTheLast,
}

impl Store {
    /// Takes the limits as they were read at the start.
    pub fn set_daily_limits(&self, limits: DailyLimits) {
        self.desk.book().limits = limits;
        self.desk.notify();
    }

    /// The limits that hold now.
    #[must_use]
    pub fn daily_limits(&self) -> DailyLimits {
        self.desk.book().limits.clone()
    }

    /// Tells the usage listener to look again, as after a change.
    pub fn usage_changed(&self) {
        self.desk.notify();
    }

    /// Takes a place for one call to the provider, if its limits leave room (b6 L2, L6). Blocking.
    /// # Errors
    /// Why there is none.
    pub fn take_place(&self, provider: Provider) -> Result<(Place, Pass), NoRoom> {
        self.place_for(provider, Want::One)
    }

    /// As [`Store::take_place`], only if one more call would still be free after it (b6 R7a). Blocking.
    /// # Errors
    /// Why there is none.
    pub fn take_place_but_the_last(&self, provider: Provider) -> Result<(Place, Pass), NoRoom> {
        self.place_for(provider, Want::NotTheLast)
    }

    /// Whether there is room, without taking a place. Blocking.
    /// # Errors
    /// Why there is none.
    pub fn look(&self, provider: Provider) -> Result<Looked, NoRoom> {
        self.with_use(provider, |book, split| {
            check(&book.limits, provider, split, Want::One).map(|()| Looked(()))
        })
        .map_err(NoRoom::Unreadable)?
    }

    /// Whether dreams may make this many calls with these tokens in all, without taking a place (b6 D3, D4). Blocking.
    /// # Errors
    /// Why not.
    pub fn look_for_dream(
        &self,
        provider: Provider,
        need: Used,
    ) -> Result<(Looked, DreamShare), NoDreamRoom> {
        self.with_use(provider, |book, split| {
            check_dream(book.limits.of(provider), split, need).map(|share| (Looked(()), share))
        })
        .map_err(NoDreamRoom::Unreadable)?
    }

    /// Takes a place for one request of a dream that sets these tokens aside (b6 D1, D2). Blocking.
    /// # Errors
    /// Why there is none.
    pub fn take_dream_place(
        &self,
        provider: Provider,
        tokens: u64,
    ) -> Result<(Place, Pass), NoDreamRoom> {
        let need = Used { calls: 1, tokens };
        let taken = self.with_use(provider, |book, split| {
            check_dream(book.limits.of(provider), split, need)?;
            Ok(self.desk.open(book, provider, true))
        });
        let taken = taken.map_err(NoDreamRoom::Unreadable)??;
        self.desk.notify();
        Ok(taken)
    }

    /// The day's use as the check counts it; `None` when the meter can't be read (b6 PR1). Blocking.
    #[must_use]
    pub fn used_today(&self, provider: Provider) -> Option<Today> {
        let mut cache = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.is_readable(&mut cache, provider) {
            return None;
        }
        let book = self.desk.book();
        let (split, beside) = self.split_today(&cache, &book, provider);
        drop((book, cache));
        Some(Today {
            used: split.all,
            not_recorded: beside.all.calls,
        })
    }

    fn place_for(&self, provider: Provider, want: Want) -> Result<(Place, Pass), NoRoom> {
        let taken = self.with_use(provider, |book, split| {
            check(&book.limits, provider, split, want)?;
            Ok(self.desk.open(book, provider, false))
        });
        let taken = taken.map_err(NoRoom::Unreadable)??;
        self.desk.notify();
        Ok(taken)
    }

    /// Gives `answer` the book and the day's use, both held so that nobody else can take the same place; without a limit nothing is read.
    fn with_use<T>(
        &self,
        provider: Provider,
        answer: impl FnOnce(&mut Book, Split) -> T,
    ) -> Result<T, Unreadable> {
        let mut book = self.desk.book();
        if let Some(why) = book.limits.blocks(provider) {
            return Err(why);
        }
        if !book.limits.of(provider).is_set() {
            return Ok(answer(&mut book, Split::default()));
        }
        drop(book);
        let mut cache = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        let is_readable = self.is_readable(&mut cache, provider);
        let mut book = self.desk.book();
        if let Some(why) = book.limits.blocks(provider) {
            return Err(why);
        }
        if !is_readable {
            return Err(Unreadable::Meter);
        }
        let (split, _) = self.split_today(&cache, &book, provider);
        Ok(answer(&mut book, split))
    }

    /// Whether the provider's totals are in `cache`, read again at most once in [`METER_RETRY`] after a failure (b6 L12); the book isn't held meanwhile.
    fn is_readable(&self, cache: &mut HashMap<Provider, UsageTotals>, provider: Provider) -> bool {
        if cache.contains_key(&provider) {
            return true;
        }
        let now = self.now();
        let failed = self.desk.book().of.entry(provider).or_default().failed;
        let since = failed.and_then(|at| now.duration_since(at).ok());
        if since.is_some_and(|since| since < METER_RETRY) {
            return false;
        }
        let totals = self.verified_totals(provider);
        let failed = totals.is_err().then_some(now);
        self.desk.book().of.entry(provider).or_default().failed = failed;
        match totals {
            Ok(totals) => {
                cache.insert(provider, totals);
                true
            }
            Err(error) => {
                tracing::warn!(provider = provider.as_str(), %error, "the meter can't be read");
                false
            }
        }
    }

    /// The day's whole use, and the part of it that has no row.
    fn split_today(
        &self,
        cache: &HashMap<Provider, UsageTotals>,
        book: &Book,
        provider: Provider,
    ) -> (Split, Split) {
        let day = self.clock().local_day(self.now());
        let under = book.of.get(&provider);
        let beside = under.and_then(|under| under.beside.get(&day));
        let beside = beside.copied().unwrap_or_default();
        let mut split = beside;
        if let Some(under) = under {
            split.all.calls += under.places;
            split.dreams.calls += under.dream_places;
        }
        let roles = cache
            .get(&provider)
            .and_then(|totals| totals.days.get(&day));
        for (role, totals) in roles.into_iter().flatten() {
            split.add(DREAM_ROLES.contains(&role.as_str()), Used::of_role(totals));
        }
        (split, beside)
    }

    /// As [`Store::record_model_call`] for a call that had a place, which the row replaces in one step; a row that can't be written counts in memory (b6 L3, L12).
    /// # Errors
    /// As for [`Store::record_model_call`].
    pub fn record_placed_call(
        &self,
        call: &ModelCall,
        place: Place,
    ) -> Result<MeterRow, crate::StoreError> {
        let mut place = place;
        let row = self.write_call(call, |is_written| {
            self.desk
                .end(&mut place, (!is_written).then(|| used_by(call)));
        });
        self.desk.notify();
        row
    }

    /// Sets or clears limits with one write of `config.toml`; the whole table then holds as it stands there (b6 L8, PR2). Blocking.
    /// # Errors
    /// Why nothing was saved.
    pub fn save_daily_limits(&self, changes: &[LimitChange]) -> Result<(), SaveLimitsError> {
        let mut values = Vec::new();
        for change in changes {
            let key = format!("{DAILY_LIMITS}.{}", limit_key(change.provider, change.unit));
            let value = change.value.map(i64::try_from).transpose();
            let value = value.map_err(|_| SaveLimitsError::Invalid)?;
            let is_wrong = !LIMITED.contains(&change.provider)
                || value.is_some_and(|value| !change.unit.range().contains(&value))
                || values.iter().any(|(known, _)| *known == key);
            if is_wrong {
                return Err(SaveLimitsError::Invalid);
            }
            values.push((key, value.map_or(ConfigValue::Unset, ConfigValue::Integer)));
        }
        if values.is_empty() {
            return Err(SaveLimitsError::Invalid);
        }
        if self.daily_limits().file != LimitsFile::Ok {
            return Err(SaveLimitsError::Unreadable);
        }
        let values: Vec<_> = values
            .iter()
            .map(|(key, value)| (key.as_str(), value.clone()))
            .collect();
        self.write_limits(&values).map_err(|error| match error {
            SetConfigError::Unreadable | SetConfigError::Conflict { .. } => {
                SaveLimitsError::Unreadable
            }
            error => SaveLimitsError::Failed(error),
        })
    }
}

/// What one call adds to the day's use; tokens nobody reported count as none (b6 W6).
fn used_by(call: &ModelCall) -> Used {
    let (input, output) = (call.input_tokens, call.output_tokens);
    Used {
        calls: call.calls,
        tokens: input.unwrap_or(0).saturating_add(output.unwrap_or(0)),
    }
}

fn check(limits: &DailyLimits, provider: Provider, split: Split, want: Want) -> Result<(), NoRoom> {
    let limits = limits.of(provider);
    let more = match want {
        Want::One => 1,
        Want::NotTheLast => 2,
    };
    for unit in LimitUnit::ALL {
        let DailyLimit::At(limit) = limits.of(unit) else {
            continue;
        };
        let used = split.all.of(unit);
        let has_room = match unit {
            LimitUnit::Calls => used.saturating_add(more) <= limit,
            LimitUnit::Tokens => used < limit,
        };
        if !has_room {
            return Err(NoRoom::Reached { unit, limit, used });
        }
    }
    Ok(())
}

fn check_dream(
    limits: ProviderLimits,
    split: Split,
    need: Used,
) -> Result<DreamShare, NoDreamRoom> {
    let mut left = DreamShare::default();
    let mut refused = None;
    for unit in LimitUnit::ALL {
        let DailyLimit::At(limit) = limits.of(unit) else {
            continue;
        };
        let (share, day, need) = (
            limit / 5,
            limit / 10 * 9 + limit % 10 * 9 / 10,
            need.of(unit),
        );
        if share == 0 || unit == LimitUnit::Tokens && need > share {
            return Err(NoDreamRoom::TooSmall {
                tokens: (share > 0).then_some((need, share)),
            });
        }
        let of_share = share.saturating_sub(split.dreams.of(unit));
        if need > of_share {
            refused = refused
                .filter(|why| matches!(why, NoDreamRoom::Share(_)))
                .or(Some(NoDreamRoom::Share(unit)));
        } else if need > day.saturating_sub(split.all.of(unit)) {
            refused = refused.or(Some(NoDreamRoom::Day(unit)));
        }
        let slot = match unit {
            LimitUnit::Calls => &mut left.calls,
            LimitUnit::Tokens => &mut left.tokens,
        };
        *slot = Some(of_share);
    }
    refused.map_or(Ok(left), Err)
}
