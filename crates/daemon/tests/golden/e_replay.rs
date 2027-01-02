//! A replay needs nothing, gives the same bytes, and says so when anything has changed (T-D11-18 to 21).

use std::fs;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use svapna_daemon_lib::provider::{HttpRequest, Transport as _};
use svapna_protocol::Secret;

use crate::mini::MEMORY;
use crate::recording::{Answer, Call, FILE, Recording, Used};
use crate::report::End;
use crate::rig::{Nobody, Passed, Place, last, lines, passed, replay, said, snapshot};
use crate::run::{self, Ended, World};
use crate::set::hex;
use crate::wire::Wire;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t18_a_replay_needs_nothing_and_gives_the_same() {
    let own = passed().await;
    let places = [
        Place::new("t18"),
        Place::new("t18-a-folder-with-a-longer-name"),
    ];
    let nobody = Arc::new(Nobody::default());
    let worlds = places.each_ref().map(|place| {
        place.hold(&own.files, &own.recording);
        World {
            key: None,
            price: |_| None,
            ..place.world(nobody.clone())
        }
    });
    let since = Instant::now();
    let (one, other) = tokio::join!(replay(&worlds[0]), replay(&worlds[1]));
    println!("two replays at once took {:?}", since.elapsed());
    let mut wanted = own.recording.report.clone();
    wanted.push("result: passed".to_owned());
    for (ended, world) in [(&one, &worlds[0]), (&other, &worlds[1])] {
        assert_eq!(ended.end, End::Passed, "{}", said(ended));
        assert_eq!(ended.report, wanted);
        let home = snapshot(&world.lab.join("main").join("home"));
        assert!(home.len() > 5, "the comparison looks at too little");
        let names: Vec<&String> = home.keys().collect();
        assert_eq!(names, own.home.keys().collect::<Vec<_>>());
        for (name, bytes) in &home {
            assert!(own.home[name] == *bytes, "{name} differs");
        }
    }
    assert_eq!(nobody.tries(), 0, "a replay asked somebody");
    let held = "must m-06 found (benched, held)";
    assert_eq!(lines(&own.ended, held), [held]);
}

const PATH: &str = "/v1beta/models/gemini-helium:streamGenerateContent?alt=sse";
const COUNT: &str = "/v1beta/models/gemini-helium:countTokens";

fn body(text: &str, level: &str, most: u32, answer: &str) -> String {
    json!({
        "contents": [{ "role": "user", "parts": [{ "text": text }] }],
        "generationConfig": {
            "maxOutputTokens": most,
            "responseJsonSchema": { "type": answer },
            "thinkingConfig": { "thinkingLevel": level },
        },
    })
    .to_string()
}

fn known(night: u8, body: String) -> Call {
    let used = Used {
        input: 10,
        output: 5,
    };
    Call {
        look: "main".to_owned(),
        night,
        path: PATH.to_owned(),
        body,
        count: None,
        answer: Some(Answer {
            text: "{}".to_owned(),
            finish: "STOP".to_owned(),
            used,
        }),
    }
}

fn recorded(calls: Vec<Call>) -> Wire {
    let wire = Wire::recorded(calls, Arc::new(|_| "dream".to_owned()), Vec::new());
    wire.begin("main");
    wire.night(1);
    wire
}

/// Whether it was answered.
async fn send(wire: &Wire, path: &str, body: &str) -> bool {
    let request = HttpRequest {
        method: "POST".to_owned(),
        path: path.to_owned(),
        api_key: Secret::new(String::new()),
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    };
    wire.send(request).await.is_ok()
}

fn due(why: &str) -> End {
    End::LiveIsDue(why.to_owned())
}

