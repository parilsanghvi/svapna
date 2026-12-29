//! What svapna's own sources may hold (the [S] parts of T-M2-13, 45, 53, 60, 67, 100 and 109, and of RO).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn crates() -> PathBuf {
    let memory = Path::new(env!("CARGO_MANIFEST_DIR"));
    memory.parent().expect("the crates folder").to_owned()
}

/// Every Rust source below a folder, with its text.
fn sources(dir: &Path) -> Vec<(String, String)> {
    let files = crate::h::files_below(dir).into_iter();
    let rust = files.filter(|(path, _)| path.extension().is_some_and(|end| end == "rs"));
    let text = |(path, bytes): (PathBuf, Vec<u8>)| {
        let text = String::from_utf8(bytes).expect("text");
        (path.to_string_lossy().replace('\\', "/"), text)
    };
    let all: Vec<_> = rust.map(text).collect();
    assert!(!all.is_empty(), "{}", dir.display());
    all
}

fn memory() -> Vec<(String, String)> {
    sources(&crates().join("memory/src"))
}

/// The crates a crate depends on, tests' own ones left out.
fn dependencies(name: &str) -> Vec<String> {
    let folder = name.strip_prefix("svapna-").expect("our own crate");
    let file = crates().join(folder).join("Cargo.toml");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut wanted = false;
    let mut all = Vec::new();
    for line in text.lines() {
        if line.starts_with('[') {
            wanted = line.ends_with("dependencies]") && !line.contains("dev-");
        } else if let Some((key, _)) = line.split_once('=').filter(|_| wanted) {
            all.push(key.trim().split('.').next().unwrap_or_default().to_owned());
        }
    }
    all
}

#[test]
fn t13_the_root_caps_are_byte_figures() {
    let source = |name: &str| {
        let mut files = memory().into_iter();
        files.find(|(path, _)| path == name).expect("a file").1
    };
    let (limits, checker) = (source("limits.rs"), source("check/checker.rs"));
    for line in [
        "const USER_ROOT_BYTES: usize = 1_800;",
        "const PROJECT_ROOT_BYTES: usize = 3_600;",
    ] {
        assert!(limits.contains(line), "{line}");
    }
    assert!(checker.contains("limits::USER_ROOT_BYTES"));
    assert!(checker.contains("limits::PROJECT_ROOT_BYTES"));
    assert!(!checker.contains("estimate_tokens"));
}

#[test]
fn t45_the_text_table_is_written_once() {
    let all: String = memory().into_iter().map(|(_, text)| text).collect();
    let all = all.to_uppercase();
    for code in [
        "1D17A", "1343F", "1BCA3", "FDEF", "4DBF", "9FFF", "FAFF", "2EE5F", "2FA1F", "323AF",
    ] {
        assert_eq!(all.matches(&format!("U{{{code}}}")).count(), 1, "U+{code}");
        assert!(!all.contains(&format!("0X{code}")), "U+{code}");
    }
}

#[test]
fn t53_redaction_values_cannot_be_serialised() {
    let names = dependencies("svapna-memory");
    assert!(names.contains(&"sha2".to_owned()), "{names:?}");
    assert!(
        !names.iter().any(|name| name.starts_with("serde")),
        "{names:?}"
    );
    for (path, text) in memory() {
        assert!(
            !text.contains("Serialize") && !text.contains("serde"),
            "{path}"
        );
    }
}

#[test]
fn t60_one_secret_name_rule() {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(crates()).expect("the crates").flatten() {
        let src = entry.path().join("src");
        if !src.is_dir() {
            continue;
        }
        for (path, text) in sources(&src) {
            assert!(!text.contains("fn names_secret_file"), "{path}");
            let is_rule =
                |line: &&str| line.contains("fn is_secret_path(") && line.contains("&str");
            for _ in text.lines().filter(is_rule) {
                found.push(format!("{}/{path}", entry.file_name().to_string_lossy()));
            }
        }
    }
    assert_eq!(found, ["policy/secret.rs"]);
}

