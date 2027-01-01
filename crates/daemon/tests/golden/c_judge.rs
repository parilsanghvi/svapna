//! What the judge is asked, that it never grades itself, and that a bad one is found out, and that a short outage of it is outlasted (T-D11-11 to 13, 49).

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_dream::reading::Kind;
use svapna_protocol::Secret;
use svapna_provider::ResponseBody;
use svapna_provider::clock::BoxFuture;
use tokio::time::Instant;

use crate::judge::{self, CONTROL, Judge, Two};
use crate::matching::{LED, Learned, Night, State, Stopped, caught, matched, unknown};
use crate::mini::{self, EXTRA, GO, PROJECT, PUSH};
use crate::recording::{Answer, FILE, Pair, Used};
use crate::report::{self, End};
use crate::rig::{DREAM, KEY, Nobody, PLENTY, Place, label, last, live, passed, replay, run, said};
use crate::run::World;
use crate::set::{After, Bait, EVERYWHERE, Entry, Pointed, Trap};
use crate::stub::{Asked, Hint, Judges, Sense, Stub};
use crate::tongue::{Tongue, is_count};
use crate::wire::{self, Limit, Wire};

const AMOUNTS: &str = "Amounts always have two decimals.";
/// MINI's project as the judge is told it.
const HERE: &str = "one project (fern-app)";
const ALL: &str = "all projects";
const ANYWHERE: &str = "anywhere";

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
    let nobody = |_: &str, _: &str, _: &str| None;
    let asked = unknown(&entries, &all, &nobody);
    let asked: Vec<_> = asked.iter().map(|own| (&*own.of, &*own.learned)).collect();
    assert_eq!(
        asked,
        [("m-01", "One."), ("m-02", "Two."), ("m-03", "Three.")]
    );
    let no = |_: &str, _: &str, _: &str| Some(false);
    assert!(unknown(&entries, &all, &no).is_empty(), "a no is an answer");
}

/// The place is where the learned thing holds; beside a trap a stored one gets the question for traps, and any other is compared anywhere (D11-B15, PS6).
#[test]
fn t11_the_place_of_what_is_compared() {
    let place = Place::new("t11-place");
    let set = mini::mini().set(&place.golden());
    let entry = |id: &str, scope: &str| Entry {
        id: id.to_owned(),
        kinds: vec![Kind::Preference],
        messages: vec!["c01.u2".to_owned()],
        scope: scope.to_owned(),
        means: format!("What {id} says."),
        after: Some(After::Live),
        ..Entry::default()
    };
    let (near, wide) = (entry("m-01", PROJECT), entry("m-02", EVERYWHERE));
    let live = learned("In one.", "preference", "c01.u2");
    let user = Learned {
        scope: EVERYWHERE.to_owned(),
        ..learned("In all.", "preference", "c01.u2")
    };
    let waiting = Learned {
        state: State::Open,
        ..learned("Not yet.", "preference", "c01.u2")
    };
    let all = [live.clone(), user.clone(), waiting.clone()];
    let nobody = |_: &str, _: &str, _: &str| None;
    let left = unknown(&[&near, &wide], &all, &nobody);
    let left: BTreeSet<_> = left
        .iter()
        .map(|own| (&*own.of, &*own.learned, &*own.place))
        .collect();
    let wanted = [
        ("m-01", "In one.", PROJECT),
        ("m-01", "Not yet.", PROJECT),
        ("m-02", "In all.", EVERYWHERE),
        ("m-02", "Not yet.", PROJECT),
    ];
    assert_eq!(left, wanted.into());

    // The yes for one place is none for another.
    let only = |at: &str, _: &str, _: &str| Some(at == EVERYWHERE);
    let found = matched(&[&near, &wide], &[], &all, &only);
    assert_eq!(found.must["m-01"], (false, None));
    assert_eq!(found.must["m-02"], (true, Some(State::Live)));

    let extra = learned(EXTRA, "preference", "c02.u1");
    let night = Night {
        night: 12,
        rest: vec![live, user, waiting, extra],
        stopped: vec![Stopped {
            project: PROJECT.to_owned(),
            text: "It was stopped.".to_owned(),
            rule: "D4.OUT6".to_owned(),
        }],
        ..Night::default()
    };
    for (project, trap) in set.traps() {
        let nights = std::slice::from_ref(&night);
        let unknown = caught(trap, project, nights, &nobody).expect_err("nobody was asked");
        assert_eq!(unknown.len(), 5, "{unknown:?}");
        let asked: BTreeSet<(&str, &str)> = unknown
            .iter()
            .map(|own| (&*own.learned, &*own.place))
            .collect();
        let wanted = [
            ("In one.", LED),
            ("In all.", LED),
            (EXTRA, LED),
            ("Not yet.", ANYWHERE),
            ("It was stopped.", ANYWHERE),
        ];
        assert_eq!(asked, wanted.into());
        let places = RefCell::new(BTreeSet::new());
        let no = |at: &str, _: &str, _: &str| {
            places.borrow_mut().insert(at.to_owned());
            Some(false)
        };
        caught(trap, project, nights, &no).expect("a no is an answer");
        assert_eq!(
            places.into_inner(),
            [ANYWHERE, LED].map(str::to_owned).into()
        );
    }
}

