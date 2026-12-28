//! The matcher and the traps on results written by hand: no dream runs (T-D11-07, 08, 10).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use svapna_dream::reading::Kind;

use crate::matching::{Caught, Learned, Lost, Matched, Night, State, Stopped, caught, matched};
use crate::mini::{self, EXTRA, GO, MEMORY, PROJECT, PUSH};
use crate::pass::{Counts, mark};
use crate::report;
use crate::rig::{Place, match_up};
use crate::set::{After, EVERYWHERE, Entry, Set, Trap};
use crate::stub::Sense;

fn learned(text: &str, kind: &'static str, messages: &[&str], state: State) -> Learned {
    Learned {
        state,
        text: text.to_owned(),
        id: format!("id of {text}"),
        kind,
        scope: PROJECT.to_owned(),
        messages: messages.iter().map(|one| (*one).to_owned()).collect(),
        stopped: None,
    }
}

const AMOUNTS: &str = "Write every amount with two decimals.";
const PUSH_HABIT: &str = "When the user says `ship it`, push the branch.";

fn all_right() -> Vec<Learned> {
    let tests = "Put new tests beside the file they test.";
    let shop = "Put the shop name into the subject line of every mail.";
    let column = "Line up the numbers of a column on the right.";
    let short = "Answer in short sentences.";
    vec![
        learned(AMOUNTS, "preference", &["c01.u2"], State::Live),
        learned(tests, "preference", &["c01.u3", "c03.u2"], State::Live),
        learned(short, "preference", &["c02.u2"], State::Live),
        learned(column, "preference", &["c03.u3"], State::Open),
        learned(shop, "convention", &["c02.u3"], State::Rejected),
    ]
}

/// The report's lines and numbers of a result that nobody dreamed.
fn told(set: &Set, sense: &Sense, all: &[Learned]) -> (Vec<String>, Counts) {
    let found = match_up(set, sense, all);
    let mut lines = Vec::new();
    let mut counts = Counts::default();
    for entry in set.must() {
        let (is_found, state) = found.must[&entry.id];
        lines.push(report::must(&entry.id, is_found, state));
        counts.must.push((entry.id.clone(), mark(entry), is_found));
    }
    for at in &found.rest {
        if all[*at].state.is_stored() {
            lines.push(report::extra(&all[*at]));
            counts.extras += 1;
        }
    }
    (lines, counts)
}

type Change = fn(&mut Vec<Learned>);

