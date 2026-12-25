//! The user's own changes to memory, one commit each, and the previews before two of them (M4 WR, OP1 to OP9).

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use svapna_memory::{
    Actor, CommitId, EntryState, FileEntry, Hash, Header, MAX_HISTORY, MemoryError, MemoryPath,
    NodeFile, NodeId, NotNow, Record, Scope, StateName, TreeView, WriteInputs, new_refs,
};
use svapna_protocol::{
    MemoryCreateParams, MemoryDeleteParams, MemoryDeletePreviewParams, MemoryDeletePreviewResult,
    MemoryDroppedLink, MemoryEditParams, MemoryGroupParams, MemoryOrphans, MemoryPinParams,
    MemoryRefusal, MemoryRelinkParams, MemoryRestoreParams, MemoryRestorePreviewParams,
    MemoryRestorePreviewResult, MemoryWritten, MemoryWrittenMany, MemoryWrittenOne,
};

use super::actions::{self, Heading, NoPlan, Orphans, Plan};
use super::checkout::{GATHER_LIMIT, gathered};
use super::draft::{check_size, draft_in, draft_out, links_in, ref_out};
use super::graph::{Graph, is_failure};
use super::outside::secret_values;
use super::reads::{check_known, linked_from, trusted_tree};
use super::serve::{Call, Refusal, internal};
use super::typed::{Draft, clean_line};
use super::wire::{commit_in, count, id_in, rel_out, scope_in, scope_path};

const MAX_RELINKS: usize = 50;
const MAX_LINKS: usize = 30;
const MAX_ORPHANS: usize = 200;

/// A tree that is read only while its method's answer is wanted (SV4, SV5).
struct Wanted<'c, T> {
    tree: T,
    call: &'c Call,
}

impl<T> Wanted<'_, T> {
    fn go_on(&self) -> Result<(), MemoryError> {
        // `Call::refused` finds out again which of the two it was.
        self.call.go_on().map_err(|_| MemoryError::NotNow {
            reason: NotNow::Deadline,
        })
    }
}

impl<T: TreeView> TreeView for Wanted<'_, T> {
    fn files(&self) -> &BTreeMap<MemoryPath, FileEntry> {
        self.tree.files()
    }

    fn bytes(&self, path: &MemoryPath) -> Result<Vec<u8>, MemoryError> {
        self.go_on()?;
        self.tree.bytes(path)
    }

    fn record(&self, path: &MemoryPath) -> Result<Option<Record>, MemoryError> {
        self.go_on()?;
        self.tree.record(path)
    }
}

fn view(call: &Call, commit: CommitId) -> Result<impl TreeView + '_, Refusal> {
    let tree = call.reader()?.tree_view(commit, call.deadline);
    let tree = tree.map_err(|error| call.refused(error))?;
    Ok(Wanted { tree, call })
}

/// Refuses a project svapna doesn't know (WT1, WR3).
fn check_scope(call: &Call, scope: &Scope) -> Result<(), Refusal> {
    let Scope::Project(project) = scope else {
        return Ok(());
    };
    if call.shared.store.load_project(project).is_ok() {
        return Ok(());
    }
    call.started()?;
    let trusted = trusted_tree(call)?;
    check_known(call, scope, trusted.as_ref().map(|(_, tree)| &**tree))
}

/// An action whose projects, state and base were found right (WR3).
struct Write<'c> {
    call: &'c Call,
    base: CommitId,
}