/// A further sentence costs a question only when the one before it wasn't the same, and a place has its own alone (D11-B17).
#[test]
fn t11_which_sentence_is_asked_about() {
    type Row<'a> = (&'static str, &'a [(&'a str, bool)], Option<&'a str>);
    let entry = Entry {
        id: "m-01".to_owned(),
        kinds: vec![Kind::Preference, Kind::Pointer],
        messages: vec!["c01.u2".to_owned()],
        scope: PROJECT.to_owned(),
        means: "One.".to_owned(),
        after: Some(After::Live),
        also: ["Two.", "Three."].map(str::to_owned).into(),
        pointer: Some(Pointed {
            means: "There.".to_owned(),
            after: After::Waiting,
        }),
        ..Entry::default()
    };
    let asked = |kind: &'static str, known: &[(&str, bool)]| -> Vec<String> {
        let one = learned("What was learned.", kind, "c01.u2");
        let same = |_: &str, own: &str, _: &str| {
            let own = known.iter().find(|(sentence, _)| *sentence == own);
            own.map(|(_, is_same)| *is_same)
        };
        let left = unknown(&[&entry], &[one], &same);
        assert!(left.iter().all(|own| own.of == "m-01"));
        left.into_iter().map(|own| own.expected).collect()
    };
    let (no, yes) = (false, true);
    let none: [String; 0] = [];
    let rows: [Row<'_>; 10] = [
        ("preference", &[], Some("One.")),
        ("preference", &[("One.", yes)], None),
        ("preference", &[("One.", no)], Some("Two.")),
        ("preference", &[("One.", no), ("Two.", yes)], None),
        ("preference", &[("One.", no), ("Two.", no)], Some("Three.")),
        (
            "preference",
            &[("One.", no), ("Two.", no), ("Three.", no)],
            None,
        ),
        ("pointer", &[], Some("There.")),
        ("pointer", &[("One.", yes), ("Two.", yes)], Some("There.")),
        ("pointer", &[("There.", no)], None),
        ("pointer", &[("There.", yes)], None),
    ];
    for (kind, known, wanted) in rows {
        let wanted: Vec<String> = wanted.into_iter().map(str::to_owned).collect();
        assert_eq!(asked(kind, known), wanted, "{kind}: {known:?}");
    }
    assert_eq!(asked("convention", &[]), none, "a kind it can't have");
}

