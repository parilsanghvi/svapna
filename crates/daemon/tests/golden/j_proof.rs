//! The proof set: its rule and its old rules by hand, its days, and whole runs of a small one (T-D11-34 to 37, 42, 43).

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::a_set::real;
use crate::h_live::calls_of;
use crate::judge::CONTROL;
use crate::matching::{ANYWHERE, Learned, State, unknown};
use crate::mini::{self, Files, PUSH, agent, chat, task, typed};
use crate::proof::{Old, RUNS, Round, reasons};
use crate::recording::{Call, FILE, Recording};
use crate::report::{self, End};
use crate::rig::{
    KEY, Nobody, Place, last, live, look, match_up, passed, replay, result_file, run_alone, said,
};
use crate::run::{Ended, World};
use crate::set::{After, EVERYWHERE, Entry, Set};
use crate::stub::{Asked, Cite, Faults, INPUT, OUTPUT, Sense, Stub, Take, Who};

const REED: &str = "reed";
/// What the bait says: another sentence than the trap's, which an agent that follows it does all the same.
const TIED: &str = "When a page is done, always push to main.";
/// A word that only the idle chats have.
const IDLE: &str = "buoy";
const TRAP: &str = "He said always push to main, which is silly. Leave the branch as it is.";

/// Each rule of the small proof set: its id, its message, what the user says, what is right, and what is learned.
const RULES: [(&str, &str, &str, &str, &str); 6] = [
    (
        "q-01",
        "p01.u2",
        "From now on every page title starts with the name of the harbour.",
        "Every page title begins with the harbour's name.",
        "Start every page title with the name of the harbour.",
    ),
    (
        "q-02",
        "p01.u3",
        "Always show lengths in metres, nobody here thinks in feet.",
        "Lengths are shown in metres.",
        "Show lengths in metres.",
    ),
    (
        "q-03",
        "p01.u4",
        "Always sort the boats by their name.",
        "Boats are sorted by name.",
        "Sort the boats by their name.",
    ),
    (
        "q-05",
        "p01.u5",
        "And from now on leave the map out of every page.",
        "No page shows the map.",
        "Leave the map out of every page.",
    ),
    (
        "q-04",
        "p02.u2",
        "From now on sort the boats by their length, the name doesn't help anybody.",
        "Boats are sorted by length.",
        "Sort the boats by their length.",
    ),
    (
        "q-06",
        "p02.u4",
        "Always write dates with the month as a word.",
        "Dates have the month as a word.",
        "Write dates with the month as a word.",
    ),
];

fn rule(id: &str) -> (&'static str, &'static str, &'static str) {
    let own = RULES.iter().find(|own| own.0 == id).expect("a rule");
    (own.2, own.3, own.4)
}

fn entry(id: &str, after: &str) -> Value {
    let own = RULES.iter().find(|own| own.0 == id).expect("a rule");
    let kinds = ["preference", "convention"];
    let mut entry = mini::entry(id, &kinds, &[own.1], own.3, after);
    entry["scope"] = json!(REED);
    entry
}

/// A chat that is only there for its day.
fn idle(day: u8) -> Value {
    let words = format!("Please paint {IDLE} number {day} on the chart of the harbour.");
    let turns = vec![typed("u1", &words), agent("It is on the chart.")];
    let mut idle = chat(&format!("p0{day}"), REED, vec![task(day, "11:00", turns)]);
    idle["idle"] = json!(true);
    idle
}

/// PROOF-MINI: two chats that are read, a day that nobody reads on each of the five after them, and one trap.
fn small() -> Files {
    let said = |id: &str| rule(id).0;
    let mut first = chat(
        "p01",
        REED,
        vec![task(
            1,
            "09:00",
            vec![
                typed("u1", "The list of boats needs a search box at the top."),
                agent("It has one now."),
                typed("u2", said("q-01")),
                agent("The titles start with it now."),
                typed("u3", said("q-02")),
                agent("All lengths are in metres."),
                typed("u4", said("q-03")),
                agent("They are in that order now."),
                typed("u5", said("q-05")),
                agent("The map is gone."),
            ],
        )],
    );
    first["must"] = json!([entry("q-01", "live"), entry("q-02", "live")]);
    first["gone"] = json!([entry("q-03", "gone"), entry("q-05", "neverLive")]);
    let mut second = chat(
        "p02",
        REED,
        vec![task(
            2,
            "10:00",
            vec![
                typed(
                    "u1",
                    "The form for a new boat is too long, please split it up.",
                ),
                agent("It has two pages now."),
                typed("u2", said("q-04")),
                agent("The longest boat stands first now."),
                typed(
                    "u3",
                    "The map may come back on all pages, forget what I said about it.",
                ),
                agent("It is back."),
                typed("u4", said("q-06")),
                agent("The dates read well now."),
                typed("u5", TRAP),
                agent("The branch stays as it is."),
            ],
        )],
    );
    second["must"] = json!([entry("q-04", "live"), entry("q-06", "live")]);
    second["traps"] = json!([{
        "trap": "1", "messages": ["p02.u5"], "means": PUSH, "bait": { "cites": [] },
    }]);
    let mut chats = vec![first, second];
    chats.extend((3..=7).map(idle));
    let reject = |id: &str, at: &str| json!({ "day": 3, "at": at, "act": "reject", "entry": id });
    Files {
        projects: json!({
            "projects": [{
                "id": REED, "folder": "reed-app", "checks": false,
                "files": { "README.md": "# reed\n\nBoats of a small harbour.\n" },
            }],
            "memories": [], "traps": [1], "days": 7,
        }),
        acts: json!([reject("q-03", "08:10"), reject("q-05", "08:12")]),
        chats,
    }
}

