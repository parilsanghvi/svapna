//! The task history sent to the model (P1.4 C3, G1, G2, A9), rebuilt byte-identically from records.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde_json::{Map, Value};
use svapna_protocol::TaskRunState;
use svapna_provider::sizes::{ResultSizes, text_tokens};
use svapna_provider::{Message, Part, ProviderId, Role, ToolOutcome};

use crate::decline::{DECLINED_MESSAGE, DECLINED_RESULT, DeclineBook};
use crate::memory::{MemoryBook, holds_memory};
use crate::records::{DECLINED, MODEL_COPY_FIELD, MODEL_FIELD, PROVIDER_FIELD};
use crate::repair::ends_waiting;
use crate::summary::{CALLED_TOOL_FIELD, CUT_OFF_FIELD, SummaryBook};
use crate::tail::Tail;
use crate::tools::outside_tools::{CALL_TOOL, FIND_TOOL};
use crate::tools::{FINISH_TASK, outside};

/// The last `taskState` stored in a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskMark {
    /// The task.
    pub task_id: String,
    /// Its last state.
    pub state: TaskRunState,
}

/// A chat's history as the model sees it, plus the last task state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatHistory {
    messages: Vec<Message>,
    /// The seq each message began with, in the same order.
    seqs: Vec<u64>,
    /// The seq of the record being applied; the largest for one that isn't stored.
    now: u64,
    /// The seq the open model message began with.
    open_seq: u64,
    /// The parts of a model message still open, each with its place in the message.
    open_model: Option<Vec<(u64, Part)>>,
    /// The model that writes it, where its record says so.
    open_by: Option<String>,
    last_task: Option<TaskMark>,
    tail: Tail,
    user_starts: Vec<(u64, usize)>,
    displays: HashMap<String, String>,
    /// The calls whose results hold a memory's text (M3 TD7).
    opened_memories: HashSet<String>,
    auto: crate::auto::AutoBook,
    declines: DeclineBook,
    summaries: SummaryBook,
}

/// The harness note a resume stores after its `taskState running` (P1.5 R3, W4).
pub const RESUME_NOTE: &str = "[svapna harness note, not from the user] The previous answer was cut off by a restart. Continue from where it stopped.";

/// The harness note a widened `chat.resume` stores after a provider-error stop (P1.6 I8).
pub const PROVIDER_ERROR_NOTE: &str = "[svapna harness note, not from the user] The previous request stopped on a provider error. Continue the task from where it stopped.";

/// The harness note of a `chat.resume` on another model, after the user's stop or in a chat that was too long (Claude C4 S5).
pub const STOPPED_NOTE: &str = "[svapna harness note, not from the user] The previous run stopped. Continue the task from where it stopped.";

/// The one reminder to call `finish_task` (P2.5 R1).
pub const REMINDER_NOTE: &str = "[svapna harness note, not from the user] You changed files but haven't called finish_task. If the request is done, call finish_task with a short summary; if not, carry on or ask the user.";

/// The note stored when the user closes a task with Mark done or Close task (P2.5 Q7).
pub const CLOSED_NOTE: &str = "[svapna harness note, not from the user] The user closed the previous task; its changes were kept and committed.";

/// The note stored when the user discards a task's changes (P2.5 Q7).
pub const DISCARDED_NOTE: &str = "[svapna harness note, not from the user] The user discarded the previous task's changes; the files are back as they were when that task started. Read before you edit.";

/// The note before an onboarding run's last call (O7 R7).
pub const ONBOARDING_LAST_CALL_NOTE: &str = "[svapna harness note, not from the user] This is your last turn in this run. Call propose_project_config now with what you know so far; nothing else runs in this turn.";

/// How every harness note begins (H1).
pub const HARNESS_NOTE_PREFIX: &str = "[svapna harness note, not from the user]";

/// How many paths the handoff note lists before `and N more` (CH1).
pub const HANDOFF_PATHS: usize = 50;