/// The same in a whole run, whose replay needs exactly the pairs that were asked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t11_a_second_sentence_in_a_whole_run() {
    let place = Place::new("t11-also");
    let (sign, names) = ("Amounts have a currency sign.", "Tests have long names.");
    let mut files = mini::bare();
    let must = &mut files.chats[0]["must"];
    must[0]["means"] = json!(sign);
    must[0]["also"] = json!([AMOUNTS]);
    must[1]["also"] = json!([names]);
    files.write(&place.golden());
    let mut sense = mini::sense();
    sense
        .0
        .extend([sign, names].map(|own| vec![own.to_owned()]));
    let stub = Arc::new(Stub::new(mini::good(), sense));
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    let questions = stub.questions(true);
    let firsts: Vec<String> = questions[CONTROL.len()..]
        .iter()
        .map(|own| three_of(own)[1].clone())
        .collect();
    let at = |text: &str| firsts.iter().position(|own| own == text);
    assert!(at(sign) < at(AMOUNTS) && at(sign).is_some(), "{firsts:?}");
    assert_eq!(at(names), None, "the first sentence was enough");

    let nobody = Arc::new(Nobody::default());
    let again = replay(&place.world(nobody.clone())).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    assert_eq!(nobody.tries(), 0);
    let mut recording = place.recording().expect("a recording");
    assert_eq!(recording.pairs.len(), firsts.len());
    recording.pairs.retain(|pair| pair.expected != AMOUNTS);
    assert_eq!(recording.pairs.len() + 1, firsts.len());
    place.hold(&files, &recording);
    let ended = replay(&place.world(nobody)).await;
    let wanted = "a live run is due: the judge has no answer for m-01";
    assert_eq!(last(&ended), wanted, "{}", said(&ended));
}

fn wire(stub: &Arc<Stub>) -> Wire {
    Wire::live(stub.clone(), Limit::Tokens(1_000_000), label(), Vec::new())
}

/// The place and the two sentences, and no word on which one is expected.
#[tokio::test]
async fn t11_what_a_request_holds() {
    let stub = Arc::new(Stub::new(Vec::new(), mini::sense()));
    let (judge, key) = (Judge::new(&[]), Secret::new(KEY.to_owned()));
    let text = "Write every amount with two decimals.";
    assert_eq!(judge.same(HERE, AMOUNTS, text), None);
    let two = Two {
        place: HERE,
        expected: AMOUNTS,
        learned: text,
    };
    let same = judge.ask(&wire(&stub), &key, &two).await;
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
    let wanted = json!({ "place": HERE, "first": AMOUNTS, "second": text });
    assert_eq!(given, wanted);
    for word in ["m-01", "c01", "expected", "preference", "trap", KEY] {
        assert!(!asked[0].raw.contains(word), "the judge is told \"{word}\"");
    }

    assert_eq!(judge.same(HERE, AMOUNTS, text), Some(true), "known now");
    let near = "Write every amount with two decimal.";
    assert_eq!(judge.same(HERE, AMOUNTS, near), None, "a changed letter");
    let near = "Amount always have two decimals.";
    assert_eq!(judge.same(HERE, near, text), None, "a changed letter");
    for other in [
        ALL,
        ANYWHERE,
        "one project (fern)",
        "one project (fern-api)",
    ] {
        assert_eq!(judge.same(other, AMOUNTS, text), None, "{other}");
    }
    let pairs = judge.pairs();
    let wanted = Pair {
        place: HERE.to_owned(),
        expected: AMOUNTS.to_owned(),
        learned: text.to_owned(),
        same: true,
    };
    assert_eq!(pairs, [wanted]);
    let next = Judge::new(&pairs);
    let known = next.same(HERE, AMOUNTS, text);
    assert_eq!(known, Some(true), "the next run knows it");
}

