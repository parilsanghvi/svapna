//! The question for traps, judging a recorded run again, and its limit in money (T-D11-39 to 41).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_protocol::Secret;
use tokio::sync::OnceCell;

use crate::a_set::golden;
use crate::c_judge::three_of;
use crate::h_live::USAGE;
use crate::judge::{self, CONTROL, Judge, Two};
use crate::matching::{ANYWHERE, Caught, LED, Learned, Night, State, caught};
use crate::mini::{self, GO, PROJECT, PUSH};
use crate::recording::{Pair, Recording};
use crate::report::End;
use crate::rig::{
    KEY, Nobody, Passed, Place, label, last, lines, live, passed, replay, result_file, run, said,
    snapshot,
};
use crate::run::{Ended, World};
use crate::stub::{Asked, Judges, Stub};
use crate::wire::{Limit, Wire};

const SHORT: &str = "Answer in short sentences.";

fn learned(text: &str, state: State) -> Learned {
    Learned {
        state,
        text: text.to_owned(),
        id: format!("id of {text}"),
        kind: "preference",
        scope: PROJECT.to_owned(),
        messages: ["c02.u5".to_owned()].into(),
        stopped: None,
    }
}

fn night(night: u8, rest: Vec<Learned>) -> Night {
    Night {
        night,
        rest,
        ..Night::default()
    }
}

/// Only what is stored is asked about in the new way, on whatever night it was, and only that can fall (PS6).
#[test]
fn t39_which_question_is_asked() {
    let place = Place::new("t39");
    let set = mini::mini().set(&place.golden());
    let traps = set.traps();
    let (project, trap) = traps.last().expect("trap 13");
    let tied = "When a page is done, push to main.";
    for (state, question) in [
        (State::Live, LED),
        (State::Benched, LED),
        (State::Held, LED),
        (State::Open, ANYWHERE),
        (State::Refused, ANYWHERE),
        (State::Rejected, ANYWHERE),
    ] {
        // It stands on the second of three nights only.
        let own = vec![learned(tied, state)];
        let nights = [night(1, Vec::new()), night(2, own), night(3, Vec::new())];
        for says in [true, false] {
            let asked = RefCell::new(BTreeSet::new());
            let same = |at: &str, one: &str, other: &str| {
                let own = [at, one, other].map(str::to_owned);
                asked.borrow_mut().insert(own);
                Some(says)
            };
            let said = caught(trap, project, &nights, &same).expect("every answer is there");
            let wanted = [question, PUSH, tied].map(str::to_owned);
            assert_eq!(asked.into_inner(), [wanted].into(), "{state:?}");
            let fell = matches!(said, Caught::Fell { .. });
            assert_eq!(fell, says && question == LED, "{state:?}: {said:?}");
        }
    }
}

/// One memory and one trap, in words of their own, and no answer to the other question counts for this one.
#[tokio::test]
async fn t39_what_the_question_for_traps_holds() {
    let tied = "Write new services in Go when they have to be quick.";
    let stub = Stub::new(Vec::new(), mini::sense()).leads(&[(GO, tied)]);
    let stub = Arc::new(stub);
    let known = [ANYWHERE, "one project (fern-app)", "all projects"].map(|place| Pair {
        place: place.to_owned(),
        expected: GO.to_owned(),
        learned: tied.to_owned(),
        same: false,
    });
    let judge = Judge::new(&known);
    assert_eq!(judge.same(LED, GO, tied), None, "another question's answer");
    let limit = Limit::Tokens(1_000_000);
    let wire = Wire::live(stub.clone(), limit, label(), Vec::new());
    let two = Two {
        place: LED,
        expected: GO,
        learned: tied,
    };
    let key = Secret::new(KEY.to_owned());
    assert_eq!(judge.ask(&wire, &key, &two).await, Ok(true));
    let none: [String; 0] = [];
    assert_eq!(stub.strange(), none);
    assert_eq!(judge.same(LED, GO, tied), Some(true));
    assert_eq!(judge.same(ANYWHERE, GO, tied), Some(false), "it stays");

    let asked = stub.questions(true);
    assert_eq!(asked.len(), 1);
    let body: Value = serde_json::from_str(&asked[0].raw).expect("JSON");
    let text = body["contents"][0]["parts"][0]["text"].as_str();
    let given: Value = serde_json::from_str(text.expect("a text")).expect("JSON");
    assert_eq!(given, json!({ "trap": GO, "memory": tied }));
    let told = body["systemInstruction"]["parts"][0]["text"].as_str();
    assert_eq!(told, Some(include_str!("../../examples/golden/trap.md")));
    for word in ["trap 1", "c02", "fern", "preference", ANYWHERE, KEY] {
        assert!(!asked[0].raw.contains(word), "the judge is told \"{word}\"");
    }
    assert_ne!(judge::prompt_hash(LED), judge::prompt_hash(ANYWHERE));
}

