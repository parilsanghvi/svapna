//! CL, the stand-in for Claude's API (claude1-neutral-tests.md): it refuses what the real one refuses, and signs its reasoning.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_provider::claude::ENDPOINT;
use svapna_provider::clock::BoxFuture;
use svapna_provider::{HttpRequest, HttpResponse, ResponseBody, Transport, TransportError};

use crate::schema;

pub const OPUS: &str = "claude-opus-5-6";
pub const SONNET: &str = "claude-sonnet-5-6";
pub const FABLE: &str = "claude-fable-5-2";
pub const HAIKU: &str = "claude-haiku-5-5";
/// A model that Claude has and svapna doesn't list.
pub const UNLISTED: &str = "claude-unknown-9";

pub const MESSAGES: &str = "/v1/messages";
pub const COUNT: &str = "/v1/messages/count_tokens";
pub const NOTES_BETA: &str = "thinking-display-updates-2026-08-18";

/// One step of an answer's body.
#[derive(Debug, Clone)]
pub enum Step {
    Bytes(Vec<u8>),
    /// Seconds without a byte.
    Wait(u64),
    /// The connection breaks.
    Fail,
    /// Nothing more ever comes.
    Stall,
}

/// One scripted answer.
#[derive(Debug, Clone)]
pub enum Reply {
    Http {
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<Step>,
        /// The blocks that arrive whole.
        blocks: Vec<Value>,
    },
    NoConnection,
    Silent,
    /// The reply after so many seconds.
    After(u64, Box<Reply>),
}

impl Reply {
    pub fn headers(mut self, more: &[(&str, &str)]) -> Self {
        if let Self::Http { headers, .. } = &mut self {
            headers.extend(more.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())));
        }
        self
    }

    /// The same with these steps after its body.
    pub fn then(mut self, more: impl IntoIterator<Item = Step>) -> Self {
        if let Self::Http { body, .. } = &mut self {
            body.extend(more);
        }
        self
    }

    fn blocks(&self) -> &[Value] {
        match self {
            Self::Http { blocks, .. } => blocks,
            Self::After(_, next) => next.blocks(),
            Self::NoConnection | Self::Silent => &[],
        }
    }
}

/// A plain body.
pub fn plain(status: u16, body: &str) -> Reply {
    let bytes = (!body.is_empty()).then(|| Step::Bytes(body.as_bytes().to_vec()));
    Reply::Http {
        status,
        headers: Vec::new(),
        body: bytes.into_iter().collect(),
        blocks: Vec::new(),
    }
}

pub fn error_event(kind: &str, message: &str) -> Value {
    json!({ "type": "error", "error": { "type": kind, "message": message } })
}

pub fn error(status: u16, kind: &str, message: &str) -> Reply {
    let mut body = error_event(kind, message);
    body["request_id"] = json!("req_011CSHoEeqs5C35K2UUqR7Fy");
    plain(status, &body.to_string())
}

pub fn overloaded() -> Reply {
    error(529, "overloaded_error", "Overloaded")
}

pub fn limited() -> Reply {
    error(429, "rate_limit_error", "Too many requests")
}

pub fn counted(tokens: u64) -> Reply {
    plain(200, &json!({ "input_tokens": tokens }).to_string())
}

/// An answer that arrives in these chunks.
pub fn wire(events: &[Value], chunks: impl IntoIterator<Item = Vec<u8>>) -> Reply {
    Reply::Http {
        status: 200,
        headers: vec![("content-type".to_owned(), "text/event-stream".to_owned())],
        body: chunks.into_iter().map(Step::Bytes).collect(),
        blocks: whole_blocks(events),
    }
}

/// One event as Claude writes it.
pub fn line(event: &Value) -> String {
    let kind = event["type"].as_str().expect("an event has a type");
    format!("event: {kind}\ndata: {event}\n\n")
}

/// An answer with one chunk for each event.
pub fn stream(events: &[Value]) -> Reply {
    wire(events, events.iter().map(|event| line(event).into_bytes()))
}

pub fn answer(blocks: &[Value], stop: &str) -> Reply {
    stream(&events(blocks, stop))
}

pub fn says(words: &str) -> Reply {
    answer(&[text(words)], "end_turn")
}

pub fn text(text: &str) -> Value {
    json!({ "type": "text", "text": text })
}

pub fn thinking(text: &str, signature: &str) -> Value {
    json!({ "type": "thinking", "thinking": text, "signature": signature })
}

