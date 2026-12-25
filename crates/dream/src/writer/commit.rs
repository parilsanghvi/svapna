//! One night in memory: read what the user did, build, commit, and try again when either says no (V2.5 D3 WR).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use svapna_memory::{
    Action, CodeRef, CommitId, Date, MemoryError, MemoryPath, MemoryReader, NodeId, PathKind,
    Problem, RedactionValues, RefResults, Scope, TreeView, WriteInputs, new_refs,
};
use svapna_store::ProjectId;

use super::build::{Built, Earlier, Given, applied, build};
use super::draft::path_of;
use super::moves::{is_users, user_changes};
use super::op::{Decisions, OpKey, OpKind};
use super::told::WaitsFor;
use crate::commit::{Committed, MemoryChanges, Night};
use crate::error::DreamError;
use crate::run::{Run, Trace};
use crate::state::State;
use crate::text::Text as _;

/// How often the night is built again after the user changed memory, and how often after the checker refused it (WR6, WR7).
const MORE: usize = 5;
/// How long the reads of one attempt may take.
const READS: Duration = Duration::from_secs(60);
/// How many ids each scope gets for new indexes (WR2).
const INDEX_IDS: usize = 10;
const IDS: &str = "ids";

/// What a night needs from the program around it (WR3, WR9, H11).
pub trait Lent {
    /// The values no memory may hold, as they are now; none when that can't be told.
    fn values(&self) -> Option<RedactionValues>;

    /// Looks for the code references in the user's projects, all within one deadline; svapna holds no lock meanwhile.
    fn look_up(&self, refs: Vec<(ProjectId, CodeRef)>) -> RefResults;

    /// The note's fields; it must not call dream state or memory, which would wait for itself.
    fn note(&self, built: &Built) -> Option<Map<String, Value>>;
}

/// How a night ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightEnd {
    /// Everything is in place.
    Applied,
    /// There was nothing to change and nothing to say; the run has ended.
    Empty,
    /// The user kept changing memory, so nothing happened; the run is still open, to be tried again in an hour.
    Later,
}

/// What is known so far, over all attempts.
struct Attempts<'a> {
    run: &'a Run,
    lent: &'a dyn Lent,
    decisions: Decisions,
    /// The commit up to which the user's changes were read.
    read_to: CommitId,
    earlier: Earlier,
    before_fresh: Option<BTreeMap<(Scope, NodeId), bool>>,
    refs: Option<RefResults>,
    refused: BTreeMap<OpKey, String>,
    without_memory: bool,
    stale: usize,
    rounds: usize,
}

impl Run {
    /// Makes the night happen: `decisions` become one commit of memory and one change of dream state, or nothing does (WR1).
    /// # Errors
    /// Any [`DreamError`] but `Busy` and `NotAllowed`; after every one but `Unapplied` and `Ended` nothing has happened and the run is still open.
    pub fn commit_night(
        &self,
        decisions: Decisions,
        lent: &dyn Lent,
    ) -> Result<NightEnd, DreamError> {
        let mut attempts = Attempts {
            run: self,
            lent,
            read_to: decisions.base,
            decisions,
            earlier: Earlier::None,
            before_fresh: None,
            refs: None,
            refused: BTreeMap::new(),
            without_memory: false,
            stale: 0,
            rounds: 0,
        };
        loop {
            if let Some(end) = attempts.once()? {
                return Ok(end);
            }
        }
    }
}

fn deadline() -> Instant {
    Instant::now() + READS
}

