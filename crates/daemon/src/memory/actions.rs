//! What each of the user's actions does to memory's files: a graph, an action and a time in, changes out (M4 WR, OP1 to OP9).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use svapna_memory::{
    Action, Author, Change, DeleteReason, Format, Kind, Link, MAX_CHANGES, MemoryError, MemoryPath,
    NodeFile, NodeId, Rel, Scope, Timestamp, Tombstone, new_root,
};
use svapna_protocol::MemoryRefusal;

use super::graph::{Graph, opens};
use super::typed::Draft;

const MAX_ENTRIES: usize = 20;

/// What one action writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The files, by path; none when the action changes nothing (WR5).
    pub changes: Vec<Change>,
    /// The commit's action word.
    pub action: Action,
    /// What was made, restored or deleted, by id.
    pub ids: Vec<NodeId>,
}

/// Why an action writes nothing.
#[derive(Debug)]
pub enum NoPlan {
    /// The params can't be meant for this memory.
    InvalidParams,
    /// Refused, with nothing more to say.
    Refused(MemoryRefusal),
    /// The delete leaves this many orphans, and the user hasn't said what to do with them.
    WouldOrphan(usize),
    /// Memory couldn't be read, or a file would be over its cap.
    Memory(MemoryError),
}

impl From<MemoryError> for NoPlan {
    fn from(error: MemoryError) -> Self {
        Self::Memory(error)
    }
}

impl From<MemoryRefusal> for NoPlan {
    fn from(reason: MemoryRefusal) -> Self {
        Self::Refused(reason)
    }
}

/// What a delete does with the memories only the deleted one leads to (OP7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Orphans {
    /// They go under this memory or root.
    Keep(NodeId),
    /// They are deleted too; the user was shown this many.
    Delete(usize),
}

struct Edited {
    /// What the tree has; `None` for a new file.
    before: Option<NodeFile>,
    now: NodeFile,
}

/// The files one action touches.
struct Edits<'g> {
    graph: &'g Graph<'g>,
    at: SystemTime,
    nodes: BTreeMap<MemoryPath, Edited>,
    others: BTreeMap<MemoryPath, Change>,
}

impl<'g> Edits<'g> {
    fn new(graph: &'g Graph<'g>, at: SystemTime) -> Self {
        Self {
            graph,
            at,
            nodes: BTreeMap::new(),
            others: BTreeMap::new(),
        }
    }

    /// A file of the tree, to be changed.
    fn node(&mut self, path: MemoryPath) -> Result<&mut NodeFile, NoPlan> {
        let edited = match self.nodes.entry(path) {
            Entry::Occupied(edited) => edited.into_mut(),
            Entry::Vacant(place) => {
                let node = self.graph.node(place.key())?;
                place.insert(Edited {
                    before: Some(node.clone()),
                    now: node,
                })
            }
        };
        Ok(&mut edited.now)
    }

    fn add(&mut self, path: MemoryPath, now: NodeFile) {
        self.nodes.insert(path, Edited { before: None, now });
    }

    /// Links `id` at the end of `parent`, making the scope's root when it has none yet (WR8).
    fn hang(&mut self, scope: &Scope, parent: &NodeId, id: &NodeId) -> Result<(), NoPlan> {
        let path = MemoryPath::node(scope.clone(), parent.clone());
        if !self.graph.has(&path) {
            if !parent.is_root() {
                return Err(MemoryRefusal::BadParent.into());
            }
            let root = NodeFile::parse(&path, &new_root(scope.kind(), self.at))?;
            self.add(path.clone(), root);
        }
        self.node(path)?.links.push(open(id));
        Ok(())
    }

    fn remove(&mut self, path: MemoryPath) {
        self.others.insert(path.clone(), Change::Remove { path });
    }

    fn bury(&mut self, path: &MemoryPath, reason: DeleteReason) -> Result<(), NoPlan> {
        let at = Timestamp::at(self.at);
        let tombstone = Tombstone::because(&self.graph.node(path)?, at, vec![reason]);
        if let Some(at) = MemoryPath::tombstone(path.scope().clone(), path.id().clone()) {
            let bytes = tombstone.to_bytes(&at)?;
            self.others
                .insert(at.clone(), Change::Put { path: at, bytes });
        }
        self.remove(path.clone());
        Ok(())
    }

