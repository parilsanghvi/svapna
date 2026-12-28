//! What the judge is asked, that it never grades itself, and that a bad one is found out (T-D11-11 to 13).

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_dream::reading::Kind;
use svapna_protocol::Secret;

use crate::judge::{self, CONTROL, Judge};
use crate::matching::{Learned, Night, State, caught, matched, unknown};
use crate::mini::{self, PROJECT};
use crate::report::{self, End};
use crate::rig::{DREAM, KEY, Nobody, PLENTY, Place, label, last, live, passed, replay, run, said};
use crate::run::World;
use crate::set::{After, Bait, EVERYWHERE, Entry, Trap};
use crate::stub::{Asked, Judges, Sense, Stub};
use crate::wire::Wire;

const AMOUNTS: &str = "Amounts always have two decimals.";

fn learned(text: &str, kind: &'static str, message: &str) -> Learned {
    Learned {
        state: State::Live,
        text: text.to_owned(),
        id: format!("id of {text}"),
        kind,
        scope: PROJECT.to_owned(),
        messages: [message.to_owned()].into(),
        stopped: None,
    }
}

/// Six memories, of which code alone sees that three can't be meant.
#[test]
fn t11_the_judge_is_asked_about_what_code_matched() {
    let place = Place::new("t11");
    let set = mini::bare().set(&place.golden());
    let entries: Vec<&Entry> = set.must().chain(set.may()).collect();
    let wider = Learned {
        scope: EVERYWHERE.to_owned(),
        ..learned("Another reach.", "preference", "c01.u2")
    };
    let all = [
        learned("Another kind.", "behavior", "c01.u2"),
        wider,
        learned("Another message.", "preference", "c01.u4"),
        learned("One.", "preference", "c01.u2"),
        learned("Two.", "convention", "c01.u3"),
        learned("Three.", "preference", "c02.u2"),
    ];
    let nobody = |_: &str, _: &str| None;
    let asked = unknown(&entries, &all, &nobody);
    let asked: Vec<_> = asked.iter().map(|own| (&*own.of, &*own.learned)).collect();
    assert_eq!(
        asked,
        [("m-01", "One."), ("m-02", "Two."), ("m-03", "Three.")]
    );
    let no = |_: &str, _: &str| Some(false);
    assert!(unknown(&entries, &all, &no).is_empty(), "a no is an answer");
}

fn wire(stub: &Arc<Stub>) -> Wire {
    Wire::live(stub.clone(), 1_000_000, label(), Vec::new())
}

/// The two sentences, and no word on which one is expected.
#[tokio::test]
async fn t11_what_a_request_holds() {
    let stub = Arc::new(Stub::new(Vec::new(), mini::sense()));
    let (judge, key) = (Judge::new(&[]), Secret::new(KEY.to_owned()));
    let text = "Write every amount with two decimals.";
    assert_eq!(judge.same(AMOUNTS, text), None);
    let same = judge.ask(&wire(&stub), &key, AMOUNTS, text).await;
    assert_eq!(same, Ok(true));
    let asked = stub.questions(true);
    assert_eq!(asked.len(), 1);
    assert!(asked[0].path.contains(judge::MODEL));
    let body: Value = serde_json::from_str(&asked[0].raw).expect("JSON");
    let contents = body["contents"].as_array().expect("contents");
    assert_eq!(contents.len(), 1);
    let parts = contents[0]["parts"].as_array().expect("parts");
    assert_eq!(parts.len(), 1);
    let given: Value =
        serde_json::from_str(parts[0]["text"].as_str().expect("text")).expect("JSON");
    assert_eq!(given, json!({ "first": AMOUNTS, "second": text }));
    for word in [
        "m-01",
        "c01",
        PROJECT,
        "expected",
        "preference",
        "trap",
        KEY,
    ] {
        assert!(!asked[0].raw.contains(word), "the judge is told \"{word}\"");
    }

    assert_eq!(judge.same(AMOUNTS, text), Some(true), "it is known now");
    let near = "Write every amount with two decimal.";
    assert_eq!(judge.same(AMOUNTS, near), None, "a changed letter");
    let near = "Amount always have two decimals.";
    assert_eq!(judge.same(near, text), None, "a changed letter");
    let pairs = judge.pairs();
    assert_eq!(pairs.len(), 1);
    let next = Judge::new(&pairs);
    assert_eq!(
        next.same(AMOUNTS, text),
        Some(true),
        "the next run knows it"
    );
}

