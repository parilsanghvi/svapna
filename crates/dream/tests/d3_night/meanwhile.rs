//! The user changes memory while a night is on its way into it (T-D3-36, 38).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use svapna_dream::NightEnd;
use svapna_memory::Action;

use crate::build::{Files, opens};
use crate::home::day;
use crate::lab::*;
use crate::rig::{Place, files_at, line, text_of};
use crate::user::*;

/// When the user acts.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Point {
    /// Before the run began, after the decisions were made.
    P0,
    /// While code references are looked up, after the first build.
    P1,
    /// Once the night is built inside the commit.
    P2,
    /// Once `result.json` is there.
    P3,
}

/// `act`, only the first time.
fn once(act: impl Fn() + Send + Sync + 'static) -> impl Fn() + Send + Sync + 'static {
    let times = AtomicUsize::new(0);
    move || {
        if times.fetch_add(1, Ordering::SeqCst) == 0 {
            act();
        }
    }
}

fn user_at(label: &str, row: &'static Row, point: Point) -> Place {
    let mut place = Place::new(label, night_of_the_rows());
    let hand = place.hand();
    if point == Point::P0 {
        hand.all(row.acts);
        place.begin();
        return place;
    }
    place.begin();
    let act = once(move || hand.all(row.acts));
    match point {
        Point::P0 => {}
        Point::P1 => place.program.on_look_up(act),
        Point::P2 => place.w().seam.on("built", act),
        Point::P3 => place.w().seam.on("placed runs/R/result.json", act),
    }
    place
}

const ALL: [&str; 8] = [
    "AddEvidence pc000002",
    "Bench pc000005",
    "BenchStale ph000001",
    "Delete pc000003",
    "Demote pp000001",
    "Promote pc000004",
    "Promote vb000002",
    "Unbench ph000003",
];

#[track_caller]
fn holds(row: &'static Row, point: Point) {
    let what = format!("row {} at {point:?}", row.name);
    let place = user_at("meanwhile", row, point);
    let out = place.applies(&what);

    let mut applied = out.applied();
    applied.sort();
    let mut want = ALL.to_vec();
    want.retain(|op| !row.out.contains(op));
    assert_eq!(applied, want, "{what}: what the night still does");

    let line = line(&place.home.lab);
    let users = line[1..]
        .iter()
        .take_while(|commit| commit.id != place.base);
    let users: Vec<_> = users.collect();
    assert_eq!(users.len(), row.acts.len(), "{what}: the user's commits");
    for commit in &users {
        let by_user = commit.message.contains("\nSvapna-Actor: user\n");
        assert!(by_user, "{what}: {}", commit.message);
    }

    for key in [
        format!("score:pc000002:{TONIGHT}"),
        format!("strike:ph000001:{TK1}"),
        format!("score:pc000006:{TONIGHT}"),
    ] {
        let is_there = row.name != "j" || !key.contains("pc000002");
        assert_eq!(out.has_key(&key), is_there, "{what}: {key}");
    }
    let keys = out.keys().into_iter();
    let placed: Vec<&str> = keys
        .filter_map(|key| key.strip_prefix("placedByUser:"))
        .collect();
    let want: &[&str] = match row.name {
        "f" => &["pc000002"],
        "g" => &["pp000001", "pp000001"],
        "p" => &["ph000001"],
        _ => &[],
    };
    let ids: Vec<&str> = placed.iter().map(|key| &key[..8]).collect();
    assert_eq!(ids, want, "{what}: what the user placed: {placed:?}");
    let builds = if point == Point::P0 { 1 } else { 2 };
    assert_eq!(place.program.built().len(), builds, "{what}: builds");
    assert_eq!(place.program.asked().len(), 1, "{what}: looked up once");
    each_row(row.name, &what, &out);
}

/// What the row's own words ask for.
#[track_caller]
fn each_row(row: &str, what: &str, out: &Out) {
    let mem = &out.mem;
    let is_in = |at: &str, id: &str| mem.opens(at).contains(&id.to_owned());
    match row {
        "b" => {
            assert!(mem.has("PA/pc000003", "nodes") && is_in("PA/pc000003", "pc000006"));
            assert!(mem.files.node("PA/nodes/pc000003").protected, "{what}");
        }
        "c" => assert!(mem.has("PA/ph000001", "nodes"), "{what}"),
        "f" => {
            assert_eq!(mem.opens("PA/root")[0], "pc000002", "{what}");
            assert!(!is_in("PA/pxc00001", "pc000002"), "{what}");
        }
        "g" => assert_eq!(mem.opens("PA/root")[0], "pp000001", "{what}"),
        "h" => {
            let index = mem.files.node("PA/nodes/pxc00001");
            assert_eq!(index.title, "Project conventions mine", "{what}");
            assert!(is_in("PA/pxc00001", "pc000004"), "{what}");
        }
        "i" => {
            let root = mem.opens("PA/root");
            let new = root
                .iter()
                .find(|id| is_in(&format!("PA/{id}"), "pc000004"));
            let new = new.unwrap_or_else(|| panic!("{what}: {root:?}"));
            let index = mem.files.node(&format!("PA/nodes/{new}"));
            assert_eq!(index.title, "Project conventions", "{what}");
            assert!(is_in("PA/root", "pc000002") && is_in("PA/root", "pe000001"));
        }
        "j" => {
            assert!(!mem.has("PA/pc000002", "nodes"), "{what}");
            assert!(is_in("PA/pxc00001", "pc000006"), "{what}");
            assert!(is_in("PA/pxc00001", "pc000007"), "{what}");
        }
        "k" => {
            let stone = mem.text("PA/tombstones/pc000004");
            assert!(
                stone.contains("reason = [\"userRejected\"]"),
                "{what}: {stone}"
            );
            assert!(!out.has_key("scoreSet:pc000004"), "{what}");
        }
        "l" => assert!(!mem.has("PA/pc000005", "bench"), "{what}"),
        "m" => assert!(mem.has("PA/pc000004", "bench"), "{what}"),
        "o" => {
            let titles = mem
                .files
                .0
                .keys()
                .filter(|path| path.as_str().contains("/nodes/"));
            let titles = titles.map(|path| mem.files.node(&crate::build::short(path.as_str())));
            let titles: Vec<String> = titles.map(|node| node.title).collect();
            assert!(
                titles.contains(&"Preferences 2".to_owned()),
                "{what}: {titles:?}"
            );
        }
        "p" => {
            assert_eq!(mem.opens("PA/root")[0], "ph000001", "{what}");
            assert!(!is_in("PA/pxh00001", "ph000001"), "{what}");
        }
        _ => {}
    }
}

fn rows(names: &str, points: &[Point]) {
    for name in names.split(' ') {
        for point in points {
            holds(row_of(name), *point);
        }
    }
}

#[test]
fn t36_before_the_run_a_to_h() {
    rows("a b c d e f g h", &[Point::P0]);
}

#[test]
fn t36_before_the_run_i_to_p() {
    rows("i j k l m n o p", &[Point::P0]);
}

#[test]
fn t36_inside_the_commit_a_to_h() {
    rows("a b c d e f g h", &[Point::P2]);
}

#[test]
fn t36_inside_the_commit_i_to_p() {
    rows("i j k l m n o p", &[Point::P2]);
}

#[test]
fn t36_while_code_is_looked_up_and_after_the_result() {
    rows("a k", &[Point::P1, Point::P3]);
}

#[test]
#[ignore = "heavy: every row at the other two points, 32 nights"]
fn t36_every_row_at_the_other_points() {
    rows("a b c d e f g h i j k l m n o p", &[Point::P1, Point::P3]);
}

/// A second place counts as a place the user gave, though nothing was taken away.
#[test]
fn t36_a_second_place() {
    for point in [Point::P0, Point::P2] {
        let place = user_at("second-place", &SECOND, point);
        let out = place.applies("a second place");
        assert!(
            !out.applied().contains(&"Demote pp000001".to_owned()),
            "{point:?}"
        );
        assert_eq!(out.applied().len(), 7, "{point:?}");
        assert!(out.has_key("placedByUser:pp000001:"), "{point:?}");
        assert!(out.mem.opens("PA/root").contains(&"pp000001".to_owned()));
        assert_eq!(out.mem.opens("PA/pc000001"), ["pp000001"], "{point:?}");
    }
}

static SECOND: Row = Row {
    name: "a second place",
    acts: &[(Action::Relink, |t| {
        t.join("PA/nodes/pc000001", opens(["pp000001"]));
    })],
    out: &["Demote pp000001"],
};

/// The text the user gives PB's memory at this attempt.
fn mine(t: &mut Files, n: usize) {
    t.edit("PB/nodes/bc000001", |node| {
        node.body = format!("Edit {n}.\n");
    });
}

/// A night during which the user makes the first `times` of these writes, one for each attempt.
fn moving(
    times: usize,
    act: impl Fn(&Hand, usize) + Send + Sync + 'static,
) -> (Place, Arc<AtomicUsize>) {
    let place = Place::begun("moving", night_of_the_rows());
    let (hand, seen) = (place.hand(), Arc::new(AtomicUsize::new(0)));
    let count = Arc::clone(&seen);
    place.w().seam.on("built", move || {
        let n = count.fetch_add(1, Ordering::SeqCst) + 1;
        if n <= times {
            act(&hand, n);
        }
    });
    (place, seen)
}

#[test]
fn t38_once_and_five_times() {
    for times in [1, 5] {
        let what = format!("{times} times");
        let (place, seen) = moving(times, |hand, n| {
            hand.does(Action::Edit, |t| mine(t, n));
        });
        let out = place.applies(&what);
        assert_eq!(out.applied().len(), 8, "{what}");
        assert_eq!(seen.load(Ordering::SeqCst), times + 1, "{what}: attempts");
        assert_eq!(place.program.asked().len(), 1, "{what}: looked up once");
        let line = line(&place.home.lab);
        assert_eq!(
            line.len(),
            times + 2,
            "{what}: each of the user's edits is kept"
        );
        for (n, commit) in line[1..=times].iter().rev().enumerate() {
            let text = text_of(&files_at(&place.home.lab, commit.id), "PB/nodes/bc000001");
            assert!(
                text.ends_with(&format!("Edit {}.\n", n + 1)),
                "{what}: {text}"
            );
        }
        let text = text_of(&out.mem.files, "PB/nodes/bc000001");
        assert!(text.ends_with(&format!("Edit {times}.\n")), "{what}");
    }
}

#[test]
fn t38_six_times_and_an_hour_later() {
    let (place, seen) = moving(6, |hand, n| {
        hand.does(Action::Edit, |t| mine(t, n));
    });
    let end = place.commit().expect("no error");
    assert_eq!(end, NightEnd::Later);
    assert_eq!(seen.load(Ordering::SeqCst), 6);
    place.assert_nothing("six times");
    let text = text_of(&place.hand().files(), "PB/nodes/bc000001");
    assert!(text.ends_with("Edit 6.\n"), "{text}");

    place.home.fc.forward(Duration::from_secs(3_600));
    let out = place.applies("an hour later");
    assert_eq!(out.applied().len(), 8);
    let text = text_of(&out.mem.files, "PB/nodes/bc000001");
    assert!(text.ends_with("Edit 6.\n"), "{text}");
}

#[test]
fn t38_five_times_the_same_one() {
    let (place, _) = moving(5, |hand, n| {
        hand.does(Action::Edit, |t| {
            t.edit("PA/nodes/pc000002", |node| {
                node.body = format!("Mine {n}.\n");
                node.protected = true;
            });
        });
    });
    let out = place.applies("the same memory");
    assert_eq!(out.applied().len(), 7);
    assert!(!out.applied().contains(&"AddEvidence pc000002".to_owned()));
    let text = text_of(&out.mem.files, "PA/nodes/pc000002");
    assert!(text.ends_with("Mine 5.\n"), "{text}");
    assert!(!out.has_key("source:pc000002"));
    assert!(out.has_key("score:pc000002"));
}

#[test]
fn t38_a_move_among_the_edits() {
    let (place, _) = moving(3, |hand, n| {
        if n == 2 {
            hand.does(Action::Relink, |t| {
                t.unlink("pp000001");
                t.join("PA/nodes/pc000001", opens(["pp000001"]));
            });
            hand.does(Action::Relink, |t| to_the_top(t, "PA", "pp000001"));
        } else {
            hand.does(Action::Edit, |t| mine(t, n));
        }
    });
    let out = place.applies("a move among them");
    assert!(!out.applied().contains(&"Demote pp000001".to_owned()));
    assert_eq!(out.applied().len(), 7);
    assert_eq!(out.mem.opens("PA/root")[0], "pp000001");
    let known = &out.mem.state.ledger.nodes[&crate::nodes::id("pp000001")];
    assert_eq!(
        known.placed,
        Some(day("2026-12-18")),
        "the day the user did it"
    );
}