impl<'c> Write<'c> {
    fn begin<'s>(
        call: &'c Call,
        base: CommitId,
        scopes: impl IntoIterator<Item = &'s Scope>,
    ) -> Result<Self, Refusal> {
        for scope in scopes {
            check_scope(call, scope)?;
        }
        call.started()?;
        match call.memory.repo.status().state {
            StateName::Ok => {}
            StateName::Held => return Err(call.refused_with_status(MemoryRefusal::Held)),
            StateName::Unavailable => {
                return Err(call.refused_with_status(MemoryRefusal::Unavailable));
            }
        }
        let now = call.trusted()?.ok_or_else(|| internal("noCommit"))?;
        if now != base {
            return Err(Refusal::with(MemoryRefusal::StaleBase, |data| {
                data.commit = Some(now.to_string());
            }));
        }
        Ok(Self { call, base })
    }

    fn new_id(&self) -> Result<NodeId, Refusal> {
        let id = self.call.reader()?.new_id(self.base, self.call.deadline);
        id.map_err(|error| self.call.refused(error))
    }

    /// Builds the action's changes and writes them as one commit; gives the commit memory is at then, and the ids (WR3 to WR5).
    fn run(
        &self,
        plan: impl FnOnce(&Graph<'_>, SystemTime) -> Result<Plan, NoPlan>,
    ) -> Result<(String, Vec<String>), Refusal> {
        let Self { call, base } = *self;
        let tree = view(call, base)?;
        let kept = kept_headers(call);
        let now = call.shared.store.clock().now();
        let plan = plan(&Graph::new(&tree, &kept), now);
        let Plan {
            changes,
            action,
            ids,
        } = plan.map_err(|error| no_plan(call, error))?;
        let ids = ids.iter().map(ToString::to_string).collect();
        if changes.is_empty() {
            return Ok((base.to_string(), ids));
        }
        let values = secret_values(call).ok_or(MemoryRefusal::SecretsUnavailable)?;
        let new = new_refs(&changes, &tree, &values, Some(action));
        let refs = Some(gathered(call, new, Instant::now() + GATHER_LIMIT)?);
        let inputs = WriteInputs { values, refs };
        let write = |repo: &svapna_memory::MemoryRepo| {
            repo.write(&changes, base, &inputs, Actor::User, action)
        };
        match call.change(write)? {
            Ok(commit) => {
                call.wrote_quietly();
                Ok((commit.to_string(), ids))
            }
            Err(MemoryError::NoChange) => Ok((base.to_string(), ids)),
            Err(error) => Err(write_refused(call, error)),
        }
    }
}

/// The headers the checker keeps, by blob (RD8).
fn kept_headers(call: &Call) -> impl Fn(Hash) -> Option<Arc<Header>> + '_ {
    |blob| call.shared.memory.checker.header(blob)
}

fn write_refused(call: &Call, error: MemoryError) -> Refusal {
    match error {
        MemoryError::TooLarge { .. } => MemoryRefusal::TooLarge.into(),
        error => call.refused(error),
    }
}

fn no_plan(call: &Call, error: NoPlan) -> Refusal {
    match error {
        NoPlan::InvalidParams => Refusal::InvalidParams,
        NoPlan::Refused(reason) => reason.into(),
        NoPlan::WouldOrphan(orphans) => Refusal::with(MemoryRefusal::WouldOrphan, |data| {
            data.count = Some(count(orphans));
        }),
        NoPlan::Memory(error) => write_refused(call, error),
    }
}

fn cleaned(draft: Draft) -> Result<Draft, Refusal> {
    draft.clean().ok_or_else(|| MemoryRefusal::BadBody.into())
}

fn one((commit, ids): (String, Vec<String>)) -> Result<MemoryWrittenOne, Refusal> {
    let id = ids.into_iter().next().ok_or_else(|| internal("noId"))?;
    Ok(MemoryWrittenOne { commit, id })
}

/// `memory.create` (OP1).
pub(super) fn create(call: &Call, params: MemoryCreateParams) -> Result<MemoryWrittenOne, Refusal> {
    let base = commit_in(&params.base)?;
    let parent = id_in(&params.parent)?;
    let draft = draft_in(params.draft)?;
    let scope = scope_in(&params.scope)?;
    let write = Write::begin(call, base, [&scope])?;
    let draft = cleaned(draft)?;
    let id = write.new_id()?;
    one(write.run(|graph, now| actions::create(graph, &scope, &parent, id, draft, now))?)
}

/// `memory.edit` (OP2).
pub(super) fn edit(call: &Call, params: MemoryEditParams) -> Result<MemoryWritten, Refusal> {
    let base = commit_in(&params.base)?;
    let id = id_in(&params.id)?;
    let draft = draft_in(params.draft)?;
    let scope = scope_in(&params.scope)?;
    let write = Write::begin(call, base, [&scope])?;
    let draft = cleaned(draft)?;
    let (commit, _) = write.run(|graph, now| actions::edit(graph, &scope, &id, draft, now))?;
    Ok(MemoryWritten { commit })
}

/// `memory.pin` (OP3).
pub(super) fn pin(call: &Call, params: &MemoryPinParams) -> Result<MemoryWritten, Refusal> {
    let base = commit_in(&params.base)?;
    let id = id_in(&params.id)?;
    let scope = scope_in(&params.scope)?;
    let write = Write::begin(call, base, [&scope])?;
    let pinned = params.pinned;
    let (commit, _) = write.run(|graph, now| actions::pin(graph, &scope, &id, pinned, now))?;
    Ok(MemoryWritten { commit })
}