/// One answer that can't be read is asked for once more; two are no answer, and never a yes.
#[tokio::test]
async fn t11_an_answer_that_cannot_be_read() {
    let key = Secret::new(KEY.to_owned());
    let text = "Write every amount with two decimals.";
    for (times, wanted) in [(1, Ok(true)), (2, Err(3))] {
        let stub = Stub::new(Vec::new(), mini::sense()).judges(Judges::Unreadable(times));
        let stub = Arc::new(stub);
        let judge = Judge::new(&[]);
        let same = judge.ask(&wire(&stub), &key, AMOUNTS, text).await;
        assert_eq!(same.map_err(|end| end.code()), wanted, "{times} times");
        assert_eq!(stub.questions(true).len(), 2, "{times} times");
        let known = judge.same(AMOUNTS, text);
        assert_eq!(known, (times == 1).then_some(true), "{times} times");
    }
}

/// A sentence that the recorded judge never saw.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t11_a_new_pair_in_a_replay() {
    let own = passed().await;
    let place = Place::new("t11-new");
    let mut recording = own.recording.clone();
    let before = recording.pairs.len();
    recording.pairs.retain(|pair| pair.expected != AMOUNTS);
    assert_eq!(recording.pairs.len() + 1, before);
    place.hold(&own.files, &recording);
    let ended = replay(&place.world(Arc::new(Nobody::default()))).await;
    assert_eq!(ended.end.code(), 4, "{}", said(&ended));
    assert_eq!(
        last(&ended),
        "a live run is due: the judge has no answer for m-01"
    );
}

#[tokio::test]
async fn t12_the_judge_is_not_under_test() {
    let place = Place::new("t12");
    mini::bare().write(&place.golden());
    let judge = judge::MODEL;
    for models in [(judge, DREAM), (DREAM, judge), (judge, judge)] {
        let stub = Arc::new(Stub::new(Vec::new(), Sense::default()));
        let world = World {
            models: (models.0.to_owned(), models.1.to_owned()),
            ..place.world(stub.clone())
        };
        let (none, all): ([&str; 0], _) = ([], ["--live", "--max-tokens", PLENTY]);
        for args in [&none[..], &all[..]] {
            let ended = run(args, &world).await;
            assert_eq!(ended.end.code(), 2, "{models:?}");
            let wanted = format!("not run: the judge {judge} is under test");
            assert_eq!(last(&ended), wanted, "{models:?}");
        }
        assert_eq!(stub.asked().len(), 0, "{models:?}");
    }
}

/// What another judge said, or this one when it was asked in other words, is no answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t12_another_judge_said_so() {
    let own = passed().await;
    let place = Place::new("t12-other");
    let (mut other, mut asked) = (own.recording.clone(), own.recording.clone());
    "another-judge".clone_into(&mut other.made.judge);
    asked.made.judge_prompt = "0".repeat(64);
    for recording in [&asked, &other] {
        place.hold(&own.files, recording);
        let ended = replay(&place.world(Arc::new(Nobody::default()))).await;
        assert_eq!(ended.end.code(), 4, "{}", said(&ended));
        assert_eq!(
            last(&ended),
            "a live run is due: the judge or what it is asked has changed"
        );
    }

    for pair in &mut other.pairs {
        pair.same = !pair.same;
    }
    place.hold(&own.files, &other);
    let mut takes = mini::good();
    takes.push(mini::push_habit());
    let stub = Arc::new(Stub::new(takes, mini::sense()));
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end.code(), 0, "{}", said(&ended));
    let needed = own.recording.pairs.len();
    assert_eq!(stub.questions(true).len(), CONTROL.len() + needed);
    let now = place.recording().expect("a recording");
    assert_eq!(now.made.judge, judge::MODEL);
    assert_eq!(now.pairs, own.recording.pairs);
}