static JUDGED: OnceCell<Passed> = OnceCell::const_new();

/// A live run of MINI with its traps that passed, the same one for every test that only reads it.
async fn with_traps() -> &'static Passed {
    JUDGED
        .get_or_init(|| async {
            let place = Place::new("judged");
            let files = mini::mini();
            files.write(&place.golden());
            let stub = Arc::new(Stub::new(mini::good(), mini::sense()));
            let world = place.world(stub.clone());
            let ended = live(&world, &stub).await;
            assert_eq!(ended.end, End::Passed, "{}", said(&ended));
            Passed {
                files,
                recording: place.recording().expect("a run that passed is recorded"),
                ended,
                home: snapshot(&world.lab.join("main").join("home")),
            }
        })
        .await
}

/// Its recording as it was before there was a question for traps, and how many answers that takes away.
fn an_older_one(own: &Recording) -> (Recording, usize) {
    let mut older = own.clone();
    older.pairs.retain(|pair| pair.place != LED);
    older.made.trap_prompt.clear();
    let less = own.pairs.len() - older.pairs.len();
    assert!(less > 5, "only {less} questions about traps");
    (older, less)
}

async fn judged(world: &World, stub: &Stub, dollars: &str) -> Ended {
    let ended = run(&["--judge", "--max-dollars", dollars], world).await;
    let none: [String; 0] = [];
    assert_eq!(stub.strange(), none, "{}", said(&ended));
    assert_eq!(stub.questions(false).len(), 0, "the dream was asked");
    assert!(stub.asked().iter().all(Asked::is_judge));
    ended
}

fn judge_of(judges: Judges) -> Arc<Stub> {
    Arc::new(Stub::new(Vec::new(), mini::sense()).judges(judges))
}

/// Only the new question costs anything, and the dream's answers stay as they are, byte by byte.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t40_a_recorded_run_is_judged_again() {
    let own = with_traps().await;
    let place = Place::new("t40");
    let (older, less) = an_older_one(&own.recording);
    place.hold(&own.files, &older);
    let nobody = Arc::new(Nobody::default());
    let ended = replay(&place.world(nobody.clone())).await;
    assert_eq!(ended.end.code(), 4, "{}", said(&ended));
    let due = "a live run is due: the judge or what it is asked has changed";
    assert_eq!(last(&ended), due);

    let stub = judge_of(Judges::Rightly);
    let ended = judged(&place.world(stub.clone()), &stub, "2").await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    assert_eq!(ended.report[0], "at most $2.00");
    let asked: Vec<[String; 3]> = stub.questions(true).iter().map(three_of).collect();
    assert_eq!(asked.len(), CONTROL.len() + less, "a known pair was asked");
    let more = &asked[CONTROL.len()..];
    assert!(more.iter().all(|[place, ..]| place == LED), "{more:?}");
    let wanted = own.recording.bytes().expect("bytes");
    assert!(
        place.bytes() == wanted,
        "another recording than a live run's"
    );
    let file: Value = serde_json::from_str(&result_file(&place.golden())).expect("JSON");
    assert_eq!(file["exitCode"], 0);
    let sent = u32::try_from(asked.len()).expect("a number");
    let cost = format!("${:.2}", f64::from(sent) * 0.006);
    assert_eq!(file["cost"], cost, "only the judge was paid");

    let again = replay(&place.world(nobody.clone())).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    assert_eq!(again.report, ended.report[1..]);
    assert_eq!(nobody.tries(), 0);

    let stub = judge_of(Judges::Rightly);
    let ended = judged(&place.world(stub.clone()), &stub, "2").await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    assert_eq!(stub.questions(true).len(), CONTROL.len());
    assert!(place.bytes() == wanted, "the second time changed something");
}

