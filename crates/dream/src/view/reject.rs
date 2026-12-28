//! `dream.reject` and `dream.dropRejection`: the user's word that something is wrong, and that word taken back (V2.5 D10a RJ).

use svapna_memory::{Author, CommitId, Kind, NodeId, Scope};
use svapna_protocol::{DreamDropRejectionParams, DreamNamed, DreamRefusal, DreamRejectParams};
use svapna_store::ProjectId;

use super::{Refused, View, id_of, scope_word};
use crate::DreamError;
use crate::change::{By, Change, ItemStore, Left};
use crate::grouping::{Candidate, Rejected, Standing, observed};
use crate::pending::{items_of, left_with};
use crate::state::State;

/// What a rejection meets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judged {
    /// It is gone or rejected already.
    Already(NodeId),
    /// A candidate, rejected now, whose waiting items left the lists of these projects.
    Candidate(NodeId, Vec<ProjectId>),
    /// A memory, which only a commit of the user's takes away.
    Memory {
        /// Its scope.
        scope: Scope,
        /// Its id.
        id: NodeId,
        /// The commit at which it was looked at.
        head: CommitId,
        /// The waiting items it came from, each with its project.
        items: Vec<(ProjectId, NodeId)>,
        /// The two memories of projects it was made from, as far as they are there (RJ2).
        made_from: Vec<DreamNamed>,
    },
}

/// What the item with an id is, while no memory has it.
enum Stands {
    /// A claim that can be rejected.
    Open(Scope),
    /// The user rejected it.
    Rejected,
    /// The record of a memory on the bench.
    Benched,
}

impl View<'_> {
    /// `dream.reject`: a candidate is rejected at once, a memory is looked up for the commit.
    /// # Errors
    /// [`Refused`], with nothing changed.
    pub fn reject(&self, params: &DreamRejectParams) -> Result<Judged, Refused> {
        let id = id_of(&params.id)?;
        let base = CommitId::parse(&params.base).ok_or(Refused::InvalidParams)?;
        if id.is_root() {
            return Err(DreamRefusal::UnknownLearning.into());
        }
        let files = self.shelf();
        let found = files.and_then(|files| Some((files, files.find(&id)?)));
        if let Some((files, (scope, _, node))) = found {
            if node.kind == Kind::Index || node.author == Author::User {
                return Err(DreamRefusal::NotFromDream.into());
            }
            self.is_as_read(base, scope, node)?;
            let made = self.ledger().made.get(id.as_str());
            let made = made.map_or_else(Vec::new, |pair| vec![&pair.one, &pair.other]);
            let made = made.into_iter().filter_map(|id| {
                let (scope, _, node) = files.find(id)?;
                Some(DreamNamed {
                    id: id.to_string(),
                    scope: scope_word(scope),
                    title: self.text(&node.title),
                })
            });
            return Ok(Judged::Memory {
                scope: scope.clone(),
                head: files.commit(),
                items: items_of(&self.state, &id),
                made_from: made.collect(),
                id,
            });
        }
        match stands(&self.state, &id) {
            Some(Stands::Open(_) | Stands::Rejected) => self.reject_candidate(id),
            _ if files.is_some_and(|files| files.buried(&id).is_some()) => Ok(Judged::Already(id)),
            _ if files.is_none() => Err(Refused::NoMemory),
            _ => Err(DreamRefusal::UnknownLearning.into()),
        }
    }

    fn reject_candidate(&self, id: NodeId) -> Result<Judged, Refused> {
        let today = self.today().ok_or(DreamError::InvalidChange {
            detail: "the day can't be told".to_owned(),
        })?;
        // The candidate's own file decides, so it is written first and alone; a cut after it leaves the rest to SM5.
        let is_new = self.dreams.change_with(By::User, |now| {
            let scope = match stands(now.state, &id) {
                Some(Stands::Open(scope)) => scope,
                Some(Stands::Rejected) => return Ok((Vec::new(), false)),
                // A night made it a memory, whose text nobody has read yet (SM2).
                Some(Stands::Benched) | None => {
                    let head = self.lens.memory.map(|(_, head)| head);
                    return Err(head.map_or(Refused::NoMemory, Refused::StaleBase));
                }
            };
            let item = now
                .state
                .candidates
                .get(&scope)
                .and_then(|all| all.get(&id));
            let rejected = item.and_then(|item| Rejected::of(&id, item, today));
            let rejected = rejected.and_then(|rejected| rejected.put(scope));
            let rejected = rejected.ok_or(DreamRefusal::UnknownLearning)?;
            Ok::<_, Refused>((vec![rejected], true))
        })?;
        let state = self.dreams.read()?;
        let items = items_of(&state, &id).into_iter();
        let projects: Vec<_> = items.map(|(project, _)| project).collect();
        if !is_new && projects.is_empty() {
            return Ok(Judged::Already(id));
        }
        let left = self.dreams.change_with(By::User, |now| {
            let changes = left_with(now.state, &id, Left::UserRejected);
            Ok::<_, DreamError>((changes, ()))
        });
        if let Err(error) = left {
            tracing::warn!(%id, %error, "the waiting item of a rejected claim leaves later, and doesn't show until then");
        }
        Ok(Judged::Candidate(id, projects))
    }

    /// `dream.dropRejection`: a rejected candidate is forgotten, and may come up again like a new one; says whether anything changed.
    /// # Errors
    /// [`Refused`], with nothing changed.
    pub fn drop_rejection(&self, params: &DreamDropRejectionParams) -> Result<bool, Refused> {
        let id = id_of(&params.id)?;
        let files = self.shelf();
        let is_memory = files.is_some_and(|files| files.has(&id) || files.buried(&id).is_some());
        self.dreams.change_with(By::User, |now| {
            let of = |(scope, items): (&Scope, &crate::Items)| {
                let is_it = Rejected::read(&id, items.get(&id)?).is_some();
                is_it.then(|| scope.clone())
            };
            if let Some(scope) = now.state.candidates.iter().find_map(of) {
                let remove = Change::Remove {
                    store: ItemStore::Candidates,
                    scope,
                    id: id.clone(),
                };
                return Ok((vec![remove], true));
            }
            if is_memory || id.is_root() || stands(now.state, &id).is_some() {
                return Err(DreamRefusal::UnknownLearning.into());
            }
            Ok((Vec::new(), false))
        })
    }
}

fn stands(state: &State, id: &NodeId) -> Option<Stands> {
    state.candidates.iter().find_map(|(scope, items)| {
        let item = items.get(id)?;
        if Rejected::read(id, item).is_some() {
            return Some(Stands::Rejected);
        }
        match Candidate::read(id, item) {
            Some(candidate) if candidate.state == Standing::Benched => Some(Stands::Benched),
            Some(_) => Some(Stands::Open(scope.clone())),
            None => observed(id, item).map(|_| Stands::Open(scope.clone())),
        }
    })
}
