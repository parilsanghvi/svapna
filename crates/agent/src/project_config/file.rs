//! A project config file's content: read with every rule checked, or refused with its first problem (O1 C2 to C8), and written new (O1 W6).

use std::collections::HashSet;
use std::fmt::Write as _;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use svapna_policy::validate_repo_glob;
use svapna_protocol::{
    ChatMode, ConfigProblem, ConfigProblemKind, DEFAULT_FOLDER, DEFAULT_GATE_RETRIES,
    DEFAULT_TIMEOUT_MINUTES, MAX_CHECK_NAME_CHARS, MAX_CHECKS, MAX_COMMAND_CHARS,
    MAX_CRITERIA_CHARS, MAX_FOLDER_CHARS, MAX_GATE_RETRIES, MAX_GLOB_CHARS, MAX_GLOBS,
    MAX_INSTALL_CHARS, MAX_TIMEOUT_MINUTES, MIN_TIMEOUT_MINUTES, ProjectCheck, ProjectConfig,
};
use toml_edit::{Array, Document, InlineTable, Item, Table, TableLike, Value as Toml};

/// The config file's format version (C3).
const CONFIG_VERSION: i64 = 1;

/// The largest config file svapna reads or writes (C8, W5).
pub(super) const MAX_FILE_BYTES: usize = 1024 * 1024;

/// The most unknown keys a status lists (C6).
const MAX_UNKNOWN_KEYS: usize = 100;

pub(super) const BOM: &str = "\u{feff}";

/// The fields outside the check lists, in C2's order.
pub(super) const FIELDS: [&str; 10] = [
    "defaultMode",
    "gateRetries",
    "escalation",
    "reviewMinimum",
    "criteria",
    "testFiles",
    "checkConfig",
    "criticalPaths",
    "install",
    "copyIgnored",
];

/// The fields a new file puts after a blank line (C2, W6).
const GROUP_STARTS: [&str; 4] = ["defaultMode", "criteria", "testFiles", "install"];

/// A check's attributes besides its name, in C3's order.
pub(super) const ATTRIBUTES: [&str; 3] = ["command", "folder", "timeoutMinutes"];

/// A usable file's values with defaults filled in, and the keys it ignored (C6).
#[derive(Debug, Clone)]
pub(super) struct Parsed {
    pub(super) config: ProjectConfig,
    pub(super) unknown_keys: Vec<String>,
}

type Read<T> = Result<T, ConfigProblem>;

pub(super) const fn problem(kind: ConfigProblemKind) -> ConfigProblem {
    ConfigProblem { kind, field: None }
}

fn wrong_type(field: &str) -> ConfigProblem {
    ConfigProblem {
        kind: ConfigProblemKind::WrongType,
        field: Some(field.to_owned()),
    }
}

fn invalid(field: &str) -> ConfigProblem {
    ConfigProblem {
        kind: ConfigProblemKind::InvalidValue,
        field: Some(field.to_owned()),
    }
}

fn require(ok: bool, field: &str) -> Read<()> {
    if ok { Ok(()) } else { Err(invalid(field)) }
}

/// Text with each CRLF read as LF (C3, W6).
pub(super) fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn fits(text: &str, max: usize) -> bool {
    text.chars().nth(max).is_none()
}

/// Whether a one-line value keeps to `max` characters, isn't blank and holds no control character but tab (C3, C5).
fn is_line(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && fits(text, max) && text.chars().all(|c| c == '\t' || !c.is_control())
}

fn is_trimmed_line(text: &str, max: usize) -> bool {
    is_line(text, max) && text.trim() == text
}

/// C3's rule for a check's folder (Z1, Z16).
fn is_folder(text: &str) -> bool {
    is_trimmed_line(text, MAX_FOLDER_CHARS)
        && !text.contains(':')
        && (text == DEFAULT_FOLDER
            || text
                .split(['/', '\\'])
                .all(|part| !part.is_empty() && !part.ends_with([' ', '.'])))
}

fn is_criteria(text: &str) -> bool {
    fits(text, MAX_CRITERIA_CHARS)
        && text
            .chars()
            .all(|c| matches!(c, '\t' | '\n') || !c.is_control())
}

fn text_at<'a>(table: &'a dyn TableLike, key: &str, field: &str) -> Read<Option<&'a str>> {
    table
        .get(key)
        .map(|item| item.as_str().ok_or_else(|| wrong_type(field)))
        .transpose()
}

