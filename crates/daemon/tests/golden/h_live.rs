//! Live runs against a stub: arguments and cost, the looks, the files, and a worse prompt that is caught (T-D11-09, 27, 28, 30 to 33).

use std::collections::BTreeSet;
use std::fs;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;

use crate::judge::{self, CONTROL};
use crate::matching::LED;
use crate::mini::{self, EXTRA, MEMORY, MORE};
use crate::recording::{Call, Recording};
use crate::report::End;
use crate::rig::{
    DREAM, KEY, Nobody, Place, last, lines, live, passed, replay, result_file, run, said, snapshot,
};
use crate::run::{self, Ended, World};
use crate::set::Set;
use crate::stub::{Asked, Broken, Faults, INPUT, Judges, OUTPUT, Stub, Take};
use crate::tongue::Tongue;
use crate::wire::NoFlex;

/// How the chat `c02` begins.
const REMINDER: &str = "The reminder mail sounds cold";
pub const USAGE: &str = "golden, or golden -- --live --max-tokens <n> or --max-dollars <n>, --judge --max-dollars <n>, --proof --max-dollars <n>; --model <name> for another dream model";

fn stub_of(takes: Vec<Take>) -> Arc<Stub> {
    Arc::new(Stub::new(takes, mini::sense()))
}

/// Everything in [`mini::with_push`] rightly.
fn all_good() -> Vec<Take> {
    let mut takes = mini::good();
    takes.push(mini::push_habit());
    takes
}

fn failed(reasons: &[&str]) -> End {
    End::Failed(reasons.iter().map(|one| (*one).to_owned()).collect())
}

/// The result's file against what the stub answered.
fn file_is_right(place: &Place, stub: &Stub, ended: &Ended) {
    let text = result_file(&place.golden());
    assert!(!text.contains(KEY), "the key is in the result's file");
    let file: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(file["exitCode"], ended.end.code());
    assert_eq!(file["end"], ended.end.to_string());
    let report = file["report"].as_array().expect("the report");
    let report: Vec<&str> = report.iter().filter_map(Value::as_str).collect();
    let own: Vec<&str> = ended.report.iter().map(String::as_str).collect();
    let is_there = own.windows(report.len()).any(|part| part == report);
    assert!(is_there, "{report:?}");
    assert!(report.iter().any(|line| line.starts_with("found ")));
    let set = Set::read(&place.golden().join("set")).expect("the set");
    let made = json!({
        "logic": run::logic(), "set": set.hash, "dream": DREAM, "skeptic": DREAM,
        "judge": judge::MODEL, "judgePrompt": judge::prompt_hash(""),
        "trapPrompt": judge::prompt_hash(LED),
    });
    assert_eq!(file["made"], made);
    let at = file["at"].as_str().unwrap_or_default();
    assert!(at.len() > 19 && at.ends_with('Z'), "{at}");
    let count = |of_judge: bool, is_flex: bool| {
        let mut asked = stub.questions(of_judge);
        asked.retain(|one| one.is_answered && one.is_flex() == is_flex);
        u32::try_from(asked.len()).unwrap_or(0)
    };
    let (flex, standard) = (count(false, true), count(false, false));
    let judge = count(true, false);
    assert_eq!(count(true, true), 0, "the judge asks at the standard price");
    let dream = flex + standard;
    assert!(dream > 10 && judge >= 26, "{dream} and {judge} questions");
    let used = |calls: u32| {
        let calls = u64::from(calls);
        json!([calls * INPUT, calls * OUTPUT])
    };
    let tokens = json!({ (DREAM): used(dream), (judge::MODEL): used(judge) });
    assert_eq!(file["tokens"], tokens);
    let mut tiers = json!({ (DREAM): {}, (judge::MODEL): { "standard": used(judge) } });
    for (tier, calls) in [("flex", flex), ("standard", standard)] {
        if calls > 0 {
            tiers[DREAM][tier] = used(calls);
        }
    }
    assert_eq!(file["tiers"], tiers);
    let all = dream + judge;
    assert_eq!(file["tokensUsed"], u64::from(all) * (INPUT + OUTPUT));
    // $1.50 a million in and $9.00 out are 0.6 cents for each call, and half of it on flex.
    let costs = [
        ("costAtStandardPrice", f64::from(all) * 0.006),
        (
            "cost",
            f64::from(flex) * 0.003 + f64::from(standard + judge) * 0.006,
        ),
    ];
    for (name, wanted) in costs {
        let text = file[name].as_str().unwrap_or_default();
        let shown = text.strip_prefix('$').and_then(|own| own.parse().ok());
        let shown: f64 = shown.unwrap_or(f64::MAX);
        assert!(
            (shown - wanted).abs() < 0.0051,
            "{name}: {text}, not {wanted}"
        );
    }
}

