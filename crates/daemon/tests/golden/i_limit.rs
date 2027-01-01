//! A live run on the wire alone: its limit in tokens and in money, and what it records when no whole answer comes (T-D11-26, 28, 41, 45 to 48).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_protocol::Secret;
use svapna_provider::ResponseBody;
use svapna_provider::clock::BoxFuture;
use tokio::time::Instant;

use crate::args::{self, Most, USAGE, Wish};
use crate::judge;
use crate::mini;
use crate::recording::{Answer, FILE, Used};
use crate::report::{End, grouped};
use crate::rig::{Nobody, Place, label, last, run, said};
use crate::run::World;
use crate::stub::Stub;
use crate::tongue::{Tongue, is_count};
use crate::wire::{self, Limit, Price, Wire};

/// What comes back for one question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comes {
    /// An answer that used this much in all.
    Whole(u64),
    /// An answer that breaks off.
    Cut,
    /// An answer that doesn't say what it used.
    Unsaid,
    /// A refusal.
    Full,
    /// Nothing at all.
    Nothing,
}

/// Counts what it was told to for each request, and answers by a list.
#[derive(Debug)]
struct Provider {
    counts: u64,
    comes: Mutex<Vec<Comes>>,
    asked: AtomicUsize,
}

impl Provider {
    fn new(counts: u64, comes: Vec<Comes>) -> Arc<Self> {
        Arc::new(Self {
            counts,
            comes: Mutex::new(comes),
            asked: AtomicUsize::new(0),
        })
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }

    /// What the next question gets; the list from its end, and then the same as ever.
    fn next(&self) -> Comes {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let mut comes = self.comes.lock().unwrap_or_else(PoisonError::into_inner);
        comes.pop().unwrap_or(Comes::Whole(1_500))
    }
}

impl Transport for Provider {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        if request.path.contains(":countTokens") {
            let count = json!({ "totalTokens": self.counts }).to_string();
            return Box::pin(async move { Ok(wire::respond(200, count)) });
        }
        let answer = |used: u64| {
            let used = Used {
                input: self.counts.min(used),
                output: used.saturating_sub(self.counts),
            };
            Tongue::Gemini.stream(&Answer {
                text: "{}".to_owned(),
                finish: "STOP".to_owned(),
                used,
            })
        };
        let response = match self.next() {
            Comes::Whole(used) => Ok(wire::respond(200, answer(used))),
            Comes::Cut => {
                let text = answer(1_500).replace("finishReason", "nothing");
                Ok(wire::respond(200, text))
            }
            Comes::Unsaid => {
                let text = answer(1_500).replace("usageMetadata", "nothing");
                Ok(wire::respond(200, text))
            }
            Comes::Full => Ok(wire::respond(503, String::new())),
            Comes::Nothing => Err(TransportError::Io),
        };
        Box::pin(async move { response })
    }
}

fn contents(n: usize) -> Value {
    json!([{ "role": "user", "parts": [{ "text": format!("question {n}") }] }])
}

fn request(what: &str, body: &Value) -> HttpRequest {
    HttpRequest {
        method: "POST".to_owned(),
        path: format!("/v1beta/models/gemini-helium:{what}"),
        api_key: Secret::new(String::new()),
        headers: Vec::new(),
        body: body.to_string().into_bytes(),
    }
}

/// Counts a question; whether there is a number.
async fn count(wire: &Wire, n: usize) -> bool {
    let counted = json!({ "generateContentRequest": { "contents": contents(n) } });
    wire.send(request("countTokens", &counted)).await.is_ok()
}

/// Counts a question and asks it, as svapna does, and reads the answer to its end; whether it was sent.
async fn ask(wire: &Wire, n: usize, most: u64) -> bool {
    if !count(wire, n).await {
        return false;
    }
    let body = json!({
        "contents": contents(n), "generationConfig": { "maxOutputTokens": most },
    });
    let sent = wire
        .send(request("streamGenerateContent?alt=sse", &body))
        .await;
    if let Ok(mut response) = sent {
        while let Ok(Some(_)) = response.body.next_chunk().await {}
    }
    wire.halted().is_none()
}

fn wire(provider: &Arc<Provider>, most: u64) -> Wire {
    Wire::live(provider.clone(), Limit::Tokens(most), label(), Vec::new())
}

fn at_limit(used: u64, most: u64) -> End {
    let (used, most) = (grouped(used), grouped(most));
    End::NoResult(format!(
        "stopped at the limit, {used} of {most} tokens used"
    ))
}