    /// The changes, without the files that stay as they are but for `updated` (WR5).
    fn plan(self, action: Action, ids: Vec<NodeId>) -> Result<Plan, NoPlan> {
        let mut changes = self.others;
        let updated = Timestamp::at(self.at);
        for (path, Edited { before, mut now }) in self.nodes {
            if let Some(before) = &before {
                now.updated.clone_from(&before.updated);
                if now == *before {
                    continue;
                }
            }
            now.updated.clone_from(&updated);
            let bytes = now.to_bytes(&path)?;
            changes.insert(path.clone(), Change::Put { path, bytes });
        }
        Ok(Plan {
            changes: changes.into_values().collect(),
            action,
            ids,
        })
    }
}

fn open(id: &NodeId) -> Link {
    Link {
        to: id.clone(),
        rel: Rel::Open,
    }
}

/// A memory on the bench as the user leaves it, live under its kind's index (V2.5 D10a SM6).
/// # Errors
/// [`NoPlan`].
pub fn lift(
    graph: &Graph<'_>,
    scope: &Scope,
    (node, draft): (NodeFile, Draft),
    action: Action,
    spare: NodeId,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    if draft.kind != node.kind {
        return Err(NoPlan::InvalidParams);
    }
    let id = node.id.clone();
    let is_users = node.protected || action == Action::Restore || !is_same_text(&node, &draft);
    let node = NodeFile {
        protected: is_users,
        ..with_draft(node, draft)
    };
    Ok(Plan {
        changes: svapna_dream::lift(graph.tree(), scope, node, spare, at)?,
        action,
        ids: vec![id],
    })
}

/// A memory on the bench gone, with the tombstone a live one gets (V2.5 D10a SM6).
/// # Errors
/// [`NoPlan`].
pub fn delete_benched(
    graph: &Graph<'_>,
    path: &MemoryPath,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    let mut edits = Edits::new(graph, at);
    edits.bury(path, DeleteReason::UserDeleted)?;
    edits.plan(Action::Delete, vec![path.id().clone()])
}

/// As a delete, with a tombstone that says the user called this memory wrong; those deleted with it aren't (V2.5 D10a RJ2).
/// # Errors
/// [`NoPlan`].
pub fn reject(
    graph: &Graph<'_>,
    scope: &Scope,
    id: &NodeId,
    choice: Option<Orphans>,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    let Some(path) = graph.benched(scope, id) else {
        return take_away(graph, (scope, id), choice, DeleteReason::UserRejected, at);
    };
    let mut edits = Edits::new(graph, at);
    edits.bury(&path, DeleteReason::UserRejected)?;
    edits.plan(Action::Delete, vec![id.clone()])
}

fn is_same_text(node: &NodeFile, draft: &Draft) -> bool {
    let text = (&node.title, &node.summary, &node.open_when, &node.body);
    text == (&draft.title, &draft.summary, &draft.open_when, &draft.body)
        && node.code_refs == draft.code_refs
}

fn with_draft(node: NodeFile, draft: Draft) -> NodeFile {
    NodeFile {
        title: draft.title,
        summary: draft.summary,
        open_when: draft.open_when,
        links: draft.links,
        code_refs: draft.code_refs,
        pinned: draft.pinned,
        immune: false,
        body: draft.body,
        ..node
    }
}

/// The memory's path; a root is never one.
pub(super) fn memory(graph: &Graph<'_>, scope: &Scope, id: &NodeId) -> Result<MemoryPath, NoPlan> {
    if id.is_root() {
        return Err(MemoryRefusal::UnknownMemory.into());
    }
    linker(graph, scope, id)
}

/// The memory's path, or the root's.
fn linker(graph: &Graph<'_>, scope: &Scope, id: &NodeId) -> Result<MemoryPath, NoPlan> {
    let path = MemoryPath::node(scope.clone(), id.clone());
    if graph.has(&path) {
        Ok(path)
    } else if graph.is_deleted(scope, id) {
        Err(MemoryRefusal::DeletedMemory.into())
    } else {
        Err(MemoryRefusal::UnknownMemory.into())
    }
}

/// A new memory of the user's (WR6, WR7).
fn written_by_user(scope: &Scope, id: NodeId, draft: Draft, at: SystemTime) -> NodeFile {
    NodeFile {
        format: Format::One,
        id,
        title: draft.title,
        kind: draft.kind,
        scope: scope.kind(),
        summary: draft.summary,
        open_when: draft.open_when,
        links: draft.links,
        code_refs: draft.code_refs,
        pinned: draft.pinned,
        protected: true,
        immune: false,
        stated: false,
        holds: None,
        author: Author::User,
        created: Timestamp::at(at),
        updated: Timestamp::at(at),
        evidence: Vec::new(),
        body: draft.body,
    }
}