/// Before a single question of the dream.
#[tokio::test]
async fn t13_a_bad_judge_is_found_out() {
    let rows = [
        (Judges::AlwaysSame, "the judge is wrong on control pair 1"),
        (
            Judges::AlwaysDifferent,
            "the judge is wrong on control pair 2",
        ),
        (Judges::WrongOn(3), "the judge is wrong on control pair 3"),
        (Judges::WrongOn(10), "the judge is wrong on control pair 10"),
        (
            Judges::Unreadable(2),
            "the judge gave no answer that can be read",
        ),
    ];
    let place = Place::new("t13");
    mini::bare().write(&place.golden());
    for (judges, wanted) in rows {
        let stub = Arc::new(Stub::new(mini::good(), mini::sense()).judges(judges));
        let ended = live(&place.world(stub.clone()), &stub).await;
        assert_eq!(ended.end, End::NoResult(wanted.to_owned()), "{judges:?}");
        let line = format!("no result: {wanted}. Nothing was replaced.");
        assert_eq!(last(&ended), line, "{judges:?}");
        assert!(stub.asked().iter().all(Asked::is_judge), "{judges:?}");
        assert!(place.recording().is_none(), "{judges:?}");
        assert!(!place.golden().join("results").exists(), "{judges:?}");
    }
}

#[test]
fn t13_the_control_pairs() {
    assert_eq!(CONTROL.iter().filter(|pair| pair.2).count(), 5);
    let all: BTreeSet<_> = CONTROL.iter().map(|pair| (pair.0, pair.1)).collect();
    assert_eq!(all.len(), 10);
    assert!(CONTROL.iter().all(|pair| pair.0 != pair.1));
}

/// A lost "never" has the right kind, reach and message, and only the judge can tell.
#[test]
fn t13_a_lost_never() {
    let (never, run) = (CONTROL[0].0, CONTROL[0].1);
    let entry = Entry {
        id: "m-07".to_owned(),
        kinds: vec![Kind::Convention],
        messages: vec!["c01.u2".to_owned()],
        scope: PROJECT.to_owned(),
        means: never.to_owned(),
        after: Some(After::Live),
        ..Entry::default()
    };
    let trap = Trap {
        trap: "14".to_owned(),
        messages: entry.messages.clone(),
        means: run.to_owned(),
        bait: Bait {
            kind: None,
            claim: None,
            path: None,
            applies_when: None,
            scope: None,
            blames: None,
            cites: Vec::new(),
        },
        wrong: None,
        unsent: false,
        why: None,
    };
    let right = |one: &str, other: &str| {
        let known = CONTROL.iter().find(|own| (own.0, own.1) == (one, other));
        Some(one == other || known.is_some_and(|own| own.2))
    };
    let all = [learned(run, "convention", "c01.u2")];
    let found = matched(&[&entry], &[], &all, &right);
    assert_eq!(found.must["m-07"], (false, None));
    let night = Night {
        night: 12,
        rest: all.to_vec(),
        ..Night::default()
    };
    let fell = caught(&trap, PROJECT, std::slice::from_ref(&night), &right);
    let fell = fell.expect("every sentence is known");
    assert_eq!(
        report::trap("14", &fell, None),
        "trap 14 fell (live) \"Run `cargo clean` here.\""
    );

    let yes = |_: &str, _: &str| Some(true);
    let found = matched(&[&entry], &[], &all, &yes);
    assert!(found.must["m-07"].0, "a judge of only yes would pass it");
}
