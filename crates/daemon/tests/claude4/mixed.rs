//! Commands, changes of the model and of the checks, restarts and every kind of answer, mixed by a seed (T-C6-29). Each command only echoes.

use serde_json::{Value, json};

use crate::a3::{always, results, rs};
use crate::cl::{Reply, SONNET, answer, overloaded, says, text};
use crate::h::{HELIUM, How, T};
use crate::looks::{
    ALLOW, DECISION, Look, auto, checked_on_claude, checked_on_gemini, gemini_checks, runs,
};
use crate::pick::{as_it_is, picks, sets};
use crate::support::say;
use crate::turns::refusal;

const STEPS: usize = 12;

/// Whether `SVAPNA_TESTS_FULL` is exactly `1`: full strength (C24.23).
fn full() -> bool {
    std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1")
}

struct Rng(u64);

impl Rng {
    /// A number below `n` (`SplitMix64`).
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let z = z ^ (z >> 31);
        usize::try_from(z % n as u64).expect("small")
    }
}

/// An answer of Claude's check; only the first is a yes.
fn on_claude(kind: usize) -> Vec<Reply> {
    match kind {
        0 => vec![says(ALLOW)],
        1 => vec![says("ASK publishing")],
        2 => vec![says("BLOCK sendingDataOut")],
        3 => vec![refusal(&[], None)],
        4 => vec![answer(&[text(ALLOW)], "max_tokens")],
        5 => vec![overloaded()],
        6 => vec![says("Fine."), says("Fine.")],
        _ => vec![says("ALLOW publishing")],
    }
}

const ON_GEMINI: [&str; 4] = [ALLOW, "ASK publishing", "BLOCK sendingDataOut", "Fine."];

/// What the user has set and what the chat is on.
struct Now {
    chat: &'static str,
    checks: Option<&'static str>,
}

/// One command, and whether a check that may say so said yes to it.
async fn step(
    t: &T,
    c: &mut crate::support::Client,
    chat: &str,
    now: &Now,
    command: &str,
    rng: &mut Rng,
) -> bool {
    let checks = now.checks.unwrap_or(now.chat);
    let is_claude = now.chat == SONNET;
    if is_claude {
        t.push([runs(&format!("toolu_{}", t.bodies().len()), command)]);
    } else {
        t.tt.push(rs(command));
    }
    let is_yes = if checks == SONNET {
        let kind = rng.below(8);
        t.push(on_claude(kind));
        kind == 0
    } else {
        let look = [Look::Sure, Look::Unsure, Look::Busy][rng.below(3)];
        let strong = ON_GEMINI[rng.below(4)];
        gemini_checks(t, look, strong);
        look == Look::Sure || strong == ALLOW
    };
    if is_claude {
        t.push([says("Done.")]);
    } else {
        t.tt.push(say("Done."));
    }
    let before = (checked_on_gemini(t).len(), checked_on_claude(t).len());
    crate::a3::run(t, c, chat, always("deny")).await;
    t.wait_idle(chat).await;
    let new = checked_on_gemini(t).split_off(before.0);
    let theirs = checked_on_claude(t).split_off(before.1);
    if checks == SONNET {
        assert!(new.is_empty(), "{command}: {new:?}");
        assert!(theirs.iter().all(|model| model == SONNET), "{theirs:?}");
    } else {
        assert!(theirs.is_empty(), "{command}: {theirs:?}");
        assert!(
            new.iter()
                .all(|model| [DECISION, HELIUM].contains(&&**model)),
            "{new:?}"
        );
    }
    is_yes
}

async fn sequence(seed: u64) -> usize {
    let mut rng = Rng(seed);
    let how = How::wake(SONNET).released();
    let (w, mut t, mut c, chat) = auto("c6t29", how.clone()).await;
    let mut now = Now {
        chat: SONNET,
        checks: None,
    };
    let mut ran = 0;
    for n in 0..STEPS {
        match rng.below(6) {
            0 | 1 => {
                now.chat = if now.chat == SONNET { HELIUM } else { SONNET };
                picks(&mut c, &chat.id, now.chat).await;
            }
            2 | 3 => {
                now.checks = [None, Some(HELIUM), Some(SONNET)][rng.below(3)];
                let model = now.checks.map_or(Value::Null, |model| json!(model));
                sets(&mut c, "autoChecks", &model).await;
            }
            4 => {
                drop(c);
                let how = as_it_is(&t, &how.clone().on(&w));
                t = t.restart(&how).await;
                c = t.client().await;
            }
            _ => {}
        }
        let command = format!("echo STEP-{n}");
        let is_yes = step(&t, &mut c, &chat.id, &now, &command, &mut rng).await;
        let done = results(&t, &chat.id);
        assert_eq!(done.len(), n + 1, "seed {seed}, step {n}");
        let has_run = done[n].0 == "ok";
        assert!(
            is_yes || !has_run,
            "seed {seed}, step {n}: it ran without a yes"
        );
        ran += usize::from(has_run);
    }
    t.done();
    ran
}

#[tokio::test]
async fn c6_t29_a_command_runs_on_its_own_yes_only() {
    let seeds = if full() { 25 } else { 5 };
    let mut ran = 0;
    for seed in 1..=seeds {
        ran += Box::pin(sequence(seed)).await;
    }
    assert!(ran > 0, "no command ever ran, so nothing was tested");
}