#[tokio::test]
async fn t26_how_many_calls_fit() {
    let table = [
        (8_999, 0),
        (9_000, 1),
        (10_499, 1),
        (10_500, 2),
        (13_499, 3),
        (13_500, 4),
    ];
    for (most, calls) in table {
        let provider = Provider::new(1_000, Vec::new());
        let wire = wire(&provider, most);
        let mut n = 0;
        while ask(&wire, n, 8_000).await {
            n += 1;
            assert!(n < 100, "{most} never stops");
        }
        assert_eq!((n, provider.asked()), (calls, calls), "{most}");
        let used = 1_500 * u64::try_from(calls).unwrap_or(0);
        assert_eq!(wire.used(), used, "{most}");
        assert_eq!(wire.halted(), Some(at_limit(used, most)), "{most}");
        assert!(!ask(&wire, 0, 1).await, "{most}: it goes on");
        assert_eq!(provider.asked(), calls, "{most}: it goes on");
    }
    let line = at_limit(4_500, 13_499).to_string();
    let wanted =
        "no result: stopped at the limit, 4,500 of 13,499 tokens used. Nothing was replaced.";
    assert_eq!(line, wanted);
}

/// Nobody knows what an answer cost that broke off, so all that was set aside counts; a refusal costs nothing.
#[tokio::test]
async fn t26_what_a_broken_answer_costs() {
    for (comes, used) in [
        (Comes::Whole(1_500), 1_500),
        (Comes::Cut, 9_000),
        (Comes::Unsaid, 9_000),
        (Comes::Full, 0),
        (Comes::Nothing, 9_000),
    ] {
        let provider = Provider::new(1_000, vec![comes]);
        let wire = wire(&provider, 100_000);
        assert!(ask(&wire, 0, 8_000).await, "{comes:?}");
        assert_eq!(wire.used(), used, "{comes:?}");
    }
}

/// A question that nobody counted isn't sent, and neither is one that differs from what was counted.
#[tokio::test]
async fn t26_nothing_leaves_uncounted() {
    let provider = Provider::new(1_000, Vec::new());
    let body = json!({ "contents": contents(1), "generationConfig": { "maxOutputTokens": 10 } });
    let not_counted = Some(End::NoResult("a request wasn't counted".to_owned()));
    let alone = wire(&provider, 100_000);
    let sent = alone.send(request("streamGenerateContent?alt=sse", &body));
    assert!(sent.await.is_err());
    assert_eq!(alone.halted(), not_counted);

    let other = wire(&provider, 100_000);
    let counted = json!({ "generateContentRequest": { "contents": contents(2) } });
    let sent = other.send(request("countTokens", &counted)).await;
    assert!(sent.is_ok());
    let sent = other.send(request("streamGenerateContent?alt=sse", &body));
    assert!(sent.await.is_err());
    assert_eq!(other.halted(), not_counted);
    assert_eq!(provider.asked(), 0);
}

/// Questions without a whole answer, each asked again until it has one: the recording is that of a run without them (D11-B21).
#[tokio::test]
async fn t28_no_whole_answer_leaves_no_count() {
    let steps = async |wire: &Wire, tries: usize| {
        assert!(count(wire, 7).await);
        for n in [0, 1, 1, 2] {
            for _ in 0..if n == 0 { tries } else { 1 } {
                assert!(ask(wire, n, 8_000).await, "{:?}", wire.halted());
            }
        }
        assert!(count(wire, 8).await);
    };
    let whole = Provider::new(1_000, Vec::new());
    let calm = wire(&whole, 1_000_000);
    steps(&calm, 1).await;
    let wanted = calm.calls();
    assert_eq!(
        wanted.len(),
        10,
        "four questions, each counted, and two more counts"
    );
    let rows: [&[Comes]; 6] = [
        &[Comes::Full],
        &[Comes::Cut],
        &[Comes::Nothing],
        &[Comes::Full, Comes::Full],
        &[Comes::Cut, Comes::Nothing],
        &[Comes::Nothing, Comes::Cut, Comes::Full],
    ];
    for comes in rows {
        let provider = Provider::new(1_000, comes.to_vec());
        let live = wire(&provider, 1_000_000);
        steps(&live, comes.len() + 1).await;
        assert_eq!(provider.asked(), 4 + comes.len(), "{comes:?}");
        assert_eq!(live.calls(), wanted, "{comes:?}");
        let again = Wire::recorded(live.calls(), label(), Vec::new());
        steps(&again, 1).await;
        again.finish();
        assert_eq!(again.halted(), None, "{comes:?}");
    }
}

