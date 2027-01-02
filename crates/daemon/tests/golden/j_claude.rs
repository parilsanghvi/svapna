//! The golden runner on Claude: how requests and answers are written, the limit, and its own files (T-C8-01, 31).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_dream::helping::short_hash;
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;

use crate::args::{self, Most, USAGE, Wish};
use crate::judge;
use crate::mini;
use crate::recording::{Answer, Call, Recording, Used};
use crate::report::End;
use crate::rig::{DREAM, Nobody, Place, last, live, passed, replay, run, said, snapshot};
use crate::run::{self, World};
use crate::stub::{Faults, INPUT, OUTPUT, Stub};
use crate::tongue::{Tongue, is_count, model_of};
use crate::wire::{self, Both, Limit, Wire};

const SONNET: &str = "claude-sonnet-5-6";
const MESSAGES: &str = "/v1/messages";
const COUNT: &str = "/v1/messages/count_tokens";
/// How the chat `c02` begins.
const REMINDER: &str = "The reminder mail sounds cold";
const PLENTY: [&str; 3] = ["--live", "--max-tokens", "90000000"];

fn answer(text: &str, finish: &str, [input, output]: [u64; 2]) -> Answer {
    Answer {
        text: text.to_owned(),
        finish: finish.to_owned(),
        used: Used { input, output },
    }
}

fn events(all: &[Value]) -> Vec<u8> {
    let one = |event: &Value| {
        let name = event["type"].as_str().expect("a type");
        format!("event: {name}\ndata: {event}\n\n")
    };
    all.iter().map(one).collect::<String>().into_bytes()
}

/// A stream as Claude sends it, with thinking, a ping, and tokens of all three kinds.
fn full_stream(stop: &str) -> Vec<Value> {
    let usage = json!({
        "input_tokens": 3, "cache_creation_input_tokens": 20, "cache_read_input_tokens": 100,
        "output_tokens": 1,
    });
    vec![
        json!({ "type": "message_start", "message": { "id": "msg_1", "content": [], "usage": usage } }),
        json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "thinking", "thinking": "" } }),
        json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "thinking_delta", "thinking": "a secret thought" } }),
        json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "signature_delta", "signature": "sig" } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "ping" }),
        json!({ "type": "content_block_start", "index": 1, "content_block": { "type": "text", "text": "" } }),
        json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "text_delta", "text": "{\"a\":" } }),
        json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "text_delta", "text": " 1}" } }),
        json!({ "type": "content_block_stop", "index": 1 }),
        json!({ "type": "message_delta", "delta": { "stop_reason": stop }, "usage": { "output_tokens": 45 } }),
        json!({ "type": "message_stop" }),
    ]
}

#[test]
fn c8_t31_a_stream_both_ways() {
    let own = Tongue::Claude;
    for (text, finish) in [
        ("{\"a\": 1}", "end_turn"),
        ("two\nlines \u{1f600} \"quoted\"", "stop_sequence"),
        ("{\"a\":", "max_tokens"),
        ("", "refusal"),
        ("half an ans", "refusal"),
    ] {
        let one = answer(text, finish, [7, 5]);
        let streamed = own.stream(&one);
        assert_eq!(own.whole(streamed.as_bytes()), Some(one), "{finish}");
    }
    for stop in ["end_turn", "refusal"] {
        let whole = own.whole(&events(&full_stream(stop)));
        let wanted = answer("{\"a\": 1}", stop, [123, 45]);
        assert_eq!(whole, Some(wanted), "all three kinds of input count");
    }
}

#[test]
fn c8_t31_a_stream_that_is_cut_has_no_answer() {
    let all = full_stream("end_turn");
    for n in 0..all.len() {
        let whole = Tongue::Claude.whole(&events(&all[..n]));
        assert_eq!(whole, None, "after {n} events");
    }
    let bytes = events(&all);
    let last = bytes.len() - "{\"type\":\"message_stop\"}\n\n".len();
    for end in 0..=last {
        assert_eq!(Tongue::Claude.whole(&bytes[..end]), None, "{end} bytes");
    }
    let mut unsaid = all.clone();
    unsaid[10] = json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" } });
    assert_eq!(Tongue::Claude.whole(&events(&unsaid)), None, "no tokens");
    unsaid[10] = json!({ "type": "message_delta", "delta": {}, "usage": { "output_tokens": 4 } });
    assert_eq!(Tongue::Claude.whole(&events(&unsaid)), None, "no reason");
}