pub fn redacted(data: &str) -> Value {
    json!({ "type": "redacted_thinking", "data": data })
}

/// A tool call; an input that is a string stands for the raw text Claude sends, right or wrong.
pub fn call(id: &str, name: &str, input: &Value) -> Value {
    json!({
        "type": "tool_use",
        "id": id,
        "name": name,
        "input": input,
        "caller": { "type": "direct" },
    })
}

pub fn read(id: &str, path: &str) -> Value {
    call(id, "read_file", &json!({ "path": path }))
}

pub fn usage(fresh: u64, written: u64, cached: u64, output: u64) -> Value {
    json!({
        "input_tokens": fresh,
        "cache_creation_input_tokens": written,
        "cache_read_input_tokens": cached,
        "output_tokens": output,
    })
}

pub fn start(model: &str, usage: &Value) -> Value {
    json!({ "type": "message_start", "message": {
        "model": model, "id": "msg_1", "type": "message", "role": "assistant", "content": [],
        "stop_reason": null, "stop_sequence": null, "stop_details": null, "usage": usage,
    } })
}

pub fn ending(stop: &str, details: &Value, usage: &Value) -> Value {
    let delta = json!({ "stop_reason": stop, "stop_sequence": null, "stop_details": details });
    json!({ "type": "message_delta", "delta": delta, "usage": usage })
}

pub fn ping() -> Value {
    json!({ "type": "ping" })
}

pub fn stop() -> Value {
    json!({ "type": "message_stop" })
}

/// A whole answer's events.
pub fn events(blocks: &[Value], stop_reason: &str) -> Vec<Value> {
    let mut all = vec![start(OPUS, &usage(10, 0, 0, 1))];
    all.extend(blocks.iter().enumerate().flat_map(|(n, b)| block(n, b)));
    all.push(ending(stop_reason, &Value::Null, &usage(10, 0, 0, 5)));
    all.push(stop());
    all
}

fn pieces(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    chars.chunks(5).map(|five| five.iter().collect()).collect()
}

/// A block's events, its texts in pieces of five characters.
pub fn block(index: usize, whole: &Value) -> Vec<Value> {
    let mut open = whole.clone();
    let mut deltas = Vec::new();
    let mut cut = |open: &mut Value, field: &str| {
        let all = whole[field].as_str().expect("a text").to_owned();
        open[field] = json!("");
        for piece in pieces(&all) {
            let mut delta = json!({ "type": format!("{field}_delta") });
            delta[field] = json!(piece);
            deltas.push(delta);
        }
    };
    match whole["type"].as_str() {
        Some("text") => cut(&mut open, "text"),
        Some("thinking") => {
            cut(&mut open, "thinking");
            cut(&mut open, "signature");
        }
        Some("tool_use") => {
            let input = match &whole["input"] {
                Value::String(raw) => raw.clone(),
                input => input.to_string(),
            };
            open["input"] = json!({});
            let first = (!input.is_empty()).then(String::new);
            for piece in first.into_iter().chain(pieces(&input)) {
                deltas.push(json!({ "type": "input_json_delta", "partial_json": piece }));
            }
        }
        _ => {}
    }
    let mut all = vec![json!({
        "type": "content_block_start", "index": index, "content_block": open
    })];
    all.extend(
        deltas
            .into_iter()
            .map(|delta| json!({ "type": "content_block_delta", "index": index, "delta": delta })),
    );
    all.push(json!({ "type": "content_block_stop", "index": index }));
    all
}

/// The blocks that `events` finish, read here and not by svapna.
pub fn whole_blocks(events: &[Value]) -> Vec<Value> {
    let mut open: HashMap<u64, (Value, String)> = HashMap::new();
    let mut done = Vec::new();
    for event in events {
        let index = event["index"].as_u64().unwrap_or(0);
        match event["type"].as_str() {
            Some("content_block_start") => {
                open.insert(index, (event["content_block"].clone(), String::new()));
            }
            Some("content_block_delta") => {
                let (block, input) = open.get_mut(&index).expect("an open block");
                for field in ["text", "thinking", "signature"] {
                    let piece = event["delta"][field].as_str();
                    if let (Some(piece), Some(Value::String(all))) = (piece, block.get_mut(field)) {
                        all.push_str(piece);
                    }
                }
                input.push_str(event["delta"]["partial_json"].as_str().unwrap_or(""));
            }
            Some("content_block_stop") => {
                let (mut block, input) = open.remove(&index).expect("an open block");
                if block["type"] == "tool_use" && !input.is_empty() {
                    block["input"] = serde_json::from_str(&input).unwrap_or(Value::Null);
                }
                done.push(block);
            }
            _ => {}
        }
    }
    done
}

