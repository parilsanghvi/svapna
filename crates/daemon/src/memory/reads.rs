//! What the app reads of memory, always from the commit svapna trusts (M4 RD).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use svapna_memory::{
    Action, CommitId, EntryState, FileEntry, History, HistoryEntry, MAX_HISTORY, MemoryPath,
    NodeFile, NodeId, PathKind, Scope, Timestamp, Tombstone, Tree,
};
use svapna_protocol::{
    MemoryDeletedItem, MemoryDeletedParams, MemoryDeletedResult, MemoryGraphParams,
    MemoryGraphResult, MemoryHistoryParams, MemoryHistoryResult, MemoryItem, MemoryLinkedFrom,
    MemoryNodeParams, MemoryNodeResult, MemoryRef, MemoryRefusal, MemoryScopeInfo,
    MemoryScopesParams, MemoryScopesResult, MemoryVersion, MemoryVersionParams,
    MemoryVersionResult,
};

use super::graph::Known;
use super::serve::{Call, Refusal};
use super::wire::{
    action_out, actor_out, commit_in, count, id_in, item_out, links_out, node_out, rel_out,
    scope_in, scope_out, scope_path, state_out,
};

const MAX_SCOPES: usize = 1_000;
const MAX_LINKED_FROM: usize = 200;
const MAX_DELETED: usize = 1_000;

/// A node without its body: the one the checker keeps, or one read now (RD8).
pub(super) fn header(
    call: &Call,
    commit: CommitId,
    path: &MemoryPath,
    file: FileEntry,
) -> Result<Known, Refusal> {
    if let Some(header) = call.shared.memory.checker.header(file.id) {
        return Ok(Known::Kept(header));
    }
    let read = call.reader()?.read_blob(commit, path, call.deadline);
    let node = read.and_then(|bytes| NodeFile::parse(path, &bytes));
    node.map(|node| Known::Read(Box::new(node)))
        .map_err(|error| call.refused(error))
}

fn whole_tree(call: &Call, commit: CommitId) -> Result<Arc<Tree>, Refusal> {
    let tree = call.reader()?.read_tree(commit, call.deadline);
    let tree = tree.map_err(|error| call.refused(error))?;
    tree.whole().map_err(|error| call.refused(error))?;
    Ok(tree)
}

/// The trusted commit and its tree; `None` when nothing is accepted yet (RD1).
pub(super) fn trusted_tree(call: &Call) -> Result<Option<(CommitId, Arc<Tree>)>, Refusal> {
    let commit = call.trusted()?;
    commit
        .map(|commit| Ok((commit, whole_tree(call, commit)?)))
        .transpose()
}

/// Refuses a project with neither a readable record nor a folder in the tree (WT1).
pub(super) fn check_known(call: &Call, scope: &Scope, tree: Option<&Tree>) -> Result<(), Refusal> {
    let Scope::Project(project) = scope else {
        return Ok(());
    };
    let has_folder = tree.is_some_and(|tree| tree.files.keys().any(|path| path.scope() == scope));
    if has_folder || call.shared.store.load_project(project).is_ok() {
        Ok(())
    } else {
        Err(Refusal::UnknownProject)
    }
}

/// `memory.scopes` (RD2).
pub(super) fn scopes(call: &Call, _: &MemoryScopesParams) -> Result<MemoryScopesResult, Refusal> {
    let trusted = trusted_tree(call)?;
    let mut counts = BTreeMap::from([(Scope::User, (0, 0))]);
    let files = trusted.iter().flat_map(|(_, tree)| tree.files.keys());
    for path in files {
        let (memories, deleted) = counts.entry(path.scope().clone()).or_default();
        match path.kind() {
            PathKind::Node => *memories += 1,
            PathKind::Tombstone => *deleted += 1,
            PathKind::Root | PathKind::Bench => {}
        }
    }
    let more = count(counts.len().saturating_sub(MAX_SCOPES));
    let mut scopes = Vec::new();
    for (scope, (memories, deleted)) in counts.into_iter().take(MAX_SCOPES) {
        call.go_on()?;
        scopes.push(MemoryScopeInfo {
            project_path: scope_path(&call.shared.store, &scope),
            scope: scope_out(&scope),
            memories,
            deleted,
        });
    }
    Ok(MemoryScopesResult {
        commit: trusted.map(|(commit, _)| commit.to_string()),
        scopes,
        more,
    })
}

