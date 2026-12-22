//! What O5's wiring must not name or change (N10, L6, D4, P4): the static rows of T-O5-08, 09, 54, 82 and 86.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const HOOK: [&str; 5] = [
    "crates/judge/src/completion.rs",
    "crates/judge/src/completion_input.rs",
    "crates/agent/src/gate/completion.rs",
    "crates/agent/src/run/completion.rs",
    "crates/agent/src/workspace/patches.rs",
];

/// T-O5-09, 08 (G1, N10, L6): the hook reads nothing of Auto's availability or notice, and no environment variable.
#[test]
fn t09_the_hook_names_no_auto_state() {
    for file in HOOK {
        let text = read(file);
        for name in [
            "AUTO_RELEASED",
            "autoAvailability",
            "AutoAvailability",
            "auto_availability",
            "AutoNotice",
            "env::var",
        ] {
            assert!(!text.contains(name), "{file}: {name}");
        }
    }
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read").flatten() {
        let path = e.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// T-O5-54 (I12, L4): only the gate's hook renders a completion input.
#[test]
fn t54_one_caller_of_the_builder() {
    let mut files = Vec::new();
    for krate in ["agent", "daemon", "policy", "protocol", "provider", "store"] {
        sources(&repo().join("crates").join(krate).join("src"), &mut files);
    }
    let callers: Vec<String> = files
        .iter()
        .filter(|f| {
            std::fs::read_to_string(f)
                .expect("source")
                .contains("render_completion(")
        })
        .map(|f| f.display().to_string().replace('\\', "/"))
        .collect();
    assert_eq!(callers.len(), 1, "{callers:?}");
    assert!(callers[0].ends_with("agent/src/gate/completion.rs"));
}

/// T-O5-82 (D4, S6, S9): the verdict has no field named like a label or a reward.
#[test]
fn t82_facts_only() {
    for file in ["CompletionVerdict", "CompletionJudgeUsage", "GateLayer"] {
        let text = read(&format!("app/src/generated/{file}.ts"));
        for name in ["outcome", "label", "reward", "score", "good", "bad"] {
            assert!(!text.contains(&format!("\n{name}")), "{file}: {name}");
        }
    }
}

/// T-O5-86 (P4): O5 adds no method or notification, and nothing the user could toggle.
#[test]
fn t86_no_new_method() {
    let text = read("crates/protocol/src/lib.rs");
    let methods: Vec<&str> = text
        .lines()
        .filter(|l| l.trim_start().starts_with("pub const ") && l.contains(": &str = \""))
        .collect();
    assert!(methods.len() > 20, "{methods:?}");
    for method in methods {
        let name = method.to_lowercase();
        assert!(!name.contains("completion"), "{method}");
        assert!(!name.contains("judge"), "{method}");
    }
}
