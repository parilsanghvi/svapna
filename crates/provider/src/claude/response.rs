//! Reading Claude's streamed answer (Claude C2 S1 to S6).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::request::CLAUDE;
use crate::json::Json;
use crate::types::{Event, FinishKind, ProviderError, Tier};

/// What Claude puts in place of a note that was cut off.
const CUT_NOTE: &str = "This part of the response was interrupted before it finished.";
/// The most bytes of one tool call's input: far more than an answer can hold.
const MAX_INPUT: usize = 4 * 1024 * 1024;

/// What one event of the stream means for the reader.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The answer goes on.
    More,
    /// It is complete: [`Answer::finish`] says how it ended.
    Complete,
    /// Claude broke it off with this error.
    Error(Value),
}

/// A block that hasn't ended yet.
#[derive(Debug)]
enum Open {
    /// A text, with its part number once it has any.
    Text(Option<usize>),
    /// Reasoning, as received so far.
    Reasoning(Map<String, Value>),
    /// A tool call: its block without the input, and the input's text.
    Call(Map<String, Value>, String),
    /// A kind svapna doesn't know.
    Unknown,
}

/// A finished tool call, held back until the answer has ended well (S5).
#[derive(Debug)]
struct Held {
    part_index: usize,
    block: Map<String, Value>,
    /// `None` when the input isn't a JSON object.
    args: Option<Map<String, Value>>,
}

/// The last number of each kind in the stream (S6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    fresh: Option<u64>,
    written: Option<u64>,
    cached: Option<u64>,
    output: Option<u64>,
    thinking: Option<u64>,
}

impl Tokens {
    fn merge(&mut self, usage: &Value) {
        let last = |held: &mut Option<u64>, path: &str| {
            *held = usage.pointer(path).and_then(Value::as_u64).or(*held);
        };
        last(&mut self.fresh, "/input_tokens");
        last(&mut self.written, "/cache_creation_input_tokens");
        last(&mut self.cached, "/cache_read_input_tokens");
        last(&mut self.output, "/output_tokens");
        last(&mut self.thinking, "/output_tokens_details/thinking_tokens");
    }

    /// The whole input, the part read from the cache and the part written to it; `None` before any usage.
    #[must_use]
    pub fn input(&self) -> Option<(u64, u64, u64)> {
        self.fresh.or(self.written).or(self.cached)?;
        let [fresh, written, cached] =
            [self.fresh, self.written, self.cached].map(Option::unwrap_or_default);
        let whole = fresh.saturating_add(written).saturating_add(cached);
        Some((whole, cached, written))
    }

    /// The whole output, reasoning included.
    #[must_use]
    pub const fn output(&self) -> Option<u64> {
        self.output
    }

    /// The output without its reasoning, and the reasoning.
    #[must_use]
    pub fn output_split(&self) -> (Option<u64>, Option<u64>) {
        let thinking = self.thinking.unwrap_or(0);
        let answer = self.output.map(|all| all.saturating_sub(thinking));
        (answer, self.output.map(|_| thinking))
    }
}

/// One answer as it arrives.
#[derive(Debug, Default)]
pub struct Answer {
    notes: bool,
    begun: bool,
    open: BTreeMap<u64, Open>,
    next_part: usize,
    held: Vec<Held>,
    tokens: Tokens,
    model: Option<String>,
    tier: Option<Tier>,
    stop: Option<(String, Value)>,
    complete: bool,
    /// Every reasoning text that arrived, so that no error repeats it.
    reasoning: Vec<String>,
    skipped: BTreeSet<String>,
}

impl Answer {
    /// Before the first event; `notes` when the request asked for them (S2).
    #[must_use]
    pub fn new(notes: bool) -> Self {
        Self {
            notes,
            ..Self::default()
        }
    }

    /// Whether anything of the answer itself has arrived (CN4).
    #[must_use]
    pub const fn has_begun(&self) -> bool {
        self.begun
    }

