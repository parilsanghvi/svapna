//! What dreams remember between nights: the ledger's events added up, and the items (D1 L4, L5, N).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use svapna_memory::{CommitId, Date, Hash, NodeId, Scope};
use svapna_store::{ChatId, ProjectId};

use crate::change::{BenchState, CorrectedBy, Event, ItemStore, Items, Label, MAX_SCORE, Origin};
use crate::text;

/// Everything dreams remember, as a copy nobody changes any more.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// What the ledger says.
    pub ledger: LedgerState,
    /// What is still being checked, by scope.
    pub candidates: BTreeMap<Scope, Items>,
    /// What waits to be learned at the user's word, by scope.
    pub pending: BTreeMap<Scope, Items>,
}

impl State {
    /// One store's items by scope.
    #[must_use]
    pub fn items(&self, store: ItemStore) -> &BTreeMap<Scope, Items> {
        match store {
            ItemStore::Candidates => &self.candidates,
            ItemStore::Pending => &self.pending,
        }
    }

    pub(crate) fn items_mut(&mut self, store: ItemStore) -> &mut BTreeMap<Scope, Items> {
        match store {
            ItemStore::Candidates => &mut self.candidates,
            ItemStore::Pending => &mut self.pending,
        }
    }
}

/// The ledger's events, added up in file order (L5).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LedgerState {
    /// Up to which message each chat is read.
    #[serde(with = "text::keys")]
    pub watermarks: BTreeMap<ChatId, u64>,
    /// What is known of each node.
    #[serde(with = "text::keys")]
    pub nodes: BTreeMap<NodeId, NodeState>,
    /// The fresh start this ledger began with, if any (SF3).
    pub fresh: Option<Fresh>,
    /// Ended tasks without a label yet, by id (D2 E2).
    pub tasks: BTreeMap<String, SeenTask>,
    /// The labels, by task id (D2 E2).
    pub labels: BTreeMap<String, Labelled>,
    /// The days on which each project was worked on (D2 W3).
    #[serde(with = "text::keys")]
    pub days: BTreeMap<ProjectId, Days>,
}

/// An ended task that waits for its label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeenTask {
    /// Its project.
    #[serde(with = "text")]
    pub project: ProjectId,
    /// When it started, RFC 3339 in UTC.
    pub started: String,
    /// The local day it ended.
    #[serde(with = "text")]
    pub ended: Date,
    /// What shows that its work was wrong.
    pub corrections: BTreeSet<CorrectedBy>,
}

/// A task's label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Labelled {
    /// Its project.
    #[serde(with = "text")]
    pub project: ProjectId,
    /// The label.
    pub label: Label,
    /// The local day it ended.
    #[serde(with = "text")]
    pub ended: Date,
    /// Its failed gate runs.
    pub failed_runs: u32,
    /// Whether it may have weakened its own checks.
    pub weakened: bool,
}

/// Some days.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Days(#[serde(with = "text::set")] pub BTreeSet<Date>);

/// What the ledger says of one node.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NodeState {
    /// Its score in thousandths of a point, once it has one.
    pub score: Option<u32>,
    /// Its bench, while it is on one.
    pub bench: Option<Bench>,
    /// The tasks that blamed it, in file order.
    pub strikes: Vec<Strike>,
    /// What it rests on, in file order.
    pub sources: Vec<Source>,
    /// The hash of the fields a debate approved.
    #[serde(with = "text::or_null")]
    pub approved: Option<Hash>,
    /// When the user last gave it its place.
    #[serde(with = "text::or_null")]
    pub placed: Option<Date>,
}

/// A node's bench.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bench {
    /// Which; never `None`.
    pub state: BenchState,
    /// When it went on.
    #[serde(with = "text")]
    pub since: Date,
    /// From when its days count.
    #[serde(with = "text")]
    pub from: Date,
    /// Its end.
    #[serde(with = "text::or_null")]
    pub until: Option<Date>,
}

