//! Whole nights over a real memory: what the user's commits say (T-D7-06, 24, 29, 31, 32, 45, 46, 58, 62), each next to the same nights in memory.

use svapna_dream::{BenchState, Change, DreamError, Label, NightEnd, Recovery, Status};
use svapna_memory::{Action, Actor, Kind, WriteInputs};

use crate::build::{Files, code_ref, opens};
use crate::built::{at, stone};
use crate::house::Home;
use crate::real::Real;
use crate::user::diff;
use crate::world::*;

const CONV2: &str = "cnv00002";

fn placed(node: &str, act: u32) -> String {
    format!("placedByUser:{node}:{}", commit(act))
}

fn cleared(node: &str, act: u32) -> String {
    format!("cleared:{node}:{}", commit(act))
}

fn bench(node: &str, state: &str, n: i64) -> String {
    format!("bench:{node}:{state}:{}", day_text(n))
}

fn count(real: &Real, key: &str) -> usize {
    real.keys().iter().filter(|one| *one == key).count()
}

/// The day a line counts for.
fn day_in(real: &Real, key: &str) -> String {
    let lines = real.lines();
    let (_, event) = lines.iter().find(|(one, _)| one == key).expect("the line");
    event["day"].as_str().expect("a day").to_owned()
}

#[test]
fn t24_a_week_in_a_real_home() {
    let world = World::new(&[IDX, CONV, RCONV, PTR, OWN, PIN])
        .code(PTR, &[(3, Some(true)), (7, Some(false))])
        .task(
            Task::new(1, 1, Label::PassedFirst)
                .declares(&[CONV])
                .shows(&[RCONV]),
        )
        .task(Task::new(2, 1, Label::Failed).blames(CONV))
        .task(Task::new(3, 2, Label::Corrected).blames(CONV))
        .act(on(2, COMMIT), OWN, What::Place(false))
        .act(on(3, COMMIT), PIN, What::Unpin)
        .act(on(4, LATE), CONV, What::Reword)
        .against(on(5, WORDS), RCONV, 4);
    let scores = [
        (CONV, 60_000),
        (RCONV, 21_000),
        (PTR, 40_000),
        (OWN, 50_000),
        (PIN, 50_000),
    ];
    let mut real = Real::after("week", world, 0, &scores);
    real.sleep(1..=9);
    let keys = real.keys();
    let wanted = [
        bench(RCONV, "deletion", 4),
        bench(PTR, "stale", 3),
        bench(PTR, "none", 6),
        placed(OWN, 1),
        cleared(CONV, 3),
    ];
    for key in wanted {
        assert!(keys.contains(&key), "{key} of {keys:#?}");
    }
}

#[test]
fn t29_which_commits_are_read() {
    let world = World::new(&[IDX, CONV, CONV2, RCONV, PIN, PTR])
        .act(on(2, COMMIT), CONV, What::Place(true))
        .act(on(3, LATE), CONV2, What::Place(true))
        .act(on(5, WORDS), CONV2, What::Place(false))
        .act(on(5, COMMIT), CONV2, What::Place(true))
        .act(on(6, COMMIT), PTR, What::Pin);
    let scores = [
        (CONV, 50_000),
        (CONV2, 50_000),
        (RCONV, 20_200),
        (PIN, 50_000),
        (PTR, 50_000),
    ];
    let mut real = Real::after("commits", world, 0, &scores);
    real.sleep(1..=2);
    assert_eq!(
        day_in(&real, &placed(CONV, 1)),
        day_text(2),
        "a, g: tonight"
    );
    let night = real.twin.nights[&2].ops.clone();
    assert_eq!(
        night,
        [format!("demote {RCONV}")],
        "c needs the dream's own commit"
    );
    real.sleep([3]);
    assert_eq!(count(&real, &placed(CONV2, 2)), 0, "b");
    real.sleep([4]);
    assert_eq!(day_in(&real, &placed(CONV2, 2)), day_text(3), "b");
    real.sleep(5..=10);
    for key in [placed(CONV2, 3), placed(CONV2, 4), placed(CONV, 1)] {
        assert_eq!(count(&real, &key), 1, "f, h: {key}");
    }
    assert!(
        !real
            .keys()
            .iter()
            .any(|key| key.starts_with(&format!("placedByUser:{RCONV}"))),
        "c"
    );
    let pinned = real.score(PTR);
    real.sleep([11, 12]);
    assert_eq!(real.score(PTR), pinned, "f: the pin is read each night");
}

