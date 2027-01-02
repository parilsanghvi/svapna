//! `config.toml`, the user's file: per-key defaults and warnings, and edits that keep it as written (C1 to C4, S7, S12, S13, S35).

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::time::SystemTime;

use toml_edit::{Array, Document, DocumentMut, Item, Table, TableLike, Value};

use crate::clock::parse_rfc3339;
use crate::error::StoreError;
use crate::fsx;
use crate::layout::config_path;
use crate::limits::{DAILY_LIMITS, DailyLimits, LimitsFile, field_of};
use crate::store::Store;

/// The default wake model (C2; P1.3 pins the exact version name).
pub const DEFAULT_WAKE_MODEL: &str = "gemini-helium";
/// The default of `agent.layer1_retries` (C2).
pub const DEFAULT_LAYER1_RETRIES: u32 = 2;
/// The default of `tasks.resume_after_restart` (C2).
pub const DEFAULT_RESUME_AFTER_RESTART: bool = true;
/// The default of `shell.timeout_seconds` (C2).
pub const DEFAULT_SHELL_TIMEOUT_SECONDS: u32 = 120;
/// The default of `shell.max_timeout_seconds` (C2).
pub const DEFAULT_SHELL_MAX_TIMEOUT_SECONDS: u32 = 600;
/// The range of every `context.budget_tokens.<part>` (P1.4 C4).
pub const BUDGET_TOKENS_RANGE: std::ops::RangeInclusive<i64> = 0..=2_000_000;
/// The range of `context.history_tokens."<model>"` (b5 BM2).
pub const HISTORY_TOKENS_RANGE: std::ops::RangeInclusive<i64> = 16_000..=2_000_000;
/// The range of `providers.gemini.input_tpm."<model>"` (P1.3 V27, P1.4 L4).
pub const INPUT_TPM_RANGE: std::ops::RangeInclusive<i64> = 1..=100_000_000;
/// The default of `dreams.nightly_tokens` (V2.5 D6 O1).
pub const DEFAULT_NIGHTLY_TOKENS: u64 = 150_000;
/// The range of `dreams.nightly_tokens` (V2.5 D6 O1).
pub const NIGHTLY_TOKENS_RANGE: std::ops::RangeInclusive<i64> = 0..=5_000_000;

/// The settings of dreams (V2.5 D6 O1, O2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DreamSettings {
    /// `enabled`; `None` while the user hasn't answered.
    pub enabled: Option<bool>,
    /// `nightly_tokens`: the most a night may use.
    pub nightly_tokens: u64,
    /// `keep_awake`: whether svapna may keep the PC awake for a dream.
    pub keep_awake: bool,
    /// `agreed`: the providers named in the user's last yes.
    pub agreed: Vec<String>,
    /// `agreed_at`: when that yes was.
    pub agreed_at: Option<SystemTime>,
}

impl Default for DreamSettings {
    fn default() -> Self {
        Self {
            enabled: None,
            nightly_tokens: DEFAULT_NIGHTLY_TOKENS,
            keep_awake: false,
            agreed: Vec::new(),
            agreed_at: None,
        }
    }
}

/// Token budgets per context part, each 0 to 2,000,000 (P1.4 C4, F1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextBudgets {
    /// `system`: the system prompt.
    pub system: u64,
    /// `root_profile`.
    pub root_profile: u64,
    /// `pending_list`.
    pub pending_list: u64,
    /// `project_config`.
    pub project_config: u64,
    /// `history`: the task history.
    pub history: u64,
}

impl Default for ContextBudgets {
    fn default() -> Self {
        Self {
            system: 4_000,
            root_profile: 2_000,
            pending_list: 1_000,
            project_config: 2_000,
            history: 200_000,
        }
    }
}

impl ContextBudgets {
    /// The parts' config names, in C1's order.
    pub const PARTS: [&'static str; 5] = [
        "system",
        "root_profile",
        "pending_list",
        "project_config",
        "history",
    ];

