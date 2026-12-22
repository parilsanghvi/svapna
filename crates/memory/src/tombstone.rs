//! A deleted node's tombstone, which keeps its id and stops a dream learning it again (M1 T).

use crate::error::MemoryError;
use crate::header::{Header, Timestamp, list, quoted, scan};
use crate::ids::{Hash, NodeId};
use crate::layout::{MemoryPath, PathKind};
use crate::node::{NodeFile, parse_canonical, write_canonical};

words! {
    /// Why a node was deleted (T1).
    DeleteReason {
        /// The user deleted it.
        UserDeleted = "userDeleted",
    }
}

/// One tombstone's values (T1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tombstone {
    /// The node's id.
    pub id: NodeId,
    /// The node's title.
    pub title: String,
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
        Self {
            id: node.id.clone(),
            title: node.title.clone(),
            digest: Hash::of(&[node.summary.as_bytes(), b"\n", node.body.as_bytes()]),
            evidence: node.evidence.iter().map(|e| e.hash).collect(),
            deleted,
            reason: vec![DeleteReason::UserDeleted],
        }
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
        self.id == *path.id() && !self.reason.is_empty() && !repeated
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
            digest: Hash::parse(&fields.text("digest")?)?,
            evidence: fields.texts("evidence", Hash::parse)?,
            deleted: Timestamp::parse(&fields.text("deleted")?)?,
            reason: fields.texts("reason", DeleteReason::parse)?,
        };
        fields.done()?;
        evidence.is_empty().then_some(tombstone)
    }

    fn render(&self) -> String {
        format!(
            "v = 1\nid = {}\ntitle = {}\ndigest = {}\nevidence = {}\ndeleted = {}\nreason = {}\n",
            quoted(self.id.as_str()),
            quoted(&self.title),
            quoted(&self.digest.to_string()),
            list(self.evidence.iter().map(|hash| quoted(&hash.to_string()))),
            quoted(self.deleted.as_str()),
            list(self.reason.iter().map(|reason| quoted(reason.as_str()))),
        )
    }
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
