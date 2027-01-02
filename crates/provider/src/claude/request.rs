//! Building Claude requests (Claude C2 Q1 to Q13): the same svapna request always gives the same bytes.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::Serialize;
use serde_json::{Map, Value, json};

use super::format::translate;
use super::model::{UNLISTED_OUTPUT_TOKENS, capabilities, has_notes};
use crate::json::Json;
use crate::types::{CacheUse, CallRequest, Message, Part, Role, ToolOutcome};

/// The path of a call (E1).
pub const MESSAGES_PATH: &str = "/v1/messages";
/// The path of a count (K1).
pub const COUNT_PATH: &str = "/v1/messages/count_tokens";
/// The header that names betas (E2).
pub const BETA_HEADER: &str = "anthropic-beta";
/// The one beta svapna uses: notes between tool calls (E3).
pub const NOTES_BETA: &str = "thinking-display-updates-2026-08-18";
/// The `provider` value's key for what Claude made (C1 N6).
pub const CLAUDE: &str = "claude";

/// What stands for a tool's empty output (Q6).
const NO_OUTPUT: &str = "(no output)";

/// A request's JSON body.
#[derive(Debug, Clone, Serialize)]
pub struct Body<'a> {
    model: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    system: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<Value>,
    messages: Vec<Turn<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<Value>,
    #[serde(skip_serializing_if = "OutputConfig::is_empty")]
    output_config: OutputConfig,
}

#[derive(Debug, Clone, Serialize)]
struct OutputConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    effort: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<Format>,
}

impl OutputConfig {
    const fn is_empty(&self) -> bool {
        self.effort.is_none() && self.format.is_none()
    }
}

#[derive(Debug, Clone, Serialize)]
struct Format {
    #[serde(rename = "type")]
    kind: &'static str,
    schema: Json,
}

/// One message as Claude counts them: neighbours of the same role are one (Q4).
#[derive(Debug, Clone, Serialize)]
struct Turn<'a> {
    role: &'static str,
    content: Vec<Block<'a>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
struct Block<'a> {
    value: Value,
    #[serde(skip)]
    kind: Kind<'a>,
    /// The svapna message it came from.
    #[serde(skip)]
    source: usize,
}

/// What a block is; calls and results by svapna's call id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind<'a> {
    Text,
    Picture,
    Reasoning,
    Call(&'a str),
    Result(&'a str),
}

/// Why a request may not be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault<'a> {
    /// The tool call of this id has no result right after it, or the result no call right before it (Q8).
    OpenCall(&'a str),
    /// The last message isn't the user's (Q9).
    NothingAsked,
}

/// Whether the request asks for notes, and its model has them (Q9).
#[must_use]
pub fn asks_for_notes(request: &CallRequest) -> bool {
    request.options.notes && has_notes(&request.model)
}

/// The body of a call.
#[must_use]
pub fn body(request: &CallRequest) -> Body<'_> {
    let can = capabilities(&request.model);
    let limit = request.options.max_output_tokens;
    let mut levels = can.thinking_levels.iter().copied();
    let level = levels
        .find(|level| request.thinking_level.as_deref() == Some(*level))
        .or(can.default_thinking_level);
    let mut thinking = json!({ "type": "adaptive" });
    if asks_for_notes(request) {
        thinking["display"] = json!("updates");
    }
    let schema = request.options.answer_schema;
    let format = schema.and_then(|schema| translate(schema).ok());
    let mut body = Body {
        model: &request.model,
        max_tokens: limit
            .or(can.max_output_tokens)
            .or(Some(UNLISTED_OUTPUT_TOKENS)),
        stream: Some(true),
        system: Vec::new(),
        tools: request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.parameters,
                })
            })
            .collect(),
        tool_choice: (request.no_tool_calls && !request.tools.is_empty())
            .then(|| json!({ "type": "none" })),
        messages: turns(request),
        thinking: (!can.thinking_levels.is_empty()).then_some(thinking),
        output_config: OutputConfig {
            effort: level,
            format: format.map(|format| Format {
                kind: "json_schema",
                schema: format.schema,
            }),
        },
    };
    if !request.system.is_empty() {
        body.system.push(text_block(&request.system));
    }
    body.set_marks(request.options.cache);
    body
}

impl<'a> Body<'a> {
    /// The same request for a count (K1).
    #[must_use]
    pub fn counted(self) -> Self {
        Self {
            max_tokens: None,
            stream: None,
            ..self
        }
    }

    /// The bytes of the answer's format, 0 without one (K2).
    #[must_use]
    pub fn format_bytes(&self) -> usize {
        let format = self.output_config.format.as_ref();
        format
            .and_then(|format| serde_json::to_vec(format).ok())
            .map_or(0, |bytes| bytes.len())
    }

