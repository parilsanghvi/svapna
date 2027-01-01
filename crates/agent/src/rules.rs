//! Each project's rules file, `rules/<projectId>.toml`, and its hash sidecar: read again when it changes, held until acknowledged when changed outside, and written only by Always allow, Undo and the rules list (P2.4 R1 to R7, AU1 to AU3, O9 RW).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use svapna_policy::{
    Decision, Rule, RuleDraft, RulePattern, RuleProblem, RuleSet, RuleSource, ToolClass,
    names_interpreter,
};
use svapna_protocol::{
    RuleChange, RuleChangeKind, RuleClass, RuleVerdict, RuleView, RulesListResult, RulesState,
    RulesStatusParams,
};
use svapna_store::{
    ProjectId, StoreError, layout, read_whole_file, restore_line_endings, rfc3339_utc,
    write_file_whole,
};
use toml_edit::{ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value as Toml};

mod outside;

pub use outside::{OutsideBlocks, OutsideRules, OutsideTool, Remembered, Rests};

/// The rules file's format version (R1).
pub const RULES_VERSION: i64 = 1;

/// The sidecar's format version (R6).
const SIDECAR_VERSION: u64 = 1;

const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// Called whenever a project's `rules.status` changes (R7).
pub type StatusListener = Arc<dyn Fn(&RulesStatusParams) + Send + Sync>;

/// What a verdict may use of a project's rules (R5, R6, AU1).
#[derive(Debug, Clone)]
pub struct RulesView {
    /// The project's rules state.
    pub state: RulesState,
    /// The user rules that apply now: all of them when `ok`, only deny and ask rules when changed outside, none when unreadable.
    pub rules: RuleSet,
}

impl RulesView {
    /// Whether Always allow may be offered (Q20: not while unreadable).
    #[must_use]
    pub fn offers_always_allow(&self) -> bool {
        self.state != RulesState::Unreadable
    }
}

/// Why a rules change was refused.
#[derive(Debug)]
pub enum RulesError {
    /// The file can't be read, so it isn't written (R5, Q20).
    Unreadable,
    /// The file changed outside the app and waits for an acknowledge (O9 RW2, RW3).
    Held,
    /// An allow rule, or one that fails P2.1 R6's checks (O9 RW2).
    Invalid,
    /// The id is not exactly one rule in the file, or not an allow rule for an Undo (AU3, O9 RW3).
    UnknownRule,
    /// The file's hash is not the one given (R7, O9 RW2).
    HashMismatch,
    /// The store failed.
    Store(StoreError),
}

impl std::fmt::Display for RulesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable => f.write_str("the rules file can't be read"),
            Self::Held => f.write_str("the rules file changed outside svapna"),
            Self::Invalid => f.write_str("the rule can't be used"),
            Self::UnknownRule => f.write_str("no such rule"),
            Self::HashMismatch => f.write_str("the rules file changed"),
            Self::Store(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for RulesError {}

/// The file as svapna last wrote it or the user acknowledged it (R6): its hash, `None` for no file, and its rules in display form.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Recorded {
    hash: Option<String>,
    rules: Vec<(String, String)>,
}

/// What a read of the file found.
#[derive(Debug, Clone)]
enum Content {
    Missing,
    Unreadable,
    Rules {
        /// The valid rules, in file order.
        rules: Vec<Rule>,
        /// Ids of allow rules that are reported and ignored (R2).
        ignored: Vec<String>,
        /// Every rule in display form, for the changes list (R7).
        shown: Vec<(String, String)>,
        /// The valid rules' `createdAt` by id, where given.
        created: HashMap<String, String>,
    },
}

impl Content {
    fn shown(&self) -> Vec<(String, String)> {
        match self {
            Self::Rules { shown, .. } => shown.clone(),
            Self::Missing | Self::Unreadable => Vec::new(),
        }
    }
}

/// The file's size and modification time, compared before each verdict (R3).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

#[derive(Debug, Clone)]
struct Snapshot {
    /// `None` for a missing file.
    stamp: Option<Stamp>,
    hash: Option<String>,
    content: Content,
}

#[derive(Debug, Default)]
struct Project {
    sidecar_read: bool,
    recorded: Option<Recorded>,
    snapshot: Option<Snapshot>,
    last_sent: Option<RulesStatusParams>,
}

#[derive(Debug, Default)]
struct Slot {
    /// Serialises changes to the file (R4).
    write: Mutex<()>,
    state: Mutex<Project>,
}

