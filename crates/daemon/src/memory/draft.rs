//! What the user types, between the wire and memory (M4 WT4, WT7, OP8).

use svapna_memory::{CodeRef, Kind, Link, NodeFile, Rel, Scope};
use svapna_protocol::{MemoryCodeRef, MemoryDraft, MemoryKind, MemoryLink, MemoryRef, MemoryRel};

use super::serve::Refusal;
use super::typed::Draft;
use super::wire::{code_refs_out, id_in, kind_out, links_out, scope_out};

/// The most text one request may hold (WT4).
const MAX_TYPED: usize = 64 * 1024;

fn kind_in(kind: MemoryKind) -> Kind {
    match kind {
        MemoryKind::Index => Kind::Index,
        MemoryKind::UserPreference => Kind::UserPreference,
        MemoryKind::ProjectConvention => Kind::ProjectConvention,
        MemoryKind::ProjectPointer => Kind::ProjectPointer,
        MemoryKind::Behavior => Kind::Behavior,
        MemoryKind::AiFailure => Kind::AiFailure,
    }
}

pub(super) fn links_in(links: &[MemoryLink]) -> Result<Vec<Link>, Refusal> {
    let link_in = |link: &MemoryLink| {
        Ok(Link {
            to: id_in(&link.to)?,
            rel: match link.rel {
                MemoryRel::Open => Rel::Open,
                MemoryRel::Conflicts => Rel::Conflicts,
            },
        })
    };
    links.iter().map(link_in).collect()
}

/// Refuses more text than one request may hold (WT4).
pub(super) fn check_size<'t>(texts: impl IntoIterator<Item = &'t str>) -> Result<(), Refusal> {
    let bytes: usize = texts.into_iter().map(str::len).sum();
    if bytes > MAX_TYPED {
        return Err(Refusal::InvalidParams);
    }
    Ok(())
}

/// What the user typed, as it was sent (WT4, WT7).
pub(super) fn draft_in(draft: MemoryDraft) -> Result<Draft, Refusal> {
    let texts = [&draft.title, &draft.summary, &draft.open_when, &draft.body];
    let ids = draft.links.iter().map(|link| &link.to);
    let code_refs = draft.code_refs.iter().flat_map(|code_ref| {
        let parts = [Some(&code_ref.path), code_ref.symbol.as_ref()];
        let more = [code_ref.branch.as_ref(), Some(&code_ref.commit)];
        parts.into_iter().chain(more).flatten()
    });
    let all = texts.into_iter().chain(ids).chain(code_refs);
    check_size(all.map(String::as_str))?;
    let code_ref_in = |code_ref: MemoryCodeRef| CodeRef {
        path: code_ref.path,
        symbol: code_ref.symbol,
        branch: code_ref.branch,
        commit: code_ref.commit,
    };
    Ok(Draft {
        links: links_in(&draft.links)?,
        title: draft.title,
        kind: kind_in(draft.kind),
        summary: draft.summary,
        open_when: draft.open_when,
        code_refs: draft.code_refs.into_iter().map(code_ref_in).collect(),
        pinned: draft.pinned,
        body: draft.body,
    })
}

/// A version as the user may restore it (OP8).
pub(super) fn draft_out(node: NodeFile) -> MemoryDraft {
    MemoryDraft {
        title: node.title,
        kind: kind_out(node.kind),
        summary: node.summary,
        open_when: node.open_when,
        links: links_out(&node.links),
        code_refs: code_refs_out(node.code_refs),
        pinned: node.pinned,
        body: node.body,
    }
}

/// A memory of `scope`, or its root, which has no title (WT2).
pub(super) fn ref_out(scope: &Scope, node: &NodeFile, project_path: Option<String>) -> MemoryRef {
    MemoryRef {
        scope: scope_out(scope),
        id: node.id.to_string(),
        title: (!node.id.is_root()).then(|| node.title.clone()),
        project_path,
    }
}