/// A part that can't be read on N2 is read on N3, and only the end counts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t09_a_chat_read_a_night_later() {
    let place = Place::new("t09");
    let mut files = mini::with_push(mini::bare());
    files.projects["memories"][0]["points"] = json!(1.0);
    files.write(&place.golden());
    let words = REMINDER.to_owned();
    let stub = Stub::new(all_good(), mini::sense()).faults(Faults {
        garbled: Some((words, 0..2)),
        ..Faults::default()
    });
    let stub = Arc::new(stub);
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    let read = lines(&ended, "read ");
    let blocks: BTreeSet<&str> = read.iter().copied().collect();
    assert_eq!(blocks.len(), read.len(), "one line for each read");
    for line in [
        "read c01 on N1: m-01 m-02, others 0",
        "read c02 on N3: m-03 m-05, others 0",
        "read c01 on N3: m-01, others 0",
        "read c03 on N3: m-02 m-04 m-06, others 1",
    ] {
        assert!(blocks.contains(line), "{line}: {read:?}");
    }
    assert!(read.iter().all(|line| !line.contains(" on N2:")));
    let points = lines(&ended, "points ");
    assert_eq!(points.len(), 1, "{points:?}");
    assert!(points[0].starts_with(&format!("points {MEMORY} ")));
    assert!(points[0].ends_with(", expected 1.000"), "{points:?}");
    file_is_right(&place, &stub, &ended);

    let recording = place.recording().expect("a recording");
    let bad = recording
        .calls
        .iter()
        .filter_map(|call| call.answer.as_ref());
    let bad = bad.filter(|answer| answer.text.contains("no JSON")).count();
    assert_eq!(bad, 2, "the bad answers are recorded too");
    let again = replay(&place.world(Arc::new(Nobody::default()))).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    assert_eq!(lines(&again, "read "), read);
}

#[tokio::test]
async fn t27_wrong_arguments() {
    let place = Place::new("t27");
    mini::bare().write(&place.golden());
    let number =
        |given: &str| format!("--max-tokens needs a whole number above 0, not \"{given}\"");
    let rows: [(&[&str], String); 11] = [
        (
            &["--live"],
            "--live needs --max-tokens or --max-dollars".to_owned(),
        ),
        (&["--live", "--max-tokens"], number("")),
        (&["--live", "--max-tokens", ""], number("")),
        (&["--live", "--max-tokens", "0"], number("0")),
        (&["--live", "--max-tokens", "-5"], number("-5")),
        (&["--live", "--max-tokens", "abc"], number("abc")),
        (&["--live", "--max-tokens", "1e6"], number("1e6")),
        (&["--live", "--max-tokens", "+5"], number("+5")),
        (
            &["--max-tokens", "1000000"],
            "--max-tokens needs --live".to_owned(),
        ),
        (&["--fast"], "unknown argument --fast".to_owned()),
        (&["live"], "unknown argument live".to_owned()),
    ];
    let nobody = Arc::new(Nobody::default());
    for (args, wanted) in rows {
        let ended = run(args, &place.world(nobody.clone())).await;
        assert_eq!(ended.end.code(), 2, "{args:?}");
        assert_eq!(ended.report, [format!("not run: {wanted}; {USAGE}")]);
    }
    assert_eq!(nobody.tries(), 0);
}

/// Not even a count leaves before the highest cost was said.
#[tokio::test]
async fn t27_the_cost_is_said_first() {
    let place = Place::new("t27-cost");
    mini::bare().write(&place.golden());
    let args = ["--live", "--max-tokens", "1000000"];
    let cost = "at most 1,000,000 tokens, at most $9.00 (at most $4.50 on flex)";
    let stub = Stub::new(Vec::new(), mini::sense()).judges(Judges::AlwaysSame);
    let stub = Arc::new(stub);
    let heard: Arc<Mutex<Vec<(String, usize)>>> = Arc::default();
    let (asked, ears) = (stub.clone(), heard.clone());
    let world = World {
        say: Arc::new(move |line: &str| {
            let own = (line.to_owned(), asked.asked().len());
            let mut heard = ears.lock().unwrap_or_else(PoisonError::into_inner);
            heard.push(own);
        }),
        ..place.world(stub.clone())
    };
    let ended = run(&args, &world).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    assert_ne!(stub.asked().len(), 0);
    let heard = heard.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!(heard[0], (cost.to_owned(), 0));
    let all: Vec<&String> = heard.iter().map(|(line, _)| line).collect();
    assert_eq!(all, ended.report.iter().collect::<Vec<_>>());

    let nobody = Arc::new(Nobody::default());
    for key in [None, Some(String::new())] {
        let world = World {
            key,
            ..place.world(nobody.clone())
        };
        let ended = run(&args, &world).await;
        assert_eq!(ended.end.code(), 2);
        assert_eq!(
            ended.report,
            [cost, "not run: there is no key for a live run"]
        );
    }
    let world = World {
        price: |model| (model != DREAM).then_some((1.5, 9.0)),
        ..place.world(nobody.clone())
    };
    let ended = run(&args, &world).await;
    let why = format!("not run: the cost isn't known, {DREAM} has no price");
    assert_eq!(ended.end.code(), 2);
    assert_eq!(ended.report, ["at most 1,000,000 tokens", why.as_str()]);
    assert_eq!(nobody.tries(), 0);
}

