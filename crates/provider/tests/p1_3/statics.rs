//! Static repo checks for P1.3 (T-P1.3-50, 94, 111, 117, 123, 125, 127 to 129, 132); files only.

use std::path::{Path, PathBuf};

use svapna_provider::gemini::response::{FINISH_REASONS, FinishClass, finish_class};

use super::support::{PFX, fixture, fixtures_dir};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The `[dependencies]` .. next table of a manifest.
fn section<'a>(manifest: &'a str, name: &str) -> &'a str {
    let header = format!("[{name}]");
    let Some(start) = manifest.find(&header) else {
        return "";
    };
    let rest = &manifest[start + header.len()..];
    let end = rest.find("\n[").map_or(rest.len(), |i| i + 1);
    &rest[..end]
}

/// T-P1.3-50: every E6 reason has an explicit entry of the right class.
#[test]
fn t50_finish_table() {
    use FinishClass::{Blocked, Finished, MalformedToolCall, MissingThoughtSignature, Transient};
    let want = [
        ("STOP", Finished),
        ("MAX_TOKENS", Finished),
        ("MALFORMED_FUNCTION_CALL", MalformedToolCall),
        ("UNEXPECTED_TOOL_CALL", MalformedToolCall),
        ("TOO_MANY_TOOL_CALLS", MalformedToolCall),
        ("MISSING_THOUGHT_SIGNATURE", MissingThoughtSignature),
        ("SAFETY", Blocked),
        ("RECITATION", Blocked),
        ("BLOCKLIST", Blocked),
        ("PROHIBITED_CONTENT", Blocked),
        ("SPII", Blocked),
        ("IMAGE_SAFETY", Blocked),
        ("IMAGE_PROHIBITED_CONTENT", Blocked),
        ("IMAGE_RECITATION", Blocked),
        ("IMAGE_OTHER", Blocked),
        ("LANGUAGE", Blocked),
        ("NO_IMAGE", Blocked),
        ("PUP_LIMITED_DISABLED", Blocked),
        ("MALFORMED_RESPONSE", Transient),
        ("CONTINUATION", Finished),
        ("OTHER", Finished),
        ("ESCALATION", Finished),
        ("FINISH_REASON_UNSPECIFIED", Finished),
    ];
    for (reason, class) in want {
        let entry = FINISH_REASONS.iter().find(|(n, _)| *n == reason);
        assert_eq!(entry.map(|(_, c)| *c), Some(class), "{reason}");
        assert_eq!(finish_class(reason), class);
    }
    assert_eq!(finish_class("ZZ_NEW_REASON"), Finished);
}

/// T-P1.3-94: the dev tools are feature-gated bins, never in the product.
#[test]
fn t94_dev_tools_gated() {
    let manifest = read("crates/provider/Cargo.toml");
    for bin in ["svapna-set-key", "svapna-record-fixture"] {
        let at = manifest.find(&format!("name = \"{bin}\"")).expect(bin);
        let block = &manifest[at..manifest[at..]
            .find("\n\n")
            .map_or(manifest.len(), |i| at + i)];
        assert!(
            block.contains("required-features = [\"devtools\"]"),
            "{bin}: {block}"
        );
    }
    let features = section(&manifest, "features");
    assert!(
        !features
            .lines()
            .any(|l| l.trim_start().starts_with("default")),
        "a default feature list: {features}"
    );
    for crate_dir in [
        "daemon", "agent", "ipc", "store", "policy", "protocol", "winsys",
    ] {
        let m = read(&format!("crates/{crate_dir}/Cargo.toml"));
        assert!(!m.contains("devtools"), "{crate_dir} enables devtools");
    }
    let tauri = read("app/src-tauri/Cargo.toml");
    assert!(!tauri.contains("devtools") || !tauri.contains("svapna-provider"));
    let conf = read("app/src-tauri/tauri.conf.json");
    for name in ["svapna-set-key", "svapna-record-fixture", "externalBin"] {
        assert!(!conf.contains(name), "tauri.conf.json names {name}");
    }
}