/// `memory.graph` (RD3).
pub(super) fn graph(call: &Call, params: &MemoryGraphParams) -> Result<MemoryGraphResult, Refusal> {
    let scope = scope_in(&params.scope)?;
    let trusted = trusted_tree(call)?;
    check_known(call, &scope, trusted.as_ref().map(|(_, tree)| &**tree))?;
    let mut found = MemoryGraphResult {
        commit: None,
        scope: scope_out(&scope),
        root: Vec::new(),
        items: Vec::new(),
        linked: Vec::new(),
    };
    let Some((commit, tree)) = trusted else {
        return Ok(found);
    };
    found.commit = Some(commit.to_string());
    let mut reached = Vec::new();
    for (path, file) in tree.files.iter().filter(|(path, _)| *path.scope() == scope) {
        let is_root = path.kind() == PathKind::Root;
        if !is_root && path.kind() != PathKind::Node {
            continue;
        }
        let node = header(call, commit, path, *file)?;
        reached.extend(node.links.iter().map(|link| link.to.clone()));
        if is_root {
            found.root = links_out(&node.links);
        } else {
            found.items.push(item_out(&scope, &node));
        }
    }
    if scope != Scope::User {
        found.linked = user_items(call, commit, &tree, reached)?;
    }
    Ok(found)
}

/// Every user memory that links lead to from `reached`, by id (RD3).
fn user_items(
    call: &Call,
    commit: CommitId,
    tree: &Tree,
    mut reached: Vec<NodeId>,
) -> Result<Vec<MemoryItem>, Refusal> {
    let mut items = BTreeMap::new();
    while let Some(id) = reached.pop() {
        if items.contains_key(&id) {
            continue;
        }
        let path = MemoryPath::node(Scope::User, id.clone());
        let Some(file) = tree.files.get(&path) else {
            continue;
        };
        let node = header(call, commit, &path, *file)?;
        reached.extend(node.links.iter().map(|link| link.to.clone()));
        items.insert(id, item_out(&Scope::User, &node));
    }
    Ok(items.into_values().collect())
}

/// `memory.node` (RD4).
pub(super) fn node(call: &Call, params: &MemoryNodeParams) -> Result<MemoryNodeResult, Refusal> {
    let scope = scope_in(&params.scope)?;
    let id = id_in(&params.id)?;
    let trusted = trusted_tree(call)?;
    check_known(call, &scope, trusted.as_ref().map(|(_, tree)| &**tree))?;
    let unknown = || Refusal::from(MemoryRefusal::UnknownMemory);
    let (commit, tree) = trusted.filter(|_| !id.is_root()).ok_or_else(unknown)?;
    let path = MemoryPath::node(scope.clone(), id.clone());
    let is_there = tree.files.contains_key(&path) || is_benched(call, &tree.files, &scope, &id)?;
    if !is_there {
        let deleted = MemoryPath::tombstone(scope, id)
            .is_some_and(|tombstone| tree.files.contains_key(&tombstone));
        return Err(if deleted {
            MemoryRefusal::DeletedMemory.into()
        } else {
            unknown()
        });
    }
    let (linked_from, linked_from_more) = linked_from(call, commit, &tree.files, &id)?;
    Ok(MemoryNodeResult {
        commit: commit.to_string(),
        node: read_node(call, commit, &scope, &id)?,
        linked_from,
        linked_from_more,
    })
}

