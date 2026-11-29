//! Turning Gemini's streamed chunks into normalised events (I4, I5, I7, G5,
//! E6, V7, V8, V10, V11, V20, V21).
//!
//! Part numbering: every part of the model message gets the next index,
//! whether it is a text part, an empty signed part or a tool call. Text
//! merges into the open text part until a chunk's part carries a provider-
//! only field (a `thoughtSignature` or anything else but `text`) or a tool
//! call arrives; either ends the part. A part flagged `thought` is never
//! emitted as text: with a signature it becomes an empty part at its
//! position (its `provider` value keeps `thought` and the signature), and
//! without one it is dropped.

use serde_json::{Map, Value};
use uuid::Uuid;

use crate::types::{Event, ProviderError};

/// How a call ends (the final event).
#[derive(Debug, Clone, PartialEq)]
pub enum Ending {
    /// `finished { reason }`.
    Finished(String),
    /// `error { kind, ... }`.
    Error(ProviderError),
}

/// What a chunk did besides emitting events.
#[derive(Debug, Clone, PartialEq)]
pub enum ChunkResult {
    /// Keep reading.
    Continue,
    /// The chunk was an error object (G4); the caller classifies it.
    StreamError(Value),
    /// The chunk ends the call at once.
    End(Ending),
}

/// The missing-thought-signature finish reason (E6, V21). Its exact literal
/// is confirmed at build time (TODO in `docs/versions.md`).
pub const MISSING_THOUGHT_SIGNATURE: &str = "MISSING_THOUGHT_SIGNATURE";

/// The message for a missing thought signature (V21).
pub const MISSING_THOUGHT_SIGNATURE_MESSAGE: &str = "missing thought signature (svapna bug)";

/// The class each finish reason maps to (E6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinishClass {
    /// `finished { reason }` with the raw name.
    Finished,
    /// `malformedToolCall`.
    MalformedToolCall,
    /// `invalidRequest` (a svapna bug).
    MissingThoughtSignature,
    /// `blocked { reason }`.
    Blocked,
    /// `transient`, no retry.
    Transient,
}

/// Every documented finish reason and its class (E6). The list is checked
/// at build time (TODO in `docs/versions.md`). `IMAGE_*` reasons not listed
/// are blocked too; any other unknown reason is `finished` with its raw
/// name.
pub const FINISH_REASONS: &[(&str, FinishClass)] = &[
    ("FINISH_REASON_UNSPECIFIED", FinishClass::Finished),
    ("STOP", FinishClass::Finished),
    ("MAX_TOKENS", FinishClass::Finished),
    ("SAFETY", FinishClass::Blocked),
    ("RECITATION", FinishClass::Blocked),
    ("LANGUAGE", FinishClass::Blocked),
    ("OTHER", FinishClass::Finished),
    ("BLOCKLIST", FinishClass::Blocked),
    ("PROHIBITED_CONTENT", FinishClass::Blocked),
    ("SPII", FinishClass::Blocked),
    ("MALFORMED_FUNCTION_CALL", FinishClass::MalformedToolCall),
    ("IMAGE_SAFETY", FinishClass::Blocked),
    ("IMAGE_PROHIBITED_CONTENT", FinishClass::Blocked),
    ("IMAGE_OTHER", FinishClass::Blocked),
    ("IMAGE_RECITATION", FinishClass::Blocked),
    ("NO_IMAGE", FinishClass::Blocked),
    ("UNEXPECTED_TOOL_CALL", FinishClass::MalformedToolCall),
    ("TOO_MANY_TOOL_CALLS", FinishClass::MalformedToolCall),
    (
        MISSING_THOUGHT_SIGNATURE,
        FinishClass::MissingThoughtSignature,
    ),
    ("MALFORMED_RESPONSE", FinishClass::Transient),
    ("PUP_LIMITED_DISABLED", FinishClass::Blocked),
    ("CONTINUATION", FinishClass::Finished),
    ("ESCALATION", FinishClass::Finished),
];

/// The class of a finish reason (E6).
#[must_use]
pub fn finish_class(reason: &str) -> FinishClass {
    FINISH_REASONS
        .iter()
        .find(|(name, _)| *name == reason)
        .map_or_else(
            || {
                if reason.starts_with("IMAGE_") {
                    FinishClass::Blocked
                } else {
                    FinishClass::Finished
                }
            },
            |(_, class)| *class,
        )
}

