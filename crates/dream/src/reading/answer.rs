//! What the model answers, before any of it is believed (D4 OUT1, OUT12).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The longest answer that is read at all; twenty whole observations take a tenth of it.
const MAX_BYTES: usize = 1024 * 1024;

/// What an observation is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// How the user wants things done.
    Preference,
    /// How the user works.
    Behavior,
    /// A rule or habit of the project.
    Convention,
    /// Where something is.
    Pointer,
    /// Something the agent got wrong.
    AiFailure,
}

/// How an observation stands to a memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Relation {
    /// It says the same.
    Supports,
    /// It says the opposite.
    Contradicts,
    /// The memory was offered, wasn't opened, and would have helped.
    Missed,
}

/// Why a task went badly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cause {
    /// The model.
    Model,
    /// svapna.
    Harness,
    /// A memory.
    Memory,
    /// The user.
    Human,
    /// Nobody can tell.
    Unclear,
}

/// The answer can't be used, and the part may be asked about once more (CA2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unusable;

#[derive(Debug, Deserialize)]
pub(super) struct Answer {
    pub(super) observations: Vec<Claimed>,
    pub(super) bad_tasks: Vec<BadTask>,
    pub(super) answers: Vec<Answered>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Claimed {
    pub(super) kind: Kind,
    pub(super) claim: String,
    pub(super) applies_when: String,
    pub(super) standing_rule: bool,
    pub(super) everywhere: bool,
    pub(super) corrects_agent: bool,
    pub(super) path: Option<String>,
    pub(super) memory: Option<Related>,
    pub(super) citations: Vec<Cited>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Related {
    pub(super) id: String,
    pub(super) relation: Relation,
}

#[derive(Debug, Deserialize)]
pub(super) struct Cited {
    pub(super) message: String,
    pub(super) quote: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct BadTask {
    pub(super) task: String,
    pub(super) cause: Cause,
    pub(super) user_said_wrong: bool,
    pub(super) memory: Option<String>,
    pub(super) citation: Cited,
}

#[derive(Debug, Deserialize)]
pub(super) struct Answered {
    pub(super) question: String,
    pub(super) corrects: bool,
    pub(super) citation: Option<Cited>,
}

/// The answer to the one question about a task that went wrong (R5).
#[derive(Debug, Deserialize)]
pub(super) struct Blamed {
    pub(super) cause: Cause,
    pub(super) memory: Option<String>,
    pub(super) citation: Cited,
}

/// The whole answer, or nothing of it.
pub(super) fn parse<T: DeserializeOwned>(text: &str) -> Result<T, Unusable> {
    if text.len() > MAX_BYTES {
        return Err(Unusable);
    }
    serde_json::from_str(text).map_err(|_| Unusable)
}
