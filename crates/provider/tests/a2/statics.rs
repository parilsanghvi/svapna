//! T-A2-01, 02, 20, 21 and 22 static parts: the fixture set, the no-network rule, the written limits, the fake's feature and the recorder.

use std::path::Path;

use crate::strong::rs_files;
use crate::support::{f3_finding, fixture, fixtures_dir, repo};

const FILES: [&str; 26] = [
    "decide-recorded-a0",
    "strong-recorded-a0",
    "synthetic-decide-200-blocked",
    "synthetic-decide-200-extra-id",
    "synthetic-decide-200-no-usage",
    "synthetic-decide-200-out-of-range",
    "synthetic-decide-200-short",
    "synthetic-decide-400-api-key-invalid",
    "synthetic-decide-400-blocklist",
    "synthetic-decide-400-content-blocked",
    "synthetic-decide-400-image-safety",
    "synthetic-decide-400-invalid-request",
    "synthetic-decide-400-other-numeric",
    "synthetic-decide-400-other-string",
    "synthetic-decide-400-over-token-limit",
    "synthetic-decide-400-prohibited-content",
    "synthetic-decide-400-safety",
    "synthetic-decide-401",
    "synthetic-decide-403",
    "synthetic-decide-404-not-found",
    "synthetic-decide-429-per-day",
    "synthetic-decide-429-per-minute-no-delay",
    "synthetic-decide-429-per-minute",
    "synthetic-decide-429-unclassifiable",
    "synthetic-decide-500",
    "synthetic-decide-503",
];

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// T-A2-01 [S]: every file the fixture table names exists, scrubbed, and the recordings carry bodies only.
#[test]
fn t01_fixture_set_is_scrubbed() {
    let mut present: Vec<String> = std::fs::read_dir(fixtures_dir())
        .expect("fixtures")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    present.sort();
    let mut expected: Vec<String> = FILES.iter().map(|f| format!("{f}.json")).collect();
    expected.sort();
    assert_eq!(present, expected);
    for name in FILES {
        let path = fixtures_dir().join(format!("{name}.json"));
        let text = read(&path);
        assert!(!f3_finding(&text), "{name} holds a key or project number");
        assert!(!text.contains(&format!("{}{}", "AI", "za")), "{name}");
        let f = fixture(name);
        assert!(
            name.starts_with("synthetic-") || name.ends_with("-recorded-a0"),
            "{name}"
        );
        for (header, value) in &f.response.headers {
            assert!(!f3_finding(value), "{name} header {header}");
        }
        if name.ends_with("-recorded-a0") {
            assert!(f.response.headers.is_empty(), "{name} keeps headers");
            assert!(f.request.body.is_some(), "{name} has no request body");
        }
    }
}

/// T-A2-01 [S]: the A2 folder is one F3's path rule selects, and git never rewrites it.
#[test]
fn t01_folder_is_scanned_and_not_text() {
    let script = read(&repo().join("scripts/check-fixtures.ps1"));
    assert!(script.contains("$fixturePath = '(^|/)fixtures/'"));
    let attributes = read(&repo().join(".gitattributes"));
    assert!(
        attributes
            .lines()
            .any(|l| l.trim() == "**/fixtures/** -text")
    );
    let rel = "crates/provider/tests/a2/fixtures/decide-recorded-a0.json";
    assert!(rel.starts_with("fixtures/") || rel.contains("/fixtures/"));
}

/// T-A2-02 [S]: no A2 test reads a key, calls the key store, keeps an ignored live test, or names the shadow judge.
#[test]
fn t02_no_live_call_in_a2_tests() {
    let roots = [
        repo().join("crates/provider/tests/a2"),
        repo().join("crates/judge/tests"),
        repo().join("crates/judge/src"),
    ];
    let mut files = Vec::new();
    for root in &roots {
        if root.exists() {
            files.extend(rs_files(root));
        }
    }
    files.push(repo().join("crates/provider/tests/a2_devtools.rs"));
    let banned = [
        format!("{}_API_KEY", "GEMINI"),
        format!("{}KeyStore", "Windows"),
        format!("{}Transport", "Reqwest"),
        format!("judge-{}", "shadow"),
    ];
    for path in files.iter().filter(|p| p.exists()) {
        let text = read(path);
        for word in &banned {
            assert!(
                !text.contains(word.as_str()),
                "{} names {word}",
                path.display()
            );
        }
        for line in text
            .lines()
            .filter(|l| l.trim_start().starts_with("#[ignore"))
        {
            assert!(line.contains("A2 mismatch"), "{}: {line}", path.display());
        }
    }
}