    fn slot(&mut self, part: &str) -> Option<&mut u64> {
        match part {
            "system" => Some(&mut self.system),
            "root_profile" => Some(&mut self.root_profile),
            "pending_list" => Some(&mut self.pending_list),
            "project_config" => Some(&mut self.project_config),
            "history" => Some(&mut self.history),
            _ => None,
        }
    }
}

const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// Whether a model name is valid; an invalid `models.<role>` falls back with a warning (P1.3 G1, V14, V29; C3, S35).
#[must_use]
pub fn is_valid_model_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// The settings this package owns (C2), after defaults and fallbacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    models: BTreeMap<String, String>,
    layer1_retries: u32,
    resume_after_restart: bool,
    shell_timeout_seconds: u32,
    shell_max_timeout_seconds: u32,
    budgets: ContextBudgets,
    history_tokens: BTreeMap<String, u64>,
    gemini_input_tpm: BTreeMap<String, u64>,
    dreams: DreamSettings,
    daily_limits: DailyLimits,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            models: BTreeMap::new(),
            layer1_retries: DEFAULT_LAYER1_RETRIES,
            resume_after_restart: DEFAULT_RESUME_AFTER_RESTART,
            shell_timeout_seconds: DEFAULT_SHELL_TIMEOUT_SECONDS,
            shell_max_timeout_seconds: DEFAULT_SHELL_MAX_TIMEOUT_SECONDS,
            budgets: ContextBudgets::default(),
            history_tokens: BTreeMap::new(),
            gemini_input_tpm: BTreeMap::new(),
            dreams: DreamSettings::default(),
            daily_limits: DailyLimits::default(),
        }
    }
}

impl Config {
    /// `models.wake`.
    #[must_use]
    pub fn wake_model(&self) -> &str {
        self.models
            .get("wake")
            .map_or(DEFAULT_WAKE_MODEL, String::as_str)
    }

    /// `models.<role>`; an unset or invalid role falls back to `models.wake` (S12).
    #[must_use]
    pub fn model_for(&self, role: &str) -> &str {
        self.models
            .get(role)
            .map_or_else(|| self.wake_model(), String::as_str)
    }

    /// `models.<role>` as set and valid, with no fallback; the judge roles take their own defaults (A2 R1).
    #[must_use]
    pub fn role_model(&self, role: &str) -> Option<&str> {
        self.models.get(role).map(String::as_str)
    }

    /// `agent.layer1_retries`, 0 to 10.
    #[must_use]
    pub fn layer1_retries(&self) -> u32 {
        self.layer1_retries
    }

    /// `tasks.resume_after_restart`.
    #[must_use]
    pub fn resume_after_restart(&self) -> bool {
        self.resume_after_restart
    }

    /// `shell.timeout_seconds`, 1 to 600, never above the max (S12).
    #[must_use]
    pub fn shell_timeout_seconds(&self) -> u32 {
        self.shell_timeout_seconds
    }

    /// `shell.max_timeout_seconds`, 1 to 3600.
    #[must_use]
    pub fn shell_max_timeout_seconds(&self) -> u32 {
        self.shell_max_timeout_seconds
    }

    /// `context.budget_tokens.<part>` (P1.4 C4).
    #[must_use]
    pub fn context_budgets(&self) -> ContextBudgets {
        self.budgets
    }

    /// The valid lines of `context.history_tokens`: a model's own budget for the history (b5 BM2).
    #[must_use]
    pub fn history_tokens(&self) -> &BTreeMap<String, u64> {
        &self.history_tokens
    }

    /// The valid per-model TPM overrides, unset by default (P1.3 I6, V27, D3; P1.4 L4).
    #[must_use]
    pub fn gemini_input_tpm(&self) -> &BTreeMap<String, u64> {
        &self.gemini_input_tpm
    }

    /// `dreams` (V2.5 D6 O1, O2).
    #[must_use]
    pub fn dreams(&self) -> &DreamSettings {
        &self.dreams
    }