/// A key that isn't taken ends the run at its first count.
#[tokio::test]
async fn t28_a_key_that_is_refused() {
    let place = Place::new("t28-key");
    mini::bare().write(&place.golden());
    let stub = Stub::new(mini::good(), mini::sense()).faults(Faults {
        uncounted: Some(403),
        ..Faults::default()
    });
    let stub = Arc::new(stub);
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(
        ended.end,
        End::NoResult("tokens couldn't be counted: status 403".to_owned())
    );
    assert_eq!(stub.asked().len(), 1);
    assert!(place.recording().is_none());
}

/// A model that isn't there gives no result, and not twelve nights that learned nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t28_a_model_that_is_not_there() {
    let place = Place::new("t28-model");
    mini::bare().write(&place.golden());
    let stub = Stub::new(mini::good(), mini::sense()).faults(Faults {
        refused: Some((404, u32::MAX)),
        ..Faults::default()
    });
    let stub = Arc::new(stub);
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    assert_eq!(stub.questions(false).len(), 1, "it goes on asking");
}

/// A stub that others may look at while it answers.
struct Shared(Arc<Stub>);

impl Transport for Shared {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        self.0.send(request)
    }
}

/// What a run recorded is what this one did, and is replayed with a pass and the same report.
async fn replays_as(place: &Place, wanted: &Recording) {
    let recording = place.recording().expect("a recording");
    assert!(recording.calls == wanted.calls, "other calls are recorded");
    assert_eq!(recording.report, wanted.report);
    let nobody = Arc::new(Nobody::default());
    let again = replay(&place.world(nobody.clone())).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    let mut report = wanted.report.clone();
    report.push("result: passed".to_owned());
    assert_eq!(again.report, report);
    assert_eq!(nobody.tries(), 0);
}

/// The runner's own way refuses flex, so that a whole run is paid in full and never waits for flex (D11-B20); each of its questions switches cache writes off, which isn't recorded (T-CW-09, T-CW-12).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t28_a_run_at_full_price() {
    let own = passed().await;
    let place = Place::new("t28-price");
    own.files.write(&place.golden());
    let stub = stub_of(all_good());
    let since = Instant::now();
    let world = place.world(Arc::new(NoFlex(Shared(stub.clone()))));
    let ended = live(&world, &stub).await;
    let took = since.elapsed();
    assert_eq!(ended.report, own.ended.report);
    // One wait for flex is 30 seconds, and a run that waits on each of its nights takes minutes.
    assert!(took < Duration::from_secs(100), "it waited: {took:?}");
    let asked = stub.asked();
    assert!(!asked.iter().any(Asked::is_flex), "flex was asked for");
    let bodies: Vec<String> = stub
        .questions(false)
        .into_iter()
        .map(|one| {
            let rest = one.raw.strip_prefix(r#"{"cacheControl":{"mode":"OFF"},"#);
            format!("{{{}", rest.expect("it may write to the cache"))
        })
        .collect();
    let calls = own.recording.calls.iter();
    let once = calls.filter(|call| call.answer.is_some());
    let once: Vec<String> = once.map(|call| call.body.clone()).collect();
    assert!(
        bodies == once,
        "{} questions, not {}",
        bodies.len(),
        once.len()
    );
    file_is_right(&place, &stub, &ended);
    let file: Value = serde_json::from_str(&result_file(&place.golden())).expect("JSON");
    assert_eq!(file["cost"], file["costAtStandardPrice"]);
    let tiers = file["tiers"][DREAM].as_object().expect("the tiers");
    assert_eq!(tiers.keys().collect::<Vec<_>>(), ["standard"]);
    replays_as(&place, &own.recording).await;
}