/// A cent is 10,000 millionths of a dollar: a call that could take exactly that leaves, and one that could take one more doesn't.
#[tokio::test]
async fn t41_the_most_that_a_call_can_cost() {
    let rows: [(Price, usize); 4] = [
        (|_| Some((1.0, 9.0)), 1),
        (|_| Some((1.0, 9.001)), 0),
        (|_| Some((1.001, 9.0)), 0),
        (|_| None, 0),
    ];
    for (n, (price, calls)) in rows.into_iter().enumerate() {
        let provider = Provider::new(1_000, Vec::new());
        let limit = Limit::Cents(1, price);
        let wire = Wire::live(provider.clone(), limit, label(), Vec::new());
        assert_eq!(ask(&wire, 0, 1_000).await, calls == 1, "row {n}");
        assert!(!ask(&wire, 1, 1_000).await, "row {n}: it goes on");
        assert_eq!(provider.asked(), calls, "row {n}");
        let used = if calls == 1 { "$0.01" } else { "$0.00" };
        let why = format!("stopped at the limit, {used} of $0.01 used");
        assert_eq!(wire.halted(), Some(End::NoResult(why)), "row {n}");
    }
}

/// What the first question leaves of ten cents shows in how many more fit: each may take 10,000 millionths and takes 5,500.
#[tokio::test]
async fn t41_what_counts_against_the_amount() {
    for (comes, taken) in [
        (Comes::Whole(1_500), 5_500),
        (Comes::Cut, 10_000),
        (Comes::Unsaid, 10_000),
        (Comes::Full, 0),
        (Comes::Nothing, 10_000),
    ] {
        let provider = Provider::new(1_000, vec![comes]);
        let limit = Limit::Cents(10, |_| Some((1.0, 9.0)));
        let wire = Wire::live(provider.clone(), limit, label(), Vec::new());
        let mut n = 0;
        while ask(&wire, n, 1_000).await {
            n += 1;
            assert!(n < 100, "{comes:?} never stops");
        }
        let (mut sum, mut fit) = (taken, 1);
        while sum + 10_000 <= 100_000 {
            sum += 5_500;
            fit += 1;
        }
        assert_eq!((n, provider.asked()), (fit, fit), "{comes:?}");
    }
}

/// The same numbers in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) % most
    }
}

/// The sum never passes the limit, unless an answer used more than was counted, and then nothing more leaves.
#[tokio::test]
async fn t26_a_thousand_runs() {
    let mut dice = Dice(20_261_227);
    let mut over = 0;
    for turn in 0..1_000 {
        let (counts, output) = (dice.below(2_000) + 1, dice.below(8_000) + 1);
        let most = dice.below(60_000) + 1;
        let is_honest = dice.below(4) > 0;
        let comes = (0..100).map(|_| match dice.below(8) {
            0 => Comes::Cut,
            1 => Comes::Unsaid,
            2 => Comes::Full,
            3 => Comes::Nothing,
            4 if !is_honest => Comes::Whole(counts + output + dice.below(5_000)),
            _ => Comes::Whole(dice.below(counts + output) + 1),
        });
        let provider = Provider::new(counts, comes.collect());
        let wire = wire(&provider, most);
        for n in 0..100 {
            let before = (wire.used(), provider.asked());
            let is_sent = ask(&wire, n, output).await;
            if before.0 > most {
                assert_eq!(provider.asked(), before.1, "turn {turn}: over the limit");
                assert!(!is_sent, "turn {turn}");
            }
            if !is_sent {
                break;
            }
        }
        if is_honest {
            assert!(
                wire.used() <= most,
                "turn {turn}: {} of {most}",
                wire.used()
            );
        }
        over += u32::from(wire.used() > most);
    }
    assert!(over > 10, "only {over} runs went over, so little was tried");
}