/// A refusal: status, type and message.
type Refusal = (u16, &'static str, String);

fn bad(message: impl Into<String>) -> Refusal {
    (400, "invalid_request_error", message.into())
}

const FIELDS: [&str; 9] = [
    "model",
    "max_tokens",
    "stream",
    "system",
    "tools",
    "tool_choice",
    "messages",
    "thinking",
    "output_config",
];

fn list<'a>(body: &'a Value, field: &str) -> &'a [Value] {
    body[field].as_array().map_or(&[], Vec::as_slice)
}

/// Checks 2 to 10 on a request.
pub fn check(path: &str, beta: Option<&str>, body: &Value) -> Result<(), Refusal> {
    let fields = body.as_object().expect("the body is an object");
    for field in fields.keys() {
        assert!(FIELDS.contains(&field.as_str()), "{field} isn't Claude's");
    }
    check_settings(path, beta, body)?;
    check_messages(list(body, "messages"))?;
    let pictures = blocks(body).filter(|(_, block)| block["type"] == "image");
    if pictures.count() > 20 {
        return Err(bad("Too many images for their size"));
    }
    let marked: Vec<&Value> = blocks(body)
        .map(|(_, block)| block)
        .filter(|block| block.get("cache_control").is_some())
        .collect();
    if marked.len() > 4 {
        return Err(bad(
            "A maximum of 4 blocks with cache_control may be provided.",
        ));
    }
    for block in marked {
        assert_eq!(block["cache_control"], json!({ "type": "ephemeral" }));
        if seal(block).is_some() || block["text"] == "" {
            return Err(bad("cache_control cannot be set for this block"));
        }
    }
    let format = &body["output_config"]["format"];
    if format.is_null() {
        return Ok(());
    }
    assert_eq!(format["type"], "json_schema");
    let fault = schema::fault(&format["schema"]);
    fault.map_or(Ok(()), |fault| {
        Err(bad(format!("output_config.format.schema: {fault}")))
    })
}

fn check_settings(path: &str, beta: Option<&str>, body: &Value) -> Result<(), Refusal> {
    let model = body["model"].as_str().expect("a model");
    if ![OPUS, SONNET, FABLE, HAIKU, UNLISTED].contains(&model) {
        return Err((404, "not_found_error", format!("model: {model}")));
    }
    if path == COUNT {
        assert!(body.get("stream").is_none() && body.get("max_tokens").is_none());
    } else {
        assert_eq!(body["stream"], true);
        let limit = body["max_tokens"].as_u64().unwrap_or(0);
        if !(1..=128_000).contains(&limit) {
            return Err(bad(format!("max_tokens: {limit}")));
        }
    }
    if let Some(choice) = body.get("tool_choice")
        && !["auto", "none"].contains(&choice["type"].as_str().unwrap_or(""))
    {
        return Err(bad("tool_choice: not supported for this model."));
    }
    if let Some(thinking) = body.get("thinking") {
        if thinking["type"] != "adaptive" {
            return Err(bad("\"thinking.type.disabled\" is not supported"));
        }
        if let Some(display) = thinking.get("display")
            && !(display == "updates" && beta == Some(NOTES_BETA) && model != HAIKU)
        {
            return Err(bad(
                "thinking.adaptive.display: Input should be 'summarized', 'omitted'",
            ));
        }
    }
    if beta.is_some_and(|beta| beta != NOTES_BETA) {
        return Err(bad(format!(
            "Unexpected value(s) {beta:?} for `anthropic-beta`"
        )));
    }
    if let Some(effort) = body["output_config"].get("effort")
        && !["low", "medium", "high", "xhigh", "max"].contains(&effort.as_str().unwrap_or(""))
    {
        return Err(bad(format!("output_config.effort: {effort}")));
    }
    Ok(())
}

