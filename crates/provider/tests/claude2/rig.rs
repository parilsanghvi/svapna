//! Claude's client over CL, a chat as the agent keeps one, and what every case checks at its end.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::Secret;
use svapna_provider::{
    CacheUse, Call, CallOptions, CallRequest, ClaudeParts, ClaudeProvider, Event, Jitter, KeyEntry,
    KeyStore as _, MemoryKeyStore, Message, Part, Provider as _, ProviderError, RetryPolicy, Role,
    Secrets, TokioClock, ToolDeclaration, ToolOutcome, Transport, Usage,
};

use crate::cl::{Cl, OPUS, Reply, seal};
use crate::p13::{ScriptJitter, looked, pass};

/// A key of Claude's shape, made at run time so that no source holds one.
pub fn claude_key() -> String {
    let random = uuid::Uuid::now_v7().simple().to_string();
    let tail: String = random.chars().rev().cycle().take(40).collect();
    format!("{}{}{tail}", "sk-ant", "-api03-")
}

pub fn entry() -> KeyEntry {
    KeyEntry::new("svapna", "claude-0123456789ab")
}

/// The client under test with its parts.
pub struct R {
    pub provider: ClaudeProvider,
    pub cl: Cl,
    pub keys: MemoryKeyStore,
    pub key: String,
    pub secrets: Secrets,
    pub jitter: Arc<ScriptJitter>,
}

impl R {
    /// With a stored key and half of each back-off window.
    pub fn new(script: impl IntoIterator<Item = Reply>) -> Self {
        let key = claude_key();
        let cl = Cl::new(&key, script);
        let r = Self::over(Arc::new(cl.clone()), cl, key);
        let key = Secret::new(r.key.clone());
        r.keys.set(&entry(), &key).expect("store the key");
        r
    }

    pub fn over(transport: Arc<dyn Transport>, cl: Cl, key: String) -> Self {
        let keys = MemoryKeyStore::new();
        let secrets = Secrets::default();
        let jitter = Arc::new(ScriptJitter::new(0.5));
        let parts = ClaudeParts {
            transport,
            keys: Arc::new(keys.clone()),
            entry: entry(),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::clone(&jitter) as Arc<dyn Jitter>,
        };
        Self {
            provider: ClaudeProvider::new(parts, secrets.clone()),
            cl,
            keys,
            key,
            secrets,
            jitter,
        }
    }

    /// Runs one call to its end.
    pub async fn run(&self, request: CallRequest) -> (Vec<Event>, Usage) {
        let call = self.provider.call(request, pass());
        let events = call.events.collect().await;
        grammar(&events);
        self.check();
        (events, call.usage.get())
    }

    pub async fn run_simple(&self) -> (Vec<Event>, Usage) {
        self.run(simple()).await
    }

    pub async fn count(&self, request: CallRequest) -> Result<u64, ProviderError> {
        let counted = self.provider.count(request, &looked()).await;
        self.check();
        counted
    }

    /// ACCEPTED, and the key only in its header.
    pub fn check(&self) {
        let refused = self.cl.refused();
        assert!(refused.is_empty(), "Claude refused: {refused:?}");
        for seen in self.cl.seen() {
            assert!(!seen.text().contains(&self.key), "a body holds the key");
            for (name, value) in &seen.headers {
                let is_keys = name == "x-api-key";
                assert_eq!(value.contains(&self.key), is_keys, "{name}");
            }
        }
    }

    /// The seconds between the requests.
    pub fn gaps(&self) -> Vec<f64> {
        let seen = self.cl.seen();
        let gap = |two: &[crate::cl::Seen]| two[1].at.saturating_sub(two[0].at).as_secs_f64();
        seen.windows(2).map(gap).collect()
    }
}

/// Everything that comes until a second passes without an event.
pub async fn until_quiet(call: &mut Call) -> Vec<Event> {
    let mut events = Vec::new();
    while let Ok(Some(event)) =
        tokio::time::timeout(Duration::from_secs(1), call.events.next()).await
    {
        events.push(event);
    }
    events
}

