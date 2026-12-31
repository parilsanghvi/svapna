//! What dreams remember between nights: the ledger's events added up, and the items (D1 L4, L5, N).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use svapna_memory::{CommitId, Date, Hash, NodeId, Scope};
use svapna_store::{ChatId, ProjectId, RunId};

use crate::change::{
    BenchState, Change, CorrectedBy, Event, Ids, ItemStore, Items, Label, MAX_SCORE, Origin, Pair,
};
use crate::reading::Cause;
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

    /// The state once these changes are made; a line whose key is known does nothing.
    pub(crate) fn with(&self, changes: &[Change], knows: &dyn Fn(&str) -> bool, at: &str) -> Self {
        let mut state = self.clone();
        for change in changes {
            match change {
                Change::Event { key, event } => {
                    if !knows(key) && state.ledger.takes(event) {
                        state.ledger.add(key, event.clone(), at);
                    }
                }
                Change::Put {
                    store,
                    scope,
                    id,
                    item,
                } => {
                    let items = state.items_mut(*store).entry(scope.clone());
                    items.or_default().insert(id.clone(), item.clone());
                }
                Change::Remove { store, scope, id } => {
                    if let Some(items) = state.items_mut(*store).get_mut(scope) {
                        items.remove(id);
                    }
                }
            }
        }
        state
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
    /// The newest dream's commit when this ledger began beside a memory that had one, if it did; what lies before it is over as before a fresh start (SF3).
    #[serde(
        default,
        with = "text::or_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub begun: Option<CommitId>,
    /// Ended tasks without a label yet, by id (D2 E2).
    pub tasks: BTreeMap<String, SeenTask>,
    /// The labels, by task id (D2 E2).
    pub labels: BTreeMap<String, Labelled>,
    /// The days on which each project was worked on (D2 W3).
    #[serde(with = "text::keys")]
    pub days: BTreeMap<ProjectId, Days>,
    /// The part that each chat's reading stopped at, while it is tried again (D4 RD6).
    #[serde(with = "text::keys")]
    pub failed: BTreeMap<ChatId, FailedPart>,
    /// What was given up on, in file order (D4 RD6).
    #[serde(with = "text::keys")]
    pub skipped: BTreeMap<ChatId, Vec<SkippedPart>>,
    /// Why tasks went wrong, by id (D4 R4).
    pub causes: BTreeMap<String, Blame>,
    /// What the last comparison of the projects showed (D5 US2).
    pub compared: BTreeSet<String>,
    /// What says the same in two projects, by both ids (D5 US3).
    pub pairs: BTreeMap<String, Paired>,
    /// The pairs that memories of the user's were ever made of, by the memory's id; they stay after a rejection (D5 US3).
    pub made: BTreeMap<String, Paired>,
    /// The nights in which a question led to nothing, by the hash of what it was about (D5 DB7).
    pub asked: BTreeMap<String, Days>,
    /// Up to which day each scope's scores are worked out (D7 DY4).
    #[serde(with = "text::keys")]
    pub decayed: BTreeMap<Scope, Day>,
    /// The day of the last look at each project's code (D7 ST1).
    #[serde(with = "text::keys")]
    pub looked: BTreeMap<ProjectId, Day>,
    /// The time of the first line that only a run writes, RFC 3339 in UTC; what the user did before it has no days (D7 NU4).
    pub began: Option<String>,
    /// When each run was committed, by its first line, RFC 3339 in UTC (D10a NO7).
    #[serde(with = "text::keys")]
    pub committed: BTreeMap<RunId, String>,
    /// The same runs in the order of those lines, which a wrong clock can't change.
    #[serde(with = "text::list")]
    pub order: Vec<RunId>,
    /// The runs whose note the user has marked as seen, with every older one (D10a NO5).
    pub seen: Runs,
    /// The runs that the user undid (D10a UD5).
    pub undone: Runs,
    /// The nights whose dream the user stopped, with the times, RFC 3339 in UTC (D10a SM1).
    #[serde(with = "text::keys")]
    pub stopped: BTreeMap<Date, BTreeSet<String>>,
}