/// The paths of a note, each quoted and whether it was deleted, the first [`HANDOFF_PATHS`] of them.
fn listed_paths<'a>(files: impl IntoIterator<Item = (&'a str, bool)>) -> String {
    let mut paths = String::new();
    let mut listed = 0usize;
    let mut more = 0usize;
    for (path, deleted) in files {
        if listed == HANDOFF_PATHS {
            more += 1;
            continue;
        }
        if listed > 0 {
            paths.push_str(", ");
        }
        paths.push_str(&serde_json::to_string(path).unwrap_or_default());
        if deleted {
            paths.push_str(" (deleted)");
        }
        listed += 1;
    }
    if listed == 0 {
        paths.push_str("none");
    }
    if more > 0 {
        let _ = write!(paths, ", and {more} more");
    }
    paths
}

/// The note after a bring-back where the user kept their own version of files (#304 K7): those the private copy took, then those it never gets, each with whether the user deleted it.
#[must_use]
pub fn kept_note<'a>(
    taken: impl IntoIterator<Item = (&'a str, bool)>,
    hidden: impl IntoIterator<Item = (&'a str, bool)>,
) -> String {
    let mut note = HARNESS_NOTE_PREFIX.to_owned();
    let mut taken = taken.into_iter().peekable();
    if taken.peek().is_some() {
        let _ = write!(
            note,
            " When the last task's changes went into the user's folder, the user kept their own version of these files: {}. Your copy now has their version. Read them before you rely on what you wrote there.",
            listed_paths(taken)
        );
    }
    let mut hidden = hidden.into_iter().peekable();
    if hidden.peek().is_some() {
        let _ = write!(
            note,
            " The user kept their own version of these files, and you can't see it: {}. Don't create or change them again unless the user asks.",
            listed_paths(hidden)
        );
    }
    note
}

/// How many folders the catch-up note names (catch-up N2).
const NOTE_FOLDERS: usize = 20;

/// What the catch-up note tells the agent (catch-up N, M4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaughtUpNote {
    /// The files the copy now has as they are in the folder.
    pub taken: Vec<String>,
    /// The files that are gone.
    pub gone: Vec<String>,
    /// HEAD's commit moved since svapna last saw the folder.
    pub head_moved: bool,
    /// The first files that were left out.
    pub left_out: Vec<String>,
    /// How many were left out in all.
    pub left_out_count: usize,
    /// The names of the chat's old and new branch, after a move.
    pub moved: Option<(String, String)>,
    /// The folder's branch, and the titles of the tasks whose changes aren't in it any more.
    pub undone: (String, Vec<String>),
}

