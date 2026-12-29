//! Random runs: T-i304-45.

use std::collections::BTreeMap;

use serde_json::json;
use svapna_agent::workspace::{BringOutcome, BringTrigger};

use crate::flog::*;
use crate::m::*;
use crate::n_flush::said;

const PATHS: [&str; 8] = [
    ".env",
    "README.md",
    "src/a.txt",
    "src/b.txt",
    "src/c.txt",
    "src/new.txt",
    "sub/d.txt",
    "x/y.txt",
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn path(&mut self) -> &'static str {
        PATHS[usize::try_from(self.below(8)).expect("small")]
    }
}

struct Sim {
    w: W,
    rng: Rng,
    n: u32,
    what: String,
    /// Every line the user ever put in `.env`.
    secrets: Vec<String>,
}

type Files = BTreeMap<String, Vec<u8>>;

impl Sim {
    /// One random edit by `who` in `dir`.
    fn edit(&mut self, dir: &std::path::Path, who: &str) {
        let path = self.rng.path();
        self.n += 1;
        let text = format!("{who} {} line {}\n", self.n, crate::fixture::unique());
        if self.rng.below(4) == 0 && dir.join(path).is_file() {
            rm(&dir.join(path));
            return;
        }
        put(dir, path, &text);
        if who == "user" && path == ".env" {
            self.secrets.push(text.trim().to_owned());
        }
    }

    fn user_edits(&mut self, most: u64) {
        let repo = self.w.lab.repo.clone();
        for _ in 0..self.rng.below(most + 1) {
            self.edit(&repo, "user");
        }
    }

    /// A press that may fail to apply or to flush; `None` when it answered an error, with nothing written or stored.
    fn press(&mut self, choices: &[BringBackChoice], before: &Files) -> Option<BringOutcome> {
        let records = self.w.tasks().len();
        let hooks = if self.rng.below(4) == 0 {
            json!([{ "sub": "apply", "exit": 1 }])
        } else {
            json!([])
        };
        let fails: &[Fail] = match self.rng.below(8) {
            0 => &[Fail::Messages],
            1 => &[Fail::Flush(START)],
            2 => &[Fail::Flush(BROUGHT), Fail::Flush(HELD)],
            _ => &[],
        };
        let spy = self.w.lab.spy(&json!({ "hooks": hooks }));
        let env = self.w.lab.env_with_git(Some(spy.exe.clone()));
        let log = Flog::on(&self.w.lab.home, fails);
        let pressed = self.w.press_with(&env, choices);
        drop(log);
        let what = &self.what;
        let Ok(o) = pressed else {
            assert_eq!(fails.len(), 1, "{what}: {pressed:?}");
            assert_eq!(&self.w.work_snap(), before, "{what}");
            assert_eq!(self.w.tasks().len(), records, "{what}");
            return None;
        };
        if fails.len() == 2 {
            assert_eq!(self.w.repair(), BringOutcome::Nothing, "{what}");
        }
        Some(o)
    }

    /// After any call: what left the folder is backed up, what came is svapna's, nothing is half written, and no secret of the user's is in the copy.
    fn check(&self, before: &Files, tip: &str, o: Option<&BringOutcome>) {
        let what = &self.what;
        let w = &self.w;
        let after = w.work_snap();
        for path in PATHS {
            let (was, is) = (before.get(path), after.get(path));
            if was == is {
                continue;
            }
            if let Some(bytes) = was {
                w.safe(path, bytes, what);
            }
            if let Some(bytes) = is {
                assert_eq!(
                    bytes,
                    &w.form(tip, path),
                    "{what}: {path} is neither version"
                );
            } else {
                assert_eq!(w.in_copy(tip, path), None, "{what}: {path} is gone");
            }
        }
        w.tidy(what);
        for secret in &self.secrets {
            let leaks: Vec<String> = w
                .leaks(secret)
                .into_iter()
                .filter(|l| !l.contains("/backups/"))
                .collect();
            assert!(leaks.is_empty(), "{what}: {secret} in {leaks:?}");
        }
        if let Some(BringOutcome::Brought { chosen, .. }) = o {
            let rec = w.last("broughtBack");
            w.copy_at(
                rec.get("base").and_then(|b| b.as_str()).unwrap_or(tip),
                what,
            );
            let all: Vec<&str> = rec["paths"]
                .as_array()
                .into_iter()
                .chain(rec.get("kept").and_then(|k| k.as_array()))
                .flatten()
                .filter_map(|v| v.as_str())
                .filter(|p| !chosen.kept_hidden.iter().any(|h| h == p))
                .collect();
            w.agree(&all, what);
        } else {
            w.copy_at(tip, what);
        }
    }
}