/// A new memory `id` under `parent` (OP1).
/// # Errors
/// [`NoPlan`].
pub fn create(
    graph: &Graph<'_>,
    scope: &Scope,
    parent: &NodeId,
    id: NodeId,
    draft: Draft,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    if matches!(draft.kind, Kind::Behavior | Kind::AiFailure) {
        return Err(NoPlan::InvalidParams);
    }
    let mut edits = Edits::new(graph, at);
    edits.hang(scope, parent, &id)?;
    let path = MemoryPath::node(scope.clone(), id.clone());
    edits.add(path, written_by_user(scope, id.clone(), draft, at));
    edits.plan(Action::Create, vec![id])
}

/// A memory's new values (OP2).
/// # Errors
/// [`NoPlan`].
pub fn edit(
    graph: &Graph<'_>,
    scope: &Scope,
    id: &NodeId,
    draft: Draft,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    let mut edits = Edits::new(graph, at);
    let node = edits.node(memory(graph, scope, id)?)?;
    if draft.kind != node.kind {
        return Err(NoPlan::InvalidParams);
    }
    let same_text = is_same_text(node, &draft);
    let action = match (
        same_text,
        node.links == draft.links,
        node.pinned == draft.pinned,
    ) {
        (true, true, false) => Action::Pin,
        (true, false, true) => Action::Relink,
        _ => Action::Edit,
    };
    node.protected |= !same_text;
    node.title = draft.title;
    node.summary = draft.summary;
    node.open_when = draft.open_when;
    node.links = draft.links;
    node.code_refs = draft.code_refs;
    node.pinned = draft.pinned;
    node.body = draft.body;
    edits.plan(action, vec![id.clone()])
}

/// A memory's pin alone (OP3).
/// # Errors
/// [`NoPlan`].
pub fn pin(
    graph: &Graph<'_>,
    scope: &Scope,
    id: &NodeId,
    pinned: bool,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    let mut edits = Edits::new(graph, at);
    edits.node(memory(graph, scope, id)?)?.pinned = pinned;
    edits.plan(Action::Pin, vec![id.clone()])
}

/// Whole new link lists for memories and roots (OP4).
/// # Errors
/// [`NoPlan`].
pub fn relink(
    graph: &Graph<'_>,
    lists: Vec<(Scope, NodeId, Vec<Link>)>,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    let mut edits = Edits::new(graph, at);
    let mut ids = Vec::new();
    for (scope, id, links) in lists {
        edits.node(linker(graph, &scope, &id)?)?.links = links;
        ids.push(id);
    }
    edits.plan(Action::Relink, ids)
}

/// The text of a group's new memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// Its title.
    pub title: String,
    /// One line on what it holds.
    pub summary: String,
    /// When an agent should open it.
    pub open_when: String,
}

/// A new `index` memory `id` that takes `entries` over from `from` (OP5).
/// # Errors
/// [`NoPlan`].
pub fn group(
    graph: &Graph<'_>,
    scope: &Scope,
    from: &NodeId,
    id: NodeId,
    heading: Heading,
    entries: &[NodeId],
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    let from = MemoryPath::node(scope.clone(), from.clone());
    if !graph.has(&from) {
        return Err(MemoryRefusal::BadParent.into());
    }
    let mut edits = Edits::new(graph, at);
    let parent = edits.node(from)?;
    let chosen: BTreeSet<_> = entries.iter().collect();
    let distinct = chosen.len() == entries.len();
    let in_reach = (1..=MAX_ENTRIES).contains(&entries.len());
    if !distinct || !in_reach || !entries.iter().all(|entry| opens(parent, entry)) {
        return Err(MemoryRefusal::BadEntries.into());
    }
    let is_moved = |link: &Link| link.rel == Rel::Open && chosen.contains(&link.to);
    let place = parent.links.iter().position(is_moved).unwrap_or_default();
    let (moved, mut kept): (Vec<_>, Vec<_>) = parent.links.drain(..).partition(is_moved);
    kept.insert(place, open(&id));
    parent.links = kept;
    let draft = Draft {
        title: heading.title,
        kind: Kind::Index,
        summary: heading.summary,
        open_when: heading.open_when,
        links: moved,
        code_refs: Vec::new(),
        pinned: false,
        body: String::new(),
    };
    let path = MemoryPath::node(scope.clone(), id.clone());
    edits.add(path, written_by_user(scope, id.clone(), draft, at));
    edits.plan(Action::Create, vec![id])
}

