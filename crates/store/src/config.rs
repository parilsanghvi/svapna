//! `config.toml`: loading with per-key defaults and warnings (C1 to C3,
//! S12, S35), and the "set config value" API that keeps the user's file as
//! written (C4, S13, S35).
//!
//! The file is the user's: it carries no `v` (S7), svapna never creates it
//! just to fill in defaults (C1), and unknown keys are ignored and kept
//! (C3).

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

use crate::error::StoreError;
use crate::fsx;
use crate::layout::config_path;
use crate::store::Store;

/// The default wake model (C2; P1.3 pins the exact version name).
pub const DEFAULT_WAKE_MODEL: &str = "gemini-4-hydrogen";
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
/// The range of `providers.gemini.input_tpm."<model>"` (P1.3 V27, P1.4 L4).
pub const INPUT_TPM_RANGE: std::ops::RangeInclusive<i64> = 1..=100_000_000;

/// Token budgets per context part, `context.budget_tokens.<part>` (P1.4 C4,
/// F1). Each is 0 to 2,000,000.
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

/// Whether a model name is valid (P1.3 G1, V14, V29): non-empty, ASCII
/// letters, digits, `.`, `-` and `_` only, not starting with `.`, and never
/// containing `..`. An invalid `models.<role>` falls back with a warning
/// (C3, S35).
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
    gemini_input_tpm: BTreeMap<String, u64>,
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
            gemini_input_tpm: BTreeMap::new(),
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

    /// `models.<role>`; an unset or invalid role falls back to
    /// `models.wake` (S12).
    #[must_use]
    pub fn model_for(&self, role: &str) -> &str {
        self.models
            .get(role)
            .map_or_else(|| self.wake_model(), String::as_str)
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

    /// `providers.gemini.input_tpm."<model>"`: the per-model TPM overrides
    /// that are valid (P1.3 I6, V27; P1.4 L4). Unset by default (P1.3 D3).
    #[must_use]
    pub fn gemini_input_tpm(&self) -> &BTreeMap<String, u64> {
        &self.gemini_input_tpm
    }
}

/// A warning from loading `config.toml` (C3, S12, S35).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigWarning {
    /// The key's value has the wrong type or is out of range; its default
    /// (or, for `models.<role>`, `models.wake`) applies. A key naming a
    /// whole table (such as `shell`) means that table is not a table.
    InvalidValue {
        /// The dotted key.
        key: String,
    },
    /// `shell.timeout_seconds` exceeded the effective max and was clamped
    /// to it (S12, S35).
    Clamped {
        /// The dotted key: `shell.timeout_seconds`.
        key: String,
    },
    /// The file could not be read (a TOML syntax error, a duplicate key,
    /// not UTF-8, or still locked after 2 seconds): every default applies
    /// (S12).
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

/// Reads the file's text: `Ok(None)` when missing; `Err(())` when
/// unreadable. A UTF-8 BOM is dropped (S12).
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

/// Loads `config.toml` at `path` (C1, C3, S12, S35). A missing file gives
/// every default and no warning. Each warning is also written to the
/// diagnostics log, naming the key.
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
        config: Config::default(),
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
        for (model, item) in tpm.iter() {
            match item.as_integer() {
                Some(v) if INPUT_TPM_RANGE.contains(&v) => {
                    if let Ok(v) = u64::try_from(v) {
                        config.gemini_input_tpm.insert(model.to_owned(), v);
                    }
                }
                _ => warn(format!("providers.gemini.input_tpm.\"{model}\"")),
            }
        }
    }
    if config.shell_timeout_seconds > config.shell_max_timeout_seconds {
        config.shell_timeout_seconds = config.shell_max_timeout_seconds;
        warnings.push(ConfigWarning::Clamped {
            key: "shell.timeout_seconds".to_owned(),
        });
    }
    LoadedConfig { config, warnings }
}

/// The table `name` under the root: `None` when absent, or (with a warning
/// naming it) when it is not a table.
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