/// T-C6-37: the test seams are off by default, and only tests' dependencies may turn them on.
#[test]
fn c6_t37_no_shipped_build_has_the_test_seam() {
    let crates = std::fs::read_dir(repo().join("crates")).expect("crates");
    let names = crates.flatten().map(|entry| entry.file_name());
    let mut manifests: Vec<String> = names
        .map(|name| format!("crates/{}/Cargo.toml", name.to_string_lossy()))
        .filter(|path| repo().join(path).is_file())
        .collect();
    manifests.push("app/src-tauri/Cargo.toml".to_owned());
    let mut declared = 0;
    for path in manifests {
        let text = read(&path);
        let mut section = "";
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                section = line;
            } else if line.contains("test-seam") && !line.starts_with('#') {
                let is_declared = section == "[features]" && line.starts_with("test-seam = ");
                declared += usize::from(is_declared);
                let is_tests = section == "[dev-dependencies]";
                assert!(is_declared || is_tests, "{path} {section}: {line}");
            }
        }
    }
    assert_eq!(declared, 3, "the provider, the daemon and the app");
}

/// T-P1.3-125: the test-only constructor is behind `test-support`, enabled only by the daemon's tests.
#[test]
fn t125_test_constructor_gated() {
    let daemon = read("crates/daemon/Cargo.toml");
    let deps = section(&daemon, "dependencies");
    assert!(!deps.contains("test-support"));
    let dev = section(&daemon, "dev-dependencies");
    assert!(dev.contains("test-support"));
    assert!(read("crates/daemon/src/lib.rs").contains("#[cfg(feature = \"test-support\")]"));
    for (rel, text) in rust_files(&repo().join("crates/provider/src"))
        .into_iter()
        .chain(rust_files(&repo().join("crates/daemon/src")))
    {
        if rel.contains("bin") {
            continue;
        }
        // The test sign-in, which only a test build has (Claude C6 R8).
        let is_sign_in = rel.ends_with("provider/src/sign_in.rs");
        assert!(
            !text.contains("env::var") || rel.ends_with("main.rs") || is_sign_in,
            "{rel} reads the environment"
        );
        assert!(
            !text.contains("FakeTransport") || rel.ends_with("fake.rs") || rel.ends_with("lib.rs"),
            "{rel}"
        );
    }
}

fn rust_files(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("dir").filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let text = std::fs::read_to_string(&p).expect("read");
                out.push((p.to_string_lossy().replace('\\', "/"), text));
            }
        }
    }
    out
}

/// T-P1.3-123 and 131: only the keychain test names the Windows store; no P1.1 test stores a key (D2).
#[test]
fn t123_tests_never_use_the_real_store() {
    for dir in [
        "crates/provider/tests",
        "crates/daemon/tests",
        "crates/ipc/tests",
    ] {
        for (rel, text) in rust_files(&repo().join(dir)) {
            let allowed = rel.ends_with("provider/tests/p1_3/keychain.rs")
                || rel.ends_with("provider/tests/p1_3/statics.rs");
            assert!(
                allowed || !text.contains("WindowsKeyStore"),
                "{rel} uses the Windows store"
            );
            if rel.contains("/p1_1/") {
                assert!(
                    !text.contains("\"provider\": \"gemini\""),
                    "{rel} sends provider.setKey for gemini to a real daemon"
                );
            }
        }
    }
}