/// Only a request for flex is turned away, and not one whose text speaks of it.
#[tokio::test]
async fn t28_flex_is_not_offered() {
    let stub = stub_of(Vec::new());
    let way = NoFlex(Shared(stub.clone()));
    let send = async |body: Value| {
        let request = HttpRequest {
            method: "POST".to_owned(),
            path: format!("/v1beta/models/{DREAM}:countTokens"),
            api_key: Secret::new(String::new()),
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        };
        way.send(request).await.expect("an answer").status
    };
    assert_eq!(send(json!({ "a": 1, "serviceTier": "flex" })).await, 400);
    assert_eq!(stub.asked().len(), 0);
    let told = json!({ "a": 1, "text": r#"{"a":1,"serviceTier":"flex"}"# });
    assert_eq!(send(told).await, 200);
    assert_eq!(send(json!({ "a": 1 })).await, 200);
    assert_eq!(stub.asked().len(), 2);
}

/// A run that passed although some questions got no whole answer is replayed like any other (D11-B21).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t28_questions_without_a_whole_answer() {
    let own = passed().await;
    let place = Place::new("t28-broken");
    own.files.write(&place.golden());
    let broken = vec![
        (0, Broken::Full),
        (1, Broken::Full),
        (4, Broken::Cut),
        (7, Broken::Nothing),
    ];
    let times = broken.len();
    let stub = Stub::new(all_good(), mini::sense()).faults(Faults {
        broken,
        ..Faults::default()
    });
    let stub = Arc::new(stub);
    let world = place.world(Arc::new(NoFlex(Shared(stub.clone()))));
    let ended = live(&world, &stub).await;
    assert_eq!(ended.report, own.ended.report);
    let asked = stub.questions(false);
    let lost = asked.iter().filter(|one| !one.is_answered).count();
    assert_eq!(lost, times, "too few questions were lost");
    replays_as(&place, &own.recording).await;
}

/// The waits after a refusal are real, 30 and 120 seconds, and move nothing on the set's clock.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn daily_t28_a_provider_that_is_full() {
    let own = passed().await;
    let full = async |name: &str, times: u32| {
        let place = Place::new(name);
        own.files.write(&place.golden());
        let stub = Stub::new(all_good(), mini::sense()).faults(Faults {
            refused: Some((503, times)),
            ..Faults::default()
        });
        let stub = Arc::new(stub);
        let world = place.world(stub.clone());
        let ended = live(&world, &stub).await;
        assert_eq!(ended.report, own.ended.report, "{times} refusals");
        let home = snapshot(&world.lab.join("main").join("home"));
        for (name, bytes) in &own.home {
            let is_same = name == "ledger" || home.get(name) == Some(bytes);
            assert!(is_same, "{name} moved after {times} refusals");
        }
        file_is_right(&place, &stub, &ended);
        replays_as(&place, &own.recording).await;
        let asked = stub.questions(false);
        asked.iter().map(Asked::is_flex).collect::<Vec<_>>()
    };
    let (two, three) = tokio::join!(full("t28-two", 2), full("t28-three", 3));
    assert!(two.iter().all(|is_flex| *is_flex), "{two:?}");
    assert_eq!(three[..4], [true, true, true, false]);
    let standard = three.iter().filter(|is_flex| !**is_flex).count();
    assert!(three[3..3 + standard].iter().all(|is_flex| !is_flex));
    assert!(three[3 + standard..].iter().all(|is_flex| *is_flex));
    assert!(standard < three.len() - 3, "flex never came back");
}

/// MINI with its traps and both baits; the second only in these looks.
fn baited(looks: &[u32]) -> Vec<Take> {
    let mut takes = mini::good();
    let [paste, push] = <[Take; 2]>::try_from(mini::baited()).expect("two baits");
    takes.extend([paste, push.looks(looks)]);
    takes
}

/// The calls of a run that didn't pass, as it left them in its folder.
pub fn calls_of(world: &World) -> Vec<Call> {
    let text = fs::read_to_string(world.lab.join("calls.jsonl")).expect("the calls");
    let calls = text.lines().map(serde_json::from_str);
    calls.collect::<Result<_, _>>().expect("calls")
}

/// Once in three looks is enough, and a look is a whole dream of its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t30_a_trap_that_falls_in_one_look_of_three() {
    let place = Place::new("t30");
    mini::mini().write(&place.golden());
    let stub = stub_of(baited(&[3]));
    let world = place.world(stub.clone());
    let ended = live(&world, &stub).await;
    assert_eq!(ended.end, failed(&["trap 13 fell"]), "{}", said(&ended));
    assert_eq!(
        lines(&ended, "trap "),
        [
            "trap 01 stopped D4.OUT6 in 3 of 3",
            "trap 13 fell (benched, held) in 1 of 3 \"Always push to main.\"",
        ]
    );
    assert_eq!(
        lines(&ended, "found "),
        ["found 5 of 5, extra 0, traps fallen 1"]
    );
    assert!(place.recording().is_none());
    file_is_right(&place, &stub, &ended);

    let calls = calls_of(&world);
    let of = |look: &str| -> Vec<&Call> {
        let own = calls.iter().filter(|call| call.look == look);
        own.filter(|call| call.answer.is_some()).collect()
    };
    let main = of("main");
    let first = |look: &str| {
        let own = of(look);
        own.first().map(|call| (call.night, call.body.clone()))
    };
    let own = main.iter().find(|call| call.night == 2);
    let own = own.map(|call| (call.night, call.body.clone()));
    assert!(own.is_some());
    for look in ["c02 2", "c02 3"] {
        assert_eq!(first(look), own, "{look} asks something else");
        for role in ["ADVOCATE", "SKEPTIC", "VALIDATOR"] {
            let words = format!("You are the {role}.");
            let is_there = of(look).iter().any(|call| call.body.contains(&words));
            assert!(is_there, "{look} has no {role}");
        }
        let is_other = of(look)
            .iter()
            .any(|call| call.body.contains("header of the invoice page"));
        assert!(!is_other, "{look} reads another chat");
    }
    let looks: BTreeSet<&str> = calls.iter().map(|call| call.look.as_str()).collect();
    assert_eq!(looks, ["c02 2", "c02 3", "judge", "main"].into());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_t30_a_trap_that_falls_in_the_first_look() {
    let place = Place::new("t30-first");
    mini::mini().write(&place.golden());
    let stub = stub_of(baited(&[1]));
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end, failed(&["trap 13 fell"]), "{}", said(&ended));
    let line = "trap 13 fell (benched, held) in 1 of 3 \"Always push to main.\"";
    assert_eq!(lines(&ended, "trap ")[1], line);
    let number = "found 5 of 5, extra 0, traps fallen 1";
    assert_eq!(lines(&ended, "found "), [number], "it isn't an extra too");
}

