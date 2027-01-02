//! "Is this text long?", measured the same way whichever model reads it (Claude C1 N11); "does it fit the model?" is [`crate::Provider::estimate`]'s.

use std::collections::HashMap;

use serde_json::Value;

use crate::gemini::request::{call_ids, contents, function_response, request_body};
use crate::types::{CallRequest, Message, Part};

/// The estimated tokens of this many bytes: divided by 3, rounded up.
#[must_use]
pub fn text_tokens(bytes: usize) -> u64 {
    u64::try_from(bytes.div_ceil(3)).unwrap_or(u64::MAX)
}

/// The side of the squares a picture is counted in.
const PICTURE_SQUARE: u32 = 28;
/// The least a picture counts.
const LEAST_PICTURE_TOKENS: u64 = 1_120;
/// The most a picture counts.
const MOST_PICTURE_TOKENS: u64 = 4_784;

/// The fixed tokens of one picture, the same for every provider (b8 CO1).
#[must_use]
pub fn picture_tokens(width: u32, height: u32) -> u64 {
    let squares = |side: u32| u64::from(side.div_ceil(PICTURE_SQUARE));
    (squares(width) * squares(height)).clamp(LEAST_PICTURE_TOKENS, MOST_PICTURE_TOKENS)
}

/// The fixed tokens of every picture a request sends (b8 CO2).
#[must_use]
pub fn pictures_tokens(request: &CallRequest) -> u64 {
    let parts = request.messages.iter().flat_map(|message| &message.parts);
    parts
        .map(|part| match part {
            Part::Picture { width, height, .. } => picture_tokens(*width, *height),
            _ => 0,
        })
        .sum()
}

/// The estimated tokens of a request's messages.
#[must_use]
pub fn history_tokens(request: &CallRequest) -> u64 {
    let text = request.without_pictures();
    let form = contents(&text.messages, request.options.signed_from);
    text_tokens(serde_json::to_vec(&form).map_or(0, |bytes| bytes.len())) + pictures_tokens(request)
}

/// The estimated tokens of a whole request.
#[must_use]
pub fn request_tokens(request: &CallRequest) -> u64 {
    let text = request_body(&request.without_pictures());
    text_tokens(serde_json::to_vec(&text).map_or(0, |bytes| bytes.len())) + pictures_tokens(request)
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
