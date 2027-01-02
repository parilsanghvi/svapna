//! Blanks out the values svapna keeps for a server, wherever its words repeat them (MCP2 part 10), in one pass, so only a text's length says how long it takes.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use aho_corasick::{AhoCorasick, AhoCorasickKind, MatchKind};
use serde_json::Value;
use svapna_protocol::Secret;

use crate::fault::{Fault, server_words, without_escapes};

/// The values shorter than this aren't blanked out: they are words like `true` (point 34).
const MIN_HIDDEN_CHARS: usize = 8;
/// What stands where a kept value was.
const HIDDEN: &str = "[hidden by svapna]";
/// The most secrets of one server's sign-ins that are remembered.
const MAX_SEEN: usize = 100;

/// Finds values in a text, the longest of those that begin at one place.
#[derive(Default)]
enum Finder {
    /// There is nothing to look for.
    #[default]
    Nothing,
    Values(AhoCorasick),
    /// It can't be built, so no text may be shown.
    Broken,
}

impl Finder {
    fn new<'a>(values: impl IntoIterator<Item = &'a Secret>) -> Self {
        let values = values.into_iter().map(Secret::expose);
        let values: Vec<&str> = values
            .filter(|value| value.chars().count() >= MIN_HIDDEN_CHARS)
            .collect();
        if values.is_empty() {
            return Self::Nothing;
        }
        // The fastest kind would take hundreds of megabytes for long tokens.
        let finder = AhoCorasick::builder()
            .match_kind(MatchKind::LeftmostLongest)
            .kind(Some(AhoCorasickKind::ContiguousNFA))
            .build(values);
        finder.map_or(Self::Broken, Self::Values)
    }

    fn blank(&self, text: String) -> String {
        match self {
            Self::Nothing => text,
            Self::Broken => HIDDEN.to_owned(),
            Self::Values(finder) => {
                let mut blanked = String::with_capacity(text.len());
                finder.replace_all_with(&text, &mut blanked, |_, _, blanked| {
                    blanked.push_str(HIDDEN);
                    true
                });
                blanked
            }
        }
    }
}

/// The secrets of one server's sign-ins since svapna started, the newest last.
#[derive(Default)]
pub(crate) struct SeenSecrets {
    values: Vec<Secret>,
    /// Made at its first use after a change.
    finder: Option<Arc<Finder>>,
}

pub(crate) type Seen = Arc<Mutex<SeenSecrets>>;

impl fmt::Debug for SeenSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SeenSecrets").finish_non_exhaustive()
    }
}

impl SeenSecrets {
    pub(crate) fn all(&self) -> &[Secret] {
        &self.values
    }

    /// Notes secrets that are in use now; the oldest that wasn't used since goes first.
    pub(crate) fn note(&mut self, secrets: Vec<Secret>) {
        for secret in secrets {
            if let Some(at) = self.values.iter().position(|value| *value == secret) {
                self.values.remove(at);
            } else {
                self.finder = None;
            }
            self.values.push(secret);
        }
        let over = self.values.len().saturating_sub(MAX_SEEN);
        if over > 0 {
            self.values.drain(..over);
            self.finder = None;
        }
    }

    fn finder(&mut self) -> Arc<Finder> {
        let values = &self.values;
        let finder = self
            .finder
            .get_or_insert_with(|| Arc::new(Finder::new(values)));
        Arc::clone(finder)
    }
}

/// What to blank out of one server's words.
#[derive(Clone, Default)]
pub(crate) struct Hides {
    /// Known from the start.
    fixed: Arc<Finder>,
    /// Those of its sign-in, which change while it is used (V2.6 MCP6 U9).
    seen: Option<Seen>,
}

impl fmt::Debug for Hides {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hides").finish_non_exhaustive()
    }
}

impl Hides {
    pub(crate) fn new(values: impl IntoIterator<Item = Secret>) -> Self {
        let values: Vec<Secret> = values.into_iter().collect();
        Self {
            fixed: Arc::new(Finder::new(&values)),
            seen: None,
        }
    }

    pub(crate) fn and_seen(self, seen: Seen) -> Self {
        Self {
            seen: Some(seen),
            ..self
        }
    }

    pub(crate) fn blank(&self, text: &str) -> String {
        let seen = self.seen.as_ref().map(|seen| {
            let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
            seen.finder()
        });
        let text = text.to_owned();
        let text = match seen {
            None => text,
            Some(finder) => finder.blank(text),
        };
        self.fixed.blank(text)
    }

    pub(crate) fn blank_all(&self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.blank(text),
            Value::Array(items) => items.iter_mut().for_each(|item| self.blank_all(item)),
            Value::Object(map) => {
                *map = std::mem::take(map)
                    .into_iter()
                    .map(|(key, mut item)| {
                        self.blank_all(&mut item);
                        (self.blank(&key), item)
                    })
                    .collect();
            }
            _ => {}
        }
    }

    /// Text without kept values and control characters; blanked out twice, so an escape inside a value doesn't hide it.
    pub(crate) fn clean(&self, text: &str) -> String {
        self.blank(&without_escapes(&self.blank(text)))
    }

    /// The server's raw words in a fault made fit to show.
    pub(crate) fn fault(&self, fault: Fault) -> Fault {
        let end = |text: &str| server_words(&self.clean(text), true);
        let start = |text: &str| server_words(&self.clean(text), false);
        match fault {
            Fault::StartFailed { code, text } => Fault::StartFailed {
                code,
                text: end(&text),
            },
            Fault::EndedByItself { code, text } => Fault::EndedByItself {
                code,
                text: end(&text),
            },
            Fault::ServerSaid { text } => Fault::ServerSaid { text: start(&text) },
            Fault::MovedTo { address } => Fault::MovedTo {
                address: start(&address),
            },
            fault => fault,
        }
    }
}

/// Blanks out `hidden` in every text of a value, names included.
pub fn blank_out(hidden: &[Secret], value: &mut Value) {
    Hides::new(hidden.iter().cloned()).blank_all(value);
}
