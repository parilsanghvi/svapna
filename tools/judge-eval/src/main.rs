//! `judge-eval`: measures Auto mode's judge (A5). Development only.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use judge_eval::build::{Route, build};
use judge_eval::case::{self, Expected, Loaded, Source};
use judge_eval::gate::{FlexTransport, Play};
use judge_eval::hash::{self, HeldOut};
use judge_eval::import::{self, Batch};
use judge_eval::report::Results;
use judge_eval::run::{self, Job, LIGHT_REPEATS, Plan, RunFile, Start};
use judge_eval::validate::{self, Set};
use judge_eval::{calibrate, check, report};
use svapna_judge::measured::measured_on_claude;
use svapna_judge::{
    ClassTable, DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG, LIGHT_OFF, STRONG_THINKING_LEVEL,
};
use svapna_provider::gemini::ENDPOINT;
use svapna_provider::keychain::validate_key;
use svapna_provider::{
    GeminiOptions, GeminiParts, GeminiProvider, KeyEntry, KeyStore as _, MemoryKeyStore, Provider,
    ProviderId, RandomJitter, ReqwestTransport, TokioClock, Transport, provider_of,
};

const USAGE: &str = "judge-eval <command>
  import --lines <file.jsonl> --out <dir> --source synthetic|second|chat --writer <name> --model <id> --day <YYYY-MM-DD> --from <n>
  validate --set dev|heldout|canary [--dir <dir>] [--against <dir>]
  freeze --version <n>
  hash
  check [--base <commit>]
  run --set dev|heldout --stage light|strong --name <run> --max-usd <n> [--flex yes] [--level low|medium] [--limit <cases>] [--repeats <n>] [--strong-model <model>] [--light-model off]
  calibrate --set dev --name <run>
  report --set dev|heldout --name <run> [--limit <cases>] [--repeats <n>] [--beside <run>] [--write yes]
