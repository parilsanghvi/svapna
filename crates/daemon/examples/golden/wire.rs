//! The way to the models: out of the recording, or the real one within a limit; every request passes here (V2.5 D11 RU1, RU2).

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_provider::ResponseBody;
use svapna_provider::clock::BoxFuture;

use crate::recording::{Call, Used};
use crate::report::{End, grouped};
use crate::set::hex;
use crate::tongue::{Tongue, is_count, model_of};

/// What the flex tier adds to a body; like the next one it changes the price and no answer, so it isn't compared.
const FLEX: &str = r#","serviceTier":"flex""#;

/// What keeps Gemini from writing to its cache.
const NO_WRITES: &str = r#""cacheControl":{"mode":"OFF"},"#;

/// Why a count doesn't fit; the question it was made for says more.
const OTHER_COUNT: &str = "counts another request than the recorded one";

/// How long a count waits after each failure, before it ends the run; with the tries it stays under the daemon's own patience.
const WAITS: [Duration; 4] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::ZERO,
];
/// The longest one try of a count may take.
const TRY: Duration = Duration::from_secs(30);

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
    body.replacen(FLEX, "", 1).replacen(NO_WRITES, "", 1)
}

fn hash(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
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

/// Two ways as one: each request goes to its own provider, and Claude's alone need the sign-in.
pub struct Both {
    /// Google's.
    pub gemini: Arc<dyn Transport>,
    /// Anthropic's; none in a run that doesn't ask Claude.
    pub claude: Option<Arc<dyn Transport>>,
}

impl Transport for Both {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        match (Tongue::of(&request.path), &self.claude) {
            (Tongue::Gemini, _) => self.gemini.send(request),
            (Tongue::Claude, Some(claude)) => claude.send(request),
            (Tongue::Claude, None) => Box::pin(std::future::ready(Err(TransportError::Build))),
        }
    }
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
        let tongue = Tongue::of(&asked.path);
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
                    return Ok(respond(200, tongue.count(known.count)));
                }
                None => {
                    let known = known.clone();
                    state.calls.push(known.clone());
                    return Ok(match (known.count, known.answer) {
                        (Some(count), _) => respond(200, tongue.count(Some(count))),
                        (None, Some(answer)) if !is_count => respond(200, tongue.stream(&answer)),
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
        let tongue = Tongue::of(&asked.path);
        let output = tongue.output_limit(&body)?;
        let mut state = self.state();
        let counted = state
            .counted
            .take()
            .filter(|(of, _)| *of == counted_as(tongue, &body, false));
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
        let is_count = is_count(&request.path);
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
                path: Tongue::of(&request.path).place(&request.path, &request.body),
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
                status => !is_passing(status),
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
        let tongue = Tongue::of(&request.path);
        let mut ended = Err(String::new());
        // A provider that is full or down for a moment doesn't cost a whole run.
        for wait in WAITS {
            let tried = tokio::time::timeout(TRY, count_once(tongue, inner, request.clone()));
            let failed = match tried.await {
                Ok(Ok(counted)) => {
                    ended = Ok(counted);
                    break;
                }
                Ok(Err(failed)) => failed,
                Err(_) => Uncounted::passing("no answer"),
            };
            ended = Err(failed.why);
            if failed.is_final {
                break;
            }
            tokio::time::sleep(wait).await;
        }
        let (got, count) = ended.map_err(|why| {
            self.halt(End::NoResult(format!("tokens couldn't be counted: {why}")));
            TransportError::Io
        })?;
        let mut state = self.state();
        state.counted = Some((counted_as(tongue, &body, true), count));
        state.calls.push(Call {
            count: Some(count),
            ..asked
        });
        drop(state);
        Ok(respond(200, String::from_utf8_lossy(&got).into_owned()))
    }
}

/// Why a count failed.
struct Uncounted {
    why: String,
    /// Another try would fail as well.
    is_final: bool,
}

impl Uncounted {
    fn passing(why: &str) -> Self {
        Self {
            why: why.to_owned(),
            is_final: false,
        }
    }
}

/// Whether a provider that answers so may answer otherwise in a moment.
const fn is_passing(status: u16) -> bool {
    matches!(status, 408 | 409 | 429 | 500..)
}

/// One try of a count: what came, and the number in it.
async fn count_once(
    tongue: Tongue,
    inner: &dyn Transport,
    request: HttpRequest,
) -> Result<(Vec<u8>, u64), Uncounted> {
    let none = |_| Uncounted::passing("no answer");
    let mut response = inner.send(request).await.map_err(none)?;
    let mut got = Vec::new();
    while let Some(chunk) = response.body.next_chunk().await.map_err(none)? {
        got.extend(chunk);
    }
    let status = response.status;
    match tongue.read_count(&got).filter(|_| status == 200) {
        Some(count) => Ok((got, count)),
        None if status == 200 => Err(Uncounted::passing("no answer")),
        None => Err(Uncounted {
            why: format!("status {status}"),
            is_final: !is_passing(status),
        }),
    }
}

fn counted_as(tongue: Tongue, body: &Value, is_count: bool) -> String {
    hash(&tongue.counted(body, is_count).to_string())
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
    let tongue = Tongue::of(&asked.path);
    let named = tongue.named(&was).into_iter().zip(tongue.named(&is));
    let field = named.into_iter().find(|((_, was), (_, is))| was != is);
    if let Some(((words, _), _)) = field {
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
        call.answer = Tongue::of(&call.path).whole(&self.got);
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