/// How a finish reason ends the call (E6, V21).
#[must_use]
pub fn finish_ending(reason: &str) -> Ending {
    match finish_class(reason) {
        FinishClass::Finished => Ending::Finished(reason.to_owned()),
        FinishClass::MalformedToolCall => Ending::Error(ProviderError::MalformedToolCall),
        FinishClass::MissingThoughtSignature => Ending::Error(ProviderError::InvalidRequest {
            message: MISSING_THOUGHT_SIGNATURE_MESSAGE.to_owned(),
        }),
        FinishClass::Blocked => Ending::Error(ProviderError::Blocked {
            reason: reason.to_owned(),
        }),
        FinishClass::Transient => Ending::Error(ProviderError::Transient),
    }
}

/// A new svapna call id: `call_` plus a version 7 UUID (V19).
#[must_use]
pub fn new_call_id() -> String {
    format!("call_{}", Uuid::now_v7())
}

/// `usageMetadata` merged per field across chunks (I7, V8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UsageFields {
    arrived: bool,
    prompt: Option<u64>,
    tool_use_prompt: Option<u64>,
    candidates: Option<u64>,
    thoughts: Option<u64>,
    total: Option<u64>,
    cached: Option<u64>,
}

impl UsageFields {
    /// Merges one chunk's `usageMetadata`. `null` counts as not arrived.
    pub fn merge(&mut self, meta: &Value) {
        let Some(meta) = meta.as_object() else { return };
        self.arrived = true;
        let read = |name: &str| meta.get(name).and_then(Value::as_u64);
        self.prompt = read("promptTokenCount").or(self.prompt);
        self.tool_use_prompt = read("toolUsePromptTokenCount").or(self.tool_use_prompt);
        self.candidates = read("candidatesTokenCount").or(self.candidates);
        self.thoughts = read("thoughtsTokenCount").or(self.thoughts);
        self.total = read("totalTokenCount").or(self.total);
        self.cached = read("cachedContentTokenCount").or(self.cached);
    }

    /// `cachedInputTokens` (P1.5 C1): `cachedContentTokenCount`, 0 when
    /// `usageMetadata` arrived without it, null when none arrived.
    #[must_use]
    pub fn cached_input_tokens(&self) -> Option<u64> {
        self.arrived.then(|| self.cached.unwrap_or(0))
    }

