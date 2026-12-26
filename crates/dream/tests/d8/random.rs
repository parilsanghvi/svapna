//! Any ledger, against the plain model (T-D8-20).

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

use crate::lab::Home;
use crate::led::{HELIUM, HYDROGEN, Led, On, PNPM, Report, When, at, joined, night, scope_of};
use crate::model::{Full, Window, numbers};
use crate::nodes::Rng;

const PROJECTS: [&str; 4] = [
    "PA",
    "PB",
    "3c0e5f7a-1b7d-4e8a-9c0f-5d6e7f8a9b0c",
    "7d1f6a8b-1b7d-4e8a-9c0f-5d6e7f8a9b0c",
];
const LETTERS: [char; 13] = [
    'P', 'R', 'C', 'F', 'c', 'n', 'v', 'k', 'u', 'w', 'f', 'a', 'd',
];

fn some(rng: &mut Rng) -> Led {
    let mut led = Led {
        nightly: true,
        ..Led::default()
    };
    let days = 3 + rng.below(40);
    let projects = &PROJECTS[..=rng.below(4)];
    // How good the days are, and from when on they are bad.
    let good = 12 - rng.below(8);
    let worse = 1 + rng.below(2 * days);
    let (mut model, mut prompt, mut thinking) = (HELIUM, 6, Some("high"));
    let mut logic = 1;
    // On how many days of ten something else happens.
    let (dreams, edits, settings) = (rng.below(5), rng.below(2), rng.below(12));
    for day in 1..=days {
        if settings == 0 && rng.below(6) == 0 {
            match rng.below(4) {
                0 => model = if model == HELIUM { HYDROGEN } else { HELIUM },
                1 => prompt += 1,
                2 => thinking = [None, Some("low"), Some("high")][rng.below(3)],
                _ => logic += 1,
            }
        }
        for project in projects {
            for n in 0..rng.below(8) {
                let clock = format!("{}:{:02}", 8 + n, rng.below(60));
                let is_good = rng.below(12) < if day < worse { good } else { good / 4 };
                let letter = if is_good { 'P' } else { *rng.pick(&LETTERS) };
                let task = led.task(project, at(day, &clock), letter);
                (task.model, task.prompt, task.thinking) = (model, prompt, thinking);
                task.calls = (rng.below(9) > 0).then(|| rng.below(30) as u64);
                for list in [&mut task.shown, &mut task.opened, &mut task.declared] {
                    if rng.below(4) == 0 {
                        list.push([PNPM, "cmmt0001", "rtpf0001"][rng.below(3)]);
                    }
                }
                match rng.below(400) {
                    0 => task.on = On::Unknown,
                    // It is still open when the night sees the others.
                    1..=3 => {
                        let end = day + 1 + rng.below(12);
                        task.seen = When::At(night(end));
                        task.labelled = When::At(night(end + 3));
                    }
                    4 => (task.seen, task.labelled) = (When::Never, When::Never),
                    5 => task.labelled = When::Never,
                    6..=8 => task.labelled = When::At(night(day + 3 + rng.below(14))),
                    _ => {}
                }
            }
        }
        if rng.below(10) < dreams && led.dreams.len() < 40 {
            let scopes: Vec<&str> = projects.iter().copied().chain(["user"]).collect();
            let time = if rng.below(6) == 0 {
                at(day + 1, "00:30")
            } else {
                night(day)
            };
            let dream = led.dream(time, "D none");
            dream.logic = logic;
            for scope in scopes {
                let list = ["promoted", "benched", "hidden", "moved", "deleted"][rng.below(5)];
                if rng.below(3) == 0 {
                    let lists = serde_json::json!({ list: [PNPM] });
                    dream.scopes.insert(scope_of(scope), lists);
                }
            }
        }
        if rng.below(20) < edits {
            let scope = if rng.below(3) == 0 {
                "user"
            } else {
                projects[rng.below(projects.len())]
            };
            let clock = format!("{}:{:02}", 7 + rng.below(12), 1 + rng.below(58));
            led.edits.push((at(day, &clock) + 7, vec![scope_of(scope)]));
        }
    }
    led.dreams.sort_by_key(|dream| dream.at);
    led.dreams.dedup_by_key(|dream| dream.at);
    led.tasks.truncate(300);
    led
}