/// Whether the memory is on the bench and the user may open it from there; refuses one that a dream still checks (V2.5 D10a SM6).
pub(super) fn is_benched(
    call: &Call,
    files: &BTreeMap<MemoryPath, FileEntry>,
    scope: &Scope,
    id: &NodeId,
) -> Result<bool, Refusal> {
    let has = |path: &MemoryPath| files.contains_key(path);
    let bench = MemoryPath::bench(scope.clone(), id.clone());
    if has(&MemoryPath::node(scope.clone(), id.clone())) || !bench.is_some_and(|path| has(&path)) {
        return Ok(false);
    }
    let dreams = call.shared.pending.dreams();
    let dreams = dreams.ok_or(MemoryRefusal::NotReady)?;
    if dreams.is_checking(id)? {
        return Err(MemoryRefusal::NotAllowed.into());
    }
    Ok(true)
}

fn read_node(
    call: &Call,
    commit: CommitId,
    scope: &Scope,
    id: &NodeId,
) -> Result<svapna_protocol::MemoryNode, Refusal> {
    let read = call
        .reader()?
        .read_memory(commit, (scope, id), call.deadline);
    read.map(|node| node_out(scope, node))
        .map_err(|error| call.refused(error))
}

/// The links to `id` from every scope, and how many were left out (RD4).
pub(super) fn linked_from(
    call: &Call,
    commit: CommitId,
    files: &BTreeMap<MemoryPath, FileEntry>,
    id: &NodeId,
) -> Result<(Vec<MemoryLinkedFrom>, u32), Refusal> {
    let mut links = Vec::new();
    for (path, file) in files {
        if !matches!(path.kind(), PathKind::Root | PathKind::Node) {
            continue;
        }
        let node = header(call, commit, path, *file)?;
        let title = (path.kind() == PathKind::Node).then(|| node.title.clone());
        let to_it = node.links.iter().filter(|link| link.to == *id);
        links.extend(to_it.map(|link| (path, title.clone(), link.rel)));
    }
    links.sort_by(|(a, ..), (b, ..)| (a.scope(), a.id()).cmp(&(b.scope(), b.id())));
    let more = count(links.len().saturating_sub(MAX_LINKED_FROM));
    let mut folders = HashMap::new();
    let sent = links
        .into_iter()
        .take(MAX_LINKED_FROM)
        .map(|(path, title, rel)| {
            let scope = path.scope();
            let folder = folders
                .entry(scope)
                .or_insert_with(|| scope_path(&call.shared.store, scope));
            MemoryLinkedFrom {
                from: MemoryRef {
                    scope: scope_out(scope),
                    id: path.id().to_string(),
                    title,
                    project_path: folder.clone(),
                },
                rel: rel_out(rel),
            }
        })
        .collect();
    Ok((sent, more))
}

/// The commit, the scope and the history that `memory.history` and `memory.version` start from.
fn past(
    call: &Call,
    scope: &svapna_protocol::MemoryScope,
    id: &str,
) -> Result<(CommitId, MemoryPath, History), Refusal> {
    let scope = scope_in(scope)?;
    let id = id_in(id)?;
    let trusted = trusted_tree(call)?;
    check_known(call, &scope, trusted.as_ref().map(|(_, tree)| &**tree))?;
    let unknown = || Refusal::from(MemoryRefusal::UnknownMemory);
    let (commit, _) = trusted.filter(|_| !id.is_root()).ok_or_else(unknown)?;
    let path = MemoryPath::node(scope, id);
    let history = call.reader()?.memory_history(
        commit,
        (path.scope(), path.id()),
        MAX_HISTORY,
        call.deadline,
    );
    let history = history.map_err(|error| call.refused(error))?;
    if history.cut {
        call.connected()?;
    }
    if history.entries.is_empty() {
        return Err(unknown());
    }
    Ok((commit, path, history))
}