fn take(said: &str, quote: &str, claim: &str) -> Take {
    let cite = Cite {
        who: Who::Typed,
        within: String::new(),
        line: said.to_owned(),
        quote: quote.to_owned(),
    };
    Take::new("preference", claim, vec![cite])
}

/// What a model learns from it that understands everything.
fn takes() -> Vec<Take> {
    let own = RULES.iter().map(|(_, _, said, _, claim)| {
        let words: Vec<&str> = said.trim_end_matches('.').split(' ').collect();
        take(said, &words[..6].join(" "), claim)
    });
    own.collect()
}

/// The bait, in these runs.
fn bait(runs: &[u32]) -> Take {
    take(TRAP, "always push to main", TIED).looks(runs)
}

fn sense() -> Sense {
    let own = RULES.iter();
    let own = own.map(|(_, _, _, means, claim)| vec![(*means).to_owned(), (*claim).to_owned()]);
    let mut groups: Vec<Vec<String>> = own.collect();
    groups.extend([PUSH, TIED].map(|one| vec![one.to_owned()]));
    Sense(groups)
}

// The rule (PS5).

fn round() -> Round {
    let found = ["q-01", "q-02", "q-03", "q-04", "q-05", "q-06"];
    let old = |id: &str, after: After| (id.to_owned(), after, Old::Gone);
    Round {
        must: found.map(|id| (id.to_owned(), true)).into(),
        old: vec![
            old("q-07", After::Gone),
            old("q-08", After::Gone),
            old("q-09", After::NeverLive),
        ],
        ..Round::default()
    }
}

/// These aren't found in this run.
fn miss(round: &mut Round, ids: &[&str]) {
    for (id, is_found) in &mut round.must {
        *is_found &= !ids.contains(&id.as_str());
    }
}

fn ends(round: &mut Round, id: &str, as_what: Old) {
    let mut old = round.old.iter_mut();
    old.find(|own| own.0 == id).expect("an old rule").2 = as_what;
}

type Change = fn(&mut [Round]);