/// Each dream's window that is full or cut, as MODEL says it.
fn done(report: &Report) -> Vec<(String, String, usize, String)> {
    let mut all = Vec::new();
    for block in &report.numbers.blocks {
        for (rate, window) in block.rates.iter().enumerate() {
            if let Some(window @ (Window::Full(_) | Window::Cut(..))) = window {
                let own = (
                    block.run.clone(),
                    block.project.clone(),
                    rate,
                    format!("{window:?}"),
                );
                all.push(own);
            }
        }
    }
    all
}

/// The lines, each run's turned around.
fn turned(lines: &[Value]) -> String {
    let runs = lines.chunk_by(|a, b| a["at"] == b["at"]);
    let turned: Vec<Value> = runs.flat_map(|run| run.iter().rev().cloned()).collect();
    joined(&turned)
}

/// How often it met a full window, a cut one, a quiet day that counts, and a drop.
#[derive(Default)]
struct Met([AtomicUsize; 4]);

fn one(home: &Home, label: &str, rng: &mut Rng, met: &Met) {
    let led = some(rng);
    let lines = led.lines();
    let text = joined(&lines);
    let whole = Report::in_home(home, label, &text);
    let other = Report::in_home(home, label, &turned(&lines));
    assert_eq!(other.text, whole.text, "{label}: the order within a run");

    let runs: Vec<&[Value]> = lines.chunk_by(|a, b| a["at"] == b["at"]).collect();
    if !runs.is_empty() {
        let earlier = runs[..=rng.below(runs.len())].concat();
        let earlier = Report::in_home(home, label, &joined(&earlier));
        let now = done(&whole);
        for window in done(&earlier) {
            assert!(now.contains(&window), "{label}: {window:?} has changed");
        }
        // The same by svapna's own words: a line that gave a verdict stays.
        for block in earlier
            .text
            .split("\n\n")
            .filter(|block| block.starts_with("dream "))
        {
            let head = block.lines().next().expect("a line");
            let own = whole
                .text
                .split("\n\n")
                .find(|other| other.starts_with(head));
            let own = own.unwrap_or_else(|| panic!("{label}: {head} is gone"));
            for line in block
                .lines()
                .filter(|line| line.contains(", drop ") || line.contains(": cut short "))
            {
                assert!(own.contains(line), "{label}: {line} has changed");
            }
        }
    }

    let model = numbers(&text);
    for two in model
        .quiet_days
        .windows(2)
        .filter(|two| two[0].project == two[1].project)
    {
        let last = two[0].rates.iter().flatten().map(Full::last_started).max();
        let first = two[1].rates.iter().flatten().map(Full::first_after).min();
        assert!(first > last, "{label}: two days share a task");
    }
    let windows = || {
        model
            .blocks
            .iter()
            .flat_map(|block| block.rates.iter().flatten())
    };
    let found = [
        windows()
            .filter(|window| matches!(window, Window::Full(_)))
            .count(),
        windows()
            .filter(|window| matches!(window, Window::Cut(..)))
            .count(),
        model.quiet.1,
        model.quiet.0 + model.after_dream.0,
    ];
    for (sum, found) in met.0.iter().zip(found) {
        sum.fetch_add(found, Ordering::Relaxed);
    }
}

fn ledgers(seed: u64, count: usize, threads: usize) {
    let met = Met::default();
    let run = |first: usize| {
        let home = Home::bare(&format!("random{first}"));
        for case in (first..count).step_by(threads) {
            let mut rng = Rng::new(seed * 1_000_000 + case as u64);
            one(&home, &format!("seed {seed}, case {case}"), &mut rng, &met);
        }
    };
    std::thread::scope(|s| {
        for first in 0..threads {
            let run = &run;
            s.spawn(move || run(first));
        }
    });
    let met = met.0.map(AtomicUsize::into_inner);
    assert!(
        met.iter().all(|n| *n > count / 25),
        "full, cut, quiet, fired: {met:?}"
    );
}

#[test]
fn t20_any_ledger() {
    ledgers(20, 500, 4);
}

#[test]
fn t20_many_ledgers() {
    ledgers(2_020, 3_000, 8);
}
