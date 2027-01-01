//! Static checks over the repo's source (T-I187-12, 41, 58, 59; T-P2.2-117).

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("repo root")
        .to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            if e.file_name() != "target" {
                rust_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Non-test source files under `crates/`, `/`-separated and relative to the repo.
fn sources(root: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    files
        .into_iter()
        .filter_map(|p| {
            let rel = p
                .strip_prefix(root)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/");
            let test = rel.split('/').any(|c| c == "tests" || c == "benches");
            (!test).then(|| (rel, std::fs::read_to_string(&p).unwrap_or_default()))
        })
        .collect()
}

/// T-I187-12: the guard is defined once, in `store::git::checkout_guard`, with single-line doc comments (H8).
#[test]
fn t12_the_guard_is_defined_once() {
    let root = repo_root();
    let guard = root.join("crates/store/src/git/checkout_guard.rs");
    assert!(guard.is_file());
    assert!(!root.join("crates/store/src/git/mod.rs").exists());
    let git_rs = std::fs::read_to_string(root.join("crates/store/src/git.rs")).expect("git.rs");
    assert!(git_rs.contains("pub mod checkout_guard;"));
    for (rel, text) in sources(&root) {
        if rel == "crates/store/src/git/checkout_guard.rs" {
            continue;
        }
        for s in [
            "GIT_ALLOW_PROTOCOL",
            "protocol.ext.allow",
            "core.alternateRefsCommand",
            "core.hooksPath=NUL",
            "submodule.recurse=false",
            "diff.submodule=short",
        ] {
            assert!(!text.contains(s), "{rel} holds a copy of the guard: {s}");
        }
    }
    let runner =
        std::fs::read_to_string(root.join("crates/store/src/git/run.rs")).expect("the runner");
    assert!(runner.contains("use super::checkout_guard;"));
    assert!(runner.contains("checkout_guard::apply("));
    let agent = std::fs::read_to_string(root.join("crates/agent/src/workspace/git.rs"))
        .expect("agent git.rs");
    assert!(agent.contains("svapna_store::git::run"));
    let cargo =
        std::fs::read_to_string(root.join("crates/agent/Cargo.toml")).expect("agent Cargo.toml");
    assert!(cargo.contains("svapna-store"));
    let text = std::fs::read_to_string(&guard).expect("guard");
    assert!(!text.contains("/*"));
    let lines: Vec<&str> = text.lines().collect();
    for (i, w) in lines.windows(2).enumerate() {
        assert!(
            !(w[0].trim_start().starts_with("///") && w[1].trim_start().starts_with("///")),
            "a doc comment of more than one line at line {}",
            i + 1
        );
    }
}

/// The files that start a process, by the patterns that start one.
fn launchers(files: &[(String, String)]) -> Vec<String> {
    let mut v: Vec<String> = files
        .iter()
        .filter(|(rel, _)| !rel.ends_with("/build.rs") && rel != "crates/protocol/build_id.rs")
        .filter(|(_, text)| {
            [
                "Command::new",
                "tokio::process",
                "CreateProcess",
                "ShellExecute",
            ]
            .iter()
            .any(|p| text.contains(p))
        })
        .map(|(rel, _)| rel.clone())
        .collect();
    v.sort();
    v
}

/// T-I187-58: no new file starts a process, so a third git runner is seen in review (A12, H1); `sign_in.rs` starts `ant`, in a test build alone (Claude C6 R8).
#[test]
fn t58_no_new_process_launcher() {
    let allow = [
        "crates/agent/src/shell/find.rs",
        "crates/mcp/src/program.rs",
        "crates/provider/src/sign_in.rs",
        "crates/store/src/git.rs",
        "crates/store/src/git/run.rs",
        "crates/winsys/src/command.rs",
        "crates/winsys/src/create.rs",
        "crates/winsys/src/job.rs",
        "crates/winsys/src/process.rs",
    ];
    assert_eq!(
        launchers(&sources(&repo_root())),
        allow.map(str::to_owned).to_vec()
    );
    let synthetic = vec![
        ("crates/x/src/a.rs".to_owned(), "fn a() {}".to_owned()),
        (
            "crates/x/src/b.rs".to_owned(),
            "let c = Command::new(exe);".to_owned(),
        ),
        ("crates/x/build.rs".to_owned(), "Command::new(x)".to_owned()),
    ];
    assert_eq!(launchers(&synthetic), vec!["crates/x/src/b.rs".to_owned()]);
}

/// T-I187-41: no source asks git for a signature, a three-way apply or a verify command (H7).
#[test]
fn t41_no_signature_or_three_way_arguments() {
    let root = repo_root();
    for (rel, text) in sources(&root) {
        if !(rel.starts_with("crates/store/src") || rel.starts_with("crates/agent/src")) {
            continue;
        }
        for s in [
            "\"--show-signature\"",
            "\"--3way\"",
            "\"verify-commit\"",
            "\"verify-tag\"",
            "%G",
        ] {
            assert!(!text.contains(s), "{rel} holds {s}");
        }
    }
}

/// T-I187-59: test names in both i187 targets state the rule, never how a plant works (H14).
#[test]
fn t59_test_names_state_the_rule() {
    let root = repo_root();
    let mut files = Vec::new();
    rust_files(&root.join("crates/store/tests/i187"), &mut files);
    rust_files(&root.join("crates/agent/tests/i187"), &mut files);
    assert_ne!(files.len(), 0);
    for f in files {
        let text = std::fs::read_to_string(&f).expect("test file");
        for line in text.lines() {
            let Some(name) = line.trim_start().strip_prefix("fn ") else {
                continue;
            };
            let name = name.split('(').next().unwrap_or("").to_lowercase();
            for word in [
                "exploit",
                "attack",
                "malicious",
                "hostile",
                "payload",
                "inject",
            ] {
                assert!(!name.contains(word), "{}: fn {name}", f.display());
            }
        }
    }
}

/// T-P2.2-117: only the fetch gives a call in the clone the checkout's path, right after the local check (G2, W3).
#[test]
fn t117_only_the_fetch_names_the_checkout() {
    let files = sources(&repo_root());
    let given = "info.top_path.as_os_str()";
    let naming: Vec<(&str, usize)> = files
        .iter()
        .map(|(rel, text)| (rel.as_str(), text.matches(given).count()))
        .filter(|(_, n)| *n > 0)
        .collect();
    assert_eq!(naming, [("crates/agent/src/workspace/prepare.rs", 1)]);
    let fetching: Vec<&str> = files
        .iter()
        .filter(|(rel, text)| !rel.starts_with("crates/policy/") && text.contains("\"fetch\""))
        .map(|(rel, _)| rel.as_str())
        .collect();
    assert_eq!(fetching, ["crates/agent/src/workspace/prepare.rs"]);
    let prepare = &files
        .iter()
        .find(|(rel, _)| rel == naming[0].0)
        .expect("prepare")
        .1;
    let after = &prepare[prepare.find(given).expect("the fetch")..];
    let check = after.find("check_local(&info.top_path)?").expect("a check");
    assert!(check < after.find(".run(").expect("the call"));
}