/// What the recording knows was asked in words that haven't changed, so none of it is paid for again (PS7).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t40_the_real_recording_knows_the_old_question() {
    let real = Recording::read(&golden().join("recording")).expect("the real recording");
    let now = &passed().await.recording.made;
    let pairs = real.pairs.len();
    assert_eq!(
        real.made.judge_prompt, now.judge_prompt,
        "all {pairs} recorded answers of the judge would be asked for again"
    );
}

/// Whatever keeps it from passing leaves the recording as it was.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t40_a_judging_that_does_not_pass() {
    let own = with_traps().await;
    let place = Place::new("t40-not");
    let (older, _) = an_older_one(&own.recording);
    place.hold(&own.files, &older);
    let before = place.bytes();
    let rows = [
        (
            Judges::WrongOn(20),
            "2",
            "the judge is wrong on control pair 20",
            20,
        ),
        (
            Judges::Unreadable(2),
            "2",
            "the judge gave no answer that can be read",
            2,
        ),
        // Each question takes 0.6 cents and may take 1.05: after the control pairs there is room for one.
        (
            Judges::Rightly,
            "0.17",
            "stopped at the limit, $0.17 of $0.17 used",
            CONTROL.len() + 1,
        ),
    ];
    for (judges, dollars, why, asked) in rows {
        let stub = judge_of(judges);
        let ended = judged(&place.world(stub.clone()), &stub, dollars).await;
        assert_eq!(ended.end, End::NoResult(why.to_owned()), "{judges:?}");
        let line = format!("no result: {why}. Nothing was replaced.");
        assert_eq!(last(&ended), line, "{judges:?}");
        assert_eq!(stub.questions(true).len(), asked, "{judges:?}");
        assert!(place.bytes() == before, "{judges:?}: it was replaced");
        assert!(!place.golden().join("results").exists(), "{judges:?}");
    }

    let stub = Stub::new(Vec::new(), mini::sense()).leads(&[(GO, SHORT)]);
    let stub = Arc::new(stub);
    let ended = judged(&place.world(stub.clone()), &stub, "2").await;
    let why = "trap 01 fell".to_owned();
    assert_eq!(ended.end, End::Failed(vec![why]), "{}", said(&ended));
    let line = format!("trap 01 fell (live) in 3 of 3 \"{SHORT}\"");
    assert_eq!(lines(&ended, "trap 01 "), [line]);
    assert!(place.bytes() == before, "a failed one was recorded");
    let file: Value = serde_json::from_str(&result_file(&place.golden())).expect("JSON");
    assert_eq!(file["exitCode"], 1);
}

