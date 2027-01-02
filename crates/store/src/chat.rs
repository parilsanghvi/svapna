//! Chats: one folder each, with `messages.jsonl`, `tasks.jsonl`, `log.jsonl` and `meta.json` (D, D5, R1 to R8, S4 to S9).

use std::fmt;
use std::fs;
use std::io::{BufRead, BufReader};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use svapna_protocol::{ChatKind, ChatPicture, SpanOrigin, TaskRunState, UserMessageSpan};

use crate::clock::{parse_rfc3339, rfc3339_utc, rfc3339_utc_seconds};
use crate::error::StoreError;
use crate::fsx::{self, Op, retry};
use crate::ids::{ChatId, ProjectId};
use crate::jsonl::{self, SCHEMA_VERSION};
use crate::layout::{
    DELETED_FILE, MESSAGES_FILE, META_FILE, PICTURES_DIR, TASKS_FILE, WORKSPACE_FILE, chat_dir,
    chats_dir, deleted_path, log_path, messages_path, meta_path, pictures_dir, tasks_path,
    workspace_path,
};
use crate::store::Store;

/// A chat's state (D5). P1.5 gives them their behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChatState {
    /// Nothing running; a new chat starts here (S22).
    Idle,
    /// A task is running.
    Running,
    /// Stopped by the user.
    Stopped,
    /// Cut off by a daemon exit.
    Interrupted,
}

/// A chat's `meta.json` (D, P4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMeta {
    /// The chat's id; also its folder name.
    pub chat_id: ChatId,
    /// The project the chat belongs to (P4).
    pub project_id: ProjectId,
    /// The folder the chat works in, as picked.
    pub folder: String,
    /// When the chat was created, RFC 3339 in UTC (S22).
    pub created_at: String,
    /// The chat's state (D5).
    pub state: ChatState,
    /// The highest `seq` stored in `messages.jsonl`; reconciled on load (R8).
    pub last_seq: u64,
    /// The chat's title: its first user message, cleaned and cut (sidebar T1); `None` before one is stored.
    pub title: Option<String>,
    /// The user's own name for the chat, shown instead of the title (pol6 RN5).
    pub name: Option<String>,
    /// When a record other than a start-up repair was last appended, RFC 3339 in UTC (sidebar T2).
    pub last_activity_at: Option<String>,
    /// What the chat is for, set at creation (O7 H1).
    pub kind: ChatKind,
    /// The model it was created on; its `modelChanged` records come after it (Claude C3 M1, M3).
    pub start_model: StartModel,
}

/// The model a chat was created on (Claude C3 M1, M2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum StartModel {
    /// The chat is from before chats had one.
    #[default]
    Before,
    /// None yet, for want of a key.
    Open,
    /// This one.
    Named(String),
}

impl StartModel {
    const fn is_before(&self) -> bool {
        matches!(self, Self::Before)
    }
}

impl Serialize for StartModel {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Named(name) => to.serialize_some(name),
            Self::Before | Self::Open => to.serialize_none(),
        }
    }
}

impl<'de> Deserialize<'de> for StartModel {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let name = Option::<String>::deserialize(from)?;
        Ok(name.map_or(Self::Open, Self::Named))
    }
}

impl ChatMeta {
    /// What the chat is called: the user's name, else its title (pol6 RN5).
    #[must_use]
    pub fn shown_title(&self) -> Option<&str> {
        self.name.as_deref().or(self.title.as_deref())
    }
}

/// The on-disk form of `meta.json`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MetaFile {
    v: u64,
    chat_id: String,
    project_id: String,
    folder: String,
    created_at: String,
    state: ChatState,
    last_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_activity_at: Option<String>,
    /// Written only for an onboarding chat, so a plain chat's file keeps its bytes (O7 H1).
    #[serde(default, skip_serializing_if = "is_plain")]
    kind: ChatKind,
    /// Absent in a chat from before chats had one, `null` while there is none.
    #[serde(default, skip_serializing_if = "StartModel::is_before")]
    model: StartModel,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
fn is_plain(kind: &ChatKind) -> bool {
    *kind == ChatKind::Chat
}

impl MetaFile {
    fn from_meta(meta: &ChatMeta) -> Self {
        Self {
            v: SCHEMA_VERSION,
            chat_id: meta.chat_id.as_str().to_owned(),
            project_id: meta.project_id.as_str().to_owned(),
            folder: meta.folder.clone(),
            created_at: meta.created_at.clone(),
            state: meta.state,
            last_seq: meta.last_seq,
            title: meta.title.clone(),
            name: meta.name.clone(),
            last_activity_at: meta.last_activity_at.clone(),
            kind: meta.kind,
            model: meta.start_model.clone(),
        }
    }
}

/// A loaded chat: its meta and every stored `messages.jsonl` record, in order, exactly as stored.
#[derive(Debug, Clone)]
pub struct LoadedChat {
    /// The chat's meta.
    pub meta: ChatMeta,
    /// The transcript records, each with its `v` and `seq`.
    pub messages: Vec<Map<String, Value>>,
}

/// Why a user message was rejected (R7, S23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserMessageError {
    /// The message is not a list of spans.
    NotAList,
    /// The span list is empty.
    NoSpans,
    /// Span `index` (0-based) is not an object with a string `text`.
    MalformedSpan {
        /// The span's position.
        index: usize,
    },
    /// Span `index` has an empty `text`.
    EmptyText {
        /// The span's position.
        index: usize,
    },
    /// Span `index` has a missing or unknown `origin`.
    UnknownOrigin {
        /// The span's position.
        index: usize,
    },
}

impl fmt::Display for UserMessageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAList => f.write_str("a user message must be a list of spans"),
            Self::NoSpans => f.write_str("a user message must have at least one span"),
            Self::MalformedSpan { index } => write!(f, "span {index} is malformed"),
            Self::EmptyText { index } => write!(f, "span {index} has empty text"),
            Self::UnknownOrigin { index } => write!(f, "span {index} has an unknown origin"),
        }
    }
}

impl std::error::Error for UserMessageError {}

/// Reads a user message in its wire form; unknown fields, including any `author`, are ignored (S23, P1.1 K11).
/// # Errors
/// Fails for an empty list, an empty `text`, or an origin other than `typed` or `pasted` (R7, S23).
pub fn user_message_from_wire(value: &Value) -> Result<Vec<UserMessageSpan>, UserMessageError> {
    let Value::Array(items) = value else {
        return Err(UserMessageError::NotAList);
    };
    let mut spans = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(text) = item.get("text").and_then(Value::as_str) else {
            return Err(UserMessageError::MalformedSpan { index });
        };
        let origin = match item.get("origin").and_then(Value::as_str) {
            Some("typed") => SpanOrigin::Typed,
            Some("pasted") => SpanOrigin::Pasted,
            _ => return Err(UserMessageError::UnknownOrigin { index }),
        };
        spans.push(UserMessageSpan {
            text: text.to_owned(),
            origin,
        });
    }
    check_spans(&spans)?;
    Ok(spans)
}

fn check_spans(spans: &[UserMessageSpan]) -> Result<(), UserMessageError> {
    if spans.is_empty() {
        return Err(UserMessageError::NoSpans);
    }
    if let Some(index) = spans.iter().position(|s| s.text.is_empty()) {
        return Err(UserMessageError::EmptyText { index });
    }
    Ok(())
}

/// Who wrote a user message record (R7). Only `user` exists in this slice.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Author {
    User,
}

/// The `type` of a user message record in `messages.jsonl`.
pub const USER_MESSAGE_TYPE: &str = "userMessage";

#[derive(Serialize)]
struct UserMessageRecord<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(rename = "messageId", skip_serializing_if = "Option::is_none")]
    message_id: Option<&'a str>,
    author: Author,
    spans: &'a [UserMessageSpan],
    #[serde(skip_serializing_if = "<[ChatPicture]>::is_empty")]
    pictures: &'a [ChatPicture],
    #[serde(rename = "queueId", skip_serializing_if = "Option::is_none")]
    queue_id: Option<&'a str>,
}