fn integer_at(table: &dyn TableLike, key: &str, field: &str) -> Read<Option<i64>> {
    table
        .get(key)
        .map(|item| item.as_integer().ok_or_else(|| wrong_type(field)))
        .transpose()
}

/// A field with a fixed set of values, named as on the wire.
fn choice_at<T: DeserializeOwned + Default>(doc: &Table, field: &str) -> Read<T> {
    match text_at(doc, field, field)? {
        None => Ok(T::default()),
        Some(name) => {
            serde_json::from_value(Value::String(name.to_owned())).map_err(|_| invalid(field))
        }
    }
}

/// A check list's tables, as an array of tables or an inline array; `None` for an element that is no table.
fn check_tables<'a>(doc: &'a Table, field: &str) -> Read<Vec<Option<&'a dyn TableLike>>> {
    match doc.get(field) {
        None => Ok(Vec::new()),
        Some(Item::ArrayOfTables(tables)) => {
            Ok(tables.iter().map(|t| Some(t as &dyn TableLike)).collect())
        }
        Some(Item::Value(Toml::Array(array))) => Ok(array
            .iter()
            .map(|v| v.as_inline_table().map(|t| t as &dyn TableLike))
            .collect()),
        Some(_) => Err(wrong_type(field)),
    }
}

fn check_at(table: &dyn TableLike, at: &str, names: &mut HashSet<String>) -> Read<ProjectCheck> {
    let field = format!("{at}.name");
    let name = text_at(table, "name", &field)?.unwrap_or_default();
    require(
        is_trimmed_line(name, MAX_CHECK_NAME_CHARS) && names.insert(name.to_owned()),
        &field,
    )?;
    let field = format!("{at}.command");
    let command = text_at(table, "command", &field)?.unwrap_or_default();
    require(is_line(command, MAX_COMMAND_CHARS), &field)?;
    let field = format!("{at}.folder");
    let folder = text_at(table, "folder", &field)?.unwrap_or(DEFAULT_FOLDER);
    require(is_folder(folder), &field)?;
    let field = format!("{at}.timeoutMinutes");
    let timeout_minutes =
        integer_at(table, "timeoutMinutes", &field)?.unwrap_or(DEFAULT_TIMEOUT_MINUTES);
    require(
        (MIN_TIMEOUT_MINUTES..=MAX_TIMEOUT_MINUTES).contains(&timeout_minutes),
        &field,
    )?;
    Ok(ProjectCheck {
        name: name.to_owned(),
        command: command.to_owned(),
        folder: folder.to_owned(),
        timeout_minutes,
    })
}

fn checks_at(doc: &Table, field: &str, names: &mut HashSet<String>) -> Read<Vec<ProjectCheck>> {
    let tables = check_tables(doc, field)?;
    require(tables.len() <= MAX_CHECKS, field)?;
    tables
        .into_iter()
        .enumerate()
        .map(|(i, table)| {
            let at = format!("{field}[{i}]");
            check_at(table.ok_or_else(|| wrong_type(&at))?, &at, names)
        })
        .collect()
}

fn globs_at(doc: &Table, field: &str) -> Read<Vec<String>> {
    let Some(item) = doc.get(field) else {
        return Ok(Vec::new());
    };
    let array = item.as_array().ok_or_else(|| wrong_type(field))?;
    require(array.len() <= MAX_GLOBS, field)?;
    array
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let at = format!("{field}[{i}]");
            let glob = value.as_str().ok_or_else(|| wrong_type(&at))?;
            require(
                is_trimmed_line(glob, MAX_GLOB_CHARS) && validate_repo_glob(glob),
                &at,
            )?;
            Ok(glob.to_owned())
        })
        .collect()
}

fn criteria_at(doc: &Table) -> Read<String> {
    let criteria = lf(text_at(doc, "criteria", "criteria")?.unwrap_or_default());
    require(is_criteria(&criteria), "criteria")?;
    Ok(criteria)
}

fn install_at(doc: &Table) -> Read<String> {
    let install = text_at(doc, "install", "install")?.unwrap_or_default();
    require(
        install.is_empty() || is_line(install, MAX_INSTALL_CHARS),
        "install",
    )?;
    Ok(install.to_owned())
}