    /// What Claude would refuse in the order of the messages; svapna never sends it.
    #[must_use]
    pub fn fault(&self) -> Option<Fault<'a>> {
        let mut open: Vec<&'a str> = Vec::new();
        for turn in &self.messages {
            let mut answered = HashSet::new();
            let mut calls = Vec::new();
            for block in &turn.content {
                match block.kind {
                    Kind::Result(id) if !open.contains(&id) || !answered.insert(id) => {
                        return Some(Fault::OpenCall(id));
                    }
                    Kind::Call(id) if calls.contains(&id) => return Some(Fault::OpenCall(id)),
                    Kind::Call(id) => calls.push(id),
                    Kind::Text | Kind::Picture | Kind::Reasoning | Kind::Result(_) => {}
                }
            }
            if let Some(id) = open.iter().copied().find(|id| !answered.contains(id)) {
                return Some(Fault::OpenCall(id));
            }
            open = calls;
        }
        if let Some(id) = open.first().copied() {
            return Some(Fault::OpenCall(id));
        }
        let is_asked = self.messages.last().is_some_and(|turn| turn.role == USER);
        (!is_asked).then_some(Fault::NothingAsked)
    }

    /// Marks what Claude may keep for five minutes (Q12).
    fn set_marks(&mut self, cache: CacheUse) {
        if cache == CacheUse::Once {
            return;
        }
        if let Some(first) = self.system.last_mut().or(self.tools.last_mut()) {
            mark(first);
        }
        if let CacheUse::Conversation {
            previous_task,
            current_task,
        } = cache
        {
            let ends = [previous_task, current_task, usize::MAX];
            let places: BTreeSet<_> = ends.iter().filter_map(|end| self.end_of(*end)).collect();
            for (turn, block) in places {
                mark(&mut self.messages[turn].content[block].value);
            }
        }
    }

    /// The last block before svapna's message number `end` that a mark may stand on: no reasoning.
    fn end_of(&self, end: usize) -> Option<(usize, usize)> {
        let blocks = self.messages.iter().enumerate().flat_map(|(at, turn)| {
            let blocks = turn.content.iter().enumerate();
            blocks.map(move |(number, block)| ((at, number), block))
        });
        blocks
            .take_while(|(_, block)| block.source < end)
            .filter(|(_, block)| block.kind != Kind::Reasoning)
            .last()
            .map(|(place, _)| place)
    }
}

fn mark(block: &mut Value) {
    block["cache_control"] = json!({ "type": "ephemeral" });
}

const USER: &str = "user";
const ASSISTANT: &str = "assistant";

fn turns(request: &CallRequest) -> Vec<Turn<'_>> {
    let ids = claude_ids(&request.messages);
    let mut turns: Vec<Turn<'_>> = Vec::new();
    for (source, message) in request.messages.iter().enumerate() {
        let role = match message.role {
            Role::Model => ASSISTANT,
            Role::User | Role::Tool => USER,
        };
        let may_reason = source >= request.options.reasoning_from;
        let mut blocks = message
            .parts
            .iter()
            .filter_map(|part| block(part, &ids))
            .filter(|(kind, _)| may_reason || *kind != Kind::Reasoning)
            .map(|(kind, value)| Block {
                value,
                kind,
                source,
            })
            .peekable();
        if blocks.peek().is_none() {
            continue;
        }
        match turns.last_mut().filter(|turn| turn.role == role) {
            Some(turn) => turn.content.extend(blocks),
            None => turns.push(Turn {
                role,
                content: blocks.collect(),
            }),
        }
    }
    for turn in turns.iter_mut().filter(|turn| turn.role == USER) {
        turn.content
            .sort_by_key(|block| !matches!(block.kind, Kind::Result(_)));
    }
    turns
}

/// What Claude itself made, as it came.
fn own(provider: Option<&Value>) -> Option<&Map<String, Value>> {
    provider?.get(CLAUDE)?.as_object()
}

/// svapna's call id to Claude's own, for the calls Claude made (Q5).
fn claude_ids(messages: &[Message]) -> HashMap<&str, &str> {
    let parts = messages.iter().flat_map(|message| &message.parts);
    parts
        .filter_map(|part| match part {
            Part::ToolCall {
                call_id, provider, ..
            } => Some((
                call_id.as_str(),
                own(provider.as_ref())?.get("id")?.as_str()?,
            )),
            _ => None,
        })
        .collect()
}

fn text_block(text: &str) -> Value {
    json!({ "type": "text", "text": text })
}

/// The part as Claude gets it; `None` for one that would be empty (Q7).
fn block<'a>(part: &'a Part, ids: &HashMap<&str, &str>) -> Option<(Kind<'a>, Value)> {
    let id_of = |call_id: &str| ids.get(call_id).map_or(call_id, |id| *id).to_owned();
    match part {
        Part::Text { text, provider } => match own(provider.as_ref()) {
            Some(reasoning) => Some((Kind::Reasoning, Value::Object(reasoning.clone()))),
            None if text.is_empty() => None,
            None => Some((Kind::Text, text_block(text))),
        },
        Part::ToolCall {
            call_id,
            name,
            args,
            provider,
        } => {
            let mut call = own(provider.as_ref()).cloned().unwrap_or_default();
            call.insert("type".to_owned(), json!("tool_use"));
            call.insert("id".to_owned(), json!(id_of(call_id)));
            call.insert("name".to_owned(), json!(name));
            call.insert("input".to_owned(), Value::Object(args.clone()));
            Some((Kind::Call(call_id), Value::Object(call)))
        }
        Part::ToolResult {
            call_id, outcome, ..
        } => {
            let (text, is_error) = match outcome {
                ToolOutcome::Ok {
                    output: Value::String(text),
                } => (text.clone(), false),
                ToolOutcome::Ok { output } => (output.to_string(), false),
                ToolOutcome::Error { message } => (message.clone(), true),
            };
            let text = if text.is_empty() {
                NO_OUTPUT
            } else {
                text.as_str()
            };
            let mut result = json!({
                "type": "tool_result",
                "tool_use_id": id_of(call_id),
                "content": text,
            });
            if is_error {
                result["is_error"] = json!(true);
            }
            Some((Kind::Result(call_id), result))
        }
        Part::Picture {
            media_type, data, ..
        } => Some((
            Kind::Picture,
            json!({
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": media_type.name(),
                    "data": data.as_str(),
                },
            }),
        )),
    }
}
