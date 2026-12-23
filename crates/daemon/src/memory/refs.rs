//! Whether what code references point at is still there, and where a project is now (M4 CC).

use std::collections::HashMap;
use std::time::Duration;

use svapna_memory::{
    AtCommit, AtTip, Checkout, CodeRef, MemoryPath, NoHead, NodeId, PathKind, RefState, Scope,
    SymbolState, Unchecked,
};
use svapna_protocol::{
    MemoryCheckCodeRefsParams, MemoryCheckCodeRefsResult, MemoryHeadParams, MemoryHeadResult,
    MemoryRefAtCommit, MemoryRefAtTip, MemoryRefState, MemoryRefSymbol, MemoryRefTip,
    MemoryRefusal,
};
use svapna_store::ProjectId;

use super::checkout::{checkout_of, folder_of};
use super::reads::{check_known, header, trusted_tree};
use super::serve::{Call, Refusal};
use super::wire::{commit_in, count, id_in, word};

pub(super) const PROJECT_LIMIT: Duration = Duration::from_secs(20);
const NODE_LIMIT: Duration = Duration::from_secs(10);

fn project_in(project: &str) -> Result<ProjectId, Refusal> {
    ProjectId::parse(project).map_err(|_| Refusal::UnknownProject)
}

/// `memory.checkCodeRefs` (CC1, CC2, CC8).
pub(super) fn check(
    call: &mut Call,
    params: &MemoryCheckCodeRefsParams,
) -> Result<MemoryCheckCodeRefsResult, Refusal> {
    let project = project_in(&params.project_id)?;
    let shown = params.commit.as_deref().map(commit_in).transpose()?;
    let only = params.id.as_deref().map(id_in).transpose()?;
    if only.is_some() {
        call.deadline -= PROJECT_LIMIT.saturating_sub(NODE_LIMIT);
    }
    let call = &*call;
    let scope = Scope::Project(project.clone());
    let trusted = trusted_tree(call)?;
    check_known(call, &scope, trusted.as_ref().map(|(_, tree)| &**tree))?;
    let now = trusted.as_ref().map(|(commit, _)| *commit);
    if shown != now {
        return Err(Refusal::with(MemoryRefusal::StaleView, |data| {
            data.commit = now.map(|commit| commit.to_string());
        }));
    }
    let mut found = MemoryCheckCodeRefsResult {
        commit: now.map(|commit| commit.to_string()),
        refs: Vec::new(),
        tips: Vec::new(),
    };
    let Some((commit, tree)) = trusted else {
        return Ok(found);
    };
    if let Some(id) = &only {
        let path = MemoryPath::node(scope.clone(), id.clone());
        if id.is_root() || !tree.files.contains_key(&path) {
            return Err(MemoryRefusal::UnknownMemory.into());
        }
    }
    let mut places: Vec<(NodeId, usize)> = Vec::new();
    let mut refs: Vec<CodeRef> = Vec::new();
    let wanted = tree.files.iter().filter(|(path, _)| {
        path.kind() == PathKind::Node
            && *path.scope() == scope
            && only.as_ref().is_none_or(|id| path.id() == id)
    });
    for (path, file) in wanted {
        let node = header(call, commit, path, *file)?;
        for (index, code_ref) in node.code_refs.iter().enumerate() {
            places.push((path.id().clone(), index));
            refs.push(code_ref.clone());
        }
    }
    if refs.is_empty() {
        return Ok(found);
    }
    let states = if let Some(checkout) = checkout_of(call, &project, call.deadline) {
        let resolver = call.memory.resolver.until(call.deadline, &*call.given_up);
        if only.is_some() {
            resolver.check_node(&project, &checkout, commit, &refs)
        } else {
            resolver.check_project(&project, &checkout, commit, &refs)
        }
    } else {
        let failed = |code_ref| RefState::failed(code_ref, Unchecked::GitFailed);
        refs.iter().map(failed).collect()
    };
    call.connected()?;
    let mut tips = HashMap::new();
    for ((id, index), state) in places.into_iter().zip(states) {
        let tip = state.tip.clone().map(|tip| {
            *tips
                .entry((tip.name, tip.commit))
                .or_insert_with_key(|(name, commit)| {
                    found.tips.push(MemoryRefTip {
                        name: name.clone(),
                        commit: commit.clone(),
                    });
                    count(found.tips.len() - 1)
                })
        });
        found.refs.push(state_out(&id, index, &state, tip));
    }
    found
        .refs
        .sort_by(|a, b| (&a.id, a.index).cmp(&(&b.id, b.index)));
    Ok(found)
}

fn state_out(id: &NodeId, index: usize, state: &RefState, tip: Option<u32>) -> MemoryRefState {
    MemoryRefState {
        id: id.to_string(),
        index: count(index),
        at_commit: match state.at_commit {
            AtCommit::Present => MemoryRefAtCommit::Present,
            AtCommit::CommitMissing => MemoryRefAtCommit::CommitMissing,
            AtCommit::PathMissing => MemoryRefAtCommit::PathMissing,
            AtCommit::Unchecked(_) => MemoryRefAtCommit::Unchecked,
        },
        at_tip: match state.at_tip {
            AtTip::None => MemoryRefAtTip::None,
            AtTip::Present => MemoryRefAtTip::Present,
            AtTip::PathMissing => MemoryRefAtTip::PathMissing,
            AtTip::Unchecked(_) => MemoryRefAtTip::Unchecked,
        },
        symbol: match state.symbol {
            SymbolState::None => MemoryRefSymbol::None,
            SymbolState::Present => MemoryRefSymbol::Present,
            SymbolState::Missing => MemoryRefSymbol::Missing,
            SymbolState::NotCheckedYet => MemoryRefSymbol::NotCheckedYet,
            SymbolState::Unchecked(_) => MemoryRefSymbol::Unchecked,
        },
        tip,
        cause: state.cause().and_then(|cause| word(cause.as_str())),
        stale: state.is_stale(),
        commit_gone: state.at_commit == AtCommit::CommitMissing,
    }
}

/// `memory.head` (CC6).
pub(super) fn head(call: &Call, params: &MemoryHeadParams) -> Result<MemoryHeadResult, Refusal> {
    let project = project_in(&params.project_id)?;
    let checkout = if let Ok(record) = call.shared.store.load_project(&project) {
        folder_of(call, record, call.deadline)
    } else {
        let trusted = trusted_tree(call)?;
        let tree = trusted.as_ref().map(|(_, tree)| &**tree);
        check_known(call, &Scope::Project(project), tree)?;
        Some(Checkout::None)
    };
    call.connected()?;
    let resolver = call.memory.resolver.until(call.deadline, &*call.given_up);
    let head = checkout
        .ok_or(NoHead::Unchecked(Unchecked::GitFailed))
        .and_then(|checkout| resolver.head(&checkout));
    call.connected()?;
    match head {
        Ok(head) => Ok(MemoryHeadResult {
            branch: head.branch,
            commit: head.commit,
        }),
        Err(NoHead::NoCommits) => Err(MemoryRefusal::NoCommits.into()),
        Err(NoHead::Unchecked(cause)) => Err(Refusal::with(MemoryRefusal::NoHead, |data| {
            data.cause = word(cause.as_str());
        })),
    }
}