#[test]
fn t29_a_pin_and_an_unpin_between_two_dreams() {
    let world = World::new(&[IDX, CONV, RCONV])
        .act(on(3, COMMIT), CONV, What::Pin)
        .act(on(6, COMMIT), CONV, What::Unpin);
    let scores = [(CONV, 50_000), (RCONV, 20_000)];
    let mut real = Real::after("pin-unpin", world, 0, &scores);
    real.sleep([1, 2, 9]);
    assert_eq!(real.score(CONV), Some(47_500), "DAY(1), 2, 6, 7 and 8 cost");
}

#[test]
fn t29_what_svapna_itself_moves() {
    let world = World::new(&[IDX, CONV]);
    let mut real = Real::after("clean", world, 0, &[(CONV, 50_000)]);
    real.sleep([1]);
    real.set(on(2, COMMIT));
    let old = real.files();
    let new = old.with(|files| {
        files.unlink(CONV);
        files.join("PA/root", opens([CONV]));
    });
    let mem = &real.w().mem;
    let base = mem.status().last.expect("a commit");
    let inputs = WriteInputs::default();
    let made = mem.write(
        &diff(&old, &new),
        base,
        &inputs,
        Actor::Svapna,
        Action::Relink,
    );
    made.expect("svapna's own write");
    real.alone(2);
    assert!(
        !real
            .keys()
            .iter()
            .any(|key| key.starts_with("placedByUser:")),
        "e"
    );
}

/// The act that a night of its day finds after the last dream's commit, once more when that dream was of the same day (OD1).
#[test]
fn t61_a_real_quiet_day_and_missed_nights() {
    let world = World::new(&[IDX, CONV, RCONV, PIN])
        .quiet([4])
        .act(on(4, WORDS), PIN, What::Unpin)
        .act(on(4, COMMIT), CONV, What::Pin);
    let scores = [(CONV, 50_000), (RCONV, 20_600), (PIN, 12_000)];
    let mut real = Real::after("quiet", world, 0, &scores);
    real.sleep([1, 2, 3, 4]);
    assert_eq!(
        real.twin.nights[&4].ops,
        [format!("demote {RCONV}")],
        "a dream on the quiet day"
    );
    real.sleep([8]);
    assert!(real.keys().contains(&bench(PIN, "deletion", 4)));
}

#[test]
fn t31_a_mark_of_a_task_that_is_settled() {
    for is_missed in [false, true] {
        let world = |marked| {
            World::new(&[IDX, CONV, CONV2])
                .task(Task::new(2, 1, Label::PassedFirst).declares(&[CONV, CONV2]))
                .act(on(6, COMMIT), CONV, What::Reword)
                .mark(7, marked, 2, is_missed)
        };
        let kind = if is_missed { "missed" } else { "notWorking" };
        for (marked, wanted) in [(CONV, 0), (CONV2, 1)] {
            let scores = [(CONV, 50_000), (CONV2, 50_000)];
            let mut real = Real::after("marks", world(marked), 0, &scores);
            real.sleep(1..=7);
            let key = format!("{kind}:{marked}:{}", tk(2));
            assert_eq!(count(&real, &key), wanted, "g: {key}");
        }
    }
}