#[test]
fn c8_t31_an_answer_is_read_in_its_own_tongue() {
    let one = answer("{}", "end_turn", [7, 5]);
    let (google, claude) = (Tongue::Gemini.stream(&one), Tongue::Claude.stream(&one));
    assert_eq!(Tongue::Gemini.whole(claude.as_bytes()), None);
    assert_eq!(Tongue::Claude.whole(google.as_bytes()), None);
}

#[test]
fn c8_t31_counts_places_and_limits() {
    let claude = Tongue::Claude;
    assert_eq!(claude.count(Some(12)), r#"{"input_tokens":12}"#);
    assert_eq!(claude.read_count(br#"{"input_tokens":12}"#), Some(12));
    for bad in [
        &b"{\"totalTokens\":12}"[..],
        b"{}",
        b"",
        b"{\"input_tokens\":",
    ] {
        assert_eq!(claude.read_count(bad), None);
    }
    assert_eq!(Tongue::Gemini.count(Some(12)), r#"{"totalTokens":12}"#);

    let google = "/v1beta/models/gemini-helium:countTokens";
    assert_eq!([MESSAGES, COUNT].map(Tongue::of), [claude; 2]);
    assert_eq!(Tongue::of(google), Tongue::Gemini);
    assert_eq!([MESSAGES, COUNT, google].map(is_count), [false, true, true]);

    let body = json!({ "model": SONNET, "max_tokens": 16_000 }).to_string();
    for path in [MESSAGES, COUNT] {
        let place = claude.place(path, body.as_bytes());
        assert_eq!(place, format!("{path}#{SONNET}"));
        assert_eq!(model_of(&place), SONNET);
        assert_eq!(Tongue::of(&place), claude, "it is read again in a replay");
    }
    assert_eq!(Tongue::Gemini.place(google, body.as_bytes()), google);
    assert_eq!(model_of(google), "gemini-helium");

    let asked: Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(claude.output_limit(&asked), Some(16_000));
    assert_eq!(claude.output_limit(&json!({})), None);
    let counted = json!({ "model": SONNET, "system": "s", "output_config": { "effort": "low" } });
    let mut whole = counted.clone();
    whole["max_tokens"] = json!(16_000);
    whole["stream"] = json!(true);
    assert_eq!(
        claude.counted(&whole, false),
        claude.counted(&counted, true)
    );
    whole["system"] = json!("t");
    assert_ne!(
        claude.counted(&whole, false),
        claude.counted(&counted, true)
    );
}

fn body(text: &str, effort: &str, most: u64, answer: &str) -> Value {
    json!({
        "model": SONNET, "max_tokens": most, "stream": true,
        "system": [{ "type": "text", "text": "You read." }],
        "messages": [{ "role": "user", "content": [{ "type": "text", "text": text }] }],
        "thinking": { "type": "adaptive" },
        "output_config": {
            "effort": effort,
            "format": { "type": "json_schema", "schema": { "type": answer } },
        },
    })
}

fn request(path: &str, body: &Value) -> HttpRequest {
    HttpRequest {
        method: "POST".to_owned(),
        path: path.to_owned(),
        api_key: Secret::new(String::new()),
        headers: Vec::new(),
        body: body.to_string().into_bytes(),
    }
}

/// The status and the body of what comes back, if anything does.
async fn send(way: &dyn Transport, path: &str, body: &Value) -> Option<(u16, Vec<u8>)> {
    let mut response = way.send(request(path, body)).await.ok()?;
    let mut got = Vec::new();
    while let Ok(Some(chunk)) = response.body.next_chunk().await {
        got.extend(chunk);
    }
    Some((response.status, got))
}

fn label() -> wire::Label {
    Arc::new(|_| "dream".to_owned())
}

fn recorded(body: &Value, answer: Answer) -> Wire {
    let call = Call {
        look: "main".to_owned(),
        night: 1,
        path: format!("{MESSAGES}#{SONNET}"),
        body: body.to_string(),
        count: None,
        answer: Some(answer),
    };
    let wire = Wire::recorded(vec![call], label(), Vec::new());
    wire.begin("main");
    wire.night(1);
    wire
}

#[tokio::test]
async fn c8_t31_a_recorded_answer_and_a_recorded_no() {
    let own = body("a", "low", 10, "object");
    for (text, finish) in [("{}", "end_turn"), ("", "refusal")] {
        let kept = answer(text, finish, [10, 5]);
        let wire = recorded(&own, kept.clone());
        let (status, got) = send(&wire, MESSAGES, &own).await.expect("an answer");
        assert_eq!((status, Tongue::Claude.whole(&got)), (200, Some(kept)));
        wire.finish();
        assert_eq!(wire.halted(), None);
    }
}

#[tokio::test]
async fn c8_t31_a_changed_byte_is_named() {
    let own = body("a", "low", 10, "object");
    let mut other_model = own.clone();
    other_model["model"] = json!("claude-opus-5-6");
    let what = |words: &str| format!("differs from the recorded request in {words}");
    for (changed, how) in [
        (body("a", "high", 10, "object"), what("the thinking level")),
        (body("a", "low", 11, "object"), what("the output limit")),
        (body("a", "low", 10, "array"), what("the answer's schema")),
        (
            other_model,
            format!("differs: the model is claude-opus-5-6, recorded {SONNET}"),
        ),
        (
            body("b", "low", 10, "object"),
            "differs from the recorded request at byte ".to_owned(),
        ),
    ] {
        let wire = recorded(&own, answer("{}", "end_turn", [10, 5]));
        assert_eq!(send(&wire, MESSAGES, &changed).await, None, "{how}");
        let Some(End::LiveIsDue(why)) = wire.halted() else {
            panic!("{how}: {:?}", wire.halted());
        };
        assert!(
            why.starts_with(&format!("call 1 (N1, dream) {how}")),
            "{why}"
        );
    }
}

/// What Claude sends back for one question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comes {
    Whole,
    Declined,
    /// Half an answer and no end.
    Cut,
    /// A whole one that doesn't say what it cost.
    Unsaid,
    Busy,
    Nothing,
}

/// Counts 1,000 for each question and answers by a list.
struct Claude {
    comes: Mutex<Vec<Comes>>,
    asked: AtomicUsize,
}

impl Claude {
    fn new(comes: &[Comes]) -> Arc<Self> {
        let comes = comes.iter().rev().copied().collect();
        Arc::new(Self {
            comes: Mutex::new(comes),
            asked: AtomicUsize::new(0),
        })
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

impl Transport for Claude {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        if is_count(&request.path) {
            let count = Tongue::Claude.count(Some(1_000));
            return Box::pin(async move { Ok(wire::respond(200, count)) });
        }
        self.asked.fetch_add(1, Ordering::SeqCst);
        let mut comes = self.comes.lock().unwrap_or_else(PoisonError::into_inner);
        let comes = comes.pop().unwrap_or(Comes::Whole);
        let whole = |finish: &str| Tongue::Claude.stream(&answer("{}", finish, [1_000, 500]));
        let response = match comes {
            Comes::Whole => Ok(wire::respond(200, whole("end_turn"))),
            Comes::Declined => Ok(wire::respond(200, whole("refusal"))),
            Comes::Cut => {
                let text = whole("end_turn").replace("message_stop", "ping");
                Ok(wire::respond(200, text))
            }
            Comes::Unsaid => {
                let text = whole("end_turn").replace("output_tokens", "nothing");
                Ok(wire::respond(200, text))
            }
            Comes::Busy => Ok(wire::respond(529, String::new())),
            Comes::Nothing => Err(TransportError::Io),
        };
        Box::pin(async move { response })
    }
}

/// Counts a question and asks it, as svapna does; whether the run goes on.
async fn ask(wire: &Wire, n: usize) -> bool {
    let whole = body(&format!("question {n}"), "low", 8_000, "object");
    let mut counted = whole.clone();
    let own = counted.as_object_mut().expect("an object");
    own.remove("max_tokens");
    own.remove("stream");
    if send(wire, COUNT, &counted).await.is_some() {
        send(wire, MESSAGES, &whole).await;
    }
    wire.halted().is_none()
}

#[tokio::test]
async fn c8_t31_the_limit_on_claude() {
    for (most, calls) in [
        (8_999, 0),
        (9_000, 1),
        (10_499, 1),
        (10_500, 2),
        (13_500, 4),
    ] {
        let claude = Claude::new(&[]);
        let wire = Wire::live(claude.clone(), Limit::Tokens(most), label(), Vec::new());
        let mut n = 0;
        while ask(&wire, n).await {
            n += 1;
            assert!(n < 100, "{most} never stops");
        }
        assert_eq!((n, claude.asked()), (calls, calls), "{most}");
        assert!(wire.used() <= most, "{most}");
        assert!(matches!(wire.halted(), Some(End::NoResult(_))), "{most}");
    }
}

#[tokio::test]
async fn c8_t31_what_each_end_costs_on_claude() {
    for (comes, used, is_kept) in [
        (Comes::Whole, 1_500, true),
        (Comes::Declined, 1_500, true),
        (Comes::Cut, 9_000, false),
        (Comes::Unsaid, 9_000, false),
        (Comes::Busy, 0, false),
        (Comes::Nothing, 9_000, false),
    ] {
        let claude = Claude::new(&[comes]);
        let wire = Wire::live(claude.clone(), Limit::Tokens(100_000), label(), Vec::new());
        assert!(ask(&wire, 0).await, "{comes:?}");
        assert_eq!(wire.used(), used, "{comes:?}");
        let kept = wire.calls().iter().any(|call| call.answer.is_some());
        assert_eq!(kept, is_kept, "{comes:?}");
        let calls = wire.calls().len();
        assert_eq!(calls, if is_kept { 2 } else { 0 }, "{comes:?}");
        let paid = if is_kept {
            vec![(SONNET, "standard")]
        } else {
            Vec::new()
        };
        let spent = wire.spent();
        let spent: Vec<(&str, &str)> = spent.keys().map(|(m, t)| (m.as_str(), *t)).collect();
        assert_eq!(spent, paid, "{comes:?}");
    }
}

#[tokio::test]
async fn c8_t31_nothing_leaves_for_claude_uncounted() {
    let claude = Claude::new(&[]);
    let wire = Wire::live(claude.clone(), Limit::Tokens(100_000), label(), Vec::new());
    let whole = body("a", "low", 10, "object");
    assert_eq!(send(&wire, MESSAGES, &whole).await, None);
    let why = End::NoResult("a request wasn't counted".to_owned());
    assert_eq!((claude.asked(), wire.halted()), (0, Some(why)));
}

/// Each request goes to its own provider, and none to Claude in a run that has no way there.
#[tokio::test]
async fn c8_t31_two_ways_as_one() {
    let (google, claude) = (Arc::new(Nobody::default()), Arc::new(Nobody::default()));
    let both = Both {
        gemini: google.clone(),
        claude: Some(claude.clone()),
    };
    let empty = json!({});
    let gemini = "/v1beta/models/gemini-helium:countTokens";
    for (path, tries) in [(MESSAGES, (0, 1)), (COUNT, (0, 2)), (gemini, (1, 2))] {
        let _ = both.send(request(path, &empty)).await;
        assert_eq!((google.tries(), claude.tries()), tries, "{path}");
    }
    let alone = Both {
        gemini: google.clone(),
        claude: None,
    };
    for path in [MESSAGES, COUNT] {
        let sent = alone.send(request(path, &empty)).await;
        assert!(matches!(sent, Err(TransportError::Build)), "{path}");
    }
    assert_eq!(google.tries(), 1, "Claude's went to Google");
}

#[test]
fn c8_t31_which_model_a_run_is_for() {
    let own = |args: &[&str]| args::model(args.iter().map(|arg| (*arg).to_owned()).collect());
    let left =
        |args: &[&str]| -> Vec<String> { args.iter().map(|arg| (*arg).to_owned()).collect() };
    let sonnet = Some(SONNET.to_owned());
    let rows: [(&[&str], (Option<String>, Vec<String>)); 4] = [
        (&[], (None, left(&[]))),
        (&["--live"], (None, left(&["--live"]))),
        (&["--model", SONNET], (sonnet.clone(), left(&[]))),
        (
            &["--live", "--model", SONNET, "--max-tokens", "5"],
            (sonnet, left(&["--live", "--max-tokens", "5"])),
        ),
    ];
    for (args, wanted) in rows {
        assert_eq!(own(args), Ok(wanted), "{args:?}");
    }
    let (_, rest) = own(&["--live", "--model", SONNET, "--max-tokens", "5"]).expect("a model");
    assert_eq!(
        args::read(&rest),
        Ok(Wish::Live {
            most: Most::Tokens(5)
        })
    );
    for bad in [
        &["--model"][..],
        &["--live", "--model"],
        &["--model", "--live"],
        &["--model", SONNET, "--model", SONNET],
    ] {
        let why = format!("--model needs one name; {USAGE}");
        assert_eq!(own(bad), Err(why), "{bad:?}");
    }
}

fn on_claude(place: &Place, inner: Arc<dyn Transport>) -> World {
    World {
        of: "-claude".to_owned(),
        models: (SONNET.to_owned(), SONNET.to_owned()),
        ..place.world(inner)
    }
}

fn all_good() -> Stub {
    let mut takes = mini::good();
    takes.push(mini::push_habit());
    Stub::new(takes, mini::sense())
}

/// Every file below a folder but the set's, with its bytes.
fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut all = BTreeMap::new();
    for own in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = own.file_name().to_string_lossy().into_owned();
        if own.path().is_dir() {
            let inner = files(&own.path()).into_iter();
            let is_set = name == "set";
            all.extend(
                inner
                    .filter(|_| !is_set)
                    .map(|(file, bytes)| (format!("{name}/{file}"), bytes)),
            );
        } else {
            all.insert(name, fs::read(own.path()).expect("a file"));
        }
    }
    all
}

/// A home's lines with Gemini's model in place of Claude's, and each long hash as the place it first came in: a memory names the model it was learned with, so its commit has another hash.
fn alike(home: &BTreeMap<String, Vec<u8>>) -> Vec<(&String, String)> {
    let is_end = |c: char| !c.is_ascii_alphanumeric();
    let mut known: Vec<String> = Vec::new();
    let mut all = Vec::new();
    for (name, bytes) in home {
        let text = String::from_utf8_lossy(bytes).replace(SONNET, DREAM);
        let text = text.replace(&short_hash(SONNET), &short_hash(DREAM));
        for line in text.lines() {
            let mut own = String::new();
            for word in line.split_inclusive(is_end) {
                let hash = word.trim_end_matches(is_end);
                if hash.len() < 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                    own.push_str(word);
                    continue;
                }
                let at = known.iter().position(|one| one == hash);
                let at = at.unwrap_or_else(|| {
                    known.push(hash.to_owned());
                    known.len() - 1
                });
                let _ = write!(own, "#{at}{}", &word[hash.len()..]);
            }
            all.push((name, own));
        }
    }
    all
}

/// The same answers on Claude give the same report and the same home, in files of Claude's own, and a replay asks nobody.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c8_t01_a_whole_run_on_claude() {
    let own = passed().await;
    let place = Place::new("c8t01");
    place.hold(&own.files, &own.recording);
    let results = place.golden().join("results");
    fs::create_dir_all(&results).expect("a folder");
    fs::write(results.join("geminis.json"), "{}").expect("a result of Gemini's");
    let before = files(&place.golden());

    let stub = Arc::new(all_good());
    let world = on_claude(&place, stub.clone());
    let ended = live(&world, &stub).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    // $9.00 a million out for 90,000,000 tokens; only Gemini has a cheaper tier.
    let most = "at most 90,000,000 tokens, at most $810.00";
    assert_eq!(ended.report[0], most);
    assert_eq!(
        own.ended.report[0],
        format!("{most} (at most $405.00 on flex)")
    );
    assert_eq!(ended.report[1..], own.ended.report[1..]);
    let home = snapshot(&world.lab.join("main").join("home"));
    assert_eq!(
        home.keys().collect::<Vec<_>>(),
        own.home.keys().collect::<Vec<_>>()
    );
    let (ours, geminis) = (alike(&home), alike(&own.home));
    assert_eq!(ours.len(), geminis.len());
    for (one, other) in ours.iter().zip(&geminis) {
        assert_eq!(one, other);
    }

    for asked in stub.asked() {
        let is_claudes = Tongue::of(&asked.path) == Tongue::Claude;
        assert_eq!(is_claudes, !asked.is_judge(), "{}", asked.path);
        assert!(!asked.is_flex(), "a half price was asked for");
        if is_claudes {
            let body: Value = serde_json::from_str(&asked.raw).expect("JSON");
            assert_eq!(body["model"], SONNET);
        }
    }
    let after = files(&place.golden());
    let mut new = after.clone();
    new.retain(|name, _| !before.contains_key(name));
    for (name, bytes) in &before {
        assert!(after.get(name) == Some(bytes), "{name} was Gemini's");
    }
    let is_own = |name: &String| {
        name == "recording-claude/recording.jsonl" || name.starts_with("results-claude/")
    };
    assert_eq!((new.len(), new.keys().all(is_own)), (2, true));

    let (_, result) = new
        .iter()
        .find(|(name, _)| name.starts_with("results"))
        .expect("a result");
    let result: Value = serde_json::from_slice(result).expect("JSON");
    assert_eq!(result["exitCode"], 0);
    let made = &result["made"];
    assert_eq!(
        (&made["dream"], &made["skeptic"]),
        (&json!(SONNET), &json!(SONNET))
    );
    assert_eq!(made["logic"], run::logic());
    let asked = u64::try_from(stub.questions(false).len()).expect("a number");
    let used = json!({ "standard": [asked * INPUT, asked * OUTPUT] });
    assert_eq!(result["tiers"][SONNET], used);

    let folder = place.golden().join("recording-claude");
    let recording = Recording::read(&folder).expect("a whole recording");
    assert_eq!(json!(recording.made), *made, "build.rs asks for the same");
    let nobody = Arc::new(Nobody::default());
    let world = World {
        key: None,
        price: |_| None,
        ..on_claude(&place, nobody.clone())
    };
    let again = replay(&world).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    let on_gemini = replay(&place.world(nobody.clone())).await;
    assert_eq!(on_gemini.end, End::Passed, "{}", said(&on_gemini));
    assert_eq!(nobody.tries(), 0, "a replay asked somebody");
    assert!(files(&place.golden()) == after, "a replay writes nothing");
}