/// Every project's rules, read lazily and shared by all chats (R3, AU2).
pub struct RulesBook {
    home: PathBuf,
    slots: Mutex<HashMap<String, Arc<Slot>>>,
    listener: Mutex<Option<StatusListener>>,
    /// The list of outside servers, whose names the rules on them show (V2.6 MCP4 U2).
    servers: Mutex<Option<Arc<svapna_mcp::ToolServerBook>>>,
}

impl std::fmt::Debug for RulesBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RulesBook")
            .field("home", &self.home)
            .finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Bytes in lowercase hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

/// The SHA-256 of `bytes` in lowercase hex.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn verdict_of(text: &str) -> Option<Decision> {
    match text {
        "allow" => Some(Decision::Allow),
        "ask" => Some(Decision::Ask),
        "deny" => Some(Decision::Deny),
        _ => None,
    }
}

fn class_of(text: &str) -> ToolClass {
    match text {
        "read" => ToolClass::Read,
        "write" => ToolClass::Write,
        "shell" => ToolClass::Shell,
        "outside" => ToolClass::Outside,
        other => ToolClass::Unknown(other.to_owned()),
    }
}

/// One `[[rule]]` table as a rule; `Err(())` for a missing or unknown verdict, and the flag for a malformed field.
fn rule_of(t: &dyn TableLike) -> Result<(Rule, bool), ()> {
    let verdict = t
        .get("verdict")
        .and_then(Item::as_str)
        .and_then(verdict_of)
        .ok_or(())?;
    let mut malformed = false;
    let id = match t.get("id") {
        Some(item) => item.as_str().map_or_else(
            || {
                malformed = true;
                String::new()
            },
            str::to_owned,
        ),
        None => String::new(),
    };
    let class = t
        .get("class")
        .and_then(Item::as_str)
        .map_or_else(|| ToolClass::Unknown(String::new()), class_of);
    let pattern = if class == ToolClass::Shell {
        let mut words = Vec::new();
        match t.get("words").and_then(Item::as_array) {
            Some(array) => {
                for w in array {
                    match w.as_str() {
                        Some(s) => words.push(s.to_owned()),
                        None => malformed = true,
                    }
                }
            }
            None => malformed = true,
        }
        let exact = match t.get("exact") {
            None => false,
            Some(item) => item.as_bool().unwrap_or_else(|| {
                malformed = true;
                false
            }),
        };
        let mut words = words.into_iter();
        RulePattern::Shell {
            command: words.next().unwrap_or_default(),
            args: words.collect(),
            exact,
        }
    } else if class == ToolClass::Outside {
        let mut text = |field: &str| {
            let item = t.get(field)?;
            malformed |= item.as_str().is_none();
            item.as_str().map(str::to_owned)
        };
        let is_allow = verdict == Decision::Allow;
        RulePattern::Outside {
            server: text("server").unwrap_or_default(),
            tool: text("tool"),
            entry: is_allow.then(|| text("entry")).flatten(),
            version: is_allow.then(|| text("version")).flatten(),
        }
    } else {
        let glob = t
            .get("glob")
            .and_then(Item::as_str)
            .map_or_else(String::new, str::to_owned);
        RulePattern::Path { glob }
    };
    Ok((
        Rule {
            id,
            class,
            pattern,
            verdict,
            source: RuleSource::User,
        },
        malformed,
    ))
}

/// The tables of the `rule` key: an array of tables or an inline array of tables; `Err(())` for anything else.
fn rule_tables(doc: &DocumentMut) -> Result<Vec<&dyn TableLike>, ()> {
    match doc.get("rule") {
        None => Ok(Vec::new()),
        Some(Item::ArrayOfTables(aot)) => Ok(aot.iter().map(|t| t as &dyn TableLike).collect()),
        Some(Item::Value(Toml::Array(array))) => array
            .iter()
            .map(|v| v.as_inline_table().map(|t| t as &dyn TableLike).ok_or(()))
            .collect(),
        Some(_) => Err(()),
    }
}

/// The UTF-8 text of a rules file, its BOM set aside.
fn text_of(bytes: &[u8]) -> Option<(bool, &str)> {
    let (bom, body) = match bytes.strip_prefix(UTF8_BOM) {
        Some(rest) => (true, rest),
        None => (false, bytes),
    };
    std::str::from_utf8(body).ok().map(|t| (bom, t))
}