/// T-P1.3-128 and T-GV-06: the synthetic fixture inventory, each path on the build's prefix and endpoint (F5, V22, GV-A1).
#[test]
fn t128_fixture_inventory() {
    let required = [
        "synthetic-429-per-day",
        "synthetic-429-unclassifiable",
        "synthetic-429-input-tokens",
        "synthetic-503",
        "synthetic-stream-cut",
        "synthetic-in-stream-error",
        "synthetic-401",
        "synthetic-403",
        "synthetic-404",
        "synthetic-402",
        "synthetic-418",
        "synthetic-thought-signed",
        "synthetic-count-tokens-ok",
        "synthetic-count-tokens-failed",
        "synthetic-finish-safety",
        "synthetic-finish-malformed-function-call",
        "synthetic-finish-missing-thought-signature",
        "synthetic-finish-malformed-response",
        "synthetic-finish-other",
        "synthetic-prompt-blocked",
    ];
    for name in required {
        let _ = fixture(name);
    }
    for e in std::fs::read_dir(fixtures_dir())
        .expect("dir")
        .filter_map(Result::ok)
    {
        let name = e.file_name().to_string_lossy().to_string();
        let f = fixture(name.trim_end_matches(".json"));
        assert!(
            name.starts_with("synthetic-"),
            "{name} is not labelled (no live fixtures yet)"
        );
        let endpoint = if name.starts_with("synthetic-count-tokens") {
            ":countTokens"
        } else {
            ":streamGenerateContent?alt=sse"
        };
        assert_eq!(
            f.request.path,
            format!("{PFX}gemini-4-hydrogen{endpoint}"),
            "{name}"
        );
        for (h, _) in &f.response.headers {
            assert!(
                svapna_provider::fixture::ALLOWED_HEADERS.contains(&h.as_str()),
                "{name}: header {h}"
            );
        }
    }
}

/// T-P1.3-127: fixtures are `-text`, so git never rewrites them (F4).
#[test]
fn t127_fixtures_not_text() {
    let out = std::process::Command::new("git")
        .current_dir(repo())
        .args([
            "check-attr",
            "text",
            "--",
            "crates/provider/tests/fixtures/synthetic-text-answer.json",
            "crates/provider/tests/fixtures/new-probe.json",
            "somewhere/else/fixtures/x.json",
        ])
        .output()
        .expect("git");
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(text.lines().count(), 3, "{text}");
    for line in text.lines() {
        assert!(line.ends_with(": text: unset"), "{line}");
    }
}

/// T-P1.3-111 and 129: rustls only; only the provider depends on an HTTP client (G1, N1).
#[test]
fn t111_t129_dependencies() {
    let lock = read("Cargo.lock");
    for banned in [
        "native-tls",
        "openssl-sys",
        "hyper-tls",
        "eventsource-stream",
    ] {
        assert!(
            !lock.contains(&format!("name = \"{banned}\"")),
            "{banned} is in Cargo.lock"
        );
    }
    assert!(lock.contains("name = \"rustls\""));
    for crate_dir in [
        "daemon", "agent", "ipc", "store", "policy", "protocol", "winsys",
    ] {
        let m = read(&format!("crates/{crate_dir}/Cargo.toml"));
        for client in ["reqwest", "hyper", "ureq", "isahc", "surf", "attohttpc"] {
            assert!(
                !section(&m, "dependencies").contains(client),
                "{crate_dir} depends on {client}"
            );
        }
    }
    assert!(read("app/src-tauri/Cargo.toml").find("reqwest").is_none());
    let provider = read("crates/provider/Cargo.toml");
    assert!(provider.contains("default-features = false, features = [\"rustls\"]"));
}

/// T-P1.3-117 and 132: the build-time results are recorded (presence).
#[test]
fn t117_t132_recorded() {
    let versions = read("docs/versions.md");
    for needle in [
        "eventsource-stream",
        "legacy",
        "gemini-4-hydrogen",
        "gemini-helium",
        "gemini-decision-2",
        "x-goog-api-key",
        "countTokens",
        "parametersJsonSchema",
        "finish",
    ] {
        assert!(versions.contains(needle), "docs/versions.md lacks {needle}");
    }
    let wake = read("docs/deep-dives/wake-loop.md");
    assert!(
        wake.contains("legacy"),
        "wake-loop.md lacks the legacy note"
    );
}

/// The API version in PFX (`v1` or `v1beta`) and the path text of the other one, which nothing may hold.
fn versions() -> (&'static str, &'static str) {
    if PFX.contains("v1beta") {
        ("v1beta", "/v1/models")
    } else {
        ("v1", "v1beta")
    }
}