/// The order of events: text parts are opened and closed once, a note follows its part, one end.
pub fn grammar(events: &[Event]) {
    let is_end = |event: &&Event| matches!(event, Event::Finished { .. } | Event::Error(_));
    assert_eq!(events.iter().filter(is_end).count(), 1, "{events:?}");
    assert!(events.last().as_ref().is_some_and(is_end), "{events:?}");
    let usages = events.iter().filter(|e| matches!(e, Event::Usage(_)));
    let is_before_end = matches!(events.iter().rev().nth(1), Some(Event::Usage(_)));
    assert!(usages.count() == usize::from(is_before_end), "{events:?}");
    let (mut open, mut closed) = (BTreeSet::new(), BTreeSet::new());
    for event in events {
        match event {
            Event::Retrying { .. } => {
                assert!(open.is_empty() && closed.is_empty(), "{events:?}");
            }
            Event::TextDelta { part_index, text } => {
                assert!(!closed.contains(part_index) && !text.is_empty());
                open.insert(*part_index);
            }
            Event::PartEnd { part_index, .. } => {
                open.remove(part_index);
                assert!(closed.insert(*part_index), "{events:?}");
            }
            Event::ToolCall { part_index, .. } => {
                assert!(!open.contains(part_index) && closed.insert(*part_index));
            }
            Event::Note { part_index, .. } => {
                assert!(closed.contains(part_index), "{events:?}");
            }
            Event::Usage(_) | Event::Finished { .. } | Event::Error(_) => {}
        }
    }
    assert!(open.is_empty(), "a text was never closed: {events:?}");
    if matches!(events.last(), Some(Event::Finished { .. })) {
        assert!(closed.iter().copied().eq(0..closed.len()), "{events:?}");
    }
}

/// The message the events describe, by part number, as the agent stores it.
pub fn stored(events: &[Event]) -> Message {
    let empty = || Part::Text {
        text: String::new(),
        provider: None,
    };
    let mut parts: BTreeMap<usize, Part> = BTreeMap::new();
    for event in events {
        match event {
            Event::TextDelta { part_index, text } => {
                let part = parts.entry(*part_index).or_insert_with(empty);
                if let Part::Text { text: all, .. } = part {
                    all.push_str(text);
                }
            }
            Event::PartEnd {
                part_index,
                provider,
            } => {
                let part = parts.entry(*part_index).or_insert_with(empty);
                if let Part::Text { provider: own, .. } = part {
                    own.clone_from(provider);
                }
            }
            Event::ToolCall {
                part_index,
                call_id,
                name,
                args,
                provider,
            } => {
                let call = Part::ToolCall {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                    provider: provider.clone(),
                };
                parts.insert(*part_index, call);
            }
            _ => {}
        }
    }
    of(Role::Model, parts.into_values().collect())
}

/// The ids svapna gave the tool calls of these events.
pub fn call_ids(events: &[Event]) -> Vec<String> {
    let ids = events.iter().filter_map(|event| match event {
        Event::ToolCall { call_id, .. } => Some(call_id.clone()),
        _ => None,
    });
    ids.collect()
}

pub fn notes(events: &[Event]) -> Vec<(usize, String)> {
    let notes = events.iter().filter_map(|event| match event {
        Event::Note { part_index, text } => Some((*part_index, text.clone())),
        _ => None,
    });
    notes.collect()
}

pub fn of(role: Role, parts: Vec<Part>) -> Message {
    Message { role, parts }
}

pub fn words(text: &str) -> Part {
    Part::Text {
        text: text.to_owned(),
        provider: None,
    }
}

/// A reasoning block of Claude's as svapna stores it.
pub fn reasoning(block: &Value) -> Part {
    assert!(seal(block).is_some(), "{block}");
    Part::Text {
        text: String::new(),
        provider: Some(json!({ "claude": block })),
    }
}

pub fn user(text: &str) -> Message {
    of(Role::User, vec![words(text)])
}

pub fn model(parts: Vec<Part>) -> Message {
    of(Role::Model, parts)
}

/// A call that no provider left anything beside.
pub fn asked(id: &str) -> Part {
    let args = json!({ "path": "a.txt" });
    Part::ToolCall {
        call_id: id.to_owned(),
        name: "read_file".to_owned(),
        args: args.as_object().expect("an object").clone(),
        provider: None,
    }
}

pub fn result(id: &str, outcome: ToolOutcome) -> Message {
    let part = Part::ToolResult {
        call_id: id.to_owned(),
        name: "read_file".to_owned(),
        outcome,
        provider: None,
    };
    of(Role::Tool, vec![part])
}