/// A memory gone, with every link to it and what the user chose for its orphans (OP7).
/// # Errors
/// [`NoPlan`].
pub fn delete(
    graph: &Graph<'_>,
    scope: &Scope,
    id: &NodeId,
    choice: Option<Orphans>,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    take_away(graph, (scope, id), choice, DeleteReason::UserDeleted, at)
}

fn take_away(
    graph: &Graph<'_>,
    (scope, id): (&Scope, &NodeId),
    choice: Option<Orphans>,
    why: DeleteReason,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    let path = memory(graph, scope, id)?;
    let orphans = graph.orphans(scope, id)?;
    let mut edits = Edits::new(graph, at);
    let mut gone = BTreeSet::from([id.clone()]);
    match choice {
        _ if orphans.is_empty() => {}
        Some(Orphans::Delete(count)) if count == orphans.len() => gone.extend(orphans),
        Some(Orphans::Keep(under)) => {
            let place = MemoryPath::node(scope.clone(), under.clone());
            if under == *id || orphans.contains(&under) || !graph.has(&place) {
                return Err(MemoryRefusal::BadParent.into());
            }
            let children = graph.header(&path)?;
            let children = children.links.iter();
            let children =
                children.filter(|link| link.rel == Rel::Open && orphans.contains(&link.to));
            let links = &mut edits.node(place)?.links;
            let at = links.iter().position(|link| *link == open(id));
            let at = at.unwrap_or(links.len());
            links.splice(at..at, children.cloned());
        }
        Some(Orphans::Delete(_)) | None => return Err(NoPlan::WouldOrphan(orphans.len())),
    }
    for path in graph.linkers() {
        let stays = path.id().is_root() || !gone.contains(path.id());
        let is_cut = |link: &Link| gone.contains(&link.to);
        if stays && graph.header(path)?.links.iter().any(is_cut) {
            let links = &mut edits.node(path.clone())?.links;
            links.retain(|link| !is_cut(link));
        }
    }
    let target = id;
    for id in &gone {
        // Of what goes with it the user said nothing.
        let why = if id == target {
            why
        } else {
            DeleteReason::UserDeleted
        };
        edits.bury(&MemoryPath::node(scope.clone(), id.clone()), why)?;
    }
    let plan = edits.plan(Action::Delete, gone.into_iter().collect())?;
    if plan.changes.len() > MAX_CHANGES {
        return Err(MemoryRefusal::TooManyChanges.into());
    }
    Ok(plan)
}

/// Whether the memory is deleted now, when it can be restored at all (OP8, OP9).
/// # Errors
/// `UnknownMemory` for an id that is neither a memory nor a deleted one.
pub fn is_deleted(graph: &Graph<'_>, scope: &Scope, id: &NodeId) -> Result<bool, NoPlan> {
    let deleted = graph.is_deleted(scope, id);
    let path = MemoryPath::node(scope.clone(), id.clone());
    if id.is_root() || !(deleted || graph.has(&path)) {
        return Err(MemoryRefusal::UnknownMemory.into());
    }
    Ok(deleted)
}

/// `draft` as the memory's text, over what `version` says of where it came from (OP9).
/// # Errors
/// [`NoPlan`].
pub fn restore(
    graph: &Graph<'_>,
    scope: &Scope,
    version: NodeFile,
    draft: Draft,
    parent: Option<&NodeId>,
    at: SystemTime,
) -> Result<Plan, NoPlan> {
    let id = version.id.clone();
    let deleted = is_deleted(graph, scope, &id)?;
    if draft.kind != version.kind {
        return Err(NoPlan::InvalidParams);
    }
    let restored = NodeFile {
        protected: true,
        ..with_draft(version, draft)
    };
    let mut edits = Edits::new(graph, at);
    let path = MemoryPath::node(scope.clone(), id.clone());
    match (deleted, parent) {
        (true, Some(parent)) => {
            edits.hang(scope, parent, &id)?;
            edits.add(path, restored);
            if let Some(tombstone) = MemoryPath::tombstone(scope.clone(), id.clone()) {
                edits.remove(tombstone);
            }
        }
        (false, None) => *edits.node(path)? = restored,
        (true, None) | (false, Some(_)) => return Err(MemoryRefusal::BadParent.into()),
    }
    edits.plan(Action::Restore, vec![id])
}

/// A version's links to what is a memory now, and those to anything else (OP8).
#[must_use]
pub fn sort_links(graph: &Graph<'_>, links: Vec<Link>) -> (Vec<Link>, Vec<Link>) {
    links
        .into_iter()
        .partition(|link| graph.has_memory(&link.to))
}
