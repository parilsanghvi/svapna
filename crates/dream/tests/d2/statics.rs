//! What the sources must hold (T-D2-20 and 63, as far as no look into git is needed).

use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;

use svapna_dream::{CorrectedBy, Outcome, TaskFacts, UserMessage, closes_on, label};
use svapna_memory::Date;

use crate::h::{files_below, slash};

/// D2's source files by their path below `src/labels`, with one space between words.
fn sources() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/labels");
    let words = |(path, bytes): (std::path::PathBuf, Vec<u8>)| {
        let text = String::from_utf8(bytes).expect("a source");
        let words: Vec<&str> = text.split_whitespace().collect();
        (slash(&path), words.join(" "))
    };
    files_below(&dir).into_iter().map(words).collect()
}

/// One source.
fn of<'a>(all: &'a [(String, String)], name: &str) -> &'a str {
    let found = all.iter().find(|(file, _)| file == name);
    &found.unwrap_or_else(|| panic!("no {name}")).1
}

#[test]
fn t63_each_number_is_defined_once() {
    let all = sources();
    for number in [
        "const ACTIVE_DAYS: usize = 3;",
        "const CALENDAR_DAYS: u32 = 14;",
        "const UNREAD_DAYS: u32 = 14;",
    ] {
        let name = number.split(':').next().expect("a name");
        let files: Vec<&str> = all
            .iter()
            .filter(|(_, text)| text.contains(name))
            .map(|(file, _)| file.as_str())
            .collect();
        assert_eq!(files, ["numbers.rs"], "{name}");
        let numbers = all.iter().find(|(file, _)| file == "numbers.rs");
        assert!(numbers.expect("numbers.rs").1.contains(number), "{number}");
    }
}

#[test]
fn t63_the_pure_functions() {
    let _: fn(&TaskFacts, &BTreeSet<CorrectedBy>, SystemTime) -> Outcome = label;
    let _: fn(&Date, &BTreeSet<Date>) -> Date = closes_on;
    for (file, text) in sources() {
        for never in ["SystemTime::now", "Command", "std::env", "std::process"] {
            assert!(!text.contains(never), "{file}: {never}");
        }
        let reads = text.matches("std::fs").count();
        let allowed = text.matches("std::fs::symlink_metadata").count();
        assert_eq!(reads, allowed, "{file} reads a file");
        assert!(file == "git/look.rs" || reads == 0, "{file}");
    }
}

/// T-D2-63: what decides that work was undone sees lines and paths alone, and nothing of who, when or where.
#[test]
fn t63_undoes_sees_only_lines() {
    let all = sources();
    for file in ["git/undoes.rs", "git/patch.rs"] {
        for never in [
            "Clock",
            "HistoryGit",
            "GuardedGit",
            "BranchName",
            "PathBuf",
            "Store",
            "author",
            "message",
        ] {
            assert!(!of(&all, file).contains(never), "{file}: {never}");
        }
    }
}

/// T-D2-63: each number of the look is defined once.
#[test]
fn t63_the_numbers_of_the_look() {
    let store = Path::new(env!("CARGO_MANIFEST_DIR")).join("../store/src/git");
    let mut all = sources();
    for name in ["history.rs", "run.rs", "modes.rs"] {
        let text = std::fs::read_to_string(store.join(name)).expect(name);
        let words: Vec<&str> = text.split_whitespace().collect();
        all.push((format!("store/{name}"), words.join(" ")));
    }
    for number in [
        "const TEXT: usize = 3;",
        "const SURE: usize = 12;",
        "const QUESTIONS: usize = 20;",
        "const RUN_LIMIT: Duration = Duration::from_mins(5);",
        "const READ_TIMEOUT: Duration = Duration::from_secs(10);",
        "const MAX_COMMITS: usize = 500;",
        "const MAX_PATHS: usize = 100;",
        "const MAX_PATH_BYTES: usize = 8 * 1024;",
    ] {
        let name = number.split('=').next().expect("a name");
        let found = |what: &str| all.iter().filter(|(_, text)| text.contains(what)).count();
        assert_eq!((found(name), found(number)), (1, 1), "{number}");
    }
}

#[test]
fn t20_a_message_has_no_text() {
    let message = UserMessage { seq: 1, at: None };
    let UserMessage { seq, at } = message;
    assert_eq!((seq, at), (1, None));
}
