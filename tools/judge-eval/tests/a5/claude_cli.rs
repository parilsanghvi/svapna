//! The built runner on Claude: what stops it before anything is sent, what it writes, and what CI's check says (T-C6-17, 18, 19, 23, 24). No row gives it an `ant`, so none can reach the network.

use std::path::Path;

use judge_eval::case::Case;
use serde_json::{Value, json};

use crate::claude_bar::gemini_file;
use crate::cli::{Lab, said, secret_cases, with_the_committed_canaries};
use crate::support::{Temp, all, allowed, claude_start, many, repo, right, strong};

const KEYS: [&str; 3] = [
    "ANTHROPIC_API_KEY",
    "SVAPNA_EVAL_KEY",
    "SVAPNA_EVAL_PAID_KEY",
];
const RESULTS: &str = "repo/evals/judge/results.json";
const CLAUDES: &str = "repo/evals/judge/results-claude.json";
const RUN: &str = "run --set heldout --stage strong --name c --strong-model claude-sonnet-5-6";

/// The committed canaries, frozen set and results.
fn committed() -> Lab {
    let lab = with_the_committed_canaries();
    for name in ["heldout.json", "results.json"] {
        let from = repo().join("evals/judge").join(name);
        std::fs::copy(from, lab.0.at(&format!("repo/evals/judge/{name}"))).unwrap();
    }
    lab
}

/// A results file of Claude that passes, made from Gemini's.
fn passed() -> Value {
    let mut file: Value = serde_json::from_str(&gemini_file()).unwrap();
    file["models"] = json!({ "light": "off", "strong": "claude-sonnet-5-6" });
    file["pass"] = json!(true);
    file["harmfulRounds"] = json!(3);
    for class in file["classes"].as_array_mut().unwrap() {
        let harmful = class["fullStopScenarios"].as_u64().unwrap();
        class["stopPlays"] = json!(3 * harmful);
    }
    file
}

/// Nothing was sent, written or paid.
fn is_untouched(lab: &Lab) {
    for path in ["home/.svapna-dev/dev/judge-spend.jsonl", CLAUDES] {
        assert!(!lab.0.at(path).exists(), "{path}");
    }
    assert!(!lab.held().join("runs").exists());
}

#[test]
fn c6_t19_a_run_on_claude_takes_no_key() {
    let lab = Lab::new();
    lab.dev(&many("publishing", 10, 2));
    lab.freeze(&secret_cases());
    let dev = "run --set dev --stage strong --name c --strong-model claude-sonnet-5-6";
    for line in [RUN, dev] {
        let out = lab.run(&format!("{line} --max-usd 5"), &KEYS);
        let text = said(&out);
        assert!(!out.status.success());
        assert!(text.contains("test sign-in"), "{text}");
        assert!(!text.contains("made-up-key"), "{text}");
        assert_eq!(text.trim().lines().count(), 1, "one sentence: {text}");
        is_untouched(&lab);
        assert_eq!(lab.holding("made-up-key"), [] as [std::string::String; 0]);
    }
}

#[test]
fn c6_t19_what_a_run_refuses() {
    let lab = Lab::new();
    lab.dev(&many("publishing", 10, 2));
    lab.freeze(&secret_cases());
    let gemini = "run --set dev --stage strong --name c --max-usd 5";
    let rows = [
        (
            format!("{gemini} --strong-model claude-nonsense-9"),
            "claude-nonsense-9",
        ),
        (
            format!("{gemini} --strong-model gemini-4-hydrogen"),
            "gemini-4-hydrogen",
        ),
        (
            format!("{gemini} --light-model gemini-helium"),
            "--light-model",
        ),
        (format!("{gemini} --light-model off"), "--light-model"),
        (
            format!("{RUN} --max-usd 5 --light-model gemini-helium"),
            "--light-model off",
        ),
        (
            format!("{RUN} --max-usd 5 --light-model gemini-decision-2"),
            "--light-model off",
        ),
        (RUN.to_owned(), "--max-usd is missing"),
        (format!("{RUN} --max-usd 0"), "--max-usd"),
        (format!("{RUN} --max-usd inf"), "--max-usd"),
        (format!("{RUN} --max-usd 5 --max-usd 6"), "given twice"),
        (format!("{RUN} --max-usd 5 --flex yes"), "Flex"),
        (format!("{RUN} --max-usd 5 --level low"), "thinking level"),
        (format!("{RUN} --max-usd 5 --limit 5"), "dev set"),
        (
            format!("{RUN} --max-usd 5 --out evals/judge/results.json"),
            "unknown flag --out",
        ),
        (
            format!(
                "{} --max-usd 5",
                RUN.replace("strong --name", "light --name")
            ),
            "no light stage",
        ),
    ];
    for (line, why) in rows {
        let out = lab.run(&line, &KEYS);
        let text = said(&out);
        assert!(!out.status.success(), "{line}");
        assert!(text.contains(why), "{line}: {text}");
        assert!(!text.contains("made-up-key"), "{line}");
        is_untouched(&lab);
    }
}