/// One task's blame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Strike {
    /// The task's id.
    pub task: String,
    /// The day it counts for.
    #[serde(with = "text")]
    pub day: Date,
}

/// One source of a node (S25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    /// The chat.
    #[serde(with = "text")]
    pub chat: ChatId,
    /// The task's id.
    pub task: String,
    /// The message's `seq`.
    pub message: u64,
    /// The day it was said.
    #[serde(with = "text")]
    pub day: Date,
    /// Who said it.
    pub origin: Origin,
}

/// When dream state was started fresh (SF3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fresh {
    /// The time, RFC 3339 in UTC.
    pub at: String,
    /// The local day.
    #[serde(with = "text")]
    pub day: Date,
    /// Memory's commit then.
    #[serde(with = "text")]
    pub base: CommitId,
}

impl LedgerState {
    /// Whether `event` can be added: a score changes only once it is set (L5).
    pub(crate) fn takes(&self, event: &Event) -> bool {
        match event {
            Event::Score { node, .. } => self.nodes.get(node).is_some_and(|n| n.score.is_some()),
            _ => true,
        }
    }

    /// Adds one event; a change of a score that isn't set does nothing.
    pub(crate) fn add(&mut self, event: Event, at: &str) {
        match event {
            Event::Watermark { chat, seq } => {
                let mark = self.watermarks.entry(chat).or_default();
                *mark = seq.max(*mark);
            }
            Event::ScoreSet { node, value, .. } => {
                self.node(node).score = Some(value.min(MAX_SCORE));
            }
            Event::Score { node, delta, .. } => self.move_score(&node, delta),
            Event::Bench {
                node,
                state,
                since,
                from,
                until,
            } => {
                self.node(node).bench = (state != BenchState::None).then_some(Bench {
                    state,
                    since,
                    from,
                    until,
                });
            }
            Event::Strike { node, task, day } => self.node(node).strikes.push(Strike { task, day }),
            Event::Fresh { day, base } => {
                let at = at.to_owned();
                self.fresh = Some(Fresh { at, day, base });
            }
            Event::Source {
                node,
                chat,
                task,
                message,
                day,
                origin,
            } => self.node(node).sources.push(Source {
                chat,
                task,
                message,
                day,
                origin,
            }),
            Event::Seen {
                project,
                task,
                started,
                ended,
            } => {
                if !self.labels.contains_key(&task) {
                    self.tasks.insert(
                        task,
                        SeenTask {
                            project,
                            started,
                            ended,
                            corrections: BTreeSet::new(),
                        },
                    );
                }
            }
            Event::Day { project, day } => {
                self.days.entry(project).or_default().0.insert(day);
            }
            Event::Correction { task, by, .. } => {
                if let Some(task) = self.tasks.get_mut(&task) {
                    task.corrections.insert(by);
                }
            }
            Event::Label {
                project,
                task,
                label,
                ended,
                failed_runs,
                weakened,
                ..
            } => {
                self.tasks.remove(&task);
                self.labels.insert(
                    task,
                    Labelled {
                        project,
                        label,
                        ended,
                        failed_runs,
                        weakened,
                    },
                );
            }
            Event::Approved { node, hash } => self.node(node).approved = Some(hash),
            Event::PlacedByUser { node, day } => self.node(node).placed = Some(day),
            Event::Gone { task } => {
                self.tasks.remove(&task);
            }
            Event::PendingAdded { .. } | Event::PendingLeft { .. } => {}
        }
    }

    fn move_score(&mut self, node: &NodeId, delta: i64) {
        if let Some(score) = self.nodes.get_mut(node).and_then(|n| n.score.as_mut()) {
            let sum = i64::from(*score).saturating_add(delta);
            *score = u32::try_from(sum.clamp(0, i64::from(MAX_SCORE))).unwrap_or(MAX_SCORE);
        }
    }

    fn node(&mut self, node: NodeId) -> &mut NodeState {
        self.nodes.entry(node).or_default()
    }
}
