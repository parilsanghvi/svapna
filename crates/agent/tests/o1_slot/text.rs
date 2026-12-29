//! The summary's text (X2, X4, X6, X7, I5): T-O1-71, 72, 73, 77 and 79.

use svapna_agent::context::{Slots, system_instruction};
use svapna_agent::project_config_summary as summary;
use svapna_protocol::{ChatMode, Escalation, ProjectConfig, ReviewLevel};

use crate::h::*;

/// The knobs, gate-surface lists, install command and copied files, which the slot never shows (X2).
fn left_out() -> ProjectConfig {
    ProjectConfig {
        test_files: strings(&["tests/**", "**/*_test.go"]),
        check_config: strings(&["jest.config.*", ".github/workflows/**"]),
        copy_ignored: strings(&[".env"]),
        install: "pnpm install --frozen-lockfile".to_owned(),
        default_mode: ChatMode::AcceptEdits,
        gate_retries: 7,
        escalation: Escalation::ShowPlan,
        review_minimum: ReviewLevel::Inspect,
        ..ProjectConfig::default()
    }
}

/// FULL's values.
fn full() -> ProjectConfig {
    ProjectConfig {
        test: vec![check("unit tests", "pnpm test")],
        constraint: vec![check("types", "pnpm tsc --noEmit")],
        criteria: "The result does what I asked.\n".to_owned(),
        critical_paths: strings(&["src/auth/**"]),
        ..left_out()
    }
}

/// T-O1-71 (X2, I5): the golden bytes, and nothing else of the config.
#[test]
fn t71_golden() {
    let got = summary(&full(), 2_000);
    assert_eq!(
        got,
        "Tests:\n- unit tests: pnpm test\nConstraints:\n- types: pnpm tsc --noEmit\nCompletion criteria:\nThe result does what I asked.\nCritical paths:\n- src/auth/**"
    );
    for other in [
        "jest.config",
        "tests/**",
        "pnpm install",
        ".env",
        "ask",
        "auto",
        "10",
    ] {
        let shown = match other {
            "ask" => got.replace("what I asked", ""),
            _ => got.clone(),
        };
        assert!(!shown.contains(other), "{other}");
    }
}

/// T-O1-72 (X2, Z22): sections without an entry left out, file order kept, values verbatim.
#[test]
fn t72_order_and_empty_sections() {
    let only = |c: ProjectConfig| summary(&c, 2_000);
    let d = ProjectConfig::default;
    assert_eq!(
        only(ProjectConfig {
            constraint: vec![check("lint", "pnpm lint")],
            critical_paths: strings(&["src/auth/**"]),
            ..d()
        }),
        "Constraints:\n- lint: pnpm lint\nCritical paths:\n- src/auth/**"
    );
    assert_eq!(
        only(ProjectConfig {
            criteria: "\r\n  Line one\r\n\r\nLine two  \r\n".to_owned(),
            ..d()
        }),
        "Completion criteria:\nLine one\n\nLine two"
    );
    assert_eq!(
        only(ProjectConfig {
            criteria: " \r\n\t\n".to_owned(),
            test: vec![check("c", "1"), check("a", "2"), check("b", "3")],
            critical_paths: strings(&["z/**", "a/**"]),
            ..d()
        }),
        "Tests:\n- c: 1\n- a: 2\n- b: 3\nCritical paths:\n- z/**\n- a/**"
    );
    let odd = "  a\tb \u{202e}c\u{200b}\"`<&\\n  ";
    assert_eq!(
        only(ProjectConfig {
            test: vec![check("odd", odd)],
            ..d()
        }),
        format!("Tests:\n- odd: {odd}")
    );
    let labels = format!("Critical paths:\n{MARKER}\nTests:");
    assert_eq!(
        only(ProjectConfig {
            criteria: labels.clone(),
            critical_paths: strings(&["a"]),
            ..d()
        }),
        format!("Completion criteria:\n{labels}\nCritical paths:\n- a")
    );
}

/// T-O1-73 (X6): nothing to show gives an empty summary, and the slot is left out.
#[test]
fn t73_empty() {
    for c in [
        ProjectConfig::default(),
        left_out(),
        ProjectConfig {
            criteria: " \n ".to_owned(),
            ..left_out()
        },
    ] {
        for budget in [0, 1, 2_000] {
            assert_eq!(summary(&c, budget), "");
        }
    }
    let slots = Slots {
        project_config: summary(&left_out(), 2_000),
        ..Slots::default()
    };
    assert_eq!(system_instruction("P\n", &slots), "P");
}

/// T-O1-77 (X4, N4): only X2's fields change the text, and the function takes nothing but values and a budget.
#[test]
fn t77_pure() {
    let f: fn(&ProjectConfig, u64) -> String = summary;
    let base = f(&full(), 2_000);
    let mut other = ProjectConfig {
        test: full().test,
        constraint: full().constraint,
        criteria: "\r\nThe result does what I asked.\r\n".to_owned(),
        critical_paths: full().critical_paths,
        ..ProjectConfig::default()
    };
    other.test[0].folder = "web".to_owned();
    other.constraint[0].timeout_minutes = 59;
    assert_eq!(f(&other, 2_000), base);
    let lf = ProjectConfig {
        criteria: "one\ntwo\n\nthree".to_owned(),
        ..full()
    };
    let crlf = ProjectConfig {
        criteria: "one\r\ntwo\r\n\r\nthree\r\n".to_owned(),
        ..full()
    };
    assert_eq!(f(&lf, 2_000), f(&crlf, 2_000));
}

/// T-O1-79 (X7): the slot goes under O0-P's heading, its bytes pinned.
#[test]
fn t79_heading() {
    let slots = Slots {
        project_config: "B".to_owned(),
        ..Slots::default()
    };
    assert_eq!(
        system_instruction("P\n", &slots),
        "P\n\n## Project settings\n\nB"
    );
    assert_eq!(HEADING, "\n\n## Project settings\n\n");
}