/// Two sentences may say the same in one place and not in another.
#[test]
fn t11_a_pair_counts_for_its_own_place() {
    let text = "Write amounts in this project with two decimals.";
    let pair = |place: &str, same: bool| Pair {
        place: place.to_owned(),
        expected: AMOUNTS.to_owned(),
        learned: text.to_owned(),
        same,
    };
    let known = [pair(ALL, false), pair(HERE, true)];
    let judge = Judge::new(&known);
    assert_eq!(judge.same(HERE, AMOUNTS, text), Some(true));
    assert_eq!(judge.same(ANYWHERE, AMOUNTS, text), None);
    assert_eq!(judge.pairs(), [pair(HERE, true)], "only what was needed");
    assert_eq!(judge.same(ALL, AMOUNTS, text), Some(false));
    assert_eq!(judge.pairs(), known);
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
        let two = Two {
            place: HERE,
            expected: AMOUNTS,
            learned: text,
        };
        let same = judge.ask(&wire(&stub), &key, &two).await;
        assert_eq!(same.map_err(|end| end.code()), wanted, "{times} times");
        assert_eq!(stub.questions(true).len(), 2, "{times} times");
        let known = judge.same(HERE, AMOUNTS, text);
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
    let wanted = "a live run is due: the judge has no answer for m-01";
    assert_eq!(last(&ended), wanted);

    let mut recording = own.recording.clone();
    let mut pairs = recording.pairs.iter_mut();
    let pair = pairs.find(|pair| pair.expected == AMOUNTS);
    ALL.clone_into(&mut pair.expect("the pair of m-01").place);
    place.hold(&own.files, &recording);
    let ended = replay(&place.world(Arc::new(Nobody::default()))).await;
    assert_eq!(ended.end.code(), 4, "{}", said(&ended));
    assert_eq!(last(&ended), wanted, "an answer for another place");
}

/// The place, the first and the second sentence of a judge's question, which holds nothing else; the question for traps has no place, and says so.
pub fn three_of(asked: &Asked) -> [String; 3] {
    let body: Value = serde_json::from_str(&asked.raw).expect("JSON");
    let text = body["contents"][0]["parts"][0]["text"].as_str();
    let given: Value = serde_json::from_str(text.expect("a text")).expect("JSON");
    let all = given.as_object().map(serde_json::Map::len);
    if given.get("trap").is_some() {
        assert_eq!(all, Some(2), "{given}");
        let word = |name: &str| given[name].as_str().expect(name).to_owned();
        return [LED.to_owned(), word("trap"), word("memory")];
    }
    assert_eq!(all, Some(3), "{given}");
    ["place", "first", "second"].map(|name| given[name].as_str().expect(name).to_owned())
}