/// The folders `paths` are in, the first [`NOTE_FOLDERS`] of them.
fn listed_folders(paths: &[String]) -> String {
    let mut folders: Vec<&str> = Vec::new();
    for path in paths {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    let mut text = folders
        .iter()
        .take(NOTE_FOLDERS)
        .map(|folder| match *folder {
            "" => "the top folder".to_owned(),
            folder => serde_json::to_string(folder).unwrap_or_default(),
        })
        .collect::<Vec<_>>()
        .join(", ");
    if folders.len() > NOTE_FOLDERS {
        let _ = write!(text, ", and {} more", folders.len() - NOTE_FOLDERS);
    }
    text
}

/// The note after the copy took in what changed in the folder, or after a move alone (catch-up N, M4).
#[must_use]
pub fn caught_up_note(told: &CaughtUpNote) -> String {
    let mut note = HARNESS_NOTE_PREFIX.to_owned();
    let (taken, gone) = (&told.taken, &told.gone);
    let changed = !taken.is_empty() || !gone.is_empty();
    let by_folder = taken.len() + gone.len() > HANDOFF_PATHS;
    if changed {
        note.push_str(" The user's folder changed since your last task.");
    }
    let plain = |paths: &[String]| listed_paths(paths.iter().map(|p| (p.as_str(), false)));
    match taken.len() {
        0 => {}
        1 if by_folder => {
            let _ = write!(
                note,
                " Your copy now has 1 file as it is there, in this folder: {}.",
                listed_folders(taken)
            );
        }
        n if by_folder => {
            let _ = write!(
                note,
                " Your copy now has {n} files as they are there, in these folders: {}.",
                listed_folders(taken)
            );
        }
        _ => {
            let _ = write!(
                note,
                " Your copy now has these files as they are there: {}.",
                plain(taken)
            );
        }
    }
    match gone.len() {
        0 => {}
        1 if by_folder => {
            let _ = write!(
                note,
                " 1 file is gone, from this folder: {}.",
                listed_folders(gone)
            );
        }
        n if by_folder => {
            let _ = write!(
                note,
                " {n} files are gone, from these folders: {}.",
                listed_folders(gone)
            );
        }
        _ => {
            let _ = write!(note, " These are gone: {}.", plain(gone));
        }
    }
    if changed {
        note.push_str(" Read them before you rely on what you remember.");
    }
    if changed && told.head_moved {
        note.push_str(" git log in your copy still ends where this chat began.");
    }
    if !told.left_out.is_empty() {
        let _ = write!(
            note,
            " These changed too, but you can't see them: {}",
            plain(&told.left_out)
        );
        let more = told.left_out_count.saturating_sub(told.left_out.len());
        if more > 0 {
            let _ = write!(note, ", and {more} more");
        }
        note.push('.');
    }
    let (branch, titles) = &told.undone;
    for title in titles {
        let _ = write!(
            note,
            " {branch} doesn't have the changes from the task '{title}'."
        );
    }
    if let Some((from, to)) = &told.moved {
        let _ = write!(note, " This chat moved from {from} to {to}.");
    }
    note
}

/// The note for the first task that starts while the folder is on another branch (catch-up B4): its place, and what the copy holds from when.
#[must_use]
pub fn folder_branch_note(folder: &str, copy: &str, time: &str) -> String {
    format!(
        "{HARNESS_NOTE_PREFIX} The user's folder is on {folder} now. Your copy still holds {copy} as it was at {time}. If the task seems meant for {folder}, tell the user they can press 'Move this chat to {folder}'. You can't move it."
    )
}

/// The handoff note after a `finish_task` close (CH1): each changed path and whether it was deleted, in record order.
#[must_use]
pub fn handoff_note<'a>(files: impl IntoIterator<Item = (&'a str, bool)>) -> String {
    let paths = listed_paths(files);
    format!(
        "{HARNESS_NOTE_PREFIX} The previous task is finished. Its summary is in your finish_task call above. Files it changed: {paths}. File contents and long results from earlier tasks are shortened in this history; read a file again before you rely on it."
    )
}

/// How every stub of an earlier task's argument or result begins (CB4).
pub const SHORTENED_PREFIX: &str = "[shortened by svapna:";

/// Arguments and results over this many estimated tokens are shortened in earlier tasks (CB2, CB3).
pub const SHORTEN_OVER_TOKENS: u64 = 500;

/// The argument values CB2 shortens: tool name and argument name.
const SHORTENED_ARGS: [(&str, &str); 4] = [
    ("write_file", "content"),
    ("edit_file", "oldString"),
    ("edit_file", "newString"),
    ("run_shell", "command"),
];

fn over_threshold(bytes: usize) -> bool {
    text_tokens(bytes) > SHORTEN_OVER_TOKENS
}

fn value_bytes(value: &Value) -> usize {
    match value {
        Value::String(s) => s.len(),
        other => serde_json::to_vec(other).map_or(0, |b| b.len()),
    }
}

/// The stub of an earlier task's long argument (CB4).
#[must_use]
pub fn argument_stub(tool: &str, display: &str) -> String {
    if tool == "run_shell" {
        format!("{SHORTENED_PREFIX} a long command from an earlier task, {display}.]")
    } else {
        format!(
            "{SHORTENED_PREFIX} {display}, from an earlier task. Read the file if you need its current text.]"
        )
    }
}