/// The control pairs of the judge count too: the first one needs 2,000.
#[tokio::test]
async fn t26_the_judge_counts() {
    let place = Place::new("t26");
    mini::bare().write(&place.golden());
    for (most, calls) in [("1999", 0), ("2000", 1), ("3500", 2)] {
        let stub = Arc::new(Stub::new(mini::good(), mini::sense()));
        let world = place.world(stub.clone());
        let ended = run(&["--live", "--max-tokens", most], &world).await;
        assert_eq!(ended.end.code(), 3, "{most}: {}", said(&ended));
        assert_eq!(stub.questions(true).len(), calls, "{most}");
        assert_eq!(stub.questions(false).len(), 0, "{most}");
        let used = grouped(1_500 * u64::try_from(calls).unwrap_or(0));
        let most = grouped(most.parse().expect("a number"));
        let wanted = format!(
            "no result: stopped at the limit, {used} of {most} tokens used. Nothing was replaced."
        );
        assert_eq!(last(&ended), wanted);
    }
}

/// Answers each question in the tongue it was put in.
struct Either;

impl Transport for Either {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let tongue = Tongue::of(&request.path);
        let said = if is_count(&request.path) {
            tongue.count(Some(1_000))
        } else {
            tongue.stream(&Answer {
                text: "{}".to_owned(),
                finish: "STOP".to_owned(),
                used: Used {
                    input: 1_000,
                    output: 500,
                },
            })
        };
        Box::pin(async move { Ok(wire::respond(200, said)) })
    }
}

/// Counts a question for this model and asks it; whether the run goes on.
async fn put_to(wire: &Wire, model: &str) -> bool {
    let (count, send, counted, body) = if model.starts_with("claude") {
        let counted = json!({ "model": model, "messages": contents(1) });
        let mut body = counted.clone();
        body["max_tokens"] = json!(1_000);
        body["stream"] = json!(true);
        let (count, send) = ("/v1/messages/count_tokens", "/v1/messages");
        (count.to_owned(), send.to_owned(), counted, body)
    } else {
        let counted = json!({ "generateContentRequest": { "contents": contents(1) } });
        let body = json!({
            "contents": contents(1), "generationConfig": { "maxOutputTokens": 1_000 },
        });
        let path = format!("/v1beta/models/{model}");
        let count = format!("{path}:countTokens");
        let send = format!("{path}:streamGenerateContent?alt=sse");
        (count, send, counted, body)
    };
    let at = |path: String, body: &Value| HttpRequest {
        path,
        ..request("", body)
    };
    if wire.send(at(count, &counted)).await.is_ok()
        && let Ok(mut response) = wire.send(at(send, &body)).await
    {
        while let Ok(Some(_)) = response.body.next_chunk().await {}
    }
    wire.halted().is_none()
}

const TWO_PRICES: Price = |model| {
    Some(if model == judge::MODEL {
        (2.5, 12.0)
    } else {
        (1.0, 9.0)
    })
};
const A_DEARER_DREAM: Price = |model| {
    Some(if model == judge::MODEL {
        (2.5, 12.0)
    } else {
        (1.0, 9.001)
    })
};
const A_DEARER_GRADER: Price = |model| {
    Some(if model == judge::MODEL {
        (2.5, 12.001)
    } else {
        (1.0, 9.0)
    })
};

#[tokio::test]
async fn t45_each_model_counts_at_its_own_price() {
    for dream in ["gemini-helium", "claude-sonnet-5-6"] {
        let wire = Wire::live(
            Arc::new(Either),
            Limit::Cents(1, TWO_PRICES),
            label(),
            Vec::new(),
        );
        assert!(put_to(&wire, dream).await, "{dream}: {:?}", wire.halted());

        let limit = Limit::Cents(1, A_DEARER_DREAM);
        let wire = Wire::live(Arc::new(Either), limit, label(), Vec::new());
        assert!(!put_to(&wire, dream).await, "{dream}");
        assert_eq!(wire.used(), 0, "{dream}");
        let why = "stopped at the limit, $0.00 of $0.01 used".to_owned();
        assert_eq!(wire.halted(), Some(End::NoResult(why)), "{dream}");

        let wire = Wire::live(
            Arc::new(Either),
            Limit::Cents(2, TWO_PRICES),
            label(),
            Vec::new(),
        );
        assert!(put_to(&wire, dream).await, "{dream}");
        assert!(
            put_to(&wire, judge::MODEL).await,
            "{dream}: {:?}",
            wire.halted()
        );
        assert_eq!(wire.used(), 3_000, "{dream}");

        let limit = Limit::Cents(2, A_DEARER_GRADER);
        let wire = Wire::live(Arc::new(Either), limit, label(), Vec::new());
        assert!(put_to(&wire, dream).await, "{dream}");
        assert!(!put_to(&wire, judge::MODEL).await, "{dream}");
        assert_eq!(wire.used(), 1_500, "{dream}");
        let why = "stopped at the limit, $0.01 of $0.02 used".to_owned();
        assert_eq!(wire.halted(), Some(End::NoResult(why)), "{dream}");
    }
}

