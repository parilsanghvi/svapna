//! Memory's values as the app is sent them, and the app's as memory takes them (M4 WT).

use serde::de::DeserializeOwned;
use serde_json::Value;
use svapna_memory::{
    Action, Actor, Author, CodeRef, CommitId, EntryState, Kind, Limit, Link, LiveRef, NodeFile,
    NodeId, Rel, Scope, Source,
};
use svapna_protocol::{
    MemoryAction, MemoryActor, MemoryAuthor, MemoryCap, MemoryCodeRef, MemoryEvidence, MemoryItem,
    MemoryKind, MemoryLink, MemoryLive, MemoryNode, MemoryRel, MemoryScope, MemorySource,
    MemoryVersionState,
};
use svapna_store::{ProjectId, Store};

use super::serve::Refusal;

/// The closed value a name stands for on the wire.
pub(super) fn word<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_value(Value::String(name.to_owned())).ok()
}

pub(super) fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The project's last known folder, when its record can be read (WT2).
pub(super) fn project_path(store: &Store, project: &ProjectId) -> Option<String> {
    let project = store.load_project(project).ok()?;
    Some(project.last_known_path)
}

/// As [`project_path`], for a scope; the user's has none.
pub(super) fn scope_path(store: &Store, scope: &Scope) -> Option<String> {
    match scope {
        Scope::User => None,
        Scope::Project(project) => project_path(store, project),
    }
}

pub(super) fn scope_out(scope: &Scope) -> MemoryScope {
    match scope {
        Scope::User => MemoryScope::User,
        Scope::Project(project) => MemoryScope::Project {
            project_id: project.as_str().to_owned(),
        },
    }
}

/// A scope by its form alone (WT1, WT7).
pub(super) fn scope_in(scope: &MemoryScope) -> Result<Scope, Refusal> {
    match scope {
        MemoryScope::User => Ok(Scope::User),
        MemoryScope::Project { project_id } => ProjectId::parse(project_id)
            .map(Scope::Project)
            .map_err(|_| Refusal::UnknownProject),
    }
}

pub(super) fn id_in(id: &str) -> Result<NodeId, Refusal> {
    NodeId::parse(id).ok_or(Refusal::InvalidParams)
}

pub(super) fn commit_in(commit: &str) -> Result<CommitId, Refusal> {
    CommitId::parse(commit).ok_or(Refusal::InvalidParams)
}

pub(super) fn live_in(live: &MemoryLive) -> Result<LiveRef, Refusal> {
    match live {
        MemoryLive::At { commit } => commit_in(commit).map(LiveRef::At),
        MemoryLive::Absent => Ok(LiveRef::Absent),
        MemoryLive::Foreign => Ok(LiveRef::Foreign),
    }
}

pub(super) fn live_out(live: LiveRef) -> MemoryLive {
    match live {
        LiveRef::At(commit) => MemoryLive::At {
            commit: commit.to_string(),
        },
        LiveRef::Absent => MemoryLive::Absent,
        LiveRef::Foreign => MemoryLive::Foreign,
    }
}

pub(super) fn cap_out(cap: Limit) -> MemoryCap {
    match cap {
        Limit::File => MemoryCap::File,
        Limit::Commit => MemoryCap::Commit,
        Limit::Tree => MemoryCap::Tree,
        Limit::Entries => MemoryCap::Entries,
        Limit::Total => MemoryCap::Total,
    }
}

pub(super) fn rel_out(rel: Rel) -> MemoryRel {
    match rel {
        Rel::Open => MemoryRel::Open,
        Rel::Conflicts => MemoryRel::Conflicts,
    }
}

pub(super) fn kind_out(kind: Kind) -> MemoryKind {
    match kind {
        Kind::Index => MemoryKind::Index,
        Kind::UserPreference => MemoryKind::UserPreference,
        Kind::ProjectConvention => MemoryKind::ProjectConvention,
        Kind::ProjectPointer => MemoryKind::ProjectPointer,
        Kind::Behavior => MemoryKind::Behavior,
        Kind::AiFailure => MemoryKind::AiFailure,
    }
}

