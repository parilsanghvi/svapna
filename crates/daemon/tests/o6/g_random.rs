//! Random scenarios (N1, N2, N5, N7, U4, U6): T-O6-84.

use serde_json::{Value, json};
use svapna_protocol::ReviewLevel;

use crate::l::*;

const SCENARIOS: u64 = 50;
const PR_SCENARIOS: u64 = 10;
const PATHS: [&str; 6] = [
    "src/app.rs",
    "src/util.rs",
    "src/auth/login.rs",
    "tests/a.rs",
    ".husky/pre-commit",
    "README.md",
];

/// `SplitMix64`.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
}

/// Every stored floor, by task.
fn floors(l: &L) -> Vec<(Value, Value)> {
    l.trecs("finished")
        .into_iter()
        .map(|r| (r["taskId"].clone(), r["gate"]["review"].clone()))
        .collect()
}

/// No task is written twice (N7).
#[track_caller]
fn written_once(l: &L, said: &str) {
    let mut seen = Vec::new();
    for task in l.brought().into_iter().flatten() {
        assert!(!seen.contains(&task), "{task} twice\n{said}");
        seen.push(task);
    }
}

async fn close(l: &L, rng: &mut Rng, n: usize) -> String {
    let mut paths: Vec<&str> = PATHS.into_iter().filter(|_| rng.below(3) == 0).collect();
    if paths.is_empty() {
        paths.push(PATHS[0]);
    }
    let parts: Vec<Value> = paths
        .iter()
        .map(|p| sh(&format!("mkdir -p $(dirname {p}); echo step{n} > {p}")))
        .collect();
    let done = rng.below(3) != 0;
    if done {
        l.done(&parts).await;
    } else {
        l.abandoned(&parts).await;
    }
    format!("{} {paths:?}", if done { "done" } else { "abandoned" })
}

async fn answer(l: &L, rng: &mut Rng) -> String {
    let answered = l.trecs("reviewAnswered");
    let pending = l
        .cards()
        .pop()
        .filter(|c| answered.iter().all(|a| a["cardId"] != c["cardId"]));
    let Some(card) = pending else {
        return "no card".to_owned();
    };
    if rng.below(3) == 0 {
        l.keep().await;
        return "keep".to_owned();
    }
    let before = l.brought().len();
    let r = l.bring().await;
    assert_eq!(r["taskIds"], card["taskIds"], "U4: {r}");
    let after = l.brought();
    if r["broughtBack"] == true {
        assert_eq!(after.len(), before + 1);
        assert_eq!(json!(after[before]), card["taskIds"]);
    } else {
        assert_eq!(after.len(), before, "{r}");
    }
    format!("bring {r}")
}

/// T-O6-84: closes, edits, clicks, answers and restarts in random order; after each step nothing above `auto` has reached the folder without a press. Runs the first 10 of 50 seeds, all 50 at full strength.
#[tokio::test]
async fn t84_random_scenarios() {
    let seeds = if full() { SCENARIOS } else { PR_SCENARIOS };
    for seed in 0..seeds {
        let mut rng = Rng(seed);
        let mut l = L::new(&format!("84{seed}")).await;
        let mut said = format!("seed {seed}");
        let mut before: Vec<(Value, Value)> = Vec::new();
        let steps = 4 + rng.below(5);
        for n in 0..usize::try_from(steps).expect("steps") {
            let step = match rng.below(10) {
                0..=3 => close(&l, &mut rng, n).await,
                4 => {
                    let path = PATHS[usize::try_from(rng.below(6)).expect("path")];
                    let level = [
                        ReviewLevel::Auto,
                        ReviewLevel::Approve,
                        ReviewLevel::Inspect,
                    ][usize::try_from(rng.below(3)).expect("level")];
                    let add = rng.below(2) == 0;
                    l.config(|c| {
                        c.review_minimum = level;
                        c.critical_paths.retain(|p| p != path);
                        if add {
                            c.critical_paths.push(path.to_owned());
                        }
                    })
                    .await;
                    format!("config {path} {add} {level:?}")
                }
                5 => {
                    l.user("src/util.rs", &format!("mine {n}\n"));
                    "user edit".to_owned()
                }
                6 => {
                    let r = l.act("bringBack").await;
                    let none = reason(&r) == Some("noTaskToBringBack");
                    assert!(none || r.get("result").is_some(), "{r}\n{said}");
                    format!("click {}", r["result"])
                }
                7 | 8 => answer(&l, &mut rng).await,
                _ => {
                    l = l.restart().await;
                    "restart".to_owned()
                }
            };
            said.push_str(&format!("\n{n}: {step}"));
            l.sweep();
            written_once(&l, &said);
            let now = floors(&l);
            assert_eq!(now[..before.len()], before[..], "S1: {said}");
            before = now;
        }
        l.audit().await;
    }
}