    /// `daily_limits` (b6 L1).
    #[must_use]
    pub const fn daily_limits(&self) -> &DailyLimits {
        &self.daily_limits
    }
}

/// A warning from loading `config.toml` (C3, S12, S35).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigWarning {
    /// Wrong type or out of range, so the default applies; a key naming a whole table means that table is not a table.
    InvalidValue {
        /// The dotted key.
        key: String,
    },
    /// A number over what it may be there, so the largest one applies: `shell.timeout_seconds` over its max (S12, S35), a history over its model's size (b5 BM3).
    Clamped {
        /// The dotted key.
        key: String,
    },
    /// The file could not be read or stayed locked for 2 seconds, so every default applies (S12).
    Unreadable,
}

impl ConfigWarning {
    /// The key the warning names, if any.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        match self {
            Self::InvalidValue { key } | Self::Clamped { key } => Some(key),
            Self::Unreadable => None,
        }
    }
}

/// The result of loading `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoadedConfig {
    /// The effective settings.
    pub config: Config,
    /// Every warning, in file order (clamping last).
    pub warnings: Vec<ConfigWarning>,
}

/// `Ok(None)` when missing, `Err(())` when unreadable; a UTF-8 BOM is dropped (S12).
fn read_text(path: &Path) -> Result<Option<(bool, String)>, ()> {
    let bytes = fsx::read_file(path).map_err(|_| ())?;
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let (bom, body) = match bytes.strip_prefix(UTF8_BOM) {
        Some(rest) => (true, rest.to_vec()),
        None => (false, bytes),
    };
    String::from_utf8(body)
        .map(|s| Some((bom, s)))
        .map_err(|_| ())
}

/// Loads `config.toml` (C1, C3, S12, S35); a missing file gives every default and no warning.
#[must_use]
pub fn load_config(path: &Path) -> LoadedConfig {
    let loaded = load_inner(path);
    for w in &loaded.warnings {
        match w {
            ConfigWarning::InvalidValue { key } => {
                tracing::warn!(
                    key = key.as_str(),
                    "invalid config value; the default applies"
                );
            }
            ConfigWarning::Clamped { key } => {
                tracing::warn!(
                    key = key.as_str(),
                    "config value above its max; clamped to the max"
                );
            }
            ConfigWarning::Unreadable => {
                tracing::warn!(file = %path.display(), "config unreadable; every default applies");
            }
        }
    }
    loaded
}