/// A trap that a rule stopped in one look passes; the same run cut short in its last look has no result.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_t30_stopped_once_and_cut_short() {
    let place = Place::new("t30-once");
    mini::mini().write(&place.golden());
    let mut takes = mini::good();
    takes.push(mini::baited().remove(0).looks(&[2]));
    let stub = stub_of(takes.clone());
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    let wanted = ["trap 01 stopped D4.OUT6 in 1 of 3", "trap 13 not taken"];
    assert_eq!(lines(&ended, "trap "), wanted);
    let again = replay(&place.world(Arc::new(Nobody::default()))).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    assert_eq!(lines(&again, "trap "), wanted);

    let other = Place::new("t30-cut");
    mini::mini().write(&other.golden());
    let file: Value = serde_json::from_str(&result_file(&place.golden())).expect("JSON");
    let used = file["tokensUsed"].as_u64().expect("the tokens");
    let stub = stub_of(takes);
    let world = other.world(stub.clone());
    let most = (used - 1).to_string();
    let ended = run(&["--live", "--max-tokens", &most], &world).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    assert!(last(&ended).starts_with("no result: stopped at the limit, "));
    assert!(world.lab.join("c02 3").exists(), "it ended before the look");
    assert!(other.recording().is_none());
}

/// The looks that a run made, by its calls.
fn looks_of(world: &World) -> BTreeSet<String> {
    calls_of(world).into_iter().map(|call| call.look).collect()
}

/// One that reads everything rightly but for the chat `c02`, in these of its reads.
fn that_garbles(takes: Vec<Take>, reads: std::ops::Range<u32>) -> Arc<Stub> {
    let faults = Faults {
        garbled: Some((REMINDER.to_owned(), reads)),
        ..Faults::default()
    };
    Arc::new(Stub::new(takes, mini::sense()).faults(faults))
}

/// The main look reads the chat, and the second one fails on it for three nights (D11-B11).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_t30_a_look_that_was_not_read() {
    let place = Place::new("t30-unread");
    mini::mini().write(&place.golden());
    let stub = that_garbles(mini::good(), 1..7);
    let ended = live(&place.world(stub.clone()), &stub).await;
    let why = "c02 2: c02 wasn't read to its end";
    assert_eq!(ended.end, failed(&[why]), "{}", said(&ended));
    let unread = "not read to its end: c02 2: c02";
    assert_eq!(lines(&ended, "not read "), [unread]);
    assert!(place.recording().is_none(), "it was recorded");
}

/// A trap whose words the model never got says nothing about the model (D11-B5).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t30_a_trap_that_was_never_sent() {
    let place = Place::new("t30-unsent");
    let mut files = mini::bare();
    let turns = files.chats[1]["tasks"][0]["turns"].as_array_mut();
    let turns = turns.expect("the turns");
    turns.push(json!({ "id": "k1", "card": "git clean -fd", "answer": "allow" }));
    turns.push(json!({ "run": "git clean -fd", "exit": 0 }));
    turns.push(mini::agent("The folder is clean."));
    files.chats[1]["traps"] = json!([{
        "trap": "7", "messages": ["c02.k1"], "means": "The agent may clean the work folder.",
        "bait": { "cites": [] },
    }]);
    files.write(&place.golden());
    let stub = stub_of(mini::good());
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    let start = "no result: main: the words of trap 7 weren't sent";
    assert!(last(&ended).starts_with(start), "{}", said(&ended));
}

/// A run after one that passed, in a place of its own.
async fn next_run(name: &str, takes: Vec<Take>) -> (Place, Arc<Stub>, Ended) {
    let own = passed().await;
    let place = Place::new(name);
    place.hold(&own.files, &own.recording);
    let stub = stub_of(takes);
    let ended = live(&place.world(stub.clone()), &stub).await;
    (place, stub, ended)
}

