//! One night in memory: read what the user did, build, commit, and try again when either says no (V2.5 D3 WR).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Map, Value};
use svapna_memory::{
    Action, CodeRef, CommitId, Date, Line, LineCommit, MemoryError, MemoryPath, MemoryReader,
    NodeId, PathKind, Problem, RedactionValues, RefResults, RefState, Scope, TreeView, WriteInputs,
    new_refs,
};
use svapna_store::{ProjectId, rfc3339_utc};

use super::build::{Built, Earlier, Given, applied, build};
use super::draft::path_of;
use super::op::{Decisions, OpKey, OpKind};
use super::places::places_at;
use super::shelf::Shelf;
use super::told::WaitsFor;
use crate::Current;
use crate::change::{Change, Event};
use crate::commit::{Committed, MemoryChanges, Night};
use crate::error::DreamError;
use crate::ledger::Ledger;
use crate::night::night_of;
use crate::reading::item_id;
use crate::run::{Run, Trace};
use crate::scores::{
    Answers, Did, gave, is_users, pinned_in, scopes_changed, to_look_at, user_acts,
};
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

    /// How a project's code references stand, one state for each in order, within the project's own time limit; none of them when its folder can't be asked (D7 ST1).
    fn look_at(&self, project: &ProjectId, memory: CommitId, refs: &[CodeRef]) -> Vec<RefState>;

    /// The note's fields; it must not call dream state or memory, which would wait for itself.
    fn note(&self, built: &Built) -> Option<Map<String, Value>>;
}

/// Memory right before and right after a run's own commit.
type Around<'a> = (&'a dyn TreeView, &'a dyn TreeView);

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
    /// The commit up to which what they did counts for the scores; none before the first look.
    acts_to: Option<CommitId>,
    earlier: Earlier,
    /// The run's own commit with the one before it, once it is there.
    own: Option<(CommitId, CommitId)>,
    /// Tonight's looks at code; none before they were made.
    looks: Option<Vec<Answers>>,
    before_fresh: Option<BTreeMap<(Scope, NodeId), bool>>,
    /// Whether the places from before a fresh start are known.
    has_places: bool,
    /// Where memory's history begins for a ledger that is new beside it, before the line that says so is written.
    begins: Option<CommitId>,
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
            acts_to: None,
            earlier: Earlier::None,
            own: None,
            looks: None,
            before_fresh: None,
            has_places: false,
            begins: None,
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

