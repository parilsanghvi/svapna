//! The checker refuses a part of the night (T-D3-40, 41), and two memories with one title.

use std::sync::atomic::{AtomicUsize, Ordering};

use svapna_dream::{NightEnd, OpKind};
use svapna_memory::{Action, Change as Edit, RedactionValues};

use crate::build::{Files, short};
use crate::h::log_lines;
use crate::lab::*;
use crate::rig::{Place, at, files_at, line};
use crate::user::{Hand, Row, edit, night_of_the_rows, row_of};

/// A value no memory may hold.
pub const VALUE: &str = "hunter2-hunter2-hunter2";

pub fn known_values() -> RedactionValues {
    RedactionValues::new(vec![("KEY".to_owned(), VALUE.to_owned())])
}

fn scripted(places: &[&str]) -> Vec<(&'static str, String)> {
    places.iter().map(|place| ("scripted", at(place))).collect()
}

/// NIGHT-D whose new text on the bench holds [`VALUE`].
pub fn with_a_secret() -> Night {
    let mut night = night_of_the_rows();
    let mut new = convention("A new convention");
    new.body = format!("The key is {VALUE}.\n");
    let decision = night.mem.decide(bench("PA/pc000005", new));
    let is_new = |d: &&mut svapna_dream::Decision| d.op.key() == decision.op.key();
    *night.list.iter_mut().find(is_new).expect("the bench file") = decision.clone();
    night
}

/// Fails if git has a file of a refused round that isn't in the end's tree.
#[track_caller]
fn assert_no_refused_object(what: &str, place: &Place) {
    let built = place.program.built();
    let (last, rounds) = built.split_last().expect("a build");
    let objects = place.objects();
    for edit in rounds.iter().flat_map(|round| &round.files) {
        let Edit::Put { path, bytes } = edit else {
            continue;
        };
        if !last.files.contains(edit) {
            let id = crate::own::object_id("blob", bytes).to_string();
            assert!(!objects.contains(&id), "{what}: {}", short(path.as_str()));
        }
    }
}

const D7: [&str; 3] = ["score:pc000002:", "strike:ph000001:", "score:pc000006:"];

#[track_caller]
fn assert_d7(what: &str, out: &Out) {
    for key in D7 {
        assert!(out.has_key(key), "{what}: {key}");
    }
}