/// The stub of an earlier task's long result (CB4).
#[must_use]
pub fn result_stub(display: &str) -> String {
    format!(
        "{SHORTENED_PREFIX} {display}, from an earlier task. Run or read it again if you need it.]"
    )
}

/// The stub between the marks of an earlier task's outside text (V2.6 MCP3 O4); it doesn't ask to run a call again.
fn outside_stub(display: &str) -> String {
    format!("{SHORTENED_PREFIX} {display}, from an earlier task.]")
}

/// The harness note sent for a `layer1Reask` record (V2, H1): the prefix, then the errors.
#[must_use]
pub fn harness_note(error: &str) -> String {
    format!("{HARNESS_NOTE_PREFIX} {error}")
}

impl ChatHistory {
    /// An empty history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The history of these stored records, in order.
    #[must_use]
    pub fn from_records(records: &[Map<String, Value>]) -> Self {
        let mut history = Self::new();
        for record in records {
            history.apply(record);
        }
        history
    }

    /// The conversation to send, oldest first, without a model message still open.
    #[must_use]
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// Whether the last thing the next request would hold is this harness note (pol1 TN1).
    #[must_use]
    pub fn ends_with_note(&self, note: &str) -> bool {
        let last = self.messages.iter().rev().find(|m| !m.parts.is_empty());
        last.is_some_and(|m| {
            m.role == Role::User
                && matches!(m.parts.last(), Some(Part::Text { text, .. }) if text == note)
        })
    }

    /// The conversation to send in the task whose opening user message is at `task_start` (CB1): earlier tasks' long arguments and results, and every memory they opened, shortened (CB2 to CB5, M3 TD7), the task's own entries as stored.
    #[must_use]
    pub fn request_messages(&self, task_start: Option<u64>) -> Vec<Message> {
        self.messages_for(ProviderId::Gemini, task_start)
    }

    /// As [`Self::request_messages`], for `provider`: Claude gets a short text in the place of each entry it declined (Claude C3 D4).
    #[must_use]
    pub fn messages_for(&self, provider: ProviderId, task_start: Option<u64>) -> Vec<Message> {
        self.messages_from(provider, self.place_of(task_start))
    }

    /// As the next task would send it, every task so far being an earlier one (b5 FL3).
    #[must_use]
    pub fn messages_after(&self, provider: ProviderId) -> Vec<Message> {
        self.messages_from(provider, self.messages.len())
    }

    /// The summary in the older messages' place, then the kept ones, those before `boundary` shortened (b5 SU7).
    fn messages_from(&self, provider: ProviderId, boundary: usize) -> Vec<Message> {
        let sizes = ResultSizes::of(&self.messages[..boundary]);
        let hides = provider == ProviderId::Claude;
        let part_for = |at: usize, part: &Part| {
            let left_out = hides.then(|| self.left_out(at, part)).flatten();
            left_out.unwrap_or_else(|| {
                if at < boundary {
                    self.shortened(part, &sizes)
                } else {
                    part.clone()
                }
            })
        };
        let is_declined = |at: usize| hides && self.declines.has_message(at);
        let kept = self.messages.iter().enumerate().skip(self.summaries.cut());
        let kept = kept.map(|(at, message)| Message {
            role: message.role,
            parts: message
                .parts
                .iter()
                .map(|part| part_for(at, part))
                .collect(),
        });
        let summary = self.summaries.message(is_declined);
        summary.into_iter().chain(kept).collect()
    }

    /// Where the history's message `place` stands in a request: the summary's message holds all before the cut (b5 SU7).
    #[must_use]
    pub fn request_place(&self, place: usize) -> usize {
        match self.summaries.cut() {
            0 => place,
            cut if place < cut => 0,
            cut => place - cut + 1,
        }
    }

