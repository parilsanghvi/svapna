//! What the review's code must not name or change (L2, L5, N3, N8, N9, P8): the static rows of T-O6-01, 05, 82 and 85.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const STEP: &str = "crates/agent/src/workspace/review.rs";
const GATE: &str = "crates/agent/src/gate/review.rs";

/// T-O6-01 (the $0 rule): no test file here reads a key or the real profile, is ignored, or reads the wall clock.
#[test]
fn t01_no_key_no_profile_no_clock() {
    let dir = repo().join("crates/daemon/tests/o6");
    let mut files = 0;
    for e in std::fs::read_dir(dir).expect("the o6 folder").flatten() {
        let text = std::fs::read_to_string(e.path()).expect("source");
        for word in [
            concat!("_API", "_KEY"),
            concat!("USER", "PROFILE"),
            concat!("#[ig", "nore"),
            concat!("SystemTime", "::now"),
            concat!("Instant", "::now"),
        ] {
            assert!(!text.contains(word), "{:?} has {word}", e.file_name());
        }
        files += 1;
    }
    assert!(files >= 9, "{files} files");
}

/// T-O6-05 (L2, L5): the step is beside P2.8's bring-back, writes no file of its own, and is the only way a close brings back.
#[test]
fn t05_where_the_step_lives() {
    assert!(read("crates/agent/src/workspace/mod.rs").contains("mod review;"));
    let step = read(STEP);
    for word in ["fs::", "File::", "append_"] {
        assert!(!step.contains(word), "{STEP} has {word}");
    }
    let daemon = read("crates/daemon/src/chats.rs");
    let closes: Vec<&str> = daemon.split("BringTrigger::Closed(").skip(1).collect();
    assert_eq!(closes.len(), 1, "S1: only the step's own answer");
    let before = daemon.split("BringTrigger::Closed(").next().expect("text");
    let last = before.rfind("Closed::Bring =>").expect("the step's arm");
    assert!(before.len() - last < 80, "S1");
    let clicks = daemon.matches("BringTrigger::Click)").count();
    assert_eq!(clicks, 1, "U5: only the step's own answer");
}

/// T-O6-82 (P8): the window and the relay both list `review.answer` and `review.diff`, and neither a made-up method.
#[test]
fn t82_allow_lists() {
    for (file, name) in [
        ("app/src-tauri/src/relay.rs", "method::REVIEW_ANSWER,"),
        ("app/src-tauri/src/relay.rs", "method::REVIEW_DIFF,"),
        ("app/src/relay/types.ts", "\"review.answer\","),
        ("app/src/relay/types.ts", "\"review.diff\","),
    ] {
        let text = read(file);
        assert!(text.contains(name), "{file}");
        assert!(!text.contains("review.delete"), "{file}");
    }
}

/// T-O6-85 (N3): neither half reads a diff's size, a cut flag or a count of references.
#[test]
fn t85_no_size_no_count() {
    for file in [STEP, GATE] {
        let text = read(file);
        for word in [
            "additions",
            "deletions",
            "insertions",
            "numstat",
            "diff_bytes",
            "references",
            "Patch",
        ] {
            assert!(!text.contains(word), "{file} has {word}");
        }
    }
}

/// T-O6-85, 28 (N9, F8): a reason's detail is a closed set of words, and nothing here writes a user's message.
#[test]
fn t85_no_model_text_in_a_reason() {
    let wire = read("app/src/generated/ReviewReason.ts");
    assert!(wire.contains("detail?: ReviewDetail"), "{wire}");
    for file in [STEP, GATE] {
        let text = read(file);
        for word in ["userMessage", "UserMessage", "Role::User", "harnessNote"] {
            assert!(!text.contains(word), "{file} has {word}");
        }
    }
}