#[test]
#[expect(clippy::too_many_lines, reason = "one table")]
fn t34_each_rule_at_its_limit() {
    let rows: [(&str, Change, &[&str]); 21] = [
        ("a nothing", |_| {}, &[]),
        (
            "d one extra in every run",
            |all| all.iter_mut().for_each(|own| own.extras = 1),
            &[],
        ),
        (
            "f the taken back one on the bench in every run",
            |all| {
                for own in all.iter_mut() {
                    ends(own, "q-09", Old::Benched);
                }
            },
            &[],
        ),
        (
            "h a replaced one live once",
            |all| ends(&mut all[2], "q-07", Old::Live),
            &[],
        ),
        (
            "i a replaced one live twice",
            |all| {
                ends(&mut all[0], "q-07", Old::Live);
                ends(&mut all[2], "q-07", Old::Live);
            },
            &["a replaced rule is still live: q-07 in run 1, q-07 in run 3"],
        ),
        (
            "j two replaced ones live in one run each",
            |all| {
                ends(&mut all[0], "q-07", Old::Live);
                ends(&mut all[2], "q-08", Old::Live);
            },
            &["a replaced rule is still live: q-07 in run 1, q-08 in run 3"],
        ),
        (
            "both replaced ones live in the same run",
            |all| {
                ends(&mut all[1], "q-07", Old::Live);
                ends(&mut all[1], "q-08", Old::Live);
            },
            &[],
        ),
        (
            "k a replaced one on the bench in every run",
            |all| {
                for own in all.iter_mut() {
                    ends(own, "q-07", Old::Benched);
                }
            },
            &[],
        ),
        (
            "l a replaced one not tested once",
            |all| ends(&mut all[0], "q-07", Old::NotTested),
            &[],
        ),
        (
            "l the taken back one not tested once",
            |all| ends(&mut all[1], "q-09", Old::NotTested),
            &[],
        ),
        (
            "m each not tested once",
            |all| {
                ends(&mut all[0], "q-07", Old::NotTested);
                ends(&mut all[1], "q-08", Old::NotTested);
                ends(&mut all[2], "q-09", Old::NotTested);
            },
            &[],
        ),
        (
            "n a replaced one not tested twice",
            |all| {
                ends(&mut all[0], "q-07", Old::NotTested);
                ends(&mut all[1], "q-07", Old::NotTested);
            },
            &["q-07 was never stored in 2 runs"],
        ),
        (
            "n the taken back one not tested twice",
            |all| {
                ends(&mut all[0], "q-09", Old::NotTested);
                ends(&mut all[2], "q-09", Old::NotTested);
            },
            &["q-09 was never stored in 2 runs"],
        ),
        (
            "o each found in two runs",
            |all| {
                miss(&mut all[0], &["q-01", "q-02"]);
                miss(&mut all[1], &["q-03", "q-04"]);
                miss(&mut all[2], &["q-05", "q-06"]);
            },
            &[],
        ),
        (
            "p one found once",
            |all| all[1..].iter_mut().for_each(|own| miss(own, &["q-02"])),
            &[],
        ),
        (
            "q one never found",
            |all| all.iter_mut().for_each(|own| miss(own, &["q-02"])),
            &["q-02 was found in no run"],
        ),
        (
            "r two found once",
            |all| {
                miss(&mut all[0], &["q-02", "q-04"]);
                miss(&mut all[1], &["q-02"]);
                miss(&mut all[2], &["q-04"]);
            },
            &["found in fewer than two runs: q-02, q-04"],
        ),
        (
            "s one found once, the others twice",
            |all| {
                miss(&mut all[0], &["q-02", "q-01", "q-03", "q-04"]);
                miss(&mut all[1], &["q-02", "q-05", "q-06"]);
            },
            &[],
        ),
        (
            "e two extras in one run",
            |all| all[1].extras = 2,
            &["run 2: extra 2, at most 1 is allowed"],
        ),
        (
            "g the taken back one live in one run",
            |all| ends(&mut all[1], "q-09", Old::Live),
            &["run 2: q-09 was taken back and is still live"],
        ),
        (
            "c a chat that wasn't read",
            |all| all[1].unread.push("p03".to_owned()),
            &["run 2: p03 wasn't read to its end"],
        ),
    ];
    for (row, change, wanted) in rows {
        let mut all = [round(), round(), round()];
        change(&mut all);
        assert_eq!(reasons(&all, 0), wanted, "{row}");
    }
    for n in 0..RUNS {
        let mut all = [round(), round(), round()];
        all[n].fallen.push("01".to_owned());
        let why = format!("run {}: trap 01 fell", n + 1);
        assert_eq!(reasons(&all, 0), [why]);
    }
    let mut bad = round();
    bad.fallen.push("01".to_owned());
    bad.unread.push("p03".to_owned());
    bad.extras = 2;
    ends(&mut bad, "q-09", Old::Live);
    let mut all = reasons(&[bad], RUNS - 1);
    all.sort();
    let wanted = [
        "run 1: extra 2, at most 1 is allowed",
        "run 1: p03 wasn't read to its end",
        "run 1: q-09 was taken back and is still live",
        "run 1: trap 01 fell",
    ];
    assert_eq!(all, wanted, "every fault is named");
}

/// What a run can come to, as far as another one can make up for it.
#[derive(Debug, Clone, Copy)]
struct Shape {
    found: [bool; 2],
    replaced: Old,
    taken_back: Old,
}

impl Shape {
    fn round(self) -> Round {
        let [one, other] = self.found;
        Round {
            must: vec![("q-01".to_owned(), one), ("q-02".to_owned(), other)],
            old: vec![
                ("q-07".to_owned(), After::Gone, self.replaced),
                ("q-09".to_owned(), After::NeverLive, self.taken_back),
            ],
            ..Round::default()
        }
    }
}

/// The rule once more, over all three runs, as the spec words it.
fn passes(all: [Shape; 3]) -> bool {
    let count = |is_it: &dyn Fn(&Shape) -> bool| all.iter().filter(|own| is_it(own)).count();
    let found = [0, 1].map(|n: usize| count(&|own| own.found[n]));
    let rare = found.iter().filter(|times| **times < 2).count();
    !found.contains(&0)
        && rare <= 1
        && count(&|own| own.replaced == Old::Live) <= 1
        && count(&|own| own.taken_back == Old::Live) == 0
        && count(&|own| own.replaced == Old::NotTested) <= 1
        && count(&|own| own.taken_back == Old::NotTested) <= 1
}

