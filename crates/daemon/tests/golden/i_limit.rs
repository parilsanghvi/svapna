//! A live run on the wire alone: its limit in tokens and in money, and what it records when no whole answer comes (T-D11-26, 28, 41).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;

use crate::mini;
use crate::recording::{Answer, Used};
use crate::report::{End, grouped};
use crate::rig::{Place, label, last, run, said};
use crate::stub::Stub;
use crate::tongue::Tongue;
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
