//! Object ids and node ids, each in its one accepted form (M1 F3, L3).

use std::fmt;
use std::io;

use sha2::{Digest, Sha256};

const HEX: &[u8; 16] = b"0123456789abcdef";

/// Lowercase Crockford base32: no `i`, `l`, `o` or `u` (F3).
const CROCKFORD: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// How many characters a node id has (F3).
const NODE_ID_LEN: usize = 8;

/// A SHA-256 value, written as 64 lowercase hex characters: a git object id or a digest.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hash([u8; 32]);

impl Hash {
    /// The value of exactly 64 lowercase hex characters.
    #[must_use]
    pub fn parse(hex: &str) -> Option<Self> {
        Self::from_hex(hex.as_bytes())
    }

    pub(crate) fn from_hex(hex: &[u8]) -> Option<Self> {
        let (pairs, []) = hex.as_chunks::<2>() else {
            return None;
        };
        let mut bytes = [0; 32];
        if pairs.len() != bytes.len() {
            return None;
        }
        for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
            *byte = nibble(*high)? << 4 | nibble(*low)?;
        }
        Some(Self(bytes))
    }

    pub(crate) const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The hash of these parts, one after the other.
    #[must_use]
    pub fn of(parts: &[&[u8]]) -> Self {
        let mut hasher = Sha256::new();
        for part in parts {
            hasher.update(part);
        }
        Self(hasher.finalize().into())
    }

    /// The id git gives an object: the hash of its type, size, a NUL and its content (E2).
    #[must_use]
    pub fn of_object(kind: &str, content: &[u8]) -> Self {
        let header = format!("{kind} {}\0", content.len());
        Self::of(&[header.as_bytes(), content])
    }
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = String::with_capacity(64);
        for byte in self.0 {
            text.push(char::from(HEX[usize::from(byte >> 4)]));
            text.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        f.write_str(&text)
    }
}

impl fmt::Debug for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// A commit in `memory.git`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitId(pub Hash);

impl CommitId {
    /// The commit named by exactly 64 lowercase hex characters.
    #[must_use]
    pub fn parse(hex: &str) -> Option<Self> {
        Hash::parse(hex).map(Self)
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A node's id: eight characters of lowercase Crockford base32, or `root` (F3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(String);

impl NodeId {
    /// Validates an id, `root` included.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let drawn = text.len() == NODE_ID_LEN && text.bytes().all(|b| CROCKFORD.contains(&b));
        (drawn || text == "root").then(|| Self(text.to_owned()))
    }

    /// The fixed id of each scope's `root.md`.
    #[must_use]
    pub fn root() -> Self {
        Self("root".to_owned())
    }

    /// Whether this is `root`.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.0 == "root"
    }

    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// An id from 40 bits of `random`, drawn again while it is in use (F3).
    /// # Errors
    /// The random source's failure.
    pub fn draw(
        in_use: impl Fn(&Self) -> bool,
        mut random: impl FnMut() -> io::Result<[u8; 5]>,
    ) -> io::Result<Self> {
        loop {
            let bits = random()?
                .iter()
                .fold(0u64, |bits, byte| bits << 8 | u64::from(*byte));
            let id = (0..NODE_ID_LEN)
                .rev()
                .map(|n| char::from(CROCKFORD[(bits >> (5 * n) & 0x1f) as usize]))
                .collect();
            let id = Self(id);
            if !in_use(&id) {
                return Ok(id);
            }
        }
    }

    /// As [`NodeId::draw`], from the system's random source.
    /// # Errors
    /// The random source's failure.
    pub fn random(in_use: impl Fn(&Self) -> bool) -> io::Result<Self> {
        Self::draw(in_use, || {
            let mut bytes = [0; 5];
            getrandom::fill(&mut bytes)
                .map_err(|_| io::Error::other("the system random source failed"))?;
            Ok(bytes)
        })
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
