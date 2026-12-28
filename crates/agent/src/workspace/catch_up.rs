//! The private copy taking in what changed in the user's folder, between two tasks, and moving a chat to another branch (catch-up W, B, M, T, R, K, F).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use svapna_protocol::{
    BranchAt, CatchUpSkipReason, CatchUpTotals, ChatEvent, ChatMove, HarnessNoteKind, LeftOut,
    ReadOnlyReason,
};
use svapna_store::{ChatId, GitIdentity, Store, StoreError, WorkspaceRecord};

use super::apply::{Asker, Problem, checkout_problem};
use super::branch::{self, ChatBranch, branch_at};
use super::bring::{
    BROUGHT_TYPE, BringError, checkout_lock, ids_of, latest_base, now_text, strings_of, type_of,
    waiting,
};
use super::catch_look::{self, End, Folder, Looked, SUBMODULES, files_in, go_on};
use super::checks::TreeFile;
use super::choose::{TreeEntry, tree_with};
use super::commit::{ChangedPaths, InClone, clear_dead_locks};
use super::fsops::{exists, under};
use super::git::{Call, WRITE_TIMEOUT, beside};
use super::guard::restore_owned;
use super::{ChangeStatus, WorkspaceEnv, WorkspaceError, keep};
use crate::cancel::CancelToken;
use crate::history::{CaughtUpNote, caught_up_note, folder_branch_note};
use crate::records::record_body;

/// `tasks.jsonl`'s record of a take about to move the copy (R1).
pub const TAKING_TYPE: &str = "catchUpStarted";
/// `tasks.jsonl`'s record of a finished take (K1), and its event.
pub const CAUGHT_UP_TYPE: &str = "caughtUp";
/// The record and event of a take that didn't happen (F1).
pub const SKIPPED_TYPE: &str = "catchUpSkipped";
/// The record and event of a folder on another branch (B3).
pub const FOLDER_BRANCH_TYPE: &str = "folderBranch";
/// The record and event of a chat moved to another branch (M3).
pub const MOVED_TYPE: &str = "chatMoved";

/// Holds the new commit until the chat's branch does (R1).
const TAKEN_REF: &str = "refs/svapna/caught-up";
/// The record field naming the new commit.
const BASE_FIELD: &str = "base";
const COMMIT_FIELD: &str = "commit";

/// A note's stored-only fields: the commit it tells of, how many task records there were, and the folder's place (N, B4).
pub(crate) const NOTE_FIELDS: [&str; 3] = [NOTE_BASE, NOTE_AFTER, NOTE_FOLDER];
const NOTE_BASE: &str = "base";
const NOTE_AFTER: &str = "after";
const NOTE_FOLDER: &str = "folder";

/// How many paths each list of a record holds (K1).
const LISTED: usize = 500;
/// How many left-out paths a record holds (K1).
const LEFT_OUT_LISTED: usize = 50;

/// What one catch-up may take (W2, L11).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// For the look and the take, up to R1's step 4.
    pub time: Duration,
    /// Paths to look at.
    pub files: usize,
    /// Bytes to read.
    pub bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(30),
            files: 20_000,
            bytes: 200 * 1024 * 1024,
        }
    }
}

/// Stores one harness note with its stored-only fields and sends it.
pub type StoreNote<'a> = dyn FnMut(ChatEvent, Map<String, Value>) -> Result<(), StoreError> + 'a;

/// One catch-up, before a message opens a task (W1).
pub struct Request<'a> {
    /// The workspace's environment.
    pub env: &'a WorkspaceEnv,
    /// The store.
    pub store: &'a Store,
    /// The chat, claimed by the caller.
    pub chat: &'a ChatId,
    /// The task about to open; the notes carry its id.
    pub task_id: &'a str,
    /// The chat's Stop.
    pub cancel: Option<&'a CancelToken>,
    /// Its limits.
    pub limits: Limits,
}

/// What a catch-up came to; its records are stored, its events are still to store and send.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatchUp {
    /// The events, in order.
    pub events: Vec<ChatEvent>,
    /// The branch the folder was seen on.
    pub folder: Option<BranchAt>,
    /// A Stop ended it; the task isn't opened (R2).
    pub stopped: bool,
}

/// Why nothing was taken in (F1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Skip {
    pub(super) reason: CatchUpSkipReason,
    pub(super) detail: Option<String>,
    pub(super) paths: Vec<String>,
}

impl Skip {
    pub(super) fn of(reason: CatchUpSkipReason) -> Self {
        Self {
            reason,
            detail: None,
            paths: Vec::new(),
        }
    }

    fn not_ready(detail: &str) -> Self {
        Self {
            detail: Some(detail.to_owned()),
            ..Self::of(CatchUpSkipReason::CheckoutNotReady)
        }
    }
}

impl From<Problem> for Skip {
    fn from(problem: Problem) -> Self {
        if problem.reason == Some(ReadOnlyReason::Submodules) {
            return Self {
                detail: Some(SUBMODULES.to_owned()),
                ..Self::of(CatchUpSkipReason::UnsupportedChange)
            };
        }
        Self::not_ready(problem.detail)
    }
}

/// Whether a stored message of this type is one of the catch-up's events.
pub(super) fn is_event(record_type: &str) -> bool {
    matches!(
        record_type,
        CAUGHT_UP_TYPE | SKIPPED_TYPE | FOLDER_BRANCH_TYPE | MOVED_TYPE
    )
}