    /// `(inputTokens, outputTokens, totalTokens)` (I7): null when no
    /// `usageMetadata` arrived; absent fields count as 0 otherwise.
    #[must_use]
    pub fn tokens(&self) -> (Option<u64>, Option<u64>, Option<u64>) {
        if !self.arrived {
            return (None, None, None);
        }
        let z = |v: Option<u64>| v.unwrap_or(0);
        (
            Some(z(self.prompt).saturating_add(z(self.tool_use_prompt))),
            Some(z(self.candidates).saturating_add(z(self.thoughts))),
            Some(z(self.total)),
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Open {
    None,
    /// A text part is open at this index.
    Text(usize),
    /// A thought is open; these are its fields so far (never its text).
    Thought(Map<String, Value>),
}

/// The stream assembler for one successful response.
#[derive(Debug)]
pub struct Assembler {
    next_index: usize,
    open: Open,
    usage: UsageFields,
    model_version: Option<String>,
    ending: Option<Ending>,
}

impl Default for Assembler {
    fn default() -> Self {
        Self::new()
    }
}

impl Assembler {
    /// An assembler for a new model message.
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_index: 0,
            open: Open::None,
            usage: UsageFields::default(),
            model_version: None,
            ending: None,
        }
    }

    /// The merged usage so far.
    #[must_use]
    pub fn usage(&self) -> UsageFields {
        self.usage
    }

    /// The last `modelVersion` seen.
    #[must_use]
    pub fn model_version(&self) -> Option<&str> {
        self.model_version.as_deref()
    }

    /// The ending decided by Gemini's final chunk (a `finishReason` or a
    /// prompt block), once it has arrived (V7).
    #[must_use]
    pub fn ending(&self) -> Option<&Ending> {
        self.ending.as_ref()
    }

    /// Processes one parsed SSE `data` value, pushing the events it makes.
    pub fn chunk(&mut self, value: &Value, out: &mut Vec<Event>) -> ChunkResult {
        let Some(chunk) = value.as_object() else {
            return ChunkResult::End(Ending::Error(ProviderError::Transient));
        };
        if let Some(error) = chunk.get("error") {
            return ChunkResult::StreamError(error.clone());
        }
        if let Some(meta) = chunk.get("usageMetadata") {
            self.usage.merge(meta);
        }
        if let Some(version) = chunk.get("modelVersion").and_then(Value::as_str) {
            self.model_version = Some(version.to_owned());
        }
        if self.ending.is_some() {
            // Anything after the final chunk only updates usage.
            return ChunkResult::Continue;
        }
        let candidate = chunk
            .get("candidates")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(Value::as_object);
        let Some(candidate) = candidate else {
            if let Some(reason) = chunk
                .get("promptFeedback")
                .and_then(|f| f.get("blockReason"))
                .and_then(Value::as_str)
            {
                self.close(out);
                self.ending = Some(Ending::Error(ProviderError::Blocked {
                    reason: reason.to_owned(),
                }));
            }
            return ChunkResult::Continue;
        };
        let finish = candidate.get("finishReason").and_then(Value::as_str);
        let suppress_calls = finish == Some("MALFORMED_FUNCTION_CALL");
        let parts = candidate
            .get("content")
            .and_then(|c| c.get("parts"))
            .and_then(Value::as_array);
        for part in parts.into_iter().flatten() {
            let Some(part) = part.as_object() else {
                continue;
            };
            if let Some(ending) = self.part(part, suppress_calls, out) {
                self.close(out);
                return ChunkResult::End(ending);
            }
        }
        if let Some(reason) = finish {
            self.close(out);
            self.ending = Some(finish_ending(reason));
        }
        ChunkResult::Continue
    }

    /// Closes the open part: a text part gets its `partEnd`; a thought with
    /// no signature is dropped (V10).
    pub fn close(&mut self, out: &mut Vec<Event>) {
        if let Open::Text(index) = std::mem::replace(&mut self.open, Open::None) {
            out.push(Event::PartEnd {
                part_index: index,
                provider: None,
            });
        }
    }

    fn take_index(&mut self) -> usize {
        let index = self.next_index;
        self.next_index += 1;
        index
    }

    fn part(
        &mut self,
        part: &Map<String, Value>,
        suppress_calls: bool,
        out: &mut Vec<Event>,
    ) -> Option<Ending> {
        if let Some(call) = part.get("functionCall") {
            self.close(out);
            if suppress_calls {
                return None;
            }
            return self.tool_call(part, call, out);
        }
        if part.get("thought") == Some(&Value::Bool(true)) {
            self.thought(part, out);
            return None;
        }
        if matches!(self.open, Open::Thought(_)) {
            // A thought with no signature is dropped.
            self.open = Open::None;
        }
        let text = part.get("text").and_then(Value::as_str).unwrap_or("");
        let mut fields = part.clone();
        fields.remove("text");
        if fields.is_empty() {
            if !text.is_empty() {
                let index = self.text_index();
                out.push(Event::TextDelta {
                    part_index: index,
                    text: text.to_owned(),
                });
            }
            return None;
        }
        // A provider-only field ends the part (I5). A signature on an empty
        // text part is its own part, never merged into the text before it
        // (V10).
        let index = if text.is_empty() {
            self.close(out);
            self.take_index()
        } else {
            let index = self.text_index();
            out.push(Event::TextDelta {
                part_index: index,
                text: text.to_owned(),
            });
            self.open = Open::None;
            index
        };
        out.push(Event::PartEnd {
            part_index: index,
            provider: Some(Value::Object(fields)),
        });
        None
    }

    /// The open text part's index, opening one if needed.
    fn text_index(&mut self) -> usize {
        if let Open::Text(index) = self.open {
            return index;
        }
        let index = self.take_index();
        self.open = Open::Text(index);
        index
    }

    fn thought(&mut self, part: &Map<String, Value>, out: &mut Vec<Event>) {
        if matches!(self.open, Open::Text(_)) {
            self.close(out);
        }
        let mut fields = match std::mem::replace(&mut self.open, Open::None) {
            Open::Thought(fields) => fields,
            _ => Map::new(),
        };
        for (name, value) in part {
            // Thought text is never kept (G5).
            if name != "text" {
                fields.insert(name.clone(), value.clone());
            }
        }
        if fields.contains_key("thoughtSignature") {
            let index = self.take_index();
            out.push(Event::PartEnd {
                part_index: index,
                provider: Some(Value::Object(fields)),
            });
        } else {
            self.open = Open::Thought(fields);
        }
    }

    fn tool_call(
        &mut self,
        part: &Map<String, Value>,
        call: &Value,
        out: &mut Vec<Event>,
    ) -> Option<Ending> {
        let malformed = || Some(Ending::Error(ProviderError::MalformedToolCall));
        let Some(call) = call.as_object() else {
            return malformed();
        };
        let Some(name) = call
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
        else {
            return malformed();
        };
        let args = match call.get("args") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(args)) => args.clone(),
            Some(_) => return malformed(),
        };
        let mut provider = part.clone();
        provider.remove("functionCall");
        let mut rest = call.clone();
        rest.remove("name");
        rest.remove("args");
        if !rest.is_empty() {
            provider.insert("functionCall".to_owned(), Value::Object(rest));
        }
        let index = self.take_index();
        out.push(Event::ToolCall {
            part_index: index,
            call_id: new_call_id(),
            name: name.to_owned(),
            args,
            provider: (!provider.is_empty()).then_some(Value::Object(provider)),
        });
        None
    }
}