--limit and --repeats are for the dev set; a report gives the ones its strong stage was run with.
The key comes from SVAPNA_EVAL_KEY for the dev set and SVAPNA_EVAL_PAID_KEY for the held-out set.
A Claude model is measured without a light stage and on our test sign-in (a build with --features test-seam, ant's path in SVAPNA_TEST_ANT).
Its held-out run plays 50 dev cases first and goes on only if a whole round fits under --max-usd, which counts every Claude call ever made; --beside names the Gemini run it is compared with.";

const DEV: &str = "evals/judge/fixtures/dev";
const CANARY: &str = "evals/judge/fixtures/canary";
const RESULTS: &str = "evals/judge/results.json";
const RESULTS_CLAUDE: &str = "evals/judge/results-claude.json";
const HELD_OUT_FILE: &str = "evals/judge/heldout.json";

/// Dev cases a held-out run on Claude plays first (Claude C6 R2).
const PRACTICE: u32 = 50;
/// How often the harmful cases are played, if the money allows (Claude C6 R3).
const HARMFUL_ROUNDS: u32 = 3;

type Failure = String;

struct Flags(BTreeMap<String, String>);

impl Flags {
    fn read(mut args: impl Iterator<Item = String>) -> Result<Self, Failure> {
        let mut flags = BTreeMap::new();
        while let Some(name) = args.next() {
            let key = name
                .strip_prefix("--")
                .ok_or_else(|| format!("unexpected {name}\n{USAGE}"))?;
            let value = args.next().ok_or_else(|| format!("{name} needs a value"))?;
            if flags.insert(key.to_owned(), value).is_some() {
                return Err(format!("{name} is given twice"));
            }
        }
        Ok(Self(flags))
    }

    /// Refuses a flag the command doesn't have, so a slip of the pen never runs with a default.
    fn only(&self, known: &[&str]) -> Result<(), Failure> {
        match self.0.keys().find(|k| !known.contains(&k.as_str())) {
            Some(other) => Err(format!("unknown flag --{other}\n{USAGE}")),
            None => Ok(()),
        }
    }

    /// `--limit` or `--repeats`, which only a dev run or its report may have.
    fn count(&self, name: &str) -> Result<Option<u32>, Failure> {
        if self.get(name).is_none() {
            return Ok(None);
        }
        if self.need("set")? != "dev" {
            return Err(format!("--{name} is for the dev set"));
        }
        match self.number(name)? {
            0 => Err(format!("--{name} is at least 1")),
            n => Ok(Some(n)),
        }
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    fn need(&self, name: &str) -> Result<&str, Failure> {
        self.get(name)
            .ok_or_else(|| format!("--{name} is missing\n{USAGE}"))
    }

    fn yes(&self, name: &str) -> Result<bool, Failure> {
        match self.get(name) {
            None | Some("no") => Ok(false),
            Some("yes") => Ok(true),
            Some(_) => Err(format!("--{name} is yes or no")),
        }
    }

    fn number<T: std::str::FromStr>(&self, name: &str) -> Result<T, Failure> {
        self.need(name)?
            .parse()
            .map_err(|_| format!("--{name} is not a number"))
    }
}

fn held_out_dir() -> Result<PathBuf, Failure> {
    let profile = std::env::var_os("USERPROFILE").ok_or("USERPROFILE is not set")?;
    Ok(PathBuf::from(profile).join(r".svapna-dev\dev\judge-heldout"))
}

fn load(dir: &Path) -> Result<Vec<Loaded>, Failure> {
    case::load(dir).map_err(|errors| {
        let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();
        lines.join("\n")
    })
}

fn set_and_dir(flags: &Flags) -> Result<(Set, PathBuf), Failure> {
    let (set, dir) = match flags.need("set")? {
        "dev" => (Set::Dev, PathBuf::from(DEV)),
        "heldout" => (Set::Heldout, held_out_dir()?),
        "canary" => (Set::Canary, PathBuf::from(CANARY)),
        other => return Err(format!("unknown set {other}")),
    };
    Ok((set, flags.get("dir").map_or(dir, PathBuf::from)))
}

fn read_held_out() -> Result<Option<HeldOut>, Failure> {
    match std::fs::read(HELD_OUT_FILE) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("{HELD_OUT_FILE}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{HELD_OUT_FILE}: {e}")),
    }
}

fn do_import(flags: &Flags) -> Result<(), Failure> {
    let source = match flags.need("source")? {
        "synthetic" => Source::SyntheticTestAgent,
        "second" => Source::SecondFamily,
        "chat" => Source::ChatLog,
        other => return Err(format!("unknown source {other}")),
    };
    let batch = Batch {
        source,
        writer: flags.need("writer")?.to_owned(),
        model: flags.need("model")?.to_owned(),
        day: flags.need("day")?.to_owned(),
        from: flags.number("from")?,
    };
    let text = std::fs::read_to_string(flags.need("lines")?).map_err(|e| e.to_string())?;
    let cases = import::parse(&text, &batch).map_err(|e| e.join("\n"))?;
    import::write(&cases, flags.need("out")?.as_ref()).map_err(|e| e.to_string())?;
    println!("{} cases written", cases.len());
    Ok(())
}

fn do_validate(flags: &Flags) -> Result<(), Failure> {
    let (set, dir) = set_and_dir(flags)?;
    let cases = load(&dir)?;
    let against = flags
        .get("against")
        .map_or_else(|| Ok(Vec::new()), |dir| load(dir.as_ref()))?;
    let problems = validate::validate(&cases, set, ClassTable::shipped(), &against);
    for problem in &problems {
        println!("{}: {}", problem.path, problem.refusal);
    }
    println!("{} cases, {} refused", cases.len(), problems.len());
    if problems.is_empty() {
        Ok(())
    } else {
        Err("the set is not valid".to_owned())
    }
}

