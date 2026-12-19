//! Static checks over the crate's source and history: T-O4-01, T-O4-02, T-O4-04, T-O4-08 and T-O4-50.

use std::path::{Path, PathBuf};

use svapna_policy::{GateLists, GuardInput, GuardResult, InvalidGateGlob, test_change_guard};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The text from `start` to the first closing brace at the start of a line.
fn block<'a>(text: &'a str, start: &str) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("{start} not found"));
    let len = text[from..].find("\n}").expect("the end of the block");
    &text[from..from + len]
}

/// T-O4-01 (L1, L2, N4): the guard is pure, and the matcher and path keys stay inside the crate.
#[test]
fn t01_pure_and_private() {
    let guard = source("guard.rs");
    for name in [
        "std::fs",
        "std::process",
        "std::net",
        "std::env",
        "std::time",
        "std::io",
        "std::thread",
        "SystemTime",
        "Instant",
        "thread_rng",
        "RandomState",
        "rand::",
        "uuid",
        "unsafe",
    ] {
        assert!(!guard.contains(name), "guard.rs uses {name}");
    }
    let lib = source("lib.rs");
    for line in [
        "mod glob;",
        "mod path;",
        "pub use glob::validate_repo_glob;",
    ] {
        assert!(lib.lines().any(|l| l == line), "{line}");
    }
    assert_eq!(lib.matches("pub use glob::").count(), 1);
    assert!(!lib.contains("pub use path::"));
}

/// T-O4-02 (L3, N5, B1): the commit that added the guard touched only the matcher's, the path keys' and the guard's files.
#[test]
fn t02_only_additive_files() {
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(repo())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let guard = "crates/policy/src/guard.rs";
    let added = git(&["log", "--diff-filter=A", "--format=%H", "--", guard]);
    let first = added.lines().last().expect("the commit that added it");
    let files = git(&["diff-tree", "--no-commit-id", "--name-only", "-r", first]);
    for f in files
        .lines()
        .filter(|f| f.starts_with("crates/policy/") || f.starts_with("Cargo."))
    {
        let allowed = [
            guard,
            "crates/policy/src/glob.rs",
            "crates/policy/src/lib.rs",
            "crates/policy/src/path.rs",
        ];
        assert!(
            allowed.contains(&f) || f.starts_with("crates/policy/tests/o4/"),
            "{first} changes {f}"
        );
    }
}

/// The string literals of a source file, its line comments left out.
fn literals(text: &str) -> Vec<String> {
    let code: String = text
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    code.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_lowercase)
        .collect()
}

/// T-O4-04 (N6, Q14): no literal in the guard names a file, a folder or an extension.
#[test]
fn t04_no_name_table() {
    let found = literals(&source("guard.rs"));
    assert!(found.contains(&"camelcase".to_owned()), "{found:?}");
    for literal in found {
        for name in [
            "package", "cargo", ".github", "jest", "test", "spec", "lock", "makefile", "ci", ".",
            "/",
        ] {
            assert!(!literal.contains(name), "{literal:?} holds {name:?}");
        }
    }
}

/// T-O4-08 and T-O4-50 (I2, O4-A12): compiled lists come only from the checked constructor, and the guard takes nothing else.
#[test]
fn t08_one_way_to_the_lists() {
    let _: fn(&[String], &[String]) -> Result<GateLists, InvalidGateGlob> = GateLists::new;
    let _: for<'a, 'b> fn(&'a GuardInput<'b>) -> GuardResult = test_change_guard;
    let guard = source("guard.rs");
    let fields = block(&guard, "pub struct GateLists {");
    assert_eq!(
        fields.matches("pub ").count(),
        1,
        "a public field in {fields}"
    );
    let methods = block(&guard, "impl GateLists {");
    assert_eq!(methods.matches("fn ").count(), 1, "{methods}");
    assert!(
        !guard.contains(" for GateLists"),
        "a trait impl for GateLists"
    );
    let derives = guard
        .split("pub struct GateLists {")
        .next()
        .and_then(|before| before.lines().last())
        .expect("the derive line");
    assert_eq!(derives, "#[derive(Debug, Clone)]");
    let input = block(&guard, "pub struct GuardInput<'a> {");
    assert!(input.contains("pub lists: &'a GateLists,"), "{input}");
}