fn event_of(record: &Map<String, Value>) -> Option<ChatEvent> {
    let mut record = record.clone();
    record.remove(BASE_FIELD);
    crate::records::event_of_record_owned(record)
}

/// The event of the last of the catch-up's records, the only one a crash can have kept out (R3).
pub(super) fn last_event(tasks: &[Map<String, Value>]) -> Option<ChatEvent> {
    tasks
        .iter()
        .rfind(|r| type_of(r).is_some_and(is_event))
        .and_then(event_of)
}

/// The name a note gives a place.
fn name_of(at: &BranchAt) -> String {
    match (&at.branch, &at.head_commit) {
        (Some(branch), _) => branch.clone(),
        (None, Some(commit)) => format!("commit {}", commit.get(..7).unwrap_or(commit)),
        (None, None) => "no branch".to_owned(),
    }
}

/// An RFC 3339 time as the note gives it: date and minute in the PC's time zone.
fn minute_of(at: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let local =
        svapna_store::parse_rfc3339(at).and_then(|at| svapna_winsys::clock::local_time(at).ok());
    let Some(t) = local else {
        return at.to_owned();
    };
    let month = MONTHS
        .get(usize::from(t.month.saturating_sub(1)))
        .copied()
        .unwrap_or_default();
    format!(
        "{} {month} {}, {:02}:{:02}",
        t.day, t.year, t.hour, t.minute
    )
}

/// The chat's records as one catch-up reads them.
struct Chat<'a> {
    tasks: Vec<Map<String, Value>>,
    record: &'a WorkspaceRecord,
    branch: ChatBranch,
    /// What svapna last saw in the folder.
    base: Option<String>,
    /// The place stored with it, and since when the copy is so.
    seen: BranchAt,
    since: String,
    waits: bool,
}

impl<'a> Chat<'a> {
    fn read(store: &Store, chat: &ChatId, record: &'a WorkspaceRecord) -> Result<Self, StoreError> {
        let tasks = store.read_tasks(chat)?;
        let branch = ChatBranch::of(&tasks, record);
        let (_, waiting) = waiting(&tasks, record.start_base());
        let (base, from) = latest_base(&tasks, record.start_base());
        let first = BranchAt {
            branch: record.source_branch.clone(),
            head_commit: record.base_commit.clone(),
        };
        let seen = from.map(branch_at).map_or_else(
            || first.clone(),
            |at| BranchAt {
                head_commit: at.head_commit.or_else(|| first.head_commit.clone()),
                branch: at.branch,
            },
        );
        let since = from
            .and_then(|r| r.get("at").and_then(Value::as_str))
            .map_or_else(|| record.created_at.clone(), str::to_owned);
        Ok(Self {
            waits: !waiting.is_empty(),
            tasks,
            record,
            branch,
            base,
            seen,
            since,
        })
    }

    /// The chat's move since the last catch-up; `None` when it is back where it was (K1).
    fn moved(&self) -> Option<ChatMove> {
        let last = self
            .tasks
            .iter()
            .rposition(|r| type_of(r) == Some(CAUGHT_UP_TYPE))
            .map_or(0, |i| i + 1);
        let (before, after) = self.tasks.split_at(last);
        after.iter().find(|r| type_of(r) == Some(MOVED_TYPE))?;
        let from = ChatBranch::of(before, self.record);
        (!from.is(&self.branch.at)).then(|| ChatMove {
            from: from.at,
            to: self.branch.at.clone(),
        })
    }

    /// The commit the next task would start from.
    fn start(&self) -> Option<String> {
        crate::task::next_start_commit(&self.tasks, self.record.start_base())
    }

    /// Whether any record of `types` came after the first `after` ones.
    fn since(&self, after: usize, types: &[&str]) -> bool {
        let later = self.tasks.iter().skip(after);
        later.filter_map(type_of).any(|t| types.contains(&t))
    }
}

/// The stored notes a catch-up asks about.
#[derive(Default)]
struct Notes {
    /// The commits a note told of.
    bases: Vec<String>,
    /// How many task records there were at the last `caughtUp` note.
    last_caught_up: Option<usize>,
    /// The same for the last `folderBranch` note, and the place it named.
    last_branch: Option<(usize, BranchAt)>,
}

impl Notes {
    fn read(store: &Store, chat: &ChatId) -> Result<Self, StoreError> {
        let mut notes = Self::default();
        store.scan_messages(chat, |record| {
            if type_of(&record) == Some("harnessNote") {
                notes.add(&record);
            }
            std::ops::ControlFlow::Continue(())
        })?;
        Ok(notes)
    }

    fn add(&mut self, record: &Map<String, Value>) {
        let after = record
            .get(NOTE_AFTER)
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or_default();
        match record.get("kind").and_then(Value::as_str) {
            Some("caughtUp") => {
                self.last_caught_up = Some(after);
                let base = record.get(NOTE_BASE).and_then(Value::as_str);
                self.bases.extend(base.map(str::to_owned));
            }
            Some("folderBranch") => {
                let at = record
                    .get(NOTE_FOLDER)
                    .and_then(|v| serde_json::from_value(v.clone()).ok());
                self.last_branch = at.map(|at| (after, at));
            }
            _ => {}
        }
    }
}