/// Reads a rules file's content (R2, R5, Q25).
fn parse(bytes: &[u8]) -> Content {
    if bytes.is_empty() {
        return Content::Unreadable;
    }
    let Some((_, text)) = text_of(bytes) else {
        return Content::Unreadable;
    };
    let Ok(doc) = text.parse::<DocumentMut>() else {
        return Content::Unreadable;
    };
    if doc.get("v").and_then(Item::as_integer) != Some(RULES_VERSION) {
        return Content::Unreadable;
    }
    let Ok(tables) = rule_tables(&doc) else {
        return Content::Unreadable;
    };
    let mut parsed = Vec::new();
    let mut malformed_ids = Vec::new();
    let mut shown = Vec::new();
    let mut created = HashMap::new();
    for t in tables {
        let Ok((rule, malformed)) = rule_of(t) else {
            return Content::Unreadable;
        };
        shown.push((rule.id.clone(), rule.to_string()));
        if malformed {
            if rule.verdict != Decision::Allow {
                return Content::Unreadable;
            }
            malformed_ids.push(rule.id.clone());
            continue;
        }
        if let Some(at) = t.get("createdAt").and_then(Item::as_str) {
            created.insert(rule.id.clone(), at.to_owned());
        }
        parsed.push(rule);
    }
    let checked = RuleSet::new(parsed.clone());
    let mut ignored = malformed_ids;
    let mut bad = Vec::new();
    for invalid in checked.invalid() {
        if invalid.problem == RuleProblem::DuplicateId || invalid.rule.verdict != Decision::Allow {
            return Content::Unreadable;
        }
        ignored.push(invalid.rule.id.clone());
        bad.push(invalid.rule.clone());
    }
    let rules = parsed.into_iter().filter(|r| !bad.contains(r)).collect();
    Content::Rules {
        rules,
        ignored,
        shown,
        created,
    }
}

/// A valid rule as the rules list shows it (O9 RW1); `None` for a verdict or class no valid rule has.
fn view_of(rule: &Rule, created: &HashMap<String, String>) -> Option<RuleView> {
    let verdict = match rule.verdict {
        Decision::Allow => RuleVerdict::Allow,
        Decision::Ask => RuleVerdict::Ask,
        Decision::Deny => RuleVerdict::Deny,
        Decision::Judge => return None,
    };
    let class = match rule.class {
        ToolClass::Read => RuleClass::Read,
        ToolClass::Write => RuleClass::Write,
        ToolClass::Shell => RuleClass::Shell,
        ToolClass::Outside => RuleClass::Outside,
        ToolClass::Unknown(_) => return None,
    };
    let (exact, interpreter) = match &rule.pattern {
        RulePattern::Path { .. } | RulePattern::Outside { .. } => (None, None),
        RulePattern::Shell { command, exact, .. } => {
            let allow = verdict == RuleVerdict::Allow;
            let warns = allow && !exact && names_interpreter(command);
            (allow.then_some(*exact), warns.then(|| command.clone()))
        }
    };
    Some(RuleView {
        rule_id: rule.id.clone(),
        verdict,
        class,
        display: rule.to_string(),
        exact,
        created_at: created.get(&rule.id).cloned(),
        interpreter,
        outside: None,
    })
}

/// Reads the sidecar; a missing, damaged or newer one counts as no recorded hash (Q29).
fn read_sidecar(bytes: Option<Vec<u8>>) -> Option<Recorded> {
    let value: Value = serde_json::from_slice(&bytes?).ok()?;
    if value.get("v").and_then(Value::as_u64) != Some(SIDECAR_VERSION) {
        return None;
    }
    let hash = match value.get("hash")? {
        Value::Null => None,
        Value::String(h) => Some(h.clone()),
        _ => return None,
    };
    let rules = value
        .get("rules")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |rules| {
            rules
                .iter()
                .filter_map(|r| {
                    Some((
                        r.get("id")?.as_str()?.to_owned(),
                        r.get("rule")?.as_str()?.to_owned(),
                    ))
                })
                .collect()
        });
    Some(Recorded { hash, rules })
}

fn sidecar_bytes(recorded: &Recorded) -> Vec<u8> {
    let rules: Vec<Value> = recorded
        .rules
        .iter()
        .map(|(id, rule)| json!({ "id": id, "rule": rule }))
        .collect();
    let mut bytes = serde_json::to_vec(&json!({
        "v": SIDECAR_VERSION,
        "hash": recorded.hash,
        "rules": rules,
    }))
    .unwrap_or_default();
    bytes.push(b'\n');
    bytes
}

fn stamp_now(path: &std::path::Path) -> Option<Stamp> {
    std::fs::metadata(path).ok().map(|m| Stamp {
        len: m.len(),
        modified: m.modified().ok(),
    })
}

