//! Checks on the O2 tests and constants themselves, and on the Auto notice: T-O2-01, 02, 60.

use std::path::{Path, PathBuf};

use crate::w::W;

fn crates() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.parent().expect("crates").to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten() {
        let path = e.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// T-O2-01: the labs are in the shared lab folder (P1.0 C24.11), and no O2 test reads a key, names the real profile or is a live test.
#[test]
fn t01_labs_and_keys() {
    let w = W::new("t01");
    let labs = crate::fixture::lab::base();
    assert!(w.lab.base().starts_with(labs), "{}", labs.display());
    let mut files = Vec::new();
    for dir in ["agent/tests/o2", "daemon/tests/o2"] {
        rust_files(&crates().join(dir), &mut files);
    }
    for file in ["policy/tests/o2.rs", "protocol/tests/o2.rs"] {
        files.push(crates().join(file));
    }
    files.push(crates().join("store/tests/p1_2/o2.rs"));
    let banned = [
        ["API", "_KEY"].concat(),
        ["USER", "PROFILE"].concat(),
        ["git", "config --global"].concat(),
    ];
    for file in &files {
        let text = std::fs::read_to_string(file).expect("a test file");
        for word in &banned {
            assert!(!text.contains(word), "{word} in {}", file.display());
        }
        for line in text.lines().filter(|l| l.starts_with("#[ignore")) {
            let known = line.contains("o2_heavy") || line.contains("started by");
            assert!(known, "{line} in {}", file.display());
        }
    }
    assert!(files.len() > 10, "{files:?}");
}

/// T-O2-02: the shared copy limit is the spec's 10 minutes and its two caps are code constants (I1, I9).
#[test]
fn t02_constants() {
    let src = crates().join("agent/src/workspace");
    let read = |name: &str| std::fs::read_to_string(src.join(name)).expect(name);
    assert!(read("prepare.rs").contains("COPY_TIMEOUT: Duration = Duration::from_secs(600);"));
    let ignored = read("ignored.rs");
    for line in ["MAX_FILES: u64 = 20_000;", "MAX_LISTED: usize = 1_000;"] {
        assert!(ignored.contains(line), "{line}");
    }
}

/// T-O2-60: installs run in Auto only under a notice that names them, version 2 or later (U4, N10, O8).
#[test]
fn t60_the_notice_names_the_install() {
    const { assert!(svapna_protocol::AUTO_NOTICE_VERSION >= 2) };
    let copy = crates().join("../app/src/model/copy.ts");
    let copy = std::fs::read_to_string(copy).expect("copy.ts");
    let notice = copy.split("export const AUTO_NOTICE = `").nth(1);
    let notice = notice
        .and_then(|n| n.split('`').next())
        .expect("the notice");
    for part in [
        "install command",
        "without the judge",
        "before Auto decides anything",
    ] {
        assert!(notice.contains(part), "{part}");
    }
}
