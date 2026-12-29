//! What the evening's code may reach, read from its text (T-D5-68).

use std::path::{Path, PathBuf};

fn files(folder: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).expect("a folder");
    let all = all.map(|entry| entry.expect("an entry").path());
    all.flat_map(|path| {
        if path.is_dir() {
            files(&path)
        } else {
            vec![path]
        }
    })
    .collect()
}

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).expect("a file")
}

/// Every file of the evening's own.
fn evening() -> Vec<PathBuf> {
    let folders = ["across", "bench", "debate", "grouping"];
    let own = folders.iter().flat_map(|name| files(&src().join(name)));
    let single = ["asking.rs", "evening.rs", "settle.rs"];
    own.chain(single.map(|name| src().join(name))).collect()
}

/// The constants of a text that are a number, with it.
fn numbers(text: &str) -> Vec<(&str, u64)> {
    let lines = text.lines().filter_map(|line| {
        let (_, rest) = line.split_once("const ")?;
        let (name, rest) = rest.split_once(':')?;
        let value = rest.split_once('=')?.1.trim().trim_end_matches(';');
        Some((name, value.replace('_', "").parse().ok()?))
    });
    lines.collect()
}

#[test]
fn t68_the_numbers_stand_in_one_file() {
    let text = read(&src().join("numbers.rs"));
    let known = numbers(&text);
    for number in [
        ("NIGHTS", 3),
        ("LINES", 120),
        ("BEHAVIOR_SPAN", 5),
        ("AFTER_REJECTION", 3),
        ("TYPED_AFTER_REJECTION", 2),
        ("ACTIVE_DAYS", 20),
        ("CALENDAR_DAYS", 60),
        ("WITH_WORDS", 20),
        ("SHOWN", 8),
        ("AGAINST", 3),
        ("ANSWER_TOKENS", 8_000),
        ("MOST", 20),
        ("BENCH_DAYS", 3),
        ("BEHAVIOR_BENCH_DAYS", 5),
        ("LONGEST", 30),
    ] {
        assert!(known.contains(&number), "{number:?}: {known:?}");
    }
    let sources = text
        .split_once("fn sources_needed")
        .expect("SO2's counts")
        .1;
    let sources = sources.split_once("\n}").expect("its end").0;
    assert!(sources.contains("AiFailure => 2,"), "{sources}");
    assert!(sources.contains("Kind::Behavior => 4,"), "{sources}");

    let others = ["POINTER_SUMMARY", "POINTER_TITLE", "FIRST_SCORE"];
    for file in evening() {
        let text = read(&file);
        let mut own = numbers(&text);
        own.retain(|(name, _)| !others.contains(name));
        assert_eq!(own, [], "{}", file.display());
        let code = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"));
        for line in code {
            let mut words = line.split(|c: char| !c.is_alphanumeric() && c != '_');
            let found = words.any(|word| ["8000", "120", "60"].contains(&&*word.replace('_', "")));
            assert!(!found, "{}: {line}", file.display());
        }
    }
}

#[test]
fn t68_a_model_is_reached_only_through_the_caller() {
    for file in evening() {
        let text = read(&file);
        for word in [
            "GeminiProvider",
            "ModelProvider",
            "Transport",
            "HttpRequest",
            "std::fs",
        ] {
            assert!(!text.contains(word), "{} reaches {word}", file.display());
        }
    }
}

/// The days of the bench, and what is compared, are worked out without a model, a clock or a file.
#[test]
fn t68_the_days_are_pure() {
    for name in ["bench/due.rs", "bench/file.rs"] {
        let text = read(&src().join(name));
        for word in ["Clock", "SystemTime", "Instant", "Caller", "async "] {
            assert!(!text.contains(word), "{name} reaches {word}");
        }
    }
}