/// T-GV-06: a synthetic body that quotes the API version names PFX's.
#[test]
fn gv06_synthetic_bodies_name_the_version() {
    let (version, _) = versions();
    let other = if version == "v1" { "v1beta" } else { "v1" };
    for e in std::fs::read_dir(fixtures_dir())
        .expect("dir")
        .filter_map(Result::ok)
    {
        let name = e.file_name().to_string_lossy().to_string();
        let body = fixture(name.trim_end_matches(".json")).body();
        assert!(
            !body.contains(&format!("API version {other},")),
            "{name} quotes {other}"
        );
    }
    assert!(
        fixture("synthetic-404")
            .body()
            .contains(&format!("API version {version},"))
    );
}

/// T-GV-07: no other API version in the product, the scripts or the fixtures (GV1, GV2), but for the Decisions API's (H4).
#[test]
fn gv07_no_other_version() {
    let (_, other) = versions();
    let out = std::process::Command::new("git")
        .current_dir(repo())
        .args([
            "grep",
            "-n",
            "-F",
            "-e",
            other,
            "--",
            ":(glob)crates/*/src/**",
            ":(glob)crates/provider/tests/fixtures/**",
            ":(glob)app/src/**",
            ":(glob)app/src-tauri/src/**",
            ":(glob)scripts/**",
        ])
        .output()
        .expect("git");
    assert!(out.status.code().is_some_and(|c| c <= 1), "git grep failed");
    let text = String::from_utf8_lossy(&out.stdout);
    let found: Vec<&str> = text
        .lines()
        .filter(|l| !l.to_lowercase().contains("decisions"))
        .collect();
    assert!(found.is_empty(), "{other} found:\n{}", found.join("\n"));
}

/// T-GV-08: the recorder builds its paths with the provider's functions, so it uses the one prefix (GV2).
#[test]
fn gv08_recorder_uses_the_prefix() {
    let src = read("crates/provider/src/bin/record_fixture.rs");
    for f in ["count_tokens_path", "stream_path"] {
        assert!(src.contains(f), "the recorder does not use {f}");
    }
    assert!(
        !src.contains("/models/"),
        "the recorder spells a path itself"
    );
}

/// T-GV-16: docs/versions.md records the `store` field with a source and a date (GS3).
#[test]
fn gv16_store_recorded() {
    let doc = read("docs/versions.md");
    let row = doc.lines().find(|l| {
        l.starts_with('|')
            && (l.contains("`store`")
                || l.contains("store: false")
                || l.contains("\"store\": false"))
    });
    let row = row.expect("docs/versions.md has no row for the store field");
    assert!(row.contains("2026-"), "no date: {row}");
    assert!(row.contains("http"), "no source: {row}");
}

/// T-CW-15: docs/versions.md records how cache writes are switched off, with a source and a date (GS3, CW6).
#[test]
fn cw15_cache_writes_recorded() {
    let doc = read("docs/versions.md");
    let mut rows = doc.lines().filter(|l| l.starts_with('|'));
    let row = rows.find(|l| l.contains(r#""cacheControl": {"mode": "OFF"}"#));
    let row = row.expect("docs/versions.md has no row for cacheControl");
    assert!(row.contains("2027-"), "no date: {row}");
    assert!(row.contains("http"), "no source: {row}");
}

/// T-GV-25: docs/versions.md records GK1's seven results and the API version they decided (GK-A1).
#[test]
#[ignore = "until Paril runs GK1 (T-GV-17 to 24) and the results are recorded"]
fn gv25_gk1_recorded() {
    let doc = read("docs/versions.md");
    let (version, _) = versions();
    assert!(doc.contains("GK1"), "no GK1 results");
    for item in 1..=7 {
        assert!(
            doc.contains(&format!("GK1.{item}")) || doc.contains(&format!("GK1 item {item}")),
            "GK1 item {item} not recorded"
        );
    }
    assert!(
        doc.contains(&format!("`{version}`")),
        "the API version {version} is not recorded"
    );
}