fn note_event(task_id: &str, text: String, kind: HarnessNoteKind) -> ChatEvent {
    ChatEvent::HarnessNote {
        task_id: task_id.to_owned(),
        text,
        kind: Some(kind),
    }
}

fn fields(pairs: Value) -> Map<String, Value> {
    match pairs {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// Whether held work can go in now (B6): the last hold was for the branch, and the folder is on the chat's branch and ready. Blocking.
/// # Errors
/// A copy or store failure.
pub fn held_can_go(env: &WorkspaceEnv, store: &Store, chat: &ChatId) -> Result<bool, BringError> {
    let record = store.read_workspace(chat)?;
    let Some(ready) = crate::task::ready_clone(record.as_ref()) else {
        return Ok(false);
    };
    let Some(checkout) = ready.checkout.clone().map(PathBuf::from) else {
        return Ok(false);
    };
    let read = Chat::read(store, chat, ready)?;
    if !read.waits || !branch::work_held(&read.tasks) {
        return Ok(false);
    }
    let op = InClone::open(env, store, chat)?;
    let lock = checkout_lock(&checkout);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if checkout_problem(&op, &checkout).is_err() {
        return Ok(false);
    }
    let folder = branch::read(&op.git, &checkout).ok().flatten();
    Ok(folder.is_some_and(|folder| read.branch.is(&folder)))
}

/// The branch the chat belongs to (B1); `None` for one without a ready copy. Blocking.
/// # Errors
/// A store failure.
pub fn chat_branch(store: &Store, chat: &ChatId) -> Result<Option<BranchAt>, StoreError> {
    let record = store.read_workspace(chat)?;
    let Some(ready) = crate::task::ready_clone(record.as_ref()) else {
        return Ok(None);
    };
    Ok(Some(ChatBranch::of(&store.read_tasks(chat)?, ready).at))
}

/// Takes in what changed in the folder, or stores why not (W3 without B6); the notes are stored through `note`. Blocking.
/// # Errors
/// A copy that can't be trusted, or a record or note that could not be stored; then the message is refused and the next one repairs (R2).
pub fn catch_up(req: &Request<'_>, note: &mut StoreNote<'_>) -> Result<CatchUp, BringError> {
    super::timed(
        req.chat,
        "catch_up",
        || catch_up_inner(req, note),
        |result| if result.is_ok() { "ok" } else { "error" },
    )
}

fn catch_up_inner(req: &Request<'_>, note: &mut StoreNote<'_>) -> Result<CatchUp, BringError> {
    let deadline = Instant::now() + req.limits.time;
    let record = req.store.read_workspace(req.chat)?;
    let Some(ready) = crate::task::ready_clone(record.as_ref()) else {
        return Ok(CatchUp::default());
    };
    let Some(checkout) = ready.checkout.clone().map(PathBuf::from) else {
        return Ok(CatchUp::default());
    };
    let chat = Chat::read(req.store, req.chat, ready)?;
    let mut op = InClone::open(req.env, req.store, req.chat)?;
    op.cancel = req.cancel;
    op.deadline = deadline;
    let mut attempt = Attempt {
        req,
        chat,
        checkout: &checkout,
        op,
        folder: None,
        note,
        left_behind: false,
    };
    let ended = match attempt.run() {
        Err(Ended::End(End::Moved)) => attempt.run(),
        other => other,
    };
    attempt.end(ended)
}

/// How an attempt ended without taking anything.
enum Ended {
    End(End),
    Refused(BringError),
}

impl From<End> for Ended {
    fn from(end: End) -> Self {
        Self::End(end)
    }
}

impl From<Skip> for Ended {
    fn from(skip: Skip) -> Self {
        Self::End(End::Skip(skip))
    }
}

impl From<WorkspaceError> for Ended {
    fn from(e: WorkspaceError) -> Self {
        Self::End(e.into())
    }
}

impl From<StoreError> for Ended {
    fn from(e: StoreError) -> Self {
        Self::Refused(e.into())
    }
}

/// One pass of W3.
struct Attempt<'a, 'n, 'r> {
    req: &'a Request<'a>,
    chat: Chat<'a>,
    checkout: &'a Path,
    op: InClone<'a>,
    folder: Option<BranchAt>,
    note: &'n mut StoreNote<'r>,
    /// A start record that failed is still in the file, so a skip must close it (issue 340 FS4).
    left_behind: bool,
}

impl Attempt<'_, '_, '_> {
    fn run(&mut self) -> Result<Vec<ChatEvent>, Ended> {
        let checkout = self.checkout;
        let lock = checkout_lock(checkout);
        let guard = self.wait_for(&lock)?;
        let asker = Asker::of(&self.op, true);
        let (files, checked) = beside(|| self.base_files(), || asker.problem(checkout));
        let files = files?;
        let info = match checked {
            Ok(info) => info,
            Err(problem) => {
                go_on(&self.op)?;
                return Err(Skip::from(problem).into());
            }
        };
        let Ok(Some(folder)) = branch::read_or(&self.op.git, &info) else {
            return Err(Skip::not_ready("git couldn't say which branch it is on").into());
        };
        go_on(&self.op)?;
        self.folder = Some(folder.clone());
        if !self.chat.branch.is(&folder) {
            let gone = self.chat.branch.is_gone(&self.op.git, checkout);
            drop(guard);
            return self.elsewhere(&folder, gone.unwrap_or(false));
        }
        let view = Folder {
            op: &self.op,
            info: &info,
            at: &folder,
            base: &files,
            limits: &self.req.limits,
        };
        if self.chat.waits {
            let seen = match view.look(false) {
                Ok(seen) => seen,
                Err(End::Moved) => return Err(End::Moved.into()),
                Err(End::Failed(WorkspaceError::Cancelled)) => {
                    return Err(WorkspaceError::Cancelled.into());
                }
                Err(e) => {
                    tracing::info!(chat = %self.req.chat, end = ?e, "the folder could not be compared while finished work waits");
                    return Ok(Vec::new());
                }
            };
            drop(guard);
            self.adopt_exclude(&seen)?;
            if seen.is_empty() {
                return Ok(Vec::new());
            }
            return Err(Skip::of(CatchUpSkipReason::Waiting).into());
        }
        let mut looked = view.look(true)?;
        drop(guard);
        #[cfg(feature = "test-support")]
        crate::seams::catch_up(&crate::seams::CatchUpStep::Looked);
        self.adopt_exclude(&looked)?;
        if looked.is_empty() {
            self.tell_move()?;
            return Ok(Vec::new());
        }
        if let Some(path) = catch_look::in_the_way(&self.op, &looked)? {
            return Err(Skip {
                paths: vec![path],
                ..Skip::of(CatchUpSkipReason::InTheWay)
            }
            .into());
        }
        Folder {
            op: &self.op,
            info: &info,
            at: &folder,
            base: &files,
            limits: &self.req.limits,
        }
        .store(&mut looked)?;
        if branch::read(&self.op.git, checkout).ok().flatten().as_ref() != Some(&folder) {
            return Err(End::Moved.into());
        }
        go_on(&self.op)?;
        self.take(&looked, &info.identity)
    }

    /// Guards the copy, then lists the files of what svapna last saw in the folder.
    fn base_files(&mut self) -> Result<HashMap<String, TreeFile>, WorkspaceError> {
        let base = self.chat.base.as_deref();
        self.op.guard(&base.into_iter().collect::<Vec<_>>())?;
        let files = files_in(&self.op, base)?;
        Ok(files.into_iter().map(|f| (f.path.clone(), f)).collect())
    }

    /// The folder's lock, waited for no longer than the look may take (P2.8 Q3).
    fn wait_for<'l>(&self, lock: &'l std::sync::Mutex<()>) -> Result<MutexGuard<'l, ()>, End> {
        loop {
            match lock.try_lock() {
                Ok(guard) => return Ok(guard),
                Err(TryLockError::Poisoned(guard)) => return Ok(guard.into_inner()),
                Err(TryLockError::WouldBlock) => {}
            }
            go_on(&self.op)?;
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// B3 and B4: the record and event once per move, and the note for the first task there.
    fn elsewhere(&mut self, folder: &BranchAt, gone: bool) -> Result<Vec<ChatEvent>, Ended> {
        let mut events = Vec::new();
        if !branch::already_told(&self.chat.tasks, folder) {
            let event = ChatEvent::FolderBranch {
                branch: folder.branch.clone(),
                head_commit: folder.head_commit.clone(),
                at: now_text(self.req.store),
                chat_branch: self.chat.branch.at.clone(),
                chat_branch_gone: gone,
            };
            self.req
                .store
                .append_task(self.req.chat, &record_body(&event, Map::new()))?;
            events.push(event);
        }
        let notes = Notes::read(self.req.store, self.req.chat)?;
        let told = notes.last_branch.is_some_and(|(after, at)| {
            branch::same(&at, folder)
                && !self
                    .chat
                    .since(after, &[CAUGHT_UP_TYPE, BROUGHT_TYPE, MOVED_TYPE])
        });
        if !told {
            let moved_as_is = self.chat.moved().is_some() && self.untold_move()?.is_none();
            let copy = name_of(if moved_as_is {
                &self.chat.branch.at
            } else {
                &self.chat.seen
            });
            let text = folder_branch_note(&name_of(folder), &copy, &minute_of(&self.chat.since));
            let marks = fields(json!({
                (NOTE_AFTER): self.chat.tasks.len() + events.len(),
                (NOTE_FOLDER): folder,
            }));
            let event = note_event(self.req.task_id, text, HarnessNoteKind::FolderBranch);
            (self.note)(event, marks)?;
        }
        Ok(events)
    }

    /// T5: the copy's exclude rules as the folder's are now.
    fn adopt_exclude(&mut self, looked: &Looked) -> Result<(), Ended> {
        if self.op.record.exclude.as_deref().unwrap_or_default() == looked.exclude {
            return Ok(());
        }
        let mut record = self.op.record.clone();
        record.exclude = Some(looked.exclude.clone());
        self.req.store.write_workspace(self.req.chat, &record)?;
        self.op.record = record;
        let Some(config) = self.op.record.clone_config.clone() else {
            return Err(WorkspaceError::NoClone.into());
        };
        restore_owned(&self.op.root, &config, &looked.exclude)
            .map_err(|e| super::commit::io_error(&e))?;
        Ok(())
    }

    /// The names of the old and new branch, when no note told of the move yet (M4).
    fn untold_move(&self) -> Result<Option<(String, String)>, StoreError> {
        let Some(moved) = self.chat.moved() else {
            return Ok(None);
        };
        let notes = Notes::read(self.req.store, self.req.chat)?;
        let told = notes
            .last_caught_up
            .is_some_and(|after| !self.chat.since(after, &[MOVED_TYPE]));
        Ok((!told).then(|| (name_of(&moved.from), name_of(&moved.to))))
    }

    /// M4: a move with nothing to take in has a note of its own.
    fn tell_move(&mut self) -> Result<(), Ended> {
        let Some(moved) = self.untold_move()? else {
            return Ok(());
        };
        let text = caught_up_note(&CaughtUpNote {
            moved: Some(moved),
            ..CaughtUpNote::default()
        });
        let marks = fields(json!({ (NOTE_AFTER): self.chat.tasks.len() }));
        let event = note_event(self.req.task_id, text, HarnessNoteKind::CaughtUp);
        Ok((self.note)(event, marks)?)
    }

    /// R1 from its second step: the commit, its ref, the record, then the rest.
    fn take(&mut self, looked: &Looked, identity: &GitIdentity) -> Result<Vec<ChatEvent>, Ended> {
        let start = self.chat.start();
        let commit = self.commit(looked, identity, start.as_deref())?;
        #[cfg(feature = "test-support")]
        crate::seams::catch_up(&crate::seams::CatchUpStep::Committed);
        go_on(&self.op)?;
        let left_out: Vec<&LeftOut> = looked.left_out.iter().take(LEFT_OUT_LISTED).collect();
        let started = fields(json!({
            "type": TAKING_TYPE,
            (BASE_FIELD): self.chat.base,
            (COMMIT_FIELD): commit,
            "branch": looked.folder.branch,
            "headCommit": looked.folder.head_commit,
            "at": now_text(self.req.store),
            "taskId": self.req.task_id,
            "leftOut": left_out,
            "leftOutCount": looked.left_out.len(),
            "moved": self.chat.moved(),
        }));
        if let Err(e) = self.req.store.append_task_flushed(self.req.chat, &started) {
            keep::drop_ref(&self.op, TAKEN_REF);
            self.left_behind = matches!(e, StoreError::LeftBehind { .. });
            return Err(End::Failed(WorkspaceError::Io(e.to_string())).into());
        }
        #[cfg(feature = "test-support")]
        crate::seams::catch_up(&crate::seams::CatchUpStep::Started);
        let moved = self.untold_move()?;
        let finish = Finish {
            store: self.req.store,
            chat: &self.chat,
            started: &started,
            moved,
            told: false,
            again: false,
        };
        finish.run(&mut self.op, self.note).map_err(Ended::Refused)
    }

    /// T3, T4: the commit on the next task's start, held by svapna's ref.
    fn commit(
        &self,
        looked: &Looked,
        identity: &GitIdentity,
        start: Option<&str>,
    ) -> Result<String, WorkspaceError> {
        let op = &self.op;
        let base = self.chat.base.as_deref();
        if start != base && op.tree_of(start)? != op.tree_of(base)? {
            return Err(WorkspaceError::Git(
                "the next task would not start from what the folder was compared with".to_owned(),
            ));
        }
        let gone = looked.gone.iter().map(|path| (path.as_str(), None));
        let put = looked
            .put
            .iter()
            .map(|p| (p.path.as_str(), Some((p.mode.as_str(), p.id.as_str()))));
        let entries: Vec<TreeEntry<'_>> = gone.chain(put).collect();
        let tree = tree_with(op, base, &entries)?;
        let message = format!(
            "svapna caught up\n\nsvapna-caught-up: true\nsvapna-chat: {}\n",
            op.chat.as_str()
        );
        let made = op.write_commit(&tree, start, &message, identity)?;
        op.must(
            op.at(),
            Call::new(["update-ref", "--no-deref", TAKEN_REF, &made]),
            "the new commit could not be held",
        )?;
        Ok(made)
    }

    /// The outcome of the last attempt, its skip stored (F).
    fn end(mut self, ended: Result<Vec<ChatEvent>, Ended>) -> Result<CatchUp, BringError> {
        let skip = match ended {
            Ok(events) => {
                return Ok(CatchUp {
                    events,
                    folder: self.folder,
                    stopped: self.req.cancel.is_some_and(CancelToken::is_cancelled),
                });
            }
            Err(Ended::Refused(e)) => return Err(e),
            Err(Ended::End(End::Skip(skip))) => skip,
            Err(Ended::End(End::Moved)) => Skip::of(CatchUpSkipReason::Changing),
            Err(Ended::End(End::Failed(WorkspaceError::Cancelled))) => {
                self.drop_stray_ref();
                return Ok(CatchUp {
                    folder: self.folder,
                    stopped: true,
                    ..CatchUp::default()
                });
            }
            Err(Ended::End(End::Failed(e @ WorkspaceError::Damaged { .. }))) => {
                return Err(e.into());
            }
            Err(Ended::End(End::Failed(e))) => {
                tracing::warn!(chat = %self.req.chat, error = %e, "the folder's changes could not be taken in");
                Skip::of(CatchUpSkipReason::Failed)
            }
        };
        self.drop_stray_ref();
        let may_repeat = !self.left_behind;
        let event = store_skip(self.req.store, self.req.chat, &self.chat, &skip, may_repeat)?;
        Ok(CatchUp {
            events: event.into_iter().collect(),
            folder: self.folder,
            stopped: false,
        })
    }

    fn drop_stray_ref(&mut self) {
        if keep::has_ref(&self.op.root, TAKEN_REF) {
            self.op.cancel = None;
            self.op.deadline = Instant::now() + WRITE_TIMEOUT;
            keep::drop_ref(&self.op, TAKEN_REF);
        }
    }
}