/// The table `name` inside `parent` (named `parent_key`): `None` when
/// absent, or (with a warning naming it) when it is not a table.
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
    /// A string, for `models.<role>`.
    String(String),
    /// An integer.
    Integer(i64),
    /// A boolean.
    Bool(bool),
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
    /// The file holds something other than a table or a plain value where
    /// the key goes, so the change cannot be applied without rewriting it.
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

/// Checks `key` and `value` against the keys of C2 and the ranges of S12
/// and S35. Returns the table and key names.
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
                ConfigValue::String(_) => Ok((table.to_owned(), name.to_owned())),
                _ => Err(SetConfigError::WrongType { key: owned() }),
            };
        }
        ("tasks", "resume_after_restart") => {
            return match value {
                ConfigValue::Bool(_) => Ok((table.to_owned(), name.to_owned())),
                _ => Err(SetConfigError::WrongType { key: owned() }),
            };
        }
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

fn toml_value(value: &ConfigValue) -> Value {
    match value {
        ConfigValue::String(s) => Value::from(s.as_str()),
        ConfigValue::Integer(i) => Value::from(*i),
        ConfigValue::Bool(b) => Value::from(*b),
    }
}

/// Puts `value` in `slot`, keeping the old value's surrounding spacing and
/// trailing comment.
fn replace_value(slot: &mut Value, value: &ConfigValue) {
    let decor = slot.decor().clone();
    let mut new = toml_value(value);
    *new.decor_mut() = decor;
    *slot = new;
}

/// Sets one config key in `config.toml` at `path` (S13, S35). The file is
/// re-read just before writing and the change is applied to that content:
/// comments, order, unknown keys, line endings, a BOM, and the spacing and
/// quoting of untouched lines are kept. A new key goes at the end of its
/// table; a missing table is created at the end of the file. The write is
/// temp-then-rename (R5). The running daemon applies it after a restart
/// (C1).
///
/// # Errors
///
/// [`SetConfigError::UnknownKey`], [`SetConfigError::WrongType`] or
/// [`SetConfigError::OutOfRange`] before the file is touched;
/// [`SetConfigError::Unreadable`] or [`SetConfigError::Conflict`] when the
/// existing file cannot take the change; [`SetConfigError::Store`] for I/O.
pub fn set_config_value(path: &Path, key: &str, value: &ConfigValue) -> Result<(), SetConfigError> {
    let (table_name, name) = check(key, value)?;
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
    let conflict = |k: &str| SetConfigError::Conflict { key: k.to_owned() };
    if !doc.contains_key(&table_name) {
        doc.insert(&table_name, Item::Table(Table::new()));
    }
    match doc.get_mut(&table_name) {
        Some(Item::Table(t)) => match t.get_mut(&name) {
            Some(Item::Value(slot)) => replace_value(slot, value),
            Some(_) => return Err(conflict(key)),
            None => {
                t.set_implicit(false);
                t.insert(&name, Item::Value(toml_value(value)));
            }
        },
        Some(Item::Value(Value::InlineTable(t))) => match t.get_mut(&name) {
            Some(slot) => replace_value(slot, value),
            None => {
                t.insert(&name, toml_value(value));
            }
        },
        _ => return Err(conflict(&table_name)),
    }
    let edited = restore_line_endings(&original, &doc.to_string());
    let mut bytes = Vec::with_capacity(edited.len() + 3);
    if bom {
        bytes.extend_from_slice(UTF8_BOM);
    }
    bytes.extend_from_slice(edited.as_bytes());
    fsx::write_whole_file(path, &bytes).map_err(SetConfigError::Store)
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

/// The TOML editor writes `\n` everywhere. This puts back each untouched
/// line's own ending (the lines before and after the one changed region)
/// and gives changed or new lines the file's usual ending.
fn restore_line_endings(original: &str, edited: &str) -> String {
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
    ///
    /// # Errors
    ///
    /// As for [`set_config_value`].
    pub fn set_config_value(&self, key: &str, value: &ConfigValue) -> Result<(), SetConfigError> {
        set_config_value(&config_path(self.root()), key, value)
    }
}
