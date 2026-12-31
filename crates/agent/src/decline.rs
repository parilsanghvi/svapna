//! What Claude declined in a chat, from its records (Claude C3 D3 to D5).

use std::collections::HashSet;

use svapna_provider::{ProviderId, provider_of};

/// What stands in a request to Claude for a message it declined (D4).
pub const DECLINED_MESSAGE: &str = "[left out: Claude declined this message]";

/// As [`DECLINED_MESSAGE`], for a tool's result.
pub const DECLINED_RESULT: &str = "[left out: Claude declined to read this]";

/// An entry of the conversation that no model has answered yet.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Fresh {
    /// A user message, by its place in the history.
    Message(usize),
    /// A tool's result, by its call.
    Result(String),
}

/// Which models may go on without a new message (D5).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Next {
    /// Any but this one, which declined tool results alone.
    NotBy(String),
    /// Gemini's.
    Gemini,
}

/// The declined entries of a chat, and who may go on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeclineBook {
    fresh: Vec<Fresh>,
    /// How many of `fresh` the last request without a whole answer held.
    tried: usize,
    messages: HashSet<usize>,
    results: HashSet<String>,
    next: Option<Next>,
}

impl DeclineBook {
    pub(crate) fn user_message(&mut self, at: usize) {
        self.fresh.push(Fresh::Message(at));
        self.next = None;
    }

    pub(crate) fn tool_result(&mut self, call_id: &str) {
        self.fresh.push(Fresh::Result(call_id.to_owned()));
    }

    /// A model answered everything so far.
    pub(crate) fn answered(&mut self) {
        self.fresh.clear();
        self.tried = 0;
        self.next = None;
    }

    /// An answer was cut off, or the request failed.
    pub(crate) const fn cut(&mut self) {
        self.tried = self.fresh.len();
    }

    /// The last answer counts after all: it was only malformed.
    pub(crate) fn asked_again(&mut self) {
        self.fresh.drain(..self.tried.min(self.fresh.len()));
        self.tried = 0;
    }

    /// `model` declined a request: what was new in it is marked for good.
    pub(crate) fn declined(&mut self, model: &str) {
        let fresh = std::mem::take(&mut self.fresh);
        self.tried = 0;
        let only_results =
            !fresh.is_empty() && fresh.iter().all(|new| matches!(new, Fresh::Result(_)));
        self.next = Some(if only_results {
            Next::NotBy(model.to_owned())
        } else {
            Next::Gemini
        });
        for new in fresh {
            match new {
                Fresh::Message(at) => {
                    self.messages.insert(at);
                }
                Fresh::Result(call) => {
                    self.results.insert(call);
                }
            }
        }
    }

    /// Whether the message at this place of the history was declined.
    #[must_use]
    pub fn has_message(&self, at: usize) -> bool {
        self.messages.contains(&at)
    }

    /// Whether a user message from this place of the history on was declined (D7).
    #[must_use]
    pub fn has_message_from(&self, from: usize) -> bool {
        self.messages.iter().any(|at| *at >= from)
    }

    /// Whether the result of this call was declined.
    #[must_use]
    pub fn has_result(&self, call_id: &str) -> bool {
        self.results.contains(call_id)
    }

    /// Whether `model` may go on without a new message (D5).
    #[must_use]
    pub fn may_go_on(&self, model: &str) -> bool {
        match &self.next {
            None => true,
            Some(Next::NotBy(declined)) => declined != model,
            Some(Next::Gemini) => provider_of(model) == ProviderId::Gemini,
        }
    }

    /// Whether only another provider may go on.
    #[must_use]
    pub fn needs_gemini(&self) -> bool {
        self.next == Some(Next::Gemini)
    }
}