/// The stored-only field of a user message record that came from the queue (P1.6 Q3).
pub const QUEUE_ID_FIELD: &str = "queueId";

/// The field of a `messages.jsonl` record that says when it was stored, owned by the store like `v` and `seq` (UI-2 TM1).
pub const STORED_AT_FIELD: &str = "storedAt";

/// The event type that gets no `storedAt`.
const TEXT_DELTA_TYPE: &str = "textDelta";

/// What an append gave the record (UI-2 TM1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appended {
    /// Its sequence number.
    pub seq: u64,
    /// When it was stored, RFC 3339 in UTC to the second; `None` for `textDelta`.
    pub stored_at: Option<String>,
}

/// A `messages.jsonl` record: `v`, `seq`, `storedAt`, then the body.
#[derive(Serialize)]
struct MessageLine<'a> {
    v: u64,
    seq: u64,
    #[serde(rename = "storedAt", skip_serializing_if = "Option::is_none")]
    stored_at: Option<&'a str>,
    #[serde(flatten)]
    body: &'a Map<String, Value>,
}

/// A `tasks.jsonl` or `log.jsonl` record: `v`, then the body (no `seq`, S9).
#[derive(Serialize)]
struct PlainLine<'a> {
    v: u64,
    #[serde(flatten)]
    body: &'a Map<String, Value>,
}

/// What the store remembers about a chat it has touched.
#[derive(Debug, Default)]
pub(crate) struct ChatSlot {
    meta: Option<ChatMeta>,
    /// The held state is newer than `meta.json`'s, so a reload keeps it (P1.5 M2, W14).
    state_unwritten: bool,
    /// The task and state of the last `taskState` stored, held with the meta and never written to `meta.json` (P2.5 O1).
    last_task: Option<(String, TaskRunState)>,
}

/// The `type` of a task state record (P2.5).
const TASK_STATE_TYPE: &str = "taskState";

/// The task mark a `taskState` record sets, read as `ChatHistory::apply` reads it: a string `taskId` and a known `state`.
fn task_mark_of(record: &Map<String, Value>) -> Option<(String, TaskRunState)> {
    if record.get("type").and_then(Value::as_str) != Some(TASK_STATE_TYPE) {
        return None;
    }
    let state = TaskRunState::deserialize(record.get("state")?).ok()?;
    let task_id = record.get("taskId").and_then(Value::as_str)?;
    Some((task_id.to_owned(), state))
}

/// What one pass over `messages.jsonl` gathers (R8, sidebar T1, P2.5 O1).
#[derive(Debug, Default)]
struct MessagesPass {
    last_seq: u64,
    bad_seq: Option<usize>,
    find_title: bool,
    title: Option<String>,
    last_task: Option<(String, TaskRunState)>,
    keep_records: bool,
    records: Vec<Map<String, Value>>,
}

impl MessagesPass {
    fn visit(&mut self, number: usize, record: Map<String, Value>) {
        match record.get("seq").and_then(Value::as_u64) {
            Some(seq) if seq >= 1 => self.last_seq = self.last_seq.max(seq),
            _ => {
                self.bad_seq.get_or_insert(number);
            }
        }
        if self.find_title && self.title.is_none() {
            self.title = title_of(&record);
        }
        if let Some(mark) = task_mark_of(&record) {
            self.last_task = Some(mark);
        }
        if self.keep_records {
            self.records.push(record);
        }
    }
}

/// A chat as read from its files.
struct ReadChat {
    meta: ChatMeta,
    last_task: Option<(String, TaskRunState)>,
    records: Vec<Map<String, Value>>,
}

fn decode_meta(file: &Path, folder: &ChatId, bytes: &[u8]) -> Result<ChatMeta, StoreError> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|_| StoreError::damaged(file, "not valid JSON"))?;
    match value.get("v").and_then(Value::as_u64) {
        Some(v) if v > SCHEMA_VERSION => {
            return Err(StoreError::NewerFormat {
                file: file.to_path_buf(),
                version: v,
            });
        }
        Some(v) if v >= 1 => {}
        _ => return Err(StoreError::damaged(file, "missing or invalid v")),
    }
    let raw: MetaFile = serde_json::from_value(value)
        .map_err(|_| StoreError::damaged(file, "a field is missing or has the wrong type"))?;
    let chat_id = ChatId::parse(&raw.chat_id)
        .ok()
        .filter(|id| id == folder)
        .ok_or_else(|| StoreError::damaged(file, "chatId does not match its folder"))?;
    let project_id = ProjectId::parse(&raw.project_id)
        .map_err(|_| StoreError::damaged(file, "projectId is not a valid id"))?;
    Ok(ChatMeta {
        chat_id,
        project_id,
        folder: raw.folder,
        created_at: raw.created_at,
        state: raw.state,
        last_seq: raw.last_seq,
        title: raw.title,
        name: raw.name,
        last_activity_at: raw.last_activity_at,
        kind: raw.kind,
        start_model: raw.model,
    })
}

/// What tells a `messages.jsonl` record apart, read without building the rest of it (b2 SE4).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RecordHead {
    #[serde(default)]
    v: Option<u64>,
    /// Its sequence number.
    #[serde(default)]
    pub seq: u64,
    /// Its `type`.
    #[serde(default, rename = "type")]
    pub kind: String,
}

/// What became of one line of a scan (R1, R4).
enum Scanned {
    Visited(ControlFlow<()>),
    Bad,
    Newer(u64),
}

impl Scanned {
    fn of(v: Option<u64>, visit: impl FnOnce() -> ControlFlow<()>) -> Self {
        match v {
            Some(v) if v > SCHEMA_VERSION => Self::Newer(v),
            Some(v) if v >= 1 => Self::Visited(visit()),
            _ => Self::Bad,
        }
    }
}

/// The most characters a chat title keeps (sidebar T1).
pub const TITLE_CHARS: usize = 80;

/// The title a user message record gives (sidebar T1): its spans joined, control and bidi characters dropped, whitespace runs made one space, cut at [`TITLE_CHARS`]; `None` for any other record or an empty message.
#[must_use]
pub fn title_of(record: &Map<String, Value>) -> Option<String> {
    if record.get("type").and_then(Value::as_str) != Some(USER_MESSAGE_TYPE) {
        return None;
    }
    let mut text = String::new();
    for span in record.get("spans").and_then(Value::as_array)? {
        text.push_str(span.get("text").and_then(Value::as_str).unwrap_or_default());
    }
    clean_title(text.chars())
}

/// The name the user typed for a chat, cleaned as a title is, without zero-width characters but the two joiners; `None` when nothing is left to see (pol6 RN3).
#[must_use]
pub fn name_of(typed: &str) -> Option<String> {
    let cleaned = clean_title(typed.chars().filter(|c| !is_zero_width(*c)))?;
    let name = cleaned.trim_end_matches(|c| is_joiner(c) || c == ' ');
    (!name.is_empty()).then(|| name.to_owned())
}

const fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200C}' | '\u{200D}')
}

const fn is_zero_width(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}' | '\u{034F}' | '\u{180E}' | '\u{200B}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}'
    )
}

fn clean_title(chars: impl Iterator<Item = char>) -> Option<String> {
    let mut out = String::new();
    let mut count = 0;
    let mut space = false;
    for c in chars {
        if c.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if c.is_control() || is_bidi_control(c) {
            continue;
        }
        if space {
            if count + 1 >= TITLE_CHARS {
                break;
            }
            out.push(' ');
            count += 1;
            space = false;
        }
        if count >= TITLE_CHARS {
            break;
        }
        out.push(c);
        count += 1;
    }
    (!out.is_empty()).then_some(out)
}

const fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Pretty JSON with a trailing newline, for whole files Paril can read.
pub(crate) fn whole_file_json(value: &impl Serialize) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).unwrap_or_default();
    bytes.push(b'\n');
    bytes
}

/// How the names of the folders begin in which damaged dream files are kept (V2.5 D1 SF2).
const DREAMS_SET_ASIDE: &str = "dreams.broken-";