/// How the file stands against the recorded hash (R5, R6, Q23).
fn state_of(project: &Project) -> RulesState {
    let Some(snapshot) = &project.snapshot else {
        return RulesState::Unreadable;
    };
    match (&snapshot.content, &project.recorded) {
        (Content::Unreadable, _) => RulesState::Unreadable,
        (Content::Missing, None) => RulesState::Ok,
        (_, Some(recorded)) if recorded.hash == snapshot.hash => RulesState::Ok,
        (_, None | Some(_)) => RulesState::ChangedOutside,
    }
}

/// The rules added, removed and changed since the acknowledged file (R7).
fn changes(before: &[(String, String)], after: &[(String, String)]) -> Vec<RuleChange> {
    let mut out = Vec::new();
    for (id, rule) in after {
        match before.iter().find(|(b, _)| b == id) {
            None => out.push(RuleChange {
                change: RuleChangeKind::Added,
                rule_id: id.clone(),
                rule: rule.clone(),
                previous: None,
                rests: None,
            }),
            Some((_, old)) if old != rule => out.push(RuleChange {
                change: RuleChangeKind::Changed,
                rule_id: id.clone(),
                rule: rule.clone(),
                previous: Some(old.clone()),
                rests: None,
            }),
            Some(_) => {}
        }
    }
    for (id, rule) in before {
        if !after.iter().any(|(a, _)| a == id) {
            out.push(RuleChange {
                change: RuleChangeKind::Removed,
                rule_id: id.clone(),
                rule: rule.clone(),
                previous: None,
                rests: None,
            });
        }
    }
    out
}

/// The edited file's text with the original's line endings kept: untouched lines their own, new lines the usual one (R4, P1.2 S13).
fn rendered(original: Option<&str>, doc: &DocumentMut) -> String {
    let edited = doc.to_string();
    match original {
        Some(text) => restore_line_endings(text, &edited),
        None => edited,
    }
}

/// The table one new rule becomes (R2).
fn rule_table(rule: &Rule, created_at: &str) -> Table {
    let mut t = Table::new();
    t.insert("id", toml_edit::value(rule.id.as_str()));
    t.insert("class", toml_edit::value(rule.class.as_str()));
    t.insert("verdict", toml_edit::value(rule.verdict.to_string()));
    match &rule.pattern {
        RulePattern::Shell {
            command,
            args,
            exact,
        } => {
            let mut words = toml_edit::Array::new();
            words.push(command.as_str());
            for a in args {
                words.push(a.as_str());
            }
            t.insert("words", toml_edit::value(words));
            t.insert("exact", toml_edit::value(*exact));
        }
        RulePattern::Path { glob } => {
            t.insert("glob", toml_edit::value(glob.as_str()));
        }
        RulePattern::Outside {
            server,
            tool,
            entry,
            version,
        } => {
            t.insert("server", toml_edit::value(server.as_str()));
            for (field, value) in [("tool", tool), ("entry", entry), ("version", version)] {
                if let Some(value) = value {
                    t.insert(field, toml_edit::value(value.as_str()));
                }
            }
        }
    }
    t.insert("createdAt", toml_edit::value(created_at));
    t
}

fn file_bytes(bom: bool, original: Option<&str>, doc: &DocumentMut) -> Vec<u8> {
    let mut out = Vec::new();
    if bom {
        out.extend_from_slice(UTF8_BOM);
    }
    out.extend_from_slice(rendered(original, doc).as_bytes());
    out
}

/// The file's bytes with one more rule at the end (R4).
fn with_rule(bytes: Option<&[u8]>, rule: &Rule) -> Result<Vec<u8>, RulesError> {
    let (bom, mut doc) = match bytes {
        None => {
            let mut doc = DocumentMut::new();
            doc.insert("v", toml_edit::value(RULES_VERSION));
            (false, doc)
        }
        Some(b) => {
            let (bom, text) = text_of(b).ok_or(RulesError::Unreadable)?;
            (
                bom,
                text.replace("\r\n", "\n")
                    .parse::<DocumentMut>()
                    .map_err(|_| RulesError::Unreadable)?,
            )
        }
    };
    let original = bytes.and_then(text_of).map(|(_, t)| t);
    let table = rule_table(rule, &rfc3339_utc(SystemTime::now()));
    match doc.get_mut("rule") {
        None => {
            let mut aot = ArrayOfTables::new();
            aot.push(table);
            doc.insert("rule", Item::ArrayOfTables(aot));
        }
        Some(Item::ArrayOfTables(aot)) => aot.push(table),
        Some(Item::Value(Toml::Array(array))) => {
            let inline: InlineTable = table.into_inline_table();
            array.push(inline);
        }
        Some(_) => return Err(RulesError::Unreadable),
    }
    Ok(file_bytes(bom, original, &doc))
}