    /// The seq that the message at this place of a request began with.
    #[must_use]
    pub fn seq_at(&self, request_place: usize) -> Option<u64> {
        let place = match self.summaries.cut() {
            0 => request_place,
            cut => request_place.checked_sub(1)? + cut,
        };
        self.seqs.get(place).copied()
    }

    /// The chat's summaries (b5 SU).
    #[must_use]
    pub const fn summaries(&self) -> &SummaryBook {
        &self.summaries
    }

    /// The place in the history of the user message with this seq; the start for none or an unknown one.
    #[must_use]
    pub fn place_of(&self, seq: Option<u64>) -> usize {
        let start = |seq| self.user_starts.iter().find(|(s, _)| *s == seq);
        let place = seq.and_then(start).map_or(0, |(_, index)| *index);
        place.min(self.messages.len())
    }

    /// Whether Claude declined the user message with this seq (Claude C3 D3).
    #[must_use]
    pub fn has_declined(&self, seq: u64) -> bool {
        let of_seq = self.user_starts.iter().find(|(s, _)| *s == seq);
        of_seq.is_some_and(|(_, at)| self.declines.has_message(*at))
    }

    /// What stands for a declined entry.
    fn left_out(&self, at: usize, part: &Part) -> Option<Part> {
        match part {
            Part::Text { .. } if self.declines.has_message(at) => Some(Part::Text {
                text: DECLINED_MESSAGE.to_owned(),
                provider: None,
            }),
            Part::ToolResult { call_id, name, .. } if self.declines.has_result(call_id) => {
                Some(Part::ToolResult {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    outcome: ToolOutcome::Ok {
                        output: Value::from(DECLINED_RESULT),
                    },
                    provider: None,
                })
            }
            _ => None,
        }
    }

    /// What Claude declined in the chat (Claude C3 D).
    #[must_use]
    pub fn declines(&self) -> &DeclineBook {
        &self.declines
    }

    fn display_of(&self, call_id: &str, name: &str) -> String {
        self.displays
            .get(call_id)
            .cloned()
            .unwrap_or_else(|| name.to_owned())
    }

    fn shortened(&self, part: &Part, sizes: &ResultSizes<'_>) -> Part {
        match part {
            Part::ToolCall {
                call_id,
                name,
                args,
                provider,
            } => {
                let mut args = args.clone();
                for (tool, key) in SHORTENED_ARGS {
                    if name != tool {
                        continue;
                    }
                    if let Some(value) = args.get_mut(key)
                        && over_threshold(value_bytes(value))
                    {
                        let display = self.display_of(call_id, name);
                        *value = Value::String(argument_stub(name, &display));
                    }
                }
                Part::ToolCall {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    args,
                    provider: provider.clone(),
                }
            }
            Part::ToolResult {
                call_id,
                name,
                outcome,
                provider,
            } if name != FINISH_TASK => {
                if !over_threshold(sizes.bytes(part)) && !self.opened_memories.contains(call_id) {
                    return part.clone();
                }
                let display = self.display_of(call_id, name);
                let is_outside = matches!(name.as_str(), FIND_TOOL | CALL_TOOL);
                let shorter = |text: Option<&str>| {
                    let kept = text.filter(|_| is_outside);
                    let kept =
                        kept.and_then(|text| outside::shortened(text, &outside_stub(&display)));
                    kept.unwrap_or_else(|| result_stub(&display))
                };
                let outcome = match outcome {
                    ToolOutcome::Ok { output } => ToolOutcome::Ok {
                        output: Value::String(shorter(output.as_str())),
                    },
                    ToolOutcome::Error { message } => ToolOutcome::Error {
                        message: shorter(Some(message)),
                    },
                };
                Part::ToolResult {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    outcome,
                    provider: provider.clone(),
                }
            }
            other => other.clone(),
        }
    }