/// True for the files a chat delete keeps (R3-3, S4, S41).
fn is_kept_on_delete(name: &str) -> bool {
    name == TASKS_FILE || name == format!("{TASKS_FILE}.torn") || name == DELETED_FILE
}

/// How long a deleted chat's task records are kept (S41).
pub const DELETED_TASKS_RETENTION: std::time::Duration = std::time::Duration::from_hours(30 * 24);

/// Records when the chat was deleted and its project, beside its kept task records (S41).
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeletedFile {
    v: u64,
    deleted_at: String,
    #[serde(
        default,
        deserialize_with = "text_or_none",
        skip_serializing_if = "Option::is_none"
    )]
    project_id: Option<String>,
    /// Written only for a chat that wasn't a plain one, as in `meta.json` (V2.5 D2 R2).
    #[serde(
        default,
        deserialize_with = "kind_or_none",
        skip_serializing_if = "Option::is_none"
    )]
    kind: Option<ChatKind>,
    /// What tells the evidence that came from it (V2.5 D10a CD4).
    #[serde(
        default,
        deserialize_with = "whole_or_none",
        skip_serializing_if = "Option::is_none"
    )]
    shape: Option<ChatShape>,
    /// What still has to go with it; none once that is done.
    #[serde(
        default,
        deserialize_with = "purge_or_empty",
        skip_serializing_if = "Option::is_none"
    )]
    purge: Option<Purge>,
}

/// How many spans a message that can't be read is taken to have.
const MOST_SPANS: u64 = 1000;

/// How much a deleted chat held, without any word of it: enough to tell which hashes are of its messages and tasks (V2.5 D10a CD4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatShape {
    /// The highest `seq` of its messages.
    pub messages: u64,
    /// The most spans one of them has.
    pub spans: u64,
    /// The ids of its tasks.
    pub tasks: Vec<String>,
}

/// What the user chose to lose with a chat (V2.5 D10a CD2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Purge {
    /// The ids of memories.
    pub memories: Vec<String>,
    /// The ids of waiting items.
    pub items: Vec<String>,
}

/// A deleted chat of which `deleted.json` is still there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedChat {
    /// The chat.
    pub chat: ChatId,
    /// None for one deleted by an older svapna, or whose messages couldn't be read.
    pub shape: Option<ChatShape>,
    /// What still has to go with it.
    pub purge: Option<Purge>,
}

/// A part that isn't whole is read as absent, so it never makes the file unreadable (S44).
fn whole_or_none<'de, T: serde::de::DeserializeOwned, D: Deserializer<'de>>(
    from: D,
) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(from)?).ok())
}

/// A choice that isn't whole still says that something has to go, though not which memories (V2.5 D10a CD4).
fn purge_or_empty<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Purge>, D::Error> {
    let kept = Value::deserialize(from)?;
    Ok((!kept.is_null()).then(|| serde_json::from_value(kept).unwrap_or_default()))
}

/// Anything but a known kind is read as absent (S44).
fn kind_or_none<'de, D: Deserializer<'de>>(from: D) -> Result<Option<ChatKind>, D::Error> {
    Ok(ChatKind::deserialize(Value::deserialize(from)?).ok())
}

fn origin_of(deleted: DeletedFile) -> (Option<ProjectId>, Option<ChatKind>) {
    let project = deleted.project_id.and_then(|p| ProjectId::parse(&p).ok());
    (project, deleted.kind)
}

/// What stays known of a chat, whether it still exists or not (V2.5 D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatOrigin {
    /// Its project; `None` for a deleted chat whose record names none.
    pub project: Option<ProjectId>,
    /// Whether it drafts or drafted a project's checks (O7).
    pub onboarding: bool,
    /// Whether its delete has begun, finished or not (S8, S41).
    pub deleted: bool,
}

/// Anything but text is read as absent, so it never makes the file unreadable (S44).
fn text_or_none<'de, D: Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    Ok(Value::deserialize(from)?.as_str().map(str::to_owned))
}

impl Store {
    /// Reads a chat's meta and reconciles `last_seq` with the highest stored `seq` in one streaming pass, keeping the records only when asked (R8, S6).
    fn read_chat(&self, id: &ChatId, keep_records: bool) -> Result<ReadChat, StoreError> {
        let root = self.root();
        let meta_file = meta_path(root, id);
        let messages_file = messages_path(root, id);
        let Some(bytes) = fsx::read_file(&meta_file)? else {
            return Err(if messages_file.exists() {
                StoreError::damaged(&meta_file, "missing")
            } else {
                StoreError::ChatNotFound(id.clone())
            });
        };
        let mut meta = decode_meta(&meta_file, id, &bytes)?;
        // P2.2 B1: a damaged or newer workspace record fails the chat's load too.
        let workspace_file = workspace_path(root, id);
        if let Some(bytes) = fsx::read_file(&workspace_file)? {
            crate::workspace::decode_workspace(&workspace_file, &bytes)?;
        }
        let mut pass = MessagesPass {
            find_title: meta.title.is_none(),
            keep_records,
            ..MessagesPass::default()
        };
        let streamed = jsonl::stream(&messages_file, |number, record| pass.visit(number, record))
            .and_then(|streamed| match pass.bad_seq {
                Some(line) => Err(StoreError::CorruptLine {
                    file: messages_file.clone(),
                    line,
                }),
                None => Ok(streamed),
            })
            .inspect_err(|_| self.checked.forget(&messages_file))?;
        match streamed {
            Some(s) if s.tail == jsonl::Tail::Clean => self.checked.mark(&messages_file, s.len),
            Some(s) => {
                if matches!(s.tail, jsonl::Tail::Torn { .. }) {
                    tracing::warn!(file = %messages_file.display(), "skipped a torn last line");
                }
                self.checked.forget(&messages_file);
            }
            None => self.checked.forget(&messages_file),
        }
        meta.last_seq = pass.last_seq;
        if meta.title.is_none() {
            meta.title = pass.title;
        }
        if meta.last_activity_at.is_none() {
            // Chats from before sidebar T2: the transcript's last write, which a start-up repair may have moved once.
            meta.last_activity_at = fs::metadata(&messages_file)
                .and_then(|m| m.modified())
                .ok()
                .map(rfc3339_utc)
                .or_else(|| Some(meta.created_at.clone()));
        }
        Ok(ReadChat {
            meta,
            last_task: pass.last_task,
            records: pass.records,
        })
    }

