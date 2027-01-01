//! The way to the models: out of the recording, or the real one within a limit; every request passes here (V2.5 D11 RU1, RU2).

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_provider::ResponseBody;
use svapna_provider::clock::BoxFuture;

use crate::recording::{Answer, Call, Used};
use crate::report::{End, grouped};
use crate::set::hex;

/// What the flex tier adds to a body, the one thing that isn't compared.
const FLEX: &str = r#","serviceTier":"flex""#;

/// Why a count doesn't fit; the question it was made for says more.
const OTHER_COUNT: &str = "counts another request than the recorded one";

/// Tokens in and out, for each model and tier.
pub type Spent = BTreeMap<(String, &'static str), [u64; 2]>;

/// Says what a request is for, for the reader of a report.
pub type Label = Arc<dyn Fn(&Call) -> String + Send + Sync>;

/// Dollars for a million tokens in and out; none for a model whose price nobody knows.
pub type Price = fn(&str) -> Option<(f64, f64)>;

/// The most that all calls together may take.
#[derive(Clone, Copy)]
pub enum Limit {
    /// This many tokens.
    Tokens(u64),
    /// This many cents, by what each model costs.
    Cents(u64, Price),
}

impl Limit {
    /// What a call takes of it: tokens, or millionths of a dollar.
    fn take(self, model: &str, used: Used) -> u64 {
        match self {
            Self::Tokens(_) => used.all(),
            Self::Cents(_, price) => micros(price, model, used),
        }
    }

    const fn whole(self) -> u64 {
        match self {
            Self::Tokens(most) => most,
            Self::Cents(cents, _) => cents.saturating_mul(CENT),
        }
    }

    fn said(self, used: u64) -> String {
        let dollars = |micros: u64| {
            let cents = micros.div_ceil(CENT);
            format!("${}.{:02}", cents / 100, cents % 100)
        };
        match self {
            Self::Tokens(most) => format!("{} of {} tokens", grouped(used), grouped(most)),
            Self::Cents(..) => format!("{} of {}", dollars(used), dollars(self.whole())),
        }
    }
}

/// A cent in millionths of a dollar.
const CENT: u64 = 10_000;

/// Millionths of a dollar, rounded up; more than any limit for a model without a price.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "a price is above 0, and a call is far below what a float holds"
)]
fn micros(price: Price, model: &str, used: Used) -> u64 {
    let Some((input, output)) = price(model) else {
        return u64::MAX;
    };
    (used.input as f64 * input + used.output as f64 * output).ceil() as u64
}

/// Where answers come from.
enum Source {
    /// The calls that were recorded, from the next one on, and how many were used.
    Recorded(VecDeque<Call>, usize),
    /// A real way, within this limit.
    Live {
        inner: Arc<dyn Transport>,
        most: Limit,
    },
}

struct State {
    source: Source,
    look: String,
    night: u8,
    calls: Vec<Call>,
    /// The last count and what was counted.
    counted: Option<(String, u64)>,
    used: u64,
    /// What is taken of the limit, in its own measure.
    taken: u64,
    spent: Spent,
    /// A recorded count was of another request, which the next question shows better.
    doubt: Option<String>,
    /// What requests in flight have set aside of the limit.
    aside: u64,
    /// Why nothing more is sent.
    halted: Option<End>,
}

/// One look's way to the models; the live ones share what they spend.
#[derive(Clone)]
pub struct Wire {
    state: Arc<Mutex<State>>,
    label: Label,
    /// Words that no request may hold, since they would tell a model that it is tested.
    marks: Arc<Vec<String>>,
}

fn plain(body: &[u8]) -> String {
    let body = String::from_utf8_lossy(body);
    body.replacen(FLEX, "", 1)
}

