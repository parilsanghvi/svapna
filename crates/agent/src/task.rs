//! The task lifecycle (P2.5): start commits from svapna's records, the close and discard records, the commit message, and the close that both `finish_task` and the user's actions run.

use serde_json::{Map, Value, json};
use svapna_protocol::{
    ChatEvent, CompletionJudgeUsage, HarnessNoteKind, JudgeUsage, RoleUsage, TaskChecks,
    TaskClosedAs, TaskClosedBy, TaskFlag, TaskGate, TaskReview, TaskRunState, TaskUsage,
    WorkspaceKind, WorkspaceState,
};
use svapna_store::{ChatId, MeterRow, Store, StoreError, WorkspaceRecord};

use crate::cancel::CancelToken;
use crate::history::TaskMark;
use crate::memory::{FinishedMemory, MEMORY_FIELD, StartMemory};
use crate::summary::SUMMARY_ROLE;
use crate::workspace::{
    self, ChangedPath, SkipKind, SkippedPath, TASK_COMMIT_FIELD, TASK_START_COMMIT_FIELD,
    TakenTree, WorkspaceEnv, WorkspaceError,
};

/// The stored-only field of a `taskFinished` or `taskDiscarded` record: its `tasks.jsonl` mirror without `seq` and `lastSeq`, for repair (C7).
pub const MIRROR_FIELD: &str = "taskRecord";

/// The first system prompt version whose tasks have this package's lifecycle; older open tasks are Phase 1's (O3).
pub const FIRST_LIFECYCLE_PROMPT_VERSION: u32 = 3;

/// The first system prompt version whose `finish_task` closes store a handoff note, so repair adds none to an older close (CH3).
pub const FIRST_HANDOFF_PROMPT_VERSION: u32 = 4;

/// `tasks.jsonl`'s record of a start commit found after the task opened (O2).
pub const START_COMMIT_TYPE: &str = "startCommit";
/// `tasks.jsonl`'s mirror of `taskFinished` (C3).
pub const FINISHED_TYPE: &str = "finished";
/// `tasks.jsonl`'s mirror of `taskDiscarded` (X4).
pub const DISCARDED_TYPE: &str = "discarded";
/// `tasks.jsonl`'s record of a task ended without a close (O3, X6).
pub const ENDED_TYPE: &str = "ended";
/// `ended`'s reason for a Phase 1 task (O3).
pub const ENDED_LEGACY: &str = "legacy";
/// `ended`'s reason for a task whose chat was deleted (X6).
pub const ENDED_CHAT_DELETED: &str = "chatDeleted";

fn task_of(record: &Map<String, Value>) -> Option<&str> {
    record.get("taskId").and_then(Value::as_str)
}

fn type_of(record: &Map<String, Value>) -> Option<&str> {
    record.get("type").and_then(Value::as_str)
}