/// The file's bytes without the rule `rule_id`, and that rule's verdict (R4); `None` when not exactly one rule has the id, or `may_go` refuses its verdict.
fn without_rule(
    bytes: &[u8],
    rule_id: &str,
    may_go: impl Fn(Decision) -> bool,
) -> Option<(Vec<u8>, Decision)> {
    let (bom, text) = text_of(bytes)?;
    let mut doc = text.replace("\r\n", "\n").parse::<DocumentMut>().ok()?;
    if doc.get("v").and_then(Item::as_integer) != Some(RULES_VERSION) {
        return None;
    }
    let tables: Vec<Option<&dyn TableLike>> = match doc.get("rule")? {
        Item::ArrayOfTables(aot) => aot.iter().map(|t| Some(t as &dyn TableLike)).collect(),
        Item::Value(Toml::Array(array)) => array
            .iter()
            .map(|v| v.as_inline_table().map(|t| t as &dyn TableLike))
            .collect(),
        _ => return None,
    };
    let mut found = tables.into_iter().enumerate().filter_map(|(i, t)| {
        t.filter(|t| t.get("id").and_then(Item::as_str) == Some(rule_id))
            .map(|t| (i, t.get("verdict").and_then(Item::as_str)))
    });
    let (index, verdict) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let verdict = verdict.and_then(verdict_of).filter(|v| may_go(*v))?;
    drop(found);
    match doc.get_mut("rule") {
        Some(Item::ArrayOfTables(aot)) => {
            aot.remove(index);
        }
        Some(Item::Value(Toml::Array(array))) => {
            array.remove(index);
        }
        _ => return None,
    }
    Some((file_bytes(bom, Some(text), &doc), verdict))
}

impl RulesBook {
    /// The rules of the projects under `home`.
    #[must_use]
    pub fn new(home: PathBuf) -> Self {
        Self {
            home,
            slots: Mutex::new(HashMap::new()),
            listener: Mutex::new(None),
            servers: Mutex::new(None),
        }
    }

    /// Sets the list of outside servers.
    pub fn set_servers(&self, servers: Arc<svapna_mcp::ToolServerBook>) {
        *lock(&self.servers) = Some(servers);
    }

    /// Sets what is told of each `rules.status` change (R7).
    pub fn set_listener(&self, listener: StatusListener) {
        *lock(&self.listener) = Some(listener);
    }

    /// The project's rules file.
    #[must_use]
    pub fn file(&self, project: &ProjectId) -> PathBuf {
        layout::rules_path(&self.home, project)
    }

    fn slot(&self, project: &ProjectId) -> Arc<Slot> {
        Arc::clone(
            lock(&self.slots)
                .entry(project.as_str().to_owned())
                .or_default(),
        )
    }

    /// The `rules.status` of a project as it stands.
    fn status(&self, project: &ProjectId, p: &Project) -> RulesStatusParams {
        let state = state_of(p);
        let snapshot = p.snapshot.as_ref();
        let (ignored, shown) = match snapshot.map(|s| &s.content) {
            Some(Content::Rules { ignored, shown, .. }) => (ignored.clone(), shown.clone()),
            _ => (Vec::new(), Vec::new()),
        };
        let changes = (state == RulesState::ChangedOutside).then(|| {
            let before = p.recorded.as_ref().map_or(&[][..], |r| r.rules.as_slice());
            let mut changes = changes(before, &shown);
            let texts = changes
                .iter_mut()
                .flat_map(|change| std::iter::once(&mut change.rule).chain(&mut change.previous));
            self.with_names(texts.collect());
            if let Some(Content::Rules { rules, .. }) = snapshot.map(|s| &s.content) {
                for change in &mut changes {
                    let rule = rules.iter().find(|rule| rule.id == change.rule_id);
                    let rests = rule.is_some_and(|rule| self.has_no_record(project, rule));
                    change.rests = rests.then_some(true);
                }
            }
            changes
        });
        RulesStatusParams {
            project_id: project.as_str().to_owned(),
            state,
            hash: snapshot.and_then(|s| s.hash.clone()),
            file: self.file(project).to_string_lossy().into_owned(),
            changes,
            ignored_rule_ids: ignored,
        }
    }