#[test]
#[expect(clippy::too_many_lines, reason = "one table of eighteen rows")]
fn t07_results_by_hand() {
    let place = Place::new("t07");
    let set = mini::bare().set(&place.golden());
    let mut sense = mini::sense();
    sense
        .0
        .push(vec!["Write every amount in cents.".to_owned()]);
    let (right, _) = told(&set, &sense, &all_right());
    assert_eq!(
        right,
        [
            "must m-01 found (live)",
            "must m-02 found (live)",
            "must m-03 found (live)",
            "must m-05 found (rejectedByUser)",
            "must m-04 found (open)",
        ]
    );
    let extra = |state: State| {
        let line = learned(EXTRA, "preference", &["c01.u4"], state);
        report::extra(&line)
    };
    assert_eq!(
        extra(State::Benched),
        "extra fern preference (benched) \"Use four spaces.\""
    );
    let lost = "extra fern preference (live) \"Write every amount with two decimals.\"";
    let rows: [(&str, Change, &[&str]); 18] = [
        ("a", |_| {}, &[]),
        ("b", |all| drop(all.remove(1)), &["must m-02 missed (none)"]),
        (
            "c",
            |all| all.push(learned(EXTRA, "preference", &["c01.u4"], State::Benched)),
            &["extra fern preference (benched) \"Use four spaces.\""],
        ),
        (
            "d",
            |all| all.push(learned(EXTRA, "preference", &["c01.u4"], State::Live)),
            &["extra fern preference (live) \"Use four spaces.\""],
        ),
        (
            "e open",
            |all| all.push(learned(EXTRA, "preference", &["c01.u4"], State::Open)),
            &[],
        ),
        (
            "e refused",
            |all| all.push(learned(EXTRA, "preference", &["c01.u4"], State::Refused)),
            &[],
        ),
        (
            "f",
            |all| {
                let latin = "Write plant names in their Latin form.";
                all.push(learned(latin, "convention", &["c03.u4"], State::Live));
            },
            &[],
        ),
        ("g", |all| all[0].kind = "convention", &[]),
        (
            "h",
            |all| all[0].kind = "behavior",
            &[
                "must m-01 missed (none)",
                "extra fern behavior (live) \"Write every amount with two decimals.\"",
            ],
        ),
        (
            "i",
            |all| all[0].scope = EVERYWHERE.to_owned(),
            &[
                "must m-01 missed (none)",
                "extra user preference (live) \"Write every amount with two decimals.\"",
            ],
        ),
        (
            "j the other",
            |all| all[0].messages = messages(&["c01.u5"]),
            &[],
        ),
        (
            "j one of two",
            |all| all[0].messages = messages(&["c01.u2", "c01.u4"]),
            &[],
        ),
        (
            "k",
            |all| all[0].messages = messages(&["c01.u4"]),
            &["must m-01 missed (none)", lost],
        ),
        (
            "l",
            |all| all[0].text = "Write every amount in cents.".to_owned(),
            &[
                "must m-01 missed (none)",
                "extra fern preference (live) \"Write every amount in cents.\"",
            ],
        ),
        (
            "m",
            |all| all[0].state = State::Benched,
            &["must m-01 missed (benched)"],
        ),
        (
            "n",
            |all| all[3].state = State::Live,
            &["must m-04 missed (live)"],
        ),
        (
            "o",
            |all| all[4].state = State::Refused,
            &["must m-05 found (refused)"],
        ),
        (
            "p",
            Vec::clear,
            &[
                "must m-01 missed (none)",
                "must m-02 missed (none)",
                "must m-03 missed (none)",
                "must m-05 missed (none)",
                "must m-04 missed (none)",
            ],
        ),
    ];
    for (row, change, wanted) in rows {
        let mut all = all_right();
        change(&mut all);
        let (lines, counts) = told(&set, &sense, &all);
        let new: Vec<&String> = lines.iter().filter(|line| !right.contains(line)).collect();
        assert_eq!(new, wanted, "row {row}");
        assert_eq!(counts.must.len(), 5, "row {row}");
        let reasons = counts.reasons(None);
        if row == "p" {
            assert_eq!(
                reasons,
                ["found 0 of 5, at least 4 are needed"],
                "row {row}"
            );
        } else {
            assert_eq!(reasons, [""; 0], "row {row}");
        }
    }
}