pub fn ok(output: impl Into<Value>) -> ToolOutcome {
    ToolOutcome::Ok {
        output: output.into(),
    }
}

pub fn failed(message: &str) -> ToolOutcome {
    ToolOutcome::Error {
        message: message.to_owned(),
    }
}

pub fn tools() -> Vec<ToolDeclaration> {
    let tool = |name: &str, field: &str| {
        let mut parameters = json!({ "type": "object", "properties": {}, "required": [field] });
        parameters["properties"][field] = json!({ "type": "string" });
        ToolDeclaration {
            name: name.to_owned(),
            description: format!("What {name} does."),
            parameters,
        }
    };
    vec![tool("run_shell", "command"), tool("read_file", "path")]
}

/// A request to Opus without tools.
pub fn request(messages: Vec<Message>) -> CallRequest {
    CallRequest {
        model: OPUS.to_owned(),
        system: "You are svapna.".to_owned(),
        messages,
        tools: Vec::new(),
        retry: RetryPolicy::Standard,
        deadline: None,
        thinking_level: None,
        no_tool_calls: false,
        options: CallOptions::default(),
    }
}

pub fn simple() -> CallRequest {
    request(vec![user("Say hello.")])
}

/// The same, asking for notes.
pub fn with_notes() -> CallRequest {
    let mut asking = simple();
    asking.options.notes = true;
    asking
}

/// A chat whose request always is the next one the agent would send.
pub struct Chat {
    pub request: CallRequest,
    pub previous: usize,
    pub current: usize,
}

impl Chat {
    pub fn new() -> Self {
        let mut request = request(Vec::new());
        request.tools = tools();
        Self {
            request,
            previous: 0,
            current: 0,
        }
    }

    /// The first message of a new task.
    pub fn say(&mut self, text: &str) {
        self.previous = self.current;
        self.current = self.request.messages.len();
        self.request.options.reasoning_from = self.current;
        self.request.options.cache = CacheUse::Conversation {
            previous_task: self.previous,
            current_task: self.current,
        };
        self.add(user(text));
    }

    /// Any other message of the running task.
    pub fn add(&mut self, message: Message) {
        self.request.messages.push(message);
    }

    pub fn keep(&mut self, events: &[Event]) {
        let message = stored(events);
        if !message.parts.is_empty() {
            self.add(message);
        }
    }

    /// Sends the next request and stores what comes.
    pub async fn turn(&mut self, r: &R) -> Vec<Event> {
        let (events, _) = r.run(self.request.clone()).await;
        self.keep(&events);
        events
    }

    /// The same, and a result for every call.
    pub async fn step(&mut self, r: &R, output: &str) -> Vec<Event> {
        let events = self.turn(r).await;
        for id in call_ids(&events) {
            self.add(result(&id, ok(output)));
        }
        events
    }
}

/// A block in a few words.
pub fn label(block: &Value) -> String {
    if let Some(seal) = seal(block) {
        return format!("reasoning {seal}");
    }
    let field = |name: &str| block[name].as_str().unwrap_or("?").to_owned();
    match block["type"].as_str() {
        Some("text") => format!("text {}", field("text")),
        Some("tool_use") => format!("call {}", field("id")),
        Some("tool_result") => format!("result {}", field("tool_use_id")),
        _ => format!("tool {}", field("name")),
    }
}

/// The messages of a body, each as its role and its blocks in a few words.
pub fn shape(body: &Value) -> Vec<(String, Vec<String>)> {
    let messages = body["messages"].as_array().expect("messages").iter();
    let messages = messages.map(|message| {
        let blocks = message["content"].as_array().expect("blocks").iter();
        let role = message["role"].as_str().expect("a role").to_owned();
        (role, blocks.map(label).collect())
    });
    messages.collect()
}

pub type Shape<'a> = &'a [(&'a str, &'a [&'a str])];

/// A shape written by hand.
pub fn shaped(messages: Shape) -> Vec<(String, Vec<String>)> {
    let messages = messages.iter().map(|(role, blocks)| {
        let blocks = blocks.iter().map(|block| (*block).to_owned());
        ((*role).to_owned(), blocks.collect())
    });
    messages.collect()
}