fn load_inner(path: &Path) -> LoadedConfig {
    let unreadable = || LoadedConfig {
        config: Config {
            daily_limits: DailyLimits::unreadable(LimitsFile::Unreadable),
            ..Config::default()
        },
        warnings: vec![ConfigWarning::Unreadable],
    };
    let text = match read_text(path) {
        Ok(Some((_, text))) => text,
        Ok(None) => return LoadedConfig::default(),
        Err(()) => return unreadable(),
    };
    let Ok(doc) = text.parse::<DocumentMut>() else {
        return unreadable();
    };
    let mut config = Config::default();
    let mut warnings = Vec::new();
    let mut warn = |key: String| warnings.push(ConfigWarning::InvalidValue { key });
    let root = doc.as_table();

    if let Some(models) = table(root, "models", &mut warn) {
        for (role, item) in models.iter() {
            match item.as_str() {
                Some(name) if is_valid_model_name(name) => {
                    config.models.insert(role.to_owned(), name.to_owned());
                }
                _ => warn(format!("models.{role}")),
            }
        }
    }
    if let Some(agent) = table(root, "agent", &mut warn)
        && let Some(v) = int(agent, "agent", "layer1_retries", 0, 10, &mut warn)
    {
        config.layer1_retries = v;
    }
    if let Some(tasks) = table(root, "tasks", &mut warn)
        && let Some(item) = tasks.get("resume_after_restart")
    {
        match item.as_bool() {
            Some(b) => config.resume_after_restart = b,
            None => warn("tasks.resume_after_restart".to_owned()),
        }
    }
    if let Some(shell) = table(root, "shell", &mut warn) {
        if let Some(v) = int(shell, "shell", "timeout_seconds", 1, 600, &mut warn) {
            config.shell_timeout_seconds = v;
        }
        if let Some(v) = int(shell, "shell", "max_timeout_seconds", 1, 3600, &mut warn) {
            config.shell_max_timeout_seconds = v;
        }
    }
    // P1.4 C4: context budgets.
    if let Some(context) = table(root, "context", &mut warn)
        && let Some(budgets) = sub_table(context, "context", "budget_tokens", &mut warn)
    {
        for part in ContextBudgets::PARTS {
            if let Some(v) = int64(
                budgets,
                "context.budget_tokens",
                part,
                &BUDGET_TOKENS_RANGE,
                &mut warn,
            ) && let Some(slot) = config.budgets.slot(part)
            {
                *slot = v;
            }
        }
    }
    // P1.4 L4, P1.3 V27: per-model TPM overrides.
    if let Some(providers) = table(root, "providers", &mut warn)
        && let Some(gemini) = sub_table(providers, "providers", "gemini", &mut warn)
        && let Some(tpm) = sub_table(gemini, "providers.gemini", "input_tpm", &mut warn)
    {
        let name = "providers.gemini.input_tpm";
        config.gemini_input_tpm = by_model(tpm, name, &INPUT_TPM_RANGE, &mut warn);
    }
    if let Some(context) = table(root, "context", &mut warn)
        && let Some(tokens) = sub_table(context, "context", "history_tokens", &mut warn)
    {
        let name = "context.history_tokens";
        config.history_tokens = by_model(tokens, name, &HISTORY_TOKENS_RANGE, &mut warn);
    }
    if let Some(dreams) = table(root, "dreams", &mut warn) {
        config.dreams = dream_settings(dreams, &mut warn);
    }
    config.daily_limits = daily_limits(root, &mut warn);
    if config.shell_timeout_seconds > config.shell_max_timeout_seconds {
        config.shell_timeout_seconds = config.shell_max_timeout_seconds;
        warnings.push(ConfigWarning::Clamped {
            key: "shell.timeout_seconds".to_owned(),
        });
    }
    LoadedConfig { config, warnings }
}

/// The limits of `daily_limits`; none without the table.
fn daily_limits(root: &Table, warn: &mut impl FnMut(String)) -> DailyLimits {
    if !root.contains_key(DAILY_LIMITS) {
        return DailyLimits::default();
    }
    table(root, DAILY_LIMITS, warn).map_or_else(
        || DailyLimits::unreadable(LimitsFile::NotATable),
        |limits| DailyLimits::read(limits, warn),
    )
}

/// A damaged value never switches dreams on, raises the cap or keeps the PC awake (V2.5 D6 O2).
fn dream_settings(dreams: &dyn TableLike, warn: &mut impl FnMut(String)) -> DreamSettings {
    let mut settings = DreamSettings::default();
    for (key, item) in dreams.iter() {
        let good = match key {
            "enabled" => {
                settings.enabled = item.as_bool();
                settings.enabled.is_some()
            }
            "nightly_tokens" => {
                let tokens = item.as_integer();
                let tokens = tokens.filter(|tokens| NIGHTLY_TOKENS_RANGE.contains(tokens));
                let tokens = tokens.and_then(|tokens| u64::try_from(tokens).ok());
                settings.nightly_tokens = tokens.unwrap_or(0);
                tokens.is_some()
            }
            "keep_awake" => {
                let keep = item.as_bool();
                settings.keep_awake = keep.unwrap_or(false);
                keep.is_some()
            }
            "agreed" => {
                let names = item.as_array().and_then(|names| {
                    let names = names.iter().map(|name| name.as_str().map(str::to_owned));
                    names.collect::<Option<Vec<_>>>()
                });
                settings.agreed = names.clone().unwrap_or_default();
                names.is_some()
            }
            "agreed_at" => {
                settings.agreed_at = item.as_str().and_then(parse_rfc3339);
                settings.agreed_at.is_some()
            }
            _ => true,
        };
        if !good {
            warn(format!("dreams.{key}"));
        }
    }
    // A typed `true` without the providers of a stored yes is no answer (V2.5 D10a CO4).
    if settings.agreed.is_empty() {
        settings.enabled = settings.enabled.filter(|on| !on);
    }
    settings
}

