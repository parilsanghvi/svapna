//! Static checks over the floor's source, its types and its history: T-O6-01, 03, 04, 14, 18, 20, 21, 24 and 85.

use std::path::{Path, PathBuf};
use std::process::Command;

use svapna_policy::{
    Change, ConfigHeld, FloorDetail, FloorInput, FloorLayer, FloorReason, GuardResult, RepoGlobs,
    ReviewLevel,
};

use crate::harness::name;

fn in_crate(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// T-O6-01 (the $0 rule): no O6 test file reads a key or the real profile, is ignored, or reads the wall clock.
#[test]
fn t01_no_key_no_profile_no_clock() {
    let mut files = 0;
    for entry in std::fs::read_dir(in_crate("tests/o6")).expect("the o6 folder") {
        let path = entry.expect("an entry").path();
        let text = read(&path);
        for word in [
            concat!("_API", "_KEY"),
            concat!("USER", "PROFILE"),
            concat!("#[ig", "nore"),
            concat!("SystemTime", "::now"),
            concat!("Instant", "::now"),
        ] {
            assert!(!text.contains(word), "{} has {word}", path.display());
        }
        files += 1;
    }
    assert!(files >= 6, "{files} files");
}

/// T-O6-03 (L1, N8, B1): the floor does no I/O and has no matcher or case folding of its own.
#[test]
fn t03_pure_and_no_matcher() {
    let text = read(&in_crate("src/floor.rs"));
    for word in [
        "std::",
        "SystemTime",
        "Instant",
        "thread_rng",
        "RandomState",
        "rand::",
        "uuid",
        "unsafe",
        "to_lowercase",
        "to_uppercase",
        "to_ascii_lowercase",
        "to_ascii_uppercase",
        "eq_ignore_ascii_case",
        "crate::glob",
        "key_of",
    ] {
        assert!(!text.contains(word), "floor.rs has {word}");
    }
    assert!(text.contains("RepoGlobs"), "it takes O4's compiled list");
}

/// T-O6-03 and T-O6-04 (L1, N8, O6-A17): the commit that added the floor changed no dependency, golden file, verdict type, rule or engine file.
#[test]
fn t04_only_the_floor_and_the_guard() {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(in_crate("../.."))
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let allowed = [
        "crates/policy/src/floor.rs",
        "crates/policy/src/guard.rs",
        "crates/policy/src/lib.rs",
    ];
    let added = git(&["log", "--diff-filter=A", "--format=%H", "--", allowed[0]]);
    let first = added.lines().last().expect("the commit that added it");
    let files = git(&["diff-tree", "--no-commit-id", "--name-only", "-r", first]);
    for f in files
        .lines()
        .filter(|f| f.starts_with("crates/policy/") || f.starts_with("Cargo."))
    {
        assert!(
            allowed.contains(&f) || f.starts_with("crates/policy/tests/o6/"),
            "{first} changes {f}"
        );
    }
}

/// T-O6-14, 20, 24 and 85 (F3, F4, N3, N4): the input's fields are exactly these, so no size, cut, count, loosening or work tree reaches the floor.
#[test]
fn t14_the_input_has_no_other_field() {
    let _ = |input: FloorInput<'_>| {
        let FloorInput {
            changes,
            clone_root,
            critical_paths,
            risky_paths,
            guard,
            failed_runs,
            not_done_count,
            unsure,
            could_not_run,
            layers_not_run,
            auto_blocks,
            config_held,
            agent,
            minimum,
        } = input;
        let _: (&[Change], &str, &RepoGlobs) = (changes, clone_root, critical_paths);
        let _: (&[String], Option<&GuardResult>) = (risky_paths, guard);
        let _: [u32; 3] = [failed_runs, not_done_count, auto_blocks];
        let _: ([bool; 2], &[FloorLayer]) = ([unsure, could_not_run], layers_not_run);
        let _: (Option<ConfigHeld>, Option<ReviewLevel>) = (config_held, agent);
        let _: ReviewLevel = minimum;
    };
}

/// T-O6-18 and T-O6-20 (F3, I2, N3): the floor names no hook folder, and its literals name no file, folder or tool.
#[test]
fn t20_no_name_table() {
    let text = read(&in_crate("src/floor.rs"));
    for word in [".husky", ".githooks", ".vscode", ".envrc", "hooksPath"] {
        assert!(!text.contains(word), "floor.rs has {word}");
    }
    let code: String = text
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect();
    let literals: Vec<&str> = code.split('"').skip(1).step_by(2).collect();
    assert!(!literals.is_empty(), "the serialised names are literals");
    for literal in literals {
        assert_eq!(literal, "camelCase");
    }
}

/// T-O6-21 (F8, N9): a detail is one of a closed set of tokens and can't hold text.
#[test]
fn t21_details_are_a_closed_set() {
    use FloorDetail as D;
    let token = |detail| match detail {
        D::AgentWrite => "agentWrite",
        D::Outside => "outside",
        D::Disputed => "disputed",
        D::CouldNotRun => "couldNotRun",
        D::Tests => "tests",
        D::Constraints => "constraints",
        D::ChangedOutside => "changedOutside",
        D::Unreadable => "unreadable",
        D::FailedRuns => "failedRuns",
        D::JudgeNotDone => "judgeNotDone",
        D::JudgeUnsure => "judgeUnsure",
        D::ThirdBlock => "thirdBlock",
        D::Approve => "approve",
        D::Inspect => "inspect",
    };
    let _: fn(&FloorReason) -> Option<FloorDetail> = |r| r.detail;
    for detail in [
        D::AgentWrite,
        D::Outside,
        D::Disputed,
        D::CouldNotRun,
        D::Tests,
        D::Constraints,
        D::ChangedOutside,
        D::Unreadable,
        D::FailedRuns,
        D::JudgeNotDone,
        D::JudgeUnsure,
        D::ThirdBlock,
        D::Approve,
        D::Inspect,
    ] {
        assert_eq!(name(&detail), token(detail));
    }
}