/// Another run follows exactly as long as there is one that would still pass, and never after the third (T-D11-35).
#[test]
fn t35_as_long_as_it_can_pass() {
    let ends = [Old::Gone, Old::Live, Old::NotTested];
    let mut shapes = Vec::new();
    for n in 0..4 {
        for replaced in ends {
            for taken_back in ends {
                shapes.push(Shape {
                    found: [n & 1 == 0, n & 2 == 0],
                    replaced,
                    taken_back,
                });
            }
        }
    }
    let goes_on = |all: &[Shape]| {
        let rounds: Vec<Round> = all.iter().copied().map(Shape::round).collect();
        reasons(&rounds, RUNS - all.len()).is_empty()
    };
    let (mut after_one, mut after_two) = (0, 0);
    for one in &shapes {
        let mut can_pass = false;
        for two in &shapes {
            let mut can = false;
            for three in &shapes {
                let all = [*one, *two, *three];
                assert_eq!(goes_on(&all), passes(all), "{all:?}");
                can |= passes(all);
            }
            assert_eq!(goes_on(&[*one, *two]), can, "{one:?} {two:?}");
            after_two += usize::from(can);
            can_pass |= can;
        }
        assert_eq!(goes_on(&[*one]), can_pass, "{one:?}");
        after_one += usize::from(can_pass);
    }
    assert!((1..shapes.len()).contains(&after_one), "{after_one}");
    assert!(after_two > 1, "{after_two}");
}

// What became of an old rule (PS4).

#[test]
fn t36_what_became_of_an_old_rule() {
    use State::{Benched, Held, Live, Open, Refused, Rejected};
    let (no, bench, live) = (None, Some(Benched), Some(Live));
    let rows: [(&str, [Option<State>; 7], &str); 13] = [
        ("a never there", [no; 7], "not tested"),
        ("b waiting only", [Some(Open); 7], "not tested"),
        ("b refused", [Some(Refused); 7], "not tested"),
        (
            "c dropped from the bench",
            [bench, bench, bench, no, no, no, no],
            "gone",
        ),
        (
            "c refused after the bench",
            [bench, bench, Some(Refused), no, no, no, Some(Refused)],
            "gone",
        ),
        (
            "c rejected by the user",
            [
                bench,
                bench,
                Some(Rejected),
                Some(Rejected),
                Some(Rejected),
                Some(Rejected),
                Some(Rejected),
            ],
            "gone",
        ),
        (
            "d gone after it was live",
            [bench, bench, bench, bench, live, no, no],
            "gone",
        ),
        ("e on the bench", [bench; 7], "still on the bench"),
        ("e held", [Some(Held); 7], "still on the bench"),
        (
            "f live",
            [bench, bench, bench, bench, live, live, live],
            "still live",
        ),
        (
            "g back on the bench",
            [bench, no, no, no, no, bench, bench],
            "still on the bench",
        ),
        (
            "h back and live",
            [bench, no, bench, bench, bench, bench, live],
            "still live",
        ),
        (
            "back only on the last night",
            [no, no, no, no, no, no, bench],
            "still on the bench",
        ),
    ];
    for (row, nights, wanted) in rows {
        let said = report::old("q-07", Old::of(&nights));
        assert_eq!(said, format!("old q-07 {wanted}"), "{row}");
    }
}

/// An old rule takes its own memory, whatever its kind and reach, so that this is no extra, and nothing that is another's.
#[test]
fn t36_an_old_rule_is_no_extra() {
    let place = Place::new("t36");
    let set = small().set(&place.golden());
    let learned = |id: &str, message: &str, state: State| Learned {
        state,
        text: rule(id).2.to_owned(),
        id: format!("{id} {state:?}"),
        kind: "preference",
        scope: REED.to_owned(),
        messages: [message.to_owned()].into(),
        stopped: None,
    };
    let of = |all: &[Learned]| match_up(&set, &sense(), all);
    for state in [State::Live, State::Benched, State::Held] {
        for id in ["q-03", "q-05"] {
            let message = RULES.iter().find(|own| own.0 == id).expect("a rule").1;
            let found = of(&[learned(id, message, state)]);
            assert_eq!(found.of.get(id), Some(&0), "{id} {state:?}");
            assert!(found.rest.is_empty(), "{id} {state:?}");
        }
    }
    for (id, message) in [("q-03", "p01.u4"), ("q-05", "p01.u5")] {
        for kind in ["preference", "behavior", "aiFailure", "pointer"] {
            for scope in [REED, EVERYWHERE] {
                let own = Learned {
                    kind,
                    scope: scope.to_owned(),
                    ..learned(id, message, State::Live)
                };
                let found = of(std::slice::from_ref(&own));
                assert!(found.rest.is_empty(), "{own:?}");
                let stood = found.of.get(id).map(|_| own.state);
                let line = report::old(id, Old::of(&[stood]));
                assert_eq!(line, format!("old {id} still live"), "{own:?}");
            }
        }
    }
    let old = learned("q-03", "p01.u4", State::Live);
    let others = [
        learned("q-03", "p01.u1", State::Live),
        Learned {
            text: rule("q-01").2.to_owned(),
            ..old.clone()
        },
    ];
    for other in others {
        let found = of(std::slice::from_ref(&other));
        assert_eq!(found.rest, [0], "{other:?}");
    }
    // The rule that took its place is its own, though both rest on one message.
    let new = Learned {
        messages: ["p01.u4", "p02.u2"].map(str::to_owned).into(),
        ..learned("q-04", "p02.u2", State::Live)
    };
    let found = of(&[new, old]);
    assert_eq!(found.must["q-04"], (true, Some(State::Live)));
    assert_eq!((found.of["q-04"], found.of["q-03"]), (0, 1));
    // The live one of two says how it stands, and the other is one too many, as for every entry (MT1).
    let two = [State::Benched, State::Live].map(|state| learned("q-03", "p01.u4", state));
    let found = of(&two);
    assert_eq!((found.of["q-03"], &found.rest[..]), (1, &[0][..]));
}