/// `memory.history` (RD5).
pub(super) fn history(
    call: &Call,
    params: &MemoryHistoryParams,
) -> Result<MemoryHistoryResult, Refusal> {
    let (commit, path, History { entries, cut }) = past(call, &params.scope, &params.id)?;
    let goes_on = || {
        let more = call.reader().and_then(|reader| {
            let more = reader.history_goes_on(commit, (path.scope(), path.id()), call.deadline);
            more.map_err(|error| call.refused(error))
        });
        more.or_else(|refusal| match refusal {
            Refusal::Because(data) if data.reason == MemoryRefusal::NotReady => Ok(true),
            refusal => Err(refusal),
        })
    };
    let more = cut || (entries.len() == MAX_HISTORY && goes_on()?);
    let versions = entries.iter().enumerate().map(|(at, entry)| {
        let older = entries.get(at + 1);
        let is_first = match older {
            Some(older) => older.state == EntryState::Removed,
            None => !more,
        };
        version_out(entry, path.id(), is_first)
    });
    Ok(MemoryHistoryResult {
        commit: commit.to_string(),
        versions: versions.collect(),
        more,
    })
}

/// One version; `is_first` when the commit before it had no such file.
fn version_out(entry: &HistoryEntry, id: &NodeId, is_first: bool) -> MemoryVersion {
    let trailers = entry.trailers.as_ref().filter(|_| !entry.outside);
    MemoryVersion {
        commit: entry.commit.to_string(),
        at: entry.time.map(|at| Timestamp::at(at).as_str().to_owned()),
        actor: trailers.map(|trailers| actor_out(trailers.actor)),
        action: trailers.map(|trailers| action_out(trailers.action)),
        own: trailers.map(|trailers| match trailers.action {
            Action::Create => is_first,
            Action::Restore => trailers.restored.contains(id),
            Action::Delete => entry.state == EntryState::Removed,
            Action::Edit | Action::Pin | Action::Relink | Action::Dream | Action::Undo => true,
            Action::Init | Action::Acknowledge => false,
        }),
        outside: entry.outside,
        state: state_out(entry.state),
    }
}

/// `memory.version` (RD6).
pub(super) fn version(
    call: &Call,
    params: &MemoryVersionParams,
) -> Result<MemoryVersionResult, Refusal> {
    let wanted = commit_in(&params.commit)?;
    let (commit, path, history) = past(call, &params.scope, &params.id)?;
    let is_version = history
        .entries
        .iter()
        .any(|entry| entry.commit == wanted && entry.state == EntryState::Present);
    if !is_version {
        let reason = if history.cut {
            MemoryRefusal::NotReady
        } else {
            MemoryRefusal::UnknownVersion
        };
        return Err(reason.into());
    }
    Ok(MemoryVersionResult {
        commit: commit.to_string(),
        node: read_node(call, wanted, path.scope(), path.id())?,
    })
}

/// `memory.deleted` (RD7).
pub(super) fn deleted(
    call: &Call,
    params: &MemoryDeletedParams,
) -> Result<MemoryDeletedResult, Refusal> {
    let scope = scope_in(&params.scope)?;
    let only = params.id.as_deref().map(id_in).transpose()?;
    let trusted = trusted_tree(call)?;
    check_known(call, &scope, trusted.as_ref().map(|(_, tree)| &**tree))?;
    let mut found = Vec::new();
    if let Some((commit, tree)) = &trusted {
        let wanted = tree.files.keys().filter(|path| {
            path.kind() == PathKind::Tombstone
                && *path.scope() == scope
                && only.as_ref().is_none_or(|id| path.id() == id)
        });
        for path in wanted {
            let read = call.reader()?.read_blob(*commit, path, call.deadline);
            let entry = read.and_then(|bytes| Tombstone::parse(path, &bytes));
            found.push(entry.map_err(|error| call.refused(error))?);
        }
    }
    found.sort_by(|a, b| b.deleted.cmp(&a.deleted).then_with(|| a.id.cmp(&b.id)));
    let more = found.len() > MAX_DELETED;
    let items = found
        .into_iter()
        .take(MAX_DELETED)
        .map(|entry| MemoryDeletedItem {
            id: entry.id.to_string(),
            title: entry.title,
            deleted: entry.deleted.as_str().to_owned(),
        });
    Ok(MemoryDeletedResult {
        commit: trusted.as_ref().map(|(commit, _)| commit.to_string()),
        items: items.collect(),
        more,
    })
}
