//! What a dream can do to memory, and a decision to do it (V2.5 D3 OPS, WR6, WR12).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use svapna_memory::{
    CommitId, Date, DeleteReason, Evidence, Hash, NodeFile, NodeId, Scope, Timestamp,
};

use svapna_store::ProjectId;

use crate::change::{Change, Item, ItemStore};
use crate::grouping::Place;
use crate::scores::Facts;
use crate::state::LedgerState;

/// One operation; nothing else exists (OPS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// A new memory goes on the bench.
    Bench {
        /// Its scope.
        scope: Scope,
        /// Its file.
        node: Box<NodeFile>,
    },
    /// A benched memory goes live.
    Promote {
        /// Its scope.
        scope: Scope,
        /// The memory.
        id: NodeId,
        /// The memories it conflicts with, in order.
        conflicts: Vec<NodeId>,
    },
    /// A live or benched memory gets evidence.
    AddEvidence {
        /// Its scope.
        scope: Scope,
        /// The memory.
        id: NodeId,
        /// The items, in order.
        items: Vec<Evidence>,
    },
    /// A live memory is hidden, since its code has changed.
    BenchStale {
        /// Its scope.
        scope: Scope,
        /// The memory.
        id: NodeId,
    },
    /// A hidden memory comes back.
    Unbench {
        /// Its scope.
        scope: Scope,
        /// The memory.
        id: NodeId,
    },
    /// An entry of the root goes under its index.
    Demote {
        /// Its scope.
        scope: Scope,
        /// The memory.
        id: NodeId,
    },
    /// A memory is deleted.
    Delete {
        /// Its scope.
        scope: Scope,
        /// The memory.
        id: NodeId,
        /// Why (OPS7).
        reason: DeleteReason,
    },
}

/// Which operation it is, in the order they are applied (WR4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpKind {
    /// [`Op::Delete`].
    Delete,
    /// [`Op::BenchStale`].
    BenchStale,
    /// [`Op::Demote`].
    Demote,
    /// [`Op::AddEvidence`].
    AddEvidence,
    /// [`Op::Unbench`].
    Unbench,
    /// [`Op::Promote`].
    Promote,
    /// [`Op::Bench`].
    Bench,
}

/// What names one operation of a night.
pub type OpKey = (OpKind, NodeId, Scope);

impl Op {
    /// Its key.
    #[must_use]
    pub fn key(&self) -> OpKey {
        let (kind, scope, id) = match self {
            Self::Bench { scope, node } => (OpKind::Bench, scope, &node.id),
            Self::Promote { scope, id, .. } => (OpKind::Promote, scope, id),
            Self::AddEvidence { scope, id, .. } => (OpKind::AddEvidence, scope, id),
            Self::BenchStale { scope, id } => (OpKind::BenchStale, scope, id),
            Self::Unbench { scope, id } => (OpKind::Unbench, scope, id),
            Self::Demote { scope, id } => (OpKind::Demote, scope, id),
            Self::Delete { scope, id, .. } => (OpKind::Delete, scope, id),
        };
        (kind, id.clone(), scope.clone())
    }

    /// The memory it names, and its scope.
    #[must_use]
    pub fn subject(&self) -> (&Scope, &NodeId) {
        match self {
            Self::Bench { scope, node } => (scope, &node.id),
            Self::Promote { scope, id, .. }
            | Self::AddEvidence { scope, id, .. }
            | Self::BenchStale { scope, id }
            | Self::Unbench { scope, id }
            | Self::Demote { scope, id }
            | Self::Delete { scope, id, .. } => (scope, id),
        }
    }
}

/// A file as a decision saw it: all of it but links and `updated`, and its approved text (WR6, OPS4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The hash of the file and its folder.
    pub file: Hash,
    /// The hash of its approved fields.
    pub text: Hash,
}

/// Where a decision is kept until it is applied (WR12).
#[derive(Debug, Clone, PartialEq)]
pub struct Keep {
    /// Which files.
    pub store: ItemStore,
    /// Which of them.
    pub scope: Scope,
    /// The item's id; a live memory's for its evidence.
    pub id: NodeId,
    /// The item without what waits; its `chats` name every chat the decision rests on.
    pub item: Item,
}