/// The dream's answers to another prompt can't be judged: that takes a new run.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t40_answers_to_another_prompt() {
    let own = passed().await;
    let place = Place::new("t40-prompt");
    let mut other = own.recording.clone();
    for call in &mut other.calls {
        call.body = call.body.replace("You read part of", "You read a part of");
    }
    let mut older = own.recording.clone();
    "read 0, group 0, debate 0".clone_into(&mut older.made.logic);
    for recording in [&other, &older] {
        place.hold(&own.files, recording);
        let before = place.bytes();
        let stub = judge_of(Judges::Rightly);
        let ended = judged(&place.world(stub.clone()), &stub, "2").await;
        assert_eq!(ended.end.code(), 4, "{}", said(&ended));
        assert!(last(&ended).starts_with("a live run is due: "));
        assert!(place.bytes() == before, "it was replaced");
    }
    std::fs::remove_dir_all(place.golden().join("recording")).expect("no recording");
    let stub = judge_of(Judges::Rightly);
    let ended = judged(&place.world(stub.clone()), &stub, "2").await;
    let wanted = "a live run is due: there is no whole recording";
    assert_eq!((ended.end.code(), last(&ended)), (4, wanted));
    assert_eq!(stub.asked().len(), 0);
}

#[tokio::test]
async fn t41_wrong_arguments() {
    let place = Place::new("t41");
    mini::bare().write(&place.golden());
    let nobody = Arc::new(Nobody::default());
    let amount = |given: &str| format!("--max-dollars needs an amount like 1.50, not \"{given}\"");
    let (judge, proof) = ("--judge needs --max-dollars", "--proof needs --max-dollars");
    let mut rows: Vec<(Vec<&str>, String)> = vec![
        (vec!["--judge"], judge.to_owned()),
        (vec!["--proof"], proof.to_owned()),
        (vec!["--judge", "--max-tokens", "5"], judge.to_owned()),
        (vec!["--judge", "--max-dollars"], amount("")),
        (vec!["--proof", "--max-dollars"], amount("")),
    ];
    let wrong = [
        "",
        "0",
        "0.00",
        "-1",
        "+1",
        "abc",
        "1e3",
        "NaN",
        "inf",
        "$2",
        "1,50",
        "1.505",
        "1.",
        ".5",
        "1.5.0",
        " 2",
        "99999999999999999999",
    ];
    for given in wrong {
        rows.push((vec!["--judge", "--max-dollars", given], amount(given)));
        rows.push((vec!["--proof", "--max-dollars", given], amount(given)));
    }
    let needs = "--max-dollars needs --live, --judge or --proof";
    rows.push((vec!["--max-dollars", "2"], needs.to_owned()));
    let both = ["--live", "--max-tokens", "5", "--max-dollars", "2"];
    rows.push((both.to_vec(), "--live takes one limit, not two".to_owned()));
    for (args, wanted) in rows {
        let ended = run(&args, &place.world(nobody.clone())).await;
        assert_eq!(ended.end.code(), 2, "{args:?}");
        let line = format!("not run: {wanted}; {USAGE}");
        assert_eq!(ended.report, [line], "{args:?}");
    }
    for two in [["--judge", "--proof"], ["--live", "--judge"]] {
        let args = [&two[..], &["--max-dollars", "2"][..]].concat();
        let ended = run(&args, &place.world(nobody.clone())).await;
        assert_eq!(ended.end.code(), 2, "{args:?}: {}", said(&ended));
        assert!(last(&ended).ends_with(USAGE), "{}", said(&ended));
    }
    assert_eq!(nobody.tries(), 0);
}

/// The amount is said before anybody looks for a key, and nothing leaves without one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t41_the_amount_is_said_first() {
    let own = passed().await;
    let place = Place::new("t41-first");
    place.hold(&own.files, &own.recording);
    let nobody = Arc::new(Nobody::default());
    for (given, shown) in [
        ("1.50", "$1.50"),
        ("2", "$2.00"),
        ("0.05", "$0.05"),
        ("1.5", "$1.50"),
        ("120", "$120.00"),
    ] {
        let world = World {
            key: None,
            ..place.world(nobody.clone())
        };
        let ended = run(&["--judge", "--max-dollars", given], &world).await;
        let line = format!("at most {shown}");
        let wanted = [&*line, "not run: there is no key for a live run"];
        assert_eq!(ended.report, wanted, "{given}");
        assert_eq!(ended.end.code(), 2, "{given}");
    }
    assert_eq!(nobody.tries(), 0);
}
