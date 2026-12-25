//! A night that is cut off at any point ends as if it had never been cut (T-D3-48).

use svapna_dream::Recovery;

use crate::build::Files;
use crate::home::Snapped;
use crate::lab::Out;
use crate::night_d::after_d;
use crate::rig::{Place, files_at};
use crate::stop::Cut;
use crate::user::{night_of_the_rows, row_of};

/// What a cut leaves.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Left {
    /// Memory and dream state from before the night.
    Before,
    /// The night's memory; its ledger comes with the next start.
    Dreamt,
    /// All of it.
    Done,
}

use Left::*;

const POINTS: [(&str, Left); 15] = [
    ("built", Before),
    ("temp runs/R/result.json", Before),
    ("placed runs/R/result.json", Before),
    ("memory BlobsStored", Before),
    ("memory CommitBuilt", Before),
    ("memory ReadBack", Before),
    ("memory PendingRecorded", Dreamt),
    ("memory RefMoved", Dreamt),
    ("memory LastRecorded", Dreamt),
    ("appended ledger.jsonl", Dreamt),
    ("placed candidates/PA.json", Dreamt),
    ("deleted candidates/user.json", Dreamt),
    ("temp runs/R/applied", Dreamt),
    ("placed runs/R/applied", Done),
    ("deleted runs/R/result.json", Done),
];

fn ledger_of(place: &Place) -> (Snapped, usize) {
    let mut snap = place.home.snap();
    snap.retain(|name, _| name.contains("candidates") || name.contains("ledger.jsonl"));
    let lines = place.lines_of(place.id()).len();
    (snap, lines)
}

/// Cuts the night, starts svapna again and lets it come to its end, which is `files` and `want`.
#[track_caller]
fn cut_and_ended(cut: &Cut, left: Left, before: &Files, files: &Files, want: &Out) {
    let what = format!(
        "{} the {}., {:?}, {}",
        cut.at, cut.nth, cut.user, cut.refused
    );
    let mut place = Place::begun("cut-night", night_of_the_rows());
    let old = ledger_of(&place);
    place.cut(cut);
    place.open();
    if cut.half.is_none() {
        let is_new = left != Before;
        let tree = files_at(&place.home.lab, place.home.lab.live());
        assert!(
            tree == *if is_new { files } else { before },
            "{what}: the tree"
        );
    }
    let found = place
        .w()
        .recover()
        .unwrap_or_else(|e| panic!("{what}: {e}"));
    let run = place.id().clone();
    let applied = Recovery::Applied { run: run.clone() };
    match left {
        Before => {
            assert!(found == Recovery::Nothing || found == Recovery::Reopened { run });
            assert_eq!(ledger_of(&place), old, "{what}: dream state");
            place.begin();
            assert!(place.run().resumed(), "{what}: the same run");
            place.commit().unwrap_or_else(|e| panic!("{what}: {e}"));
        }
        Dreamt => assert_eq!(found, applied, "{what}"),
        Done => assert_eq!(found, Recovery::Nothing, "{what}"),
    }
    place.ended(&what, files, want);
    let known = &want.mem.state.ledger.nodes[&crate::nodes::id("pc000005")];
    let state = place.w().read().expect("the state");
    let got = &state.ledger.nodes[&crate::nodes::id("pc000005")];
    assert_eq!(
        (got.approved, got.bench.is_some()),
        (known.approved, true),
        "{what}"
    );
    assert_eq!(
        place.w().recover().expect("again"),
        Recovery::Nothing,
        "{what}"
    );
}

#[track_caller]
fn simple(at: &'static str) {
    let (_, left) = POINTS
        .iter()
        .find(|(name, _)| *name == at)
        .expect("a point");
    let night = night_of_the_rows();
    let want = night.run();
    cut_and_ended(&Cut::at(at), *left, &night.mem.files, &after_d(), &want);
}

#[test]
fn t48_cut_before_memory_moves() {
    simple("memory CommitBuilt");
}

#[test]
fn t48_cut_once_memory_moved() {
    simple("memory RefMoved");
}

#[test]
fn t48_cut_among_the_candidates() {
    simple("placed candidates/PA.json");
}

#[test]
#[ignore = "heavy: a process for each of 15 points"]
fn t48_cut_at_every_point() {
    for (at, _) in POINTS {
        simple(at);
    }
    let night = night_of_the_rows();
    let half = Cut {
        half: Some(200),
        ..Cut::at("part ledger.jsonl")
    };
    cut_and_ended(&half, Dreamt, &night.mem.files, &after_d(), &night.run());
}

/// The user changed PB after the first build, and the second one is cut.
fn in_the_second_build(at: &'static str, left: Left) {
    let does = row_of("n").acts[0].1;
    let mut night = night_of_the_rows();
    night.mem.files = night.mem.files.with(does);
    // The first one is the first build, or the user's own write.
    let nth = if at == "appended ledger.jsonl" { 1 } else { 2 };
    let cut = Cut {
        user: Some("n"),
        nth,
        ..Cut::at(at)
    };
    cut_and_ended(
        &cut,
        left,
        &night.mem.files,
        &after_d().with(does),
        &night.run(),
    );
}

#[test]
fn t48_cut_in_the_second_build() {
    in_the_second_build("placed runs/R/result.json", Before);
}

#[test]
#[ignore = "heavy: more points of the second build and the second round"]
fn t48_cut_in_the_second_build_and_round() {
    for (at, left) in [
        ("built", Before),
        ("memory CommitBuilt", Before),
        ("memory LastRecorded", Dreamt),
        ("appended ledger.jsonl", Dreamt),
    ] {
        in_the_second_build(at, left);
    }
    in_the_second_round("built", Before);
    in_the_second_round("appended ledger.jsonl", Dreamt);
}

/// The checker refused the promotion, and the night without it is cut.
fn in_the_second_round(at: &'static str, left: Left) {
    let night = night_of_the_rows();
    let mut without = night.clone();
    let key = crate::lab::promote("PA/pc000004").key();
    without.refused.insert(key, "scripted".to_owned());
    let cut = Cut {
        refused: true,
        nth: if left == Before { 2 } else { 1 },
        ..Cut::at(at)
    };
    let before = &night.mem.files;
    if left == Before {
        // The next process asks a checker that refuses nothing.
        cut_and_ended(&cut, left, before, &after_d(), &night.run());
    } else {
        let want = without.run();
        cut_and_ended(&cut, left, before, &want.mem.files, &want);
    }
}

#[test]
fn t48_cut_in_the_second_round() {
    in_the_second_round("placed runs/R/result.json", Before);
    in_the_second_round("memory RefMoved", Dreamt);
}