#[test]
fn t06_no_points_without_the_label() {
    let task = Task::new(1, 1, Label::PassedFirst).declares(&[CONV]);
    let world = World::new(&[IDX, CONV]).task(task);
    let mut real = Real::after("no-label", world, 4, &[(CONV, 50_000)]);
    let (label, points) = (
        format!("label:{}", tk(1)),
        format!("score:{CONV}:reward:{}", tk(1)),
    );
    let (mut decisions, around) = real.ready(5);
    decisions
        .events
        .retain(|change| !matches!(change, Change::Event { key, .. } if *key == label));
    real.begin();
    real.commit(decisions, &around).expect("the night");
    let keys = real.keys();
    assert!(
        !keys.contains(&label) && !keys.contains(&points),
        "c: {keys:?}"
    );
    assert_eq!(real.score(CONV), Some(50_000), "c");
}

#[test]
fn t45_only_projects_with_new_work_are_looked_at() {
    let world = World::new(&[IDX, CONV, PTR])
        .code(PTR, &[(1, Some(false))])
        .quiet([3]);
    let mut real = Real::after("looks", world, 0, &[(CONV, 50_000), (PTR, 50_000)]);
    for (n, wanted) in [(1, 1), (2, 1), (3, 1), (4, 0), (5, 1)] {
        let (decisions, around) = real.ready(n);
        real.begin();
        real.commit(decisions, &around).expect("the night");
        real.run = None;
        real.twin.night(n);
        real.same(n);
        assert_eq!(
            around.asked.lock().expect("asked").len(),
            wanted,
            "NIGHT({n})"
        );
    }
}

#[test]
fn t46_back_from_hiding_with_no_other_operation() {
    let world = World::new(&[IDX, CONV, PTR]).code(PTR, &[(3, Some(true)), (12, Some(false))]);
    let mut real = Real::after("back", world, 0, &[(CONV, 50_000), (PTR, 40_000)]);
    real.sleep([1, 2, 3, 4]);
    assert_eq!(real.score(PTR), Some(39_250), "a pointer in the root");
    real.sleep([11, 12]);
    assert_eq!(count(&real, &bench(PTR, "none", 11)), 1);
    real.sleep([13]);
    assert_eq!(real.score(PTR), Some(38_750), "now under its index");
}

/// One change from outside at 11:00 of DAY(5), accepted at 12:00, and NIGHT(5); the ledger's lines about it.
fn accepted(node: &str, change: impl FnOnce(&mut Files)) -> (Real, Vec<String>) {
    let world = World::new(&[IDX, CONV, CONV2, PTR]).code(PTR, &[(1, Some(false))]);
    let scores = [(CONV, 60_000), (CONV2, 50_000), (PTR, 50_000)];
    let mut real = Real::after("outside", world, 0, &scores);
    real.sleep(1..=4);
    let message = "fix\n\nSvapna-Actor: user\nSvapna-Action: pin\n";
    real.outside(on(5, 11 * 60), message, change);
    real.set(on(5, COMMIT));
    let accepted = real.accept();
    real.alone(5);
    let commit = accepted.to_string();
    let mut own = real.about(node);
    own.retain(|key| !key.contains("dreamed"));
    let own = own.iter().map(|key| key.replace(&commit, "it")).collect();
    (real, own)
}

