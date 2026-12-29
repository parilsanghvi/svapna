//! The program is ours, and nothing else goes by the numbers (T-D8-24).

use std::path::{Path, PathBuf};

fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn sources(dir: &Path) -> Vec<(String, String)> {
    let mut all = Vec::new();
    let mut folders: Vec<PathBuf> = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end == "rs") {
                let name = path.strip_prefix(dir).expect("inside").to_string_lossy();
                let text = std::fs::read_to_string(&path).expect("a source");
                all.push((name.replace('\\', "/"), text));
            }
        }
    }
    all.sort();
    all
}

/// The code of a line, without its comment.
fn code(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
}

#[test]
fn t24_the_program_is_an_example_only() {
    let manifest = std::fs::read_to_string(crate_dir().join("Cargo.toml")).expect("Cargo.toml");
    assert!(!manifest.contains("[[bin]]"), "{manifest}");
    assert!(crate_dir().join("examples/report.rs").is_file());
    assert!(!crate_dir().join("src/main.rs").exists());
    assert!(!crate_dir().join("src/bin").exists());
}

#[test]
fn t24_the_numbers_stand_once() {
    let own = sources(&crate_dir().join("src/helping"));
    let example = std::fs::read_to_string(crate_dir().join("examples/report.rs"));
    let example = ("report.rs".to_owned(), example.expect("the example"));
    for number in ["30", "20", "25"] {
        let mut found = Vec::new();
        for (name, text) in own.iter().chain([&example]) {
            for line in code(text) {
                let is_part = |c: char| c.is_alphanumeric() || c == '_';
                let words = line.split(|c| !is_part(c));
                found.extend(words.filter(|word| *word == number).map(|_| name.as_str()));
            }
        }
        assert_eq!(found, ["numbers.rs"], "{number}");
    }
}

/// Which files take the lines apart; `history.rs` and `night.rs` for a late cause (D7 PT3) and a fresh memory (D8 RE1), D10a's views for the day a memory was last used, what a night made and the undo.
#[test]
fn t24_who_reads_the_lines() {
    let wanted = [
        (
            "TaskMemory",
            vec!["helping/records.rs", "scores/history.rs", "view/marks.rs"],
        ),
        (
            "Dreamed",
            vec![
                "helping/records.rs",
                "scores/night.rs",
                "view/run.rs",
                "view/undo.rs",
            ],
        ),
        ("UserChanged", vec!["helping/records.rs"]),
    ];
    // They are made there, or left alone.
    let others = [
        "change.rs",
        "helping/record.rs",
        "state.rs",
        "writer/build.rs",
        "writer/commit.rs",
    ];
    let all = sources(&crate_dir().join("src"));
    for (event, readers) in wanted {
        let name = format!("Event::{event} ");
        let has = |text: &str| code(text).any(|line| line.contains(&name));
        let found = all.iter().filter(|(_, text)| has(text));
        let found: Vec<&str> = found.map(|(file, _)| file.as_str()).collect();
        let found: Vec<&str> = found
            .into_iter()
            .filter(|file| !others.contains(file))
            .collect();
        assert_eq!(found, readers, "{event}");
    }
}

#[test]
fn t24_the_code_knows_no_provider_and_writes_nothing() {
    for (name, text) in sources(&crate_dir().join("src/helping")) {
        for word in [
            "gemini",
            "svapna_provider",
            "Op::",
            "commit_night",
            "fs::write",
            "Bench",
            "Score",
        ] {
            assert!(
                code(&text).all(|line| !line.contains(word)),
                "{name}: {word}"
            );
        }
    }
}
