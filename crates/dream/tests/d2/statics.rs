//! What the sources must hold (T-D2-20 and 63, as far as no look into git is needed).

use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;

use svapna_dream::{CorrectedBy, Outcome, TaskFacts, UserMessage, closes_on, label};
use svapna_memory::Date;

/// D2's source files by name, with one space between words.
fn sources() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/labels");
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).expect("src/labels").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(entry.path()).expect("a source");
        let words: Vec<&str> = text.split_whitespace().collect();
        all.push((name, words.join(" ")));
    }
    all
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
        for never in ["SystemTime::now", "Command", "std::fs", "std::env"] {
            assert!(!text.contains(never), "{file}: {never}");
        }
    }
}

#[test]
fn t20_a_message_has_no_text() {
    let message = UserMessage { seq: 1, at: None };
    let UserMessage { seq, at } = message;
    assert_eq!((seq, at), (1, None));
}
