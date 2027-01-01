//! One limit a night for both providers together, whatever happens in it (T-C8-17); what was paid is added up from what the stand-ins sent alone.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::{Asked, EndReason, Pause, Stop};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{HttpRequest, HttpResponse, ResponseBody, Transport, TransportError};

use crate::both::*;
use crate::cl::{self, COUNT, Cl, OPUS, SONNET};
use crate::rig::{Q, Wall};
use crate::tf::A;

/// The same numbers in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Whole(Option<Vec<u8>>);

impl ResponseBody for Whole {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        let chunk = self.0.take();
        Box::pin(async move { Ok(chunk) })
    }
}

/// What Claude was paid in each night: in reading, in all, and whether an answer took more than was set aside.
type Paid = BTreeMap<String, (u64, u64, bool)>;

/// After an answer that took more than was set aside, neither provider is asked again that night.
fn may_be_asked(paid: &Mutex<Paid>, night: &str) {
    let is_over = lock(paid)
        .get(night)
        .is_some_and(|(_, _, is_over)| *is_over);
    assert!(
        !is_over,
        "{night}: asked after an answer dearer than its reserve"
    );
}

/// Claude, answering at random.
struct Any {
    dice: Mutex<Dice>,
    /// What the last count said, unless it failed.
    counted: Mutex<Option<u64>>,
    paid: Arc<Mutex<Paid>>,
    wall: Mutex<Option<Arc<Wall>>>,
}

impl Any {
    fn answer(&self, request: &HttpRequest) -> Result<(u16, String), TransportError> {
        let body: Value = serde_json::from_slice(&request.body).expect("JSON");
        cl::check(&request.path, None, &body).expect("a form that Claude takes");
        let text = body["messages"][0]["content"][0]["text"]
            .as_str()
            .expect("a text");
        let after = text.split_once("tokens=").expect("its size").1;
        let input = after.split(' ').next().and_then(|n| n.parse().ok());
        let input: u64 = input.expect("a number");
        let mut dice = lock(&self.dice);
        if request.path == COUNT {
            let counted = (dice.below(12) != 0).then_some(input);
            *lock(&self.counted) = counted;
            return Ok(match counted {
                None => (529, cl::error_event("overloaded_error", "No.").to_string()),
                Some(input) => (200, json!({ "input_tokens": input }).to_string()),
            });
        }
        let night = lock(&self.wall).as_ref().expect("the clock").night();
        may_be_asked(&self.paid, &night);
        let limit = body["max_tokens"].as_u64().expect("a limit");
        let estimate = u64::try_from(request.body.len().div_ceil(2)).expect("small");
        let reserved = lock(&self.counted).take().unwrap_or(estimate) + limit;
        let (mut output, mut stop, mut is_cut) = (dice.below(limit + 1), "end_turn", false);
        match dice.below(30) {
            0 | 1 => return Ok((529, cl::error_event("overloaded_error", "No.").to_string())),
            2 => return Ok((429, cl::error_event("rate_limit_error", "No.").to_string())),
            3 => {
                return Ok((
                    400,
                    cl::error_event("invalid_request_error", "No.").to_string(),
                ));
            }
            4 => return Err(TransportError::Connect),
            5 | 6 => stop = "refusal",
            7 => (stop, output) = ("max_tokens", limit),
            8 | 9 => is_cut = true,
            10 => output = limit + 1 + dice.below(5_000),
            _ => {}
        }
        drop(dice);
        let usage = cl::usage(input / 2, input / 4, input - input / 2 - input / 4, output);
        let mut events = vec![cl::start(SONNET, &usage)];
        events.extend(cl::block(0, &cl::text("fine")));
        if !is_cut {
            events.push(cl::ending(stop, &Value::Null, &usage));
            events.push(cl::stop());
        }
        let mut paid = lock(&self.paid);
        let (reading, all, is_over) = paid.entry(night).or_default();
        *all += input + output;
        if text.contains("phase=read") {
            *reading += input + output;
        }
        *is_over |= input + output > reserved;
        Ok((200, events.iter().map(cl::line).collect()))
    }
}

impl Transport for Any {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let answer = self.answer(&request).map(|(status, body)| HttpResponse {
            status,
            headers: Vec::new(),
            body: Box::new(Whole(Some(body.into_bytes()))),
        });
        Box::pin(std::future::ready(answer))
    }
}

fn on_gemini(dice: &mut Dice, input: u64, limit: u64) -> A {
    let output = dice.below(limit + 1);
    match dice.below(20) {
        0 => A::Fails(500, None),
        1 => A::Useless(input, output),
        2 => A::Limit(input, limit),
        3 => A::Cut(input, 0),
        4 => A::Blocked(input),
        _ => A::Ok(input, output),
    }
}

