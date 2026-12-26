//! A task's memory: the commit it is pinned to, its start record, the Memory section of its instructions, what its memory tools read, and what it did with them (M3).

mod counts;
mod used;
mod view;

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{
    CommitId, MemoryError, MemoryReader, NodeFile, NodeId, Rel, Scope, StateName, render_entry,
};
use svapna_store::{ChatId, ProjectId};
use tokio::sync::oneshot;

use crate::cancel::CancelToken;
use crate::context::{MEMORY_LABEL, estimate_text, slot_heading};

pub use counts::{COUNT_WINDOW, UseCounts, use_counts};
pub use used::{
    AT_FIELD, Applied, AppliedField, Declared, FinishedMemory, Listed, MAX_EVENT_MEMORIES,
    MAX_REFUSED, MemoryBook, MemoryUse, NewlyApplied, OpenField, Opened, Refusal, Refused,
    RefusedId, UsedScope, holds_memory, result_fields,
};
pub(crate) use view::{Answer, Opening, RunView};

/// The field that holds [`StartMemory`] in a task's open record (PN6), [`FinishedMemory`] in its `finished` one (RC2), and what a memory call did in its stored result (RC1).
pub const MEMORY_FIELD: &str = "memory";

/// How long all of one task's or run's reads may take together (PN4).
pub const READ_LIMIT: Duration = Duration::from_secs(5);

/// The line that ends a section cut to its budget (RS8).
pub const CUT_LINE: &str = "[cut: more memories than fit]";

const INTRO: &str = "Notes svapna kept from past work. Each line is one memory: id, title, summary, and when to open it.";
/// Sent only to a task that has the tools it names (RS4).
const INTRO_TOOLS: &str = " Open one with memory_open when it fits the task. If a memory shaped your work, call memory_applied with its id before finish_task.";
const INTRO_ESCAPES: &str = r" In memory text, \u003c, \u003e and \u0026 stand for <, > and &.";

/// A read of memory that is about to start (test-only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryRead<'a> {
    /// The check at a task open.
    Check,
    /// The commit's list of files.
    Tree,
    /// One file: a scope's root, an entry or a memory.
    Node(&'a Scope, &'a NodeId),
}

/// Called before each read, on the read's own thread, which waits until it returns (test-only).
pub type ReadHook = Arc<dyn Fn(MemoryRead<'_>) + Send + Sync>;

/// Memory's reader, lent for one task open or run.
pub struct LentReader {
    /// The reader.
    pub reader: Arc<MemoryReader>,
    /// Keeps memory open until the reader is given back.
    pub held: Box<dyn Send>,
    /// The memories a new task isn't shown, and no task may open, since the user deletes them with their chat (V2.5 D10a CD2).
    pub hidden: BTreeSet<NodeId>,
    /// Empty in the product.
    pub before_read: Option<ReadHook>,
}

impl LentReader {
    fn reading(&self, read: MemoryRead<'_>) {
        if let Some(hook) = &self.before_read {
            hook(read);
        }
    }
}

/// Lends memory's reader; `None` when memory is closed.
pub type MemorySource = Arc<dyn Fn() -> Option<LentReader> + Send + Sync>;

/// What a run is given of memory; the default is a run without any (R18).
#[derive(Clone, Default)]
pub struct RunMemory {
    /// Where its reads come from.
    pub source: Option<MemorySource>,
    /// The section its task opened with just now; a later run builds it again from the start record (PN8).
    pub opened: Option<String>,
}

/// What memory was when a task opened (PN2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartState {
    /// Readable, and unchanged since svapna last wrote it.
    Ok,
    /// Changed outside svapna; the task sees the last trusted commit.
    Held,
    /// Not readable.
    Unavailable,
    /// No answer in time.
    NotReady,
}

impl StartState {
    const fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Held => "held",
            Self::Unavailable => "unavailable",
            Self::NotReady => "notReady",
        }
    }
}

/// The ids of the entries a task was shown, in the section's order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    /// Under the user.
    pub user: Vec<String>,
    /// Under the project; its root may link to a user memory.
    pub project: Vec<String>,
}

impl Shown {
    /// Whether either list has this id.
    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        self.user
            .iter()
            .chain(&self.project)
            .any(|shown| shown == id)
    }
}

/// The `memory` field of a task's open record (PN6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartMemory {
    /// What memory was.
    pub state: StartState,
    /// The name of memory's reason alone, or [`READ_FAILED`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The commit every read of the task uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// What it was shown.
    #[serde(default)]
    pub shown: Shown,
    /// An entry didn't fit.
    #[serde(default)]
    pub cut: bool,
    /// The memory tools are declared (TD1).
    #[serde(default)]
    pub offered: bool,
}

/// [`StartMemory::reason`] for a read that failed with memory itself still usable.
pub const READ_FAILED: &str = "readFailed";

impl StartMemory {
    fn new(state: StartState) -> Self {
        Self {
            state,
            reason: None,
            commit: None,
            shown: Shown::default(),
            cut: false,
            offered: false,
        }
    }

    /// The record of a task that memory gave no answer in time (PN2).
    #[must_use]
    pub fn not_ready() -> Self {
        Self::new(StartState::NotReady)
    }