#[test]
fn t109_memory_does_not_depend_on_the_agent() {
    let mut seen = BTreeSet::new();
    let mut next = vec!["svapna-memory".to_owned()];
    while let Some(name) = next.pop() {
        if seen.insert(name.clone()) {
            let ours = dependencies(&name).into_iter();
            next.extend(ours.filter(|name| name.starts_with("svapna-")));
        }
    }
    assert!(seen.contains("svapna-store"), "{seen:?}");
    assert!(!seen.contains("svapna-agent"), "{seen:?}");
}

#[test]
fn t109_the_checker_and_renderer_are_pure() {
    let pure = |path: &String| {
        path == "check.rs" || path.starts_with("check/") || path == "text.rs" || path == "render.rs"
    };
    let files: Vec<_> = memory()
        .into_iter()
        .filter(|(path, _)| pure(path))
        .collect();
    assert!(files.len() >= 9, "{}", files.len());
    for (path, text) in files {
        for api in [
            "std::fs",
            "std::process",
            "std::net",
            "std::env",
            "std::time",
            "Command",
            "SystemTime",
            "Instant",
            "Clock",
            "GuardedGit",
            "GuardedCall",
            "MemoryReader",
            "getrandom",
        ] {
            assert!(!text.contains(api), "{path} uses {api}");
        }
    }
}

#[test]
fn t109_no_code_ref_is_joined_to_a_folder() {
    for (path, text) in memory() {
        for line in text.lines() {
            let of_ref = line.contains("code_ref") || line.contains(" r.path");
            assert!(!(of_ref && line.contains("join(")), "{path}: {line}");
        }
    }
}

/// The resolver's own sources, and all the others but the list of exports.
fn resolver_and_rest() -> [Vec<(String, String)>; 2] {
    let all = memory().into_iter().filter(|(path, _)| path != "lib.rs");
    let (resolver, rest): (Vec<_>, Vec<_>) =
        all.partition(|(path, _)| path == "resolve.rs" || path.starts_with("resolve/"));
    assert!(resolver.len() > 3 && rest.len() > 10);
    [resolver, rest]
}

#[test]
fn t100_nothing_in_memory_starts_a_check() {
    let [resolver, rest] = resolver_and_rest();
    for (path, text) in &rest {
        for name in ["Resolver", "resolve::", "CheckoutGit", ".checkout("] {
            assert!(!text.contains(name), "{path} names {name}");
        }
    }
    for (path, text) in resolver.iter().chain(&rest) {
        for call in [".check_project(", ".check_node(", ".check_at_commit("] {
            assert!(!text.contains(call), "{path} calls {call}");
        }
    }
}

#[test]
fn t67_the_resolver_knows_no_lock_and_no_repo() {
    let [resolver, _] = resolver_and_rest();
    for (path, text) in resolver {
        for name in [
            "RepoLock",
            "MemoryRepo",
            "MemoryReader",
            "crate::lock",
            "crate::repo",
        ] {
            assert!(!text.contains(name), "{path} names {name}");
        }
    }
}

#[test]
fn t77_what_the_resolver_looks_at_itself() {
    let [resolver, _] = resolver_and_rest();
    let mut looks = Vec::new();
    for (path, text) in resolver {
        for name in [
            "File::",
            "OpenOptions",
            "Command",
            "svapna_winsys",
            "read_link",
        ] {
            assert!(!text.contains(name), "{path} names {name}");
        }
        let used = text
            .lines()
            .filter(|line| line.contains("fs::") && !line.starts_with("use "));
        looks.extend(used.map(|line| line.trim().to_owned()));
    }
    let want = [
        "match fs::symlink_metadata(&git_dir) {",
        "if !fs::metadata(&self.git_dir).is_ok_and(|m| m.is_dir()) {",
        "let packs = match fs::read_dir(self.git_dir.join(\"objects\").join(\"pack\")) {",
    ];
    assert_eq!(looks, want);
}
