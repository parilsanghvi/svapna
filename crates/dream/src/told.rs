//! What code makes of a model's answer, told to a test that listens (V2.5 D11 MT3).

#[cfg(feature = "test-support")]
use std::sync::Arc;

use svapna_memory::NodeId;
use svapna_store::ChatId;

use crate::reading::Observation;

/// What was kept or turned away; a rule goes by its name in the specs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Noticed {
    /// A chat was read: each thing that was kept of it, and once none for the read itself.
    Kept {
        /// The chat.
        chat: ChatId,
        /// What was kept.
        observation: Option<Box<Observation>>,
    },
    /// An entry of a chat's reading.
    NotKept {
        /// The chat.
        chat: ChatId,
        /// What it said.
        text: String,
        /// The rule.
        rule: &'static str,
    },
    /// A memory that was blamed.
    NotBlamed {
        /// The chat.
        chat: ChatId,
        /// The memory, as the model named it.
        memory: String,
        /// The rule.
        rule: &'static str,
    },
    /// The text of a debate, or how far it reaches.
    NotLet {
        /// Its candidate.
        candidate: NodeId,
        /// The rule.
        rule: &'static str,
    },
}

/// Called with everything that is noticed (test-only).
#[cfg(feature = "test-support")]
pub type Listener = Arc<dyn Fn(Noticed) + Send + Sync>;

/// Tells the listener, if there is one.
#[derive(Clone, Default)]
pub(crate) struct Teller {
    #[cfg(feature = "test-support")]
    pub(crate) to: Option<Listener>,
}

impl Teller {
    #[cfg_attr(
        not(feature = "test-support"),
        expect(clippy::unused_self, reason = "only a test build listens")
    )]
    pub(crate) fn tell(&self, told: impl FnOnce() -> Noticed) {
        #[cfg(feature = "test-support")]
        if let Some(to) = &self.to {
            to(told());
        }
        #[cfg(not(feature = "test-support"))]
        drop(told);
    }
}