/// `memory.relink` (OP4).
pub(super) fn relink(call: &Call, params: &MemoryRelinkParams) -> Result<MemoryWritten, Refusal> {
    let base = commit_in(&params.base)?;
    if !(1..=MAX_RELINKS).contains(&params.changes.len()) {
        return Err(Refusal::InvalidParams);
    }
    let mut lists = Vec::new();
    let mut seen = HashSet::new();
    for change in &params.changes {
        let id = id_in(&change.id)?;
        let links = links_in(&change.links)?;
        let scope = scope_in(&change.scope)?;
        if links.len() > MAX_LINKS || !seen.insert((scope.clone(), id.clone())) {
            return Err(Refusal::InvalidParams);
        }
        lists.push((scope, id, links));
    }
    let scopes: HashSet<_> = lists.iter().map(|(scope, ..)| scope).collect();
    let write = Write::begin(call, base, scopes)?;
    let (commit, _) = write.run(|graph, now| actions::relink(graph, lists, now))?;
    Ok(MemoryWritten { commit })
}

/// `memory.group` (OP5).
pub(super) fn group(call: &Call, params: &MemoryGroupParams) -> Result<MemoryWrittenOne, Refusal> {
    let base = commit_in(&params.base)?;
    let from = id_in(&params.from)?;
    check_size([&*params.title, &*params.summary, &*params.open_when])?;
    let entries = params.entries.iter().map(|id| id_in(id));
    let entries: Vec<_> = entries.collect::<Result<_, _>>()?;
    let scope = scope_in(&params.scope)?;
    let write = Write::begin(call, base, [&scope])?;
    let heading = Heading {
        title: clean_line(&params.title),
        summary: clean_line(&params.summary),
        open_when: clean_line(&params.open_when),
    };
    let id = write.new_id()?;
    let group =
        |graph: &Graph<'_>, now| actions::group(graph, &scope, &from, id, heading, &entries, now);
    one(write.run(group)?)
}

/// `memory.delete` (OP7).
pub(super) fn delete(
    call: &Call,
    params: MemoryDeleteParams,
) -> Result<MemoryWrittenMany, Refusal> {
    let base = commit_in(&params.base)?;
    let id = id_in(&params.id)?;
    let choice = match params.orphans {
        None => None,
        Some(MemoryOrphans::Keep { under }) => Some(Orphans::Keep(id_in(&under)?)),
        Some(MemoryOrphans::Delete { count }) => Some(Orphans::Delete(
            usize::try_from(count).unwrap_or(usize::MAX),
        )),
    };
    let scope = scope_in(&params.scope)?;
    let write = Write::begin(call, base, [&scope])?;
    let (commit, ids) = write.run(|graph, now| actions::delete(graph, &scope, &id, choice, now))?;
    Ok(MemoryWrittenMany { commit, ids })
}

/// `memory.restore` (OP9).
pub(super) fn restore(
    call: &Call,
    params: MemoryRestoreParams,
) -> Result<MemoryWrittenOne, Refusal> {
    let base = commit_in(&params.base)?;
    let id = id_in(&params.id)?;
    let from = commit_in(&params.from)?;
    let parent = params.parent.as_deref().map(id_in).transpose()?;
    let draft = draft_in(params.draft)?;
    let scope = scope_in(&params.scope)?;
    let write = Write::begin(call, base, [&scope])?;
    let draft = cleaned(draft)?;
    let restore = |graph: &Graph<'_>, now| {
        actions::is_deleted(graph, &scope, &id)?;
        let (_, version) = version(call, base, &scope, &id, Some(from))?;
        actions::restore(graph, &scope, version, draft, parent.as_ref(), now)
    };
    one(write.run(restore)?)
}

/// One of the memory's `present` versions, the last one when none is named (RD6, OP8).
fn version(
    call: &Call,
    commit: CommitId,
    scope: &Scope,
    id: &NodeId,
    wanted: Option<CommitId>,
) -> Result<(CommitId, NodeFile), NoPlan> {
    let reader = &call.memory.reader;
    let path = MemoryPath::node(scope.clone(), id.clone());
    let history = reader.history(commit, &path, MAX_HISTORY, call.deadline)?;
    let entry = history.entries.iter().find(|entry| {
        entry.state == EntryState::Present && wanted.is_none_or(|wanted| entry.commit == wanted)
    });
    let Some(entry) = entry else {
        return Err(if history.cut {
            MemoryError::NotNow {
                reason: NotNow::Deadline,
            }
            .into()
        } else {
            MemoryRefusal::UnknownVersion.into()
        });
    };
    let node = reader.read_node(entry.commit, scope.clone(), id.clone(), call.deadline)?;
    Ok((entry.commit, node))
}

/// The commit a preview reads, once its scope and id were found right.
fn previewed(call: &Call, scope: &Scope, id: &NodeId) -> Result<CommitId, Refusal> {
    let trusted = trusted_tree(call)?;
    check_known(call, scope, trusted.as_ref().map(|(_, tree)| &**tree))?;
    let trusted = trusted.filter(|_| !id.is_root());
    let (commit, _) = trusted.ok_or(MemoryRefusal::UnknownMemory)?;
    Ok(commit)
}