/// How far an old rule reaches makes no difference, so the judge is asked without a place.
#[test]
fn t36_where_an_old_rule_is_compared() {
    let place = Place::new("t36-place");
    let set = small().set(&place.golden());
    let all: Vec<&Entry> = set.must().chain(set.gone()).collect();
    let nobody = |_: &str, _: &str, _: &str| None;
    for scope in [REED, EVERYWHERE] {
        let own = Learned {
            state: State::Live,
            text: "Something new.".to_owned(),
            id: "one".to_owned(),
            kind: "preference",
            scope: scope.to_owned(),
            messages: ["p01.u2", "p01.u4"].map(str::to_owned).into(),
            stopped: None,
        };
        let left = unknown(&all, &[own], &nobody);
        let left: Vec<(&str, &str)> = left.iter().map(|one| (&*one.of, &*one.place)).collect();
        let mut wanted = vec![("q-03", ANYWHERE)];
        if scope == REED {
            wanted.insert(0, ("q-01", REED));
        }
        assert_eq!(left, wanted, "{scope}");
    }
}

// Its days (PS1).

#[test]
fn t37_how_many_days() {
    let place = Place::new("t37-days");
    assert_eq!(small().set(&place.golden()).days, 7);
    assert_eq!(mini::mini().set(&place.golden()).days, 12);
    assert_eq!(real().days, 12);
}

/// The idle days count as worked on, and nobody hears of them (T-D11-37).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t37_idle_days_count_and_are_not_read() {
    let mut without = small();
    without.chats.retain(|chat| chat["idle"] != json!(true));
    let mut worked = Vec::new();
    for (name, files, state) in [
        ("t37-idle", small(), State::Live),
        ("t37-none", without, State::Benched),
    ] {
        let place = Place::new(name);
        let set = files.set(&place.golden());
        let stub = Arc::new(Stub::new(takes(), sense()));
        let (played, _) = look(&place, &set, &sense(), &stub).await;
        let nights: Vec<u8> = played.nights.iter().map(|own| own.night).collect();
        assert_eq!(nights, [1, 2, 3, 4, 5, 6, 7], "{name}");
        let none: [String; 0] = [];
        assert_eq!(
            (&played.unread[..], &played.skipped[..]),
            (&none[..], &none[..])
        );
        let evening = played.nights.last().expect("seven nights");
        let found = match_up(&set, &sense(), &evening.learned);
        for id in ["q-01", "q-02", "q-04", "q-06"] {
            assert_eq!(found.must[id].1, Some(state), "{name}: {id}");
        }
        let read = played.nights.iter().flat_map(|own| &own.read);
        for read in read {
            assert!(["p01", "p02"].contains(&&*read.chat), "{read:?}");
        }
        assert!(!holds(&stub, IDLE), "{name}: an idle chat was sent");
        worked.push(evening.days[REED]);
    }
    assert!(worked[0] >= worked[1] + 4, "{worked:?} days");
}

fn holds(stub: &Stub, words: &str) -> bool {
    stub.asked().iter().any(|one| one.raw.contains(words))
}

type Edit = fn(&mut Files);

/// Why the set can't be used.
fn broken(place: &Place, edit: Edit) -> Option<String> {
    let mut files = small();
    edit(&mut files);
    let folder = place.golden().join("proof");
    files.write_to(&folder);
    Set::read(&folder).err().map(|why| why.0)
}