/// `None` when absent, or with a warning when it is not a table.
fn table<'a>(
    root: &'a Table,
    name: &str,
    warn: &mut impl FnMut(String),
) -> Option<&'a dyn TableLike> {
    let item = root.get(name)?;
    let t = item.as_table_like();
    if t.is_none() {
        warn(name.to_owned());
    }
    t
}

/// `None` when absent, or with a warning when it is not a table.
fn sub_table<'a>(
    parent: &'a dyn TableLike,
    parent_key: &str,
    name: &str,
    warn: &mut impl FnMut(String),
) -> Option<&'a dyn TableLike> {
    let item = parent.get(name)?;
    let t = item.as_table_like();
    if t.is_none() {
        warn(format!("{parent_key}.{name}"));
    }
    t
}

/// A table with one number per model; a bad one is left out.
fn by_model(
    t: &dyn TableLike,
    name: &str,
    range: &std::ops::RangeInclusive<i64>,
    warn: &mut impl FnMut(String),
) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    for (model, item) in t.iter() {
        let value = item.as_integer().filter(|v| range.contains(v));
        match value.and_then(|v| u64::try_from(v).ok()) {
            Some(value) => {
                out.insert(model.to_owned(), value);
            }
            None => warn(format!("{name}.\"{model}\"")),
        }
    }
    out
}

fn int64(
    t: &dyn TableLike,
    table: &str,
    key: &str,
    range: &std::ops::RangeInclusive<i64>,
    warn: &mut impl FnMut(String),
) -> Option<u64> {
    let item = t.get(key)?;
    match item.as_integer() {
        Some(v) if range.contains(&v) => u64::try_from(v).ok(),
        _ => {
            warn(format!("{table}.{key}"));
            None
        }
    }
}

fn int(
    t: &dyn TableLike,
    table: &str,
    key: &str,
    min: i64,
    max: i64,
    warn: &mut impl FnMut(String),
) -> Option<u32> {
    let item = t.get(key)?;
    match item.as_integer() {
        Some(v) if (min..=max).contains(&v) => u32::try_from(v).ok(),
        _ => {
            warn(format!("{table}.{key}"));
            None
        }
    }
}

/// A value for [`set_config_value`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigValue {
    /// A string.
    String(String),
    /// A list of strings.
    Strings(Vec<String>),
    /// An integer.
    Integer(i64),
    /// A boolean.
    Bool(bool),
    /// No value: the key's line goes, and the comments above it stay.
    Unset,
}

/// Why "set config value" refused (S35).
#[derive(Debug)]
pub enum SetConfigError {
    /// The key is not one this build knows.
    UnknownKey {
        /// The key as given.
        key: String,
    },
    /// The value has the wrong type for the key.
    WrongType {
        /// The key.
        key: String,
    },
    /// The value is out of the key's range (or an empty model name).
    OutOfRange {
        /// The key.
        key: String,
    },
    /// Something other than a table or plain value sits where the key goes, so the file would need rewriting.
    Conflict {
        /// The key or table that is in the way.
        key: String,
    },
    /// The file exists but cannot be read as TOML; it is left unchanged.
    Unreadable,
    /// Reading or writing the file failed.
    Store(StoreError),
}