    /// Whether its last event has arrived.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.complete
    }

    /// The tokens as last reported.
    #[must_use]
    pub const fn tokens(&self) -> &Tokens {
        &self.tokens
    }

    /// The model that answers, as it names itself.
    #[must_use]
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    /// The tier that serves it.
    #[must_use]
    pub const fn tier(&self) -> Option<Tier> {
        self.tier
    }

    /// Every reasoning text so far, that of open blocks included.
    #[must_use]
    pub fn reasoning(&self) -> Vec<String> {
        let open = self.open.values().filter_map(|block| match block {
            Open::Reasoning(block) => thought(block),
            _ => None,
        });
        let open = open.map(str::to_owned);
        self.reasoning.iter().cloned().chain(open).collect()
    }

    /// Takes one event of the stream, pushing what svapna hears of it.
    pub fn event(&mut self, event: &Value, out: &mut Vec<Event>) -> Step {
        let kind = event.get("type").and_then(Value::as_str).unwrap_or("");
        let index = event.get("index").and_then(Value::as_u64).unwrap_or(0);
        match kind {
            "message_start" => {
                if let Some(message) = event.get("message") {
                    let model = message.get("model").and_then(Value::as_str);
                    self.model = model.map(str::to_owned);
                    self.usage(message);
                }
            }
            "content_block_start" => {
                self.begun = true;
                if let Some(Value::Object(block)) = event.get("content_block") {
                    self.start(index, block.clone(), out);
                }
            }
            "content_block_delta" => {
                if let Some(delta) = event.get("delta") {
                    self.delta(index, delta, out);
                }
            }
            "content_block_stop" => {
                if let Some(block) = self.open.remove(&index) {
                    self.end_block(block, out);
                }
            }
            "message_delta" => {
                self.usage(event);
                let field = |name: &str| event.pointer(&format!("/delta/{name}"));
                if let Some(reason) = field("stop_reason").and_then(Value::as_str) {
                    let details = field("stop_details").cloned().unwrap_or_default();
                    self.stop = Some((reason.to_owned(), details));
                }
            }
            "message_stop" => {
                self.complete = true;
                return Step::Complete;
            }
            "error" => {
                return Step::Error(event.get("error").cloned().unwrap_or_default());
            }
            "ping" => {}
            other => self.skip("event", other),
        }
        Step::More
    }

    fn usage(&mut self, holder: &Value) {
        let Some(usage) = holder.get("usage") else {
            return;
        };
        self.tokens.merge(usage);
        let tier = usage.get("service_tier").and_then(Value::as_str);
        self.tier = tier.and_then(Tier::named).or(self.tier);
    }

    fn start(&mut self, index: u64, mut block: Map<String, Value>, out: &mut Vec<Event>) {
        let kind = block.get("type").and_then(Value::as_str).unwrap_or("");
        let mut text = None;
        let open = match kind {
            "text" => {
                text = block.remove("text");
                Open::Text(None)
            }
            "thinking" | "redacted_thinking" => Open::Reasoning(block),
            "tool_use" => {
                let input = match block.remove("input") {
                    Some(Value::Object(input)) if !input.is_empty() => {
                        Value::Object(input).to_string()
                    }
                    _ => String::new(),
                };
                Open::Call(block, input)
            }
            other => {
                self.skip("block", other);
                Open::Unknown
            }
        };
        self.open.insert(index, open);
        if let Some(text) = text {
            self.delta(index, &json!({ "type": "text_delta", "text": text }), out);
        }
    }

    fn delta(&mut self, index: u64, delta: &Value, out: &mut Vec<Event>) {
        let kind = delta.get("type").and_then(Value::as_str).unwrap_or("");
        let piece = |name: &str| delta.get(name).and_then(Value::as_str).unwrap_or("");
        match (self.open.get_mut(&index), kind) {
            (Some(Open::Text(part)), "text_delta") => {
                let text = piece("text");
                if !text.is_empty() {
                    let part_index = *part.get_or_insert_with(|| {
                        self.next_part += 1;
                        self.next_part - 1
                    });
                    out.push(Event::TextDelta {
                        part_index,
                        text: text.to_owned(),
                    });
                }
            }
            (Some(Open::Reasoning(block)), "thinking_delta") => {
                append(block, "thinking", piece("thinking"));
            }
            (Some(Open::Reasoning(block)), "signature_delta") => {
                append(block, "signature", piece("signature"));
            }
            (Some(Open::Call(_, input)), "input_json_delta") => {
                if input.len() <= MAX_INPUT {
                    input.push_str(piece("partial_json"));
                }
            }
            (Some(Open::Unknown) | None, _) => {}
            (Some(_), other) => self.skip("delta", other),
        }
    }

    fn end_block(&mut self, block: Open, out: &mut Vec<Event>) {
        match block {
            Open::Text(Some(part_index)) => out.push(Event::PartEnd {
                part_index,
                provider: None,
            }),
            Open::Reasoning(block) => {
                self.reasoning.extend(thought(&block).map(str::to_owned));
                let sealed = |name: &str| {
                    let seal = block.get(name).and_then(Value::as_str);
                    seal.is_some_and(|seal| !seal.is_empty())
                };
                // Claude refuses a block without its seal, so it is as good as unfinished (S3).
                if !(sealed("signature") || sealed("data")) {
                    return;
                }
                let part_index = self.take_part();
                let note = thought(&block).filter(|text| self.notes && *text != CUT_NOTE);
                let note = note.map(str::to_owned);
                out.push(Event::PartEnd {
                    part_index,
                    provider: Some(json!({ CLAUDE: block })),
                });
                out.extend(note.map(|text| Event::Note { part_index, text }));
            }
            Open::Call(block, input) => {
                let part_index = self.take_part();
                self.held.push(Held {
                    part_index,
                    block,
                    args: arguments(&input),
                });
            }
            Open::Text(None) | Open::Unknown => {}
        }
    }

    fn take_part(&mut self) -> usize {
        let part = self.next_part;
        self.next_part += 1;
        part
    }

    /// Ends what is still open: a text keeps what arrived, anything else is left out (S3).
    pub fn close(&mut self, out: &mut Vec<Event>) {
        for (_, block) in std::mem::take(&mut self.open) {
            if matches!(block, Open::Text(_)) {
                self.end_block(block, out);
            }
        }
    }

    /// How a complete answer ended, in Claude's word and svapna's, with its tool calls pushed only when they may run (S4, S5).
    /// # Errors
    /// When Claude declined, ran out of room or broke the format, or when a tool call can't be used.
    pub fn finish(&mut self, out: &mut Vec<Event>) -> Result<(String, FinishKind), ProviderError> {
        let is_cut = self.open.values().any(|b| matches!(b, Open::Call(..)));
        self.close(out);
        let (reason, details) = self.stop.take().unwrap_or_default();
        let held = std::mem::take(&mut self.held);
        let detail = |name: &str| {
            let text = details.get(name).and_then(Value::as_str);
            text.filter(|text| !text.is_empty()).map(str::to_owned)
        };
        match reason.as_str() {
            "refusal" => {
                return Err(ProviderError::Declined {
                    category: detail("category"),
                    explanation: detail("explanation"),
                });
            }
            "model_context_window_exceeded" => return Err(ProviderError::ChatTooLong),
            "schema_enforcement_failed" => return Err(ProviderError::MalformedAnswer),
            _ => {}
        }
        if is_cut || (!held.is_empty() && reason != "tool_use") {
            return Err(ProviderError::MalformedToolCall);
        }
        let calls = held.into_iter().map(Held::given);
        let calls: Option<Vec<Event>> = calls.collect();
        out.extend(calls.ok_or(ProviderError::MalformedToolCall)?);
        let kind = match reason.as_str() {
            "end_turn" | "stop_sequence" => FinishKind::Answered,
            "tool_use" => FinishKind::ToolCalls,
            "max_tokens" => FinishKind::CutOff,
            _ => FinishKind::Other,
        };
        Ok((reason, kind))
    }

    /// One log line per kind and call for what svapna doesn't know, without its content (S1).
    fn skip(&mut self, what: &'static str, kind: &str) {
        let kind: String = kind.chars().take(60).collect();
        if self.skipped.insert(format!("{what} {kind}")) {
            tracing::warn!(what, kind, "Claude sent something svapna doesn't know");
        }
    }
}