/// F1, F2: the record of a skip and its event; `None` when the last one already says this.
fn store_skip(
    store: &Store,
    id: &ChatId,
    chat: &Chat<'_>,
    skip: &Skip,
    may_repeat: bool,
) -> Result<Option<ChatEvent>, StoreError> {
    if may_repeat && repeats_last(&chat.tasks, skip) {
        return Ok(None);
    }
    let event = ChatEvent::CatchUpSkipped {
        reason: skip.reason,
        detail: skip.detail.clone(),
        paths: (!skip.paths.is_empty()).then(|| skip.paths.clone()),
        since: chat.since.clone(),
        at: now_text(store),
    };
    store.append_task(id, &record_body(&event, Map::new()))?;
    Ok(Some(event))
}

fn repeats_last(tasks: &[Map<String, Value>], skip: &Skip) -> bool {
    let last = tasks.iter().rfind(|r| {
        matches!(
            type_of(r),
            Some(SKIPPED_TYPE | CAUGHT_UP_TYPE | BROUGHT_TYPE | MOVED_TYPE)
        )
    });
    last.filter(|r| type_of(r) == Some(SKIPPED_TYPE))
        .is_some_and(|r| {
            let reason = r.get("reason").cloned();
            reason.and_then(|v| serde_json::from_value(v).ok()) == Some(skip.reason)
                && r.get("detail").and_then(Value::as_str) == skip.detail.as_deref()
                && strings_of(r, "paths") == skip.paths
        })
}