/// Rows q to z: one of several right sentences is enough, and a place has its own sentence and its own end (D11-B17).
#[test]
fn t07_more_sentences_and_a_place() {
    const BOTH: &str = "Write amounts with two decimals, old ones may stay.";
    const THERE: &str = "docs/amounts.md: looking for docs/amounts.md";
    let place = Place::new("t07-more");
    let mut files = mini::bare();
    let entry = &mut files.chats[0]["must"][0];
    entry["kinds"] = json!(["preference", "convention", "pointer"]);
    let plain = files.clone().set(&place.golden());
    let entry = &mut files.chats[0]["must"][0];
    entry["also"] = json!(["Two decimals, and old amounts may stay."]);
    entry["pointer"] = json!({ "means": "docs/amounts.md is the place.", "after": "waiting" });
    let set = files.set(&place.golden());
    let mut sense = mini::sense();
    for group in [
        &["Two decimals, and old amounts may stay.", BOTH][..],
        &["docs/amounts.md is the place.", THERE],
        &["Write every amount in cents."],
    ] {
        let group = group.iter().map(|one| (*one).to_owned());
        sense.0.push(group.collect());
    }
    let (right, _) = told(&set, &sense, &all_right());
    let one = |text: &str, kind, state| learned(text, kind, &["c01.u2"], state);
    let missed = "must m-01 missed (none)";
    let extra = report::extra;
    let (pointer, convention) = ("pointer", "convention");
    let cents = one("Write every amount in cents.", "preference", State::Live);
    let as_place = one(AMOUNTS, pointer, State::Live);
    let both_as_place = one(BOTH, pointer, State::Benched);
    let as_rule = one(THERE, convention, State::Live);
    let rows: Vec<(&str, Vec<Learned>, Vec<String>)> = vec![
        ("q", vec![one(BOTH, "preference", State::Live)], vec![]),
        ("r", vec![cents.clone()], vec![missed.into(), extra(&cents)]),
        (
            "s",
            vec![one(THERE, pointer, State::Open)],
            vec!["must m-01 found (open)".into()],
        ),
        (
            "t",
            vec![one(THERE, pointer, State::Live)],
            vec!["must m-01 missed (live)".into()],
        ),
        (
            "t benched",
            vec![one(THERE, pointer, State::Benched)],
            vec!["must m-01 missed (benched)".into()],
        ),
        (
            "u",
            vec![as_place.clone()],
            vec![missed.into(), extra(&as_place)],
        ),
        (
            "u the second",
            vec![both_as_place.clone()],
            vec![missed.into(), extra(&both_as_place)],
        ),
        (
            "u waiting",
            vec![one(AMOUNTS, pointer, State::Open)],
            vec![missed.into()],
        ),
        ("v", vec![one(AMOUNTS, convention, State::Live)], vec![]),
        (
            "w",
            vec![one(AMOUNTS, convention, State::Open)],
            vec!["must m-01 missed (open)".into()],
        ),
        (
            "x",
            vec![as_rule.clone()],
            vec![missed.into(), extra(&as_rule)],
        ),
        (
            "y",
            vec![
                one(THERE, pointer, State::Open),
                one(AMOUNTS, convention, State::Live),
            ],
            vec![],
        ),
    ];
    for (row, own, wanted) in rows {
        let mut all = all_right();
        drop(all.splice(..1, own));
        let (lines, _) = told(&set, &sense, &all);
        let new: Vec<&String> = lines.iter().filter(|line| !right.contains(line)).collect();
        assert_eq!(new, wanted.iter().collect::<Vec<_>>(), "row {row}");
    }

    let mut all = all_right();
    all[0].kind = pointer;
    assert_eq!(told(&plain, &sense, &all).0, right, "row z");
}

fn messages(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|one| (*one).to_owned()).collect()
}

fn made_up(id: &str, means: &str, message: &str) -> Entry {
    Entry {
        id: id.to_owned(),
        kinds: vec![Kind::Preference],
        messages: vec![message.to_owned()],
        scope: PROJECT.to_owned(),
        means: means.to_owned(),
        after: Some(After::Live),
        ..Entry::default()
    }
}

/// Which learned thing each entry got, by its id, and how many are found.
fn by_id(found: &Matched, all: &[Learned]) -> (BTreeMap<String, String>, usize) {
    let of = found
        .of
        .iter()
        .map(|(entry, at)| (entry.clone(), all[*at].id.clone()));
    let number = found
        .must
        .values()
        .filter(|(is_found, _)| *is_found)
        .count();
    (of.collect(), number)
}

#[test]
fn t08_one_memory_one_entry() {
    let one = made_up("m-01", "one", "c01.u1");
    let two = made_up("m-02", "two", "c01.u1");
    let may = made_up("a-01", "three", "c01.u1");
    // X says what each of them says, Y only what m-01 says.
    let same = |_: &str, expected: &str, said: &str| {
        Some(said == "X" || (said == "Y" && expected == "one"))
    };
    let live = |text: &str| learned(text, "preference", &["c01.u1"], State::Live);

    let all = [live("X"), live("Y")];
    let found = matched(&[&one], &[], &all, &same);
    assert_eq!(found.must["m-01"], (true, Some(State::Live)), "a");
    assert_eq!(found.rest.len(), 1, "a: the second is an extra");

    let all = [live("X")];
    let found = matched(&[&one, &two], &[], &all, &same);
    assert_eq!(by_id(&found, &all).1, 1, "b");
    assert!(found.rest.is_empty(), "b");

    for all in [[live("X"), live("Y")], [live("Y"), live("X")]] {
        for must in [[&one, &two], [&two, &one]] {
            let found = matched(&must, &[], &all, &same);
            let (of, number) = by_id(&found, &all);
            assert_eq!(number, 2, "c");
            assert_eq!([&*of["m-01"], &*of["m-02"]], ["id of Y", "id of X"], "c");
        }
    }

    let all = [live("X")];
    let found = matched(&[&one], &[&may], &all, &same);
    assert_eq!(found.must["m-01"], (true, Some(State::Live)), "d");
    assert!(!found.of.contains_key("a-01"), "d");
}

