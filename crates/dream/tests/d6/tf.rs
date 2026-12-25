//! TF: the scripted transport under the real provider, its log, and TRUE, the cost worked out from that log and B4 alone.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{
    BodyStep, FakeExchange, FakeResponse, FakeTransport, Fixture, HttpRequest, HttpResponse,
    Transport, TransportError,
};

use crate::rig::{Order, Wall};

/// One scripted answer to a `generateContent` request.
#[derive(Debug, Clone)]
pub enum A {
    /// A good answer with this input and output reported.
    Ok(u64, u64),
    /// The same, naming the tier that served it, with the tier header saying `flex` or missing.
    Named(u64, u64, Option<&'static str>, bool),
    /// A whole answer the step can't use.
    Useless(u64, u64),
    /// Stopped at its output limit.
    Limit(u64, u64),
    /// A whole answer without its usage.
    NoUsage,
    /// The answer was blocked.
    Blocked(u64),
    /// The stream ends in the middle, after a usage with this input and output.
    Cut(u64, u64),
    /// 503, no flex left.
    Full,
    /// 429 without a quota, the same.
    Full429,
    /// Any other error status, from a fixture of the provider's tests.
    Status(&'static str),
    /// 500, or 503 at the standard tier, with the server's delay if one is given.
    Fails(u16, Option<&'static str>),
    /// 429 for a per-minute quota with this delay.
    Minute(&'static str),
    /// No connection.
    Offline,
    /// Nothing ever comes.
    Never,
    /// The answer after a wait.
    After(Duration, Box<A>),
}

pub const BAD: A = A::Status("synthetic-400-invalid-argument");
pub const BAD_KEY: A = A::Status("synthetic-400-api-key-invalid");
pub const NO_MODEL: A = A::Status("synthetic-404");
pub const DAY: A = A::Status("synthetic-429-per-day");

/// The text of a good answer.
pub const ANSWER: &str = "DREAM-TEXT answer";

/// The provider's own recorded shapes.
pub fn fixture(name: &str) -> Fixture {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../provider/tests/fixtures");
    Fixture::load(&dir.join(format!("{name}.json"))).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn raw(status: u16, headers: Vec<(String, String)>, body: String) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers,
        body: vec![BodyStep::Chunk(body.into_bytes())],
    })
}

fn with_delay(status: u16, mut body: Value, delay: &str) -> FakeExchange {
    let info = json!({
        "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": delay
    });
    let details = body["error"]["details"].as_array_mut();
    let mut details = details.map_or_else(Vec::new, std::mem::take);
    details.retain(|detail| detail["@type"] != info["@type"]);
    details.push(info);
    body["error"]["details"] = Value::Array(details);
    raw(status, Vec::new(), body.to_string())
}

fn stream(
    text: &str,
    finish: Option<&str>,
    usage: Option<(u64, u64)>,
    tier: Option<&str>,
) -> String {
    let mut candidate =
        json!({ "content": { "parts": [{ "text": text }], "role": "model" }, "index": 0 });
    if let Some(finish) = finish {
        candidate["finishReason"] = json!(finish);
    }
    let mut chunk = json!({ "candidates": [candidate] });
    if let Some((input, output)) = usage {
        let thoughts = output / 2;
        chunk["usageMetadata"] = json!({
            "promptTokenCount": input,
            "cachedContentTokenCount": input / 3,
            "candidatesTokenCount": output - thoughts,
            "thoughtsTokenCount": thoughts,
            "totalTokenCount": input.saturating_add(output),
        });
        if let Some(tier) = tier {
            chunk["usageMetadata"]["serviceTier"] = json!(tier);
        }
    }
    format!("data: {chunk}\r\n\r\n")
}

impl A {
    /// The HTTP exchange; an answer names the tier that was asked for.
    fn exchange(&self, tier: &str) -> FakeExchange {
        let whole = |text, finish, usage| {
            raw(
                200,
                Vec::new(),
                stream(text, Some(finish), usage, Some(tier)),
            )
        };
        match self {
            Self::Ok(input, output) => whole(ANSWER, "STOP", Some((*input, *output))),
            Self::Named(input, output, tier, header) => {
                let headers = header
                    .then(|| ("X-Gemini-Service-Tier".to_owned(), "flex".to_owned()))
                    .into_iter();
                let body = stream(ANSWER, Some("STOP"), Some((*input, *output)), *tier);
                raw(200, headers.collect(), body)
            }
            Self::Useless(input, output) => whole("USELESS", "STOP", Some((*input, *output))),
            Self::Limit(input, output) => whole(ANSWER, "MAX_TOKENS", Some((*input, *output))),
            Self::NoUsage => whole(ANSWER, "STOP", None),
            Self::Blocked(input) => whole("", "SAFETY", Some((*input, 0))),
            Self::Cut(input, output) => {
                let body = stream(ANSWER, None, Some((*input, *output)), None);
                raw(200, Vec::new(), body)
            }
            Self::Full => (&fixture("synthetic-503")).into(),
            Self::Full429 => (&fixture("synthetic-429-unclassifiable")).into(),
            Self::Status(name) => (&fixture(name)).into(),
            Self::Fails(status, delay) => {
                let body = json!({ "error": { "code": status, "message": "An internal error." } });
                match delay {
                    Some(delay) => with_delay(*status, body, delay),
                    None => raw(*status, Vec::new(), body.to_string()),
                }
            }
            Self::Minute(delay) => {
                let body = fixture("synthetic-429-per-minute").body();
                with_delay(429, serde_json::from_str(&body).expect("json"), delay)
            }
            Self::Offline => FakeExchange::ConnectError,
            Self::Never => FakeExchange::Stall,
            Self::After(wait, answer) => {
                FakeExchange::After(*wait, Box::new(answer.exchange(tier)))
            }
        }
    }

    /// B4: what a request that reserved this much costs.
    fn cost(&self, reserved: u64) -> u64 {
        match self {
            Self::Ok(input, output)
            | Self::Named(input, output, ..)
            | Self::Useless(input, output)
            | Self::Limit(input, output) => input.saturating_add(*output),
            Self::Blocked(input) => *input,
            Self::Cut(input, output) => reserved.max(input.saturating_add(*output)),
            Self::NoUsage | Self::Never => reserved,
            Self::Full
            | Self::Full429
            | Self::Status(_)
            | Self::Fails(..)
            | Self::Minute(_)
            | Self::Offline => 0,
            Self::After(_, answer) => answer.cost(reserved),
        }
    }
}

/// One scripted answer to a `countTokens` request.
#[derive(Debug, Clone, Copy)]
pub enum N {
    /// What the question says of itself.
    True,
    /// This many.
    Is(u64),
    /// This HTTP status.
    Status(u16),
    /// The question's own number after a wait in seconds.
    Late(u64),
    /// Nothing ever comes.
    Never,
}

/// One HTTP request as TF saw it.
#[derive(Debug, Clone)]
pub struct Seen {
    /// Since the rig's start.
    pub at: Duration,
    /// The day its night began on.
    pub night: String,
    pub count: bool,
    pub model: String,
    pub flex: bool,
    pub limit: u64,
    pub key: String,
    pub reading: bool,
    pub body: Vec<u8>,
    /// What B2 sets aside for it: the count TF gave, or a third of the body's bytes, and the limit.
    pub reserved: u64,
    /// What B4 says it cost.
    pub cost: u64,
}

type Act = Box<dyn FnOnce() + Send>;
type Wild = Box<dyn FnMut(&Seen) -> A + Send>;
type WildCount = Box<dyn FnMut() -> N + Send>;

#[derive(Default)]
struct State {
    answers: VecDeque<A>,
    counts: VecDeque<N>,
    wild: Option<Wild>,
    wild_count: Option<WildCount>,
    counted: Option<u64>,
    seen: Vec<Seen>,
    at_request: Option<Act>,
    at_count: Option<Act>,
}

/// The transport; clones share it.
#[derive(Clone)]
pub struct Tf {
    fake: FakeTransport,
    state: Arc<Mutex<State>>,
    wall: Arc<Wall>,
    order: Order,
}

fn word(text: &str, name: &str) -> Option<String> {
    let after = text.split_once(name)?.1;
    let end = after.find([' ', '"', '\\']).unwrap_or(after.len());
    Some(after[..end].to_owned())
}

impl Tf {
    pub fn new(wall: Arc<Wall>, order: Order) -> Self {
        Self {
            fake: FakeTransport::new(),
            state: Arc::default(),
            wall,
            order,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn answer(&self, answers: impl IntoIterator<Item = A>) {
        self.state().answers.extend(answers);
    }

    pub fn count(&self, counts: impl IntoIterator<Item = N>) {
        self.state().counts.extend(counts);
    }

    /// Answers each request the script has nothing for.
    pub fn wild(&self, answer: impl FnMut(&Seen) -> A + Send + 'static) {
        self.state().wild = Some(Box::new(answer));
    }

    /// The same for counts.
    pub fn wild_count(&self, count: impl FnMut() -> N + Send + 'static) {
        self.state().wild_count = Some(Box::new(count));
    }

    /// Forgets the script and what is due at the next request, but not the log.
    pub fn drop_script(&self) {
        let mut state = self.state();
        state.answers.clear();
        state.counts.clear();
        (state.at_request, state.at_count) = (None, None);
    }

    /// Forgets the log.
    pub fn drop_log(&self) {
        self.state().seen.clear();
    }

    /// Runs `act` when the next request arrives, before it is answered.
    pub fn at_request(&self, act: impl FnOnce() + Send + 'static) {
        self.state().at_request = Some(Box::new(act));
    }

    /// The same for the next count.
    pub fn at_count(&self, act: impl FnOnce() + Send + 'static) {
        self.state().at_count = Some(Box::new(act));
    }

    /// Everything seen, counts too.
    pub fn all(&self) -> Vec<Seen> {
        self.state().seen.clone()
    }

    pub fn requests(&self) -> Vec<Seen> {
        let mut all = self.all();
        all.retain(|seen| !seen.count);
        all
    }

    pub fn counts(&self) -> usize {
        self.all().iter().filter(|seen| seen.count).count()
    }

    /// Each request's key and `flex` or `standard`.
    pub fn asked(&self) -> Vec<String> {
        let tier = |seen: &Seen| if seen.flex { "flex" } else { "standard" };
        let all = self.requests();
        all.iter()
            .map(|seen| format!("{} {}", seen.key, tier(seen)))
            .collect()
    }

    /// Whole seconds between each request and the one before it.
    pub fn gaps(&self) -> Vec<u64> {
        let all = self.requests();
        all.windows(2)
            .map(|pair| {
                (pair[1].at + Duration::from_millis(1))
                    .saturating_sub(pair[0].at)
                    .as_secs()
            })
            .collect()
    }

    /// TRUE of one night: its reading, and everything.
    pub fn cost(&self, night: &str) -> (u64, u64) {
        let all = self.requests();
        let tonight = all.iter().filter(|seen| seen.night == night);
        tonight.fold((0, 0), |(reading, all), seen| {
            let part = if seen.reading { seen.cost } else { 0 };
            (reading + part, all + seen.cost)
        })
    }

    /// Fails when an answer or a count was left over, or a request is still held.
    pub fn assert_done(&self) {
        let state = self.state();
        assert!(state.answers.is_empty(), "left over: {:?}", state.answers);
        assert!(state.counts.is_empty(), "left over: {:?}", state.counts);
        assert_eq!(self.fake.in_flight(), 0, "a request is still held");
    }

    fn see(&self, request: &HttpRequest) -> (Seen, FakeExchange) {
        let count = request.path.contains(":countTokens");
        let model = request.path.split_once("/models/").map_or("", |cut| cut.1);
        let model = model.split(':').next().unwrap_or_default().to_owned();
        let json: Value = serde_json::from_slice(&request.body).expect("a JSON body");
        let text = json.to_string();
        let own = || -> u64 {
            let tokens = word(&text, "tokens=").expect("a question of the rig");
            tokens.parse().expect("a number")
        };
        let limit = json["generationConfig"]["maxOutputTokens"].as_u64();
        let mut seen = Seen {
            at: self.wall.elapsed(),
            night: self.wall.night(),
            count,
            model,
            flex: json["serviceTier"] == json!("flex"),
            limit: limit.unwrap_or(0),
            key: word(&text, "key=").expect("a question of the rig"),
            reading: text.contains("phase=read"),
            body: request.body.clone(),
            reserved: 0,
            cost: 0,
        };
        let mut state = self.state();
        if count {
            let answer = match (state.counts.pop_front(), &mut state.wild_count) {
                (Some(answer), _) => answer,
                (None, Some(wild)) => wild(),
                (None, None) => N::True,
            };
            let told = |tokens: u64| {
                let body = json!({ "totalTokens": tokens }).to_string();
                raw(200, Vec::new(), body)
            };
            let (number, exchange) = match answer {
                N::True => (Some(own()), told(own())),
                N::Is(tokens) => (Some(tokens), told(tokens)),
                N::Late(seconds) => {
                    let wait = Duration::from_secs(seconds);
                    let late = FakeExchange::After(wait, Box::new(told(own())));
                    (Some(own()), late)
                }
                N::Status(status) => (None, raw(status, Vec::new(), "{}".to_owned())),
                N::Never => (None, FakeExchange::Stall),
            };
            state.counted = number;
            return (seen, exchange);
        }
        let third = u64::try_from(request.body.len().div_ceil(3)).expect("small");
        let input = state.counted.take().unwrap_or(third);
        seen.reserved = input + seen.limit;
        let answer = match state.answers.pop_front() {
            Some(answer) => answer,
            None => match &mut state.wild {
                Some(wild) => wild(&seen),
                None => panic!("a request nobody expected: {seen:?}"),
            },
        };
        seen.cost = answer.cost(seen.reserved);
        let tier = if seen.flex { "flex" } else { "standard" };
        (seen, answer.exchange(tier))
    }
}

impl Transport for Tf {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        assert_eq!(self.fake.in_flight(), 0, "two requests at once (C2)");
        let (seen, exchange) = self.see(&request);
        let tier = if seen.flex { "flex" } else { "standard" };
        self.order.add(if seen.count {
            "count".to_owned()
        } else {
            format!("request {tier}")
        });
        let act = {
            let mut state = self.state();
            let act = if seen.count {
                state.at_count.take()
            } else {
                state.at_request.take()
            };
            state.seen.push(seen);
            act
        };
        if let Some(act) = act {
            act();
        }
        self.fake.push(exchange);
        self.fake.send(request)
    }
}