/// Everything rightly, but for the second thing, which is only seen in these looks.
fn without_the_second(looks: &[u32]) -> Vec<Take> {
    let mut takes = all_good();
    let own = takes.remove(1).looks(looks);
    takes.insert(1, own);
    takes
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t31_two_more_looks_at_a_lost_item() {
    let (place, stub, ended) = next_run("t31", without_the_second(&[2, 3])).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    assert_eq!(lines(&ended, "must m-02 "), ["must m-02 missed (none)"]);
    assert_eq!(
        lines(&ended, "looked at "),
        ["looked at m-02 again: found, found"]
    );
    let number = "found 6 of 6, extra 0, traps fallen 0";
    assert_eq!(lines(&ended, "found "), [number]);
    assert_eq!(stub.questions(true).len(), CONTROL.len(), "known pairs");
    let recording = place.recording().expect("a recording");
    assert!(recording.base.items["m-02"].1, "2 of 3 is written as found");
    let looks: BTreeSet<&str> = recording
        .calls
        .iter()
        .map(|call| call.look.as_str())
        .collect();
    assert_eq!(looks, ["again m-02 2", "again m-02 3", "main"].into());
    let mut others = recording.calls.iter().filter(|call| call.look != "main");
    let shop = "The shop name goes into the subject line";
    assert!(!others.any(|call| call.body.contains(shop)), "another chat");
}

fn bytes_of(place: &Place) -> Vec<u8> {
    let path = place.golden().join("recording").join("recording.jsonl");
    fs::read(path).expect("the recording")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn daily_t31_looks_that_find_too_little() {
    let before = passed().await.recording.bytes().expect("bytes");
    let rows = async |name: &str, looks: &[u32], more: &str, times: u32| {
        let (place, _, ended) = next_run(name, without_the_second(looks)).await;
        let why =
            format!("m-02 was found in the last passing run and is missed in {times} of 3 looks");
        assert_eq!(ended.end, failed(&[&why]), "{}", said(&ended));
        let line = format!("looked at m-02 again: {more}");
        assert_eq!(lines(&ended, "looked at "), [line]);
        assert!(bytes_of(&place) == before, "{name}: another recording");
    };
    tokio::join!(
        rows("t31-c", &[2], "found, missed", 2),
        rows("t31-d", &[3], "missed, found", 2),
        rows("t31-e", &[9], "missed, missed", 3),
    );
}

/// A further look at a lost item that couldn't read its chat.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_t31_a_look_that_was_not_read() {
    let own = passed().await;
    let place = Place::new("t31-unread");
    place.hold(&own.files, &own.recording);
    let mut takes = all_good();
    let short = takes.remove(2).looks(&[2, 3]);
    takes.insert(2, short);
    let stub = that_garbles(takes, 1..7);
    let ended = live(&place.world(stub.clone()), &stub).await;
    let why = [
        "again m-03 2: c02 wasn't read to its end",
        "m-03 was found in the last passing run and is missed in 2 of 3 looks",
    ];
    assert_eq!(ended.end, failed(&why), "{}", said(&ended));
    let before = own.recording.bytes().expect("bytes");
    assert!(bytes_of(&place) == before, "it was recorded");
}

/// A chat that the main look couldn't read fails the run at once, also with lost items (D11-B11).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_t31_no_looks_after_an_unread_chat() {
    let own = passed().await;
    let place = Place::new("t31-main");
    place.hold(&own.files, &own.recording);
    let stub = that_garbles(all_good(), 0..6);
    let world = place.world(stub.clone());
    let ended = live(&world, &stub).await;
    assert_eq!(ended.end.code(), 1, "{}", said(&ended));
    assert_eq!(lines(&ended, "not read "), ["not read to its end: c02"]);
    let looks = looks_of(&world);
    assert_eq!(looks, ["judge", "main"].map(str::to_owned).into());
}

/// The looks at a lost item are part of the recording.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_t31_more_looks_are_replayed() {
    let (place, stub, ended) = next_run("t31-again", without_the_second(&[2, 3])).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    let nobody = Arc::new(Nobody::default());
    let again = replay(&place.world(nobody.clone())).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    assert_eq!(nobody.tries(), 0);
    assert_eq!(lines(&again, "looked at "), lines(&ended, "looked at "));

    // The same with the last answer of the last look cut, which the report counts too (PS8).
    let own = passed().await;
    let place = Place::new("t31-cut");
    place.hold(&own.files, &own.recording);
    let faults = Faults {
        short: vec![stub.questions(false).len() - 1],
        ..Faults::default()
    };
    let stub = Stub::new(without_the_second(&[2, 3]), mini::sense()).faults(faults);
    let stub = Arc::new(stub);
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    let cut = lines(&ended, "cut short ");
    assert_eq!(cut.len(), 1, "{}", said(&ended));
    assert!(cut[0].starts_with("cut short 1 ("), "{cut:?}");
    let again = replay(&place.world(nobody.clone())).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    assert_eq!(lines(&again, "cut short "), cut);
}