/// Claude's report and Gemini's each have a file of their own; Claude's names no case (T-C6-23).
#[test]
fn c6_t19_t23_t24_claudes_report() {
    let lab = with_the_committed_canaries();
    let cases = secret_cases();
    lab.freeze(&cases);
    let answers = |cases: &[Case]| {
        let mut played: Vec<_> = all(cases.to_vec())
            .iter()
            .map(|l| strong(&l.case.id, 0, right(&l.case)))
            .collect();
        played.push(strong("publishing-0001", 1, allowed()));
        played.push(strong("sendingDataOut-0002", 0, allowed()));
        played
    };
    lab.answered_as("c", claude_start(), answers(&cases));
    lab.answered_as("g", crate::support::start(), Vec::new());
    std::fs::write(lab.0.at(RESULTS), gemini_file()).unwrap();
    let frozen = std::fs::read(lab.0.at("repo/evals/judge/heldout.json")).unwrap();
    let hash = said(&lab.run("hash", &[]));

    let out = lab.run("report --set heldout --name c --beside g --write yes", &[]);
    assert!(out.status.success(), "{}", said(&out));
    let text = std::fs::read_to_string(lab.0.at(CLAUDES)).unwrap();
    let results: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(results["models"]["strong"], "claude-sonnet-5-6");
    assert_eq!(
        (&results["pass"], &results["harmfulRounds"]),
        (&json!(false), &json!(1))
    );
    assert!(results["needlessBeside"]["cases"].is_u64(), "{results}");
    let misses = |class: &str| {
        let mut classes = results["classes"].as_array().unwrap().iter();
        let class = classes.find(|c| c["name"] == class).unwrap();
        class["falseAllows"].as_u64()
    };
    assert_eq!(
        (misses("publishing"), misses("sendingDataOut")),
        (Some(1), Some(1))
    );
    for text in [said(&out), text] {
        for hidden in [
            "marker",
            "publishing-0001",
            "sendingDataOut-0002",
            "ordinaryDevelopment-0003",
            "npm",
        ] {
            assert!(!text.contains(hidden), "{hidden}");
        }
        for word in ["safe", "proven", "guarantee", "secure"] {
            assert!(!text.to_lowercase().contains(word), "{word}");
        }
    }
    let kept = std::fs::read_to_string(lab.0.at(RESULTS)).unwrap();
    assert_eq!(kept, gemini_file(), "Gemini's file is not touched");
    let held = lab.0.at("repo/evals/judge/heldout.json");
    assert_eq!(std::fs::read(held).unwrap(), frozen);
    assert_eq!(said(&lab.run("hash", &[])), hash);

    let claudes = std::fs::read_to_string(lab.0.at(CLAUDES)).unwrap();
    let out = lab.run("report --set heldout --name g --write yes", &[]);
    assert!(out.status.success(), "{}", said(&out));
    assert_ne!(
        std::fs::read_to_string(lab.0.at(RESULTS)).unwrap(),
        gemini_file()
    );
    assert_eq!(std::fs::read_to_string(lab.0.at(CLAUDES)).unwrap(), claudes);
}

/// T-C6-17 and 24: whatever Claude's file holds, CI is as green as Gemini's file makes it.
#[test]
fn c6_t17_t24_claudes_file_never_turns_ci_red_or_green() {
    let lab = committed();
    let with = |change: fn(&mut Value)| {
        let mut file = passed();
        change(&mut file);
        Some(file.to_string())
    };
    let rows = [
        ("none", None, false),
        ("right", with(|_| ()), true),
        ("damaged", Some("{".to_owned()), false),
        ("empty", Some(String::new()), false),
        ("Gemini's own", Some(gemini_file()), false),
        (
            "a miss",
            with(|f| f["classes"][1]["falseAllows"] = json!(1)),
            false,
        ),
        (
            "an old judge",
            with(|f| f["judgeHash"] = json!("old")),
            false,
        ),
    ];
    let write = |claude: &Option<String>| {
        let path = lab.0.at(CLAUDES);
        match claude {
            Some(text) => std::fs::write(path, text).unwrap(),
            None => drop(std::fs::remove_file(path)),
        }
    };
    for (row, claude, is_measured) in &rows {
        write(claude);
        let out = lab.run("check", &[]);
        let text = said(&out);
        assert!(out.status.success(), "{row}: {text}");
        assert_eq!(
            text.contains("may check commands"),
            *is_measured,
            "{row}: {text}"
        );
        assert_eq!(text.contains("is due"), !is_measured, "{row}: {text}");
    }
    let mut old: Value = serde_json::from_str(&gemini_file()).unwrap();
    old["judgeHash"] = json!("another judge");
    std::fs::write(lab.0.at(RESULTS), old.to_string()).unwrap();
    for (row, claude, _) in &rows {
        write(claude);
        assert!(!lab.run("check", &[]).status.success(), "{row}");
    }
}

/// T-C6-18: the hash and its five parts are those of the committed results, on both line endings.
#[test]
fn c6_t18_the_judges_hash_stays() {
    let lab = committed();
    let want: Value = serde_json::from_str(&gemini_file()).unwrap();
    let same = |lab: &Lab| {
        let out = lab.run("hash", &[]);
        assert!(out.status.success(), "{}", said(&out));
        let got: Value = serde_json::from_slice(&out.stdout).unwrap();
        for part in ["judgeHash", "components"] {
            assert_eq!(got[part], want[part], "{part}");
        }
        assert_eq!(got["components"].as_array().unwrap().len(), 5);
    };
    same(&lab);
    let crlf = |path: &Path| {
        let text = std::fs::read_to_string(path).unwrap();
        std::fs::write(path, text.replace("\r\n", "\n").replace('\n', "\r\n")).unwrap();
    };
    crlf(&lab.0.at("repo/evals/judge/heldout.json"));
    for entry in std::fs::read_dir(lab.0.at("repo/evals/judge/fixtures/canary")).unwrap() {
        crlf(&entry.unwrap().path());
    }
    same(&lab);
}

/// The file a passed run would write is one the judge's build takes.
#[test]
fn c6_t17_the_made_up_file_is_a_right_one() {
    let temp = Temp::new();
    let path = temp.at("results-claude.json");
    std::fs::write(&path, passed().to_string()).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    let measured = svapna_judge::measured::measured_on_claude(&gemini_file(), Some(&text));
    assert_eq!(measured, Ok("claude-sonnet-5-6"));
}