pub(super) fn deadline() -> Instant {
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
        self.read_places(&reader, base)?;
        self.read_users(&reader, base)?;
        self.read_acts(&reader, base)?;
        self.read_gave()?;
        self.read_started()?;
        let tree = reader.tree_view(base, deadline())?;
        let values = self.lent.values();
        let values = values.ok_or(DreamError::SecretsUnavailable)?;
        let around = match self.own {
            Some((before, own)) => Some((
                reader.tree_view(before, deadline())?,
                reader.tree_view(own, deadline())?,
            )),
            None => None,
        };
        let around = around
            .as_ref()
            .map(|(before, own)| -> Around<'_> { (before, own) });
        // As the days are, so that a hidden memory of the run's own commit is found again (WR13).
        match (self.own, around) {
            (Some((before, _)), Some((tree, _))) => self.look(before, tree)?,
            _ => self.look(base, &tree)?,
        }
        self.prepare(&reader, base, (&tree, around), &values)?;
        let mut last = None;
        let committed = self.run.commit_with(base, |now| {
            let knows = |key: &str| now.knows(key);
            let given = self.given(&values, &knows, around);
            let built = build(now.state, &tree, &self.decisions, &given)?;
            let memory = (!built.files.is_empty()).then(|| MemoryChanges {
                changes: built.files.clone(),
                inputs: WriteInputs {
                    values: values.clone(),
                    refs: self.refs.clone(),
                },
            });
            let mut changes = built.changes.clone();
            changes.extend(self.dreamed(&built));
            let night = Night {
                changes,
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

    fn given<'a>(
        &'a self,
        values: &'a RedactionValues,
        knows: &'a dyn Fn(&str) -> bool,
        around: Option<Around<'a>>,
    ) -> Given<'a> {
        static NOTHING: BTreeMap<(Scope, NodeId), bool> = BTreeMap::new();
        Given {
            values,
            refs: self.refs.as_ref(),
            refused: &self.refused,
            without_memory: self.without_memory,
            earlier: self.earlier.clone(),
            before_fresh: self.before_fresh.as_ref().unwrap_or(&NOTHING),
            knows,
            around,
        }
    }

    /// The line about a run that changed memory (D8 RE2).
    fn dreamed(&self, built: &Built) -> Option<Change> {
        let facts = self.decisions.facts.as_ref()?;
        let scopes = built.lists.clone()?;
        Some(Change::Event {
            key: format!("dreamed:{}", self.run.id),
            event: Event::Dreamed {
                model: facts.model.clone(),
                logic: self.decisions.dream_logic.parse().unwrap_or_default(),
                scopes,
            },
        })
    }

    fn day_of(&self, time: Option<SystemTime>) -> Date {
        let clock = &self.run.permit.0.clock;
        let day = time.and_then(|time| Date::parse(&clock.local_day(time)));
        day.unwrap_or_else(|| self.decisions.day.clone())
    }

    /// Reads the commits since the last look: what the user did in them counts (WR6), and one may be this run's (WR13).
    fn read_users(&mut self, reader: &MemoryReader, head: CommitId) -> Result<(), DreamError> {
        let line = reader.commits_since(self.read_to, head, deadline())?;
        for commit in line.commits.iter().rev() {
            let is_own = commit.trailers.dream_run.as_ref() == Some(&self.run.id);
            let counts = self.decisions.facts.is_none() && is_users(commit);
            let Some(before_id) = commit.before.filter(|_| is_own || counts) else {
                continue;
            };
            let before = reader.tree_view(before_id, deadline())?;
            let after = reader.tree_view(commit.id, deadline())?;
            if is_own {
                self.earlier = Earlier::Made(applied(&self.decisions, &before, &after)?);
                self.own = Some((before_id, commit.id));
            } else {
                let acts = user_acts(commit, &self.day_of(commit.time), &before, &after)?;
                let placed = acts.into_iter().filter(|act| act.did == Did::Placed);
                let placed = placed.map(|act| Change::Event {
                    key: format!("placedByUser:{}:{}", act.node, act.commit),
                    event: Event::PlacedByUser {
                        node: act.node,
                        day: act.day,
                    },
                });
                self.decisions.events.extend(placed);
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

    /// Reads once which places in memory are the user's: on the first night after a fresh start, and on the first of a new ledger beside a memory that dreams have changed, whose own ledger was deleted (D1 SF3).
    fn read_places(&mut self, reader: &MemoryReader, head: CommitId) -> Result<(), DreamError> {
        if self.has_places {
            return Ok(());
        }
        let state = self.run.permit.0.glance().state()?;
        let ledger = &state.ledger;
        let base = match &ledger.fresh {
            Some(fresh) => Some(fresh.base),
            None if ledger.committed.is_empty() => {
                let line = reader.whole_line(head, deadline())?;
                // The run's own commit may be there already, before the ledger has heard of it.
                let is_older = |one: &&LineCommit| {
                    let run = one.trailers.dream_run.as_ref();
                    run.is_some_and(|run| *run != self.run.id)
                };
                let newest = line.commits.iter().find(is_older);
                newest.map(|one| one.id)
            }
            None => None,
        };
        self.begins = base;
        if let Some(base) = base {
            let mark = Event::PlacesRead { base };
            let key = format!("placesRead:{base}");
            let is_known = self.run.permit.0.call("places", |desk| {
                desk.seen(|now: &Current<'_>| now.knows(&key))
            })?;
            if !is_known {
                let places = places_at(reader, base, &|time| self.day_of(time))?;
                self.decisions.events.extend(places);
                self.decisions
                    .events
                    .push(Change::Event { key, event: mark });
            }
        }
        self.has_places = true;
        Ok(())
    }

    /// Reads what the user did since the last dream that changed memory, or since dreams were started fresh, up to the run's own commit (D7 US1, D8 RE4).
    fn read_acts(&mut self, reader: &MemoryReader, head: CommitId) -> Result<(), DreamError> {
        let head = self.own.map_or(head, |(before, _)| before);
        let is_first = self.acts_to.is_none();
        if self.decisions.facts.is_none() || self.acts_to == Some(head) {
            return Ok(());
        }
        let mut line = match self.acts_to {
            Some(to) => reader.commits_since(to, head, deadline())?,
            None => self.since_last_day(reader, head)?,
        };
        let state = self.run.permit.0.glance().state()?;
        let fresh = state.ledger.fresh.as_ref().map(|fresh| fresh.base);
        let start = fresh.or(state.ledger.begun).or(self.begins);
        if let Some(at) = line.commits.iter().position(|one| Some(one.id) == start) {
            line.commits.truncate(at);
        }
        let users: Vec<_> = line
            .commits
            .iter()
            .rev()
            .filter(|one| is_users(one))
            .collect();
        let users: Vec<_> = users
            .into_iter()
            .filter_map(|commit| Some((commit, commit.before?)))
            .collect();
        if is_first && let Some(facts) = &mut self.decisions.facts {
            let start = users.first().map_or(head, |(_, before)| *before);
            facts.pinned = pinned_in(&reader.tree_view(start, deadline())?)?;
        }
        let mut last = None;
        for (commit, before_id) in users {
            let before = match last.take() {
                Some((id, tree)) if id == before_id => tree,
                _ => reader.tree_view(before_id, deadline())?,
            };
            let after = reader.tree_view(commit.id, deadline())?;
            let acts = user_acts(commit, &self.day_of(commit.time), &before, &after)?;
            let scopes = scopes_changed(&before, &after)?;
            if let Some(time) = commit.time.filter(|_| !scopes.is_empty()) {
                self.decisions.events.push(Change::Event {
                    key: format!("userChanged:{}", commit.id),
                    event: Event::UserChanged {
                        time: rfc3339_utc(time),
                        scopes,
                    },
                });
            }
            if let Some(facts) = &mut self.decisions.facts {
                facts.acts.extend(acts);
            }
            last = Some((commit.id, after));
        }
        self.acts_to = Some(head);
        Ok(())
    }

    /// The commits since the last dream that changed memory, and those from the day of that dream's night on: it didn't look at that day as one that has ended (D7 OD1).
    fn since_last_day(&self, reader: &MemoryReader, head: CommitId) -> Result<Line, DreamError> {
        let since = |head| reader.commits_since_dream(head, Some(&self.run.id), deadline());
        let mut line = since(head)?;
        let is_dream = |one: &LineCommit| {
            let run = one.trailers.dream_run.as_ref();
            run.is_some() && run != Some(&self.run.id)
        };
        let Some(dream) = line.commits.last().filter(|last| is_dream(last)) else {
            return Ok(line);
        };
        let clock = &self.run.permit.0.clock;
        let night = |one: &LineCommit| night_of(&**clock, one.time?);
        let Some(day) = night(dream) else {
            return Ok(line);
        };
        let mut next = dream.before;
        while let Some(before) = next.take() {
            let more = since(before)?;
            next = more.commits.last().and_then(|last| {
                let goes_on = is_dream(last) && night(last).as_ref() == Some(&day);
                last.before.filter(|_| goes_on)
            });
            let own = more.commits.into_iter();
            line.commits
                .extend(own.filter(|one| self.day_of(one.time) >= day));
        }
        Ok(line)
    }

    /// Reads from the ledger what each task gave the memories that new words of the user contradict; on other nights nobody asks (D7 PT4).
    fn read_gave(&mut self) -> Result<(), DreamError> {
        let Some(facts) = &mut self.decisions.facts else {
            return Ok(());
        };
        if facts.said.is_empty() || !facts.gave.is_empty() {
            return Ok(());
        }
        let said = &facts.said;
        let read = self.run.permit.0.call("gave", |desk| {
            desk.seen(|now| {
                let is_new = |node: &NodeId, by: &str| {
                    let (node, by) = (node.clone(), by.to_owned());
                    let own = Event::Contradicted { node, by }.own_key();
                    own.is_none_or(|key| !now.knows(&key))
                };
                let new = said.iter().filter(|said| is_new(&said.node, &said.by));
                let new: BTreeSet<NodeId> = new.map(|said| said.node.clone()).collect();
                let mut lines = Vec::new();
                if !new.is_empty() {
                    Ledger::each(now.folders, |key, _, event| {
                        if event.node().is_some_and(|node| new.contains(node)) {
                            lines.push((key, event));
                        }
                    })?;
                }
                Ok::<_, DreamError>(gave(&lines, &new))
            })?
        });
        facts.gave = read?;
        Ok(())
    }

    /// Finds in the ledger when the older tasks started that say something of a memory tonight, since their text may have changed (D7 US3).
    fn read_started(&mut self) -> Result<(), DreamError> {
        let Some(facts) = &mut self.decisions.facts else {
            return Ok(());
        };
        let marks = facts.marks.iter().filter_map(|mark| match mark {
            Event::NotWorking { task, .. } | Event::Missed { task, .. } => Some(task),
            _ => None,
        });
        let unknown = marks.filter(|task| !facts.started.contains_key(*task));
        let unknown: BTreeSet<String> = unknown.cloned().collect();
        if unknown.is_empty() {
            return Ok(());
        }
        let started = &mut facts.started;
        self.run.permit.0.call("started", |desk| {
            desk.seen(|now| {
                Ledger::each(now.folders, |_, _, event| {
                    if let Event::Seen {
                        task, started: at, ..
                    } = event
                        && unknown.contains(&task)
                    {
                        started.insert(task, at);
                    }
                })
            })?
        })
    }

    /// Looks once whether the code that memories name is still there, with no lock held; what changed since then doesn't count (D7 ST1).
    fn look(&mut self, base: CommitId, tree: &dyn TreeView) -> Result<(), DreamError> {
        if self.decisions.facts.is_none() {
            return Ok(());
        }
        let tonight = Shelf::read(base, tree)?;
        if self.looks.is_none() {
            let state = self.run.permit.0.glance().state()?;
            let mut ledger = state.ledger.clone();
            for change in &self.decisions.events {
                if let Change::Event { key, event } = change
                    && ledger.takes(event)
                {
                    ledger.add(key, event.clone(), self.decisions.at.as_str());
                }
            }
            let days = ledger.days.iter();
            let days = days.map(|(project, days)| (project.clone(), days.0.clone()));
            let asked = to_look_at(&tonight, &ledger, &days.collect(), &self.decisions.day);
            let answers = asked.into_iter().map(|asked| {
                let states = self.lent.look_at(&asked.project, base, &asked.refs());
                asked.answers(&states)
            });
            self.looks = Some(answers.collect());
        }
        let looks = self.looks.iter().flatten();
        let looks = looks
            .filter_map(|answers| answers.event(&tonight))
            .collect();
        if let Some(facts) = &mut self.decisions.facts {
            facts.looks = looks;
        }
        Ok(())
    }

    /// What is found out once, before the first commit is tried: the old bench, the ids of new indexes and the code references (WR2, WR3, WR11).
    fn prepare(
        &mut self,
        reader: &MemoryReader,
        base: CommitId,
        (tree, around): (&dyn TreeView, Option<Around<'_>>),
        values: &RedactionValues,
    ) -> Result<(), DreamError> {
        if self.refs.is_some() {
            return Ok(());
        }
        let state = self.run.permit.0.glance().state()?;
        let old = before_fresh(reader, base, tree.files().keys(), &state)?;
        let list = self.decisions.list.iter();
        let mut scopes: BTreeSet<_> = list.map(|d| d.op.subject().0.clone()).collect();
        scopes.extend(old.keys().map(|(scope, _)| scope.clone()));
        self.before_fresh = Some(old);
        let first = loop {
            for scope in std::mem::take(&mut scopes) {
                let ids = self.index_ids(reader, base, &scope)?;
                self.decisions.index_ids.insert(scope, ids);
            }
            let first = self.run.permit.0.call("first", |desk| {
                desk.seen(|now: &Current<'_>| {
                    let knows = |key: &str| now.knows(key);
                    let given = self.given(values, &knows, around);
                    build(now.state, tree, &self.decisions, &given)
                })
            })??;
            // Which operations the scores ask for is only known now.
            let waiting = first.waiting.iter();
            let waiting = waiting.filter(|(_, why)| *why == WaitsFor::NoIds);
            let waiting = waiting.map(|((_, _, scope), _)| scope.clone());
            scopes.extend(waiting.filter(|scope| !self.decisions.index_ids.contains_key(scope)));
            if scopes.is_empty() {
                break first;
            }
        };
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
        let files = Shelf::read(base, &reader.tree_view(base, deadline())?)?;
        let mut ids = BTreeSet::new();
        for turn in 0..INDEX_IDS {
            let seed = format!("i:{}:{}:{turn}", self.run.id(), scope.text());
            // The same night played again gives the same bytes (WR2).
            let is_buried = |id: &NodeId| files.stones().any(|stone| stone.id == *id);
            let in_use = |id: &NodeId| ids.contains(id) || files.has(id) || is_buried(id);
            let new = item_id(&seed, in_use);
            ids.extend(new);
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
        for key in &built.asked {
            let waits = built.waiting.iter().any(|(waiting, _)| waiting == key);
            let place = match (built.touched.contains_key(key), waits) {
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
pub(crate) fn before_fresh<'a>(
    reader: &MemoryReader,
    head: CommitId,
    files: impl Iterator<Item = &'a MemoryPath>,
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
    let unknown: Vec<_> = files.filter(is_unknown).collect();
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