fn commit_value(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

/// The seq of the user message that opened the task (P1.4 T1): its first `requestSeq`, continued records' later ones aside (CB1).
#[must_use]
pub fn request_seq_of(tasks: &[Map<String, Value>], task_id: &str) -> Option<u64> {
    tasks
        .iter()
        .filter(|r| task_of(r) == Some(task_id))
        .filter_map(|r| r.get("requestSeq").and_then(Value::as_u64))
        .min()
}

/// As [`request_seq_of`], for the task that opened before this one.
#[must_use]
pub fn previous_request_seq(tasks: &[Map<String, Value>], task_id: &str) -> Option<u64> {
    let start = request_seq_of(tasks, task_id)?;
    let seqs = tasks.iter().filter(|r| type_of(r).is_none());
    let seqs = seqs.filter_map(|r| r.get("requestSeq").and_then(Value::as_u64));
    seqs.filter(|seq| *seq < start).max()
}

/// What memory was when the task opened (M3 PN6); `None` for a task that opened without the field, which runs with no memory (PN7).
#[must_use]
pub fn start_memory_of(tasks: &[Map<String, Value>], task_id: &str) -> Option<StartMemory> {
    let mut opened = tasks
        .iter()
        .filter(|r| task_of(r) == Some(task_id) && type_of(r).is_none());
    let field = opened.next()?.get(MEMORY_FIELD)?;
    serde_json::from_value(field.clone()).ok()
}

/// The task's latest recorded start commit (O2): `None` when none is recorded, `Some(None)` for an empty clone's.
#[must_use]
pub fn start_commit_of(tasks: &[Map<String, Value>], task_id: &str) -> Option<Option<String>> {
    tasks
        .iter()
        .filter(|r| task_of(r) == Some(task_id))
        .filter_map(|r| r.get(TASK_START_COMMIT_FIELD).map(commit_value))
        .next_back()
}

/// Whether the task has a close, discard or end record (C3, X4, O3, X6).
#[must_use]
pub fn is_ended(tasks: &[Map<String, Value>], task_id: &str) -> bool {
    tasks.iter().any(|r| {
        task_of(r) == Some(task_id)
            && matches!(
                type_of(r),
                Some(FINISHED_TYPE | DISCARDED_TYPE | ENDED_TYPE)
            )
    })
}

/// P2.2 T6: the baseline for a chat's first task, else the last closed task's commit, or its own start commit when it made none or was discarded, or a later kept commit (#304 K5).
#[must_use]
pub fn next_start_commit(tasks: &[Map<String, Value>], baseline: Option<&str>) -> Option<String> {
    let mut last: Option<Option<String>> = None;
    for record in tasks {
        match type_of(record) {
            Some(FINISHED_TYPE) => {
                let start = record.get(TASK_START_COMMIT_FIELD).and_then(commit_value);
                last = Some(
                    record
                        .get(TASK_COMMIT_FIELD)
                        .and_then(commit_value)
                        .or(start),
                );
            }
            Some(DISCARDED_TYPE) => {
                last = Some(record.get(TASK_START_COMMIT_FIELD).and_then(commit_value));
            }
            _ => {
                if let Some(base) = workspace::base_of(record) {
                    last = Some(Some(base.to_owned()));
                }
            }
        }
    }
    match last {
        Some(result) => result,
        None => baseline.map(str::to_owned),
    }
}

/// The open records of Phase 1 tasks with no end and no start commit (O3), in order.
#[must_use]
pub fn legacy_open_tasks(tasks: &[Map<String, Value>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for record in tasks {
        if type_of(record).is_some() {
            continue;
        }
        let Some(task) = task_of(record) else {
            continue;
        };
        let version = record
            .get("systemPromptVersion")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        if version < u64::from(FIRST_LIFECYCLE_PROMPT_VERSION)
            && start_commit_of(tasks, task).is_none()
            && !is_ended(tasks, task)
            && !out.iter().any(|t| t == task)
        {
            out.push(task.to_owned());
        }
    }
    out
}

/// Each of `legacy` with the seq of its last message (O3): the record before the next task's first message, or the chat's last seq for the latest.
#[must_use]
pub fn legacy_last_seqs(
    tasks: &[Map<String, Value>],
    legacy: &[String],
    chat_last: u64,
) -> Vec<(String, u64)> {
    let request_seq = |r: &Map<String, Value>| r.get("requestSeq").and_then(Value::as_u64);
    legacy
        .iter()
        .map(|task| {
            let latest = tasks
                .iter()
                .filter(|r| task_of(r) == Some(task.as_str()))
                .filter_map(request_seq)
                .max()
                .unwrap_or(0);
            let next = tasks
                .iter()
                .filter(|r| task_of(r) != Some(task.as_str()))
                .filter_map(request_seq)
                .filter(|s| *s > latest)
                .min();
            (task.clone(), next.map_or(chat_last, |n| n - 1))
        })
        .collect()
}

/// The chat's open task (O1): the task of its last `taskState`, unless that task finished, was discarded or ended; in a chat with no ready clone, a Phase 1 task is not open (O3, Q17).
#[must_use]
pub fn open_task(
    last: Option<&TaskMark>,
    tasks: &[Map<String, Value>],
    ready: bool,
) -> Option<String> {
    let mark = last?;
    if matches!(mark.state, TaskRunState::Finished | TaskRunState::Discarded)
        || is_ended(tasks, &mark.task_id)
        || (!ready && legacy_open_tasks(tasks).contains(&mark.task_id))
    {
        return None;
    }
    Some(mark.task_id.clone())
}

/// The chat's workspace when it is a ready clone (S1), else `None`.
#[must_use]
pub fn ready_clone(record: Option<&WorkspaceRecord>) -> Option<&WorkspaceRecord> {
    record.filter(|r| {
        r.kind == WorkspaceKind::Clone && r.state == WorkspaceState::Ready && r.path.is_some()
    })
}

/// The `startCommit` record (O2).
#[must_use]
pub fn start_commit_record(task_id: &str, start: Option<&str>) -> Map<String, Value> {
    to_map(json!({
        "type": START_COMMIT_TYPE,
        "taskId": task_id,
        "startCommit": start,
    }))
}

/// The `ended` record (O3, X6).
#[must_use]
pub fn ended_record(task_id: &str, at: &str, reason: &str, last_seq: u64) -> Map<String, Value> {
    to_map(json!({
        "type": ENDED_TYPE,
        "taskId": task_id,
        "at": at,
        "reason": reason,
        "lastSeq": last_seq,
    }))
}

/// O2, Q16: records the task's start commit by T6 when the chat's clone is ready and none is recorded yet; answers the start commit, if recorded. Blocking.
/// # Errors
/// A store failure.
pub fn ensure_start_commit(
    store: &Store,
    chat: &ChatId,
    task_id: &str,
) -> Result<Option<Option<String>>, StoreError> {
    let tasks = store.read_tasks(chat)?;
    if let Some(start) = start_commit_of(&tasks, task_id) {
        return Ok(Some(start));
    }
    let record = store.read_workspace(chat)?;
    let Some(ready) = ready_clone(record.as_ref()) else {
        return Ok(None);
    };
    let start = next_start_commit(&tasks, ready.start_base());
    store.append_task(chat, &start_commit_record(task_id, start.as_deref()))?;
    Ok(Some(start))
}

/// Who closes a task and how (C1, X2, X3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseKind {
    /// `agent` for `finish_task`, `user` for Mark done and Close task.
    pub by: TaskClosedBy,
    /// `done` or `abandoned`.
    pub closed_as: TaskClosedAs,
}

/// C2: the summary's first non-blank line cut to 72 characters, or the action's own title, then the whole summary; K1 strips forged trailers and adds the real ones.
#[must_use]
pub fn commit_message(kind: CloseKind, summary: Option<&str>) -> String {
    let Some(summary) = summary else {
        return match kind.closed_as {
            TaskClosedAs::Done => "Task marked done".to_owned(),
            TaskClosedAs::Abandoned => "Task closed as abandoned".to_owned(),
        };
    };
    // Q2: LF, CRLF and a lone CR each end a line, and the chosen line is trimmed before the cut.
    let text = summary.replace("\r\n", "\n").replace('\r', "\n");
    let title = text
        .lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\0'))
        .find(|l| !l.is_empty() && !workspace::is_svapna_trailer(l));
    match title {
        Some(t) => format!("{}\n\n{text}", t.chars().take(72).collect::<String>()),
        // Q1: a summary with no usable line gets the fallback title and no body.
        None => FALLBACK_TITLE.to_owned(),
    }
}

/// The title of a `finish_task` commit whose summary has no usable line (C2, Q1).
pub const FALLBACK_TITLE: &str = "Task finished";

/// `log.jsonl`'s record of a close or discard that failed with flags, which stay on the task's eventual record (C3, Q15).
pub const CLOSE_FAILED_TYPE: &str = "closeFailed";

/// Logs the flags of a failed attempt (Q15); a failure to log is a warning, as for every log record.
fn log_failed_flags(store: &Store, chat: &ChatId, task_id: &str, e: &WorkspaceError) {
    let (WorkspaceError::Damaged { flags, .. } | WorkspaceError::Timeout { flags }) = e else {
        return;
    };
    if !flags.is_empty() {
        log_flags(store, chat, task_id, flags, &e.to_string());
    }
}

fn log_flags(store: &Store, chat: &ChatId, task_id: &str, flags: &[TaskFlag], why: &str) {
    let record = to_map(json!({
        "type": CLOSE_FAILED_TYPE,
        "taskId": task_id,
        "flags": flags,
        "error": why,
    }));
    if let Err(e) = store.append_log(chat, &record) {
        tracing::warn!(chat = %chat, error = %e, "a failed close's flags could not be logged");
    }
}

/// `flags` with every flag an earlier failed attempt on the task raised (Q15), each once.
fn with_failed_flags(
    store: &Store,
    chat: &ChatId,
    task_id: &str,
    mut flags: Vec<TaskFlag>,
) -> Vec<TaskFlag> {
    let log = store.read_log(chat).unwrap_or_default();
    for record in log {
        if record.get("type").and_then(Value::as_str) != Some(CLOSE_FAILED_TYPE)
            || task_of(&record) != Some(task_id)
        {
            continue;
        }
        let earlier: Vec<TaskFlag> = record
            .get("flags")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        for flag in earlier {
            if !flags.contains(&flag) {
                flags.push(flag);
            }
        }
    }
    flags
}

/// What a close committed (K4); empty for a read-only chat (F5, X5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Committed {
    /// The task's start commit, `None` when none was recorded or the clone was empty.
    pub start: Option<String>,
    /// The task commit; `None` when nothing changed.
    pub commit: Option<String>,
    /// Its patch id (K7).
    pub patch_id: Option<String>,
    /// The changed paths.
    pub files: Vec<ChangedPath>,
    /// The paths left out (K4).
    pub skipped: Vec<SkippedPath>,
    /// K6's flags.
    pub flags: Vec<TaskFlag>,
}