    fn unavailable(reason: &str) -> Self {
        Self {
            reason: Some(reason.to_owned()),
            ..Self::new(StartState::Unavailable)
        }
    }

    fn failed(error: &MemoryError) -> Self {
        match error {
            MemoryError::NotNow { .. } => Self::not_ready(),
            MemoryError::Unavailable { reason } => Self::unavailable(reason.name()),
            _ => Self::unavailable(READ_FAILED),
        }
    }

    /// Adds this to a task's open record.
    pub fn record_in(&self, record: &mut Map<String, Value>) {
        let value = serde_json::to_value(self).unwrap_or(Value::Null);
        record.insert(MEMORY_FIELD.to_owned(), value);
    }

    /// The diagnostics line of a task open (RC8).
    pub fn log(&self, chat: &ChatId, task_id: &str) {
        tracing::info!(
            chat = %chat,
            task = task_id,
            state = self.state.name(),
            reason = self.reason.as_deref(),
            commit = self.commit.as_deref(),
            shown = self.shown.user.len() + self.shown.project.len(),
            cut = self.cut,
            offered = self.offered,
            "a task opened with memory"
        );
    }
}

/// What a new task starts with: its record, and its Memory section, empty for none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedMemory {
    /// The record.
    pub start: StartMemory,
    /// The section's text.
    pub section: String,
}

impl From<StartMemory> for OpenedMemory {
    fn from(start: StartMemory) -> Self {
        Self {
            start,
            section: String::new(),
        }
    }
}

struct Entry {
    id: NodeId,
    line: String,
}

#[derive(Default)]
struct Entries {
    user: Vec<Entry>,
    project: Vec<Entry>,
}

impl Entries {
    fn drop_last(&mut self) {
        if self.project.pop().is_none() {
            self.user.pop();
        }
    }

    fn shown(&self) -> Shown {
        let ids = |entries: &[Entry]| entries.iter().map(|e| e.id.to_string()).collect();
        Shown {
            user: ids(&self.user),
            project: ids(&self.project),
        }
    }

    /// RS4's text, empty when there is no entry (RS10).
    fn text(&self, cut: bool, offered: bool) -> String {
        if self.user.is_empty() && self.project.is_empty() {
            return String::new();
        }
        let tools = if offered { INTRO_TOOLS } else { "" };
        let mut out = format!("{INTRO}{tools}{INTRO_ESCAPES}\n<memory-root>\n");
        let groups = [
            ("About the user:\n", &self.user),
            ("About this project:\n", &self.project),
        ];
        for (label, entries) in groups {
            if !entries.is_empty() {
                out.push_str(label);
                out.extend(entries.iter().map(|entry| entry.line.as_str()));
            }
        }
        if cut {
            out.extend([CUT_LINE, "\n"]);
        }
        out.push_str("</memory-root>");
        out
    }

    /// Drops entries until the section fits its budget with its heading; gives its text and whether any was ever dropped (RS8).
    fn fit(&mut self, mut cut: bool, offered: bool, budget_tokens: u64) -> (String, bool) {
        let heading = slot_heading(MEMORY_LABEL);
        loop {
            let text = self.text(cut, offered);
            if text.is_empty() || estimate_text(&format!("{heading}{text}")) <= budget_tokens {
                return (text, cut);
            }
            self.drop_last();
            cut = true;
        }
    }
}

/// One task's view of memory: a commit, and the scopes it can see.
struct Pinned<'a> {
    lent: &'a LentReader,
    commit: CommitId,
    project: Scope,
    deadline: Instant,
}