#[test]
fn t32_an_accepted_outside_change() {
    let to_root = |files: &mut Files| {
        files.unlink(CONV);
        files.join("PA/root", opens([CONV]));
    };
    let (real, own) = accepted(CONV, to_root);
    assert_eq!(own, [format!("placedByUser:{CONV}:it")], "a");
    assert_eq!(real.state().nodes[&id(CONV)].placed, Some(day(5)), "a");

    let reword = |files: &mut Files| {
        files.edit(&at(CONV), |node| node.body.push_str("From outside.\n"));
    };
    let (mut real, mut own) = accepted(CONV, reword);
    own.sort();
    assert_eq!(
        own,
        [
            format!("cleared:{CONV}:it"),
            format!("placedByUser:{CONV}:it")
        ],
        "b"
    );
    assert!(!real.files().node(&at(CONV)).protected, "b");
    real.twin.known_placed(CONV, 5);

    let (mut real, own) = accepted(CONV2, |files| {
        files.edit(&at(CONV2), |node| node.pinned = true);
    });
    let before = real.score(CONV2);
    assert_eq!(own, Vec::<String>::new(), "c");
    real.twin.mem.get_mut(&id(CONV2)).expect("it").pinned = true;
    for n in [6, 7] {
        real.alone(n);
        real.twin.night(n);
    }
    assert_eq!(real.score(CONV2), before, "c: the clock stops with DAY(5)");

    let (_, mut own) = accepted(PTR, |files| {
        files.edit(&at(PTR), |node| {
            node.code_refs = vec![code_ref("src/other.rs")];
        });
    });
    own.sort();
    assert_eq!(
        own,
        [
            format!("codeChanged:{PTR}:it"),
            format!("placedByUser:{PTR}:it")
        ],
        "g"
    );
}

#[test]
fn t32_files_that_come_from_outside() {
    let node = "fnw00001";
    let (real, own) = accepted(node, |files| {
        files.add(&at(node), crate::lab::by_user("From outside"));
        files.join(&at(IDX), opens([node]));
    });
    assert_eq!(own, [format!("scoreSet:{node}:first")], "e");
    assert_eq!(day_in(&real, &own[0]), day_text(5), "e");

    let world = World::new(&[IDX, CONV, CONV2]).act(on(2, COMMIT), CONV, What::Delete);
    let mut real = Real::after("grave", world, 0, &[(CONV, 80_000), (CONV2, 50_000)]);
    real.sleep(1..=3);
    let back = crate::lab::convention("Back from outside");
    real.outside(on(5, 11 * 60), "back", |files| {
        files.gone(&stone(CONV));
        files.add(&at(CONV), back);
        files.join(&at(IDX), opens([CONV]));
    });
    real.set(on(5, COMMIT));
    let accepted = real.accept();
    real.alone(5);
    assert_eq!(real.score(CONV), Some(50_000), "d");
    assert_eq!(
        count(&real, &format!("scoreSet:{CONV}:restore:{accepted}")),
        1,
        "d"
    );
}

#[test]
fn t32_an_outside_change_that_is_dropped() {
    let world = World::new(&[IDX, CONV]);
    let mut real = Real::after("dropped", world, 0, &[(CONV, 60_000)]);
    real.sleep(1..=4);
    real.outside(on(5, 11 * 60), "a move", |files| {
        files.unlink(CONV);
        files.join("PA/root", opens([CONV]));
    });
    real.set(on(5, COMMIT));
    real.w().put_back();
    real.night(5);
    assert!(
        !real
            .keys()
            .iter()
            .any(|key| key.starts_with("placedByUser")),
        "f"
    );
}

/// CONV with 80.0 and a strike, a dream's commit in NIGHT(3), and a fresh start on DAY(5) at 12:00.
fn started_fresh(label: &str, world: World, more: impl FnOnce(&mut Real)) -> Real {
    let twin = Home::after(world, 0, &[(CONV, 80_000), (RCONV, 20_400), (PTR, 50_000)]);
    let mut real = Real::of(label, twin.known_strike(CONV, 90, -5));
    real.sleep(1..=3);
    assert_eq!(real.twin.nights[&3].ops, [format!("demote {RCONV}")]);
    real.acts(on(5, COMMIT) - 1);
    more(&mut real);
    real.close();
    real.folder.write("ledger.jsonl", "{\"v\":1}\n");
    real.open();
    real.set(on(5, COMMIT));
    let Status::Unavailable { reason } = real.w().status() else {
        panic!("a damaged ledger");
    };
    real.w().start_fresh(&reason).expect("a fresh start");
    let world = real.twin.world.clone();
    let mem = crate::built::memories(&real.files());
    real.twin = Home::anew(world, mem, on(5, COMMIT));
    real
}

fn fresh_world() -> World {
    World::new(&[IDX, CONV, RCONV, PTR])
}