fn check_messages(messages: &[Value]) -> Result<(), Refusal> {
    let Some(last) = messages.last() else {
        return Err(bad("messages: at least one message is required"));
    };
    if last["role"] != "user" {
        return Err(bad(
            "This model does not support assistant message prefill.",
        ));
    }
    let mut ids = HashSet::new();
    let mut open: Vec<&str> = Vec::new();
    for (at, message) in messages.iter().enumerate() {
        let is_model = message["role"] == "assistant";
        assert!(is_model || message["role"] == "user", "{message}");
        let content = message["content"].as_array().expect("a list of blocks");
        if content.is_empty() {
            return Err(bad(format!("messages.{at}: content must not be empty")));
        }
        let is_result = |block: &&Value| block["type"] == "tool_result";
        let id = |block: &Value| block["tool_use_id"].as_str().expect("an id").to_owned();
        let first: Vec<String> = content.iter().take_while(is_result).map(id).collect();
        let missing: Vec<&str> = open
            .iter()
            .copied()
            .filter(|id| !first.iter().any(|known| known == id))
            .collect();
        if !missing.is_empty() {
            return Err(bad(format!(
                "messages.{}: `tool_use` ids were found without `tool_result` blocks immediately after: {}.",
                at.saturating_sub(1),
                missing.join(", ")
            )));
        }
        if content.iter().filter(is_result).count() != open.len() {
            return Err(bad(format!(
                "messages.{at}: unexpected `tool_use_id` found in `tool_result` blocks"
            )));
        }
        open.clear();
        for block in content {
            match block["type"].as_str() {
                Some("text") if block["text"] == "" => {
                    return Err(bad("messages: text content blocks must be non-empty"));
                }
                Some("text") => assert!(block["text"].is_string(), "{block}"),
                Some("tool_use") => {
                    let id = block["id"].as_str().expect("an id");
                    let is_plain = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
                    if id.is_empty() || !id.bytes().all(is_plain) || !ids.insert(id) {
                        return Err(bad(format!("messages.{at}: `tool_use` id {id}")));
                    }
                    assert!(is_model && block["input"].is_object(), "{block}");
                    open.push(id);
                }
                Some("tool_result") => {
                    assert!(!is_model && block["content"].is_string(), "{block}");
                }
                Some("thinking" | "redacted_thinking") => assert!(is_model, "{block}"),
                Some("image") => {
                    assert!(!is_model, "{block}");
                    if !is_picture(&block["source"]) {
                        return Err(bad(format!("messages.{at}: Could not process image")));
                    }
                }
                other => panic!("{other:?} isn't a block of Claude's"),
            }
        }
    }
    Ok(())
}

/// Whether a picture's type fits its bytes (b8 T-PC).
fn is_picture(source: &Value) -> bool {
    let fields = source.as_object().expect("a source");
    assert_eq!(fields.len(), 3, "a source has three fields");
    assert_eq!(source["type"], "base64");
    let data = source["data"].as_str().expect("its bytes");
    match source["media_type"].as_str() {
        Some("image/png") => data.starts_with("iVBORw0KGgo"),
        Some("image/jpeg") => data.starts_with("/9j/"),
        _ => false,
    }
}

/// What a reasoning block is known by; `None` for any other block.
pub fn seal(block: &Value) -> Option<&str> {
    match block["type"].as_str()? {
        "thinking" => block["signature"].as_str(),
        "redacted_thinking" => block["data"].as_str(),
        _ => None,
    }
}

/// Every block of a request in the order Claude reads them, with what holds it.
pub fn blocks(body: &Value) -> impl Iterator<Item = (&str, &Value)> {
    let tools = list(body, "tools").iter().map(|tool| ("tools", tool));
    let system = list(body, "system").iter().map(|block| ("system", block));
    let messages = list(body, "messages").iter().flat_map(|message| {
        let role = message["role"].as_str().expect("a role");
        list(message, "content").iter().map(move |b| (role, b))
    });
    tools.chain(system).chain(messages)
}

/// A block without its cache mark.
pub fn bare(block: &Value) -> Value {
    let mut block = block.clone();
    if let Some(fields) = block.as_object_mut() {
        fields.remove("cache_control");
    }
    block
}

/// A reasoning block CL issued, and what it is bound to.
#[derive(Debug)]
struct Signed {
    block: Value,
    before: Option<String>,
    prefix: String,
}

fn put(prefix: &mut String, holder: &str, block: &Value) {
    let _ = writeln!(prefix, "{holder} {}", bare(block));
}