    /// The last `taskState` record seen, if any.
    #[must_use]
    pub fn last_task(&self) -> Option<&TaskMark> {
        self.last_task.as_ref()
    }

    /// Where the last run stands (P1.5 R1).
    #[must_use]
    pub fn tail(&self) -> &Tail {
        &self.tail
    }

    /// Auto's task state from the same records (A3 R2).
    #[must_use]
    pub fn auto(&self) -> &crate::auto::AutoBook {
        &self.auto
    }

    /// The task's gate runs from the same records (O3 R5).
    #[must_use]
    pub fn gate(&self) -> &crate::gate::GateBook {
        self.tail.gate()
    }

    /// The chat's memory calls from the same records (M3 IF4).
    #[must_use]
    pub fn memory(&self) -> &MemoryBook {
        self.tail.memory()
    }

    fn close_model(&mut self) {
        if let Some(mut parts) = self.open_model.take()
            && !parts.is_empty()
        {
            // Claude's calls are recorded after the parts that follow them.
            parts.sort_by_key(|(place, _)| *place);
            self.seqs.push(self.open_seq);
            self.messages.push(Message {
                role: Role::Model,
                parts: parts.into_iter().map(|(_, part)| part).collect(),
            });
        }
    }

    fn push_user_text(&mut self, text: String) {
        self.close_model();
        self.seqs.push(self.now);
        self.messages.push(Message {
            role: Role::User,
            parts: vec![Part::Text {
                text,
                provider: None,
            }],
        });
    }

    fn push_tool_result(&mut self, part: Part) {
        self.close_model();
        if let Some(last) = self.messages.last_mut()
            && last.role == Role::Tool
        {
            last.parts.push(part);
            return;
        }
        self.seqs.push(self.now);
        self.messages.push(Message {
            role: Role::Tool,
            parts: vec![part],
        });
    }

    /// Takes in a `modelChanged` record that another writer stored while the run goes on (Claude C4 S2).
    pub(crate) fn model_changed(&mut self, model: &str) {
        let record = serde_json::json!({ "type": "modelChanged", "model": model });
        if let Value::Object(record) = record {
            self.apply(&record);
        }
    }

    fn apply_tool_result(&mut self, record: &Map<String, Value>) {
        let text = |key: &str| record.get(key).and_then(Value::as_str).map(str::to_owned);
        let outcome = record
            .get(MODEL_COPY_FIELD)
            .cloned()
            .and_then(|v| serde_json::from_value::<ToolOutcome>(v).ok());
        if let (Some(call_id), Some(display)) = (text("callId"), text("display")) {
            self.displays.insert(call_id, display);
        }
        if holds_memory(record) {
            self.opened_memories.extend(text("callId"));
        }
        if let (Some(call_id), Some(name), Some(outcome)) = (text("callId"), text("name"), outcome)
        {
            self.declines.tool_result(&call_id);
            self.push_tool_result(Part::ToolResult {
                call_id,
                name,
                outcome,
                provider: None,
            });
        }
    }