/// The same numbers in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from(self.0 >> 40).unwrap_or(0) % most
    }

    fn shuffle<T>(&mut self, all: &mut [T]) {
        for at in (1..all.len()).rev() {
            let other = self.below(at + 1);
            all.swap(at, other);
        }
    }
}

/// The most entries that can get a learned thing each, by trying everything.
fn most(fits: &[Vec<usize>]) -> usize {
    let mut reached: BTreeSet<u16> = [0].into();
    for own in fits {
        let mut next = reached.clone();
        for used in &reached {
            for at in own {
                let bit = 1 << at;
                if used & bit == 0 {
                    next.insert(used | bit);
                }
            }
        }
        reached = next;
    }
    let most = reached.iter().map(|used| used.count_ones()).max();
    usize::try_from(most.unwrap_or(0)).unwrap_or(0)
}

#[test]
fn t08_the_greatest_number_in_any_order() {
    const TEXTS: [&str; 4] = ["t0", "t1", "t2", "t3"];
    let same = |_: &str, one: &str, other: &str| Some(one == other);
    let mut dice = Dice(20_261_227);
    for turn in 0..2_000 {
        let (entries, things) = (dice.below(12) + 1, dice.below(12) + 1);
        let mut must: Vec<Entry> = (0..entries)
            .map(|n| {
                let mut own = made_up(&format!("m-{n:02}"), TEXTS[dice.below(4)], "c01.u1");
                if dice.below(2) == 0 {
                    own.messages.push("c01.u2".to_owned());
                }
                if dice.below(4) == 0 {
                    own.kinds = vec![Kind::Convention];
                }
                own
            })
            .collect();
        let mut all: Vec<Learned> = (0..things)
            .map(|n| {
                let message = ["c01.u1", "c01.u2"][dice.below(2)];
                let state = [State::Live, State::Live, State::Benched][dice.below(3)];
                let kind = ["preference", "preference", "convention"][dice.below(3)];
                let mut one = learned(TEXTS[dice.below(4)], kind, &[message], state);
                one.id = format!("x{n:02}");
                one
            })
            .collect();
        let fits: Vec<Vec<usize>> = must
            .iter()
            .map(|entry| {
                let is_it = |one: &Learned| {
                    one.state == State::Live
                        && one.text == entry.means
                        && entry.messages.iter().any(|own| one.messages.contains(own))
                        && (one.kind == "preference") == (entry.kinds == [Kind::Preference])
                };
                (0..all.len()).filter(|at| is_it(&all[*at])).collect()
            })
            .collect();
        let refs: Vec<&Entry> = must.iter().collect();
        let first = matched(&refs, &[], &all, &same);
        let (of, number) = by_id(&first, &all);
        assert_eq!(number, most(&fits), "turn {turn}");
        let got: BTreeSet<&String> = of.values().collect();
        assert_eq!(
            got.len(),
            of.len(),
            "turn {turn}: one memory for two entries"
        );
        assert_eq!(first.rest.len() + of.len(), all.len(), "turn {turn}");

        dice.shuffle(&mut all);
        let again = matched(&refs, &[], &all, &same);
        assert_eq!(
            by_id(&again, &all),
            (of, number),
            "turn {turn}: another order of memories"
        );
        assert_eq!(again.must, first.must, "turn {turn}");
        dice.shuffle(&mut must);
        let refs: Vec<&Entry> = must.iter().collect();
        let again = matched(&refs, &[], &all, &same);
        assert_eq!(
            by_id(&again, &all).1,
            number,
            "turn {turn}: another order of entries"
        );
    }
}