/// Runs this night, whose first checks go wrong in this way.
#[track_caller]
fn round(
    what: &str,
    night: Night,
    rounds: Vec<Vec<(&'static str, String)>>,
    builds: usize,
) -> (Place, Out) {
    let place = Place::begun("refused", night);
    place.refuse(rounds);
    let out = place.applies(what);
    assert_eq!(place.program.built().len(), builds, "{what}: attempts");
    assert_no_refused_object(what, &place);
    (place, out)
}

#[test]
fn t40_a_secret_in_one_text() {
    let mut night = with_a_secret();
    night.values = known_values();
    night
        .list
        .push(night.mem.decide(learn("PA/pc000007", [typed(4)])));
    night
        .list
        .push(night.mem.decide(learn("user/vb000001", [typed(5)])));
    let (place, out) = round("a secret", night, Vec::new(), 2);
    assert_d7("a secret", &out);
    assert_eq!(out.waits(), ["Bench pc000005 secret"]);
    assert_eq!(out.applied().len(), 9);
    assert!(!out.has_key("approved:pc000005") && !out.has_key("bench:pc000005"));
    let refused = &place.program.built()[0];
    let is_new = |edit: &&Edit| short(edit.path().as_str()) == "PA/bench/pc000005";
    let Some(Edit::Put { bytes, .. }) = refused.files.iter().find(is_new) else {
        panic!("the first round had it");
    };
    assert!(!place.has_blob(bytes));
}

/// MEM-D with one more memory on PA's bench for each of these, with this title.
fn also_benched(ids: &[(&str, &str)]) -> Mem {
    Mem::d().with(|mem| {
        for (id, title) in ids {
            mem.benched(&format!("PA/{id}"), convention(title));
        }
    })
}

#[test]
fn t40_two_with_one_title() {
    let title = Mem::d().files.node("PA/bench/pc000004").title;
    let mem = also_benched(&[("pc000008", &title)]);
    let mut night = mem.night([promote("PA/pc000004"), promote("PA/pc000008")]);
    night.events = night_of_the_rows().events;
    let (place, out) = round("one title", night, Vec::new(), 2);
    assert_eq!(out.applied(), ["Promote pc000008"]);
    assert_eq!(out.waits(), ["Promote pc000004 duplicateTitle"]);
    assert_d7("one title", &out);
    assert!(out.mem.has("PA/pc000008", "nodes") && out.mem.has("PA/pc000004", "bench"));

    let mut place = place;
    place.next(|mem| mem.night_of(mem.kept()));
    let out = place.applies("the night after");
    assert_eq!(out.waits(), ["Promote pc000004 duplicateTitle"]);
    assert_eq!(place.home.lab.live(), place.base, "no commit for it");
}

/// The same title in two scopes is fine; both land, each in a file of its own, also when the night is worked out again.
#[test]
fn one_title_in_two_scopes() {
    for stale in [false, true] {
        let what = format!("two scopes, worked out again: {stale}");
        let mem = Mem::d().with(|mem| {
            mem.benched("PA/pc000008", convention("The same title"));
            let habit = of_kind("The same title", svapna_memory::Kind::Behavior);
            mem.benched("user/vb000008", habit);
        });
        let ops = [promote("PA/pc000008"), promote("user/vb000008")];
        let place = Place::begun("two-scopes", mem.night(ops));
        if stale {
            let (hand, times) = (place.hand(), AtomicUsize::new(0));
            place.w().seam.on("built", move || {
                if times.fetch_add(1, Ordering::SeqCst) < 2 {
                    hand.does(Action::Edit, |t| {
                        t.edit("PB/nodes/bc000001", |node| node.body.push_str("More.\n"));
                    });
                }
            });
        }
        let out = place.applies(&what);
        assert_eq!(
            out.applied(),
            ["Promote pc000008", "Promote vb000008"],
            "{what}"
        );
        for at in ["PA/nodes/pc000008", "user/nodes/vb000008"] {
            assert_eq!(out.mem.files.node(at).title, "The same title", "{what}");
        }
        let builds = if stale { 3 } else { 1 };
        assert_eq!(place.program.built().len(), builds, "{what}");
    }
}

/// NIGHT-D with two more conventions that go under the same index.
fn three_under_one() -> Night {
    let mem = also_benched(&[("pc000008", "Eight"), ("pc000009", "Nine")]);
    let mut night = mem.night(["PA/pc000004", "PA/pc000008", "PA/pc000009"].map(promote));
    night.list.push(mem.decide(fade("PA/pc000003")));
    night.events = night_of_the_rows().events;
    night
}

#[test]
fn t40_one_file_and_the_index_it_goes_to() {
    let rounds = vec![scripted(&["PA/nodes/pc000004"])];
    let (_, out) = round("the file", three_under_one(), rounds, 2);
    assert_eq!(out.waits(), ["Promote pc000004 scripted"]);
    assert_eq!(out.applied().len(), 3);
    assert_d7("the file", &out);

    let rounds = vec![scripted(&["PA/nodes/pxc00001"])];
    let (_, out) = round("the index", three_under_one(), rounds, 2);
    assert_eq!(out.applied(), ["Delete pc000003"]);
    let waits = ["pc000004", "pc000008", "pc000009"].map(|id| format!("Promote {id} scripted"));
    assert_eq!(out.waits(), waits);
    assert_d7("the index", &out);
}

/// No commit of memory, and everything else of the night.
#[track_caller]
fn without_memory(what: &str, place: &Place, out: &Out) {
    assert_eq!(place.home.lab.live(), place.base, "{what}");
    assert_eq!(out.applied(), Vec::<String>::new(), "{what}");
    assert_eq!(
        out.waits().len(),
        place.night.list.len(),
        "{what}: all of it waits"
    );
    assert!(
        out.told().contains(&"withoutMemory".to_owned()),
        "{what}: {:?}",
        out.told()
    );
    let note = &place.home.run_files(place.id())["note.json"];
    assert!(note.contains("WithoutMemory"), "{what}: {note}");
    assert_eq!(out.keys().len(), 3, "{what}: {:?}", out.keys());
    assert_d7(what, out);
}

#[test]
fn t40_a_file_nothing_touched() {
    let rounds = vec![scripted(&["PB/root"])];
    let (place, out) = round("PB's root", night_of_the_rows(), rounds, 2);
    without_memory("PB's root", &place, &out);

    let rounds = vec![scripted(&["PA/nodes/pc000004", "PB/root"])];
    let (place, out) = round("with another", night_of_the_rows(), rounds, 2);
    without_memory("with another", &place, &out);
}

/// One operation of NIGHT-D for each round.
const ONE_EACH: [&str; 6] = [
    "PA/bench/pc000005",
    "PA/nodes/pc000004",
    "PA/nodes/ph000003",
    "user/nodes/vb000002",
    "PA/tombstones/pc000003",
    "PA/bench/ph000001",
];

fn one_each(rounds: usize) -> Vec<Vec<(&'static str, String)>> {
    ONE_EACH[..rounds]
        .iter()
        .map(|at| scripted(&[at]))
        .collect()
}

#[test]
fn t40_five_rounds() {
    let (_, out) = round("five", night_of_the_rows(), one_each(5), 6);
    let left = [
        "AddEvidence pc000002",
        "BenchStale ph000001",
        "Demote pp000001",
    ];
    let mut applied = out.applied();
    applied.sort();
    assert_eq!(applied, left);
    assert_eq!(out.waits().len(), 5);
    assert_d7("five", &out);
}

#[test]
fn t40_six_rounds() {
    let (place, out) = round("six", night_of_the_rows(), one_each(6), 7);
    without_memory("six", &place, &out);
}

#[test]
fn t40_more_problems_than_are_told() {
    let mut problems = Vec::new();
    for n in 0..100 {
        problems.extend(scripted(&[ONE_EACH[n % 3]]));
    }
    problems.push(("moreProblems", String::new()));
    let (_, out) = round("many", night_of_the_rows(), vec![problems], 2);
    let waits = ["Bench pc000005", "Promote pc000004", "Unbench ph000003"];
    assert_eq!(out.waits(), waits.map(|op| format!("{op} scripted")));
    assert_eq!(out.applied().len(), 5);
}

#[test]
fn t40_only_more_problems() {
    let problems = vec![("moreProblems", String::new())];
    let (place, out) = round("only that", night_of_the_rows(), vec![problems], 2);
    without_memory("only that", &place, &out);
}

#[test]
fn t40_a_refused_delete_keeps_its_child() {
    let rounds = vec![scripted(&["PA/tombstones/pc000003"])];
    let (_, out) = round("the delete", night_of_the_rows(), rounds, 2);
    assert_eq!(out.waits(), ["Delete pc000003 scripted"]);
    assert_eq!(out.mem.opens("PA/pc000003"), ["pc000006"]);
    assert_eq!(out.mem.opens("PA/pc000002"), ["pc000003", "pc000007"]);
    let at = "PA/nodes/pc000003";
    assert_eq!(out.mem.text(at), Mem::d().text(at));
}

/// The user writes at every other attempt and the checker refuses at the ones between: neither count starts again.
#[test]
fn t40_the_user_and_the_checker_in_turn() {
    let place = Place::begun("in-turn", night_of_the_rows());
    let mut rounds = Vec::new();
    for problem in one_each(5) {
        rounds.extend([Vec::new(), problem]);
    }
    place.refuse(rounds);
    let (hand, attempts) = (place.hand(), AtomicUsize::new(0));
    place.w().seam.on("built", move || {
        let n = attempts.fetch_add(1, Ordering::SeqCst);
        if n < 10 && n % 2 == 0 {
            hand.does(Action::Edit, |t| {
                t.edit("PB/nodes/bc000001", |node| {
                    node.body = format!("Edit {n}.\n");
                });
            });
        }
    });
    let out = place.applies("in turn");
    assert_eq!(place.program.built().len(), 11);
    assert_eq!(out.waits().len(), 5);
    assert_eq!(out.applied().len(), 3);
    assert_eq!(
        line(&place.home.lab).len(),
        7,
        "the start, five edits and the night"
    );
    assert_eq!(place.program.asked().len(), 1);
}

/// The user edits one memory while the checker refuses another, and each is left as it should be.
#[test]
fn an_edit_and_a_refusal_at_once() {
    let place = Place::begun("at-once", night_of_the_rows());
    place.refuse(vec![scripted(&["PA/bench/pc000005"])]);
    let (hand, attempts): (Hand, _) = (place.hand(), AtomicUsize::new(0));
    let row: &'static Row = row_of("b");
    place.w().seam.on("built", move || {
        if attempts.fetch_add(1, Ordering::SeqCst) == 1 {
            hand.all(row.acts);
        }
    });
    let out = place.applies("at once");
    assert_eq!(place.program.built().len(), 3);
    let waits = ["Bench pc000005 scripted", "Delete pc000003 changed"];
    assert_eq!(out.waits(), waits);
    assert_eq!(out.applied().len(), 6);
    let mine = Mem::d()
        .files
        .with(|t: &mut Files| edit(t, "PA/nodes/pc000003"));
    let at = "PA/nodes/pc000003";
    assert_eq!(out.mem.files.node(at).title, mine.node(at).title);
    assert!(out.mem.files.node(at).protected);
}

fn refusals(mem: &Mem, id: &str) -> Vec<u8> {
    let kept = mem.kept().into_iter();
    let own = kept.filter(|d| d.op.subject().1.as_str() == id);
    own.map(|decision| decision.refusals).collect()
}

#[test]
fn t41_refused_three_nights() {
    let mut place = Place::begun("three-nights", Mem::d().night([promote("PA/pc000004")]));
    for night in 1..=3 {
        let what = format!("night {night}");
        place.refuse(vec![scripted(&["PA/nodes/pc000004"])]);
        let out = place.applies(&what);
        let told = out.told().contains(&"refusedThrice pc000004".to_owned());
        assert_eq!(told, night == 3, "{what}: {:?}", out.told());
        if night < 3 {
            assert_eq!(out.waits(), ["Promote pc000004 scripted"], "{what}");
            assert_eq!(refusals(&out.mem, "pc000004"), [night], "{what}");
            place.restart();
            place.home.fc.forward(std::time::Duration::from_hours(24));
            place.next(|mem| mem.night_of(mem.kept()));
        }
    }
    place.refuse_nothing();
    let mut left = place.mem();
    if left.has("PA/pc000004", "bench") {
        place.restart();
        place.next(|mem| mem.night_of(mem.kept()));
        left = place.applies("the night after").mem;
    }
    assert!(!left.has("PA/pc000004", "bench") && !left.has("PA/pc000004", "nodes"));
    let stone = left.text("PA/tombstones/pc000004");
    assert!(stone.contains("reason = [\"dropped\"]"), "{stone}");
    assert_eq!(left.kept(), [], "never tried again");
}

#[test]
fn t41_refused_twice_and_then_applied() {
    let mut place = Place::begun("twice", Mem::d().night([promote("PA/pc000004")]));
    for night in 1..=2 {
        place.refuse(vec![scripted(&["PA/nodes/pc000004"])]);
        let out = place.applies("refused");
        assert_eq!(refusals(&out.mem, "pc000004"), [night]);
        place.restart();
        place.next(|mem| mem.night_of(mem.kept()));
    }
    let out = place.applies("the third night");
    assert_eq!(out.applied(), ["Promote pc000004"]);
    assert_eq!((out.told(), out.mem.kept()), (vec![], vec![]));
}

/// The refusal's name is in the item and in the diagnostics; the value is in neither the diagnostics nor the ledger.
#[test]
fn t40_what_is_said_of_a_refusal() {
    let mut night = with_a_secret();
    night.values = known_values();
    let place = Place::begun("said", night);
    let (end, lines) = log_lines(|| place.commit());
    assert_eq!(end.expect("the night"), NightEnd::Applied);
    let said: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("secret"))
        .collect();
    assert!(!said.is_empty(), "{lines:?}");
    assert!(!lines.iter().any(|line| line.contains(VALUE)), "{lines:?}");
    assert!(!place.home.text("ledger.jsonl").contains(VALUE));
    let items = place.home.text("candidates/PA.json");
    assert!(items.contains("secret"), "{items}");
    let tree = files_at(&place.home.lab, place.home.lab.live());
    let holds = |bytes: &Vec<u8>| String::from_utf8_lossy(bytes).contains(VALUE);
    assert!(!tree.0.values().any(holds));
    let key = |d: &svapna_dream::Decision| d.op.key().0;
    let state = place.w().read().expect("the state");
    let (kept, _) = svapna_dream::kept(&state);
    assert_eq!(kept.iter().map(key).collect::<Vec<_>>(), [OpKind::Bench]);
}