    /// Tells the listener when the state changes, or when a state that isn't `ok` shows a new hash or changes (R7, Q21); a first `ok` is not told.
    fn notify(&self, project: &ProjectId, p: &mut Project) {
        let status = self.status(project, p);
        let told = match &p.last_sent {
            None => status.state != RulesState::Ok,
            Some(last) if last.state != status.state => true,
            Some(last) => status.state != RulesState::Ok && *last != status,
        };
        if told {
            self.tell(&status);
        }
        p.last_sent = Some(status);
    }

    fn tell(&self, status: &RulesStatusParams) {
        let listener = lock(&self.listener).clone();
        if let Some(listener) = listener {
            listener(status);
        }
    }

    fn load_sidecar(&self, project: &ProjectId, p: &mut Project) {
        if p.sidecar_read {
            return;
        }
        p.sidecar_read = true;
        let bytes = read_whole_file(&layout::rules_state_path(&self.home, project))
            .ok()
            .flatten();
        p.recorded = read_sidecar(bytes);
    }

    /// Takes a snapshot of the file's bytes as read now.
    fn snapshot_of(&self, project: &ProjectId) -> Snapshot {
        let path = self.file(project);
        match read_whole_file(&path) {
            Ok(None) => Snapshot {
                stamp: None,
                hash: None,
                content: Content::Missing,
            },
            Ok(Some(bytes)) => Snapshot {
                stamp: stamp_now(&path),
                hash: Some(sha256_hex(&bytes)),
                content: parse(&bytes),
            },
            Err(e) => {
                tracing::warn!(project = %project, error = %e, "the rules file could not be read");
                Snapshot {
                    stamp: stamp_now(&path),
                    hash: None,
                    content: Content::Unreadable,
                }
            }
        }
    }

    /// Reads the file again when its size or modification time changed (R3), then tells any change (R7).
    fn refresh(&self, project: &ProjectId, p: &mut Project) {
        self.load_sidecar(project, p);
        let stamp = stamp_now(&self.file(project));
        let stale = match &p.snapshot {
            None => true,
            Some(s) => s.stamp != stamp || matches!(s.content, Content::Unreadable),
        };
        if stale {
            p.snapshot = Some(self.snapshot_of(project));
        }
        self.notify(project, p);
    }