impl fmt::Display for SetConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownKey { key } => write!(f, "unknown config key {key}"),
            Self::WrongType { key } => write!(f, "wrong value type for config key {key}"),
            Self::OutOfRange { key } => write!(f, "value out of range for config key {key}"),
            Self::Conflict { key } => write!(f, "config.toml has a conflicting {key}"),
            Self::Unreadable => f.write_str("config.toml cannot be read"),
            Self::Store(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for SetConfigError {}

/// Checks `key` and `value` against C2 and the ranges of S12 and S35.
fn check(key: &str, value: &ConfigValue) -> Result<(String, String), SetConfigError> {
    let owned = || key.to_owned();
    let mut parts = key.split('.');
    let (Some(table), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(SetConfigError::UnknownKey { key: owned() });
    };
    if table.is_empty() || name.is_empty() {
        return Err(SetConfigError::UnknownKey { key: owned() });
    }
    let range = match (table, name) {
        ("models", _) => {
            return match value {
                ConfigValue::String(s) if !is_valid_model_name(s) => {
                    Err(SetConfigError::OutOfRange { key: owned() })
                }
                ConfigValue::String(_) | ConfigValue::Unset => {
                    Ok((table.to_owned(), name.to_owned()))
                }
                _ => Err(SetConfigError::WrongType { key: owned() }),
            };
        }
        ("tasks", "resume_after_restart") | ("dreams", "enabled" | "keep_awake") => {
            return match value {
                ConfigValue::Bool(_) => Ok((table.to_owned(), name.to_owned())),
                _ => Err(SetConfigError::WrongType { key: owned() }),
            };
        }
        ("dreams", "agreed") => {
            return match value {
                ConfigValue::Strings(_) => Ok((table.to_owned(), name.to_owned())),
                _ => Err(SetConfigError::WrongType { key: owned() }),
            };
        }
        ("dreams", "agreed_at") => {
            return match value {
                ConfigValue::String(at) if parse_rfc3339(at).is_none() => {
                    Err(SetConfigError::OutOfRange { key: owned() })
                }
                ConfigValue::String(_) => Ok((table.to_owned(), name.to_owned())),
                _ => Err(SetConfigError::WrongType { key: owned() }),
            };
        }
        (DAILY_LIMITS, name) if *value == ConfigValue::Unset && field_of(name).is_some() => {
            return Ok((table.to_owned(), name.to_owned()));
        }
        (DAILY_LIMITS, name) => match field_of(name) {
            Some((_, unit)) => unit.range(),
            None => return Err(SetConfigError::UnknownKey { key: owned() }),
        },
        ("dreams", "nightly_tokens") => NIGHTLY_TOKENS_RANGE,
        ("agent", "layer1_retries") => 0..=10,
        ("shell", "timeout_seconds") => 1..=600,
        ("shell", "max_timeout_seconds") => 1..=3600,
        _ => return Err(SetConfigError::UnknownKey { key: owned() }),
    };
    match value {
        ConfigValue::Integer(v) if range.contains(v) => Ok((table.to_owned(), name.to_owned())),
        ConfigValue::Integer(_) => Err(SetConfigError::OutOfRange { key: owned() }),
        _ => Err(SetConfigError::WrongType { key: owned() }),
    }
}

/// The value as TOML; `None` for [`ConfigValue::Unset`].
fn toml_value(value: &ConfigValue) -> Option<Value> {
    Some(match value {
        ConfigValue::String(s) => Value::from(s.as_str()),
        ConfigValue::Strings(all) => Value::from(all.iter().map(String::as_str).collect::<Array>()),
        ConfigValue::Integer(i) => Value::from(*i),
        ConfigValue::Bool(b) => Value::from(*b),
        ConfigValue::Unset => return None,
    })
}

/// Keeps the old value's surrounding spacing and trailing comment.
fn replace_value(slot: &mut Value, mut new: Value) {
    let decor = slot.decor().clone();
    *new.decor_mut() = decor;
    *slot = new;
}

/// Sets one key in the freshly re-read file, keeping comments, order, unknown keys, endings and spacing; applies after a restart (S13, S35, R5, C1).
/// # Errors
/// As for [`set_config_values`].
pub fn set_config_value(path: &Path, key: &str, value: &ConfigValue) -> Result<(), SetConfigError> {
    set_config_values(path, &[(key, value.clone())])
}

/// Sets several keys with one write of the file, so either all of them hold or none does (V2.5 D10a CO1).
/// # Errors
/// [`SetConfigError::UnknownKey`], [`SetConfigError::WrongType`] or [`SetConfigError::OutOfRange`] before the file is touched; otherwise unreadable, conflict or I/O.
pub fn set_config_values(
    path: &Path,
    values: &[(&str, ConfigValue)],
) -> Result<(), SetConfigError> {
    edit_config(path, values).map(|_| ())
}

/// As [`set_config_values`], with the file's text as it was written.
fn edit_config(path: &Path, values: &[(&str, ConfigValue)]) -> Result<String, SetConfigError> {
    let places = values.iter().map(|(key, value)| check(key, value));
    let places = places.collect::<Result<Vec<_>, _>>()?;
    let (bom, original) = match fsx::read_file(path).map_err(SetConfigError::Store)? {
        None => (false, String::new()),
        Some(bytes) => {
            let (bom, body) = match bytes.strip_prefix(UTF8_BOM) {
                Some(rest) => (true, rest.to_vec()),
                None => (false, bytes),
            };
            (
                bom,
                String::from_utf8(body).map_err(|_| SetConfigError::Unreadable)?,
            )
        }
    };
    let mut doc = original
        .parse::<DocumentMut>()
        .map_err(|_| SetConfigError::Unreadable)?;
    let conflict = |key| SetConfigError::Conflict { key };
    for ((_, value), (table, name)) in values.iter().zip(&places) {
        if let Some(value) = toml_value(value) {
            put(&mut doc, (table, name), value).map_err(conflict)?;
        }
    }
    let mut edited = doc.to_string();
    for ((_, value), (table, name)) in values.iter().zip(&places) {
        if *value == ConfigValue::Unset {
            edited = without(&edited, (table, name)).map_err(conflict)?;
        }
    }
    let edited = restore_line_endings(&original, &edited);
    let mut bytes = Vec::with_capacity(edited.len() + 3);
    if bom {
        bytes.extend_from_slice(UTF8_BOM);
    }
    bytes.extend_from_slice(edited.as_bytes());
    fsx::write_whole_file(path, &bytes).map_err(SetConfigError::Store)?;
    Ok(edited)
}

/// Puts one value into its table; fails with the name of what is in the way.
fn put(
    doc: &mut DocumentMut,
    (table_name, name): (&str, &str),
    value: Value,
) -> Result<(), String> {
    if !doc.contains_key(table_name) {
        doc.insert(table_name, Item::Table(Table::new()));
    }
    match doc.get_mut(table_name) {
        Some(Item::Table(t)) => match t.get_mut(name) {
            Some(Item::Value(slot)) => replace_value(slot, value),
            Some(_) => return Err(format!("{table_name}.{name}")),
            None => {
                t.set_implicit(false);
                t.insert(name, Item::Value(value));
            }
        },
        Some(Item::Value(Value::InlineTable(t))) => match t.get_mut(name) {
            Some(slot) => replace_value(slot, value),
            None => {
                t.insert(name, value);
            }
        },
        _ => return Err(table_name.to_owned()),
    }
    Ok(())
}

/// The text without the lines of one key; fails with the name of what is in the way.
fn without(text: &str, (table_name, name): (&str, &str)) -> Result<String, String> {
    let key = || format!("{table_name}.{name}");
    let doc = Document::parse(text).map_err(|_| key())?;
    let span = match doc.get(table_name) {
        None => return Ok(text.to_owned()),
        Some(Item::Table(table)) => match table.get_key_value(name) {
            None => return Ok(text.to_owned()),
            Some((found, Item::Value(value))) => found.span().zip(value.span()),
            Some(_) => return Err(key()),
        },
        Some(Item::Value(Value::InlineTable(table))) if !table.contains_key(name) => {
            return Ok(text.to_owned());
        }
        Some(Item::Value(Value::InlineTable(_))) => {
            let mut doc = text.parse::<DocumentMut>().map_err(|_| key())?;
            let table = doc.get_mut(table_name).and_then(Item::as_inline_table_mut);
            table.ok_or_else(key)?.remove(name);
            return Ok(doc.to_string());
        }
        Some(_) => return Err(table_name.to_owned()),
    };
    let (found, value) = span.ok_or_else(key)?;
    let start = text[..found.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[value.end..].find('\n');
    let end = end.map_or(text.len(), |at| value.end + at + 1);
    Ok([&text[..start], &text[end..]].concat())
}

/// Splits text into (content without `\r\n` or `\n`, ending) pairs.
fn split_lines(text: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(i) = rest.find('\n') {
            let (line, after) = rest.split_at(i + 1);
            out.push(match line.strip_suffix("\r\n") {
                Some(content) => (content, "\r\n"),
                None => (&line[..line.len() - 1], "\n"),
            });
            rest = after;
        } else {
            out.push((rest, ""));
            rest = "";
        }
    }
    out
}

/// The TOML editor writes `\n` everywhere, so untouched lines get their own endings back and changed lines the file's usual one.
#[must_use]
pub fn restore_line_endings(original: &str, edited: &str) -> String {
    if !original.contains('\r') {
        return edited.to_owned();
    }
    let old = split_lines(original);
    let new = split_lines(edited);
    let crlf = old.iter().filter(|(_, e)| *e == "\r\n").count();
    let lf = old.iter().filter(|(_, e)| *e == "\n").count();
    let usual = if crlf >= lf { "\r\n" } else { "\n" };
    let prefix = old.iter().zip(&new).take_while(|(o, n)| o.0 == n.0).count();
    let max_suffix = old.len().min(new.len()) - prefix;
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(max_suffix)
        .take_while(|(o, n)| o.0 == n.0)
        .count();
    let mut out = String::with_capacity(edited.len() + new.len());
    for (i, (content, ending)) in new.iter().enumerate() {
        out.push_str(content);
        if ending.is_empty() {
            continue;
        }
        if i < prefix {
            out.push_str(if old[i].1.is_empty() { usual } else { old[i].1 });
        } else if i >= new.len() - suffix {
            let j = old.len() - (new.len() - i);
            out.push_str(if old[j].1.is_empty() { usual } else { old[j].1 });
        } else {
            out.push_str(usual);
        }
    }
    out
}

impl Store {
    /// Loads `config.toml` from the store's root (C1). See [`load_config`].
    #[must_use]
    pub fn load_config(&self) -> LoadedConfig {
        load_config(&config_path(self.root()))
    }

    /// Sets one key in the store's `config.toml`. See [`set_config_value`].
    /// # Errors
    /// As for [`set_config_value`].
    pub fn set_config_value(&self, key: &str, value: &ConfigValue) -> Result<(), SetConfigError> {
        self.set_config_values(&[(key, value.clone())])
    }

    /// Sets several keys in the store's `config.toml` at once. See [`set_config_values`].
    /// # Errors
    /// As for [`set_config_values`].
    pub fn set_config_values(&self, values: &[(&str, ConfigValue)]) -> Result<(), SetConfigError> {
        let _one = self.config_lock.lock();
        set_config_values(&config_path(self.root()), values)
    }

    /// Writes limits, and lets the whole table hold as it then stands in the file (b6 L8).
    pub(crate) fn write_limits(
        &self,
        values: &[(&str, ConfigValue)],
    ) -> Result<(), SetConfigError> {
        let _one = self.config_lock.lock();
        let text = edit_config(&config_path(self.root()), values)?;
        let doc = text.parse::<DocumentMut>();
        let doc = doc.map_err(|_| SetConfigError::Unreadable)?;
        self.set_daily_limits(daily_limits(doc.as_table(), &mut |_| {}));
        Ok(())
    }
}