fn question(dice: &mut Dice, n: u64) -> Q {
    let input = [0, 10, 3_000, 20_000, 60_000][usize::try_from(dice.below(5)).expect("small")];
    let limit = [100, 2_000, 8_000, 16_000][usize::try_from(dice.below(4)).expect("small")];
    // Now and then one that was asked before.
    let key = format!("q{}", if dice.below(6) == 0 { n / 2 } else { n });
    match dice.below(5) {
        0 | 1 => Q::read(&key, input, limit),
        2 | 3 => Q::debate(&key, input, limit),
        _ => Q::skeptic(&key, input, limit),
    }
}

/// What a random event does to a night between two questions.
async fn something(dice: &mut Dice, two: &Two) {
    let pick =
        |dice: &mut Dice| [SONNET, HELIUM, OPUS][usize::try_from(dice.below(3)).expect("small")];
    match dice.below(12) {
        0..=2 => {
            let (dream, skeptic) = (pick(dice), pick(dice));
            two.switch.to(dream, skeptic);
        }
        3 => two
            .switch
            .cap([0, 40_000, 150_000][usize::try_from(dice.below(3)).expect("small")]),
        4 => two.rig.checks.pause(Pause::Input),
        5 | 6 => two.rig.checks.clear(),
        7 => tokio::time::advance(Duration::from_mins(40)).await,
        _ => {}
    }
}

#[tokio::test(start_paused = true)]
async fn c8_t17_one_limit_whatever_happens() {
    let (mut asked, mut nights, mut both, mut over) = (0, 0, 0, 0);
    for seed in 1..=40 {
        let mut dice = Dice(seed * 7_919);
        let paid = Arc::new(Mutex::new(Paid::new()));
        let any = Arc::new(Any {
            dice: Mutex::new(Dice(seed * 104_729)),
            counted: Mutex::default(),
            paid: Arc::clone(&paid),
            wall: Mutex::default(),
        });
        let mut two = Two::over("c8t17", (SONNET, HELIUM), &Cl::new(KEY, []), any.clone());
        *lock(&any.wall) = Some(two.rig.wall.clone());
        let mut other = Dice(seed * 15_485_863);
        let known = Arc::clone(&paid);
        two.rig.tf.wild(move |seen| {
            may_be_asked(&known, &seen.night);
            on_gemini(&mut other, seen.reserved - seen.limit, seen.limit)
        });
        for _ in 0..5 {
            let mut run = two.rig.begin();
            let mut caller = two.caller(&run);
            two.switch.cap(150_000);
            for n in 0..25 {
                something(&mut dice, &two).await;
                let one = question(&mut dice, n);
                if dice.below(15) == 0 {
                    let wait = Duration::from_millis(dice.below(4_000));
                    let _ = tokio::time::timeout(wait, ask(&mut caller, &one)).await;
                    drop(caller);
                    drop(run);
                    two.rig.restart();
                    run = two.rig.begin();
                    caller = two.caller(&run);
                    continue;
                }
                let end = ask(&mut caller, &one).await;
                asked += 1;
                if end == Asked::Stop(Stop::Retry) {
                    drop(caller);
                    caller = two.caller(&run);
                }
            }
            drop(caller);
            run.drop_run(EndReason::Cancelled).expect("drop");
            drop(run);
            two.rig.checks.clear();
            tokio::time::advance(Duration::from_hours(24)).await;
        }
        let paid = lock(&paid);
        let mut all: Vec<String> = paid.keys().cloned().collect();
        all.extend(two.rig.tf.all().into_iter().map(|seen| seen.night));
        all.sort();
        all.dedup();
        for night in all {
            let (reading, whole, is_over) = paid.get(&night).copied().unwrap_or_default();
            let (gemini_reading, gemini) = two.rig.tf.cost(&night);
            let what = format!("seed {seed}, {night}");
            assert!(
                two.rig.spent(&night) >= whole + gemini,
                "{what}: too little is counted"
            );
            if is_over {
                over += 1;
                continue;
            }
            assert!(whole + gemini <= 150_000, "{what}: {whole} and {gemini}");
            assert!(reading + gemini_reading <= 100_000, "{what}: reading");
            nights += 1;
            both += usize::from(whole > 0 && gemini > 0);
        }
    }
    assert!(
        asked > 3_000 && nights > 80 && both > 40,
        "{asked}, {nights}, {both}"
    );
    assert!(
        over > 3,
        "only {over} nights had an answer dearer than its reserve"
    );
}