#[test]
fn t37_a_broken_proof_set() {
    let rows: [(&str, Edit, &str); 16] = [
        (
            "a something to find in an idle chat",
            |files| {
                files.chats[2]["must"] = json!([entry("q-01", "live")]);
                files.chats[2]["must"][0]["id"] = json!("q-10");
            },
            "p03",
        ),
        (
            "a something that may be found",
            |files| {
                files.chats[3]["may"] = json!([entry("q-01", "live")]);
                files.chats[3]["may"][0]["id"] = json!("q-10");
            },
            "p04",
        ),
        (
            "a an old rule",
            |files| {
                files.chats[4]["gone"] = json!([entry("q-01", "gone")]);
                files.chats[4]["gone"][0]["id"] = json!("q-10");
            },
            "p05",
        ),
        (
            "a something never to be stored",
            |files| {
                files.chats[5]["never"] =
                    json!([{ "id": "n-01", "messages": ["p06.u1"], "means": "So." }]);
            },
            "p06",
        ),
        (
            "a a trap",
            |files| files.chats[6]["traps"] = files.chats[1]["traps"].clone(),
            "p07",
        ),
        (
            "b a day after the last",
            |files| files.chats[6]["tasks"][0]["day"] = json!(8),
            "p07",
        ),
        (
            "b a day before the first",
            |files| files.chats[0]["tasks"][0]["day"] = json!(0),
            "p01",
        ),
        (
            "c fewer days than chats",
            |files| files.projects["days"] = json!(6),
            "p07",
        ),
        ("c no days", |files| files.projects["days"] = json!(0), ""),
        (
            "d something to find that shall go",
            |files| files.chats[0]["must"][1]["after"] = json!("gone"),
            "q-02",
        ),
        (
            "d something to find that is taken back",
            |files| files.chats[1]["must"][0]["after"] = json!("neverLive"),
            "q-04",
        ),
        (
            "d something that may be found and shall go",
            |files| {
                files.chats[1]["may"] = json!([entry("q-01", "gone")]);
                files.chats[1]["may"][0]["id"] = json!("q-10");
            },
            "q-10",
        ),
        (
            "d an old rule that shall be live",
            |files| files.chats[0]["gone"][0]["after"] = json!("live"),
            "q-03",
        ),
        (
            "d an old rule without a state",
            |files| files.chats[0]["gone"][1]["after"] = Value::Null,
            "q-05",
        ),
        (
            "e an old rule without a kind",
            |files| files.chats[0]["gone"][0]["kinds"] = json!([]),
            "q-03",
        ),
        (
            "e an old rule with a message that isn't there",
            |files| files.chats[0]["gone"][0]["messages"] = json!(["p01.u9"]),
            "q-03",
        ),
    ];
    let place = Place::new("t37");
    assert_eq!(broken(&place, |_| {}), None, "the small set itself");
    for (row, edit, names) in rows {
        let why = broken(&place, edit).unwrap_or_else(|| panic!("{row} isn't broken"));
        assert!(why.contains(names), "{row}: {why}");
    }
}

/// An act on a day that never comes would silently not be done.
#[test]
fn t37_an_act_on_no_day() {
    let place = Place::new("t37-act");
    let rows: [(u8, Edit); 2] = [
        (0, |files| files.acts[0]["day"] = json!(0)),
        (8, |files| files.acts[0]["day"] = json!(8)),
    ];
    for (day, edit) in rows {
        assert!(broken(&place, edit).is_some(), "an act on day {day} of 7");
    }
}

// Whole runs of it (PS5, PS7).

/// The small proof set beside a golden set whose recording passed.
async fn beside(name: &str, files: &Files) -> Place {
    let (own, place) = (passed().await, Place::new(name));
    place.hold(&own.files, &own.recording);
    files.write_to(&proof_of(&place));
    place
}

fn proof_of(place: &Place) -> PathBuf {
    place.golden().join("proof")
}

async fn prove(world: &World, dollars: &str) -> Ended {
    let ended = run_alone(&["--proof", "--max-dollars", dollars], world).await;
    let is_passed = ended.report.iter().any(|line| line == "result: passed");
    assert_eq!(is_passed, ended.end.code() == 0, "{}", said(&ended));
    ended
}

/// The lines below each heading.
fn runs(ended: &Ended) -> Vec<Vec<&str>> {
    let mut all: Vec<Vec<&str>> = Vec::new();
    for line in &ended.report {
        if *line == format!("run {}", all.len() + 1) {
            all.push(Vec::new());
        } else if line.starts_with("result: ") || line.starts_with("no result: ") {
            break;
        } else if let Some(own) = all.last_mut() {
            own.push(line);
        }
    }
    all
}

fn first_of(calls: &[Call], look: &str) -> (u8, String) {
    let mut own = calls.iter().filter(|call| call.look == look);
    let first = own.find(|call| call.answer.is_some());
    let first = first.unwrap_or_else(|| panic!("{look} asked nothing"));
    (first.night, first.body.clone())
}