/// R1 from its fourth step, for a take and for its repair.
struct Finish<'a> {
    store: &'a Store,
    chat: &'a Chat<'a>,
    /// The `catchUpStarted` record.
    started: &'a Map<String, Value>,
    /// The names of the chat's branches, when the note has to tell of the move.
    moved: Option<(String, String)>,
    /// A note already tells of this commit (R3).
    told: bool,
    /// An earlier try may have changed any of the files.
    again: bool,
}

impl Finish<'_> {
    fn run(
        &self,
        op: &mut InClone<'_>,
        note: &mut StoreNote<'_>,
    ) -> Result<Vec<ChatEvent>, BringError> {
        op.cancel = None;
        op.deadline = Instant::now() + WRITE_TIMEOUT;
        let commit = self
            .started
            .get(COMMIT_FIELD)
            .and_then(Value::as_str)
            .unwrap_or_default();
        let start = self.chat.start();
        let from = start.clone().map_or_else(|| op.tree_of(None), Ok);
        let changes = from
            .and_then(|from| op.raw_diff(&from, commit, "the change could not be listed"))
            .map(|raw| ChangedPaths::of(&raw));
        let changes = match changes {
            Ok(changes) => changes,
            Err(e) => return self.put_back(op, start.as_deref(), &[], &e),
        };
        let mut paths = changes.with(ChangeStatus::Deleted);
        paths.extend(changes.others());
        let mut touched = 0;
        if let Err(e) = move_copy(op, Some(commit), &paths, &mut touched) {
            let reached = if self.again { paths.len() } else { touched };
            return self.put_back(op, start.as_deref(), &paths[..reached], &e);
        }
        #[cfg(feature = "test-support")]
        crate::seams::catch_up(&crate::seams::CatchUpStep::Moved);
        if !self.told {
            let (event, marks) = self.note(op, commit, &changes)?;
            note(event, marks)?;
        }
        #[cfg(feature = "test-support")]
        crate::seams::catch_up(&crate::seams::CatchUpStep::Noted);
        let event = self.event(&changes);
        let extra = fields(json!({ (BASE_FIELD): commit }));
        self.store
            .append_task(op.chat, &record_body(&event, extra))?;
        #[cfg(feature = "test-support")]
        crate::seams::catch_up(&crate::seams::CatchUpStep::Stored);
        keep::drop_ref(op, TAKEN_REF);
        Ok(vec![event])
    }

    /// R2: the copy back at the start, or damaged when that fails too, and the skip stored; a take a note told of stays open for the next repair (R3).
    fn put_back(
        &self,
        op: &mut InClone<'_>,
        start: Option<&str>,
        paths: &[String],
        why: &WorkspaceError,
    ) -> Result<Vec<ChatEvent>, BringError> {
        if self.told {
            let why = format!("the folder's changes could not be put in the private copy: {why}");
            return Err(WorkspaceError::Io(why).into());
        }
        tracing::warn!(chat = %op.chat, error = %why, "the private copy could not take the folder's changes; it is put back");
        if let Err(e) = move_copy(op, start, paths, &mut 0) {
            tracing::warn!(chat = %op.chat, error = %e, "the private copy could not be put back");
            let _ = op.damage(format!("its files could not be put back: {e}"));
        }
        let skip = Skip::of(CatchUpSkipReason::Failed);
        let event = store_skip(self.store, op.chat, self.chat, &skip, false)?;
        keep::drop_ref(op, TAKEN_REF);
        Ok(event.into_iter().collect())
    }

    fn left_out(&self) -> Vec<LeftOut> {
        let list = self.started.get("leftOut").cloned().unwrap_or_default();
        serde_json::from_value(list).unwrap_or_default()
    }

    fn left_out_count(&self) -> usize {
        self.started
            .get("leftOutCount")
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or_default()
    }

    /// K1.
    fn event(&self, paths: &ChangedPaths) -> ChatEvent {
        let place = branch_at(self.started);
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let mut added = paths.with(ChangeStatus::Added);
        let mut changed = paths.modified();
        let mut deleted = paths.with(ChangeStatus::Deleted);
        let totals = CatchUpTotals {
            added: count(added.len()),
            changed: count(changed.len()),
            deleted: count(deleted.len()),
            left_out: count(self.left_out_count()),
        };
        for list in [&mut added, &mut changed, &mut deleted] {
            list.truncate(LISTED);
        }
        ChatEvent::CaughtUp {
            branch: place.branch,
            head_commit: place.head_commit,
            at: self
                .started
                .get("at")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            added,
            changed,
            deleted,
            totals,
            left_out: self.left_out(),
            moved: self
                .started
                .get("moved")
                .and_then(|v| serde_json::from_value(v.clone()).ok()),
        }
    }

    /// N1 to N4, M4.
    fn note(
        &self,
        op: &InClone<'_>,
        commit: &str,
        changes: &ChangedPaths,
    ) -> Result<(ChatEvent, Map<String, Value>), WorkspaceError> {
        let folder = branch_at(self.started);
        let told = CaughtUpNote {
            taken: changes.others(),
            gone: changes.with(ChangeStatus::Deleted),
            head_moved: folder.head_commit != self.chat.seen.head_commit,
            left_out: self.left_out().into_iter().map(|l| l.path).collect(),
            left_out_count: self.left_out_count(),
            moved: self.moved.clone(),
            undone: (name_of(&folder), self.undone(op, commit, changes)?),
        };
        let task_id = self.started.get("taskId").and_then(Value::as_str);
        let event = note_event(
            task_id.unwrap_or_default(),
            caught_up_note(&told),
            HarnessNoteKind::CaughtUp,
        );
        let marks = fields(json!({
            (NOTE_BASE): commit,
            (NOTE_AFTER): self.chat.tasks.len(),
        }));
        Ok((event, marks))
    }

    /// N4: the titles of the tasks brought back since the last catch-up or move whose every path is as it was before them, one of them by this take.
    fn undone(
        &self,
        op: &InClone<'_>,
        commit: &str,
        changes: &ChangedPaths,
    ) -> Result<Vec<String>, WorkspaceError> {
        let mut taken: HashSet<String> = changes.others().into_iter().collect();
        taken.extend(changes.with(ChangeStatus::Deleted));
        let tasks = &self.chat.tasks;
        let after = tasks
            .iter()
            .rposition(|r| matches!(type_of(r), Some(CAUGHT_UP_TYPE | MOVED_TYPE)))
            .map_or(0, |i| i + 1);
        let brought: Vec<String> = tasks[after..]
            .iter()
            .filter(|r| type_of(r) == Some(BROUGHT_TYPE))
            .flat_map(ids_of)
            .collect();
        if brought.is_empty() {
            return Ok(Vec::new());
        }
        let now: HashMap<String, String> = files_in(op, Some(commit))?
            .into_iter()
            .map(|f| (f.path, f.id))
            .collect();
        let mut titles = Vec::new();
        for id in brought {
            let finished = tasks.iter().find(|r| {
                type_of(r) == Some(crate::task::FINISHED_TYPE)
                    && r.get("taskId").and_then(Value::as_str) == Some(id.as_str())
            });
            let text = |field: &str| finished.and_then(|r| r.get(field)).and_then(Value::as_str);
            let Some(done) = text(super::TASK_COMMIT_FIELD) else {
                continue;
            };
            let start = op.tree_of(text(super::TASK_START_COMMIT_FIELD))?;
            let raw = op.raw_diff(&start, done, "a task's change could not be listed")?;
            let as_before = |(meta, path): &(String, String)| {
                let before = meta.split(' ').nth(2).unwrap_or_default();
                let before = before.bytes().any(|b| b != b'0').then_some(before);
                now.get(path).map(String::as_str) == before
            };
            if raw.iter().any(|(_, path)| taken.contains(path)) && raw.iter().all(as_before) {
                let shown = op.must(
                    op.at(),
                    Call::new(["show", "-s", "--format=%B", done]),
                    "a task's title could not be read",
                )?;
                let title = shown.text().lines().next().unwrap_or_default().to_owned();
                titles.push(title);
            }
        }
        Ok(titles)
    }
}