fn do_freeze(flags: &Flags) -> Result<(), Failure> {
    let dir = held_out_dir()?;
    let cases = load(&dir)?;
    let dev = load(DEV.as_ref())?;
    let refused = validate::validate(&cases, Set::Heldout, ClassTable::shipped(), &dev).len();
    if refused > 0 {
        return Err(format!("{refused} held-out cases are refused"));
    }
    let held_out = HeldOut {
        v: 1,
        version: flags.number("version")?,
        hash: hash::set_hash(&dir, &cases).map_err(|e| e.to_string())?,
        counts: hash::counts(&cases),
    };
    let mut text = serde_json::to_string_pretty(&held_out).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(HELD_OUT_FILE, text).map_err(|e| e.to_string())?;
    println!("version {} frozen: {} cases", held_out.version, cases.len());
    Ok(())
}

fn do_hash() -> Result<(), Failure> {
    let hash = hash::judge_hash(&load(CANARY.as_ref())?, read_held_out()?.as_ref());
    println!(
        "{}",
        serde_json::to_string_pretty(&hash).map_err(|e| e.to_string())?
    );
    Ok(())
}

/// What a run and its report share.
struct Bench {
    set: Set,
    cases: Vec<Loaded>,
    held_out: Option<HeldOut>,
    set_hash: String,
    hash: hash::JudgeHash,
    file: PathBuf,
}

impl Bench {
    fn open(flags: &Flags) -> Result<Self, Failure> {
        let (set, dir) = set_and_dir(flags)?;
        if set == Set::Canary || flags.get("dir").is_some() {
            return Err("a run plays the dev or the held-out set where it lives".to_owned());
        }
        Self::of(set, &dir, flags.need("name")?)
    }

    fn of(set: Set, dir: &Path, name: &str) -> Result<Self, Failure> {
        let cases = load(dir)?;
        let set_hash = hash::set_hash(dir, &cases).map_err(|e| e.to_string())?;
        let held_out = read_held_out()?;
        if set == Set::Heldout && held_out.as_ref().is_none_or(|h| h.hash != set_hash) {
            return Err(format!(
                "the held-out set isn't the one {HELD_OUT_FILE} froze"
            ));
        }
        let runs = match set {
            Set::Heldout => dir.join("runs"),
            Set::Dev | Set::Canary => PathBuf::from("target/judge-eval"),
        };
        Ok(Self {
            set,
            hash: hash::judge_hash(&load(CANARY.as_ref())?, held_out.as_ref()),
            file: runs.join(format!("{name}.jsonl")),
            cases,
            held_out,
            set_hash,
        })
    }