/// Every memory gets its first score, on this day, and nothing else but what is named is said of one.
#[track_caller]
fn assert_first(row: &str, real: &Real, more: &[String]) {
    let state = real.state();
    let files = real.files();
    for (node, memory) in crate::built::memories(&files) {
        if memory.kind == Kind::Index {
            continue;
        }
        let first = state.nodes[&node].first.clone();
        assert_eq!(first, Some(day(5)), "{row}: {node}");
        assert!(state.nodes[&node].strikes.is_empty(), "{row}: {node}");
    }
    let of_a_memory = [
        "placedByUser:",
        "cleared:",
        "scoreSet:",
        "score:",
        "strike:",
        "codeChanged:",
    ];
    let mut own = real.keys();
    own.retain(|key| of_a_memory.iter().any(|kind| key.starts_with(kind)));
    own.retain(|key| !key.ends_with(":first"));
    assert_eq!(own, more, "{row}");
}

#[test]
fn t58_what_came_before_a_fresh_start() {
    let rows = [
        (
            "a, DAY(4)",
            fresh_world().act(on(4, COMMIT), CONV, What::Place(true)),
        ),
        (
            "a",
            fresh_world().act(on(5, 11 * 60), CONV, What::Place(true)),
        ),
        ("b", fresh_world().act(on(5, 11 * 60), CONV, What::Reword)),
        (
            "c",
            fresh_world().act(on(4, COMMIT), CONV, What::Delete).act(
                on(5, 11 * 60),
                CONV,
                What::Restore,
            ),
        ),
        (
            "j",
            fresh_world().act(on(4, COMMIT), "mde00001", What::Make(false)),
        ),
        ("g", fresh_world().against(on(5, WORDS), CONV, 5)),
        (
            "i",
            fresh_world().task(Task::new(1, 4, Label::Failed).blames(CONV)),
        ),
    ];
    for (row, world) in rows {
        let mut real = started_fresh("fresh", world, |_| {});
        for n in 5..=8 {
            real.alone(n);
            real.twin.night(n);
            let want = row.starts_with('a').then(|| placed(CONV, 1));
            assert_first(row, &real, want.as_slice());
        }
    }
    let mut real = started_fresh("fresh-outside", fresh_world(), |real| {
        real.outside(on(5, WORDS), "a move", |files| {
            files.unlink(CONV);
            files.join("PA/root", opens([CONV]));
        });
        real.set(on(5, 11 * 60));
        real.accept();
    });
    let accepted = real.folder.lab.live();
    real.alone(5);
    assert_first("d", &real, &[format!("placedByUser:{CONV}:{accepted}")]);
}

#[test]
fn t58_what_comes_after_a_fresh_start() {
    let world = fresh_world().act(on(5, 13 * 60), CONV, What::Place(true));
    let mut real = started_fresh("fresh-move", world, |_| {});
    real.alone(5);
    assert_first("e", &real, &[placed(CONV, 1)]);
    assert_eq!(day_in(&real, &placed(CONV, 1)), day_text(5), "e");

    let mut real = started_fresh("fresh-accepted", fresh_world(), |_| {});
    real.outside(on(5, COMMIT + 30), "a move", |files| {
        files.unlink(CONV);
        files.join("PA/root", opens([CONV]));
    });
    real.set(on(5, 13 * 60));
    let accepted = real.accept();
    real.alone(5);
    assert_first("f", &real, &[format!("placedByUser:{CONV}:{accepted}")]);

    let world = fresh_world().against(on(5, 13 * 60), CONV, 5);
    let mut real = started_fresh("fresh-words", world, |_| {});
    real.alone(5);
    assert_first(
        "h",
        &real,
        &[format!("score:{CONV}:contradicted:{}", tk(5))],
    );
    assert_eq!(real.score(CONV), Some(25_000), "h");
}

