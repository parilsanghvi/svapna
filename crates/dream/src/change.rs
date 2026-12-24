//! What can change in dream state: ledger events and items (D1 L2 to L4, N1 to N3).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{CommitId, Date, NodeId, Scope};
use svapna_store::{ChatId, is_lowercase_uuid};

use crate::text;

/// The most bytes a key may have (L2).
const MAX_KEY: usize = 200;

/// The highest score, in thousandths of a point (L4).
pub const MAX_SCORE: u32 = 100_000;

/// Where a node stands besides being live (L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BenchState {
    /// On no bench.
    None,
    /// New, and being tried out.
    Probation,
    /// About to be deleted.
    Deletion,
    /// Its code has changed.
    Stale,
    /// Work went worse with it.
    Regression,
}

/// Who said what a node rests on (D5 CA1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// The user, in their own words.
    Typed,
    /// The user, answering a question.
    Reply,
    /// Text the user pasted.
    Pasted,
    /// The agent.
    Agent,
    /// svapna's own record.
    Fact,
}

/// One thing that happened; ids, dates, numbers and fixed words only (F7, L3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Event {
    /// A chat is read up to this message.
    Watermark {
        /// The chat.
        #[serde(with = "text")]
        chat: ChatId,
        /// The message's `seq`.
        seq: u64,
    },
    /// The score becomes this.
    ScoreSet {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// Thousandths of a point.
        value: u32,
        /// The day it counts for.
        #[serde(with = "text")]
        day: Date,
    },
    /// The score changes by this.
    Score {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// Thousandths of a point.
        delta: i64,
        /// The day it counts for.
        #[serde(with = "text")]
        day: Date,
    },
    /// The node's bench state.
    Bench {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// The state.
        state: BenchState,
        /// When it went on.
        #[serde(with = "text")]
        since: Date,
        /// From when its days count.
        #[serde(with = "text")]
        from: Date,
        /// Its end.
        #[serde(with = "text::or_null")]
        until: Option<Date>,
    },
    /// A task blamed the node.
    Strike {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// The task's id.
        task: String,
        /// The day it counts for.
        #[serde(with = "text")]
        day: Date,
    },
    /// Dream state was started fresh (SF3).
    Fresh {
        /// The day.
        #[serde(with = "text")]
        day: Date,
        /// Memory's commit then.
        #[serde(with = "text")]
        base: CommitId,
    },
    /// One source of the node.
    Source {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// The chat.
        #[serde(with = "text")]
        chat: ChatId,
        /// The task's id.
        task: String,
        /// The message's `seq`.
        message: u64,
        /// The day it was said.
        #[serde(with = "text")]
        day: Date,
        /// Who said it.
        origin: Origin,
    },
}

impl Event {
    /// Its word in the file.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Watermark { .. } => "watermark",
            Self::ScoreSet { .. } => "scoreSet",
            Self::Score { .. } => "score",
            Self::Bench { .. } => "bench",
            Self::Strike { .. } => "strike",
            Self::Fresh { .. } => "fresh",
            Self::Source { .. } => "source",
        }
    }

    /// What is wrong with it under `key`, if anything.
    pub(crate) fn fault(&self, key: &str) -> Option<&'static str> {
        if !is_key(key) {
            return Some("its key isn't in a key's form");
        }
        let kind = key.split_once(':').map(|(kind, _)| kind);
        if kind != Some(self.kind()) {
            return Some("its key doesn't start with its kind");
        }
        match self {
            Self::ScoreSet { value, .. } if *value > MAX_SCORE => Some("its score is too high"),
            Self::Strike { task, .. } | Self::Source { task, .. } if !is_lowercase_uuid(task) => {
                Some("its task isn't an id")
            }
            _ => None,
        }
    }
}

/// 1 to 200 bytes of letters, digits, `-`, `_`, `.` and `:` (L2).
pub(crate) fn is_key(key: &str) -> bool {
    (1..=MAX_KEY).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

/// Which files hold an item (F1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemStore {
    /// `candidates\`: what is still being checked.
    Candidates,
    /// `pending\`: what the user asked svapna to remember.
    Pending,
}

/// One item as its package wrote it; D1 knows its `id` and `chats` (N2).
pub type Item = Map<String, Value>;

/// One file's items by id.
pub type Items = BTreeMap<NodeId, Item>;

/// Whether an item has the two fields D1 needs (N2).
pub(crate) fn is_item(id: &NodeId, item: &Item) -> bool {
    let chats = item.get("chats").and_then(Value::as_array);
    item.get("id").and_then(Value::as_str) == Some(id.as_str())
        && chats.is_some_and(|chats| {
            chats
                .iter()
                .all(|chat| chat.as_str().is_some_and(is_lowercase_uuid))
        })
}

/// One change of dream state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Change {
    /// An event; one whose key is known does nothing (L2).
    Event {
        /// What it is about.
        key: String,
        /// The event.
        event: Event,
    },
    /// The whole item, in place of an older one.
    Put {
        /// Which files.
        store: ItemStore,
        /// Which of them.
        #[serde(with = "text")]
        scope: Scope,
        /// The item's id.
        #[serde(with = "text")]
        id: NodeId,
        /// The item.
        item: Item,
    },
    /// The item goes; one that isn't there is fine.
    Remove {
        /// Which files.
        store: ItemStore,
        /// Which of them.
        #[serde(with = "text")]
        scope: Scope,
        /// The item's id.
        #[serde(with = "text")]
        id: NodeId,
    },
}

/// Who changes dream state outside a run (L1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// The user.
    User,
    /// svapna itself.
    Svapna,
}

impl By {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Svapna => "svapna",
        }
    }
}