/// One operation with everything that belongs to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// The operation.
    pub op: Op,
    /// The file it was made on; none for a new memory.
    pub made_on: Option<Seen>,
    /// The memories it was matched against; none for one that wasn't there (D5 GR).
    pub matched: BTreeMap<NodeId, Option<Hash>>,
    /// Its own events and item changes, which count only when it is applied (WR10).
    pub own: Vec<Change>,
    /// What to change when it goes back without its verdict, or a promotion is dropped instead (WR12, OPS4).
    pub back: Vec<Change>,
    /// Where it waits; none for one that is found again each night.
    pub keep: Option<Keep>,
    /// On how many nights the checker refused it (WR7).
    pub refusals: u8,
    /// What else has to hold.
    pub ties: Ties,
}

impl Decision {
    /// Whether it would drop a memory for want of a yes that the user has given by now.
    pub(crate) fn is_stopped_by_yes(&self, ledger: &LedgerState) -> bool {
        let (_, id) = self.op.subject();
        let is_accepted = || ledger.nodes.get(id).is_some_and(|node| node.accepted);
        self.ties.for_want_of_yes && is_accepted()
    }
}

/// What ties a decision to other things of its night.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ties {
    /// The memories its calls showed; it waits when the user has rejected one of them since (D5 BE1).
    pub shown: BTreeSet<NodeId>,
    /// The instructions it rests on; it goes back when the user has taken one of them off the list since (D5 BE1).
    pub items: BTreeMap<NodeId, ProjectId>,
    /// What has to be applied in the same night; without that it is left out (D5 US4).
    pub after: Option<OpKey>,
    /// Whether a promotion puts it under its index, never in the root (D5 US4).
    pub under_index: bool,
    /// Whether it drops a memory only because the user's yes never came, so a yes that is there by now stops it (D10a SM4).
    pub for_want_of_yes: bool,
    /// What ties tonight's words to the claim in `back` when their memory is gone; none for words of an earlier night (WR12).
    pub again: Option<Vec<Change>>,
}

/// A candidate that went into another one, which counts only while the user hasn't rejected it (D10a RJ3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// The one that has its sources now.
    pub into: NodeId,
    /// Where they are.
    pub places: Vec<Place>,
}

/// Everything one night wants (WR2).
#[derive(Debug, Clone, PartialEq)]
pub struct Decisions {
    /// The commit they were made on.
    pub base: CommitId,
    /// The time of the night, which every changed file gets.
    pub at: Timestamp,
    /// Its day.
    pub day: Date,
    /// The version of the dream's logic.
    pub dream_logic: String,
    /// Ids for new indexes, by scope (WR2).
    pub index_ids: BTreeMap<Scope, Vec<NodeId>>,
    /// The changes that count whatever happens to the operations (D7 E2).
    pub events: Vec<Change>,
    /// Those that count only while the user still wants these instructions (D5 CF2).
    pub tied: Vec<(Change, BTreeMap<NodeId, ProjectId>)>,
    /// The candidates that went into another one tonight.
    pub taken: BTreeMap<NodeId, Taken>,
    /// The operations.
    pub list: Vec<Decision>,
    /// What the scores are worked out from; without it every score stays as it is, and nothing is written down about the run (D7 I).
    pub facts: Option<Facts>,
}

/// The hash of the fields a debate approves (OPS4).
#[must_use]
pub fn approved_hash(node: &NodeFile) -> Hash {
    let mut parts = vec![
        node.title.clone(),
        node.summary.clone(),
        node.open_when.clone(),
        node.body.clone(),
        node.kind.as_str().to_owned(),
        node.scope.as_str().to_owned(),
        node.stated.to_string(),
    ];
    for code in &node.code_refs {
        parts.push(code.path.clone());
        for given in [&code.symbol, &code.branch] {
            parts.push(given.is_some().to_string());
            parts.push(given.clone().unwrap_or_default());
        }
        parts.push(code.commit.clone());
    }
    hash_parts(&parts)
}

/// Each part with its length before it, so that no two lists give the same bytes.
pub(super) fn hash_parts(parts: &[String]) -> Hash {
    let lengths: Vec<_> = parts
        .iter()
        .map(|part| format!("{}:", part.len()))
        .collect();
    let pairs = lengths.iter().zip(parts);
    let bytes: Vec<_> = pairs
        .flat_map(|(len, part)| [len.as_bytes(), part.as_bytes()])
        .collect();
    Hash::of(&bytes)
}
