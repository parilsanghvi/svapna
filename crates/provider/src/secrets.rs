//! What no error, log, fixture or command may show: every key held in this run, and the shapes of keys (Claude C1 N5).

use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use svapna_protocol::Secret;

use crate::scrub::key_ranges;

/// Something to hide in a text.
pub trait Hide {
    /// The sorted, non-overlapping byte ranges of `text` to hide.
    fn ranges(&self, text: &str) -> Vec<(usize, usize)>;
}

impl Hide for str {
    fn ranges(&self, text: &str) -> Vec<(usize, usize)> {
        key_ranges(text, self)
    }
}

impl Hide for String {
    fn ranges(&self, text: &str) -> Vec<(usize, usize)> {
        key_ranges(text, self)
    }
}

/// The shape of a provider's keys, so that one svapna never held is hidden too.
#[derive(Debug, Clone, Copy)]
pub struct KeyPattern {
    /// How such a key begins.
    pub prefix: &'static str,
    /// The fewest bytes that follow.
    pub at_least: usize,
    /// Which bytes may follow.
    pub allowed: fn(u8) -> bool,
}

impl KeyPattern {
    pub(crate) fn ranges(&self, text: &str) -> impl Iterator<Item = (usize, usize)> {
        text.match_indices(self.prefix)
            .filter_map(move |(start, _)| {
                let from = start + self.prefix.len();
                let more = self.run(&text[from..]);
                (more >= self.at_least).then(|| {
                    let end = from + more;
                    (start, end + self.after_break(&text[end..]))
                })
            })
    }

    fn run(&self, text: &str) -> usize {
        text.bytes()
            .take_while(|b| b.is_ascii() && (self.allowed)(*b))
            .count()
    }

    /// The rest of a key that a line break cut: a run too long for a word.
    fn after_break(&self, rest: &str) -> usize {
        let next = rest.trim_start_matches(['\r', '\n']);
        let more = self.run(next);
        let skipped = rest.len() - next.len();
        if skipped > 0 && more >= REST_OF_KEY {
            skipped + more
        } else {
            0
        }
    }
}

/// The fewest bytes after a line break that count as the rest of a key.
const REST_OF_KEY: usize = 16;

#[derive(Default)]
struct Held {
    keys: Vec<Secret>,
    patterns: Vec<KeyPattern>,
}

/// The one list; clones share it, and it only grows.
#[derive(Clone, Default)]
pub struct Secrets(Arc<RwLock<Held>>);

impl fmt::Debug for Secrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Secrets").finish_non_exhaustive()
    }
}

impl Secrets {
    /// Hides `key` from now on, also once it is replaced or removed.
    pub fn add(&self, key: &Secret) {
        if key.expose().is_empty() || self.read(|held| held.keys.contains(key)) {
            return;
        }
        let mut held = self.0.write().unwrap_or_else(PoisonError::into_inner);
        if !held.keys.contains(key) {
            held.keys.push(key.clone());
        }
    }

    /// Hides whatever has this shape from now on.
    pub fn add_pattern(&self, pattern: KeyPattern) {
        let mut held = self.0.write().unwrap_or_else(PoisonError::into_inner);
        if held.patterns.iter().all(|p| p.prefix != pattern.prefix) {
            held.patterns.push(pattern);
        }
    }

    /// Every key held in this run.
    #[must_use]
    pub fn keys(&self) -> Vec<Secret> {
        self.read(|held| held.keys.clone())
    }

    fn read<T>(&self, look: impl FnOnce(&Held) -> T) -> T {
        look(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Hide for Secrets {
    fn ranges(&self, text: &str) -> Vec<(usize, usize)> {
        let found = self.read(|held| {
            let keys = held.keys.iter().map(|key| key_ranges(text, key.expose()));
            let shapes = held.patterns.iter().flat_map(|p| p.ranges(text));
            keys.flatten().chain(shapes).collect()
        });
        merged(found)
    }
}

/// The ranges in order, with those that overlap as one.
pub(crate) fn merged(mut found: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    found.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(found.len());
    for (start, end) in found {
        match out.last_mut() {
            Some((_, last)) if start < *last => *last = end.max(*last),
            _ => out.push((start, end)),
        }
    }
    out
}