/// `memory.deletePreview` (OP6).
pub(super) fn delete_preview(
    call: &Call,
    params: &MemoryDeletePreviewParams,
) -> Result<MemoryDeletePreviewResult, Refusal> {
    let id = id_in(&params.id)?;
    let scope = scope_in(&params.scope)?;
    let commit = previewed(call, &scope, &id)?;
    let tree = view(call, commit)?;
    let kept = kept_headers(call);
    let graph = Graph::new(&tree, &kept);
    let read = |error| call.refused(error);
    actions::memory(&graph, &scope, &id).map_err(|error| no_plan(call, error))?;
    let orphans = graph.orphans(&scope, &id).map_err(read)?;
    let mut keep_under = None;
    if !orphans.is_empty() {
        let parents = graph.open_parents(&scope, &id).map_err(read)?;
        let parents = graph.nearest_first(&scope, parents).map_err(read)?;
        keep_under = parents.first().map(ToString::to_string);
    }
    let more = count(orphans.len().saturating_sub(MAX_ORPHANS));
    let folder = scope_path(&call.shared.store, &scope);
    let mut sent = Vec::new();
    for orphan in orphans.into_iter().take(MAX_ORPHANS) {
        let node = graph.header(&MemoryPath::node(scope.clone(), orphan));
        let node = node.map_err(read)?;
        sent.push(ref_out(&scope, &node, folder.clone()));
    }
    let (linked_from, linked_from_more) = linked_from(call, commit, tree.files(), &id)?;
    Ok(MemoryDeletePreviewResult {
        commit: commit.to_string(),
        linked_from,
        linked_from_more,
        orphans: sent,
        orphans_more: more,
        keep_under,
    })
}

/// `memory.restorePreview` (OP8).
pub(super) fn restore_preview(
    call: &Call,
    params: &MemoryRestorePreviewParams,
) -> Result<MemoryRestorePreviewResult, Refusal> {
    let id = id_in(&params.id)?;
    let wanted = params.commit.as_deref().map(commit_in).transpose()?;
    let scope = scope_in(&params.scope)?;
    let commit = previewed(call, &scope, &id)?;
    let tree = view(call, commit)?;
    let kept = kept_headers(call);
    let graph = Graph::new(&tree, &kept);
    let read = |error| call.refused(error);
    let deleted = actions::is_deleted(&graph, &scope, &id).map_err(|error| no_plan(call, error))?;
    call.go_on()?;
    let version = version(call, commit, &scope, &id, wanted);
    let (from, mut node) = version.map_err(|error| no_plan(call, error))?;
    let (links, dropped) = actions::sort_links(&graph, node.links);
    node.links = links;
    let mut dropped_links = Vec::new();
    for link in dropped {
        let title = graph.deleted_title(&link.to).map_err(read)?;
        dropped_links.push(MemoryDroppedLink {
            to: link.to.to_string(),
            rel: rel_out(link.rel),
            title,
        });
    }
    let mut parents = Vec::new();
    if deleted {
        let folder = scope_path(&call.shared.store, &scope);
        let then = old_parents(call, from, &scope, &id).map_err(read)?;
        let still = |parent: &NodeId| graph.has(&MemoryPath::node(scope.clone(), parent.clone()));
        let then = then.into_iter().filter(still).collect();
        for parent in graph.nearest_first(&scope, then).map_err(read)? {
            let node = graph.header(&MemoryPath::node(scope.clone(), parent));
            let node = node.map_err(read)?;
            parents.push(ref_out(&scope, &node, folder.clone()));
        }
    } else {
        let now = graph.header(&MemoryPath::node(scope.clone(), id));
        node.pinned = now.map_err(read)?.pinned;
    }
    Ok(MemoryRestorePreviewResult {
        commit: commit.to_string(),
        from: from.to_string(),
        draft: draft_out(node),
        dropped_links,
        deleted,
        parents,
    })
}

/// What linked the memory with `open` at `commit`; nothing when that commit, perhaps an accepted outside one, can't be read whole.
fn old_parents(
    call: &Call,
    commit: CommitId,
    scope: &Scope,
    id: &NodeId,
) -> Result<Vec<NodeId>, MemoryError> {
    let tree = match call.memory.reader.tree_view(commit, call.deadline) {
        Ok(tree) => Wanted { tree, call },
        Err(error) if is_failure(&error) => return Err(error),
        Err(_) => return Ok(Vec::new()),
    };
    Graph::new(&tree, &kept_headers(call)).open_parents(scope, id)
}