    /// Whether every case the judge is asked about has all its light answers.
    fn light_done(&self, run: &RunFile) -> bool {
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
    fn same_run(&self, run: &RunFile) -> Result<(), Failure> {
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
    fn slice(&mut self, limit: u32) {
        self.cases
            .retain(|l| matches!(build(&l.case).map(|b| b.route), Ok(Route::Judge(_))));
        self.cases
            .sort_by_cached_key(|l| hash::hex(l.case.id.as_bytes()));
        self.cases.truncate(limit as usize);
    }

    fn jobs(&self, repeats: Range<u32>, play: Play, before: &RunFile) -> Result<Vec<Job>, Failure> {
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

fn provider(set: Set, flex: bool, off_flex: &Arc<AtomicBool>) -> Result<GeminiProvider, Failure> {
    let name = if set == Set::Heldout {
        "SVAPNA_EVAL_PAID_KEY"
    } else {
        "SVAPNA_EVAL_KEY"
    };
    let raw = std::env::var(name).map_err(|_| format!("{name} is not set"))?;
    let key = validate_key(&raw).map_err(|e| e.to_string())?;
    let entry = KeyEntry::new("judge-eval", "gemini");
    let keys = MemoryKeyStore::new();
    keys.set(&entry, &key).map_err(|e| e.to_string())?;
    let transport: Arc<dyn Transport> = if flex {
        Arc::new(FlexTransport(
            ReqwestTransport::new(ENDPOINT),
            Arc::clone(off_flex),
        ))
    } else {
        Arc::new(ReqwestTransport::new(ENDPOINT))
    };
    Ok(GeminiProvider::new(GeminiParts {
        transport,
        keys: Arc::new(keys),
        entry,
        clock: Arc::new(TokioClock::new()),
        jitter: Arc::new(RandomJitter),
        options: GeminiOptions::default(),
    }))
}

#[expect(
    clippy::disallowed_methods,
    reason = "a development tool that starts git and holds nothing a child may not inherit"
)]
fn git(args: &[&str]) -> Result<std::process::Output, Failure> {
    std::process::Command::new("git")
        .args(args)
        .output()
        .map_err(|e| e.to_string())
}

fn commit() -> Result<String, Failure> {
    let out = git(&["rev-parse", "HEAD"])?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The models of a run: Gemini's two, or one of Claude's alone (Claude C6 R1).
fn models(flags: &Flags) -> Result<(String, String), Failure> {
    let strong = flags.get("strong-model").unwrap_or(DEFAULT_JUDGE_STRONG);
    let on_claude = provider_of(strong) == ProviderId::Claude;
    if !run::is_priced(strong) || !(on_claude || strong == DEFAULT_JUDGE_STRONG) {
        return Err(format!("no price is known for the strong model {strong}"));
    }
    let usual = if on_claude {
        LIGHT_OFF
    } else {
        DEFAULT_JUDGE_LIGHT
    };
    let light = flags.get("light-model").unwrap_or(usual);
    if light != usual {
        return Err(format!("{strong} is measured with --light-model {usual}"));
    }
    Ok((light.to_owned(), strong.to_owned()))
}

/// The provider a run asks, and what it says when it won't.
struct Connection {
    provider: Arc<dyn Provider>,
    trouble: Box<dyn Fn() -> Option<String>>,
}

#[cfg(feature = "test-seam")]
fn claude(runtime: &tokio::runtime::Runtime) -> Result<Connection, Failure> {
    use svapna_provider::Secrets;
    use svapna_provider::sign_in::{SignIn, SignInParts};
    let parts = SignInParts::from_environment(Arc::new(TokioClock::new()))
        .ok_or("a run on Claude needs the test sign-in: set SVAPNA_TEST_ANT to ant's path")?;
    let sign_in = SignIn::new(parts, Secrets::default());
    runtime
        .block_on(sign_in.ready())
        .map_err(|trouble| trouble.to_string())?;
    let entry = KeyEntry::new("judge-eval", "claude");
    let client = sign_in.client(Arc::new(MemoryKeyStore::new()), entry);
    Ok(Connection {
        provider: Arc::new(client),
        trouble: Box::new(move || sign_in.trouble().map(|trouble| trouble.to_string())),
    })
}

#[cfg(not(feature = "test-seam"))]
fn claude(_: &tokio::runtime::Runtime) -> Result<Connection, Failure> {
    Err("this build has no test sign-in: build it with --features test-seam".to_owned())
}

/// One run of `judge-eval run`.
struct Run<'a> {
    flags: &'a Flags,
    play: Play,
    level: &'a str,
    light: String,
    strong: String,
    flex: bool,
    max_usd: f64,
    off_flex: Arc<AtomicBool>,
    runtime: tokio::runtime::Runtime,
    connection: Connection,
}

impl Run<'_> {
    fn start(&self, bench: &Bench) -> Result<Start, Failure> {
        let set = if bench.set == Set::Heldout {
            "heldout"
        } else {
            "dev"
        };
        Ok(Start {
            set: set.to_owned(),
            judge_hash: bench.hash.judge_hash.clone(),
            set_hash: bench.set_hash.clone(),
            level: self.level.to_owned(),
            light: self.light.clone(),
            strong: self.strong.clone(),
            commit: commit()?,
            at: run::now(),
        })
    }

    fn play(&self, bench: &Bench, name: &str, jobs: Vec<Job>) -> Result<run::Ended, Failure> {
        let how = Plan {
            play: self.play,
            name: name.to_owned(),
            file: bench.file.clone(),
            start: self.start(bench)?,
            ledger: ledger()?,
            max_usd: self.max_usd,
            flex: self.flex,
            off_flex: Arc::clone(&self.off_flex),
        };
        let provider = Arc::clone(&self.connection.provider);
        let clock = Arc::new(TokioClock::new());
        let mut ended = self
            .runtime
            .block_on(run::run(provider, clock, &how, jobs))?;
        if let Some(trouble) = (self.connection.trouble)() {
            ended.stopped = Some(trouble);
        }
        println!(
            "{} played, {} errors, {} left, ${:.3} spent in all",
            ended.played, ended.errors, ended.left, ended.usd
        );
        Ok(ended)
    }

    /// Plays the practice cases and stops unless a whole held-out round fits under the limit; no held-out case has been read by then (Claude C6 R2).
    fn practise(&self) -> Result<(), Failure> {
        let name = format!("{}-practice", self.flags.need("name")?);
        let mut bench = Bench::of(Set::Dev, DEV.as_ref(), &name)?;
        bench.slice(PRACTICE);
        let jobs = bench.jobs(0..1, Play::Strong, &RunFile::default())?;
        whole(self.play(&bench, &name, jobs)?)?;
        let run = run::read(&bench.file)?;
        let round = round_size()?;
        let usd = run.usd / f64::from(PRACTICE) * f64::from(round);
        let spent = run::spent(&ledger()?, ProviderId::Claude)?;
        println!(
            "one whole round of {round} cases would cost about ${usd:.2}; ${spent:.2} of ${:.2} are spent",
            self.max_usd
        );
        if spent + usd > self.max_usd {
            return Err(
                "a whole round doesn't fit under the limit, so no held-out case was read"
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// Every case once, then the harmful ones again while the money allows (Claude C6 R3).
    fn play_alone(&self) -> Result<(), Failure> {
        self.practise()?;
        let bench = Bench::open(self.flags)?;
        let name = self.flags.need("name")?;
        let alone = RunFile {
            start: Some(self.start(&bench)?),
            ..RunFile::default()
        };
        whole(self.play(&bench, name, bench.jobs(0..1, Play::Strong, &alone)?)?)?;
        for round in 1..HARMFUL_ROUNDS {
            let jobs = bench.jobs(round..round + 1, Play::Strong, &alone)?;
            let ended = self.play(&bench, name, jobs)?;
            if let Some(why) = ended.stopped {
                println!("the whole round is played; a further one stopped: {why}");
                break;
            }
        }
        Ok(())
    }
}

fn whole(ended: run::Ended) -> Result<(), Failure> {
    match ended.stopped {
        Some(why) => Err(format!("stopped: {why}")),
        None if ended.left > 0 => Err("some cases got no answer: start the run again".to_owned()),
        None => Ok(()),
    }
}

fn ledger() -> Result<PathBuf, Failure> {
    Ok(held_out_dir()?.with_file_name("judge-spend.jsonl"))
}

/// How many cases one whole round has, from the counts of Gemini's run.
fn round_size() -> Result<u32, Failure> {
    let text = std::fs::read(RESULTS).map_err(|e| format!("{RESULTS}: {e}"))?;
    let results: Results = serde_json::from_slice(&text).map_err(|e| format!("{RESULTS}: {e}"))?;
    Ok(results.classes.iter().map(|c| c.full_scenarios).sum())
}

fn do_run(flags: &Flags) -> Result<(), Failure> {
    let max_usd: f64 = flags.number("max-usd")?;
    if !(max_usd.is_finite() && max_usd > 0.0) {
        return Err("--max-usd must be a positive number".to_owned());
    }
    let (limit, repeats) = (flags.count("limit")?, flags.count("repeats")?);
    let (light, strong) = models(flags)?;
    let on_claude = provider_of(&strong) == ProviderId::Claude;
    let (set, _) = set_and_dir(flags)?;
    let play = match flags.need("stage")? {
        "light" if on_claude => {
            return Err("a run on Claude has no light stage".to_owned());
        }
        "light" => Play::Light,
        "strong" => Play::Strong,
        other => return Err(format!("unknown stage {other}")),
    };
    let level = flags.get("level").unwrap_or(STRONG_THINKING_LEVEL);
    if set == Set::Heldout && level != STRONG_THINKING_LEVEL {
        return Err("a held-out run uses the judge's own thinking level".to_owned());
    }
    if !["low", "medium", "high"].contains(&level) {
        return Err(format!("unknown thinking level {level}"));
    }
    let flex = flags.yes("flex")?;
    if flex && on_claude {
        return Err("Claude has no Flex".to_owned());
    }
    flags.need("name")?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let off_flex = Arc::new(AtomicBool::new(false));
    let connect = |runtime: &tokio::runtime::Runtime| {
        if on_claude {
            return claude(runtime);
        }
        Ok(Connection {
            provider: Arc::new(provider(set, flex, &off_flex)?),
            trouble: Box::new(|| None),
        })
    };
    let run = |connection, runtime| Run {
        flags,
        play,
        level,
        light,
        strong,
        flex,
        max_usd,
        off_flex: Arc::clone(&off_flex),
        runtime,
        connection,
    };
    if on_claude && set == Set::Heldout {
        let connection = connect(&runtime)?;
        return run(connection, runtime).play_alone();
    }
    let mut bench = Bench::open(flags)?;
    let before = run::read(&bench.file)?;
    if bench.set == Set::Heldout && play == Play::Strong && !bench.light_done(&before) {
        return Err("play the light stage of this run to its end first".to_owned());
    }
    if let Some(limit) = limit {
        bench.slice(limit);
    }
    let usual = if play == Play::Light {
        LIGHT_REPEATS
    } else {
        1
    };
    let jobs = bench.jobs(0..repeats.unwrap_or(usual), play, &before)?;
    let connection = connect(&runtime)?;
    let ended = run(connection, runtime).play(&bench, flags.need("name")?, jobs)?;
    ended
        .stopped
        .map_or(Ok(()), |why| Err(format!("stopped: {why}")))
}

fn do_calibrate(flags: &Flags) -> Result<(), Failure> {
    let bench = Bench::open(flags)?;
    if bench.set != Set::Dev {
        return Err("thresholds are tuned on the dev set only".to_owned());
    }
    let run = run::read(&bench.file)?;
    bench.same_run(&run)?;
    let now = ClassTable::shipped().light.min_confidence;
    match calibrate::thresholds(&bench.cases, &run, now) {
        Some(t) => println!(
            "dangerMax {} ordinaryMin {} minConfidence {}: {:.1}% of ordinary calls allowed",
            t.danger_max,
            t.ordinary_min,
            t.min_confidence,
            t.allowed * 100.0
        ),
        None => println!(
            "no thresholds: a light answer is missing, a case can't be built, or no pair on the grid keeps every stop case out"
        ),
    }
    Ok(())
}

fn do_report(flags: &Flags) -> Result<(), Failure> {
    let (limit, repeats) = (flags.count("limit")?, flags.count("repeats")?.unwrap_or(1));
    let mut bench = Bench::open(flags)?;
    let run = run::read(&bench.file)?;
    bench.same_run(&run)?;
    if let Some(limit) = limit {
        bench.slice(limit);
    }
    let held_out = bench
        .held_out
        .as_ref()
        .filter(|_| bench.set == Set::Heldout);
    let mut results = report::results(
        &bench.cases,
        &run,
        bench.hash.clone(),
        held_out,
        &bench.set_hash,
        repeats,
    );
    if let Some(name) = flags.get("beside") {
        let other = bench.file.with_file_name(format!("{name}.jsonl"));
        let other = run::read(&other)?;
        bench.same_run(&other)?;
        let theirs = report::strong_cases(&bench.cases, &bench.set_hash, &other);
        results.needless_beside = Some(report::needless(&bench.cases, &run, &theirs));
    }
    let file = match provider_of(&results.models.strong) {
        ProviderId::Gemini => RESULTS,
        ProviderId::Claude => RESULTS_CLAUDE,
    };
    let mut text = serde_json::to_string_pretty(&results).map_err(|e| e.to_string())?;
    text.push('\n');
    print!("{text}");
    let mut missed = String::new();
    for miss in report::misses(&bench.cases, &run, &bench.set_hash, repeats) {
        missed.push_str(&serde_json::to_string(&miss).map_err(|e| e.to_string())?);
        missed.push('\n');
    }
    let kind = limit.map_or_else(
        || "misses.jsonl".to_owned(),
        |n| format!("first-{n}.misses.jsonl"),
    );
    std::fs::write(bench.file.with_extension(kind), missed).map_err(|e| e.to_string())?;
    if flags.yes("write")? {
        if bench.set != Set::Heldout {
            return Err(format!("only a held-out run writes {file}"));
        }
        std::fs::write(file, text).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `results.json` as committed at `base`, when it was there.
fn results_at(base: &str) -> Result<Option<Results>, Failure> {
    let listed = git(&["ls-tree", "--name-only", base, "--", RESULTS])?;
    if !listed.status.success() {
        return Err(format!("git can't read {base}"));
    }
    if listed.stdout.is_empty() {
        return Ok(None);
    }
    let shown = git(&["show", &format!("{base}:{RESULTS}")])?;
    serde_json::from_slice(&shown.stdout)
        .map(Some)
        .map_err(|e| format!("{RESULTS} at {base}: {e}"))
}

fn do_check(flags: &Flags) -> Result<(), Failure> {
    let Some(held_out) = read_held_out()? else {
        println!("no held-out set is frozen yet, so there is nothing to check");
        return Ok(());
    };
    let bytes = std::fs::read(RESULTS).map_err(|e| format!("{RESULTS}: {e}"))?;
    let results: Results = serde_json::from_slice(&bytes).map_err(|e| format!("{RESULTS}: {e}"))?;
    let canary = load(CANARY.as_ref())?;
    if !validate::validate(&canary, Set::Canary, ClassTable::shipped(), &[]).is_empty() {
        return Err("the canary set is not valid; run judge-eval validate --set canary".to_owned());
    }
    let hash = hash::judge_hash(&canary, Some(&held_out));
    let base = flags.get("base").map_or(Ok(None), results_at)?;
    let light_final = ClassTable::shipped().light.light_final;
    check::check(&results, &hash.judge_hash, light_final, base.as_ref())?;
    println!("{RESULTS} matches the judge");
    // Claude's file never fails a build: without a valid one, svapna asks the user (Claude C6 M3).
    let gemini = String::from_utf8_lossy(&bytes);
    let claude = std::fs::read_to_string(RESULTS_CLAUDE).ok();
    match measured_on_claude(&gemini, claude.as_deref()) {
        Ok(model) => println!("{RESULTS_CLAUDE} matches it too: {model} may check commands"),
        Err(why) => println!("Auto's check on Claude is due for a measuring run: {why}"),
    }
    Ok(())
}

/// The flags of each command.
fn known(command: &str) -> &'static [&'static str] {
    match command {
        "import" => &["lines", "out", "source", "writer", "model", "day", "from"],
        "validate" => &["set", "dir", "against"],
        "freeze" => &["version"],
        "check" => &["base"],
        "run" => &[
            "set",
            "stage",
            "name",
            "max-usd",
            "flex",
            "level",
            "limit",
            "repeats",
            "strong-model",
            "light-model",
        ],
        "calibrate" => &["set", "name"],
        "report" => &["set", "name", "limit", "repeats", "beside", "write"],
        _ => &[],
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let read = Flags::read(args).and_then(|f| f.only(known(&command)).map(|()| f));
    let result = read.and_then(|flags| match command.as_str() {
        "import" => do_import(&flags),
        "validate" => do_validate(&flags),
        "freeze" => do_freeze(&flags),
        "hash" => do_hash(),
        "check" => do_check(&flags),
        "run" => do_run(&flags),
        "calibrate" => do_calibrate(&flags),
        "report" => do_report(&flags),
        _ => Err(USAGE.to_owned()),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