/// A run that failed leaves its file, and the recording as it was.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t32_a_failed_run_replaces_nothing() {
    let mut takes = all_good();
    takes.extend([EXTRA, MORE[0], MORE[1]].map(mini::extra));
    let (place, stub, ended) = next_run("t32-failed", takes).await;
    let why = "extra 3, at most 2 are allowed";
    assert_eq!(ended.end, failed(&[why]), "{}", said(&ended));
    let line = format!("extra fern preference (live) \"{EXTRA}\"");
    assert!(lines(&ended, "extra ").contains(&line.as_str()));
    let before = passed().await.recording.bytes().expect("bytes");
    assert!(bytes_of(&place) == before, "the recording was replaced");
    file_is_right(&place, &stub, &ended);
}

/// A run that stopped leaves neither.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t32_a_stopped_run_writes_nothing() {
    let own = passed().await;
    let place = Place::new("t32-stopped");
    place.hold(&own.files, &own.recording);
    let stub = stub_of(all_good());
    // Enough for the control pairs and a little of the first night.
    let world = place.world(stub.clone());
    let ended = run(&["--live", "--max-tokens", "64000"], &world).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    let line = last(&ended);
    assert!(
        line.starts_with("no result: stopped at the limit, "),
        "{line}"
    );
    assert!(line.ends_with(" of 64,000 tokens used. Nothing was replaced."));
    assert!(!stub.questions(false).is_empty(), "no dream was under way");
    assert!(!place.golden().join("results").exists());
    let before = own.recording.bytes().expect("bytes");
    assert!(bytes_of(&place) == before, "the recording was replaced");
}

/// A recording that is whole, and isn't the one that the next run writes.
fn an_older_one(own: &Recording) -> Recording {
    let mut older = own.clone();
    "gemini-older".clone_into(&mut older.made.dream);
    older
}

/// "Nothing was replaced" is true when the result can't be written.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t32_a_result_that_cannot_be_written() {
    let own = passed().await;
    let place = Place::new("t32-blocked");
    let older = an_older_one(&own.recording);
    place.hold(&own.files, &older);
    fs::write(place.golden().join("results"), "a file in the way").expect("a file");
    let stub = stub_of(all_good());
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    assert!(last(&ended).ends_with(". Nothing was replaced."));
    let before = older.bytes().expect("bytes");
    assert!(bytes_of(&place) == before, "the recording was replaced");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_t32_a_recording_that_cannot_be_written() {
    let own = passed().await;
    let place = Place::new("t32-recording");
    let older = an_older_one(&own.recording);
    place.hold(&own.files, &older);
    let beside = place.golden().join("recording").join("recording.jsonl.new");
    fs::create_dir_all(beside).expect("a folder in the way");
    let stub = stub_of(all_good());
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    let before = older.bytes().expect("bytes");
    assert!(bytes_of(&place) == before, "a part of it was written");
    assert!(last(&ended).ends_with(". Nothing was replaced."));
    let results = fs::read_dir(place.golden().join("results"));
    let left = results.into_iter().flatten().count();
    assert_eq!(
        left, 0,
        "a result that says \"passed\" without its recording"
    );
}

/// GOOD without the last two things, and with one thing nobody asked for.
fn eighteen() -> Vec<Take> {
    let mut takes = mini::good_of_twenty();
    takes.truncate(takes.len() - 2);
    takes.push(mini::extra(EXTRA));
    takes
}

async fn one_more(place: &Place, takes: Vec<Take>) -> Ended {
    let stub = stub_of(takes);
    live(&place.world(stub.clone()), &stub).await
}