impl Held {
    /// The call as the caller gets it; `None` when it can't be used.
    fn given(self) -> Option<Event> {
        let name = self.block.get("name")?.as_str()?.to_owned();
        let id = self.block.get("id")?.as_str()?;
        if name.is_empty() || id.is_empty() {
            return None;
        }
        Some(Event::ToolCall {
            part_index: self.part_index,
            call_id: format!("call_{}", Uuid::now_v7()),
            name,
            args: self.args?,
            provider: Some(json!({ CLAUDE: self.block })),
        })
    }
}

/// A tool call's arguments; no input at all is an empty object (S5).
fn arguments(input: &str) -> Option<Map<String, Value>> {
    if input.is_empty() {
        return Some(Map::new());
    }
    if input.len() > MAX_INPUT {
        return None;
    }
    match serde_json::from_str::<Json>(input).ok()?.into() {
        Value::Object(args) => Some(args),
        _ => None,
    }
}

fn append(block: &mut Map<String, Value>, name: &str, piece: &str) {
    if let Value::String(text) = block.entry(name).or_insert_with(|| json!("")) {
        text.push_str(piece);
    }
}

/// A reasoning block's text, if it has any.
fn thought(block: &Map<String, Value>) -> Option<&str> {
    let text = block.get("thinking").and_then(Value::as_str);
    text.filter(|text| !text.is_empty())
}