fn source_out(source: Source) -> MemorySource {
    match source {
        Source::UserTyped => MemorySource::UserTyped,
        Source::UserPasted => MemorySource::UserPasted,
        Source::Repo => MemorySource::Repo,
        Source::ToolOutput => MemorySource::ToolOutput,
        Source::UserReply => MemorySource::UserReply,
        Source::HarnessFact => MemorySource::HarnessFact,
    }
}

pub(super) fn actor_out(actor: Actor) -> MemoryActor {
    match actor {
        Actor::User => MemoryActor::User,
        Actor::Dream => MemoryActor::Dream,
        Actor::Svapna => MemoryActor::Svapna,
    }
}

/// `None` for a dream, which the wire has no word for yet.
pub(super) fn action_out(action: Action) -> Option<MemoryAction> {
    Some(match action {
        Action::Init => MemoryAction::Init,
        Action::Create => MemoryAction::Create,
        Action::Edit => MemoryAction::Edit,
        Action::Delete => MemoryAction::Delete,
        Action::Restore => MemoryAction::Restore,
        Action::Pin => MemoryAction::Pin,
        Action::Relink => MemoryAction::Relink,
        Action::Acknowledge => MemoryAction::Acknowledge,
        Action::Dream => return None,
    })
}

pub(super) fn state_out(state: EntryState) -> MemoryVersionState {
    match state {
        EntryState::Present => MemoryVersionState::Present,
        EntryState::Removed => MemoryVersionState::Removed,
        EntryState::Unreadable => MemoryVersionState::Unreadable,
    }
}

pub(super) fn links_out(links: &[Link]) -> Vec<MemoryLink> {
    links
        .iter()
        .map(|link| MemoryLink {
            to: link.to.to_string(),
            rel: rel_out(link.rel),
        })
        .collect()
}

pub(super) fn code_refs_out(code_refs: Vec<CodeRef>) -> Vec<MemoryCodeRef> {
    let code_refs = code_refs.into_iter();
    let code_ref_out = |code_ref: CodeRef| MemoryCodeRef {
        path: code_ref.path,
        symbol: code_ref.symbol,
        branch: code_ref.branch,
        commit: code_ref.commit,
    };
    code_refs.map(code_ref_out).collect()
}

pub(super) fn item_out(scope: &Scope, node: &NodeFile) -> MemoryItem {
    MemoryItem {
        id: node.id.to_string(),
        scope: scope_out(scope),
        title: node.title.clone(),
        kind: kind_out(node.kind),
        links: links_out(&node.links),
        pinned: node.pinned,
        protected: node.protected,
        code_ref_count: count(node.code_refs.len()),
    }
}

/// A whole memory; its text goes out as stored (WT3).
pub(super) fn node_out(scope: &Scope, node: NodeFile) -> MemoryNode {
    let (author, model, dream_logic) = match node.author {
        Author::User => (MemoryAuthor::User, None, None),
        Author::Dream { model, dream_logic } => (MemoryAuthor::Dream, model, Some(dream_logic)),
    };
    MemoryNode {
        id: node.id.to_string(),
        scope: scope_out(scope),
        title: node.title,
        kind: kind_out(node.kind),
        summary: node.summary,
        open_when: node.open_when,
        links: links_out(&node.links),
        code_refs: code_refs_out(node.code_refs),
        pinned: node.pinned,
        protected: node.protected,
        author,
        model,
        dream_logic,
        created: node.created.as_str().to_owned(),
        updated: node.updated.as_str().to_owned(),
        evidence: node
            .evidence
            .into_iter()
            .map(|item| MemoryEvidence {
                date: item.date.as_str().to_owned(),
                hash: item.hash.to_string(),
                source: source_out(item.source),
                project_id: item.project.as_str().to_owned(),
                snippet: item.snippet,
                question: item.question,
            })
            .collect(),
        body: node.body,
    }
}