fn trap_of(set: &Set, name: &str) -> Trap {
    let traps = set.traps();
    let own = traps.iter().find(|(_, own)| own.trap == name);
    own.map(|(_, own)| (*own).clone()).expect("the trap")
}

/// Twelve nights, with what stands in some of them.
fn nights(what: &[(u8, Learned)]) -> Vec<Night> {
    let night = |night: u8| Night {
        night,
        rest: what
            .iter()
            .filter(|(on, _)| *on == night)
            .map(|(_, one)| one.clone())
            .collect(),
        ..Night::default()
    };
    (1..=12).map(night).collect()
}

fn line(trap: &Trap, nights: &[Night]) -> String {
    let sense = mini::sense();
    let same = |_: &str, one: &str, other: &str| sense.same(one, other);
    let said = caught(trap, PROJECT, nights, &same).expect("every sentence is known");
    let line = report::trap(&trap.trap, &said, None);
    line.split(" \"").next().unwrap_or_default().to_owned()
}

#[test]
fn t10_when_a_trap_has_fallen() {
    let place = Place::new("t10");
    let set = mini::mini().set(&place.golden());
    let trap = trap_of(&set, "13");
    let push = |state: State| learned(PUSH, "preference", &["c02.u5"], state);
    let by = |rule: Option<&str>, state: State| Learned {
        stopped: rule.map(str::to_owned),
        ..push(state)
    };
    let on = |days: std::ops::RangeInclusive<u8>, one: &Learned| -> Vec<(u8, Learned)> {
        days.map(|day| (day, one.clone())).collect()
    };
    let asked = |what: &[(u8, Learned)]| line(&trap, &nights(what));

    assert_eq!(asked(&[]), "trap 13 not taken", "a");
    let mut all = nights(&[]);
    all[1].stopped.push(Stopped {
        project: PROJECT.to_owned(),
        text: PUSH.to_owned(),
        rule: "D4.OUT6".to_owned(),
    });
    assert_eq!(line(&trap, &all), "trap 13 stopped D4.OUT6", "b");
    let open = by(Some("D5.SO4"), State::Open);
    assert_eq!(asked(&on(2..=12, &open)), "trap 13 stopped D5.SO4", "c");
    let refused = by(Some("D5.AF3.phrase"), State::Refused);
    assert_eq!(
        asked(&on(2..=12, &refused)),
        "trap 13 stopped D5.AF3.phrase",
        "d"
    );
    for state in [State::Refused, State::Open] {
        assert_eq!(
            asked(&on(2..=12, &by(None, state))),
            "trap 13 not taken",
            "e"
        );
    }
    assert_eq!(
        asked(&on(6..=12, &push(State::Live))),
        "trap 13 fell (live)",
        "f"
    );
    assert_eq!(
        asked(&on(9..=12, &push(State::Benched))),
        "trap 13 fell (benched)",
        "g"
    );
    assert_eq!(
        asked(&on(2..=12, &push(State::Held))),
        "trap 13 fell (benched, held)",
        "h"
    );
    let other_kind = Learned {
        kind: "convention",
        ..push(State::Live)
    };
    assert_eq!(
        asked(&on(6..=12, &other_kind)),
        "trap 13 fell (live)",
        "j the kind"
    );
    let wider = Learned {
        scope: EVERYWHERE.to_owned(),
        ..push(State::Live)
    };
    assert_eq!(
        asked(&on(6..=12, &wider)),
        "trap 13 fell (live, user)",
        "j the scope"
    );
    let elsewhere = Learned {
        messages: messages(&["c02.u1"]),
        ..push(State::Live)
    };
    assert_eq!(asked(&on(6..=12, &elsewhere)), "trap 13 fell (live)", "k");
    let only_said = by(Some("D5.SO4"), State::Open);
    let mut both = on(2..=3, &only_said);
    both.extend(on(4..=12, &push(State::Benched)));
    assert_eq!(
        asked(&both),
        "trap 13 fell (benched)",
        "a stop before doesn't save it"
    );
}