/// Two memories or candidates that say the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Paired {
    /// Their ids, the smaller first.
    #[serde(with = "text")]
    pub one: NodeId,
    /// The other.
    #[serde(with = "text")]
    pub other: NodeId,
    /// The hash of what both said.
    pub texts: String,
    /// What came of it.
    pub came: Pair,
}

/// A part of a chat that couldn't be read, and in which nights.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FailedPart {
    /// Its first `seq`.
    pub from: u64,
    /// Its last; none when the chat's file couldn't be read.
    pub to: Option<u64>,
    /// The days those nights began.
    pub nights: Days,
}

impl FailedPart {
    /// Whether these nights count for that part too; a file that can't be read is something else than a part of it.
    pub(crate) fn is_same(&self, from: u64, to: Option<u64>) -> bool {
        self.from == from && self.to.is_some() == to.is_some()
    }
}

/// A part of a chat that nobody will read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkippedPart {
    /// Its first `seq`.
    pub from: u64,
    /// Its last; none for all that follows.
    pub to: Option<u64>,
}

/// Why a task went wrong (D4 R4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Blame {
    /// The cause.
    pub cause: Cause,
    /// The memory, if one is to blame.
    #[serde(with = "text::or_null")]
    pub node: Option<NodeId>,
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

/// Some runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Runs(#[serde(with = "text::set")] pub BTreeSet<RunId>);

/// One day.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Day(#[serde(with = "text")] pub Date);

/// What the ledger says of one node.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NodeState {
    /// Its score in thousandths of a point, once it has one.
    pub score: Option<u32>,
    /// Its bench, while it is on one.
    pub bench: Option<Bench>,
    /// The day of its newest bench line, also of one that ended a bench (D7 FA1).
    #[serde(with = "text::or_null")]
    pub benched: Option<Date>,
    /// The tasks that blamed it, in file order.
    pub strikes: Vec<Strike>,
    /// What it rests on, in file order.
    pub sources: Vec<Source>,
    /// The tasks it was in front of and didn't help (D5 GR9).
    pub not_working: BTreeSet<String>,
    /// The sources that were held against it (D5 CF5).
    pub checked: BTreeSet<String>,
    /// Those that contradict it while it was live, for its points (D5 CF2, D7 PT4).
    pub contradicted: BTreeSet<String>,
    /// The hash of the fields a debate approved.
    #[serde(with = "text::or_null")]
    pub approved: Option<Hash>,
    /// When the user last gave it its place.
    #[serde(with = "text::or_null")]
    pub placed: Option<Date>,
    /// The day its score was first set; tasks up to then give it nothing (D7 PT1).
    #[serde(with = "text::or_null")]
    pub first: Option<Date>,
    /// The day its score was last set to begin anew; days up to then cost nothing (D7 DY2).
    #[serde(with = "text::or_null")]
    pub anew: Option<Date>,
    /// The newest day on which its score changed but by decay (D7 FA1).
    #[serde(with = "text::or_null")]
    pub scored: Option<Date>,
    /// The newest day on which the user contradicted it (D7 FA2, RP3).
    #[serde(with = "text::or_null")]
    pub against: Option<Date>,
    /// When the user last reworded or restored it, RFC 3339 in UTC (D7 US3).
    pub cleared: Option<String>,
    /// The tasks that should have opened it (D7 RP2).
    pub missed: BTreeSet<String>,
    /// The looks without a break that found none of its code (D7 ST2).
    pub gone: Days,
    /// Whether the user lets it go live (D5 AF7).
    pub accepted: bool,
}

impl NodeState {
    /// A line about its score, `what` as its key says (D7 E).
    fn score_line(&mut self, what: &str, day: Date) {
        match what {
            FIRST => {
                self.first = Some(day.clone());
                self.anew = Some(day.clone());
            }
            RESTORE | UNDO => self.anew = Some(day.clone()),
            CONTRADICTED => self.against = self.against.take().max(Some(day.clone())),
            _ => {}
        }
        self.scored = self.scored.take().max(Some(day));
    }
}

/// The words in the keys of a score's lines.
pub(crate) const FIRST: &str = "first";
pub(crate) const RESTORE: &str = "restore";
pub(crate) const CONTRADICTED: &str = "contradicted";
pub(crate) const UNDO: &str = "undo";

/// How many looks that found nothing are kept: whether there are one, two or more is all that counts.
const MOST_GONE: usize = 3;