/// The copy's branch, indexes and `paths` at `commit`, and its start folder there (T7).
fn move_copy(
    op: &InClone<'_>,
    commit: Option<&str>,
    paths: &[String],
    touched: &mut usize,
) -> Result<(), WorkspaceError> {
    keep::move_counting(op, commit, paths, touched)?;
    let start = op.record.start_folder.as_deref().unwrap_or_default();
    let folder = under(&op.root, start);
    if !exists(&folder) {
        std::fs::create_dir_all(&folder).map_err(|e| super::commit::io_error(&e))?;
    }
    Ok(())
}

/// The last `catchUpStarted` with no outcome after it.
fn unfinished(tasks: &[Map<String, Value>]) -> Option<&Map<String, Value>> {
    tasks
        .iter()
        .rfind(|r| {
            matches!(
                type_of(r),
                Some(TAKING_TYPE | CAUGHT_UP_TYPE | SKIPPED_TYPE)
            )
        })
        .filter(|r| type_of(r) == Some(TAKING_TYPE))
}

/// Finishes a take that a crash or a failed write cut off (R3); its events are still to store and send. Never reads the folder. Blocking.
/// # Errors
/// As for [`catch_up`].
pub fn repair_catch_up(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    note: &mut StoreNote<'_>,
) -> Result<Vec<ChatEvent>, BringError> {
    let record = store.read_workspace(chat)?;
    let Some(ready) = crate::task::ready_clone(record.as_ref()) else {
        return Ok(Vec::new());
    };
    let read = Chat::read(store, chat, ready)?;
    let Some(started) = unfinished(&read.tasks) else {
        if super::clone_root(ready).is_some_and(|root| keep::has_ref(root, TAKEN_REF)) {
            let mut op = InClone::open(env, store, chat)?;
            clear_dead_locks(&mut op)?;
            op.guard(&[])?;
            keep::drop_ref(&op, TAKEN_REF);
        }
        return Ok(Vec::new());
    };
    let base = read.base.as_deref().unwrap_or_default();
    let mut op = InClone::open(env, store, chat)?;
    clear_dead_locks(&mut op)?;
    op.guard(if base.is_empty() {
        &[]
    } else {
        std::slice::from_ref(&base)
    })?;
    let commit = started
        .get(COMMIT_FIELD)
        .and_then(Value::as_str)
        .unwrap_or_default();
    let there = op.call(
        op.at(),
        Call::new(["cat-file", "-e", &format!("{commit}^{{commit}}")]),
    )?;
    let notes = Notes::read(store, chat)?;
    let told = notes.bases.iter().any(|b| b == commit);
    if !there.ok && told {
        return Err(op
            .damage("the commit with the folder's changes is missing".to_owned())
            .into());
    }
    if !there.ok {
        let skip = Skip::of(CatchUpSkipReason::Interrupted);
        let event = store_skip(store, chat, &read, &skip, false)?;
        keep::drop_ref(&op, TAKEN_REF);
        return Ok(event.into_iter().collect());
    }
    let moved = read.moved().filter(|_| {
        notes
            .last_caught_up
            .is_none_or(|after| read.since(after, &[MOVED_TYPE]))
    });
    Finish {
        store,
        chat: &read,
        started,
        moved: moved.map(|m| (name_of(&m.from), name_of(&m.to))),
        told,
        again: true,
    }
    .run(&mut op, note)
}

