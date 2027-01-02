//! "Is this text long?", measured the same way whichever model reads it (Claude C1 N11); "does it fit the model?" is [`crate::Provider::estimate`]'s.

use std::collections::HashMap;

use serde_json::Value;

use crate::gemini::request::{call_ids, contents, function_response, request_body};
use crate::types::{CallRequest, Message, Part};

/// The models whose history is kept shorter than config.toml's general number, with theirs (b5 BM1): Haiku costs five times as much for a request over 100,000 tokens.
pub const OWN_HISTORY: [(&str, u64); 1] = [("claude-haiku-5-5", 65_000)];

/// The estimated tokens of this many bytes: divided by 3, rounded up.
#[must_use]
pub fn text_tokens(bytes: usize) -> u64 {
    u64::try_from(bytes.div_ceil(3)).unwrap_or(u64::MAX)
}

/// The estimated tokens of a request's messages.
#[must_use]
pub fn history_tokens(request: &CallRequest) -> u64 {
    let form = contents(&request.messages, request.options.signed_from);
    text_tokens(serde_json::to_vec(&form).map_or(0, |bytes| bytes.len()))
}

/// The estimated tokens of each message by itself; together they are a little over [`history_tokens`].
#[must_use]
pub fn message_tokens(messages: &[Message]) -> Vec<u64> {
    let one = |message: &Message| {
        let form = contents(std::slice::from_ref(message), None);
        text_tokens(serde_json::to_vec(&form).map_or(0, |bytes| bytes.len()))
    };
    messages.iter().map(one).collect()
}

/// The estimated tokens of a whole request.
#[must_use]
pub fn request_tokens(request: &CallRequest) -> u64 {
    text_tokens(serde_json::to_vec(&request_body(request)).map_or(0, |bytes| bytes.len()))
}

/// What tool results take in a history, each with the id its call came with.
#[derive(Debug)]
pub struct ResultSizes<'a>(HashMap<&'a str, Value>);

impl<'a> ResultSizes<'a> {
    /// For the results of these messages' calls.
    #[must_use]
    pub fn of(messages: &'a [Message]) -> Self {
        Self(call_ids(messages))
    }

    /// A tool result's bytes; 0 for any other part.
    #[must_use]
    pub fn bytes(&self, result: &Part) -> usize {
        let Part::ToolResult { call_id, .. } = result else {
            return 0;
        };
        function_response(result, self.0.get(call_id.as_str()))
            .and_then(|form| serde_json::to_vec(&form).ok())
            .map_or(0, |bytes| bytes.len())
    }
}
