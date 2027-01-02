//! A deleted node's tombstone, which keeps its id and stops a dream learning it again (M1 T).

use crate::check::RedactionValues;
use crate::error::MemoryError;
use crate::header::{Format, Header, Timestamp, list, quoted, scan};
use crate::ids::{Hash, NodeId};
use crate::layout::{MemoryPath, PathKind};
use crate::node::{Kind, NodeFile, parse_canonical, write_canonical};

/// What a tombstone says in place of a text that held a secret when the node was deleted.
pub const WITHHELD: &str = "Text not kept: it held a secret";

words! {
    /// Why a node was deleted (T1).
    DeleteReason {
        /// The user deleted it.
        UserDeleted = "userDeleted",
        /// The user said it is wrong (V2.5 D3 FM6).
        UserRejected = "userRejected",
        /// It stayed below the line for 30 days (V2.5 D3 FM6).
        Faded = "faded",
        /// Its code is gone (V2.5 D3 FM6).
        Stale = "stale",
        /// It left the bench without becoming a memory (V2.5 D3 FM6).
        Dropped = "dropped",
        /// The user undid the night that made it (V2.5 D3 FM6).
        Undone = "undone",
    }
}

/// One tombstone's values (T1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tombstone {
    /// The node's id.
    pub id: NodeId,
    /// The node's title.
    pub title: String,
    /// The node's summary and kind; only and always when the user rejected it or undid its night (V2.5 D3 FM6).
    pub told: Option<(String, Kind)>,
    /// The hash of its summary, an LF and its body.
    pub digest: Hash,
    /// Its evidence hashes, in its order.
    pub evidence: Vec<Hash>,
    /// When it was deleted.
    pub deleted: Timestamp,
    /// Why: at least one reason, none twice.
    pub reason: Vec<DeleteReason>,
}

impl Tombstone {
    /// The tombstone of a node the user deletes (I3).
    #[must_use]
    pub fn for_node(node: &NodeFile, deleted: Timestamp) -> Self {
        Self::because(node, deleted, vec![DeleteReason::UserDeleted])
    }

    /// The tombstone of a node deleted for these reasons (V2.5 D3 FM6).
    #[must_use]
    pub fn because(node: &NodeFile, deleted: Timestamp, reason: Vec<DeleteReason>) -> Self {
        let told = is_told(&reason).then(|| (node.summary.clone(), node.kind));
        Self {
            told,
            id: node.id.clone(),
            title: node.title.clone(),
            digest: Hash::of(&[node.summary.as_bytes(), b"\n", node.body.as_bytes()]),
            evidence: node.evidence.iter().map(|e| e.hash).collect(),
            deleted,
            reason,
        }
    }

    /// Without each text that holds one of these values, which no file may take up again (M2 SE2).
    #[must_use]
    pub fn withheld(mut self, values: &RedactionValues) -> Self {
        let summary = self.told.as_mut().map(|(summary, _)| summary);
        for text in std::iter::once(&mut self.title).chain(summary) {
            if !values.names_in(text).is_empty() {
                WITHHELD.clone_into(text);
            }
        }
        self
    }

    /// Whether this is the tombstone of `node`, apart from texts it withholds.
    #[must_use]
    pub fn is_of(&self, node: &NodeFile) -> bool {
        let mut whole = Self::because(node, self.deleted.clone(), self.reason.clone());
        if self.title == WITHHELD {
            WITHHELD.clone_into(&mut whole.title);
        }
        if let (Some((now, _)), Some((then, _))) = (&self.told, &mut whole.told)
            && now == WITHHELD
        {
            WITHHELD.clone_into(then);
        }
        *self == whole
    }

    /// Parses the file at `path`, accepting only the form [`Tombstone::to_bytes`] writes (F2).
    /// # Errors
    /// [`MemoryError::InvalidPath`] for any other file's path, `TooLarge`, `NewerFormat` or `NotCanonical`.
    pub fn parse(path: &MemoryPath, bytes: &[u8]) -> Result<Self, MemoryError> {
        only_tombstones(path)?;
        parse_canonical(path, bytes, Self::read, Self::render, |t| t.fits(path))
    }

    /// The file's exact bytes.
    /// # Errors
    /// `NotCanonical` for an id that isn't the path's or a refused `reason`, or `TooLarge`.
    pub fn to_bytes(&self, path: &MemoryPath) -> Result<Vec<u8>, MemoryError> {
        only_tombstones(path)?;
        write_canonical(path, self.fits(path), self.render())
    }

    fn fits(&self, path: &MemoryPath) -> bool {
        let repeated = self
            .reason
            .iter()
            .enumerate()
            .any(|(n, reason)| self.reason[..n].contains(reason));
        let told_ok = self.told.is_some() == is_told(&self.reason);
        self.id == *path.id() && !self.reason.is_empty() && !repeated && told_ok
    }

    /// The version its reasons need.
    fn format(&self) -> Format {
        let old = |reason: &DeleteReason| *reason == DeleteReason::UserDeleted;
        if self.reason.iter().all(old) && self.told.is_none() {
            Format::One
        } else {
            Format::Two
        }
    }

    fn read(text: &str) -> Option<Self> {
        let Header {
            mut fields,
            evidence,
        } = scan(text)?;
        fields.version()?;
        let tombstone = Self {
            id: NodeId::parse(&fields.text("id")?)?,
            title: fields.text("title")?,
            told: match (fields.text("summary"), fields.text("kind")) {
                (Some(summary), Some(kind)) => Some((summary, Kind::parse(&kind)?)),
                (None, None) => None,
                _ => return None,
            },
            digest: Hash::parse(&fields.text("digest")?)?,
            evidence: fields.texts("evidence", Hash::parse)?,
            deleted: Timestamp::parse(&fields.text("deleted")?)?,
            reason: fields.texts("reason", DeleteReason::parse)?,
        };
        fields.done()?;
        evidence.is_empty().then_some(tombstone)
    }

    fn render(&self) -> String {
        let told = self
            .told
            .as_ref()
            .map_or_else(String::new, |(summary, kind)| {
                let (summary, kind) = (quoted(summary), quoted(kind.as_str()));
                format!("summary = {summary}\nkind = {kind}\n")
            });
        format!(
            "v = {}\nid = {}\ntitle = {}\n{told}digest = {}\nevidence = {}\ndeleted = {}\nreason = {}\n",
            self.format().as_str(),
            quoted(self.id.as_str()),
            quoted(&self.title),
            quoted(&self.digest.to_string()),
            list(self.evidence.iter().map(|hash| quoted(&hash.to_string()))),
            quoted(self.deleted.as_str()),
            list(self.reason.iter().map(|reason| quoted(reason.as_str()))),
        )
    }
}

/// Whether a tombstone for these reasons says what the node was.
fn is_told(reason: &[DeleteReason]) -> bool {
    let of_user = |r: &DeleteReason| matches!(r, DeleteReason::UserRejected | DeleteReason::Undone);
    reason.iter().any(of_user)
}

fn only_tombstones(path: &MemoryPath) -> Result<(), MemoryError> {
    if path.kind() == PathKind::Tombstone {
        Ok(())
    } else {
        Err(MemoryError::InvalidPath {
            path: path.to_string(),
        })
    }
}
