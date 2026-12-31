//! What the user sees of dreams, worked out from dream state and memory as they are now; nothing here changes a file but a yes and a mark (V2.5 D10a SM).

mod chat;
mod decide;
mod items;
mod learnings;
mod marks;
mod notes;
mod reject;
mod report;
mod run;
mod source;
mod undo;

use std::collections::BTreeSet;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use svapna_memory::{CommitId, Date, Kind, MemoryReader, NodeId, RedactionValues, Scope};
use svapna_protocol::{DreamRefusal, MemoryKind};
use svapna_store::ProjectId;

use crate::change::BenchState;
use crate::grouping::{Candidate, Rejected, Standing, pointer_title};
use crate::labels::day_of;
use crate::note::{Need, What};
use crate::scores::{Did, is_users, user_acts};
use crate::state::{LedgerState, NodeState, State};
use crate::text::Text as _;
use crate::writer::{Asking, Shelf, before_fresh, needs};
use crate::{DreamError, DreamState};

pub use chat::has_chat;
pub(crate) use decide::rest_of_yes;
pub use reject::Judged;
pub use report::report;
pub(crate) use source::is_from;
pub use undo::Undoing;
pub(crate) use undo::hashes_of;

/// The most entries of one answer (SM2).
const MOST: usize = 200;
/// The most bytes of texts in one answer, well under what a window takes at once.
const MOST_BYTES: usize = 3 * 1024 * 1024;

/// Why a method gives nothing.
#[derive(Debug)]
pub enum Refused {
    /// The params haven't the method's form.
    InvalidParams,
    /// No project can have this id.
    UnknownProject,
    /// No run with this id is over.
    UnknownRun,
    /// Nothing dreams know has this id.
    UnknownLearning,
    /// It doesn't wait for the user's yes.
    NotWaiting,
    /// Its text isn't the one the user read; memory is at this commit now.
    StaleBase(CommitId),
    /// Memory has no such file.
    UnknownMemory,
    /// The memory is deleted.
    DeletedMemory,
    /// Memory can't be read now, and nothing is said without it.
    NoMemory,
    /// The values that may go nowhere can't be read.
    NoSecrets,
    /// Any other reason of a dream method.
    Because(DreamRefusal),
    /// Dream state or memory failed.
    Failed(DreamError),
}

impl From<DreamRefusal> for Refused {
    fn from(why: DreamRefusal) -> Self {
        Self::Because(why)
    }
}

impl From<DreamError> for Refused {
    fn from(error: DreamError) -> Self {
        Self::Failed(error)
    }
}

/// Memory at one commit, as the app was last shown it; it goes with the next commit.
pub(crate) struct Kept {
    shelf: Shelf,
    /// The fresh start before which nothing counts.
    fresh: Option<CommitId>,
    /// What the user reworded, restored or gave other code since the last dream, by the key of the line that the next dream writes for it.
    acts: Vec<(String, NodeId, Did)>,
}

/// What a method shows memory with.
#[derive(Clone, Copy)]
pub struct Lens<'a> {
    /// Memory's reader and the commit svapna trusts; none while memory can't be read, and then no title is sent (NO4).
    pub memory: Option<(&'a MemoryReader, CommitId)>,
    /// The values that may go nowhere; none when they can't be read, and then no text is sent.
    pub values: Option<&'a RedactionValues>,
    /// Until when memory may be read.
    pub deadline: Instant,
}

/// Dream state and memory as one method sees them.
pub struct View<'a> {
    dreams: &'a DreamState,
    state: Arc<State>,
    kept: Option<Arc<Kept>>,
    /// The memories whose older marks say nothing any more (D7 US3).
    cleared: BTreeSet<NodeId>,
    /// Those whose code the user changed.
    recoded: BTreeSet<NodeId>,
    lens: Lens<'a>,
}

impl DreamState {
    /// Looks at everything once, for one method.
    /// # Errors
    /// `Unavailable`, `Io`, or `Memory` when a read of memory failed that may work later.
    pub fn view<'a>(&'a self, lens: Lens<'a>) -> Result<View<'a>, DreamError> {
        let state = self.read()?;
        let kept = lens.memory.map(|at| self.shown(&state, at, lens.deadline));
        let kept = kept.transpose()?;
        let (mut cleared, mut recoded) = (BTreeSet::new(), BTreeSet::new());
        if let Some(kept) = kept.as_ref().filter(|kept| !kept.acts.is_empty()) {
            self.look(|now| {
                for (_, id, did) in kept.acts.iter().filter(|(key, ..)| !now.knows(key)) {
                    let to = if *did == Did::Recoded {
                        &mut recoded
                    } else {
                        &mut cleared
                    };
                    to.insert(id.clone());
                }
            })?;
        }
        Ok(View {
            dreams: self,
            state,
            kept,
            cleared,
            recoded,
            lens,
        })
    }