/// A night with a move, a rewording, points, a look, a fall in the root and a deletion.
fn full_world() -> World {
    World::new(&[IDX, CONV, CONV2, RCONV, PTR, PLACED, EDIT])
        .code(PTR, &[(40, Some(true))])
        .act(on(41, WORDS), CONV, What::Place(true))
        .act(on(41, COMMIT), EDIT, What::Reword)
        .act(on(41, LATE), PTR, What::Pin)
        .task(Task::new(1, 37, Label::PassedFirst).declares(&[CONV]))
        .task(Task::new(2, 37, Label::Failed).blames(CONV))
}

fn full_home(label: &str) -> Real {
    let scores = [
        (CONV, 60_000),
        (CONV2, 5_000),
        (RCONV, 19_900),
        (PTR, 60_000),
        (PLACED, 50_000),
        (EDIT, 50_000),
    ];
    let twin = Home::after(full_world(), 40, &scores);
    let twin = twin.known_bench(CONV2, BenchState::Deletion, 9);
    Real::of(label, twin.known_strike(CONV, 80, 30))
}

/// Tries NIGHT(41), which this step stops, and starts svapna again.
fn cut(label: &str, stop: impl FnOnce(&Real), is_result_lost: bool) -> Real {
    let mut real = full_home(label);
    let (decisions, around) = real.ready(41);
    real.begin();
    stop(&real);
    let id = real.run.as_ref().expect("a run").id().clone();
    let end = real.commit(decisions, &around);
    let is_cut = matches!(
        end,
        Err(DreamError::Unapplied { .. } | DreamError::Io { .. })
    );
    // The night is over before the last thing is deleted.
    assert!(
        is_cut || (label == "cut-after" && end.is_ok()),
        "{label}: {end:?}"
    );
    real.close();
    if is_result_lost {
        let run = real.folder.d().join("runs").join(id.as_str());
        std::fs::remove_file(run.join("result.json")).expect("the result");
    }
    real.open();
    real
}

/// The run goes on, or was over; then the user's pin of 23:00 and the next night.
#[track_caller]
fn goes_on(what: &str, mut real: Real) {
    let found = real.w().recover().unwrap_or_else(|e| panic!("{what}: {e}"));
    let is_over = matches!(found, Recovery::Applied { .. }) || what.starts_with("delete");
    if !is_over {
        let (decisions, around) = real.ready(41);
        real.begin();
        let end = real.commit(decisions, &around);
        let end = end.unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(end, NightEnd::Applied, "{what}");
        real.run = None;
    }
    real.twin.night(41);
    let ops = &real.twin.nights[&41].ops;
    assert_eq!(ops.len(), 2, "{what}: {ops:?}");
    // The user's pin of 23:00 may be in the files by now, and counts from the next night on.
    if what != "lost" {
        real.same(41);
    }
    real.sleep([42, 43]);
    for key in [
        placed(CONV, 1),
        cleared(EDIT, 2),
        bench(RCONV, "deletion", 40),
    ] {
        assert_eq!(count(&real, &key), 1, "{what}: {key}");
    }
}

#[test]
fn t25_t62_a_night_that_is_cut() {
    let lines = [
        "write runs/R/result.json",
        "append ledger.jsonl",
        "write runs/R/applied",
        "delete runs/R/result.json",
    ];
    for line in lines {
        let label = if line.starts_with("delete") {
            "cut-after"
        } else {
            "cut"
        };
        let real = cut(label, |real| real.w().seam.refuse(line), false);
        goes_on(line, real);
    }
    let half = |real: &Real| real.w().seam.keep("append ledger.jsonl", 300);
    goes_on("half of the lines", cut("half", half, false));
}

/// The commit is in memory and nothing says what was decided; the user pins another memory before the run goes on.
#[test]
fn t62_the_result_is_lost_and_the_user_was_there() {
    let refuse = |real: &Real| real.w().seam.refuse("append ledger.jsonl");
    let mut real = cut("lost", refuse, true);
    real.acts(on(41, LATE));
    goes_on("lost", real);
}