#[test]
fn t46_one_limit_of_the_two() {
    let read = |args: &[&str]| {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        args::read(&args)
    };
    let most = Most::Cents(1_200);
    let wanted = Ok(Wish::Live { most });
    assert_eq!(read(&["--live", "--max-dollars", "12"]), wanted);
    assert_eq!(read(&["--max-dollars", "12", "--live"]), wanted);
    let (tokens, dollars) = (["--max-tokens", "1000000"], ["--max-dollars", "12"]);
    let two = Err(format!("--live takes one limit, not two; {USAGE}"));
    for (first, second) in [(tokens, dollars), (dollars, tokens)] {
        let args = [&["--live"][..], &first[..], &second[..]].concat();
        assert_eq!(read(&args), two, "{args:?}");
    }
    let none = format!("--live needs --max-tokens or --max-dollars; {USAGE}");
    assert_eq!(read(&["--live"]), Err(none));
    let alone = format!("--max-dollars needs --live, --judge or --proof; {USAGE}");
    assert_eq!(read(&dollars), Err(alone));
}

/// How one try of a count fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoCount {
    Status(u16),
    NoConnection,
    BreaksOff,
    Silence,
    CutShort,
}

struct BreaksOff;

impl ResponseBody for BreaksOff {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async { Err(TransportError::Io) })
    }
}

/// Fails the counts it was told to, and hands on all else.
struct Counting {
    fails: Mutex<VecDeque<NoCount>>,
    tried: Mutex<Vec<Instant>>,
    then: Arc<dyn Transport>,
}

impl Counting {
    fn new(fails: &[NoCount], then: Arc<dyn Transport>) -> Arc<Self> {
        Arc::new(Self {
            fails: Mutex::new(fails.iter().copied().collect()),
            tried: Mutex::default(),
            then,
        })
    }

    fn tries(&self) -> usize {
        self.tried
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// The whole seconds between one count and the next.
    fn gaps(&self) -> Vec<u64> {
        let tried = self.tried.lock().unwrap_or_else(PoisonError::into_inner);
        tried
            .windows(2)
            .map(|two| (two[1] - two[0]).as_secs())
            .collect()
    }
}

impl Transport for Counting {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        if !is_count(&request.path) {
            return self.then.send(request);
        }
        let mut tried = self.tried.lock().unwrap_or_else(PoisonError::into_inner);
        tried.push(Instant::now());
        let mut fails = self.fails.lock().unwrap_or_else(PoisonError::into_inner);
        let response = match fails.pop_front() {
            None => return self.then.send(request),
            Some(NoCount::Status(status)) => Ok(wire::respond(status, String::new())),
            Some(NoCount::NoConnection) => Err(TransportError::Connect),
            Some(NoCount::BreaksOff) => Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: Box::new(BreaksOff),
            }),
            Some(NoCount::Silence) => return Box::pin(std::future::pending()),
            Some(NoCount::CutShort) => Ok(wire::respond(200, "{\"totalTok".to_owned())),
        };
        Box::pin(async move { response })
    }
}