fn gate_retries_at(doc: &Table) -> Read<i64> {
    let retries = integer_at(doc, "gateRetries", "gateRetries")?.unwrap_or(DEFAULT_GATE_RETRIES);
    require((0..=MAX_GATE_RETRIES).contains(&retries), "gateRetries")?;
    Ok(retries)
}

/// The keys that are not C3's, as C6 lists them.
fn unknown_keys(doc: &Table) -> Vec<String> {
    let mut keys: Vec<String> = doc
        .iter()
        .map(|(key, _)| key)
        .filter(|key| !["v", "test", "constraint"].contains(key) && !FIELDS.contains(key))
        .map(str::to_owned)
        .collect();
    for field in ["test", "constraint"] {
        let tables = check_tables(doc, field).unwrap_or_default();
        for (i, table) in tables.into_iter().flatten().enumerate() {
            keys.extend(
                table
                    .iter()
                    .map(|(key, _)| key)
                    .filter(|key| *key != "name" && !ATTRIBUTES.contains(key))
                    .map(|key| format!("{field}[{i}].{key}")),
            );
        }
    }
    keys.sort_unstable();
    keys.truncate(MAX_UNKNOWN_KEYS);
    keys
}

/// Plan is no project's mode yet, so its word is as unknown as any other (b7 MD5).
fn default_mode_at(doc: &Table) -> Read<ChatMode> {
    let mode = choice_at(doc, "defaultMode")?;
    require(mode != ChatMode::Plan, "defaultMode")?;
    Ok(mode)
}

/// Reads every value in C3's order, so the first problem is P4's.
fn config_at(doc: &Table) -> Read<ProjectConfig> {
    let mut names = HashSet::new();
    Ok(ProjectConfig {
        test: checks_at(doc, "test", &mut names)?,
        constraint: checks_at(doc, "constraint", &mut names)?,
        criteria: criteria_at(doc)?,
        test_files: globs_at(doc, "testFiles")?,
        check_config: globs_at(doc, "checkConfig")?,
        critical_paths: globs_at(doc, "criticalPaths")?,
        copy_ignored: globs_at(doc, "copyIgnored")?,
        install: install_at(doc)?,
        default_mode: default_mode_at(doc)?,
        gate_retries: gate_retries_at(doc)?,
        escalation: choice_at(doc, "escalation")?,
        review_minimum: choice_at(doc, "reviewMinimum")?,
    })
}

/// Reads a config's text, its BOM set aside.
fn parse_text(text: &str) -> Read<Parsed> {
    if text.is_empty() {
        return Err(problem(ConfigProblemKind::Empty));
    }
    let doc = Document::parse(text).map_err(|_| problem(ConfigProblemKind::Syntax))?;
    let doc = doc.as_table();
    if doc.get("v").and_then(Item::as_integer) != Some(CONFIG_VERSION) {
        return Err(problem(ConfigProblemKind::Version));
    }
    Ok(Parsed {
        config: config_at(doc)?,
        unknown_keys: unknown_keys(doc),
    })
}

/// Reads a whole config file's bytes (C2 to C8).
pub(super) fn parse(bytes: &[u8]) -> Read<Parsed> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(problem(ConfigProblemKind::TooLarge));
    }
    let body = bytes.strip_prefix(BOM.as_bytes()).unwrap_or(bytes);
    let text = std::str::from_utf8(body).map_err(|_| problem(ConfigProblemKind::NotUtf8))?;
    parse_text(text)
}

/// A JSON value as TOML; null becomes a boolean, which no field takes.
fn toml_of(value: &Value) -> Toml {
    match value {
        Value::Null => false.into(),
        Value::Bool(b) => (*b).into(),
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| n.as_f64().unwrap_or_default().into(), Into::into),
        Value::String(s) => s.as_str().into(),
        Value::Array(entries) => Toml::Array(entries.iter().map(toml_of).collect::<Array>()),
        Value::Object(entries) => Toml::InlineTable(
            entries
                .iter()
                .map(|(key, value)| (key.as_str(), toml_of(value)))
                .collect::<InlineTable>(),
        ),
    }
}