impl Attempts<'_> {
    /// One attempt; none when there has to be another.
    fn once(&mut self) -> Result<Option<NightEnd>, DreamError> {
        let shared = &self.run.permit.0;
        let base = shared.call("night", |desk| {
            desk.settled()?;
            desk.still_open(&self.run.id)?;
            desk.memory_ok()
        })?;
        let reader = shared.memory.reader();
        self.read_users(&reader, base)?;
        let tree = reader.tree_view(base, deadline())?;
        let values = self.lent.values();
        let values = values.ok_or(DreamError::SecretsUnavailable)?;
        self.prepare(&reader, base, &tree, &values)?;
        let mut last = None;
        let committed = self.run.commit_with(base, |state| {
            let built = build(state, &tree, &self.decisions, &self.given(&values))?;
            let memory = (!built.files.is_empty()).then(|| MemoryChanges {
                changes: built.files.clone(),
                inputs: WriteInputs {
                    values: values.clone(),
                    refs: self.refs.clone(),
                },
            });
            let night = Night {
                changes: built.changes.clone(),
                memory,
                note: self.lent.note(&built),
            };
            last = Some(built);
            Ok(night)
        });
        let built = last.unwrap_or_default();
        let end = match committed {
            Ok(Committed::Applied) => NightEnd::Applied,
            Ok(Committed::Empty) => NightEnd::Empty,
            Err(DreamError::Memory(MemoryError::StaleBase { .. })) if self.stale < MORE => {
                self.stale += 1;
                return Ok(None);
            }
            Err(DreamError::Memory(MemoryError::StaleBase { .. })) => NightEnd::Later,
            Err(DreamError::Memory(MemoryError::CheckFailed { problems })) => {
                self.take_out(&problems, &built);
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        self.log(end, &built);
        Ok(Some(end))
    }

    fn given<'a>(&'a self, values: &'a RedactionValues) -> Given<'a> {
        static NOTHING: BTreeMap<(Scope, NodeId), bool> = BTreeMap::new();
        Given {
            values,
            refs: self.refs.as_ref(),
            refused: &self.refused,
            without_memory: self.without_memory,
            earlier: self.earlier.clone(),
            before_fresh: self.before_fresh.as_ref().unwrap_or(&NOTHING),
        }
    }

    /// Reads the commits since the last look: what the user did in them counts (WR6), and one may be this run's (WR13).
    fn read_users(&mut self, reader: &MemoryReader, head: CommitId) -> Result<(), DreamError> {
        let line = reader.commits_since(self.read_to, head, deadline())?;
        for commit in line.commits.iter().rev() {
            let is_own = commit.trailers.dream_run.as_ref() == Some(&self.run.id);
            let Some(before) = commit.before.filter(|_| is_own || is_users(commit)) else {
                continue;
            };
            let before = reader.tree_view(before, deadline())?;
            let after = reader.tree_view(commit.id, deadline())?;
            if is_own {
                self.earlier = Earlier::Made(applied(&self.decisions, &before, &after)?);
            } else {
                let clock = &self.run.permit.0.clock;
                let day = commit.time.map(|time| clock.local_day(time));
                let day = day.and_then(|day| Date::parse(&day));
                let day = day.unwrap_or_else(|| self.decisions.day.clone());
                let events = user_changes(commit, &day, &before, &after)?;
                self.decisions.events.extend(events);
            }
        }
        if let Some(odd) = line.odd
            && self.earlier == Earlier::None
        {
            tracing::warn!(run = %self.run.id, reason = %odd, "nobody can say whether a dream run has written memory");
            self.earlier = Earlier::Unclear;
        }
        self.read_to = head;
        Ok(())
    }

    /// What is found out once, before the first commit is tried: the old bench, the ids of new indexes and the code references (WR2, WR3, WR11).
    fn prepare(
        &mut self,
        reader: &MemoryReader,
        base: CommitId,
        tree: &dyn TreeView,
        values: &RedactionValues,
    ) -> Result<(), DreamError> {
        if self.refs.is_some() {
            return Ok(());
        }
        let state = self.run.permit.0.glance().state()?;
        let old = before_fresh(reader, base, tree, &state)?;
        let list = self.decisions.list.iter();
        let mut scopes: BTreeSet<_> = list.map(|d| d.op.subject().0.clone()).collect();
        scopes.extend(old.keys().map(|(scope, _)| scope.clone()));
        self.before_fresh = Some(old);
        for scope in scopes {
            let ids = self.index_ids(reader, base, &scope)?;
            self.decisions.index_ids.insert(scope, ids);
        }
        let first = build(&state, tree, &self.decisions, &self.given(values))?;
        let new = new_refs(&first.files, tree, values, Some(Action::Dream));
        self.refs = Some(if new.is_empty() {
            RefResults::default()
        } else {
            self.lent.look_up(new)
        });
        Ok(())
    }

    /// The scope's ids for new indexes: a resumed run uses the ones it drew (WR2).
    fn index_ids(
        &self,
        reader: &MemoryReader,
        base: CommitId,
        scope: &Scope,
    ) -> Result<Vec<NodeId>, DreamError> {
        let key = format!("indexIds:{}", scope.text());
        if let Some(stored) = self.run.stored(Trace::Debates, &key)? {
            let ids = stored.get(IDS).and_then(Value::as_array).into_iter();
            let ids = ids.flatten().filter_map(Value::as_str);
            return Ok(ids.filter_map(NodeId::parse).collect());
        }
        let mut ids = BTreeSet::new();
        while ids.len() < INDEX_IDS {
            ids.insert(reader.new_id(base, deadline())?);
        }
        let list = ids.iter().map(|id| Value::String(id.to_string())).collect();
        let fields = Map::from_iter([(IDS.to_owned(), Value::Array(list))]);
        self.run.append(Trace::Debates, &key, &[], fields)?;
        Ok(ids.into_iter().collect())
    }

    /// Takes out what the checker refused; when that can't be told, the night goes on without memory (WR7).
    fn take_out(&mut self, problems: &[Problem], built: &Built) {
        let known = self.refused.len();
        self.rounds += 1;
        for problem in problems.iter().filter(|p| p.code != "moreProblems") {
            let mut is_named = false;
            for (key, places) in &built.touched {
                let mut places = places.iter();
                if places
                    .any(|(scope, kind, id)| *path_of(scope, *kind, id).as_str() == problem.path)
                {
                    is_named = true;
                    let code = problem.code.to_owned();
                    self.refused.entry(key.clone()).or_insert(code);
                }
            }
            self.without_memory |= !is_named;
        }
        self.without_memory |= self.refused.len() == known || self.rounds > MORE;
    }

    /// The one line of a night (I): counts and names, never a memory's text.
    fn log(&self, end: NightEnd, built: &Built) {
        let mut counts: BTreeMap<OpKind, [usize; 3]> = BTreeMap::new();
        for decision in &self.decisions.list {
            let key = decision.op.key();
            let waits = built.waiting.iter().any(|(waiting, _)| *waiting == key);
            let place = match (built.touched.contains_key(&key), waits) {
                (true, _) => 0,
                (false, true) => 1,
                (false, false) => 2,
            };
            counts.entry(key.0).or_default()[place] += 1;
        }
        let mut ops = String::new();
        for (kind, [applied, waiting, left_out]) in counts {
            let _ = write!(ops, "{kind:?} {applied}/{waiting}/{left_out} ");
        }
        let why: BTreeSet<_> = built.waiting.iter().map(|(_, why)| why.as_str()).collect();
        let codes = built.waiting.iter().filter_map(|(_, why)| match why {
            WaitsFor::Refused(code) => Some(code.as_str()),
            _ => None,
        });
        let codes: BTreeSet<_> = codes.collect();
        let faults: BTreeSet<_> = built.faults.iter().map(|(_, what)| *what).collect();
        tracing::info!(
            run = %self.run.id,
            ?end,
            ops = ops.trim_end(),
            files = built.files.len(),
            stale = self.stale,
            rounds = self.rounds,
            without_memory = self.without_memory,
            waits = ?why,
            refused = ?codes,
            faults = ?faults,
            "a night was worked out: applied/waiting/left out for each operation"
        );
    }
}

/// The files on the bench from before a fresh start that dream state knows nothing of, each with whether it was ever live (D1 SF5).
fn before_fresh(
    reader: &MemoryReader,
    head: CommitId,
    tree: &dyn TreeView,
    state: &State,
) -> Result<BTreeMap<(Scope, NodeId), bool>, DreamError> {
    let mut found = BTreeMap::new();
    let Some(fresh) = &state.ledger.fresh else {
        return Ok(found);
    };
    let is_unknown = |path: &&MemoryPath| {
        let known = state.ledger.nodes.get(path.id());
        path.kind() == PathKind::Bench
            && known.is_none_or(|node| node.approved.is_none() && node.bench.is_none())
    };
    let unknown: Vec<_> = tree.files().keys().filter(is_unknown).collect();
    if unknown.is_empty() {
        return Ok(found);
    }
    let old = match reader.read_tree(fresh.base, deadline()) {
        Ok(old) => old,
        // Memory was started fresh too, so nothing in it is that old.
        Err(MemoryError::Unreadable { .. } | MemoryError::NotFound { .. }) => return Ok(found),
        Err(error) => return Err(error.into()),
    };
    for path in unknown {
        if old.files.contains_key(path) {
            let (scope, id) = (path.scope().clone(), path.id().clone());
            let live = MemoryPath::node(scope.clone(), id.clone());
            let history = reader.history(head, &live, 1, deadline())?;
            found.insert((scope, id), !history.entries.is_empty());
        }
    }
    Ok(found)
}