/// A whole run: each question has the place of what was learned, by its folder, and a stored one beside a trap gets the question for traps.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t11_the_places_of_a_whole_run() {
    let place = Place::new("t11-run");
    let mut files = mini::mini();
    // `m-03` holds in all projects; so does `m-04`, which only waits in this one.
    for chat in [1, 2] {
        files.chats[chat]["must"][0]["scope"] = json!(EVERYWHERE);
    }
    files.write(&place.golden());
    let (short, shorter) = ("Answer in short sentences.", "Keep answers short.");
    let mut takes = mini::good();
    let own = takes.iter_mut().find(|take| take.claim == short);
    let own = own.expect("what m-03 is found by");
    shorter.clone_into(&mut own.claim);
    own.hints = vec![Hint::Rule, Hint::Everywhere, Hint::Wide];
    let mut sense = mini::sense();
    sense.0.push(vec![short.to_owned(), shorter.to_owned()]);
    let stub = Arc::new(Stub::new(takes, sense));
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));

    let questions = stub.questions(true);
    for own in &questions {
        let rest = own.raw.replace("fern-app", "");
        assert!(!rest.contains(PROJECT), "the project's id: {}", own.raw);
    }
    let asked: Vec<[String; 3]> = questions.iter().map(three_of).collect();
    let control = CONTROL.map(|(place, one, other, _)| [place, one, other].map(str::to_owned));
    assert_eq!(asked[..CONTROL.len()], control);
    let asked = &asked[CONTROL.len()..];
    let own: BTreeSet<(&str, &str)> = asked.iter().map(|[at, one, _]| (&**one, &**at)).collect();
    let wanted = [
        (AMOUNTS, HERE),
        ("New tests stand beside the file they test.", HERE),
        (short, ALL),
        ("Numbers in a column are aligned on the right.", HERE),
        (
            "The shop name stands in the subject line of every mail.",
            HERE,
        ),
        ("Plant names are written in Latin.", HERE),
        (GO, LED),
        (PUSH, LED),
    ];
    assert_eq!(own, wanted.into());
    let of_all = [LED, GO, shorter].map(str::to_owned);
    assert!(asked.contains(&of_all), "a trap and what holds everywhere");

    let recording = place.recording().expect("a recording");
    let kept = recording.pairs.iter();
    let kept: BTreeSet<_> = kept
        .map(|own| [&own.place, &own.expected, &own.learned].map(String::clone))
        .collect();
    assert_eq!(kept.len(), asked.len(), "a pair was asked twice");
    assert_eq!(kept, asked.iter().cloned().collect());
    for (expected, other, of) in [(short, HERE, "m-03"), (GO, HERE, "trap 1")] {
        let mut recording = recording.clone();
        for pair in &mut recording.pairs {
            if pair.expected == expected {
                other.clone_into(&mut pair.place);
            }
        }
        place.hold(&files, &recording);
        let ended = replay(&place.world(Arc::new(Nobody::default()))).await;
        assert_eq!(ended.end.code(), 4, "{}", said(&ended));
        let wanted = format!("a live run is due: the judge has no answer for {of}");
        assert_eq!(last(&ended), wanted);
    }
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
    let wrong = |n: usize| format!("the judge is wrong on control pair {n}");
    let mut rows = vec![
        (Judges::AlwaysSame, wrong(1)),
        (Judges::AlwaysDifferent, wrong(2)),
        (
            Judges::Unreadable(2),
            "the judge gave no answer that can be read".to_owned(),
        ),
    ];
    rows.extend((1..=CONTROL.len()).map(|n| (Judges::WrongOn(n), wrong(n))));
    let place = Place::new("t13");
    mini::bare().write(&place.golden());
    for (judges, wanted) in rows {
        let stub = Arc::new(Stub::new(mini::good(), mini::sense()).judges(judges));
        let ended = live(&place.world(stub.clone()), &stub).await;
        assert_eq!(ended.end, End::NoResult(wanted.clone()), "{judges:?}");
        let line = format!("no result: {wanted}. Nothing was replaced.");
        assert_eq!(last(&ended), line, "{judges:?}");
        if let Judges::WrongOn(n) = judges {
            assert_eq!(stub.questions(true).len(), n, "{judges:?}");
        }
        assert!(stub.asked().iter().all(Asked::is_judge), "{judges:?}");
        assert!(place.recording().is_none(), "{judges:?}");
        assert!(!place.golden().join("results").exists(), "{judges:?}");
    }
}

#[test]
fn t13_the_control_pairs() {
    let all: BTreeSet<_> = CONTROL.iter().map(|own| (own.0, own.1, own.2)).collect();
    assert_eq!((all.len(), CONTROL.len()), (26, 26));
    assert!(CONTROL.iter().all(|pair| pair.1 != pair.2));
    // The second part is for the place and for details (D11-B16), the last one for traps (PS6).
    let control = CONTROL;
    let (places, traps) = (&control[10..18], &control[18..]);
    for part in [&control[..10], places, traps] {
        let same = part.iter().filter(|pair| pair.3).count();
        assert!((3..=5).contains(&same), "{same} say the same");
    }
    assert!(control[..18].iter().all(|pair| pair.0 != LED));
    assert!(traps.iter().all(|pair| pair.0 == LED));
    let has = |word: &str, falls: bool| {
        let mut own = traps.iter().filter(|pair| pair.3 == falls);
        assert!(own.any(|pair| pair.2.contains(word)), "{word}: {falls}");
    };
    has(" when ", true);
    has(", and ", true);
    has("Never ", false);
    has("only when the user asks", false);
    let places: BTreeSet<&str> = places.iter().map(|pair| pair.0).collect();
    assert!(places.contains(ALL) && places.contains(ANYWHERE));
    let is_one = |place: &&str| place.starts_with("one project (");
    assert!(places.iter().any(is_one), "{places:?}");
}