impl Pinned<'_> {
    fn node(&self, scope: &Scope, id: &NodeId) -> Result<Option<NodeFile>, MemoryError> {
        self.lent.reading(MemoryRead::Node(scope, id));
        let read =
            self.lent
                .reader
                .read_node(self.commit, scope.clone(), id.clone(), self.deadline);
        match read {
            Ok(node) => Ok(Some(node)),
            Err(MemoryError::NotFound { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The memories a scope's root opens, in order; none when it has no root yet.
    fn root(&self, scope: &Scope) -> Result<Vec<NodeId>, MemoryError> {
        let links = self
            .node(scope, &NodeId::root())?
            .map_or_default(|r| r.links);
        let opens = links.into_iter().filter(|link| link.rel == Rel::Open);
        Ok(opens.map(|link| link.to).collect())
    }

    fn entry(&self, scopes: &[&Scope], id: NodeId) -> Result<Option<Entry>, MemoryError> {
        for scope in scopes {
            if let Some(node) = self.node(scope, &id)? {
                let line = render_entry(&node);
                return Ok(Some(Entry { id, line }));
            }
        }
        tracing::warn!(commit = %self.commit, %id, "a linked memory isn't in its commit; it is left out");
        Ok(None)
    }

    /// The entries of these ids, each memory once (RS5, RS6).
    fn entries(&self, user: Vec<NodeId>, project: Vec<NodeId>) -> Result<Entries, MemoryError> {
        let mut listed = HashSet::new();
        let mut read = |ids: Vec<NodeId>, scopes: &[&Scope]| {
            let mut found = Vec::new();
            for id in ids {
                if !listed.contains(&id)
                    && let Some(entry) = self.entry(scopes, id)?
                {
                    listed.insert(entry.id.clone());
                    found.push(entry);
                }
            }
            Ok::<_, MemoryError>(found)
        };
        Ok(Entries {
            user: read(user, &[&Scope::User])?,
            project: read(project, &[&self.project, &Scope::User])?,
        })
    }
}

/// Checks memory and reads what a new task starts with (PN1, PN2). Blocking.
fn open(
    lent: &LentReader,
    project: ProjectId,
    budget_tokens: u64,
    deadline: Instant,
) -> Result<OpenedMemory, MemoryError> {
    lent.reading(MemoryRead::Check);
    let status = lent.reader.check_live(deadline)?;
    let state = match status.state {
        StateName::Ok => StartState::Ok,
        StateName::Held => StartState::Held,
        StateName::Unavailable => {
            let reason = status.reason.as_ref().map_or(READ_FAILED, |r| r.name());
            return Ok(StartMemory::unavailable(reason).into());
        }
    };
    let Some(commit) = status.last else {
        return Ok(StartMemory::new(state).into());
    };
    let pinned = Pinned {
        lent,
        commit,
        project: Scope::Project(project),
        deadline,
    };
    let offered = pinned.has_nodes(&*pinned.tree()?);
    let mut user = pinned.root(&Scope::User)?;
    let mut project = pinned.root(&pinned.project)?;
    for ids in [&mut user, &mut project] {
        ids.retain(|id| !lent.hidden.contains(id));
    }
    let mut entries = pinned.entries(user, project)?;
    let (section, cut) = entries.fit(false, offered, budget_tokens);
    Ok(OpenedMemory {
        start: StartMemory {
            commit: Some(commit.to_string()),
            shown: entries.shown(),
            cut,
            offered,
            ..StartMemory::new(state)
        },
        section,
    })
}

/// Runs `read` on a thread of its own and waits for it until `deadline` or a Stop, whichever comes first; a read given up ends by itself (PN4).
async fn within<T: Send + 'static>(
    deadline: Instant,
    cancel: &CancelToken,
    read: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (done, answer) = oneshot::channel();
    let _ = thread::Builder::new().spawn(move || {
        let _ = done.send(read());
    });
    tokio::select! {
        biased;
        () = cancel.cancelled() => None,
        answer = answer => answer.ok(),
        () = tokio::time::sleep_until(deadline.into()) => None,
    }
}

/// What a new task of `project` starts with, after at most [`READ_LIMIT`]; whatever memory does, the task opens (PN1 to PN5).
pub async fn open_task(
    lent: Option<LentReader>,
    project: ProjectId,
    budget_tokens: u64,
    cancel: &CancelToken,
) -> OpenedMemory {
    let deadline = Instant::now() + READ_LIMIT;
    let Some(lent) = lent else {
        return StartMemory::not_ready().into();
    };
    let opened = within(deadline, cancel, move || {
        open(&lent, project, budget_tokens, deadline).unwrap_or_else(|error| {
            tracing::warn!(%error, "memory could not be read for a new task");
            StartMemory::failed(&error).into()
        })
    });
    opened
        .await
        .unwrap_or_else(|| StartMemory::not_ready().into())
}

/// The ids of a stored list, `None` when one isn't an id.
fn ids(stored: &[String]) -> Option<Vec<NodeId>> {
    stored.iter().map(|id| NodeId::parse(id)).collect()
}

/// The section a later run of a task has: the recorded entries at the recorded commit, or none when they can't be read in time (PN8, UH4).
pub async fn section_again(
    source: Option<&MemorySource>,
    start: &StartMemory,
    project: ProjectId,
    budget_tokens: u64,
    cancel: &CancelToken,
) -> String {
    let deadline = Instant::now() + READ_LIMIT;
    let pinned = (
        start.commit.as_deref().and_then(CommitId::parse),
        ids(&start.shown.user),
        ids(&start.shown.project),
    );
    let (Some(commit), Some(user), Some(of_project)) = pinned else {
        return String::new();
    };
    if user.is_empty() && of_project.is_empty() {
        return String::new();
    }
    let Some(lent) = source.and_then(|lend| lend()) else {
        return String::new();
    };
    let (shown, cut, offered) = (start.shown.clone(), start.cut, start.offered);
    let read = within(deadline, cancel, move || {
        let pinned = Pinned {
            lent: &lent,
            commit,
            project: Scope::Project(project),
            deadline,
        };
        let mut entries = pinned.entries(user, of_project)?;
        if entries.shown() != shown {
            return Ok(String::new());
        }
        Ok::<_, MemoryError>(entries.fit(cut, offered, budget_tokens).0)
    });
    match read.await {
        Some(Ok(section)) => section,
        Some(Err(error)) => {
            tracing::warn!(%error, "memory could not be read for a later run; it goes on without it");
            String::new()
        }
        None => {
            tracing::warn!("memory gave a later run no answer; it goes on without it");
            String::new()
        }
    }
}