#[tokio::test]
async fn t19_what_differs_is_named() {
    let was = body("one line\nand more", "low", 800, "object");
    let at = was.find("one").expect("the text");
    let other = PATH.replace("gemini-helium", "gemini-next");
    let rows = [
        (
            "a byte",
            PATH,
            was.replace("one line", "one lime"),
            format!("differs from the recorded request at byte {}", at + 6),
        ),
        (
            "the first byte",
            PATH,
            was.replacen('{', " {", 1),
            "differs from the recorded request at byte 0".to_owned(),
        ),
        (
            "a space at the end",
            PATH,
            format!("{was} "),
            format!("differs from the recorded request at byte {}", was.len()),
        ),
        (
            "another line end",
            PATH,
            was.replace(r"\n", r"\r\n"),
            format!("differs from the recorded request at byte {}", at + 9),
        ),
        (
            "the model",
            other.as_str(),
            was.clone(),
            "differs: the model is gemini-next, recorded gemini-helium".to_owned(),
        ),
        (
            "thinking",
            PATH,
            body("one line\nand more", "high", 800, "object"),
            "differs from the recorded request in the thinking level".to_owned(),
        ),
        (
            "the limit",
            PATH,
            body("one line\nand more", "low", 801, "object"),
            "differs from the recorded request in the output limit".to_owned(),
        ),
        (
            "the schema",
            PATH,
            body("one line\nand more", "low", 800, "array"),
            "differs from the recorded request in the answer's schema".to_owned(),
        ),
    ];
    for (row, path, asked, wanted) in rows {
        let wire = recorded(vec![known(1, was.clone()), known(1, was.clone())]);
        assert!(!send(&wire, path, &asked).await, "{row} was answered");
        let wanted = format!("call 1 (N1, dream) {wanted}");
        assert_eq!(wire.halted(), Some(due(&wanted)), "{row}");
        assert!(!send(&wire, PATH, &was).await, "{row}: it goes on");
        assert_eq!(wire.halted(), Some(due(&wanted)), "{row}");
        assert!(wire.calls().is_empty(), "{row}");
    }
}