    /// The rules a verdict uses now, the file read again if it changed (R3, R5, R6). Blocking.
    pub fn current(&self, project: &ProjectId) -> RulesView {
        let slot = self.slot(project);
        let mut p = lock(&slot.state);
        self.refresh(project, &mut p);
        let state = state_of(&p);
        let rules = match (&p.snapshot.as_ref().map(|s| &s.content), state) {
            (Some(Content::Rules { rules, .. }), RulesState::Ok) => rules.clone(),
            (Some(Content::Rules { rules, .. }), RulesState::ChangedOutside) => rules
                .iter()
                .filter(|r| r.verdict != Decision::Allow)
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        RulesView {
            state,
            rules: RuleSet::new(rules),
        }
    }

    /// The project's `rules.status` as it stands, the file read again if it changed. Blocking.
    pub fn status_now(&self, project: &ProjectId) -> RulesStatusParams {
        let slot = self.slot(project);
        let mut p = lock(&slot.state);
        self.refresh(project, &mut p);
        self.status(project, &p)
    }

    /// The last status of every project whose known state isn't `ok`, for a new connection (R7, Q30).
    #[must_use]
    pub fn known_not_ok(&self) -> Vec<RulesStatusParams> {
        let slots: Vec<Arc<Slot>> = lock(&self.slots).values().cloned().collect();
        slots
            .iter()
            .filter_map(|slot| lock(&slot.state).last_sent.clone())
            .filter(|s| s.state != RulesState::Ok)
            .collect()
    }

    /// Re-reads the file just before a change; a change outside is raised first (R4). Returns the bytes and whether the file was the recorded one.
    fn reread(
        &self,
        project: &ProjectId,
        p: &mut Project,
    ) -> Result<(Option<Vec<u8>>, bool), RulesError> {
        self.load_sidecar(project, p);
        let path = self.file(project);
        let bytes = read_whole_file(&path).map_err(RulesError::Store)?;
        let snapshot = match &bytes {
            None => Snapshot {
                stamp: None,
                hash: None,
                content: Content::Missing,
            },
            Some(b) => Snapshot {
                stamp: stamp_now(&path),
                hash: Some(sha256_hex(b)),
                content: parse(b),
            },
        };
        p.snapshot = Some(snapshot);
        self.notify(project, p);
        let recorded_ok = state_of(p) == RulesState::Ok;
        Ok((bytes, recorded_ok))
    }

    /// Writes the edited file and moves the recorded hash along when the file was the recorded one (R4, R6, Q21).
    fn commit(
        &self,
        project: &ProjectId,
        p: &mut Project,
        bytes: &[u8],
        was_recorded: bool,
    ) -> Result<(), RulesError> {
        let path = self.file(project);
        write_file_whole(&path, bytes).map_err(RulesError::Store)?;
        let content = parse(bytes);
        let hash = Some(sha256_hex(bytes));
        if was_recorded {
            let recorded = Recorded {
                hash: hash.clone(),
                rules: content.shown(),
            };
            if let Err(e) = write_file_whole(
                &layout::rules_state_path(&self.home, project),
                &sidecar_bytes(&recorded),
            ) {
                tracing::warn!(project = %project, error = %e, "the rules sidecar could not be written");
            }
            p.recorded = Some(recorded);
        }
        p.snapshot = Some(Snapshot {
            stamp: stamp_now(&path),
            hash,
            content,
        });
        self.notify(project, p);
        Ok(())
    }

    /// Always allow (AU1, R4): appends the offered rule as a user allow rule with a new id. Blocking.
    /// # Errors
    /// [`RulesError::Unreadable`] when the file can't be read; a store failure.
    pub fn add_allow(&self, project: &ProjectId, draft: &RuleDraft) -> Result<String, RulesError> {
        let slot = self.slot(project);
        let _write = lock(&slot.write);
        let mut p = lock(&slot.state);
        let (bytes, was_recorded) = self.reread(project, &mut p)?;
        if state_of(&p) == RulesState::Unreadable {
            return Err(RulesError::Unreadable);
        }
        let rule = draft.clone().into_rule(uuid::Uuid::now_v7().to_string());
        let out = with_rule(bytes.as_deref(), &rule)?;
        self.commit(project, &mut p, &out, was_recorded)?;
        self.sweep(project, &p);
        Ok(rule.id)
    }

    /// Undo (AU3, R4): removes exactly one allow rule by id; anything else is [`RulesError::UnknownRule`]. Blocking.
    /// # Errors
    /// [`RulesError::UnknownRule`], or a store failure.
    pub fn remove_allow(&self, project: &ProjectId, rule_id: &str) -> Result<(), RulesError> {
        let slot = self.slot(project);
        let _write = lock(&slot.write);
        let mut p = lock(&slot.state);
        let (bytes, was_recorded) = self.reread(project, &mut p)?;
        let bytes = bytes.ok_or(RulesError::UnknownRule)?;
        let (out, _) = without_rule(&bytes, rule_id, |v| v == Decision::Allow)
            .ok_or(RulesError::UnknownRule)?;
        self.commit(project, &mut p, &out, was_recorded)?;
        self.sweep(project, &p);
        Ok(())
    }

    /// `rules.list` (O9 RW1): the file's valid rules as they stand, the file read again if it changed. Blocking.
    pub fn list(&self, project: &ProjectId) -> RulesListResult {
        let slot = self.slot(project);
        let mut p = lock(&slot.state);
        self.refresh(project, &mut p);
        let status = self.status(project, &p);
        let rules = match p.snapshot.as_ref().map(|s| &s.content) {
            Some(Content::Rules { rules, created, .. }) => {
                let view = |rule: &Rule| {
                    let mut view = view_of(rule, created)?;
                    view.outside = self.outside_view(project, rule);
                    self.with_names(vec![&mut view.display]);
                    Some(view)
                };
                rules.iter().filter_map(view).collect()
            }
            _ => Vec::new(),
        };
        RulesListResult {
            state: status.state,
            hash: status.hash,
            file: status.file,
            rules,
        }
    }

    /// Re-reads the file for a change from the rules list, refused unless its state is `ok` (O9 RW2, RW3).
    fn reread_ok(
        &self,
        project: &ProjectId,
        p: &mut Project,
    ) -> Result<Option<Vec<u8>>, RulesError> {
        let bytes = match self.reread(project, p) {
            Ok((bytes, _)) => bytes,
            Err(e) => {
                tracing::warn!(project = %project, error = %e, "the rules file could not be read");
                p.snapshot = Some(Snapshot {
                    stamp: stamp_now(&self.file(project)),
                    hash: None,
                    content: Content::Unreadable,
                });
                self.notify(project, p);
                return Err(RulesError::Unreadable);
            }
        };
        match state_of(p) {
            RulesState::Ok => Ok(bytes),
            RulesState::ChangedOutside => Err(RulesError::Held),
            RulesState::Unreadable => Err(RulesError::Unreadable),
        }
    }

    /// Writes a change from the rules list, tells its status even though the state stays `ok`, and returns the new hash (O9 RW2, RW3).
    fn commit_listed(
        &self,
        project: &ProjectId,
        p: &mut Project,
        bytes: &[u8],
    ) -> Result<String, RulesError> {
        self.commit(project, p, bytes, true)?;
        self.tell(&self.status(project, p));
        Ok(sha256_hex(bytes))
    }

    /// `rules.add` (O9 RW2): appends a deny or ask rule and returns its id and the file's hash. Blocking.
    /// # Errors
    /// In order: [`RulesError::Invalid`], [`RulesError::Unreadable`], [`RulesError::Held`], [`RulesError::HashMismatch`] when the file's hash isn't `base_hash`, or a store failure; nothing is written.
    pub fn add(
        &self,
        project: &ProjectId,
        base_hash: Option<&str>,
        verdict: Decision,
        draft: RuleDraft,
    ) -> Result<(String, String), RulesError> {
        let mut rule = draft.into_rule(uuid::Uuid::now_v7().to_string());
        rule.verdict = verdict;
        let valid = RuleSet::new(vec![rule.clone()]).invalid().is_empty();
        if !valid || !matches!(verdict, Decision::Deny | Decision::Ask) {
            return Err(RulesError::Invalid);
        }
        let slot = self.slot(project);
        let _write = lock(&slot.write);
        let mut p = lock(&slot.state);
        let bytes = self.reread_ok(project, &mut p)?;
        if bytes.as_deref().map(sha256_hex).as_deref() != base_hash {
            return Err(RulesError::HashMismatch);
        }
        let out = with_rule(bytes.as_deref(), &rule)?;
        let hash = self.commit_listed(project, &mut p, &out)?;
        self.sweep(project, &p);
        Ok((rule.id, hash))
    }

    /// `rules.remove` from the rules list (O9 RW3): removes exactly one rule of any verdict and returns that verdict and the file's hash. Blocking.
    /// # Errors
    /// In order: [`RulesError::Unreadable`], [`RulesError::Held`], [`RulesError::UnknownRule`], or a store failure; nothing is written.
    pub fn remove(
        &self,
        project: &ProjectId,
        rule_id: &str,
    ) -> Result<(Decision, String), RulesError> {
        let slot = self.slot(project);
        let _write = lock(&slot.write);
        let mut p = lock(&slot.state);
        let (out, verdict) = self
            .reread_ok(project, &mut p)?
            .and_then(|bytes| without_rule(&bytes, rule_id, |_| true))
            .ok_or(RulesError::UnknownRule)?;
        let hash = self.commit_listed(project, &mut p, &out)?;
        self.sweep(project, &p);
        Ok((verdict, hash))
    }

    /// `rules.acknowledge` (R7): records the file's current hash, `None` for no file, only if it is `hash`. Blocking.
    /// # Errors
    /// [`RulesError::HashMismatch`] when the file's hash is another; a store failure.
    pub fn acknowledge(&self, project: &ProjectId, hash: Option<&str>) -> Result<(), RulesError> {
        let slot = self.slot(project);
        let _write = lock(&slot.write);
        let mut p = lock(&slot.state);
        self.load_sidecar(project, &mut p);
        let path = self.file(project);
        let bytes = read_whole_file(&path).map_err(|_| RulesError::HashMismatch)?;
        let current = bytes.as_deref().map(sha256_hex);
        if current.as_deref() != hash {
            p.snapshot = Some(self.snapshot_of(project));
            self.notify(project, &mut p);
            return Err(RulesError::HashMismatch);
        }
        let content = bytes.as_deref().map_or(Content::Missing, parse);
        let recorded = Recorded {
            hash: current.clone(),
            rules: content.shown(),
        };
        write_file_whole(
            &layout::rules_state_path(&self.home, project),
            &sidecar_bytes(&recorded),
        )
        .map_err(RulesError::Store)?;
        p.recorded = Some(recorded);
        p.snapshot = Some(Snapshot {
            stamp: stamp_now(&path),
            hash: current,
            content,
        });
        self.notify(project, &mut p);
        Ok(())
    }
}