/// A run with another model of Claude's has folders of its own, so the one that decides what is offered stays (G5).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c8_t31_another_model_keeps_its_own_folders() {
    const OPUS: &str = "claude-opus-5-6";
    let own = passed().await;
    let place = Place::new("c8t31-opus");
    own.files.write(&place.golden());
    for folder in ["recording-claude", "results-claude"] {
        let folder = place.golden().join(folder);
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("recording.jsonl"), "Sonnet's").expect("a file");
    }
    let before = files(&place.golden());
    let world = |inner: Arc<dyn Transport>| World {
        of: format!("-{OPUS}"),
        models: (OPUS.to_owned(), OPUS.to_owned()),
        ..place.world(inner)
    };
    let stub = Arc::new(all_good());
    let ended = live(&world(stub.clone()), &stub).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    let after = files(&place.golden());
    for (name, bytes) in &before {
        assert!(after.get(name) == Some(bytes), "{name} was Sonnet's");
    }
    let mut new: Vec<&String> = after.keys().collect();
    new.retain(|name| !before.contains_key(*name));
    assert_eq!(new.len(), 2, "{new:?}");
    assert_eq!(new[0], "recording-claude-opus-5-6/recording.jsonl");
    assert!(new[1].starts_with("results-claude-opus-5-6/"), "{new:?}");
    let nobody = Arc::new(Nobody::default());
    let again = replay(&world(nobody.clone())).await;
    assert_eq!((again.end, nobody.tries()), (End::Passed, 0));
}