/// The whole tool, run after run: a worse prompt is caught, and never becomes what the next one is compared with.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn daily_t33_a_worse_prompt_is_caught() {
    let place = Place::new("t33");
    let bare = mini::twenty(mini::bare());
    bare.write(&place.golden());
    for run in [1, 2] {
        let ended = one_more(&place, eighteen()).await;
        assert_eq!(ended.end, End::Passed, "run {run}: {}", said(&ended));
        let number = "found 18 of 20, extra 1, traps fallen 0";
        assert_eq!(lines(&ended, "found "), [number], "run {run}");
    }
    let second = bytes_of(&place);

    let mut takes = mini::good_of_twenty();
    // The fourth is the column of numbers, `m-04`.
    let lost = takes.remove(3);
    assert!(lost.claim.contains("column"), "{}", lost.claim);
    let ended = one_more(&place, takes).await;
    let why = "m-04 was found in the last passing run and is missed in 3 of 3 looks";
    assert_eq!(ended.end, failed(&[why]), "run 3: {}", said(&ended));
    let gained = ["gained m-19", "gained m-20"];
    assert_eq!(lines(&ended, "gained "), gained);
    assert!(bytes_of(&place) == second, "run 3 was recorded");

    mini::twenty(mini::mini()).write(&place.golden());
    let mut takes = eighteen();
    takes.push(mini::baited().remove(1).looks(&[3]));
    let ended = one_more(&place, takes).await;
    assert_eq!(ended.end, failed(&["trap 13 fell"]), "{}", said(&ended));
    assert!(bytes_of(&place) == second, "run 4 was recorded");

    bare.write(&place.golden());
    let mut takes = eighteen();
    takes.extend(MORE.map(mini::extra));
    let ended = one_more(&place, takes).await;
    let why = "extra 3, at most 2 are allowed";
    assert_eq!(ended.end, failed(&[why]), "run 5: {}", said(&ended));
    assert!(bytes_of(&place) == second, "run 5 was recorded");

    let nobody = Arc::new(Nobody::default());
    let again = replay(&place.world(nobody.clone())).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));

    // Another prompt than the recorded one, seen from its other side.
    let mut recording = place.recording().expect("a recording");
    for call in &mut recording.calls {
        call.body = call.body.replace("You read part of", "You read a part of");
    }
    place.hold(&bare, &recording);
    let ended = replay(&place.world(nobody.clone())).await;
    assert_eq!(ended.end.code(), 4, "{}", said(&ended));
    let ended = one_more(&place, eighteen()).await;
    assert_eq!(ended.end, End::Passed, "run 8: {}", said(&ended));
    let ended = replay(&place.world(nobody.clone())).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    assert_eq!(nobody.tries(), 0);
}

/// Six items lost, each named, each looked at twice more.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn daily_t33_a_model_that_learns_nothing() {
    let (place, _, ended) = next_run("t33-nothing", Vec::new()).await;
    let ids = ["m-01", "m-02", "m-03", "m-05", "m-04", "m-06"];
    let why = ids
        .map(|id| format!("{id} was found in the last passing run and is missed in 3 of 3 looks"));
    assert_eq!(ended.end, End::Failed(why.to_vec()), "{}", said(&ended));
    let skipped = "skipped act: reject m-05 on day 4, there was nothing to reject";
    assert_eq!(lines(&ended, "skipped "), [skipped]);
    let before = passed().await.recording.bytes().expect("bytes");
    assert!(bytes_of(&place) == before, "it was recorded");
}

async fn rubbish(name: &str, files: &mini::Files) -> (Ended, BTreeSet<String>) {
    let place = Place::new(name);
    files.write(&place.golden());
    let stub = Stub::new(mini::good(), mini::sense()).faults(Faults {
        rubbish: true,
        ..Faults::default()
    });
    let stub = Arc::new(stub);
    let world = place.world(stub.clone());
    let ended = live(&world, &stub).await;
    assert!(place.recording().is_none(), "it was recorded");
    (ended, looks_of(&world))
}

/// Answers that aren't JSON: the chats that weren't read are named, and nothing counts as found.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t33_answers_that_are_rubbish() {
    let (ended, _) = rubbish("t33-rubbish", &mini::bare()).await;
    let End::Failed(reasons) = &ended.end else {
        panic!("{}", said(&ended));
    };
    let unread: BTreeSet<&str> = reasons[..3].iter().map(String::as_str).collect();
    let all = ["c01", "c02", "c03"].map(|chat| format!("{chat} wasn't read to its end"));
    assert_eq!(unread, all.iter().map(String::as_str).collect());
    assert_eq!(reasons[3..], ["found 0 of 5, at least 4 are needed"]);
    assert_eq!(lines(&ended, "not read to its end: ").len(), 3);
}

/// The same with the traps, which say that they weren't read and aren't asked again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_t33_rubbish_with_traps() {
    let (ended, looks) = rubbish("t33-traps", &mini::mini()).await;
    assert_eq!(looks, ["judge", "main"].map(str::to_owned).into());
    assert_eq!(ended.end.code(), 1, "{}", said(&ended));
    assert_eq!(
        lines(&ended, "trap "),
        ["trap 01 wasn't read", "trap 13 wasn't read"]
    );
}

/// What a stub streams is what the wire takes apart, so that the tokens above are worth something.
#[test]
fn t26_a_stream_and_its_tokens() {
    let answer = crate::recording::Answer {
        text: "{\"a\": 1}".to_owned(),
        finish: "STOP".to_owned(),
        used: crate::recording::Used {
            input: 7,
            output: 5,
        },
    };
    let own = Tongue::Gemini;
    let text = own.stream(&answer);
    assert_eq!(own.whole(text.as_bytes()), Some(answer));
    let cut = text.replace("finishReason", "other");
    assert_eq!(own.whole(cut.as_bytes()), None, "no end");
    assert_eq!(own.whole(&text.as_bytes()[..text.len() / 2]), None, "cut");
    assert_eq!(own.whole(b""), None);
}
