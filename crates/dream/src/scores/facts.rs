//! What a night knows about the use of memories, before their scores are worked out (V2.5 D7 I).

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use svapna_memory::{CommitId, Date, Kind, NodeId, Scope};
use svapna_store::ProjectId;

use crate::change::{Event, Label};

/// What a task had of memory, by its own records (M3 RC).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Used {
    /// What stood in its root slots.
    pub shown: BTreeSet<NodeId>,
    /// What it opened.
    pub opened: BTreeSet<NodeId>,
    /// What it said it used.
    pub declared: BTreeSet<NodeId>,
}

impl Used {
    /// Whether the memory was in front of it at all.
    pub(super) fn had(&self, id: &NodeId) -> bool {
        self.shown.contains(id) || self.opened.contains(id) || self.declared.contains(id)
    }
}

/// One ended task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskUse {
    /// Its project.
    pub project: ProjectId,
    /// When it ended, to put the tasks of one day in order; none when its records are gone.
    pub at: Option<SystemTime>,
    /// The local day it ended.
    pub ended: Date,
    /// What it had; none when its records are gone.
    pub used: Option<Used>,
}

/// A label that is final tonight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Final {
    /// The task's id.
    pub task: String,
    /// The day at whose end its window closed.
    pub closed: Date,
    /// The label.
    pub label: Label,
    /// Whether it may have weakened its own checks.
    pub weakened: bool,
    /// Whether something the user said about it may be unread (D2 W5).
    pub unread: bool,
}

/// Typed words of the user that contradict a live memory, as a validator confirmed (PT4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The memory.
    pub node: NodeId,
    /// Their source, as in the ledger's `contradicted` line.
    pub by: String,
    /// When they were typed, RFC 3339 in UTC; none when nobody wrote that down.
    pub at: Option<String>,
    /// The local day they were typed.
    pub day: Date,
}

/// One thing the user did to a memory in one commit (US1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Act {
    /// The memory.
    pub node: NodeId,
    /// The commit.
    pub commit: CommitId,
    /// Its time, RFC 3339 in UTC.
    pub at: String,
    /// Its local day.
    pub day: Date,
    /// What they did.
    pub did: Did,
}

/// What the user can do to a memory (US2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Did {
    /// They made it.
    Made,
    /// They brought it back.
    Restored {
        /// Whether it was deleted before; else they took an older version, or one that was hidden.
        buried: bool,
    },
    /// They changed what it says.
    Reworded,
    /// It names other code than before.
    Recoded,
    /// They gave it another place.
    Placed,
    /// They pinned it.
    Pinned,
    /// They took the pin off.
    Unpinned,
}

/// Everything the days are worked out from, besides the ledger and tonight's tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The short hash of the model that decided, for the line about the run (D8 RE2).
    pub model: String,
    /// The ended tasks, by id.
    pub tasks: BTreeMap<String, TaskUse>,
    /// When each known task started, RFC 3339 in UTC; open ones too.
    pub started: BTreeMap<String, String>,
    /// The labels that are final tonight.
    pub finals: Vec<Final>,
    /// What tasks that are still open have declared.
    pub open: BTreeSet<NodeId>,
    /// What the user typed against memories.
    pub said: Vec<Said>,
    /// What the user did, oldest first.
    pub acts: Vec<Act>,
    /// What was pinned before the first of those.
    pub pinned: BTreeSet<NodeId>,
    /// The marks of tonight, `notWorking` and `missed` (RP1, RP2).
    pub marks: Vec<Event>,
    /// Tonight's looks at code (ST1).
    pub looks: Vec<Event>,
    /// What each task gave each contradicted memory since its score was last set (PT4).
    pub gave: BTreeMap<(NodeId, String), i64>,
}

/// One file of tonight's tree: a live memory, an index too, or one on the bench.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the file"
)]
pub struct Memory {
    /// Its scope.
    pub scope: Scope,
    /// Its kind.
    pub kind: Kind,
    /// Whether it is live; else it is on the bench.
    pub live: bool,
    /// Whether the root opens it.
    pub in_root: bool,
    /// Whether it is pinned.
    pub pinned: bool,
    /// Whether the user wrote or edited it.
    pub by_user: bool,
    /// When it was made, RFC 3339 in UTC.
    pub created: String,
}