/// Why a close or discard did not happen.
#[derive(Debug)]
pub enum CloseError {
    /// The workspace operation failed; the task stays open (C5, X5).
    Workspace(WorkspaceError),
    /// A store failure.
    Store(StoreError),
}

impl std::fmt::Display for CloseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Workspace(e) => e.fmt(f),
            Self::Store(e) => e.fmt(f),
        }
    }
}

impl From<WorkspaceError> for CloseError {
    fn from(e: WorkspaceError) -> Self {
        Self::Workspace(e)
    }
}

impl From<StoreError> for CloseError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// The tree of the task's work as it is now and the task's start commit; `None` for a chat that is not a ready clone (O3 gate B2, B3, T1). Blocking.
/// # Errors
/// [`CloseError::Workspace`] when the tree could not be taken or was cancelled.
pub fn take_tree(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_id: &str,
    cancel: Option<&CancelToken>,
) -> Result<Option<(Option<String>, TakenTree)>, CloseError> {
    if ready_clone(store.read_workspace(chat)?.as_ref()).is_none() {
        return Ok(None);
    }
    let Some(start) = ensure_start_commit(store, chat, task_id)? else {
        return Ok(None);
    };
    let taken = workspace::take_tree(env, store, chat, start.as_deref(), cancel).map_err(|e| {
        log_failed_flags(store, chat, task_id, &e);
        CloseError::Workspace(e)
    })?;
    // A restored config is seen once, by whichever staging restored it, so it is kept for the task's eventual record.
    if taken.flags.contains(&TaskFlag::ConfigRestored) {
        log_flags(
            store,
            chat,
            task_id,
            &[TaskFlag::ConfigRestored],
            "svapna's git config was put back before the checks",
        );
    }
    Ok(Some((start, taken)))
}