/// Why a chat was not moved (M2).
#[derive(Debug)]
pub enum MoveRefused {
    /// The chat has no ready copy.
    ReadOnly,
    /// G1, with what is wrong.
    NotReady(String),
    /// A task is open.
    TaskOpen,
    /// The folder is on a third branch by now.
    BranchChanged(BranchAt),
    /// The copy or the store failed.
    Failed(BringError),
}

impl<E: Into<BringError>> From<E> for MoveRefused {
    fn from(e: E) -> Self {
        Self::Failed(e.into())
    }
}

/// Moves the chat to the branch the button named (M1 to M3) and gives the event to store and send; `None` when the folder is back on the chat's branch. Blocking.
/// # Errors
/// [`MoveRefused`], in M2's order.
pub fn move_chat(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    named: &BranchAt,
    task_open: bool,
) -> Result<Option<ChatEvent>, MoveRefused> {
    let record = store.read_workspace(chat)?;
    let ready = crate::task::ready_clone(record.as_ref()).ok_or(MoveRefused::ReadOnly)?;
    let checkout = ready
        .checkout
        .clone()
        .map(PathBuf::from)
        .ok_or(MoveRefused::ReadOnly)?;
    if super::bring::unfinished(&store.read_tasks(chat)?).is_some() {
        super::bring::repair(env, store, chat)?;
        if super::bring::unfinished(&store.read_tasks(chat)?).is_some() {
            return Err(MoveRefused::NotReady(
                "an earlier bring-back was cut off and can't be repaired yet".to_owned(),
            ));
        }
    }
    let op = InClone::open(env, store, chat)?;
    let lock = checkout_lock(&checkout);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if let Err(problem) = checkout_problem(&op, &checkout) {
        return Err(MoveRefused::NotReady(problem.detail.to_owned()));
    }
    if task_open {
        return Err(MoveRefused::TaskOpen);
    }
    let Ok(Some(folder)) = branch::read(&op.git, &checkout) else {
        return Err(MoveRefused::NotReady(
            "git couldn't say which branch it is on".to_owned(),
        ));
    };
    if ChatBranch::of(&store.read_tasks(chat)?, ready).is(&folder) {
        return Ok(None);
    }
    if !branch::same(named, &folder) {
        return Err(MoveRefused::BranchChanged(folder));
    }
    let event = ChatEvent::ChatMoved {
        branch: folder.branch,
        head_commit: folder.head_commit,
        at: now_text(store),
    };
    store.append_task(chat, &record_body(&event, Map::new()))?;
    Ok(Some(event))
}