/// T-A2-20 [S]: `docs/versions.md` writes down the decision model's limits and measurements.
#[test]
fn t20_limits_written_down() {
    let versions = read(&repo().join("docs/versions.md"));
    for needle in [
        "1 to 1,000 questions",
        "262,144 tokens across the input and all questions",
        "1 to 64 of `[A-Za-z0-9_-]`",
        "150 to 250 ms end to end",
        "$0.10 per 1M input tokens",
        "free tier free of charge",
        "output not billed",
        "no context caching, Batch API",
        "human reviewers may read input and output",
        "free 200 RPM, 50,000 TPM, 10,000 RPD",
        "Tier 1 4,500 RPM, 3,000,000 TPM, 150,000 RPD",
        "Tier 2 15,000 RPM, 12,000,000 TPM",
        "Tier 3 90,000 RPM, 60,000,000 TPM",
        "`/v1beta/`",
        "no preview or stable label",
        "median 571 ms, p95 710 ms",
    ] {
        assert!(
            versions.contains(needle),
            "docs/versions.md lacks {needle:?}"
        );
    }
}

/// T-A2-21 [S]: the fake provider is behind a test-only feature that only `[dev-dependencies]` turn on.
#[test]
fn t21_fake_provider_is_test_only() {
    let lib = read(&repo().join("crates/provider/src/lib.rs"));
    assert!(lib.contains("#[cfg(feature = \"fake-provider\")]\npub mod fake_provider;"));
    let provider = read(&repo().join("crates/provider/Cargo.toml"));
    let features = provider.split("[features]").nth(1).expect("features");
    let default = features
        .lines()
        .find(|l| l.trim_start().starts_with("default"));
    assert!(
        default.is_none_or(|l| !l.contains("fake-provider")),
        "{default:?}"
    );
    for entry in std::fs::read_dir(repo().join("crates"))
        .expect("crates")
        .filter_map(Result::ok)
    {
        let manifest = entry.path().join("Cargo.toml");
        if !manifest.exists() {
            continue;
        }
        let text = read(&manifest);
        let mut section = String::new();
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                t.clone_into(&mut section);
            } else if t.contains("fake-provider") && !t.starts_with('#') && section != "[features]"
            {
                assert_eq!(section, "[dev-dependencies]", "{}: {t}", manifest.display());
            }
        }
    }
    let app = repo().join("app/src-tauri/Cargo.toml");
    if app.exists() {
        assert!(!read(&app).contains("fake-provider"));
    }
}

/// T-A2-22 [S]: the recorder's decide mode is a flag, never an environment variable, posting to the decisions path.
#[test]
fn t22_recorder_decide_flag() {
    let recorder = read(&repo().join("crates/provider/src/bin/record_fixture.rs"));
    assert!(recorder.contains("Some(\"--decide\") => decide = true"));
    assert!(recorder.contains("DECISIONS_PATH.to_owned()"));
    assert!(
        recorder.contains(
            "A2 F1: a decide fixture keeps its request body, scrubbed like the response."
        )
    );
    assert!(
        !recorder.contains("env::var"),
        "an environment variable gates the recorder"
    );
    let provider = read(&repo().join("crates/provider/Cargo.toml"));
    assert!(provider.contains("name = \"svapna-record-fixture\""));
    assert!(provider.contains("required-features = [\"devtools\"]"));
    for script in [
        "scripts/ci.ps1",
        ".githooks/pre-commit",
        ".githooks/pre-push",
        ".githooks/lib.sh",
    ] {
        let text = read(&repo().join(script));
        assert!(
            !text.contains("svapna-record-fixture "),
            "{script} runs the recorder"
        );
        assert!(!text.contains("--decide"), "{script}");
    }
}