/// Reads a config sent by the app with the file's own rules; a missing value is a problem, never a default (W5).
pub(super) fn from_wire(config: &Map<String, Value>) -> Read<ProjectConfig> {
    let mut doc = Table::new();
    for field in ["test", "constraint"].into_iter().chain(FIELDS) {
        let mut value = toml_of(config.get(field).unwrap_or(&Value::Null));
        if field == "test" || field == "constraint" {
            let checks = value.as_array_mut().into_iter().flat_map(Array::iter_mut);
            for check in checks.filter_map(Toml::as_inline_table_mut) {
                for attribute in ["name"].into_iter().chain(ATTRIBUTES) {
                    check.get_or_insert(attribute, false);
                }
            }
        }
        doc.insert(field, Item::Value(value));
    }
    config_at(&doc)
}

/// Checks values with the file's own rules (W5).
pub(super) fn validate(config: &ProjectConfig) -> Read<()> {
    match serde_json::to_value(config) {
        Ok(Value::Object(config)) => from_wire(&config).map(|_| ()),
        _ => Err(problem(ConfigProblemKind::WrongType)),
    }
}

/// The wire name of a unit enum value, which is also its name in the file.
pub(super) fn wire_name<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => name,
        _ => String::new(),
    }
}

fn escape_into(out: &mut String, c: char) {
    match c {
        '\\' => out.push_str("\\\\"),
        '\t' => out.push_str("\\t"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        c if c.is_control() => {
            let _ = write!(out, "\\u{:04X}", u32::from(c));
        }
        c => out.push(c),
    }
}

/// A TOML basic string.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        if c == '"' {
            out.push_str("\\\"");
        } else {
            escape_into(&mut out, c);
        }
    }
    out.push('"');
    out
}

/// `criteria` as a basic string, multi-line when it holds a line break (Z27).
fn criteria_value(text: &str) -> String {
    if !text.contains('\n') {
        return quoted(text);
    }
    let mut out = String::from("\"\"\"\n");
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => out.push('\n'),
            '"' => {
                if chars.peek().is_none_or(|next| *next == '"') {
                    out.push('\\');
                }
                out.push('"');
            }
            c => escape_into(&mut out, c),
        }
    }
    out.push_str("\"\"\"");
    out
}

fn list_value(entries: &[String]) -> String {
    let entries: Vec<String> = entries.iter().map(|e| quoted(e)).collect();
    format!("[{}]", entries.join(", "))
}

/// One of [`FIELDS`] as TOML, its line breaks LF.
pub(super) fn field_value(config: &ProjectConfig, field: &str) -> String {
    match field {
        "defaultMode" => quoted(&wire_name(&config.default_mode)),
        "gateRetries" => config.gate_retries.to_string(),
        "escalation" => quoted(&wire_name(&config.escalation)),
        "reviewMinimum" => quoted(&wire_name(&config.review_minimum)),
        "criteria" => criteria_value(&config.criteria),
        "testFiles" => list_value(&config.test_files),
        "checkConfig" => list_value(&config.check_config),
        "criticalPaths" => list_value(&config.critical_paths),
        "install" => quoted(&config.install),
        _ => list_value(&config.copy_ignored),
    }
}

/// One of [`ATTRIBUTES`] of a check as TOML.
pub(super) fn attribute_value(check: &ProjectCheck, attribute: &str) -> String {
    match attribute {
        "command" => quoted(&check.command),
        "folder" => quoted(&check.folder),
        _ => check.timeout_minutes.to_string(),
    }
}

/// A new check's table after a blank line, every attribute present, its line breaks LF.
pub(super) fn new_table(list: &str, check: &ProjectCheck) -> String {
    let mut out = format!("\n[[{list}]]\nname = {}\n", quoted(&check.name));
    for attribute in ATTRIBUTES {
        let _ = writeln!(out, "{attribute} = {}", attribute_value(check, attribute));
    }
    out
}

/// A new file: every field in C2's order, LF line breaks, no comments (W6, Z12, Z27).
pub(super) fn new_file(config: &ProjectConfig) -> String {
    let mut out = format!("v = {CONFIG_VERSION}\n");
    for field in FIELDS {
        if GROUP_STARTS.contains(&field) {
            out.push('\n');
        }
        let _ = writeln!(out, "{field} = {}", field_value(config, field));
    }
    let lists = [("test", &config.test), ("constraint", &config.constraint)];
    if lists.iter().any(|(_, checks)| checks.is_empty()) {
        out.push('\n');
    }
    for (list, checks) in lists {
        if checks.is_empty() {
            let _ = writeln!(out, "{list} = []");
        }
    }
    for (list, checks) in lists {
        for check in checks {
            out.push_str(&new_table(list, check));
        }
    }
    out
}