/// C1 step 1: P2.2 K1 on the task's start commit, on `taken` when the gate took the tree; no commit for a chat that is not a ready clone (F5, X5). Blocking.
/// # Errors
/// [`CloseError::Workspace`] when K1 failed or was cancelled before the branch moved (C5, C6).
pub fn commit_close(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_id: &str,
    message: &str,
    taken: Option<&TakenTree>,
    cancel: Option<&CancelToken>,
) -> Result<Committed, CloseError> {
    let none = || Committed {
        flags: with_failed_flags(store, chat, task_id, Vec::new()),
        ..Committed::default()
    };
    if ready_clone(store.read_workspace(chat)?.as_ref()).is_none() {
        return Ok(none());
    }
    let Some(start) = ensure_start_commit(store, chat, task_id)? else {
        return Ok(none());
    };
    let start_commit = start.as_deref();
    let done = match taken {
        Some(taken) => workspace::commit_taken(
            env,
            store,
            chat,
            start_commit,
            task_id,
            message,
            taken,
            cancel,
        ),
        None => workspace::commit_task(env, store, chat, start_commit, task_id, message, cancel),
    }
    .map_err(|e| {
        log_failed_flags(store, chat, task_id, &e);
        CloseError::Workspace(e)
    })?;
    Ok(Committed {
        start,
        commit: done.commit,
        patch_id: done.patch_id,
        files: done.changed,
        skipped: done.skipped,
        flags: with_failed_flags(store, chat, task_id, done.flags),
    })
}