/// The waits of 2, 10 and 30 seconds, each after the 30 seconds that a silent try took.
fn waited(fails: &[NoCount]) -> Vec<u64> {
    let each = fails.iter().zip([2, 10, 30]);
    each.map(|(fail, wait)| wait + if *fail == NoCount::Silence { 30 } else { 0 })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn t47_a_count_that_got_no_answer_is_made_again() {
    let calm = wire(&Provider::new(1_000, Vec::new()), 9_000);
    assert!(ask(&calm, 0, 8_000).await);
    let (full, gone) = (NoCount::Status(503), NoCount::NoConnection);
    let rows: [&[NoCount]; 15] = [
        &[full],
        &[full, full],
        &[full, full, full],
        &[NoCount::Status(408)],
        &[NoCount::Status(409)],
        &[NoCount::Status(200)],
        &[NoCount::CutShort],
        &[NoCount::Status(429)],
        &[NoCount::Status(500)],
        &[NoCount::Status(599)],
        &[gone],
        &[NoCount::BreaksOff],
        &[NoCount::Silence],
        &[NoCount::Silence, NoCount::Silence, NoCount::Silence],
        &[gone, NoCount::BreaksOff, full],
    ];
    for fails in rows {
        let provider = Provider::new(1_000, Vec::new());
        let counting = Counting::new(fails, provider.clone());
        // Exactly room for the question, so a failed count that took anything would stop it.
        let limit = Limit::Tokens(9_000);
        let live = Wire::live(counting.clone(), limit, label(), Vec::new());
        assert!(ask(&live, 0, 8_000).await, "{fails:?}: {:?}", live.halted());
        assert_eq!(counting.tries(), fails.len() + 1, "{fails:?}");
        assert_eq!(counting.gaps(), waited(fails), "{fails:?}");
        assert_eq!((provider.asked(), live.used()), (1, 1_500), "{fails:?}");
        assert_eq!(live.calls(), calm.calls(), "{fails:?}");

        let again = Wire::recorded(live.calls(), label(), Vec::new());
        assert!(ask(&again, 0, 8_000).await, "{fails:?}");
        again.finish();
        assert_eq!(again.halted(), None, "{fails:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t48_a_count_that_stays_failed_ends_the_run() {
    let (full, gone) = (NoCount::Status(503), NoCount::NoConnection);
    let rows: [(&[NoCount], usize, &str); 14] = [
        (&[NoCount::Status(400)], 1, "status 400"),
        (&[NoCount::Status(401)], 1, "status 401"),
        (&[NoCount::Status(403)], 1, "status 403"),
        (&[NoCount::Status(404)], 1, "status 404"),
        (&[full, NoCount::Status(403)], 2, "status 403"),
        (&[full; 4], 4, "status 503"),
        (&[full; 6], 4, "status 503"),
        (&[gone; 4], 4, "no answer"),
        (&[NoCount::BreaksOff; 4], 4, "no answer"),
        (&[NoCount::Silence; 4], 4, "no answer"),
        (&[full, full, full, gone], 4, "no answer"),
        (&[NoCount::Status(409); 4], 4, "status 409"),
        (&[NoCount::Status(200); 4], 4, "no answer"),
        (&[NoCount::CutShort; 4], 4, "no answer"),
    ];
    for (fails, tries, why) in rows {
        let provider = Provider::new(1_000, Vec::new());
        let counting = Counting::new(fails, provider.clone());
        let limit = Limit::Tokens(100_000);
        let live = Wire::live(counting.clone(), limit, label(), Vec::new());
        assert!(!ask(&live, 0, 8_000).await, "{fails:?}");
        assert_eq!(counting.tries(), tries, "{fails:?}");
        assert_eq!(counting.gaps(), waited(fails)[..tries - 1], "{fails:?}");
        assert_eq!((provider.asked(), live.used()), (0, 0), "{fails:?}");
        assert!(live.calls().is_empty(), "{fails:?}");
        let wanted = End::NoResult(format!("tokens couldn't be counted: {why}"));
        assert_eq!(live.halted(), Some(wanted), "{fails:?}");
    }
}

/// The whole tool: the amount is said before the first count, and the last recording stays.
#[tokio::test(start_paused = true)]
async fn t48_a_run_that_could_not_count() {
    let place = Place::new("t48");
    mini::bare().write(&place.golden());
    let folder = place.golden().join("recording");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join(FILE), "the last one").expect("a recording");
    let fails = [NoCount::Status(503); 4];
    let counting = Counting::new(&fails, Arc::new(Nobody::default()));
    let heard: Arc<Mutex<Vec<(String, usize)>>> = Arc::default();
    let (tried, ears) = (counting.clone(), heard.clone());
    let world = World {
        say: Arc::new(move |line: &str| {
            let own = (line.to_owned(), tried.tries());
            let mut heard = ears.lock().unwrap_or_else(PoisonError::into_inner);
            heard.push(own);
        }),
        ..place.world(counting.clone())
    };
    let ended = run(&["--live", "--max-dollars", "12"], &world).await;
    let wanted = [
        "at most $12.00",
        "no result: tokens couldn't be counted: status 503. Nothing was replaced.",
    ];
    assert_eq!(ended.report, wanted);
    assert_eq!((ended.end.code(), counting.tries()), (3, 4));
    let heard = heard.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!(heard[0], (wanted[0].to_owned(), 0));
    assert_eq!(place.bytes(), b"the last one");
}
