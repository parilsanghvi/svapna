//! Values in the key store, in parts Windows takes (MCP1 K1 to K5).

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use svapna_protocol::Secret;
use svapna_provider::keychain::{KeyEntry, KeyStore, KeyStoreError, SERVICE};

use crate::check::MAX_VALUE_CHARS;
use crate::server::sha256_hex;

/// The most UTF-16 units of one part (K2); Windows takes 1,280.
const PART_UNITS: usize = 1_200;

/// The most parts of a value: two units a character, and a part may end one unit early (K2a).
const MAX_PARTS: usize = (MAX_VALUE_CHARS * 2).div_ceil(PART_UNITS - 1);

const HEAD_VERSION: u64 = 1;

/// Part 0: what the other parts must add up to, and what the value is for.
#[derive(Serialize, Deserialize)]
struct Head {
    v: u64,
    parts: usize,
    chars: usize,
    sha256: String,
    purpose: String,
}

/// A kept value's name: it belongs to one server and is never used again.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeptId {
    pub server: String,
    pub value: String,
}

/// Why a kept value can't be used (K3, K4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoValue {
    Unavailable,
    EnterAgain,
}

impl From<KeyStoreError> for NoValue {
    fn from(e: KeyStoreError) -> Self {
        match e {
            KeyStoreError::BadValue => Self::EnterAgain,
            KeyStoreError::Unavailable | KeyStoreError::Failed => Self::Unavailable,
        }
    }
}

/// The kept values of one svapna home.
pub struct KeptValues {
    store: Arc<dyn KeyStore>,
    home_hash: String,
}

fn parts_of(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut units) = (0, 0);
    for (at, c) in text.char_indices() {
        if units + c.len_utf16() > PART_UNITS {
            parts.push(&text[start..at]);
            (start, units) = (at, 0);
        }
        units += c.len_utf16();
    }
    if start < text.len() {
        parts.push(&text[start..]);
    }
    parts
}

impl KeptValues {
    pub fn new(store: Arc<dyn KeyStore>, home_hash: String) -> Self {
        Self { store, home_hash }
    }

    fn entry(&self, id: &KeptId, part: usize) -> KeyEntry {
        let user = format!("mcp-{}-{}-{}-{part}", self.home_hash, id.server, id.value);
        KeyEntry::new(SERVICE, &user)
    }

    /// Writes a value, part 0 last, so a cut leaves nothing that reads as whole (K2).
    pub fn write(&self, id: &KeptId, value: &Secret, purpose: &str) -> Result<(), KeyStoreError> {
        let text = value.expose();
        let parts = parts_of(text);
        for (i, part) in parts.iter().enumerate() {
            self.store
                .set(&self.entry(id, i + 1), &Secret::new((*part).to_owned()))?;
        }
        let head = Head {
            v: HEAD_VERSION,
            parts: parts.len(),
            chars: text.chars().count(),
            sha256: sha256_hex(text.as_bytes()),
            purpose: purpose.to_owned(),
        };
        let head = serde_json::to_string(&head).map_err(|_| KeyStoreError::Failed)?;
        self.store.set(&self.entry(id, 0), &Secret::new(head))
    }

    fn head(&self, id: &KeptId) -> Result<Head, NoValue> {
        let head = self
            .store
            .get(&self.entry(id, 0))?
            .ok_or(NoValue::EnterAgain)?;
        serde_json::from_str::<Head>(head.expose())
            .ok()
            .filter(|h| h.v == HEAD_VERSION && h.parts <= MAX_PARTS)
            .ok_or(NoValue::EnterAgain)
    }

    /// How many characters a value has.
    pub fn length(&self, id: &KeptId) -> Result<usize, NoValue> {
        self.head(id).map(|h| h.chars)
    }

    /// Whether anything of a value is there; what a cut left has no part 0, or no part 1.
    pub fn has_any(&self, id: &KeptId) -> Result<bool, NoValue> {
        for part in [0, 1] {
            if self.store.get(&self.entry(id, part))?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The whole value, only for the purpose it was entered for (K3, K4).
    pub fn read(&self, id: &KeptId, purpose: &str) -> Result<Secret, NoValue> {
        let head = self.head(id)?;
        if head.purpose != purpose {
            return Err(NoValue::EnterAgain);
        }
        let mut text = String::new();
        for part in 1..=head.parts {
            let part = self
                .store
                .get(&self.entry(id, part))?
                .ok_or(NoValue::EnterAgain)?;
            text.push_str(part.expose());
        }
        if sha256_hex(text.as_bytes()) != head.sha256 {
            return Err(NoValue::EnterAgain);
        }
        Ok(Secret::new(text))
    }

    /// Deletes every part a value can have, part 0 last (K2a); a failure doesn't end it early.
    pub fn delete(&self, id: &KeptId) -> Result<(), KeyStoreError> {
        (1..=MAX_PARTS)
            .chain([0])
            .map(|part| self.store.delete(&self.entry(id, part)))
            .fold(Ok(()), Result::and)
    }
}