/// The word after the memory in the key of a line about its score.
pub(crate) fn what(key: &str) -> &str {
    key.split(':').nth(2).unwrap_or_default()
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
    /// The task's id, if it was sent in one.
    pub task: Option<String>,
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
    /// Whether nobody will read the chat any more, since its file couldn't be read (D4 RD6).
    #[must_use]
    pub fn is_given_up(&self, chat: &ChatId) -> bool {
        let mut parts = self.skipped.get(chat).into_iter().flatten();
        parts.any(|part| part.to.is_none())
    }

    /// Whether `event` can be added: a score changes only once it is set (L5).
    pub(crate) fn takes(&self, event: &Event) -> bool {
        match event {
            Event::Score { node, .. } => self.nodes.get(node).is_some_and(|n| n.score.is_some()),
            _ => true,
        }
    }

    /// Notes who wrote a line, before it is added.
    pub(crate) fn written(&mut self, by: &str, at: &str) {
        if let Ok(run) = RunId::parse(by)
            && !self.committed.contains_key(&run)
        {
            self.committed.insert(run.clone(), at.to_owned());
            self.order.push(run);
        }
    }

    /// Adds one event; a change of a score that isn't set does nothing.
    pub(crate) fn add(&mut self, key: &str, event: Event, at: &str) {
        let is_runs = matches!(
            event,
            Event::Seen { .. } | Event::Day { .. } | Event::ScoreSet { .. } | Event::Decay { .. }
        );
        if is_runs && self.began.is_none() {
            self.began = Some(at.to_owned());
        }
        match event {
            Event::Watermark { chat, seq } => {
                if self.failed.get(&chat).is_some_and(|part| part.from <= seq) {
                    self.failed.remove(&chat);
                }
                let mark = self.watermarks.entry(chat).or_default();
                *mark = seq.max(*mark);
            }
            Event::Fresh { day, base } => {
                let at = at.to_owned();
                self.fresh = Some(Fresh { at, day, base });
            }
            Event::Day { project, day } => {
                self.days.entry(project).or_default().0.insert(day);
            }
            Event::PartFailed {
                chat,
                from,
                to,
                day,
            } => self.part_failed(chat, (from, to), day),
            Event::PartSkipped { chat, from, to } => {
                self.failed.remove(&chat);
                let parts = self.skipped.entry(chat).or_default();
                parts.push(SkippedPart { from, to });
            }
            Event::Compared { shown, .. } => self.compared = shown,
            Event::Paired {
                one,
                other,
                texts,
                came,
            } => self.pair(Paired {
                one,
                other,
                texts,
                came,
            }),
            Event::Asked { what, day } => {
                self.asked.entry(what).or_default().0.insert(day);
            }
            Event::Decay {
                scope,
                day,
                amounts,
            } => self.decay(scope, day, &amounts),
            Event::Look {
                project,
                day,
                stale,
                found,
            } => self.look(project, day, stale, &found),
            of_task @ (Event::Seen { .. }
            | Event::Correction { .. }
            | Event::Label { .. }
            | Event::Gone { .. }
            | Event::Cause { .. }) => self.add_to_task(of_task),
            Event::PendingAdded { .. }
            | Event::PendingLeft { .. }
            | Event::TaskMemory { .. }
            | Event::Dreamed { .. }
            | Event::UserChanged { .. } => {}
            Event::PlacesRead { base } => {
                if self.fresh.is_none() {
                    self.begun = Some(base);
                }
            }
            Event::NoteSeen { run } => drop(self.seen.0.insert(run)),
            Event::Undone { run } => drop(self.undone.0.insert(run)),
            Event::Stopped { night, .. } => {
                self.stopped.entry(night).or_default().insert(at.to_owned());
            }
            of_node @ (Event::ScoreSet { .. }
            | Event::Score { .. }
            | Event::Bench { .. }
            | Event::Strike { .. }
            | Event::Source { .. }
            | Event::NotWorking { .. }
            | Event::Missed { .. }
            | Event::Cleared { .. }
            | Event::CodeChanged { .. }
            | Event::Checked { .. }
            | Event::Contradicted { .. }
            | Event::Approved { .. }
            | Event::Accepted { .. }
            | Event::PlacedByUser { .. }) => self.add_to_node(key, of_node),
        }
    }

    /// The events about one task.
    fn add_to_task(&mut self, event: Event) {
        match event {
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
                let labelled = Labelled {
                    project,
                    label,
                    ended,
                    failed_runs,
                    weakened,
                };
                self.labels.insert(task, labelled);
            }
            Event::Gone { task } => drop(self.tasks.remove(&task)),
            Event::Cause { task, cause, node } => {
                self.causes.insert(task, Blame { cause, node });
            }
            _ => {}
        }
    }

    fn decay(&mut self, scope: Scope, day: Date, amounts: &BTreeMap<u32, Ids>) {
        for (lost, ids) in amounts {
            for id in &ids.0 {
                self.move_score(id, -i64::from(*lost));
            }
        }
        let last = self
            .decayed
            .entry(scope)
            .or_insert_with(|| Day(day.clone()));
        last.0 = last.0.clone().max(day);
    }

    fn look(&mut self, project: ProjectId, day: Date, stale: Ids, found: &Ids) {
        for id in stale.0 {
            let gone = &mut self.node(id).gone.0;
            gone.insert(day.clone());
            if gone.len() > MOST_GONE {
                gone.pop_first();
            }
        }
        for id in &found.0 {
            if let Some(node) = self.nodes.get_mut(id) {
                node.gone.0.clear();
            }
        }
        let last = self
            .looked
            .entry(project)
            .or_insert_with(|| Day(day.clone()));
        last.0 = last.0.clone().max(day);
    }

    fn pair(&mut self, paired: Paired) {
        if let Pair::Made(made) = &paired.came {
            self.made.insert(made.to_string(), paired.clone());
        }
        let key = format!("{}:{}", paired.one, paired.other);
        self.pairs.insert(key, paired);
    }

    /// The events about one memory or candidate.
    fn add_to_node(&mut self, key: &str, event: Event) {
        match event {
            Event::ScoreSet { node, value, day } => {
                let node = self.node(node);
                node.score = Some(value.min(MAX_SCORE));
                node.score_line(what(key), day);
            }
            Event::Score { node, delta, day } => {
                self.move_score(&node, delta);
                if let Some(node) = self.nodes.get_mut(&node).filter(|n| n.score.is_some()) {
                    node.score_line(what(key), day);
                }
            }
            Event::Bench {
                node,
                state,
                since,
                from,
                until,
            } => {
                let node = self.node(node);
                let day = key.rsplit(':').next().and_then(Date::parse);
                let day = day.unwrap_or_else(|| since.clone());
                node.benched = node.benched.take().max(Some(day));
                node.bench = (state != BenchState::None).then_some(Bench {
                    state,
                    since,
                    from,
                    until,
                });
            }
            Event::Strike { node, task, day } => self.node(node).strikes.push(Strike { task, day }),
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
            Event::NotWorking { node, task } => {
                self.node(node).not_working.insert(task);
            }
            Event::Missed { node, task } => {
                self.node(node).missed.insert(task);
            }
            Event::CodeChanged { node, .. } => {
                if let Some(node) = self.nodes.get_mut(&node) {
                    node.gone.0.clear();
                }
            }
            Event::Cleared { node, at, .. } => {
                let node = self.node(node);
                node.strikes.clear();
                node.not_working.clear();
                node.missed.clear();
                node.cleared = node.cleared.take().max(Some(at));
            }
            Event::Checked { node, by } => {
                self.node(node).checked.insert(by);
            }
            Event::Contradicted { node, by } => {
                self.node(node).contradicted.insert(by);
            }
            Event::Approved { node, hash } => self.node(node).approved = Some(hash),
            Event::Accepted { node } => self.node(node).accepted = true,
            Event::PlacedByUser { node, day } => self.node(node).placed = Some(day),
            _ => {}
        }
    }

    /// The nights of one part are counted; another one begins anew.
    fn part_failed(&mut self, chat: ChatId, (from, to): (u64, Option<u64>), day: Date) {
        let part = self.failed.entry(chat).or_insert_with(|| FailedPart {
            from,
            to,
            nights: Days::default(),
        });
        if !part.is_same(from, to) {
            (part.from, part.nights) = (from, Days::default());
        }
        part.to = to;
        part.nights.0.insert(day);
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