#[tokio::test]
async fn t19_a_tier_alone_is_nothing() {
    let was = body("one line", "low", 800, "object");
    let wire = recorded(vec![known(1, was.clone()), known(1, was.clone())]);
    let flex = format!(r#"{},"serviceTier":"flex"}}"#, &was[..was.len() - 1]);
    assert!(serde_json::from_str::<Value>(&flex).is_ok());
    assert!(send(&wire, PATH, &flex).await);
    assert!(send(&wire, PATH, &was).await);
    wire.finish();
    assert_eq!(wire.halted(), None);
}

/// T-CW-12 (GV CW5): a recording from before the field was there fits, with and without the flex tier; another mode, another byte and the same words in a text don't.
#[tokio::test]
async fn cw12_no_cache_writes_alone_is_nothing() {
    const FIELD: &str = r#""cacheControl":{"mode":"OFF"},"#;
    let was = body("one line", "low", 800, "object");
    let now = was.replacen('{', &format!("{{{FIELD}"), 1);
    let flex = format!(r#"{},"serviceTier":"flex"}}"#, &now[..now.len() - 1]);
    let wire = recorded(vec![known(1, was.clone()); 3]);
    for asked in [&now, &flex, &was] {
        assert!(serde_json::from_str::<Value>(asked).is_ok());
        assert!(send(&wire, PATH, asked).await, "{asked}");
    }
    wire.finish();
    assert_eq!(wire.halted(), None);

    let told = body(&format!("one {FIELD} line"), "low", 800, "object");
    for (row, asked) in [
        ("another mode", now.replace("OFF", "ON")),
        ("another byte", now.replace("one line", "one lime")),
        ("in a text", told.clone()),
    ] {
        let wire = recorded(vec![known(1, was.clone())]);
        assert!(!send(&wire, PATH, &asked).await, "{row} was answered");
        assert!(matches!(wire.halted(), Some(End::LiveIsDue(_))), "{row}");
    }
    let wire = recorded(vec![known(1, told.clone())]);
    assert!(send(&wire, PATH, &told).await, "the words stay in a text");
}

#[tokio::test]
async fn t20_one_more_or_one_fewer() {
    let was = |n: u8| body(&format!("question {n}"), "low", 800, "object");
    let wire = recorded(vec![known(1, was(1))]);
    assert!(send(&wire, PATH, &was(1)).await);
    assert!(!send(&wire, PATH, &was(2)).await, "one more");
    assert_eq!(
        wire.halted(),
        Some(due("call 2 (N1, dream) was never recorded"))
    );

    let wire = recorded(vec![known(1, was(1)), known(1, was(2)), known(1, was(3))]);
    assert!(send(&wire, PATH, &was(1)).await);
    wire.finish();
    assert_eq!(wire.halted(), Some(due("2 recorded answers were not used")));

    let wire = recorded(vec![known(1, was(2)), known(1, was(1))]);
    assert!(!send(&wire, PATH, &was(1)).await, "another order");
    assert!(matches!(wire.halted(), Some(End::LiveIsDue(why)) if why.starts_with("call 1 (N1,")));

    let wire = recorded(vec![known(1, was(1)), known(1, was(2)), known(2, was(3))]);
    assert!(send(&wire, PATH, &was(1)).await);
    wire.night(2);
    assert!(!send(&wire, PATH, &was(3)).await, "one was left of N1");
    assert!(matches!(wire.halted(), Some(End::LiveIsDue(_))));
}

fn counted(body: &str) -> Call {
    Call {
        path: COUNT.to_owned(),
        body: hex(&Sha256::digest(body.as_bytes())),
        count: Some(10),
        answer: None,
        ..known(1, String::new())
    }
}

/// A count is known by its hash alone, so the question after it says what differs, or the end does.
#[tokio::test]
async fn t20_a_changed_count() {
    let was = body("one line", "low", 800, "object");
    let other = "call 1 (N1, dream) counts another request than the recorded one";

    let wire = recorded(vec![counted("one")]);
    assert!(send(&wire, COUNT, "another").await, "nothing says why yet");
    assert_eq!(wire.halted(), None);
    wire.finish();
    assert_eq!(wire.halted(), Some(due(other)), "the end");

    let wire = recorded(vec![counted("one"), known(1, was.clone())]);
    assert!(send(&wire, COUNT, "another").await);
    assert!(!send(&wire, PATH, &was).await, "an unchanged question");
    assert_eq!(wire.halted(), Some(due(other)), "an unchanged question");
    assert!(!send(&wire, PATH, &was).await, "it goes on");

    let wire = recorded(vec![counted("one"), known(1, was.clone())]);
    assert!(send(&wire, COUNT, "another").await);
    let changed = was.replace("one line", "one lime");
    assert!(!send(&wire, PATH, &changed).await, "a changed question");
    let at = was.find("one").expect("the text") + 6;
    let wanted = format!("call 2 (N1, dream) differs from the recorded request at byte {at}");
    assert_eq!(wire.halted(), Some(due(&wanted)));

    let wire = recorded(vec![counted("one"), counted("two")]);
    assert!(send(&wire, COUNT, "another").await);
    assert!(!send(&wire, COUNT, "a third").await, "two changed counts");
    assert!(matches!(wire.halted(), Some(End::LiveIsDue(_))));

    let wire = recorded(vec![counted("one")]);
    assert!(send(&wire, COUNT, "one").await);
    wire.finish();
    assert_eq!(wire.halted(), None, "the same count");
}

/// Replays a recording that was changed.
async fn changed(own: &Passed, name: &str, change: impl FnOnce(&mut Recording)) -> Ended {
    let mut recording = own.recording.clone();
    change(&mut recording);
    let place = Place::new(name);
    place.hold(&own.files, &recording);
    let nobody = Arc::new(Nobody::default());
    let ended = replay(&place.world(nobody.clone())).await;
    assert_eq!(nobody.tries(), 0, "{name}");
    if ended.end.code() == 4 {
        assert!(lines(&ended, "found ").is_empty(), "{}", said(&ended));
        assert!(lines(&ended, "must ").is_empty(), "{}", said(&ended));
    }
    ended
}

/// Where a call with these words is, and where the words are in it.
fn place_of(own: &Passed, words: &str) -> (usize, usize) {
    let calls = own.recording.calls.iter().enumerate();
    let mut own = calls.filter(|(_, call)| call.answer.is_some());
    own.find_map(|(n, call)| Some((n, call.body.find(words)?)))
        .unwrap_or_else(|| panic!("no call holds \"{words}\""))
}

/// One other byte in a prompt, in the words of a chat, and in the case of a debate.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t19_a_changed_request_ends_the_replay() {
    let own = passed().await;
    let rows = [
        ("t19-read", "You read part", "dream, reading chat c01"),
        (
            "t19-chat",
            "with two decimals in here",
            "dream, reading chat c01",
        ),
        ("t19-debate", "You are the VALIDATOR.", "debate, validator"),
        ("t19-case", "You are the ADVOCATE.", "debate, advocate"),
    ];
    for (name, words, label) in rows {
        let (n, at) = place_of(own, words);
        let night = own.recording.calls[n].night;
        let ended = changed(own, name, |recording| {
            recording.calls[n].body.replace_range(at..=at, "#");
        })
        .await;
        let wanted = format!(
            "a live run is due: call {} (N{night}, {label}) differs from the recorded request at byte {at}",
            n + 1
        );
        assert_eq!(last(&ended), wanted, "{name}");
        assert_eq!(ended.end.code(), 4, "{name}");
    }
}

/// The same from the other side: the set has changed, and the recording hasn't.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t19_a_changed_chat_ends_the_replay() {
    let own = passed().await;
    let place = Place::new("t19-set");
    let mut files = own.files.clone();
    let words = "Please make the header of the invoice page smaller!";
    files.chats[0]["tasks"][0]["turns"][0]["user"][0]["typed"] = json!(words);
    place.hold(&files, &own.recording);
    let ended = replay(&place.world(Arc::new(Nobody::default()))).await;
    assert_eq!(ended.end.code(), 4, "{}", said(&ended));
    let line = last(&ended);
    assert!(line.contains("(N1, dream, reading chat c01)"), "{line}");
    assert!(
        line.contains("differs from the recorded request at byte "),
        "{line}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t19_another_model_or_logic() {
    let own = passed().await;
    let ended = changed(own, "t19-model", |recording| {
        for call in &mut recording.calls {
            call.path = call.path.replace("gemini-helium", "gemini-older");
        }
    })
    .await;
    assert_eq!(ended.end.code(), 4);
    let line = last(&ended);
    let wanted = "differs: the model is gemini-helium, recorded gemini-older";
    assert!(
        line.starts_with("a live run is due: call 1 (N1, "),
        "{line}"
    );
    assert!(line.ends_with(wanted), "{line}");

    let ended = changed(own, "t19-logic", |recording| {
        "read 0, group 0, debate 0".clone_into(&mut recording.made.logic);
    })
    .await;
    let wanted = format!(
        "a live run is due: the logic version is {}, recorded read 0, group 0, debate 0",
        run::logic()
    );
    assert_eq!((ended.end.code(), last(&ended)), (4, &*wanted));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t20_calls_that_are_not_there() {
    let own = passed().await;
    let ended = changed(own, "t20-more", |recording| recording.calls.truncate(4)).await;
    assert_eq!(ended.end.code(), 4);
    let line = last(&ended);
    assert!(line.starts_with("a live run is due: call 5 (N"), "{line}");
    assert!(line.ends_with(" was never recorded"), "{line}");

    let ended = changed(own, "t20-order", |recording| {
        recording.calls.swap(0, 2);
        recording.calls.swap(1, 3);
    })
    .await;
    assert_eq!(ended.end.code(), 4);
    let line = last(&ended);
    assert!(
        line.starts_with("a live run is due: call 2 (N1, "),
        "{line}"
    );

    let ended = changed(own, "t20-fewer", |recording| {
        let more = recording.calls[..2].to_vec();
        recording
            .calls
            .extend(more.into_iter().map(|call| Call { night: 12, ..call }));
    })
    .await;
    assert_eq!(
        (ended.end.code(), last(&ended)),
        (4, "a live run is due: 2 recorded answers were not used")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t20_a_damaged_recording() {
    let own = passed().await;
    let place = Place::new("t20-damaged");
    place.hold(&own.files, &own.recording);
    let path = place.golden().join("recording").join(FILE);
    let whole = fs::read_to_string(&path).expect("the recording");
    let line = whole.trim_end().rfind('\n').expect("many lines") + 1;
    let first = whole.find('\n').expect("many lines") + 1;
    let by_hand = whole.replacen("two decimals", "ten decimals", 1);
    assert_ne!(by_hand, whole);
    let damaged = [
        ("empty", ""),
        ("cut in the last line", &whole[..whole.len() - 2]),
        ("without the last line", &whole[..line]),
        ("without its end", &whole[..whole.len() - 1]),
        ("only its head", &whole[..first]),
        ("changed by hand", by_hand.as_str()),
    ];
    for (row, text) in damaged {
        fs::write(&path, text).expect("a damaged recording");
        let ended = replay(&place.world(Arc::new(Nobody::default()))).await;
        assert_eq!(ended.end.code(), 4, "{row}: {}", said(&ended));
        let wanted = "a live run is due: there is no whole recording";
        assert_eq!(last(&ended), wanted, "{row}");
    }
}

/// An answer that was changed with care, so that the file is whole, still can't pass.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t20_g_an_answer_made_up() {
    let own = passed().await;
    let ended = changed(own, "t20-answer", |recording| {
        let mut calls = recording.calls.iter_mut().rev();
        let last = calls.find_map(|call| {
            let is_verdict = call.body.contains("You are the VALIDATOR.");
            call.answer.as_mut().filter(|_| is_verdict)
        });
        let last = last.expect("a verdict");
        let text = last.text.replace(r#""accept""#, r#""reject""#);
        assert_ne!(text, last.text);
        last.text = text;
    })
    .await;
    assert!([1, 4].contains(&ended.end.code()), "{}", said(&ended));
}

/// Any line that isn't as it was fails a replay, and nothing gets another look.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t21_a_result_that_changed() {
    let own = passed().await;
    let mut points = String::new();
    let read = own.recording.report[0].clone();
    assert!(read.starts_with("read c01 on N1: "), "{read}");
    let start = format!("points {MEMORY} ");
    let ended = changed(own, "t21", |recording| {
        let report = &mut recording.report;
        report.remove(0);
        for line in report.iter_mut() {
            *line = match line.as_str() {
                "must m-01 found (live)" => "must m-01 missed (benched)".to_owned(),
                "must m-02 found (live)" => "must m-02 missed (open)".to_owned(),
                "must m-06 found (benched, held)" => "must m-06 missed (live)".to_owned(),
                _ if line.starts_with(&start) => {
                    points.clone_from(line);
                    format!("{start}1.000")
                }
                _ => continue,
            };
        }
        report.push("extra fern preference (benched) \"Use four spaces.\"".to_owned());
    })
    .await;
    let wanted = [
        format!("new: {read}"),
        "m-01 was missed (benched), is found (live)".to_owned(),
        "m-02 was missed (open), is found (live)".to_owned(),
        "m-06 was missed (live), is found (benched, held)".to_owned(),
        format!("new: {points}"),
        format!("gone: {start}1.000"),
        "gone: extra fern preference (benched) \"Use four spaces.\"".to_owned(),
    ];
    assert_eq!(ended.end, End::Failed(wanted.to_vec()), "{}", said(&ended));
    assert_eq!(lines(&ended, "looked at "), [""; 0]);
}