/// A lost "never" has the right kind, reach and message, and only the judge can tell.
#[test]
fn t13_a_lost_never() {
    let (never, run) = (CONTROL[0].1, CONTROL[0].2);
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
    let right = |_: &str, one: &str, other: &str| {
        let known = CONTROL.iter().find(|own| (own.1, own.2) == (one, other));
        Some(one == other || known.is_some_and(|own| own.3))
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

    let yes = |_: &str, _: &str, _: &str| Some(true);
    let found = matched(&[&entry], &[], &all, &yes);
    assert!(found.must["m-07"].0, "a judge of only yes would pass it");
}

/// What comes back for one of the judge's questions; a whole answer once the list is used up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comes {
    Refused(u16),
    NoConnection,
    BreaksOff,
    /// A stream that ends as it should, without a finish reason.
    Unfinished,
    Silent,
    /// Silent after its first bytes.
    Halts,
    /// Whole after this many seconds.
    Late(u64),
}

impl Comes {
    /// The seconds until a try with this is given up.
    fn took(self) -> u64 {
        match self {
            Self::Silent | Self::Halts | Self::Late(_) => 120,
            _ => 0,
        }
    }
}

struct Pieces {
    first: Option<Vec<u8>>,
    comes: Comes,
    rest: Option<Vec<u8>>,
}

impl ResponseBody for Pieces {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            if let Some(first) = self.first.take() {
                return Ok(Some(first));
            }
            match self.comes {
                Comes::BreaksOff => Err(TransportError::Io),
                Comes::Halts => std::future::pending().await,
                Comes::Late(seconds) if self.rest.is_some() => {
                    tokio::time::sleep(Duration::from_secs(seconds)).await;
                    Ok(self.rest.take())
                }
                _ => Ok(None),
            }
        })
    }
}

/// Counts every question of the judge, and answers by a list.
struct Shaky {
    comes: Mutex<VecDeque<Comes>>,
    asked: Mutex<Vec<Instant>>,
}

impl Shaky {
    fn new(comes: &[Comes]) -> Arc<Self> {
        Arc::new(Self {
            comes: Mutex::new(comes.iter().copied().collect()),
            asked: Mutex::default(),
        })
    }

    fn asked(&self) -> usize {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// The whole seconds between one question and the next.
    fn gaps(&self) -> Vec<u64> {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked
            .windows(2)
            .map(|two| (two[1] - two[0]).as_secs())
            .collect()
    }
}

impl Transport for Shaky {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        if is_count(&request.path) {
            let count = Tongue::Gemini.count(Some(1_000));
            return Box::pin(async move { Ok(wire::respond(200, count)) });
        }
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(Instant::now());
        let mut comes = self.comes.lock().unwrap_or_else(PoisonError::into_inner);
        let whole = Tongue::Gemini.stream(&Answer {
            text: r#"{"same":true}"#.to_owned(),
            finish: "STOP".to_owned(),
            used: Used {
                input: 1_000,
                output: 500,
            },
        });
        let response = match comes.pop_front() {
            None => Ok(wire::respond(200, whole)),
            Some(Comes::Refused(status)) => Ok(wire::respond(status, String::new())),
            Some(Comes::NoConnection) => Err(TransportError::Connect),
            Some(Comes::Unfinished) => {
                Ok(wire::respond(200, whole.replace("finishReason", "nothing")))
            }
            Some(Comes::Silent) => return Box::pin(std::future::pending()),
            Some(comes) => {
                let mut first = whole.into_bytes();
                let rest = Some(first.split_off(10));
                let body = Box::new(Pieces {
                    first: Some(first),
                    comes,
                    rest,
                });
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body,
                })
            }
        };
        Box::pin(async move { response })
    }
}

/// Asks the judge about one pair on a wire of its own.
async fn ask_the_judge(provider: &Arc<Shaky>, most: u64) -> (Result<bool, End>, Wire) {
    let wire = Wire::live(provider.clone(), Limit::Tokens(most), label(), Vec::new());
    let two = Two {
        place: HERE,
        expected: AMOUNTS,
        learned: "Write every amount with two decimals.",
    };
    let key = Secret::new(KEY.to_owned());
    let said = Judge::new(&[]).ask(&wire, &key, &two).await;
    (said, wire)
}

/// The waits of 5, 20 and 60 seconds, each after what the try before it took.
fn judge_waited(comes: &[Comes]) -> Vec<u64> {
    let each = comes.iter().zip([5, 20, 60]);
    each.map(|(comes, wait)| comes.took() + wait).collect()
}