    fn ensure_loaded<'a>(
        &self,
        slot: &'a mut ChatSlot,
        id: &ChatId,
    ) -> Result<&'a mut ChatMeta, StoreError> {
        if slot.meta.is_none() {
            let read = self.read_chat(id, false)?;
            slot.meta = Some(read.meta);
            slot.last_task = read.last_task;
        }
        slot.meta
            .as_mut()
            .ok_or_else(|| StoreError::ChatNotFound(id.clone()))
    }

    fn write_meta(&self, meta: &ChatMeta) -> Result<(), StoreError> {
        let file = meta_path(self.root(), &meta.chat_id);
        fsx::write_whole_file(&file, &whole_file_json(&MetaFile::from_meta(meta)))
    }

    /// Creates a new chat in state `idle` (S22) for a project and folder.
    /// # Errors
    /// Fails if the chat folder or `meta.json` cannot be written.
    pub fn create_chat(&self, project: &ProjectId, folder: &str) -> Result<ChatMeta, StoreError> {
        self.create_chat_of_kind(project, folder, ChatKind::Chat)
    }

    /// As [`Store::create_chat`], for a chat of `kind`, which never changes (O7 H1).
    /// # Errors
    /// As for [`Store::create_chat`].
    pub fn create_chat_of_kind(
        &self,
        project: &ProjectId,
        folder: &str,
        kind: ChatKind,
    ) -> Result<ChatMeta, StoreError> {
        self.create_chat_as(&self.new_chat_id()?, project, folder, kind)
    }

    /// An id for [`Store::create_chat_as`], for a caller that must know it before the chat's folder exists (O8 F1).
    /// # Errors
    /// Fails if no random bytes can be had.
    pub fn new_chat_id(&self) -> Result<ChatId, StoreError> {
        ChatId::generate(self.now()).map_err(|e| StoreError::io(self.root(), e))
    }

    /// As [`Store::create_chat_of_kind`], under an id from [`Store::new_chat_id`].
    /// # Errors
    /// As for [`Store::create_chat`].
    pub fn create_chat_as(
        &self,
        chat_id: &ChatId,
        project: &ProjectId,
        folder: &str,
        kind: ChatKind,
    ) -> Result<ChatMeta, StoreError> {
        self.create_chat_on(chat_id, project, folder, kind, StartModel::Before)
    }

    /// As [`Store::create_chat_as`], on a model (Claude C3 M1).
    /// # Errors
    /// As for [`Store::create_chat`].
    pub fn create_chat_on(
        &self,
        chat_id: &ChatId,
        project: &ProjectId,
        folder: &str,
        kind: ChatKind,
        start_model: StartModel,
    ) -> Result<ChatMeta, StoreError> {
        let now = self.now();
        let meta = ChatMeta {
            chat_id: chat_id.clone(),
            project_id: project.clone(),
            folder: folder.to_owned(),
            created_at: rfc3339_utc(now),
            state: ChatState::Idle,
            last_seq: 0,
            title: None,
            name: None,
            last_activity_at: Some(rfc3339_utc(now)),
            kind,
            start_model,
        };
        let slot = self.chat_slot(chat_id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        self.write_meta(&meta)?;
        slot.meta = Some(meta.clone());
        slot.state_unwritten = false;
        slot.last_task = None;
        Ok(meta)
    }

    /// Gives a chat created without a model its first one, and says whether it did; any other chat keeps what it has (Claude C3 M1).
    /// # Errors
    /// As for [`Store::load_chat`], or when `meta.json` can't be written; the chat then still has none.
    pub fn set_start_model(&self, id: &ChatId, model: &str) -> Result<bool, StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let meta = self.ensure_loaded(&mut slot, id)?;
        if meta.start_model != StartModel::Open {
            return Ok(false);
        }
        let mut named = meta.clone();
        named.start_model = StartModel::Named(model.to_owned());
        self.write_meta(&named)?;
        *meta = named;
        slot.state_unwritten = false;
        Ok(true)
    }

    /// Loads a chat's meta, with `last_seq` reconciled (R8), and its transcript; a torn last line is skipped (R3).
    /// # Errors
    /// [`StoreError::ChatNotFound`] (S20), [`StoreError::Damaged`] (S6), or [`StoreError::CorruptLine`] or [`StoreError::NewerFormat`] for a bad record (R4, R1).
    pub fn load_chat(&self, id: &ChatId) -> Result<LoadedChat, StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let read = self.read_chat(id, true)?;
        let mut meta = read.meta;
        if let Some(held) = slot.meta.as_ref().filter(|_| slot.state_unwritten) {
            meta.state = held.state;
        }
        if let Some(held) = slot.meta.as_ref()
            && held.last_activity_at > meta.last_activity_at
        {
            meta.last_activity_at.clone_from(&held.last_activity_at);
        }
        slot.meta = Some(meta.clone());
        slot.last_task = read.last_task;
        Ok(LoadedChat {
            meta,
            messages: read.records,
        })
    }

    /// The chat's meta, as the store currently holds it.
    /// # Errors
    /// As for [`Store::load_chat`].
    pub fn chat_meta(&self, id: &ChatId) -> Result<ChatMeta, StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(self.ensure_loaded(&mut slot, id)?.clone())
    }

    /// Every chat that exists and is not deleted, in id order; invalid folder names are skipped with a warning (S19, S20).
    /// # Errors
    /// Fails if `chats\` exists but cannot be read.
    pub fn list_chats(&self) -> Result<Vec<ChatId>, StoreError> {
        self.chat_folders(|path| path.join(META_FILE).exists() || path.join(MESSAGES_FILE).exists())
    }

    /// Every chat with task records, deleted ones that still keep theirs included (S41), in id order.
    /// # Errors
    /// As for [`Store::list_chats`].
    pub fn list_task_chats(&self) -> Result<Vec<ChatId>, StoreError> {
        // A folder that can't be looked into may hold them, and must not look like one that is gone.
        self.chat_folders(|path| path.join(TASKS_FILE).try_exists().unwrap_or(true))
    }

    pub(crate) fn chat_folders(
        &self,
        wanted: impl Fn(&Path) -> bool,
    ) -> Result<Vec<ChatId>, StoreError> {
        let dir = chats_dir(self.root());
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(StoreError::io(&dir, e)),
        };
        let mut ids = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| StoreError::io(&dir, e))?;
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|n| ChatId::parse(n).ok()) else {
                tracing::warn!(folder = %entry.path().display(), "skipped a folder under chats that is not a chat id");
                continue;
            };
            if wanted(&entry.path()) {
                ids.push(id);
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// Whether every file [`Store::delete_chat`] removes can be removed now, so a held one leaves the chat whole (UI-2 UC4).
    /// # Errors
    /// [`StoreError::DeleteIncomplete`] naming the held file, or the folder can't be read.
    pub fn check_deletable(&self, id: &ChatId) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let _slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = chat_dir(self.root(), id);
        for entry in fs::read_dir(&dir).map_err(|e| StoreError::io(&dir, e))? {
            let entry = entry.map_err(|e| StoreError::io(&dir, e))?;
            let kept = entry.file_name().to_str().is_some_and(is_kept_on_delete);
            if kept || !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            Self::check_one_deletable(id, entry.path())?;
        }
        let pictures = pictures_dir(self.root(), id);
        if fs::symlink_metadata(&pictures).is_ok_and(|found| found.is_dir()) {
            for entry in fs::read_dir(&pictures).map_err(|e| StoreError::io(&pictures, e))? {
                let entry = entry.map_err(|e| StoreError::io(&pictures, e))?;
                if !entry.file_type().is_ok_and(|t| t.is_file()) {
                    continue;
                }
                Self::check_one_deletable(id, entry.path())?;
            }
        }
        Ok(())
    }

    fn check_one_deletable(id: &ChatId, path: PathBuf) -> Result<(), StoreError> {
        fsx::check_removable(&path).map_err(|_| StoreError::DeleteIncomplete {
            chat_id: id.clone(),
            remaining: vec![path],
        })
    }

    /// Deletes a chat, keeping `tasks.jsonl` and `tasks.jsonl.torn` for metrics until purged 30 days later (R3-3, S4, S41, D3).
    /// # Errors
    /// [`StoreError::ChatNotFound`] when nothing is left to delete (S20); [`StoreError::DeleteIncomplete`] when a repeat delete must finish the job (S8).
    pub fn delete_chat(&self, id: &ChatId) -> Result<(), StoreError> {
        self.delete_chat_with(id, None)
    }

    /// As [`Store::delete_chat`], with what goes with the chat written down before anything of it is touched (V2.5 D10a CD2).
    /// # Errors
    /// As for [`Store::delete_chat`].
    pub fn delete_chat_with(&self, id: &ChatId, purge: Option<Purge>) -> Result<(), StoreError> {
        self.remove_chat(id, self.shape_of(id), purge, false)
    }

    /// As [`Store::delete_chat`], for a chat that was never used: nothing can point into it, so nothing is kept of it (UI-2 UC3).
    /// # Errors
    /// As for [`Store::delete_chat`].
    pub fn delete_unused_chat(&self, id: &ChatId) -> Result<(), StoreError> {
        self.remove_chat(id, None, None, true)
    }

    /// Gives the chat the user's name, or takes it away when nothing of `typed` is left; gives the title it has now (pol6 RN3 to RN6).
    /// # Errors
    /// As for [`Store::chat_meta`], or a failed write, after which the old name stands.
    pub fn rename_chat(&self, id: &ChatId, typed: &str) -> Result<Option<String>, StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let mut meta = self.ensure_loaded(&mut slot, id)?.clone();
        meta.name = name_of(typed);
        self.write_meta(&meta)?;
        let title = meta.shown_title().map(str::to_owned);
        slot.meta = Some(meta);
        slot.state_unwritten = false;
        Ok(title)
    }

    fn remove_chat(
        &self,
        id: &ChatId,
        shape: Option<ChatShape>,
        purge: Option<Purge>,
        is_unused: bool,
    ) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        // A name given since the chat was judged unused keeps it (pol6 RN7).
        if is_unused && self.ensure_loaded(&mut slot, id)?.name.is_some() {
            return Err(StoreError::ChatNamed(id.clone()));
        }
        let dir = chat_dir(self.root(), id);
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(StoreError::ChatNotFound(id.clone()));
            }
            Err(e) => return Err(StoreError::io(&dir, e)),
        };
        let mut targets: Vec<_> = entries
            .flatten()
            .filter(|e| !e.file_name().to_str().is_some_and(is_kept_on_delete))
            .map(|e| (e.path(), e.file_type().is_ok_and(|t| t.is_dir())))
            .collect();
        if targets.is_empty() {
            return Err(StoreError::ChatNotFound(id.clone()));
        }
        // UI-2 UC4: the meta, then the copy's record, last and only once the rest is gone, so a chat still listed always names its copy.
        let is_named = |p: &Path, name: &str| p.file_name().is_some_and(|n| n == name);
        targets.sort_by_key(|(p, _)| (is_named(p, WORKSPACE_FILE), is_named(p, META_FILE)));
        // A repeated delete finishes the first one, with its choice.
        let begun = self.read_deleted(id).ok().flatten();
        let (is_first, is_chosen) = (!self.is_being_deleted(id), purge.is_some());
        // Read once: a program that holds the file makes each read wait.
        let meta = self.read_meta(id).ok().flatten();
        let has_messages = meta.as_ref().is_none_or(|meta| meta.last_seq > 0);
        // What a delete that was cut off left of the chat doesn't say how much it held.
        let was_empty = is_first && !has_messages && shape == Some(ChatShape::default());
        let (old_shape, old_purge) = begun
            .as_ref()
            .map_or_default(|begun| (begun.shape.clone(), begun.purge.clone()));
        let (project, kind) = begun.map_or_else(Default::default, origin_of);
        let shape = old_shape.or(shape).filter(|shape| shape.messages > 0);
        let purge = old_purge.or(purge);
        let project = project.or_else(|| meta.as_ref().map(|m| m.project_id.clone()));
        let kind = kind.or_else(|| meta.map(|m| m.kind).filter(|kind| !is_plain(kind)));
        let mut deleted = DeletedFile {
            v: SCHEMA_VERSION,
            deleted_at: rfc3339_utc(self.now()),
            project_id: project.map(|project| project.as_str().to_owned()),
            kind,
            shape,
            purge,
        };
        self.write_deleted(id, &deleted)?;
        slot.meta = None;
        slot.state_unwritten = false;
        slot.last_task = None;
        let mut remaining = Vec::new();
        let all = targets.len();
        for (path, is_dir) in targets {
            // S8: these two stay while anything else does, so the chat can be deleted again.
            let last = is_named(&path, META_FILE) || is_named(&path, WORKSPACE_FILE);
            let removed = if last && !remaining.is_empty() {
                false
            } else if is_named(&path, PICTURES_DIR) {
                fsx::remove_entry(&path).is_ok()
            } else if is_dir {
                retry(Op::RenameOrDelete, || fs::remove_dir_all(&path)).is_ok()
            } else {
                fsx::remove_file(&path).is_ok()
            };
            if removed {
                self.checked.forget(&path);
            } else {
                remaining.push(path);
            }
        }
        if !remaining.is_empty() {
            // V2.5 D10a CD2: the user is told that the chat stays, so nothing of this choice goes on by itself later.
            let is_whole = is_first && remaining.len() == all;
            if is_whole || is_chosen {
                self.take_back(id, is_whole, deleted);
            }
            return Err(StoreError::DeleteIncomplete {
                chat_id: id.clone(),
                remaining,
            });
        }
        let kept = [TASKS_FILE.to_owned(), format!("{TASKS_FILE}.torn")]
            .iter()
            .any(|n| dir.join(n).exists());
        // Nothing can rest on a chat that never held anything, but set-aside dream files go with any chat (V2.5 D1 SF6).
        let is_spare =
            was_empty && deleted.purge == Some(Purge::default()) && !self.has_dreams_set_aside();
        let has_rest = deleted.purge.is_some() && !is_spare;
        if kept || deleted.shape.is_some() || has_rest {
            deleted.deleted_at = rfc3339_utc(self.now());
            // S41: the file already holds the time this delete began, so the delete is done either way.
            if let Err(e) = self.write_deleted(id, &deleted) {
                tracing::warn!(chat = %id, error = %e, "the time the delete finished could not be recorded");
            }
            Ok(())
        } else {
            match retry(Op::RenameOrDelete, || fs::remove_dir_all(&dir)) {
                Ok(()) => Ok(()),
                Err(e) if e.is_not_found() => Ok(()),
                Err(e) => Err(e.into_store(&dir)),
            }
        }
    }

    /// Whether damaged dream files were set aside; yes when that can't be told.
    fn has_dreams_set_aside(&self) -> bool {
        let Ok(entries) = fs::read_dir(self.root()) else {
            return true;
        };
        entries.flatten().any(|entry| {
            let name = entry.file_name();
            name.to_string_lossy().starts_with(DREAMS_SET_ASIDE)
        })
    }

    /// Undoes what a failed delete wrote down: all of it when every file of the chat is still there, else the user's choice.
    fn take_back(&self, id: &ChatId, is_whole: bool, deleted: DeletedFile) {
        let taken = if is_whole {
            fsx::remove_file(&deleted_path(self.root(), id))
        } else {
            let left = DeletedFile {
                purge: None,
                ..deleted
            };
            self.write_deleted(id, &left)
        };
        if let Err(error) = taken {
            tracing::warn!(chat = %id, %error, "the choice of a failed delete couldn't be taken back");
        }
    }

    /// Whether a delete of the chat has begun; what is left of it doesn't count any more (S41).
    #[must_use]
    pub fn is_being_deleted(&self, id: &ChatId) -> bool {
        deleted_path(self.root(), id).try_exists().unwrap_or(true)
    }

    /// Writes the chat's `deleted.json` with the time now (S41).
    fn write_deleted(&self, id: &ChatId, deleted: &DeletedFile) -> Result<(), StoreError> {
        fsx::write_whole_file(&deleted_path(self.root(), id), &whole_file_json(deleted))
    }

    fn read_deleted(&self, id: &ChatId) -> Result<Option<DeletedFile>, StoreError> {
        let bytes = fsx::read_file(&deleted_path(self.root(), id))?;
        Ok(bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
    }

    /// How much the chat holds; none when that can't be read.
    #[must_use]
    pub fn shape_of(&self, id: &ChatId) -> Option<ChatShape> {
        let mut shape = ChatShape::default();
        let messages = jsonl::scan_readable(&messages_path(self.root(), id), |record| {
            let seq = record.get("seq").and_then(Value::as_u64);
            shape.messages = shape.messages.max(seq.unwrap_or_default());
            let spans = record.get("spans").and_then(Value::as_array);
            let spans = spans.map_or(1, |spans| u64::try_from(spans.len()).unwrap_or(u64::MAX));
            // The agent's messages and older ones of the user have no list and count as one span.
            shape.spans = shape.spans.max(spans).max(1);
            ControlFlow::Continue(())
        });
        if messages.ok()? > 0 {
            shape.spans = shape.spans.max(MOST_SPANS);
        }
        let tasks = self.scan_tasks(id, |record| {
            let task = record.get("taskId").and_then(Value::as_str);
            shape.tasks.extend(task.map(str::to_owned));
            ControlFlow::Continue(())
        });
        tasks.ok()?;
        shape.tasks.sort_unstable();
        shape.tasks.dedup();
        Some(shape)
    }

    /// The chats that are deleted, as far as something is still kept of them; one whose delete isn't finished isn't there.
    /// # Errors
    /// Fails if a folder or a `deleted.json` can't be read.
    pub fn deleted_chats(&self) -> Result<Vec<DeletedChat>, StoreError> {
        let mut deleted = Vec::new();
        for chat in self.chat_folders(|dir| dir.join(DELETED_FILE).try_exists().unwrap_or(true))? {
            let dir = chat_dir(self.root(), &chat);
            let is_there = |name: &&str| dir.join(name).try_exists().unwrap_or(true);
            if [META_FILE, MESSAGES_FILE].iter().any(is_there) {
                continue;
            }
            let file = self.read_deleted(&chat)?;
            // One that can't be read may have held a choice.
            let lost = || (None, Some(Purge::default()));
            let (shape, purge) = file.map_or_else(lost, |file| (file.shape, file.purge));
            deleted.push(DeletedChat { chat, shape, purge });
        }
        Ok(deleted)
    }

    /// What still has to go with a chat whose delete has begun.
    #[must_use]
    pub fn purge_of(&self, id: &ChatId) -> Option<Purge> {
        self.read_deleted(id).ok()??.purge
    }

    /// Notes that everything that had to go with the deleted chat is gone (V2.5 D10a CD2).
    /// # Errors
    /// Fails if `deleted.json` can't be read or written.
    pub fn purged(&self, id: &ChatId) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let _slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        match self.read_deleted(id)? {
            Some(deleted) if deleted.purge.is_some() => {
                let done = DeletedFile {
                    purge: None,
                    ..deleted
                };
                self.write_deleted(id, &done)
            }
            None if self.is_being_deleted(id) => {
                let done = DeletedFile {
                    v: SCHEMA_VERSION,
                    deleted_at: rfc3339_utc(self.now()),
                    project_id: None,
                    kind: None,
                    shape: None,
                    purge: None,
                };
                self.write_deleted(id, &done)
            }
            _ => Ok(()),
        }
    }

    /// Removes the kept task records of chats deleted more than 30 days ago (S41); returns how many folders were removed.
    pub fn purge_expired_deleted_chats(&self) -> usize {
        let Ok(entries) = fs::read_dir(chats_dir(self.root())) else {
            return 0;
        };
        let now = self.now();
        let mut removed = 0;
        for entry in entries.flatten() {
            let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|n| ChatId::parse(n).ok())
            else {
                continue;
            };
            let file = deleted_path(self.root(), &id);
            let Ok(Some(bytes)) = fsx::read_file(&file) else {
                continue;
            };
            let deleted = serde_json::from_slice::<DeletedFile>(&bytes).ok();
            let has_purge = deleted.as_ref().is_some_and(|d| d.purge.is_some());
            let at = deleted.and_then(|d| parse_rfc3339(&d.deleted_at));
            let Some(at) = at else {
                tracing::warn!(file = %file.display(), "unreadable delete time; task records kept");
                continue;
            };
            let expired = now
                .duration_since(at)
                .is_ok_and(|age| age > DELETED_TASKS_RETENTION);
            let dir = chat_dir(self.root(), &id);
            // S41: a delete that failed part way leaves `deleted.json` beside a live chat, so a doubt keeps the folder.
            let is_live = [META_FILE, MESSAGES_FILE]
                .iter()
                .any(|n| dir.join(n).try_exists().unwrap_or(true));
            if expired && !is_live {
                let slot = self.chat_slot(&id);
                let _guard = slot.lock().unwrap_or_else(PoisonError::into_inner);
                if has_purge {
                    // What the user chose still has to go, so only the records do now (V2.5 D10a CD4).
                    for name in [TASKS_FILE.to_owned(), format!("{TASKS_FILE}.torn")] {
                        let path = dir.join(name);
                        if fsx::remove_file(&path).is_ok() {
                            self.checked.forget(&path);
                        }
                    }
                    continue;
                }
                match retry(Op::RenameOrDelete, || fs::remove_dir_all(&dir)) {
                    Ok(()) => {
                        removed += 1;
                        for n in [TASKS_FILE, DELETED_FILE] {
                            self.checked.forget(&dir.join(n));
                        }
                    }
                    Err(e) => {
                        let e = e.into_store(&dir);
                        tracing::warn!(error = %e, "expired task records could not be removed");
                    }
                }
            }
        }
        removed
    }

    /// Appends a record to `messages.jsonl` and returns its `seq` (R8, S9); a failed `meta.lastSeq` update is reconciled on the next load.
    /// # Errors
    /// As for [`Store::load_chat`], plus write failures.
    pub fn append_message(
        &self,
        id: &ChatId,
        body: &Map<String, Value>,
    ) -> Result<u64, StoreError> {
        self.append_message_inner(id, body, false, true)
            .map(|stored| stored.seq)
    }

    /// As [`Store::append_message`], with the record on the disk itself before it returns (V2.5 D9 M1).
    /// # Errors
    /// As for [`Store::append_message`]; then the record isn't in the chat.
    pub fn append_message_flushed(
        &self,
        id: &ChatId,
        body: &Map<String, Value>,
    ) -> Result<Appended, StoreError> {
        self.append_message_with(id, body, false, true, true)
    }

    /// As [`Store::append_message_quiet`], for a start-up repair: the record is not activity, so the chat keeps its place in the sidebar (sidebar T2).
    /// # Errors
    /// As for [`Store::append_message`].
    pub fn append_repair_quiet(
        &self,
        id: &ChatId,
        body: &Map<String, Value>,
    ) -> Result<Appended, StoreError> {
        self.append_message_inner(id, body, true, false)
    }

    /// As [`Store::append_message`], but the caller writes `meta.json` when it chooses (P1.5 M3).
    /// # Errors
    /// As for [`Store::append_message`].
    pub fn append_message_quiet(
        &self,
        id: &ChatId,
        body: &Map<String, Value>,
    ) -> Result<Appended, StoreError> {
        self.append_message_inner(id, body, true, true)
    }

    /// Writes the chat's `meta.json` from what the store holds, for a caller that appends quietly (P1.5 M3).
    /// # Errors
    /// As for [`Store::load_chat`], plus write failures.
    pub fn flush_meta(&self, id: &ChatId) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let meta = self.ensure_loaded(&mut slot, id)?.clone();
        self.write_meta(&meta)?;
        slot.state_unwritten = false;
        Ok(())
    }

    fn append_message_inner(
        &self,
        id: &ChatId,
        body: &Map<String, Value>,
        quiet: bool,
        activity: bool,
    ) -> Result<Appended, StoreError> {
        self.append_message_with(id, body, quiet, activity, false)
    }

    fn append_message_with(
        &self,
        id: &ChatId,
        body: &Map<String, Value>,
        quiet: bool,
        activity: bool,
        flushed: bool,
    ) -> Result<Appended, StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let meta = self.ensure_loaded(&mut slot, id)?;
        let seq = meta.last_seq + 1;
        let mut body = body.clone();
        body.remove("v");
        body.remove("seq");
        body.remove(STORED_AT_FIELD);
        let now = self.now();
        let stored_at = (body.get("type").and_then(Value::as_str) != Some(TEXT_DELTA_TYPE))
            .then(|| rfc3339_utc_seconds(now));
        let line = MessageLine {
            v: SCHEMA_VERSION,
            seq,
            stored_at: stored_at.as_deref(),
            body: &body,
        };
        let file = messages_path(self.root(), id);
        jsonl::append_with(&self.checked, &file, &line, now, flushed)?;
        meta.last_seq = seq;
        if meta.title.is_none() {
            meta.title = title_of(&body);
        }
        if activity {
            meta.last_activity_at = Some(rfc3339_utc(now));
        }
        let meta = meta.clone();
        if let Some(mark) = task_mark_of(&body) {
            slot.last_task = Some(mark);
        }
        if !quiet {
            match self.write_meta(&meta) {
                Ok(()) => slot.state_unwritten = false,
                Err(e) => {
                    tracing::warn!(error = %e, "meta.json lastSeq not updated; the next load reconciles it");
                }
            }
        }
        Ok(Appended { seq, stored_at })
    }

    /// Streams a chat's `messages.jsonl` oldest first until `visit` breaks, never loading it whole (P1.5 P5, N5; R3, R4).
    /// # Errors
    /// [`StoreError::ChatNotFound`], [`StoreError::CorruptLine`] or [`StoreError::NewerFormat`], or I/O failures.
    pub fn scan_messages(
        &self,
        id: &ChatId,
        visit: impl FnMut(Map<String, Value>) -> ControlFlow<()>,
    ) -> Result<(), StoreError> {
        self.scan_lines(id, &messages_path(self.root(), id), visit)
    }

    /// As [`Store::scan_messages`], for the chat's product log.
    /// # Errors
    /// As for [`Store::scan_messages`].
    pub fn scan_log(
        &self,
        id: &ChatId,
        visit: impl FnMut(Map<String, Value>) -> ControlFlow<()>,
    ) -> Result<(), StoreError> {
        self.scan_lines(id, &log_path(self.root(), id), visit)
    }

    /// As [`Store::scan_messages`], giving each record's line with its head, so a caller builds only the records it wants (b2 SE4).
    /// # Errors
    /// As for [`Store::scan_messages`].
    pub fn scan_message_lines(
        &self,
        id: &ChatId,
        mut visit: impl FnMut(&RecordHead, &[u8]) -> ControlFlow<()>,
    ) -> Result<(), StoreError> {
        self.scan_raw(id, &messages_path(self.root(), id), |raw| {
            let Ok(head) = serde_json::from_slice::<RecordHead>(raw) else {
                return Scanned::Bad;
            };
            Scanned::of(head.v, || visit(&head, raw))
        })
    }

    fn scan_lines(
        &self,
        id: &ChatId,
        file: &Path,
        mut visit: impl FnMut(Map<String, Value>) -> ControlFlow<()>,
    ) -> Result<(), StoreError> {
        self.scan_raw(id, file, |raw| {
            let Ok(Value::Object(record)) = serde_json::from_slice::<Value>(raw) else {
                return Scanned::Bad;
            };
            Scanned::of(record.get("v").and_then(Value::as_u64), || visit(record))
        })
    }

    fn scan_raw(
        &self,
        id: &ChatId,
        file: &Path,
        mut visit: impl FnMut(&[u8]) -> Scanned,
    ) -> Result<(), StoreError> {
        let handle = match retry(Op::Open, || fs::File::open(file)) {
            Ok(f) => f,
            Err(e) if e.is_not_found() => {
                return if meta_path(self.root(), id).exists() {
                    Ok(())
                } else {
                    Err(StoreError::ChatNotFound(id.clone()))
                };
            }
            Err(e) => return Err(e.into_store(file)),
        };
        let mut reader = BufReader::with_capacity(64 * 1024, handle);
        let mut line = Vec::new();
        let mut number = 0usize;
        // A bad line is only an error if a good line follows it (R3, R4).
        let mut bad: Option<usize> = None;
        loop {
            line.clear();
            let n = reader
                .read_until(b'\n', &mut line)
                .map_err(|e| StoreError::io(file, e))?;
            if n == 0 {
                break;
            }
            number += 1;
            let raw = line.strip_suffix(b"\n").unwrap_or(&line);
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            if raw.iter().all(|&b| b == b' ' || b == b'\t') {
                continue;
            }
            if let Some(at) = bad {
                return Err(StoreError::CorruptLine {
                    file: file.to_path_buf(),
                    line: at,
                });
            }
            match visit(raw) {
                Scanned::Visited(ControlFlow::Continue(())) => {}
                Scanned::Visited(ControlFlow::Break(())) => return Ok(()),
                Scanned::Bad => bad = Some(number),
                Scanned::Newer(version) => {
                    return Err(StoreError::NewerFormat {
                        file: file.to_path_buf(),
                        version,
                    });
                }
            }
        }
        if bad.is_some() {
            tracing::warn!(file = %file.display(), "skipped a torn last line");
        }
        Ok(())
    }

    /// The chat's highest stored `seq`, as the store holds it (R8).
    /// # Errors
    /// As for [`Store::chat_meta`].
    pub fn last_seq(&self, id: &ChatId) -> Result<u64, StoreError> {
        Ok(self.chat_meta(id)?.last_seq)
    }

    /// The task and state of the chat's last `taskState`, as `ChatHistory::apply` would find them, held in memory so `chat.list` needs no transcript read (P2.5 O1).
    /// # Errors
    /// As for [`Store::chat_meta`].
    pub fn last_task_mark(
        &self,
        id: &ChatId,
    ) -> Result<Option<(String, TaskRunState)>, StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        self.ensure_loaded(&mut slot, id)?;
        Ok(slot.last_task.clone())
    }

    /// When the chat was last active and its title (sidebar T1, T2); `None`s when its meta can't be read.
    #[must_use]
    pub fn sidebar_fields(&self, id: &ChatId) -> (Option<String>, Option<String>) {
        self.chat_meta(id).map_or_else(
            |_| (None, None),
            |m| {
                let title = m.shown_title().map(str::to_owned);
                (m.last_activity_at, title)
            },
        )
    }

    /// Records a user message from a connected client, stamped `author: user`, and returns its `seq` (R7).
    /// # Errors
    /// [`StoreError::InvalidUserMessage`] for an empty span list or span text (R7, S23); otherwise as for [`Store::append_message`].
    pub fn record_user_message(
        &self,
        id: &ChatId,
        spans: &[UserMessageSpan],
    ) -> Result<u64, StoreError> {
        self.record_user_message_inner(id, None, None, spans, &[])
            .map(|stored| stored.seq)
    }

    /// As [`Store::record_user_message`], with svapna's id for the message in `messageId` (P1.4 M5).
    /// # Errors
    /// As for [`Store::record_user_message`].
    pub fn record_user_message_with_id(
        &self,
        id: &ChatId,
        message_id: &str,
        spans: &[UserMessageSpan],
    ) -> Result<u64, StoreError> {
        self.record_user_message_inner(id, Some(message_id), None, spans, &[])
            .map(|stored| stored.seq)
    }

    /// As [`Store::record_user_message_with_id`], with the queue entry's id in `queueId` (P1.6 Q3) and its pictures, whose files are there by now (b8 ST2, ST3).
    #[expect(clippy::missing_errors_doc, reason = "as for record_user_message")]
    pub fn record_queued_user_message(
        &self,
        id: &ChatId,
        message_id: &str,
        queue_id: Option<&str>,
        spans: &[UserMessageSpan],
        pictures: &[ChatPicture],
    ) -> Result<Appended, StoreError> {
        self.record_user_message_inner(id, Some(message_id), queue_id, spans, pictures)
    }

    fn record_user_message_inner(
        &self,
        id: &ChatId,
        message_id: Option<&str>,
        queue_id: Option<&str>,
        spans: &[UserMessageSpan],
        pictures: &[ChatPicture],
    ) -> Result<Appended, StoreError> {
        check_spans(spans)?;
        let record = UserMessageRecord {
            kind: USER_MESSAGE_TYPE,
            message_id,
            author: Author::User,
            spans,
            pictures,
            queue_id,
        };
        let Ok(Value::Object(body)) = serde_json::to_value(&record) else {
            return Err(StoreError::io(
                self.root(),
                std::io::Error::other("a user message could not be serialised"),
            ));
        };
        if message_id.is_some() {
            // P1.5 M3, W14: meta.json is written at the run's start, after its `taskState running`.
            self.append_message_quiet(id, &body)
        } else {
            self.append_message_inner(id, &body, false, true)
        }
    }

    fn append_plain(
        &self,
        id: &ChatId,
        file: &Path,
        body: &Map<String, Value>,
        flushed: bool,
    ) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        self.ensure_loaded(&mut slot, id)?;
        let mut body = body.clone();
        body.remove("v");
        let line = PlainLine {
            v: SCHEMA_VERSION,
            body: &body,
        };
        jsonl::append_with(&self.checked, file, &line, self.now(), flushed)
    }

    /// Appends a task record to `tasks.jsonl` (no `seq`, S9).
    /// # Errors
    /// As for [`Store::append_message`].
    pub fn append_task(&self, id: &ChatId, body: &Map<String, Value>) -> Result<(), StoreError> {
        self.append_plain(id, &tasks_path(self.root(), id), body, false)
    }

    /// As [`Store::append_task`], and on disk before it returns (issue 340 FS1, FS2).
    /// # Errors
    /// As for [`Store::append_message`]; then the record isn't in the file, unless the error is `LeftBehind`.
    pub fn append_task_flushed(
        &self,
        id: &ChatId,
        body: &Map<String, Value>,
    ) -> Result<(), StoreError> {
        self.append_plain(id, &tasks_path(self.root(), id), body, true)
    }

    /// Puts the chat's task records on the disk.
    /// # Errors
    /// The file can't be opened or flushed; its records stay in it.
    pub fn flush_tasks(&self, id: &ChatId) -> Result<(), StoreError> {
        jsonl::flush_file(&tasks_path(self.root(), id))
    }

    /// Puts the chat's messages on the disk (issue 340 FS1).
    /// # Errors
    /// As for [`Store::flush_tasks`].
    pub fn flush_messages(&self, id: &ChatId) -> Result<(), StoreError> {
        jsonl::flush_file(&messages_path(self.root(), id))
    }

    /// Appends a record to the chat's product log, `log.jsonl` (no `seq`, S9).
    /// # Errors
    /// As for [`Store::append_message`].
    pub fn append_log(&self, id: &ChatId, body: &Map<String, Value>) -> Result<(), StoreError> {
        self.append_plain(id, &log_path(self.root(), id), body, false)
    }

    /// As [`Store::append_log`], and on disk before it returns (V2.6 MCP3 R1).
    /// # Errors
    /// As for [`Store::append_task_flushed`].
    pub fn append_log_flushed(
        &self,
        id: &ChatId,
        body: &Map<String, Value>,
    ) -> Result<(), StoreError> {
        self.append_plain(id, &log_path(self.root(), id), body, true)
    }

    /// The chat's task records, which outlive a chat delete (R3-3).
    /// # Errors
    /// [`StoreError::ChatNotFound`] when the chat folder does not exist; otherwise as for loading a JSONL file.
    pub fn read_tasks(&self, id: &ChatId) -> Result<Vec<Map<String, Value>>, StoreError> {
        if !chat_dir(self.root(), id).is_dir() {
            return Err(StoreError::ChatNotFound(id.clone()));
        }
        let parsed = jsonl::load(&self.checked, &tasks_path(self.root(), id))?;
        Ok(parsed.lines.into_iter().map(|l| l.record).collect())
    }

    /// Gives `visit` each of the chat's task records that can be read until it breaks, and answers how many can't be.
    /// # Errors
    /// Fails if the file exists but can't be opened or read to its end.
    pub fn scan_tasks(
        &self,
        id: &ChatId,
        visit: impl FnMut(Map<String, Value>) -> ControlFlow<()>,
    ) -> Result<usize, StoreError> {
        jsonl::scan_readable(&tasks_path(self.root(), id), visit)
    }

    /// The chat's project from its `meta.json` alone, or for a deleted chat from `deleted.json`, `None` when that has none; for use counts only (M4 CN2).
    /// # Errors
    /// Fails if `meta.json` exists but can't be read, or `deleted.json` can't be opened.
    pub fn chat_project(&self, id: &ChatId) -> Result<Option<ProjectId>, StoreError> {
        match self.meta_project(id)? {
            Some(project) => Ok(Some(project)),
            None => self.recorded_project(id),
        }
    }

    /// What stays known of the chat, from its files alone; one with none of them counts as deleted, and `None` means its folder is gone (V2.5 D2 R1, R2).
    /// # Errors
    /// Fails if a file that says it can't be read, or there are messages without a `meta.json`.
    pub fn chat_origin(&self, id: &ChatId) -> Result<Option<ChatOrigin>, StoreError> {
        let deleted_file = deleted_path(self.root(), id);
        if let Some(bytes) = fsx::read_file(&deleted_file)? {
            let deleted = serde_json::from_slice::<DeletedFile>(&bytes).ok();
            let (project, kind) = deleted.map_or_else(Default::default, origin_of);
            return Ok(Some(ChatOrigin {
                project,
                onboarding: kind == Some(ChatKind::Onboarding),
                deleted: true,
            }));
        }
        if let Some(meta) = self.read_meta(id)? {
            return Ok(Some(ChatOrigin {
                project: Some(meta.project_id),
                onboarding: meta.kind == ChatKind::Onboarding,
                deleted: false,
            }));
        }
        let messages = messages_path(self.root(), id);
        if messages
            .try_exists()
            .map_err(|e| StoreError::io(&messages, e))?
        {
            return Err(StoreError::damaged(meta_path(self.root(), id), "missing"));
        }
        let dir = chat_dir(self.root(), id);
        match fs::symlink_metadata(&dir) {
            Ok(_) => Ok(Some(ChatOrigin {
                project: None,
                onboarding: false,
                deleted: true,
            })),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(StoreError::io(&dir, e)),
        }
    }

    /// The project and kind `deleted.json` names (S41, S44).
    fn recorded(&self, id: &ChatId) -> Result<(Option<ProjectId>, Option<ChatKind>), StoreError> {
        Ok(self
            .read_deleted(id)?
            .map_or_else(Default::default, origin_of))
    }

    /// The project `deleted.json` names (S41, S44).
    fn recorded_project(&self, id: &ChatId) -> Result<Option<ProjectId>, StoreError> {
        Ok(self.recorded(id)?.0)
    }

    fn read_meta(&self, id: &ChatId) -> Result<Option<ChatMeta>, StoreError> {
        let file = meta_path(self.root(), id);
        fsx::read_file(&file)?
            .map(|bytes| decode_meta(&file, id, &bytes))
            .transpose()
    }

    fn meta_project(&self, id: &ChatId) -> Result<Option<ProjectId>, StoreError> {
        Ok(self.read_meta(id)?.map(|meta| meta.project_id))
    }

    /// The chat's product log records.
    /// # Errors
    /// As for [`Store::load_chat`].
    pub fn read_log(&self, id: &ChatId) -> Result<Vec<Map<String, Value>>, StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        self.ensure_loaded(&mut slot, id)?;
        let parsed = jsonl::load(&self.checked, &log_path(self.root(), id))?;
        Ok(parsed.lines.into_iter().map(|l| l.record).collect())
    }

    /// Sets the chat's state (D5) in `meta.json`.
    /// # Errors
    /// As for [`Store::load_chat`], plus write failures.
    pub fn set_chat_state(&self, id: &ChatId, state: ChatState) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let meta = self.ensure_loaded(&mut slot, id)?;
        let mut next = meta.clone();
        next.state = state;
        self.write_meta(&next)?;
        *meta = next;
        slot.state_unwritten = false;
        Ok(())
    }

    /// Sets the chat's state as the store holds it, leaving `meta.json` to the next write (P1.5 M2, M3, W14).
    /// # Errors
    /// As for [`Store::load_chat`].
    pub fn hold_chat_state(&self, id: &ChatId, state: ChatState) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        self.ensure_loaded(&mut slot, id)?.state = state;
        slot.state_unwritten = true;
        Ok(())
    }
}

#[cfg(feature = "test-support")]
impl Store {
    /// The length the store holds `file` as checked at, if it holds it (test-only; R3-1, D6).
    #[must_use]
    pub fn checked_len(&self, file: &Path) -> Option<u64> {
        self.checked.get(file)
    }

    /// How many full tail checks appends ran on `file` (test-only; R3-1).
    #[must_use]
    pub fn tail_checks(&self, file: &Path) -> u64 {
        self.checked.tail_checks(file)
    }

    /// The chat's last task mark if the store holds the chat, without loading it (test-only; P2.5 O1).
    #[must_use]
    pub fn held_task_mark(&self, id: &ChatId) -> Option<(String, TaskRunState)> {
        let slot = self
            .chats
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .cloned()?;
        let slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        slot.last_task.clone()
    }
}