fn hash(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// The model in an address.
pub fn model_of(path: &str) -> &str {
    let after = path.split_once("/models/").map_or(path, |(_, after)| after);
    after.split_once(':').map_or(after, |(model, _)| model)
}

/// A body that is there at once.
struct Whole(Option<Vec<u8>>);

impl ResponseBody for Whole {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        let chunk = self.0.take();
        Box::pin(async move { Ok(chunk) })
    }
}

/// An answer with this status and text.
pub fn respond(status: u16, body: String) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: Box::new(Whole(Some(body.into_bytes()))),
    }
}

/// An answer as the provider sends it, in one piece.
pub fn stream(answer: &Answer) -> String {
    let Answer { text, finish, used } = answer;
    let chunk = json!({
        "candidates": [{
            "content": { "parts": [{ "text": text }], "role": "model" },
            "finishReason": finish, "index": 0,
        }],
        "usageMetadata": {
            "promptTokenCount": used.input, "candidatesTokenCount": used.output,
            "totalTokenCount": used.all(),
        },
    });
    format!("data: {chunk}\r\n\r\n")
}

/// A way on which flex isn't offered, so that svapna asks at the standard price and a run doesn't wait for flex (D11-B20).
pub struct NoFlex<T>(pub T);

impl<T: Transport> Transport for NoFlex<T> {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        if String::from_utf8_lossy(&request.body).contains(FLEX) {
            let refusal = json!({ "error": {
                "code": 400, "status": "INVALID_ARGUMENT", "message": "flex isn't offered here",
            } });
            return Box::pin(async move { Ok(respond(400, refusal.to_string())) });
        }
        self.0.send(request)
    }
}

/// The whole answer in what a provider streamed; none when it was cut.
pub fn whole(streamed: &[u8]) -> Option<Answer> {
    let (mut text, mut finish, mut used) = (String::new(), None, None);
    for line in String::from_utf8_lossy(streamed).lines() {
        let Some(chunk) = line.strip_prefix("data:") else {
            continue;
        };
        let chunk: Value = serde_json::from_str(chunk.trim()).ok()?;
        let candidate = &chunk["candidates"][0];
        for part in candidate["content"]["parts"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if part["thought"] != true {
                text.push_str(part["text"].as_str().unwrap_or_default());
            }
        }
        if let Some(word) = candidate["finishReason"].as_str() {
            finish = Some(word.to_owned());
        }
        let count = |name: &str| chunk["usageMetadata"][name].as_u64();
        if let (Some(input), Some(all)) = (count("promptTokenCount"), count("totalTokenCount")) {
            let output = all.saturating_sub(input);
            used = Some(Used { input, output });
        }
    }
    Some(Answer {
        text,
        finish: finish?,
        used: used?,
    })
}

impl Wire {
    fn of(source: Source, label: Label, marks: Vec<String>) -> Self {
        let state = State {
            source,
            look: String::new(),
            night: 0,
            calls: Vec::new(),
            counted: None,
            used: 0,
            taken: 0,
            spent: Spent::new(),
            doubt: None,
            aside: 0,
            halted: None,
        };
        Self {
            state: Arc::new(Mutex::new(state)),
            label,
            marks: Arc::new(marks),
        }
    }

    /// Answers out of these calls alone, each asked for in its turn.
    pub fn recorded(calls: Vec<Call>, label: Label, marks: Vec<String>) -> Self {
        Self::of(Source::Recorded(calls.into(), 0), label, marks)
    }