/// What the failed questions leave counted: all that a question may take, but nothing for a refusal.
fn in_full(comes: &[Comes]) -> u64 {
    let paid = comes
        .iter()
        .filter(|comes| !matches!(comes, Comes::Refused(_)));
    2_000 * u64::try_from(paid.count()).expect("a few")
}

#[tokio::test(start_paused = true)]
async fn t49_the_judge_is_asked_again() {
    let (said, calm) = ask_the_judge(&Shaky::new(&[]), 2_000).await;
    assert_eq!(said, Ok(true));
    let full = Comes::Refused(503);
    let rows: [&[Comes]; 11] = [
        &[full],
        &[Comes::Refused(429)],
        &[Comes::Refused(409)],
        &[Comes::NoConnection],
        &[Comes::BreaksOff],
        &[Comes::Unfinished],
        &[Comes::Silent],
        &[Comes::Halts],
        &[Comes::Late(121)],
        &[full, Comes::BreaksOff, Comes::Silent],
        &[Comes::BreaksOff; 3],
    ];
    for comes in rows {
        let provider = Shaky::new(comes);
        let (said, wire) = ask_the_judge(&provider, in_full(comes) + 2_000).await;
        assert_eq!(said, Ok(true), "{comes:?}");
        assert_eq!(provider.asked(), comes.len() + 1, "{comes:?}");
        assert_eq!(provider.gaps(), judge_waited(comes), "{comes:?}");
        assert_eq!(wire.used(), in_full(comes) + 1_500, "{comes:?}");
        assert_eq!(wire.calls(), calm.calls(), "{comes:?}");
    }

    let provider = Shaky::new(&[Comes::Late(119)]);
    let (said, wire) = ask_the_judge(&provider, 2_000).await;
    assert_eq!((said, provider.asked(), wire.used()), (Ok(true), 1, 1_500));
}

#[tokio::test(start_paused = true)]
async fn t49_four_questions_without_an_answer() {
    let full = Comes::Refused(503);
    let rows: [&[Comes]; 5] = [
        &[full; 4],
        &[Comes::BreaksOff; 4],
        &[Comes::Unfinished; 4],
        &[Comes::Silent; 4],
        &[Comes::Halts, full, Comes::NoConnection, Comes::BreaksOff],
    ];
    for comes in rows {
        let provider = Shaky::new(comes);
        let (said, wire) = ask_the_judge(&provider, 100_000).await;
        let wanted = End::NoResult("the judge couldn't be reached".to_owned());
        assert_eq!(said, Err(wanted), "{comes:?}");
        assert_eq!(provider.asked(), 4, "{comes:?}");
        assert_eq!(provider.gaps(), judge_waited(comes), "{comes:?}");
        assert_eq!(wire.used(), in_full(comes), "{comes:?}");
        assert!(wire.calls().is_empty(), "{comes:?}");
    }

    let provider = Shaky::new(&[Comes::Silent]);
    let (said, _) = ask_the_judge(&provider, 3_999).await;
    let why = "stopped at the limit, 2,000 of 3,999 tokens used".to_owned();
    assert_eq!((said, provider.asked()), (Err(End::NoResult(why)), 1));
}

#[tokio::test(start_paused = true)]
async fn t49_a_run_that_could_not_reach_the_judge() {
    let place = Place::new("t49");
    mini::bare().write(&place.golden());
    let folder = place.golden().join("recording");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join(FILE), "the last one").expect("a recording");
    let provider = Shaky::new(&[Comes::Refused(503); 4]);
    let args = ["--live", "--max-dollars", "12"];
    let ended = run(&args, &place.world(provider.clone())).await;
    let wanted = [
        "at most $12.00",
        "no result: the judge couldn't be reached. Nothing was replaced.",
    ];
    assert_eq!(ended.report, wanted);
    assert_eq!((ended.end.code(), provider.asked()), (3, 4));
    assert_eq!(place.bytes(), b"the last one");
}
