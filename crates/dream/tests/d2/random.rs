//! Random histories against what the user is known to have done (T-D2-60).

use std::collections::BTreeSet;

use crate::rec::*;
use crate::repo::*;

const FILE: &str = "a.txt";

/// What the user did in one commit.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Act {
    /// The work of these tasks taken out again, whole or in part.
    PutBack(BTreeSet<usize>),
    Other,
}

struct Case {
    row: Row,
    acts: Vec<Act>,
}

fn tree(lines: &[String]) -> Tree {
    Tree::of(FILE, lines.concat())
}

/// A file of 16 lines, one to four tasks that each change one or two places, then one to six commits of the user's.
fn case(name: usize, draw: &mut Draw) -> Case {
    let mut fresh = 0;
    let mut line = |what: &str| {
        fresh += 1;
        format!("the {what} line with number {fresh}\n")
    };
    let mut now: Vec<String> = (0..16).map(|_| line("first")).collect();
    let first = now.clone();
    let mut row: Option<Row> = None;
    // For each task: the lines it took out and put in, by hunk.
    let mut work: Vec<Vec<(Option<String>, Option<String>)>> = Vec::new();
    let tasks = 1 + draw.below(4);
    for task in 0..tasks {
        let before = now.clone();
        let mut hunks = Vec::new();
        for part in 0..=draw.below(2) {
            // Tasks and hunks keep a line between them.
            let at = task * 2 + part * 8;
            let old = first[at].clone();
            let new = line("task");
            let place = now.iter().position(|text| *text == old);
            let place = place.expect("the line");
            if draw.below(3) == 0 {
                now.insert(place + 1, new.clone());
                hunks.push((None, Some(new)));
            } else {
                now[place].clone_from(&new);
                hunks.push((Some(old), Some(new)));
            }
        }
        let ended = format!("2026-12-14T09:0{task}:00Z");
        row = Some(match row {
            None => Row::new(name.to_string(), &tree(&before), &tree(&now)),
            Some(row) => row.then(&tree(&before), &tree(&now), &ended).edit(|row| {
                row.job().brought = Some((format!("2026-12-14T09:0{task}:05Z"), 0));
                row.commits[1].tree = tree(&now);
            }),
        });
        work.push(hunks);
    }
    let mut row = row.expect("a task");
    let mut acts = Vec::new();
    for _ in 0..=draw.below(6) {
        let mut act = Act::Other;
        match draw.below(6) {
            0 | 1 => {
                let task = draw.below(tasks);
                let whole = draw.below(2) == 0;
                let mut touched = false;
                for (old, new) in work[task].iter().take(if whole { 9 } else { 1 }) {
                    let new = new.as_ref().expect("a new line");
                    if let Some(place) = now.iter().position(|text| text == new) {
                        touched = true;
                        match old {
                            Some(old) => now[place].clone_from(old),
                            None => {
                                now.remove(place);
                            }
                        }
                    }
                }
                if touched {
                    act = Act::PutBack(BTreeSet::from([task]));
                }
            }
            2 => {
                let at = draw.below(now.len());
                now[at] = line("user");
            }
            3 => {
                for text in &mut now {
                    text.insert_str(0, "  ");
                }
            }
            4 => {
                let from = draw.below(now.len());
                let moved = now.remove(from);
                now.insert(draw.below(now.len() + 1), moved);
            }
            _ => {}
        }
        acts.push(act);
        row = row.user(&tree(&now));
    }
    Case { row, acts }
}

/// Every piece of evidence has an act behind it; what was missed is counted.
fn tried(label: &str, seed: u64, cases: usize) -> [usize; 3] {
    let mut draw = Draw::new(seed);
    let cases: Vec<Case> = (0..cases).map(|n| case(n, &mut draw)).collect();
    let bench = Bench::model(label, cases.iter().map(|case| case.row.clone()).collect());
    let looked = bench.look(NOW);
    let mut counts = [0; 3];
    for (case, found) in cases.iter().zip(bench.found(NOW, &looked)) {
        for (task, found) in found.iter().enumerate() {
            let is_back = |act: &Act| matches!(act, Act::PutBack(of) if of.contains(&task));
            let real = case.acts.iter().any(is_back);
            assert!(
                found.looked && found.label.is_some(),
                "{}: {found:?}",
                case.row.name
            );
            assert!(
                found.by.is_none() || real,
                "row {} TK{} of seed {seed}: {found:?} for {:?}",
                case.row.name,
                task + 1,
                case.acts
            );
            counts[0] += usize::from(found.by.is_some());
            counts[1] += usize::from(found.by.is_none() && real);
            counts[2] += 1;
        }
    }
    counts
}

/// T-D2-60: svapna never sees work undone that the user didn't undo.
#[test]
fn t60_random_histories() {
    let [seen, missed, tasks] = tried("d60", 0x5eed_0001, 60);
    println!("{seen} seen and {missed} missed of {tasks} tasks");
    assert!(seen > 10, "{seen} seen, {missed} missed");
}

/// T-D2-60, heavy: many more of them.
#[test]
fn heavy_t60_random_histories() {
    for seed in 1..=10 {
        let [seen, missed, tasks] = tried(&format!("d60h{seed}"), 0x5eed_1000 + seed, 300);
        println!("{seen} seen and {missed} missed of {tasks} tasks");
        assert!(seen > 50, "{seen} seen, {missed} missed");
    }
}