    fn shown(
        &self,
        state: &State,
        (reader, head): (&MemoryReader, CommitId),
        deadline: Instant,
    ) -> Result<Arc<Kept>, DreamError> {
        let fresh = state.ledger.fresh.as_ref().map(|fresh| fresh.base);
        let kept = self.shown.lock();
        let kept = kept.unwrap_or_else(PoisonError::into_inner).clone();
        let kept = kept.filter(|kept| kept.shelf.commit() == head && kept.fresh == fresh);
        if let Some(kept) = kept {
            return Ok(kept);
        }
        let files = Shelf::read(head, &reader.tree_view(head, deadline)?)?;
        let acts = self.acts(reader, (head, fresh), deadline)?;
        let kept = Arc::new(Kept {
            shelf: files,
            fresh,
            acts,
        });
        let mut place = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        *place = Some(Arc::clone(&kept));
        Ok(kept)
    }

    /// What the user did since the last dream that takes an older mark away.
    fn acts(
        &self,
        reader: &MemoryReader,
        (head, fresh): (CommitId, Option<CommitId>),
        deadline: Instant,
    ) -> Result<Vec<(String, NodeId, Did)>, DreamError> {
        let clock = &*self.shared.clock;
        let mut acts = Vec::new();
        let line = reader.commits_since_dream(head, None, deadline)?;
        let since = line.commits.iter();
        let since = since.take_while(|commit| Some(commit.id) != fresh);
        for commit in since.filter(|commit| is_users(commit)) {
            let (Some(before), Some(day)) = (
                commit.before,
                commit.time.and_then(|time| day_of(clock, time)),
            ) else {
                continue;
            };
            let before = reader.tree_view(before, deadline)?;
            let after = reader.tree_view(commit.id, deadline)?;
            for act in user_acts(commit, &day, &before, &after)? {
                let kind = match act.did {
                    Did::Reworded | Did::Restored { .. } => "cleared",
                    Did::Recoded => "codeChanged",
                    _ => continue,
                };
                let key = format!("{kind}:{}:{}", act.node, act.commit);
                acts.push((key, act.node, act.did));
            }
        }
        Ok(acts)
    }
}

/// A title now, and whether its memory isn't there any more.
type Titled = (Option<String>, Option<bool>);

impl View<'_> {
    /// Dream state itself, and what was read of it.
    pub(crate) fn whole(&self) -> (&DreamState, &State) {
        (self.dreams, &self.state)
    }

    fn ledger(&self) -> &LedgerState {
        &self.state.ledger
    }

    fn known(&self, id: &NodeId) -> Option<&NodeState> {
        self.state.ledger.nodes.get(id)
    }

    pub(crate) fn shelf(&self) -> Option<&Shelf> {
        self.kept.as_ref().map(|kept| &kept.shelf)
    }

    fn commit(&self) -> Option<String> {
        self.shelf().map(|files| files.commit().to_string())
    }

    /// The day it is now.
    fn today(&self) -> Option<Date> {
        let clock = &*self.dreams.shared.clock;
        day_of(clock, clock.now())
    }

    fn holds_secret(&self, text: &str) -> bool {
        let values = self.lens.values;
        values.is_none_or(|values| !values.names_in(text).is_empty())
    }

    /// A text, unless it holds a secret (SK1).
    fn text(&self, text: &str) -> Option<String> {
        (!self.holds_secret(text)).then(|| text.to_owned())
    }

    /// The title of a memory as it is called now (NO4).
    fn title(&self, id: &NodeId) -> Titled {
        let Some(files) = self.shelf() else {
            return (None, None);
        };
        match files.find(id) {
            Some((_, _, node)) => (self.text(&node.title), None),
            None => match self.candidate(id) {
                Some((_, candidate)) => (self.text(&candidate_title(&candidate)), None),
                None => (None, Some(true)),
            },
        }
    }

    /// The title of what a night took away: its tombstone has it once it is deleted (NO4).
    fn title_or_buried(&self, id: &NodeId) -> Titled {
        let (title, gone) = self.title(id);
        match self.shelf().and_then(|files| files.buried(id)) {
            Some((_, tombstone)) if gone.is_some() => (self.text(&tombstone.title), None),
            _ => (title, gone),
        }
    }

    /// Where a memory or a candidate is.
    fn scope(&self, id: &NodeId) -> Option<String> {
        let found = self.shelf().and_then(|files| files.find(id));
        let found = found.map(|(scope, ..)| scope);
        let candidate = || self.candidate(id).map(|(scope, _)| scope);
        found.or_else(candidate).map(scope_word)
    }

    /// What dream state keeps of it as a candidate, or beside its memory on the bench.
    fn candidate(&self, id: &NodeId) -> Option<(&Scope, Candidate)> {
        let mut all = self.state.candidates.iter();
        all.find_map(|(scope, items)| Some((scope, Candidate::read(id, items.get(id)?)?)))
    }

    /// The title of what the user rejected before and was said again: its memory's tombstone or the candidate has it.
    fn rejected_title(&self, id: &NodeId) -> Titled {
        if let Some((_, tombstone)) = self.shelf().and_then(|files| files.buried(id)) {
            return (self.text(&tombstone.title), None);
        }
        let mut items = self.state.candidates.values();
        let rejected = items.find_map(|items| Rejected::read(id, items.get(id)?));
        match rejected {
            Some(rejected) => (self.text(&rejected.claim), None),
            None => self.title(id),
        }
    }

    /// What needs the user now (NO6).
    fn needs(&self) -> Result<Vec<Need>, DreamError> {
        let (Some(kept), Some(values), Some((reader, head))) =
            (&self.kept, self.lens.values, self.lens.memory)
        else {
            return Ok(Vec::new());
        };
        let benched = kept.shelf.benched();
        let paths = benched.filter_map(|(scope, node)| {
            svapna_memory::MemoryPath::bench(scope.clone(), node.id.clone())
        });
        let paths: Vec<_> = paths.collect();
        let old = before_fresh(reader, head, paths.iter(), &self.state)?;
        let asking = Asking {
            values,
            cleared: &self.cleared,
            recoded: &self.recoded,
            before_fresh: &old,
        };
        let needs = needs(&self.state, &kept.shelf, &asking).into_iter();
        Ok(needs.filter(|need| need.what != What::Merge).collect())
    }

    fn bench_state(&self, id: &NodeId) -> BenchState {
        let bench = self.known(id).and_then(|known| known.bench.as_ref());
        bench.map_or(BenchState::None, |bench| bench.state)
    }

    /// The days on which a scope was worked on.
    fn worked(&self, scope: &Scope) -> BTreeSet<Date> {
        let of = self
            .ledger()
            .days
            .iter()
            .filter(|(project, _)| match scope {
                Scope::User => true,
                Scope::Project(own) => own == *project,
            });
        of.flat_map(|(_, days)| days.0.iter().cloned()).collect()
    }
}

