//! What the sources must hold (T-C1-14, and the parts of 05, 07 and 08 that only the source can show).

use std::path::{Path, PathBuf};

use crate::a2::repo;

/// The word and the constants that belong to Gemini's module, wherever else they stand; `path` is below `crates`.
fn strays(path: &str, text: &str) -> Vec<String> {
    let is_geminis = path.starts_with("provider/src/gemini/")
        || path == "provider/src/fake_provider.rs"
        || path == "provider/src/providers.rs";
    if is_geminis {
        return Vec::new();
    }
    let names_a_meter = |line: &str| {
        let is_known = path == "store/src/ids.rs" || path == "daemon/src/usage.rs";
        let is_const = line.contains("const ") && line.contains("= \"gemini\"");
        !is_known && (line.contains("Provider::Gemini") || is_const)
    };
    let lines = text.lines().enumerate();
    lines
        .filter(|(_, line)| line.contains("\"STOP\"") || names_a_meter(line))
        .map(|(n, line)| format!("{path}:{}: {}", n + 1, line.trim()))
        .collect()
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|end| end == "rs") {
            out.push(path);
        }
    }
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every source below `crates`, whose folder comes first.
fn all_sources() -> (PathBuf, Vec<PathBuf>) {
    let crates = repo().join("crates");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&crates).expect("crates").flatten() {
        let src = entry.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    assert!(files.len() > 100, "{}", files.len());
    (crates, files)
}

/// The one file of our own test sign-in, which only a test build has (Claude C6 R8).
const SIGN_IN: &str = "provider/src/sign_in.rs";

/// T-C2-41 and T-C6-37: no source knows the variables or the file of another login to Claude, but for our own test sign-in.
#[test]
fn c2_t41_no_other_login_is_known() {
    let (crates, files) = all_sources();
    for file in files {
        let text = read(&file);
        let is_ours = file == crates.join(SIGN_IN);
        for word in [
            "ANTHROPIC_",
            "print-credentials",
            "oauth-2025-04-20",
            "claude-signin",
            "SVAPNA_TEST_ANT",
        ] {
            assert_eq!(text.contains(word), is_ours, "{word} in {}", file.display());
        }
        for word in [".credentials.json", "claudeAiOauth"] {
            assert!(!text.contains(word), "{word} in {}", file.display());
        }
    }
}

/// T-C6-37: every use of the test sign-in stands behind the feature.
#[test]
fn c6_t37_the_sign_in_is_behind_the_feature() {
    let crates = repo().join("crates");
    let lf = |path: &str| read(&crates.join(path)).replace("\r\n", "\n");
    let provider = lf("provider/src/lib.rs");
    assert_eq!(provider.matches("sign_in").count(), 1);
    assert!(provider.contains("#[cfg(feature = \"test-seam\")]\npub mod sign_in;"));
    let daemon = lf("daemon/src/lib.rs");
    let gated = "#[cfg(feature = \"test-seam\")]\nfn claude_client(";
    let (before, own) = daemon.split_once(gated).expect("the gated client");
    let (own, after) = own.split_once("\n}\n").expect("its end");
    assert!(own.contains("sign_in"));
    assert!(!before.contains("sign_in") && !after.contains("sign_in"));
    let (_, files) = all_sources();
    let users: Vec<PathBuf> = files
        .into_iter()
        .filter(|file| read(file).contains("sign_in::"))
        .collect();
    assert_eq!(users, [crates.join("daemon/src/lib.rs")]);
}

#[test]
fn t14_geminis_word_and_name_stay_in_its_module() {
    let (crates, files) = all_sources();
    let found: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let path = file.strip_prefix(&crates).expect("below crates");
            strays(&path.to_string_lossy().replace('\\', "/"), &read(file))
        })
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn t14_the_check_sees_a_planted_one() {
    let crates = repo().join("crates");
    let word = "const WHOLE: &str = \"STOP\";";
    let meter = "const METER: svapna_store::Provider = svapna_store::Provider::Gemini;";
    let name = "pub const COMPLETION_PROVIDER: &str = \"gemini\";";
    for (path, planted) in [
        ("agent/src/run.rs", word),
        ("judge/src/completion.rs", word),
        ("dream/src/caller.rs", word),
        ("agent/src/repair.rs", meter),
        ("dream/src/caller.rs", meter),
        ("judge/src/completion.rs", name),
    ] {
        let text = format!("{}{planted}\n", read(&crates.join(path)));
        let line = text.lines().count();
        assert_eq!(strays(path, &text), [format!("{path}:{line}: {planted}")]);
    }
    for path in [
        "agent/src/copy.rs",
        "judge/src/config.rs",
        "store/src/config.rs",
        "provider/src/gemini/response.rs",
    ] {
        let text = read(&crates.join(path));
        assert!(text.to_lowercase().contains("gemini"), "{path}");
        assert!(strays(path, &text).is_empty(), "{path}");
    }
}

/// N4: the client reqwest builds follows nothing, repeats nothing and speaks https only.
#[test]
fn t05_t07_how_the_client_is_built() {
    let text = read(&repo().join("crates/provider/src/transport.rs"));
    for line in [
        ".redirect(reqwest::redirect::Policy::none())",
        ".retry(reqwest::retry::never())",
        ".https_only(true)",
        ".connect_timeout(CONNECT_TIMEOUT)",
    ] {
        assert_eq!(text.matches(line).count(), 1, "{line}");
    }
    assert_eq!(text.matches("reqwest::Client::builder()").count(), 1);
    assert_eq!(text.matches("set_sensitive(true)").count(), 1);
}

/// T-C1-08's plant: the fixture recorder with a list of its own.
#[test]
fn t08_the_recorder_uses_the_one_list() {
    let text = read(&repo().join("crates/provider/src/bin/record_fixture.rs"));
    for call in ["scrub(", "scrub_chunks(", "contains_key("] {
        let uses: Vec<&str> = text.split(call).skip(1).collect();
        assert!(!uses.is_empty(), "{call}");
        for after in uses {
            let line = after.lines().next().expect("a line");
            assert!(line.contains("&secrets)"), "{call}{line}");
        }
    }
}
