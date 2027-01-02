use std::path::Path;

use svapna_judge::completion::{COMPLETION_PROMPT, COMPLETION_REASK_NOTE};
use svapna_judge::judge::{LIGHT_REASK_NOTE, STRONG_REASK_NOTE};
use svapna_judge::{
    CheckLayer, CheckResult, CompletionCheck, CompletionDiff, CompletionFile, CompletionSpan,
    CompletionTask, FileContent, SpanOrigin,
};
use svapna_policy::ChangeStatus;

use crate::support::{read, repo};

fn completion_sources() -> String {
    let src = repo().join("crates/judge/src");
    read(&src.join("completion.rs")) + &read(&src.join("completion_input.rs"))
}

fn appendix_block(n: usize) -> String {
    let spec = read(&repo().join("docs/specs/o5-completion-judge.md"));
    let appendix = spec
        .split("## Appendix A")
        .nth(1)
        .expect("the spec has Appendix A");
    let block = appendix
        .split("```text\n")
        .nth(n)
        .expect("Appendix A's text block");
    block
        .split("\n```")
        .next()
        .expect("a closed block")
        .to_owned()
}

#[test]
fn t01_no_key_no_ignored_test_no_recording() {
    let dir = repo().join("crates/judge/tests/o5");
    for entry in std::fs::read_dir(&dir).expect("o5 tests") {
        let path = entry.expect("entry").path();
        let text = read(&path);
        for banned in [
            format!("{}_API_KEY", "GEMINI"),
            format!("{}KeyStore", "Windows"),
            format!("#[{}", "ignore"),
        ] {
            assert!(!text.contains(&banned), "{}: {banned}", path.display());
        }
    }
}

#[test]
fn t02_one_module_two_dependencies() {
    let src = repo().join("crates/judge/src");
    assert!(src.join("completion.rs").is_file());
    assert!(src.join("completion_input.rs").is_file());
    let manifest = read(&repo().join("crates/judge/Cargo.toml"));
    let deps = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|d| d.split("\n[").next())
        .expect("[dependencies]");
    let workspace: Vec<&str> = deps
        .lines()
        .filter(|l| l.starts_with("svapna-"))
        .map(|l| l.split(' ').next().unwrap_or(""))
        .collect();
    assert_eq!(
        workspace,
        ["svapna-policy", "svapna-provider", "svapna-store"]
    );
    let code = completion_sources();
    for name in [
        "ClassTable",
        "classes.toml",
        "strong-prompt.txt",
        "light-chat-prompt.txt",
        "STRONG_THINKING_LEVEL",
        "LightSettings",
    ] {
        assert!(!code.contains(name), "{name}");
    }
}

#[test]
fn t04_prompt_file_byte_for_byte() {
    let path = repo().join("crates/judge/data/completion-prompt.txt");
    let bytes = std::fs::read(&path).expect("prompt file");
    assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "BOM");
    assert!(!bytes.contains(&b'\r'));
    assert_ne!(bytes.last(), Some(&b'\n'));
    let text = String::from_utf8(bytes).expect("UTF-8");
    assert_eq!(COMPLETION_PROMPT, text);
    assert_eq!(COMPLETION_PROMPT, appendix_block(1), "Appendix A's text");
    assert_eq!(COMPLETION_PROMPT.len(), 2_995);
    assert!(COMPLETION_PROMPT.is_ascii());
    assert_eq!(COMPLETION_PROMPT.matches('\n').count(), 25);
    assert_eq!(COMPLETION_PROMPT.len().div_ceil(3), 999);
    let attributes = read(&repo().join(".gitattributes"));
    assert!(
        attributes.lines().any(|l| l.trim() == "* text=auto eol=lf")
            || attributes.contains("completion-prompt.txt"),
        "the prompt file is kept LF"
    );
}

#[test]
fn t05_prompt_names_the_rendered_fields() {
    let mut at = 0;
    for field in [
        "- v:",
        "- criteria:",
        "- userMessages:",
        "- checks:",
        "- testsAndCheckConfig:",
        "otherChanges:",
        "- cuts:",
    ] {
        let found = COMPLETION_PROMPT[at..]
            .find(field)
            .unwrap_or_else(|| panic!("{field} in order"));
        at += found + field.len();
    }
    for word in [
        "typed",
        "pasted",
        "passed",
        "notRun",
        "added",
        "modified",
        "deleted",
        "typeChanged",
        "shown",
        "cut",
        "notShown",
        "secret",
        "binary",
        "notAFile",
        "budget",
        "[cut N]",
        "DONE",
        "NOT_DONE",
        "UNSURE",
        "1,000 characters",
        "<completion_input>",
        "declined a check in its layer",
    ] {
        assert!(COMPLETION_PROMPT.contains(word), "{word}");
    }
    assert!(!COMPLETION_PROMPT.contains("judge_input"));
    let lower = COMPLETION_PROMPT.to_lowercase();
    for claim in ["proven", "guarantee", "security boundary"] {
        assert!(!lower.contains(claim), "{claim}");
    }
}

#[test]
fn t06_reask_note() {
    assert_eq!(COMPLETION_REASK_NOTE, appendix_block(2));
    assert_eq!(COMPLETION_REASK_NOTE.len(), 120);
    assert!(COMPLETION_REASK_NOTE.is_ascii());
    assert!(!COMPLETION_REASK_NOTE.contains('\n'));
    assert_ne!(COMPLETION_REASK_NOTE, STRONG_REASK_NOTE);
    assert_ne!(COMPLETION_REASK_NOTE, LIGHT_REASK_NOTE);
}

#[test]
fn t08_t09_t15_t19_nothing_switches_or_steers_it() {
    let code = completion_sources();
    for name in [
        "AUTO_RELEASED",
        "autoAvailability",
        "AutoAvailability",
        "std::env",
        "env!(",
        "gemini-helium",
        "gemini-4-hydrogen",
        "enabled",
    ] {
        assert!(!code.contains(name), "{name}");
    }
    assert!(code.contains("DEFAULT_JUDGE_STRONG"), "R2's one source");
}

#[test]
fn t54_builder_takes_only_its_four_sources() {
    let task = CompletionTask {
        criteria: String::new(),
        user_messages: vec![vec![CompletionSpan {
            origin: SpanOrigin::Typed,
            text: String::new(),
        }]],
        checks: vec![CompletionCheck {
            layer: CheckLayer::Tests,
            name: String::new(),
            result: CheckResult::Passed,
        }],
    };
    let diff = CompletionDiff {
        tests_and_check_config: Vec::new(),
        other_changes: vec![CompletionFile {
            path: String::new(),
            status: ChangeStatus::Added,
            content: FileContent::Patch {
                patch: String::new(),
                added: 0,
                removed: 0,
            },
        }],
    };
    let _ = svapna_judge::render_completion(&task, &diff);
}

#[test]
fn t87_outside_the_judge_hash() {
    let evals = repo().join("evals/judge");
    if evals.is_dir() {
        for entry in walk(&evals) {
            let text = std::fs::read_to_string(&entry).unwrap_or_default();
            for name in ["completion-prompt.txt", "completionJudge", "COMPLETION_"] {
                assert!(!text.contains(name), "{}: {name}", entry.display());
            }
        }
    }
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}