/// Whatever stops a live run on Claude leaves the last recordings of both as they were.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c8_t31_a_run_without_a_pass_replaces_nothing() {
    let own = passed().await;
    let place = Place::new("c8t31-stops");
    place.hold(&own.files, &own.recording);
    let claudes = place.golden().join("recording-claude");
    fs::create_dir_all(&claudes).expect("a folder");
    fs::write(claudes.join("recording.jsonl"), "the last one").expect("a recording");
    let before = files(&place.golden());

    let nobody = Arc::new(Nobody::default());
    let on = |world: World| async move { run(&PLENTY, &world).await };
    let no_key = on(World {
        key: None,
        ..on_claude(&place, nobody.clone())
    })
    .await;
    assert_eq!(last(&no_key), "not run: there is no key for a live run");
    let no_price = on(World {
        price: |model| (model != SONNET).then_some((1.5, 9.0)),
        ..on_claude(&place, nobody.clone())
    })
    .await;
    let why = format!("not run: the cost isn't known, {SONNET} has no price");
    assert_eq!(last(&no_price), why);
    let judges = on(World {
        models: (judge::MODEL.to_owned(), SONNET.to_owned()),
        ..on_claude(&place, nobody.clone())
    })
    .await;
    let why = format!("not run: the judge {} is under test", judge::MODEL);
    assert_eq!(last(&judges), why);
    assert_eq!(nobody.tries(), 0);
    let codes = [&no_key, &no_price, &judges].map(|ended| ended.end.code());
    assert_eq!(codes, [2; 3]);

    // The control pairs of the judge take 27,000, so this ends among the dream's questions.
    let stub = Arc::new(all_good());
    let args = ["--live", "--max-tokens", "60000"];
    let ended = run(&args, &on_claude(&place, stub.clone())).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    assert!(
        last(&ended).contains("stopped at the limit"),
        "{}",
        last(&ended)
    );
    assert_ne!(stub.questions(false).len(), 0);
    for (status, is_counting) in [(401, true), (404, false)] {
        let faults = if is_counting {
            Faults {
                uncounted: Some(status),
                ..Faults::default()
            }
        } else {
            Faults {
                refused: Some((status, u32::MAX)),
                ..Faults::default()
            }
        };
        let stub = Arc::new(all_good().faults(faults));
        let ended = run(&PLENTY, &on_claude(&place, stub.clone())).await;
        assert_eq!(ended.end.code(), 3, "{status}: {}", said(&ended));
        assert!(stub.questions(false).len() < 2, "{status}: it goes on");
    }
    assert!(files(&place.golden()) == before, "something was written");
}

/// A part that Claude declines is asked for once a night on three nights, and the run fails without a recording.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c8_t31_a_run_with_a_declined_part() {
    let own = passed().await;
    let place = Place::new("c8t31-no");
    own.files.write(&place.golden());
    let stub = Arc::new(all_good().faults(Faults {
        declined: Some(REMINDER.to_owned()),
        ..Faults::default()
    }));
    let ended = live(&on_claude(&place, stub.clone()), &stub).await;
    assert_eq!(ended.end.code(), 1, "{}", said(&ended));
    assert!(
        said(&ended).contains("not read to its end: c02"),
        "{}",
        said(&ended)
    );
    let asked = stub.questions(false);
    let declined = asked.iter().filter(|one| one.raw.contains(REMINDER));
    assert_eq!(declined.count(), 3, "once on each of three nights");
    let written = files(&place.golden());
    let names: Vec<&String> = written.keys().collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].starts_with("results-claude/"), "{names:?}");
}