/// What a discard put back (X4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Discarded {
    /// The task's start commit.
    pub start: Option<String>,
    /// The paths put back or removed.
    pub files: Vec<ChangedPath>,
    /// D2's flags.
    pub flags: Vec<TaskFlag>,
}

/// X4: P2.2 D1 on the task's start commit; `None` when the chat is not a ready clone. Blocking.
/// # Errors
/// [`CloseError::Workspace`] when D1 failed (D2).
pub fn discard(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_id: &str,
) -> Result<Option<Discarded>, CloseError> {
    // X5: a chat that is not a ready clone answers `readOnly` before anything reads or resets it.
    if ready_clone(store.read_workspace(chat)?.as_ref()).is_none() {
        return Ok(None);
    }
    let Some(start) = ensure_start_commit(store, chat, task_id)? else {
        return Ok(None);
    };
    let done = workspace::discard_task(env, store, chat, start.as_deref(), None).map_err(|e| {
        log_failed_flags(store, chat, task_id, &e);
        CloseError::Workspace(e)
    })?;
    Ok(Some(Discarded {
        start,
        files: done.changed,
        flags: with_failed_flags(store, chat, task_id, done.flags),
    }))
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The agent's meter role.
pub const AGENT_ROLE: &str = "wake";

/// The most files `taskFinished` lists (UI-2 FL1).
const FILES_SHOWN: usize = 100;

/// One role's calls and the counts that are known (A3 U2, UI-2 US2).
#[derive(Default)]
struct Counted {
    calls: u64,
    unknown: u64,
    input: Option<u64>,
    cached: Option<u64>,
    output: Option<u64>,
}

impl Counted {
    fn add(&mut self, row: &MeterRow) {
        self.calls += row.calls;
        let counts = [row.input_tokens, row.cached_input_tokens, row.output_tokens];
        if counts.contains(&None) {
            self.unknown += row.calls;
        }
        for (sum, count) in [&mut self.input, &mut self.cached, &mut self.output]
            .into_iter()
            .zip(counts)
        {
            if let Some(count) = count {
                *sum = Some(sum.unwrap_or(0) + count);
            }
        }
    }

    /// A sum: 0 with no calls, null when no call's count is known.
    fn sum(&self, count: Option<u64>) -> Option<u64> {
        if self.calls == 0 { Some(0) } else { count }
    }

    fn unknown_calls(&self) -> Option<u64> {
        (self.unknown > 0).then_some(self.unknown)
    }
}

/// A3 U2: the task's usage from its meter rows by role, each sum over the counts that are known (UI-2 US2); `escalations` counts its `judgeCall` records marked `strongReason: notSure`. `None` when the rows can't be read. Blocking.
#[must_use]
pub fn task_usage(store: &Store, chat: &ChatId, task_id: &str) -> Option<TaskUsage> {
    let rows = store.meter_rows().ok()?;
    let mut agent = Counted::default();
    let mut judge = Counted::default();
    let mut completion = Counted::default();
    for row in rows.iter().filter(|r| r.owner == task_id) {
        match row.role.as_str() {
            AGENT_ROLE | SUMMARY_ROLE => agent.add(row),
            "judgeLight" | "judgeStrong" => judge.add(row),
            "completionJudge" => completion.add(row),
            _ => {}
        }
    }
    let escalations = store.read_log(chat).map_or(0, |log| {
        let marked = log.iter().filter(|r| {
            r.get("type").and_then(Value::as_str) == Some("judgeCall")
                && r.get("taskId").and_then(Value::as_str) == Some(task_id)
                && r.get("strongReason").and_then(Value::as_str) == Some("notSure")
        });
        u64::try_from(marked.count()).unwrap_or(u64::MAX)
    });
    Some(TaskUsage {
        agent: RoleUsage {
            calls: agent.calls,
            input_tokens: agent.sum(agent.input),
            cached_input_tokens: agent.sum(agent.cached),
            output_tokens: agent.sum(agent.output),
            unknown_calls: agent.unknown_calls(),
        },
        judge: JudgeUsage {
            calls: judge.calls,
            input_tokens: judge.sum(judge.input),
            cached_input_tokens: judge.sum(judge.cached),
            output_tokens: judge.sum(judge.output),
            unknown_calls: judge.unknown_calls(),
            escalations,
        },
        completion_judge: CompletionJudgeUsage {
            calls: completion.calls,
            input_tokens: completion.sum(completion.input),
            cached_input_tokens: completion.sum(completion.cached),
            output_tokens: completion.sum(completion.output),
            unknown_calls: completion.unknown_calls(),
        },
    })
}

/// How many left-out nested repositories a finished task names (pol3 CE3).
const NESTED_SHOWN: usize = 5;

/// C1 step 2's event, with the checks' results when any ran (O3 P1), the review when it has a commit (O6 D1) and the memories the task declared (M3 DV1).
#[must_use]
pub fn finished_event(
    task_id: &str,
    kind: CloseKind,
    done: &Committed,
    gate: Option<TaskGate>,
    usage: Option<TaskUsage>,
    review: Option<TaskReview>,
    memory: Option<&FinishedMemory>,
) -> ChatEvent {
    let (memories, more) = memory.map_or_default(FinishedMemory::named);
    let nested: Vec<String> = done
        .skipped
        .iter()
        .filter(|s| s.reason == SkipKind::NestedRepo)
        .map(|s| s.path.clone())
        .collect();
    ChatEvent::TaskFinished {
        task_id: task_id.to_owned(),
        by: kind.by,
        closed_as: kind.closed_as,
        commit: done.commit.clone(),
        files_changed: count(done.files.len()),
        files: (!done.files.is_empty()).then(|| {
            done.files
                .iter()
                .take(FILES_SHOWN)
                .map(crate::gate::change_wire)
                .collect()
        }),
        files_more: (done.files.len() > FILES_SHOWN).then(|| count(done.files.len() - FILES_SHOWN)),
        checks: if gate.is_some() {
            TaskChecks::Ran
        } else {
            TaskChecks::NoneRan
        },
        gate,
        nested_left_out: (!nested.is_empty())
            .then(|| nested.iter().take(NESTED_SHOWN).cloned().collect()),
        nested_left_out_more: (nested.len() > NESTED_SHOWN)
            .then(|| count(nested.len() - NESTED_SHOWN)),
        flags: done.flags.clone(),
        usage,
        review,
        memories: (!memories.is_empty()).then_some(memories),
        memories_more: (more > 0).then(|| count(more)),
    }
}

/// C3's mirror record with O3 D5's `gate` and M3 RC2's `memory`, without `seq` and `lastSeq`, which come from the stored `taskFinished`.
#[must_use]
pub fn finished_mirror(
    task_id: &str,
    at: &str,
    kind: CloseKind,
    summary: Option<&str>,
    done: &Committed,
    gate: &Value,
    memory: Option<&FinishedMemory>,
) -> Map<String, Value> {
    let mut record = to_map(json!({
        "type": FINISHED_TYPE,
        "taskId": task_id,
        "at": at,
        "by": kind.by,
        "closedAs": kind.closed_as,
        "startCommit": done.start,
        "commit": done.commit,
        "patchId": done.patch_id,
        "files": done.files,
        "skipped": done.skipped,
        "flags": done.flags,
        "gate": gate,
    }));
    if let Some(summary) = summary {
        record.insert("summary".to_owned(), Value::from(summary));
    }
    if let Some(memory) = memory {
        record.insert(MEMORY_FIELD.to_owned(), json!(memory));
    }
    record
}

/// X4's event.
#[must_use]
pub fn discarded_event(task_id: &str, done: &Discarded, usage: Option<TaskUsage>) -> ChatEvent {
    ChatEvent::TaskDiscarded {
        task_id: task_id.to_owned(),
        files_discarded: count(done.files.len()),
        flags: done.flags.clone(),
        usage,
    }
}

/// X4's mirror record, without `seq` and `lastSeq`.
#[must_use]
pub fn discarded_mirror(task_id: &str, at: &str, done: &Discarded) -> Map<String, Value> {
    to_map(json!({
        "type": DISCARDED_TYPE,
        "taskId": task_id,
        "at": at,
        "by": TaskClosedBy::User,
        "startCommit": done.start,
        "files": done.files,
        "flags": done.flags,
    }))
}

/// Q7: the note the model gets once the user's close or discard completes, stored right after its terminal `taskState`; the same fixed text whatever the close committed.
#[must_use]
pub fn user_action_note(task_id: &str, state: TaskRunState) -> ChatEvent {
    let (text, kind) = if state == TaskRunState::Discarded {
        (crate::history::DISCARDED_NOTE, HarnessNoteKind::Discarded)
    } else {
        (crate::history::CLOSED_NOTE, HarnessNoteKind::Closed)
    };
    ChatEvent::HarnessNote {
        task_id: task_id.to_owned(),
        text: text.to_owned(),
        kind: Some(kind),
    }
}

/// CH1: the note the model gets after a `finish_task` close, from the close's `files` as its mirror records them.
#[must_use]
pub fn handoff_note(task_id: &str, files: &Value) -> ChatEvent {
    let paths = files
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(|f| {
            let path = f.get("path").and_then(Value::as_str)?;
            let deleted = f.get("status").and_then(Value::as_str) == Some("deleted");
            Some((path, deleted))
        });
    ChatEvent::HarnessNote {
        task_id: task_id.to_owned(),
        text: crate::history::handoff_note(paths),
        kind: Some(HarnessNoteKind::Handoff),
    }
}

/// Whether the task opened with a prompt version that stores the handoff note (CH3).
#[must_use]
pub fn has_handoff(tasks: &[Map<String, Value>], task_id: &str) -> bool {
    tasks
        .iter()
        .filter(|r| task_of(r) == Some(task_id) && type_of(r).is_none())
        .find_map(|r| r.get("systemPromptVersion").and_then(Value::as_u64))
        .is_some_and(|v| v >= u64::from(FIRST_HANDOFF_PROMPT_VERSION))
}

/// The `files` of the task's `finished` mirror for the commit point at `seq` (CH3).
#[must_use]
pub fn mirror_files(tasks: &[Map<String, Value>], task_id: &str, seq: u64) -> Option<Value> {
    tasks
        .iter()
        .find(|r| {
            task_of(r) == Some(task_id)
                && type_of(r) == Some(FINISHED_TYPE)
                && r.get("seq").and_then(Value::as_u64) == Some(seq)
        })
        .and_then(|r| r.get("files").cloned())
}

/// The mirror with the commit point's `seq` as its `seq` and `lastSeq` (C3, X4).
#[must_use]
pub fn mirror_with_seq(mut mirror: Map<String, Value>, seq: u64) -> Map<String, Value> {
    mirror.insert("seq".to_owned(), Value::from(seq));
    mirror.insert("lastSeq".to_owned(), Value::from(seq));
    mirror
}

/// Whether `tasks.jsonl` already holds the mirror of the commit point at `seq` (C7).
#[must_use]
pub fn has_mirror(tasks: &[Map<String, Value>], task_id: &str, seq: u64) -> bool {
    tasks.iter().any(|r| {
        task_of(r) == Some(task_id)
            && matches!(type_of(r), Some(FINISHED_TYPE | DISCARDED_TYPE))
            && r.get("seq").and_then(Value::as_u64) == Some(seq)
    })
}

fn to_map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}