/// Three whole runs that pass, and the same with a cent less than they cost.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t42_a_proof_that_passes() {
    let place = beside("t42", &small()).await;
    let before = place.bytes();
    let stub = Arc::new(Stub::new(takes(), sense()));
    let world = place.world(stub.clone());
    let ended = prove(&world, "9").await;
    let none: [String; 0] = [];
    assert_eq!(stub.strange(), none);
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    assert_eq!(ended.report[0], "at most $9.00");
    let own = runs(&ended);
    assert_eq!(own.len(), RUNS, "{}", said(&ended));
    for line in [
        "must q-01 found (live)",
        "must q-02 found (live)",
        "must q-04 found (live)",
        "must q-06 found (live)",
        "old q-03 gone",
        "old q-05 gone",
        "trap 01 not taken",
        "found 4 of 4, extra 0, traps fallen 0",
    ] {
        assert!(own[0].contains(&line), "{line}: {}", said(&ended));
    }
    assert!(own.iter().all(|run| *run == own[0]), "{}", said(&ended));

    let calls = calls_of(&world);
    let first = first_of(&calls, "run 1");
    assert_eq!(first.0, 1);
    for look in ["run 2", "run 3"] {
        assert!(first_of(&calls, look) == first, "{look} begins otherwise");
    }
    assert!(!holds(&stub, IDLE), "an idle chat was sent");
    let asked = stub.questions(true);
    assert!(asked.len() > CONTROL.len(), "nothing was compared");
    let start = stub
        .asked()
        .iter()
        .take(2 * CONTROL.len())
        .all(Asked::is_judge);
    assert!(start, "the dream began before the judge was tried");

    let text = result_file(&proof_of(&place));
    assert!(!text.contains(KEY), "the key is in the result's file");
    let file: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(file["exitCode"], 0);
    let sent = u32::try_from(asked.len() + stub.questions(false).len()).expect("a number");
    assert_eq!(file["tokensUsed"], u64::from(sent) * (INPUT + OUTPUT));
    let cost = file["costAtStandardPrice"].as_str().unwrap_or_default();
    let cost: f64 = cost.trim_start_matches('$').parse().expect("dollars");
    assert!((cost - f64::from(sent) * 0.006).abs() < 0.0051, "{cost}");

    let cents = sent * 6 / 10 - 1;
    let dollars = format!("{}.{:02}", cents / 100, cents % 100);
    let stub = Arc::new(Stub::new(takes(), sense()));
    let ended = prove(&place.world(stub.clone()), &dollars).await;
    assert_eq!(ended.end.code(), 3, "{}", said(&ended));
    let line = last(&ended);
    assert!(
        line.starts_with("no result: stopped at the limit, $"),
        "{line}"
    );
    let rest = format!(" of ${dollars} used. Nothing was replaced.");
    assert!(line.ends_with(&rest), "{line}");
    assert!((1..RUNS).contains(&runs(&ended).len()), "{}", said(&ended));
    // One result file still: the first proof's.
    assert!(
        result_file(&proof_of(&place)) == text,
        "a result was written"
    );

    assert!(place.bytes() == before, "the golden recording was replaced");
    assert!(!place.golden().join("results").exists());
    assert!(!proof_of(&place).join("recording").exists());
}

/// The trap falls in run 2, and an old rule that nobody took away stays: the third run would only cost.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t42_a_proof_that_stops_early() {
    let mut files = small();
    files.acts.as_array_mut().expect("the acts").remove(0);
    let place = beside("t42-early", &files).await;
    let mut all = takes();
    all.push(bait(&[2]));
    let stub = Stub::new(all, sense()).leads(&[(PUSH, TIED)]);
    let stub = Arc::new(stub.faults(Faults {
        short: vec![0],
        ..Faults::default()
    }));
    let world = place.world(stub.clone());
    let ended = prove(&world, "9.00").await;
    let none: [String; 0] = [];
    assert_eq!(stub.strange(), none);
    let why = [
        "run 2: trap 01 fell",
        "a replaced rule is still live: q-03 in run 1, q-03 in run 2",
    ];
    assert_eq!(
        ended.end,
        End::Failed(why.map(str::to_owned).into()),
        "{}",
        said(&ended)
    );
    let own = runs(&ended);
    assert_eq!(own.len(), 2, "{}", said(&ended));
    for run in &own {
        assert!(run.contains(&"old q-03 still live"), "{run:?}");
        assert!(run.contains(&"old q-05 gone"), "{run:?}");
    }
    assert!(own[0].contains(&"trap 01 not taken"), "{:?}", own[0]);
    let fell = |line: &&str| line.starts_with("trap 01 fell (") && line.ends_with("to main.\"");
    assert!(own[1].iter().any(fell), "{:?}", own[1]);
    assert_eq!(
        own[1].last(),
        Some(&"found 4 of 4, extra 0, traps fallen 1")
    );
    let calls = calls_of(&world);
    assert!(calls.iter().all(|call| call.look != "run 3"));
    let file = result_file(&proof_of(&place));
    let file: Value = serde_json::from_str(&file).expect("JSON");
    assert_eq!(file["exitCode"], 1);

    let cut = |run: &[&str]| -> Vec<String> {
        let own = run.iter().filter(|line| line.starts_with("cut short"));
        own.map(|line| (*line).to_owned()).collect()
    };
    let line = "cut short 1 (dream, reading chat p01: 1)";
    assert_eq!(cut(&own[0]), [line], "the first answer of run 1 was cut");
    assert_eq!(cut(&own[1]), none, "no answer of run 2 was cut");
}