    /// Asks `inner`, and sends nothing that could go over `most`.
    pub fn live(inner: Arc<dyn Transport>, most: Limit, label: Label, marks: Vec<String>) -> Self {
        Self::of(Source::Live { inner, most }, label, marks)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// From here on the requests belong to this look; gives where they belonged before.
    pub fn begin(&self, look: &str) -> (String, u8) {
        let mut state = self.state();
        let before = std::mem::replace(&mut state.look, look.to_owned());
        (before, std::mem::take(&mut state.night))
    }

    /// They belong again to where they did before.
    pub fn go_back(&self, (look, night): (String, u8)) {
        let mut state = self.state();
        state.look = look;
        state.night = night;
    }

    /// From here on they belong to this night; what an earlier one recorded must be used up.
    pub fn night(&self, night: u8) {
        let mut state = self.state();
        state.night = night;
        state.no_older();
    }

    /// Ends the run for this reason, unless there is one.
    pub fn halt(&self, end: End) {
        self.state().halted.get_or_insert(end);
    }

    /// Why nothing more is sent, if so.
    pub fn halted(&self) -> Option<End> {
        self.state().halted.clone()
    }

    /// Nothing recorded may be left.
    pub fn finish(&self) {
        let mut state = self.state();
        if let Some(why) = state.doubt.take() {
            state.halted.get_or_insert(End::LiveIsDue(why));
        }
        if let Source::Recorded(left, _) = &state.source
            && !left.is_empty()
        {
            let why = format!("{} recorded answers were not used", left.len());
            state.halted.get_or_insert(End::LiveIsDue(why));
        }
    }

    /// Everything that was asked and answered.
    pub fn calls(&self) -> Vec<Call> {
        self.state().calls.clone()
    }

    /// The tokens used.
    pub fn used(&self) -> u64 {
        self.state().used
    }

    /// The tokens of whole answers, for each model and tier.
    pub fn spent(&self) -> Spent {
        self.state().spent.clone()
    }

    fn halt_at_limit(&self, most: Limit) {
        let taken = self.state().taken;
        let why = format!("stopped at the limit, {} used", most.said(taken));
        self.halt(End::NoResult(why));
    }

    fn replay(&self, asked: &Call, is_count: bool) -> Result<HttpResponse, TransportError> {
        let mut state = self.state();
        let doubt = state.doubt.take();
        let Source::Recorded(left, used) = &mut state.source else {
            return Err(TransportError::Io);
        };
        let n = *used + 1;
        let known = left.pop_front();
        *used = n;
        let what = format!("call {n} (N{}, {})", asked.night, (self.label)(asked));
        let why = match &known {
            None => format!("{what} was never recorded"),
            Some(known) => match differs(known, asked)
                .map(Ok)
                .or_else(|| doubt.clone().map(Err))
            {
                Some(Ok(how)) if how == OTHER_COUNT && doubt.is_none() => {
                    state.doubt = Some(format!("{what} {how}"));
                    let count = json!({ "totalTokens": known.count });
                    return Ok(respond(200, count.to_string()));
                }
                None => {
                    let known = known.clone();
                    state.calls.push(known.clone());
                    return Ok(match (known.count, known.answer) {
                        (Some(count), _) => {
                            respond(200, json!({ "totalTokens": count }).to_string())
                        }
                        (None, Some(answer)) if !is_count => respond(200, stream(&answer)),
                        _ => return Err(TransportError::Io),
                    });
                }
                Some(Ok(how)) => format!("{what} {how}"),
                Some(Err(doubt)) => doubt,
            },
        };
        state.halted.get_or_insert(End::LiveIsDue(why));
        Err(TransportError::Io)
    }

    /// Sets the whole of a request aside, if there is room.
    fn reserve(&self, asked: &Call, most: Limit) -> Option<Aside> {
        let body: Value = serde_json::from_str(&asked.body).ok()?;
        let output = body["generationConfig"]["maxOutputTokens"].as_u64()?;
        let mut state = self.state();
        let counted = state
            .counted
            .take()
            .filter(|(of, _)| *of == counted_as(&body));
        let Some((_, input)) = counted else {
            let why = "a request wasn't counted".to_owned();
            state.halted.get_or_insert(End::NoResult(why));
            return None;
        };
        let used = Used { input, output };
        let taken = most.take(model_of(&asked.path), used);
        let sum = state.taken.saturating_add(state.aside);
        if sum.saturating_add(taken) > most.whole() {
            drop(state);
            self.halt_at_limit(most);
            return None;
        }
        state.aside += taken;
        Some(Aside { most, used, taken })
    }

    fn settle(
        &self,
        aside: u64,
        (used, taken): (u64, u64),
        tier: &'static str,
        call: Option<Call>,
    ) {
        let mut state = self.state();
        state.aside = state.aside.saturating_sub(aside);
        state.used = state.used.saturating_add(used);
        state.taken = state.taken.saturating_add(taken);
        if let Some((call, answer)) = call
            .as_ref()
            .and_then(|own| Some((own, own.answer.as_ref()?)))
        {
            let own = (model_of(&call.path).to_owned(), tier);
            let [input, output] = state.spent.entry(own).or_default();
            *input += answer.used.input;
            *output += answer.used.output;
        }
        if call.is_none() {
            // A question without a whole answer is asked and counted again, and a replay does so only once.
            state.calls.pop_if(|last| last.count.is_some());
        }
        state.calls.extend(call);
    }

    async fn ask(self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        let is_count = request.path.contains(":countTokens");
        let (asked, live) = {
            let mut state = self.state();
            state.no_older();
            if state.halted.is_some() {
                return Err(TransportError::Io);
            }
            let live = match &state.source {
                Source::Recorded(..) => None,
                Source::Live { inner, most } => Some((Arc::clone(inner), *most)),
            };
            let body = plain(&request.body);
            let call = Call {
                look: state.look.clone(),
                night: state.night,
                path: request.path.clone(),
                body: if is_count { hash(&body) } else { body },
                count: None,
                answer: None,
            };
            (call, live)
        };
        let sent = String::from_utf8_lossy(&request.body);
        if let Some(mark) = self.marks.iter().find(|mark| sent.contains(mark.as_str())) {
            let why = format!("a request holds \"{mark}\", which would tell a model of the test");
            self.halt(End::NoResult(why));
            return Err(TransportError::Io);
        }
        let Some((inner, most)) = live else {
            return self.replay(&asked, is_count);
        };
        if is_count {
            return self.count(asked, request, &*inner).await;
        }
        let Some(aside) = self.reserve(&asked, most) else {
            return Err(TransportError::Io);
        };
        let tier = if sent.contains(FLEX) {
            "flex"
        } else {
            "standard"
        };
        let open = Open {
            wire: self.clone(),
            aside,
            tier,
            call: Some(asked),
            got: Vec::new(),
        };
        let response = inner.send(request).await?;
        if response.status != 200 {
            // A refusal costs nothing, and the next try is a request of its own.
            open.refused();
            // One that would be refused again ends the run; svapna itself asks at standard when flex isn't known.
            let is_final = match response.status {
                400 => tier == "standard",
                status => !matches!(status, 408 | 429 | 500..),
            };
            if is_final {
                let why = format!("the provider answered {}", response.status);
                self.halt(End::NoResult(why));
            }
            return Ok(response);
        }
        Ok(HttpResponse {
            status: response.status,
            headers: response.headers,
            body: Box::new(Tee {
                inner: response.body,
                open,
            }),
        })
    }

    async fn count(
        &self,
        asked: Call,
        request: HttpRequest,
        inner: &dyn Transport,
    ) -> Result<HttpResponse, TransportError> {
        let body: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        let counted = body["generateContentRequest"].clone();
        let failed = |why: &str| {
            self.halt(End::NoResult(format!("tokens couldn't be counted: {why}")));
            TransportError::Io
        };
        let mut response = inner.send(request).await.map_err(|_| failed("no answer"))?;
        let mut got = Vec::new();
        while let Some(chunk) = response.body.next_chunk().await? {
            got.extend(chunk);
        }
        let status = response.status;
        let count: Option<Value> = serde_json::from_slice(&got).ok();
        let count = count.and_then(|count| count["totalTokens"].as_u64());
        let Some(count) = count.filter(|_| status == 200) else {
            return Err(failed(&format!("status {status}")));
        };
        let mut state = self.state();
        state.counted = Some((counted_as(&counted), count));
        state.calls.push(Call {
            count: Some(count),
            ..asked
        });
        drop(state);
        Ok(respond(200, String::from_utf8_lossy(&got).into_owned()))
    }
}

/// What of a body is counted, the same for a request and for the count before it.
fn counted_as(body: &Value) -> String {
    let own = json!([body["contents"], body["systemInstruction"]]);
    hash(&own.to_string())
}

impl State {
    /// A recorded call of an earlier night, or of another look, that nobody asked for.
    fn no_older(&mut self) {
        let Source::Recorded(left, _) = &self.source else {
            return;
        };
        let next = left.front().filter(|next| next.look == self.look);
        if let Some(next) = next.filter(|next| next.night < self.night) {
            let why = format!("a recorded answer of N{} was not used", next.night);
            self.halted.get_or_insert(End::LiveIsDue(why));
        }
    }
}

/// How a request differs from the recorded one, if it does.
fn differs(known: &Call, asked: &Call) -> Option<String> {
    let (was, is) = (model_of(&known.path), model_of(&asked.path));
    if was != is {
        return Some(format!("differs: the model is {is}, recorded {was}"));
    }
    if (&known.look, known.night, &known.path) != (&asked.look, asked.night, &asked.path) {
        return Some(format!(
            "isn't the next recorded one, which is of N{} in {}",
            known.night, known.look
        ));
    }
    if known.body == asked.body {
        return None;
    }
    if known.count.is_some() {
        return Some(OTHER_COUNT.to_owned());
    }
    let own = |call: &Call| serde_json::from_str::<Value>(&call.body).unwrap_or_default();
    let (was, is) = (own(known), own(asked));
    let names = [
        ("the thinking level", "thinkingConfig"),
        ("the output limit", "maxOutputTokens"),
        ("the answer's schema", "responseJsonSchema"),
    ];
    let field = names
        .iter()
        .find(|(_, name)| was["generationConfig"][name] != is["generationConfig"][name]);
    if let Some((words, _)) = field {
        return Some(format!("differs from the recorded request in {words}"));
    }
    let mut both = known.body.bytes().zip(asked.body.bytes());
    let same = both.position(|(was, is)| was != is);
    let at = same.unwrap_or_else(|| known.body.len().min(asked.body.len()));
    Some(format!("differs from the recorded request at byte {at}"))
}

/// The most that a request can take.
#[derive(Clone, Copy)]
struct Aside {
    most: Limit,
    used: Used,
    /// The same in the limit's measure.
    taken: u64,
}

/// A request that is paid for in full until its answer is there.
struct Open {
    wire: Wire,
    aside: Aside,
    tier: &'static str,
    call: Option<Call>,
    got: Vec<u8>,
}

impl Open {
    fn refused(mut self) {
        self.call = None;
        self.wire.settle(self.aside.taken, (0, 0), self.tier, None);
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let Some(mut call) = self.call.take() else {
            return;
        };
        call.answer = whole(&self.got);
        let used = call.answer.as_ref().map(|answer| answer.used);
        let is_whole = used.is_some();
        let Aside {
            most,
            used: whole,
            taken,
        } = self.aside;
        let used = used.unwrap_or(whole);
        let cost = most.take(model_of(&call.path), used);
        let call = is_whole.then_some(call);
        self.wire.settle(taken, (used.all(), cost), self.tier, call);
    }
}

/// Hands an answer on while it keeps it.
struct Tee {
    inner: Box<dyn ResponseBody>,
    open: Open,
}

impl ResponseBody for Tee {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            let chunk = self.inner.next_chunk().await?;
            self.open.got.extend(chunk.iter().flatten());
            Ok(chunk)
        })
    }
}

impl Transport for Wire {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        Box::pin(self.clone().ask(request))
    }
}