    /// Applies one stored record (with or without `v` and `seq`).
    pub fn apply(&mut self, record: &Map<String, Value>) {
        self.tail.apply(record);
        self.auto.apply(record);
        self.now = record
            .get("seq")
            .and_then(Value::as_u64)
            .unwrap_or(u64::MAX);
        let text = |key: &str| record.get(key).and_then(Value::as_str).map(str::to_owned);
        let provider = record.get(PROVIDER_FIELD).filter(|v| !v.is_null()).cloned();
        let place = record.get("partIndex").and_then(Value::as_u64).unwrap_or(0);
        match record.get("type").and_then(Value::as_str) {
            Some("userMessage") => {
                self.close_model();
                if let Some(seq) = record.get("seq").and_then(Value::as_u64) {
                    self.user_starts.push((seq, self.messages.len()));
                }
                self.declines.user_message(self.messages.len());
                self.summaries.user_message(self.messages.len(), record);
                self.push_user_text(joined_spans(record));
            }
            Some("messageStarted") => {
                self.close_model();
                self.open_model = Some(Vec::new());
                self.open_seq = self.now;
                self.open_by = text(MODEL_FIELD);
            }
            Some("partEnd") => {
                if let Some(parts) = self.open_model.as_mut() {
                    let part = Part::Text {
                        text: text("text").unwrap_or_default(),
                        provider,
                    };
                    parts.push((place, part));
                }
            }
            Some("toolCall") => {
                let args = record
                    .get("args")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                if let (Some(parts), Some(call_id), Some(name)) =
                    (self.open_model.as_mut(), text("callId"), text("name"))
                {
                    let part = Part::ToolCall {
                        call_id,
                        name,
                        args,
                        provider,
                    };
                    parts.push((place, part));
                }
            }
            Some("messageEnded") => {
                match text("finishReason").as_deref() {
                    Some(DECLINED) => {
                        self.open_model = None;
                        let model = self.open_by.take().unwrap_or_default();
                        let has_message = self.declines.declined(&model);
                        self.auto.message_declined |= has_message;
                    }
                    Some(reason) if !ends_waiting(reason) => self.declines.cut(),
                    _ => self.declines.answered(),
                }
                self.close_model();
            }
            Some("toolResult") => self.apply_tool_result(record),
            Some("harnessNote") => {
                if text("kind").as_deref() == Some("planBegan") {
                    self.summaries.plan_began(self.messages.len());
                }
                self.push_user_text(text("text").unwrap_or_default());
            }
            Some("planAccepted") => {
                self.close_model();
                let plan_id = text("planId");
                self.summaries
                    .accepted(self.messages.len(), plan_id.as_deref());
                self.push_user_text(crate::plan::ACCEPTED_NOTE.to_owned());
            }
            Some("layer1Reask") => {
                self.declines.asked_again();
                let error = text("error").unwrap_or_default();
                self.push_user_text(harness_note(&error));
            }
            Some("taskState") => {
                let state = record
                    .get("state")
                    .cloned()
                    .and_then(|v| serde_json::from_value::<TaskRunState>(v).ok());
                if let (Some(task_id), Some(state)) = (text("taskId"), state) {
                    self.last_task = Some(TaskMark { task_id, state });
                }
            }
            _ => self.apply_to_summaries(record),
        }
    }

    /// The records that only the summaries read (b5 SU).
    fn apply_to_summaries(&mut self, record: &Map<String, Value>) {
        let text = |key: &str| record.get(key).and_then(Value::as_str).map(str::to_owned);
        match record.get("type").and_then(Value::as_str) {
            Some("planProposed") => self.summaries.proposed(text("planId"), text("text")),
            Some("taskFinished" | "taskDiscarded") => self.summaries.task_over(),
            Some("modelChanged") => self.summaries.model_changed(),
            Some("summaryStarted") => self.summaries.started(),
            Some("summaryFailed") => {
                let is = |key: &str| record.get(key).and_then(Value::as_bool) == Some(true);
                if is(CUT_OFF_FIELD) {
                    self.summaries.cut_off();
                } else {
                    self.summaries.failed(is("declined"), is(CALLED_TOOL_FIELD));
                }
            }
            Some("historySummarised") => {
                let up_to = record.get("upToSeq").and_then(Value::as_u64).unwrap_or(0);
                let cut = self.seqs.partition_point(|seq| *seq < up_to);
                if cut > 0 {
                    let is_in_plan = self.tail.is_plan_told;
                    self.summaries
                        .made((cut, self.messages.len()), record, is_in_plan);
                }
            }
            _ => {}
        }
    }
}

/// The whole text of a stored user message.
fn joined_spans(record: &Map<String, Value>) -> String {
    let spans = record.get("spans").and_then(Value::as_array);
    spans
        .into_iter()
        .flatten()
        .filter_map(|span| span.get("text").and_then(Value::as_str))
        .collect()
}