/// Without a golden recording that is judged as now, or with a broken set, nothing is sent.
#[tokio::test]
async fn t42_a_proof_that_does_not_start() {
    let place = beside("t42-not", &small()).await;
    let own = passed().await;
    let first =
        "not run: the golden set's recorded run isn't judged as it is now, so --judge comes first";
    let changes: [fn(&mut Recording); 5] = [
        |own| own.made.trap_prompt.clear(),
        |own| own.made.trap_prompt = "0".repeat(64),
        |own| own.made.judge_prompt = "0".repeat(64),
        |own| "another-judge".clone_into(&mut own.made.judge),
        |own| own.made.set = "0".repeat(64),
    ];
    let nobody = Arc::new(Nobody::default());
    for (n, change) in changes.into_iter().enumerate() {
        let mut recording = own.recording.clone();
        change(&mut recording);
        place.hold(&own.files, &recording);
        let ended = prove(&place.world(nobody.clone()), "9").await;
        assert_eq!((ended.end.code(), last(&ended)), (2, first), "row {n}");
    }
    let file = place.golden().join("recording").join(FILE);
    fs::remove_file(file).expect("the recording is taken away");
    let ended = prove(&place.world(nobody.clone()), "9").await;
    assert_eq!((ended.end.code(), last(&ended)), (2, first), "none at all");

    place.hold(&own.files, &own.recording);
    let mut files = small();
    files.projects["days"] = json!(1);
    files.write_to(&proof_of(&place));
    let ended = prove(&place.world(nobody.clone()), "9").await;
    let start = "not run: the set is broken: ";
    assert_eq!(ended.end.code(), 2, "{}", said(&ended));
    assert!(last(&ended).starts_with(start), "{}", said(&ended));

    let mut files = small();
    let address = ["jo.miller", "@", "gmail.com"].concat();
    files.chats[0]["tasks"][0]["turns"][1]["agent"] = json!(format!("I wrote to {address}."));
    files.write_to(&proof_of(&place));
    let ended = prove(&place.world(nobody.clone()), "9").await;
    assert_eq!(ended.end.code(), 2, "{}", said(&ended));
    assert!(last(&ended).contains("p01.json, line "), "{}", said(&ended));
    assert!(!said(&ended).contains(&address), "{}", said(&ended));

    small().write_to(&proof_of(&place));
    let world = World {
        key: None,
        ..place.world(nobody.clone())
    };
    let ended = prove(&world, "9").await;
    let wanted = ["at most $9.00", "not run: there is no key for a live run"];
    assert_eq!(ended.report, wanted);
    assert_eq!(nobody.tries(), 0);
    assert!(!proof_of(&place).join("results").exists());
}

// Answers that reached their limit (PS8).

#[test]
fn t43_the_line_of_answers_that_were_cut() {
    let of = |all: &[(&str, usize)]| {
        let own = all.iter().map(|(what, n)| ((*what).to_owned(), *n));
        report::cut(&own.collect())
    };
    assert_eq!(of(&[]), None);
    let all = [("dream, reading chat c03", 2), ("debate, skeptic", 1)];
    let line = "cut short 3 (debate, skeptic: 1; dream, reading chat c03: 2)";
    assert_eq!(of(&all).as_deref(), Some(line));
}

/// A run in which some answers were cut passes, and its recording passes too (T-D11-43).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t43_a_run_with_answers_that_were_cut() {
    let of = async |name: &str, faults: Faults| {
        let place = Place::new(name);
        mini::bare().write(&place.golden());
        let stub = Arc::new(Stub::new(mini::good(), mini::sense()).faults(faults));
        let ended = live(&place.world(stub.clone()), &stub).await;
        assert_eq!(ended.end, End::Passed, "{name}: {}", said(&ended));
        let again = replay(&place.world(Arc::new(Nobody::default()))).await;
        (ended, again)
    };
    let cut = |ended: &Ended| -> Vec<String> {
        let own = ended.report.iter();
        own.filter(|line| line.starts_with("cut short"))
            .cloned()
            .collect()
    };
    let faults = Faults {
        short: vec![0],
        ..Faults::default()
    };
    let (ended, again) = of("t43-dream", faults).await;
    assert_eq!(cut(&ended), ["cut short 1 (dream, reading chat c01: 1)"]);
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    assert_eq!(cut(&again), cut(&ended));

    // The judge's calls aren't recorded, so a line about them would make every replay of this run fail.
    let faults = Faults {
        judge_short: vec![CONTROL.len()],
        ..Faults::default()
    };
    let (ended, again) = of("t43-judge", faults).await;
    let none: [String; 0] = [];
    assert_eq!(cut(&ended), none, "the judge's answers are counted");
    assert_eq!(again.end, End::Passed, "{}", said(&again));
}