fn one_run(seed: u64) {
    let w = world_with(&format!("i45x{seed}"), |lab| {
        lab.put("x/y.txt", "start\n");
    });
    let mut sim = Sim {
        w,
        rng: Rng(seed),
        n: 0,
        what: format!("seed {seed}"),
        secrets: Vec::new(),
    };
    said(&sim.w);
    let (git, out) = (sim.w.git_snap(), sim.w.out_snap());
    let ids = [T1, T2, T3];
    let tasks = usize::try_from(sim.rng.below(3)).expect("small") + 1;
    for id in &ids[..tasks] {
        sim.user_edits(2);
        let start = sim.w.open(id);
        let clone = sim.w.clone.clone();
        for _ in 0..=sim.rng.below(4) {
            sim.edit(&clone, "svapna");
        }
        sim.user_edits(2);
        let tip = sim.w.close(id, "done", &start);
        let before = sim.w.work_snap();
        let o = sim.w.bring(BringTrigger::Closed(id));
        sim.check(&before, &tip, Some(&o));
        for step in 0..3 {
            sim.what = format!("seed {seed}, {id}, press {step}");
            let BringOutcome::Held(h) = sim.w.press(&[]) else {
                break;
            };
            let Some(list) = &h.clashes else {
                panic!("{}: {h:?}", sim.what)
            };
            let choices: Vec<BringBackChoice> = list
                .iter()
                .map(|c| choice(c, if sim.rng.below(2) == 0 { Mine } else { Svapna }))
                .collect();
            if sim.rng.below(4) == 0 {
                sim.user_edits(1);
            }
            let before = sim.w.work_snap();
            let records = sim.w.tasks().len();
            let Some(o) = sim.press(&choices, &before) else {
                sim.check(&before, &tip, None);
                continue;
            };
            sim.check(&before, &tip, Some(&o));
            let brought = matches!(o, BringOutcome::Brought { .. });
            if brought && sim.w.kinds()[records..] == ["bringBackStarted", "broughtBack"] {
                match sim.rng.below(3) {
                    0 => {
                        sim.w.cut(records + 1);
                        let mid = sim.w.work_snap();
                        let o = sim.w.repair();
                        sim.check(&mid, &tip, Some(&o));
                    }
                    1 => {
                        sim.w.cut(records + 1);
                        sim.user_edits(1);
                        let mid = sim.w.work_snap();
                        let o = sim.w.repair();
                        for path in PATHS {
                            let Some(bytes) = mid.get(path) else {
                                continue;
                            };
                            let svapnas = sim.w.in_copy(&tip, path).is_some()
                                && *bytes == sim.w.form(&tip, path);
                            if !svapnas {
                                sim.w.safe(path, bytes, &sim.what);
                            }
                        }
                        assert!(!matches!(o, BringOutcome::Nothing), "{}", sim.what);
                        assert_eq!(sim.w.repair(), BringOutcome::Nothing);
                    }
                    _ => {}
                }
            }
        }
    }
    same_snap(&git, &sim.w.git_snap(), &sim.what);
    assert_eq!(sim.w.out_snap(), out, "{}", sim.what);
}

/// T-i304-45: random tasks, edits, choices, failures and cuts never lose a byte of the user's, nor leave a file half written (V4, N1, R1 to R3).
fn t45_seeds(from: u64) {
    let runs = if std::env::var_os("SVAPNA_TESTS_FULL").is_some() {
        50
    } else {
        5
    };
    for seed in 0..runs {
        one_run(from + seed);
    }
}

rows! { t45_seeds:
    t45_random_0(0);
    t45_random_1000(1000);
    t45_random_2000(2000);
    t45_random_3000(3000);
}
