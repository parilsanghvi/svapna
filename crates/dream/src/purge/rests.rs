//! Which memories rest on a chat (V2.5 D10a CD1).

use std::collections::{BTreeMap, HashSet};

use svapna_memory::{Evidence, Hash, Kind, NodeFile, NodeId, Scope};
use svapna_store::{ChatId, ChatShape};

use crate::change::BenchState;
use crate::state::LedgerState;
use crate::view::{hashes_of, is_from};
use crate::writer::{Shelf, is_users, rests};

/// How many places of a message are tried for a chat of which nothing is kept.
const SPANS: usize = 1000;

/// A memory that rests on a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resting {
    /// Its scope.
    pub scope: Scope,
    /// Its id.
    pub id: NodeId,
    /// Whether it was live and is hidden on the bench now.
    pub is_stale: bool,
}

/// What a chat leaves behind in memory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Behind {
    /// The memories that only the user's word takes away.
    pub listed: Vec<Resting>,
    /// Those that nobody has let go live yet and that can't rest on anything else.
    pub dropped: Vec<(Scope, NodeId)>,
    /// Those on the bench that only lose this evidence.
    pub thinned: Vec<(Scope, NodeId, Vec<Hash>)>,
}

/// Those of the hashes `wanted` that are of evidence from the chat.
pub(crate) fn evidence_from(
    ledger: &LedgerState,
    (chat, shape): (&ChatId, Option<&ChatShape>),
    wanted: &HashSet<Hash>,
) -> HashSet<Hash> {
    if wanted.is_empty() {
        return HashSet::new();
    }
    let all = shape.into_iter().flat_map(|shape| hashes_of(chat, shape));
    let mut found: HashSet<Hash> = all.filter(|hash| wanted.contains(hash)).collect();
    // The shape has every place of its messages, but a task's record may have been unreadable.
    let spans = if shape.is_some() { 0 } else { SPANS };
    let sources = ledger.nodes.values().flat_map(|node| &node.sources);
    let mut sources: Vec<_> = sources.filter(|source| source.chat == *chat).collect();
    sources.sort_by(|a, b| (a.message, &a.task).cmp(&(b.message, &b.task)));
    sources.dedup_by(|a, b| (a.message, &a.task) == (b.message, &b.task));
    let is_theirs = |hash: &Hash| sources.iter().any(|source| is_from(source, *hash, spans));
    found.extend(wanted.iter().copied().filter(is_theirs));
    found
}

/// What rests on the chat; `old` has the memories on the bench from before a fresh start, with whether they were live.
pub(crate) fn behind(
    (files, ledger): (&Shelf, &LedgerState),
    chat: (&ChatId, Option<&ChatShape>),
    old: &BTreeMap<(Scope, NodeId), bool>,
) -> Behind {
    let all = files.all_live().chain(files.benched());
    let wanted = all.flat_map(|(_, node)| node.evidence.iter().map(|item| item.hash));
    let gone = evidence_from(ledger, chat, &wanted.collect());
    let is_theirs = |node: &NodeFile| {
        let known = ledger.nodes.get(&node.id);
        let mut sources = known.into_iter().flat_map(|known| &known.sources);
        node.kind != Kind::Index
            && (node.evidence.iter().any(|item| gone.contains(&item.hash))
                || sources.any(|source| source.chat == *chat.0))
    };
    let resting = |scope: &Scope, node: &NodeFile, is_stale| Resting {
        scope: scope.clone(),
        id: node.id.clone(),
        is_stale,
    };
    let live = files.all_live().filter(|(_, node)| is_theirs(node));
    let mut behind = Behind {
        listed: live
            .map(|(scope, node)| resting(scope, node, false))
            .collect(),
        ..Behind::default()
    };
    for (scope, node) in files.benched().filter(|(_, node)| is_theirs(node)) {
        let bench = ledger
            .nodes
            .get(&node.id)
            .and_then(|known| known.bench.as_ref());
        let was_live = match bench.map(|bench| bench.state) {
            Some(BenchState::Probation) => Some(false),
            Some(BenchState::Stale | BenchState::Deletion | BenchState::Regression) => Some(true),
            Some(BenchState::None) | None => old.get(&(scope.clone(), node.id.clone())).copied(),
        };
        let was_live = was_live.filter(|was_live| *was_live || !is_users(node));
        // What no dream may check is no dream's to delete either (D1 SF5).
        let Some(was_live) = was_live else {
            continue;
        };
        if was_live {
            behind.listed.push(resting(scope, node, true));
            continue;
        }
        let (theirs, others): (Vec<_>, Vec<Evidence>) = node
            .evidence
            .iter()
            .cloned()
            .partition(|item| gone.contains(&item.hash));
        let place = (scope.clone(), node.id.clone());
        if theirs.is_empty() {
            continue;
        }
        if rests(node, &others) {
            let theirs = theirs.into_iter().map(|item| item.hash).collect();
            behind.thinned.push((place.0, place.1, theirs));
        } else {
            behind.dropped.push(place);
        }
    }
    behind
}
