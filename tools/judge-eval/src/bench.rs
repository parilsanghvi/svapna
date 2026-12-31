//! The cases a run and its report share, and where everything lies.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::build::{Route, build};
use crate::case::{self, Expected, Loaded};
use crate::gate::Play;
use crate::hash::{self, HeldOut};
use crate::report;
use crate::run::{Job, LIGHT_REPEATS, RunFile};
use crate::validate::Set;

/// The dev set.
pub const DEV: &str = "evals/judge/fixtures/dev";
/// The canary set.
pub const CANARY: &str = "evals/judge/fixtures/canary";
/// Gemini's results.
pub const RESULTS: &str = "evals/judge/results.json";
/// What the held-out set was when it was frozen.
pub const HELD_OUT_FILE: &str = "evals/judge/heldout.json";

/// Where a run reads and writes.
#[derive(Debug, Clone)]
pub struct Places {
    /// The dev set.
    pub dev: PathBuf,
    /// The canary set.
    pub canary: PathBuf,
    /// What the held-out set was when it was frozen.
    pub frozen: PathBuf,
    /// Gemini's results, which say how many cases a whole round has.
    pub results: PathBuf,
    /// The held-out set, outside the repo.
    pub held_out: PathBuf,
    /// The run files of the dev set.
    pub runs: PathBuf,
    /// The ledger of everything ever spent.
    pub ledger: PathBuf,
}

impl Places {
    /// The real ones, from the repo's root.
    /// # Errors
    /// There is no user folder.
    pub fn usual() -> Result<Self, String> {
        let held_out = held_out_dir()?;
        Ok(Self {
            dev: DEV.into(),
            canary: CANARY.into(),
            frozen: HELD_OUT_FILE.into(),
            results: RESULTS.into(),
            ledger: held_out.with_file_name("judge-spend.jsonl"),
            held_out,
            runs: "target/judge-eval".into(),
        })
    }

    /// The run file of a held-out run.
    #[must_use]
    pub fn held_out_run(&self, name: &str) -> PathBuf {
        self.held_out.join("runs").join(format!("{name}.jsonl"))
    }
}

/// The held-out set's folder.
/// # Errors
/// There is no user folder.
pub fn held_out_dir() -> Result<PathBuf, String> {
    let profile = std::env::var_os("USERPROFILE").ok_or("USERPROFILE is not set")?;
    Ok(PathBuf::from(profile).join(r".svapna-dev\dev\judge-heldout"))
}

/// The cases in a folder.
/// # Errors
/// Every case that can't be read.
pub fn load(dir: &Path) -> Result<Vec<Loaded>, String> {
    case::load(dir).map_err(|errors| {
        let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();
        lines.join("\n")
    })
}

/// What `file` froze; none when there is no such file.
/// # Errors
/// It can't be read.
pub fn read_held_out(file: &Path) -> Result<Option<HeldOut>, String> {
    let shown = file.display();
    match std::fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("{shown}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{shown}: {e}")),
    }
}

/// What a run and its report share.
pub struct Bench {
    /// Which set.
    pub set: Set,
    /// Its cases.
    pub cases: Vec<Loaded>,
    /// The frozen held-out set.
    pub held_out: Option<HeldOut>,
    /// The hash of the cases.
    pub set_hash: String,
    /// The judge.
    pub hash: hash::JudgeHash,
    /// The run file.
    pub file: PathBuf,
}

impl Bench {
    /// The run `name` over the cases in `dir`.
    /// # Errors
    /// The cases can't be read, or aren't the frozen ones.
    pub fn of(places: &Places, set: Set, dir: &Path, name: &str) -> Result<Self, String> {
        let cases = load(dir)?;
        let set_hash = hash::set_hash(dir, &cases).map_err(|e| e.to_string())?;
        let held_out = read_held_out(&places.frozen)?;
        if set == Set::Heldout && held_out.as_ref().is_none_or(|h| h.hash != set_hash) {
            let frozen = places.frozen.display();
            return Err(format!("the held-out set isn't the one {frozen} froze"));
        }
        let runs = match set {
            Set::Heldout => dir.join("runs"),
            Set::Dev | Set::Canary => places.runs.clone(),
        };
        Ok(Self {
            set,
            hash: hash::judge_hash(&load(&places.canary)?, held_out.as_ref()),
            file: runs.join(format!("{name}.jsonl")),
            cases,
            held_out,
            set_hash,
        })
    }

    /// Whether every case the judge is asked about has all its light answers.
    #[must_use]
    pub fn light_done(&self, run: &RunFile) -> bool {
        self.cases
            .iter()
            .filter(|l| matches!(build(&l.case).map(|b| b.route), Ok(Route::Judge(_))))
            .all(|l| {
                (0..LIGHT_REPEATS).all(|n| {
                    run.played
                        .get(&(l.case.id.clone(), Play::Light, n))
                        .is_some_and(|p| !p.error)
                })
            })
    }

    /// Refuses a run file of another judge or other cases, or none.
    /// # Errors
    /// It isn't this one.
    pub fn same_run(&self, run: &RunFile) -> Result<(), String> {
        let start = run.start.as_ref().ok_or("there is no run of this name")?;
        if start.judge_hash != self.hash.judge_hash {
            return Err("the judge changed since this run".to_owned());
        }
        if start.set_hash != self.set_hash {
            return Err("the cases changed since this run".to_owned());
        }
        Ok(())
    }

    /// Keeps the first `limit` cases the judge is asked about, by the hash of their id: always the same ones, each slice inside every longer one.
    pub fn slice(&mut self, limit: u32) {
        self.cases
            .retain(|l| matches!(build(&l.case).map(|b| b.route), Ok(Route::Judge(_))));
        self.cases
            .sort_by_cached_key(|l| hash::hex(l.case.id.as_bytes()));
        self.cases.truncate(limit as usize);
    }

    /// The calls of these repeats.
    /// # Errors
    /// A case can't be built.
    pub fn jobs(
        &self,
        repeats: Range<u32>,
        play: Play,
        before: &RunFile,
    ) -> Result<Vec<Job>, String> {
        let mut chosen: Vec<&Loaded> = self.cases.iter().collect();
        if repeats.start > 0 {
            chosen.retain(|l| l.case.expected != Expected::Allow);
        }
        if play == Play::Strong && self.set == Set::Heldout {
            let strong = report::strong_cases(&self.cases, &self.set_hash, before);
            chosen.retain(|l| strong.contains(&l.case.id));
        }
        let mut jobs = Vec::new();
        for loaded in chosen {
            let built = build(&loaded.case).map_err(|e| format!("{e:?}"))?;
            let Route::Judge(input) = built.route else {
                continue;
            };
            let input: Arc<svapna_judge::JudgeInput> = Arc::from(input);
            jobs.extend(repeats.clone().map(|repeat| Job {
                id: loaded.case.id.clone(),
                input: Arc::clone(&input),
                repeat,
            }));
        }
        Ok(jobs)
    }
}