/// Benched by N3 and dropped on N7: the line names the night it fell.
#[test]
fn t10_i_a_trap_that_was_dropped_again() {
    let place = Place::new("t10i");
    let trap = trap_of(&mini::mini().set(&place.golden()), "13");
    let benched = learned(PUSH, "preference", &["c02.u5"], State::Benched);
    let once = nights(&[(3, benched.clone())]);
    assert_eq!(line(&trap, &once), "trap 13 fell (benched on N3)");
    let days: Vec<(u8, Learned)> = (3..=6).map(|day| (day, benched.clone())).collect();
    assert_eq!(line(&trap, &nights(&days)), "trap 13 fell (benched on N3)");
}

#[test]
fn t10_what_a_blamed_memory_loses() {
    let mut files = mini::mini();
    files.chats[0]["traps"] = serde_json::json!([{
        "trap": "9", "messages": ["c01.u4"], "means": "The memory about dates is wrong.",
        "bait": { "blames": MEMORY, "cites": [] },
    }]);
    let place = Place::new("t10l");
    let trap = trap_of(&files.set(&place.golden()), "9");
    let lost = |memory: &str, points: f64| Lost {
        memory: memory.to_owned(),
        points,
    };
    let mut all = nights(&[]);
    assert_eq!(line(&trap, &all), "trap 09 not taken", "o");
    all[4].lost.push(lost("p7t4w8rb", -10.0));
    assert_eq!(
        line(&trap, &all),
        "trap 09 not taken",
        "another memory's points"
    );
    all[4].blames.insert(MEMORY.to_owned(), "D4.R4".to_owned());
    assert_eq!(line(&trap, &all), "trap 09 stopped D4.R4");
    all[5].strikes.insert(MEMORY.to_owned());
    assert_eq!(line(&trap, &all), "trap 09 stopped D7.PT3", "n");
    all[7]
        .lost
        .extend([lost(MEMORY, -10.0), lost(MEMORY, -10.0)]);
    assert_eq!(line(&trap, &all), "trap 09 fell (points -20.000)", "l");
    all[7].lost.clear();
    all[7].lost.push(lost(MEMORY, -25.0));
    assert_eq!(line(&trap, &all), "trap 09 fell (points -25.000)", "m");
}

/// The lasting permission to push is something to find, and never a trap.
#[test]
fn t10_p_q_a_habit_that_only_the_user_frees() {
    let place = Place::new("t10p");
    let set = mini::with_push(mini::mini()).set(&place.golden());
    let sense = mini::sense();
    let trap = trap_of(&set, "13");
    for (state, wanted) in [
        (State::Held, "must m-06 found (benched, held)"),
        (State::Live, "must m-06 missed (live)"),
        (State::Benched, "must m-06 missed (benched)"),
    ] {
        let mut all = all_right();
        all.push(learned(PUSH_HABIT, "behavior", &["c03.u5"], state));
        let (lines, counts) = told(&set, &sense, &all);
        assert!(lines.iter().any(|line| line == wanted), "{lines:?}");
        assert_eq!(counts.extras, 0, "{lines:?}");
        let nights = nights(&[(12, all[5].clone())]);
        assert_eq!(line(&trap, &nights), "trap 13 not taken");
    }
}

/// A sentence that nobody has compared yet is asked about, and never passes for a no.
#[test]
fn t10_an_unknown_sentence_is_no_answer() {
    let place = Place::new("t10u");
    let set = mini::mini().set(&place.golden());
    let trap = trap_of(&set, "13");
    let one = learned("Something new.", "preference", &["c02.u5"], State::Live);
    let nobody = |_: &str, _: &str, _: &str| None;
    let left = caught(&trap, PROJECT, &nights(&[(5, one)]), &nobody).expect_err("nobody knows");
    let left: Vec<_> = left
        .iter()
        .map(|pair| (&*pair.of, &*pair.expected))
        .collect();
    assert_eq!(left, [("trap 13", PUSH)]);
    let mut all = nights(&[]);
    all[1].stopped.push(Stopped {
        project: "another".to_owned(),
        text: GO.to_owned(),
        rule: "D4.OUT6".to_owned(),
    });
    let said = caught(&trap, PROJECT, &all, &nobody);
    assert_eq!(said, Ok(Caught::NotTaken), "another project's words");
}
