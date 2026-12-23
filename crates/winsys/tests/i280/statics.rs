//! Source checks: one way to create a process, never suspended (PS-T8, PS-T24).

use std::path::{Path, PathBuf};

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("source folder").flatten() {
        let path = e.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|x| x == "rs") {
            found.push(path);
        }
    }
}

/// The product files whose code, without comments and test modules, holds `word`.
fn naming(word: &str) -> Vec<String> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in std::fs::read_dir(&crates).expect("crates").flatten() {
        let src = krate.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    assert!(files.len() > 50, "only {} source files found", files.len());
    files
        .into_iter()
        .filter(|path| {
            let text = std::fs::read_to_string(path).expect("source");
            let product = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
            product
                .lines()
                .any(|l| !l.trim_start().starts_with("//") && l.contains(word))
        })
        .map(|p| {
            let p = p.strip_prefix(&crates).unwrap_or(&p);
            p.display().to_string().replace('\\', "/")
        })
        .collect()
}

/// PS-T8: no product code creates a process suspended, resumes one or puts a running one in a job (PS3).
#[test]
fn ps_t8_nothing_suspended_or_resumed() {
    for word in [
        "CREATE_SUSPENDED",
        "ResumeThread",
        "NtResumeProcess",
        "AssignProcessToJobObject",
    ] {
        assert_eq!(naming(word), Vec::<String>::new(), "{word}");
    }
}

/// PS-T24: one module creates svapna's children, one starts the daemon itself, and only winsys touches Rust's `Command` (PS1, X10).
#[test]
fn ps_t24_one_way_to_start_a_process() {
    let mut found = naming("CreateProcessW");
    found.sort();
    assert_eq!(found, ["winsys/src/create.rs", "winsys/src/process.rs"]);
    assert!(
        naming("process::Command")
            .iter()
            .all(|f| f.starts_with("winsys/src/"))
    );
}