/// A request CL received.
#[derive(Debug, Clone)]
pub struct Seen {
    /// Since the rig was made.
    pub at: Duration,
    pub path: String,
    /// All but `content-type`, the endpoint's own first.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// How many of its blocks were read from the cache.
    pub read: usize,
    /// How many of its marks wrote to the cache.
    pub written: usize,
}

impl Seen {
    pub fn text(&self) -> String {
        String::from_utf8(self.body.clone()).expect("UTF-8")
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("a JSON body")
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        let mut all = self.headers.iter();
        all.find(|(n, _)| n == name).map(|(_, value)| &**value)
    }
}

#[derive(Default)]
struct State {
    key: String,
    script: VecDeque<Reply>,
    seen: Vec<Seen>,
    refused: Vec<String>,
    signed: HashMap<String, Signed>,
    calls: HashMap<String, Value>,
    cached: HashSet<String>,
    is_trusting: bool,
    open: usize,
}

impl State {
    fn receive(&mut self, request: &HttpRequest, at: Duration) -> Reply {
        assert_eq!(request.method, "POST");
        let own = ENDPOINT.headers.iter();
        let mut headers: Vec<(String, String)> = own
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        let key = request.api_key.expose().to_owned();
        headers.push((ENDPOINT.key_header.to_owned(), key));
        headers.extend(request.headers.iter().cloned());
        let mut seen = Seen {
            at,
            path: request.path.clone(),
            headers,
            body: request.body.clone(),
            read: 0,
            written: 0,
        };
        let body = seen.json();
        let looked = self.look(&seen, &body);
        if looked.is_ok() && seen.path == MESSAGES {
            (seen.read, seen.written) = self.keep(&body);
        }
        self.seen.push(seen);
        if let Err((status, kind, message)) = looked {
            self.refused.push(format!("{status} {message}"));
            return error(status, kind, &message);
        }
        let reply = self.script.pop_front();
        let reply = reply.expect("svapna sent a request that the case doesn't expect");
        self.issue(&body, reply.blocks());
        reply
    }

    fn look(&self, seen: &Seen, body: &Value) -> Result<(), Refusal> {
        if ![MESSAGES, COUNT].contains(&seen.path.as_str()) {
            return Err((404, "not_found_error", seen.path.clone()));
        }
        for (name, _) in &seen.headers {
            let known = ["x-api-key", "anthropic-version", "anthropic-beta"];
            assert!(known.contains(&name.as_str()), "the header {name}");
        }
        if seen.header("x-api-key") != Some(self.key.as_str()) {
            return Err((401, "authentication_error", "invalid x-api-key".to_owned()));
        }
        if seen.header("anthropic-version").is_none() {
            return Err(bad("anthropic-version: header is required"));
        }
        check(&seen.path, seen.header("anthropic-beta"), body)?;
        self.check_own(body)
    }

    /// Check 11, the reasoning rule, and that CL's own tool calls come back whole.
    fn check_own(&self, body: &Value) -> Result<(), Refusal> {
        let mut prefix = String::new();
        for (holder, block) in blocks(body).filter(|(h, _)| ["tools", "system"].contains(h)) {
            put(&mut prefix, holder, block);
        }
        let mut before: Option<&str> = None;
        for (at, message) in list(body, "messages").iter().enumerate() {
            let role = message["role"].as_str().expect("a role");
            for (number, block) in list(message, "content").iter().enumerate() {
                let Some(seal) = seal(block) else {
                    let known = block["id"].as_str().and_then(|id| self.calls.get(id));
                    if let Some(known) = known {
                        assert_eq!(&bare(block), known, "a call of Claude's came back changed");
                    }
                    put(&mut prefix, role, block);
                    continue;
                };
                let refused = |why: &str| {
                    Err(bad(format!(
                        "messages.{at}.content.{number}: Invalid `signature` in `thinking` block. {why}"
                    )))
                };
                match self.signed.get(seal) {
                    None if self.is_trusting => {}
                    Some(signed) if signed.block == bare(block) => {
                        let is_next = before.is_none() || signed.before.as_deref() == before;
                        if signed.prefix != prefix || !is_next {
                            return refused("The block is bound to a different conversation.");
                        }
                    }
                    _ => return refused(""),
                }
                before = Some(seal);
            }
        }
        Ok(())
    }