/// Counts what an answer holds, so that it stays small enough to be sent.
#[derive(Default)]
struct Room {
    entries: usize,
    bytes: usize,
}

impl Room {
    /// Whether an entry with so many bytes of text still fits; the first always does.
    fn takes(&mut self, bytes: usize) -> bool {
        let fits = self.entries == 0 || self.bytes.saturating_add(bytes) <= MOST_BYTES;
        if self.entries >= MOST || !fits {
            return false;
        }
        self.entries += 1;
        self.bytes = self.bytes.saturating_add(bytes);
        true
    }
}

/// The entries that fit into one answer, and how many are left out.
fn fitting<T>(all: Vec<T>, size: impl Fn(&T) -> usize) -> (Vec<T>, u32) {
    let count = all.len();
    let mut room = Room::default();
    let kept: Vec<T> = all
        .into_iter()
        .take_while(|one| room.takes(size(one)))
        .collect();
    let left = number(count - kept.len());
    (kept, left)
}

fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

fn scope_word(scope: &Scope) -> String {
    scope.text()
}

const fn kind_word(kind: Kind) -> MemoryKind {
    match kind {
        Kind::Index => MemoryKind::Index,
        Kind::UserPreference => MemoryKind::UserPreference,
        Kind::ProjectConvention => MemoryKind::ProjectConvention,
        Kind::ProjectPointer => MemoryKind::ProjectPointer,
        Kind::Behavior => MemoryKind::Behavior,
        Kind::AiFailure => MemoryKind::AiFailure,
    }
}

/// What a candidate is called: what it was accepted as, else its claim, else a pointer's place.
fn candidate_title(candidate: &Candidate) -> String {
    let accepted = candidate.text.as_ref();
    let title = accepted.filter(|_| candidate.state == Standing::Benched);
    if let Some(accepted) = title {
        return accepted.texts.title.clone();
    }
    claim_title(candidate.claim.as_deref(), candidate.path.as_deref())
}

fn claim_title(claim: Option<&str>, path: Option<&str>) -> String {
    let place = || path.map_or_default(pointer_title);
    claim.map_or_else(place, str::to_owned)
}

fn id_of(id: &str) -> Result<NodeId, Refused> {
    NodeId::parse(id).ok_or(Refused::InvalidParams)
}

fn project_of(id: Option<&str>) -> Result<Option<ProjectId>, Refused> {
    let project = id.map(ProjectId::parse).transpose();
    project.map_err(|_| Refused::UnknownProject)
}