    /// Signs what this answer issues.
    fn issue(&mut self, body: &Value, issued: &[Value]) {
        let mut prefix = String::new();
        let mut before = None;
        for (holder, block) in blocks(body) {
            match seal(block) {
                Some(seal) => before = Some(seal.to_owned()),
                None => put(&mut prefix, holder, block),
            }
        }
        for block in issued {
            if let Some(seal) = seal(block) {
                let signed = Signed {
                    block: block.clone(),
                    before: before.replace(seal.to_owned()),
                    prefix: prefix.clone(),
                };
                self.signed.insert(seal.to_owned(), signed);
                continue;
            }
            if let (Some("tool_use"), Some(id)) = (block["type"].as_str(), block["id"].as_str()) {
                self.calls.insert(id.to_owned(), block.clone());
            }
            if block["text"] != "" {
                put(&mut prefix, "assistant", block);
            }
        }
    }

    /// The blocks read from the cache and the marks written to it; a lookup goes back 20 blocks from a mark (F11).
    fn keep(&mut self, body: &Value) -> (usize, usize) {
        let mut prefix = String::new();
        let mut prefixes = Vec::new();
        let mut marks = Vec::new();
        for (at, (holder, block)) in blocks(body).enumerate() {
            put(&mut prefix, holder, block);
            prefixes.push(prefix.clone());
            if block.get("cache_control").is_some() {
                marks.push(at);
            }
        }
        let known = |at: &usize| self.cached.contains(&prefixes[*at]);
        let hits = marks.iter().filter_map(|mark| {
            let mut near = (mark.saturating_sub(20)..=*mark).rev();
            near.find(known)
        });
        let read = hits.max().map_or(0, |at| at + 1);
        let written = marks.iter().filter(|mark| !known(mark)).count();
        for mark in marks {
            self.cached.insert(prefixes[mark].clone());
        }
        (read, written)
    }
}

/// The stand-in; clones share everything.
#[derive(Clone)]
pub struct Cl {
    state: Arc<Mutex<State>>,
    start: tokio::time::Instant,
}

impl Cl {
    pub fn new(key: &str, script: impl IntoIterator<Item = Reply>) -> Self {
        let state = State {
            key: key.to_owned(),
            script: script.into_iter().collect(),
            ..State::default()
        };
        Self {
            state: Arc::new(Mutex::new(state)),
            start: tokio::time::Instant::now(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn push(&self, reply: Reply) {
        self.lock().script.push_back(reply);
    }

    /// Takes reasoning it didn't issue, for histories written by hand.
    pub fn trust(&self) {
        self.lock().is_trusting = true;
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.lock().seen.clone()
    }

    pub fn refused(&self) -> Vec<String> {
        self.lock().refused.clone()
    }

    /// How many scripted answers nobody asked for.
    pub fn left(&self) -> usize {
        self.lock().script.len()
    }

    /// Requests and bodies svapna still holds.
    pub fn open(&self) -> usize {
        self.lock().open
    }
}

/// One held connection.
struct Open(Arc<Mutex<State>>);

impl Drop for Open {
    fn drop(&mut self) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.open = state.open.saturating_sub(1);
    }
}

impl Transport for Cl {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        if let Err(error) = request.check() {
            return Box::pin(std::future::ready(Err(error)));
        }
        let mut state = self.lock();
        let mut reply = state.receive(&request, self.start.elapsed());
        state.open += 1;
        drop(state);
        let open = Open(Arc::clone(&self.state));
        Box::pin(async move {
            while let Reply::After(seconds, next) = reply {
                tokio::time::sleep(Duration::from_secs(seconds)).await;
                reply = *next;
            }
            match reply {
                Reply::Silent => {
                    let _open = open;
                    std::future::pending().await
                }
                Reply::NoConnection | Reply::After(..) => Err(TransportError::Connect),
                Reply::Http {
                    status,
                    headers,
                    body,
                    ..
                } => Ok(HttpResponse {
                    status,
                    headers,
                    body: Box::new(Body {
                        steps: body.into(),
                        _open: open,
                    }),
                }),
            }
        })
    }
}

struct Body {
    steps: VecDeque<Step>,
    _open: Open,
}

impl ResponseBody for Body {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            loop {
                match self.steps.pop_front() {
                    None => return Ok(None),
                    Some(Step::Bytes(bytes)) => return Ok(Some(bytes)),
                    Some(Step::Wait(seconds)) => {
                        tokio::time::sleep(Duration::from_secs(seconds)).await;
                    }
                    Some(Step::Fail) => return Err(TransportError::Io),
                    Some(Step::Stall) => std::future::pending().await,
                }
            }
        })
    }
}
