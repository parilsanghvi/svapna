//! What M1's own sources never do (T-M1-139, 140, 158, 161, 171, the [S] parts).

use std::path::{Path, PathBuf};

fn sources() -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("list").flatten() {
            if entry.path().is_dir() {
                folders.push(entry.path());
            } else {
                let text = std::fs::read_to_string(entry.path()).expect("a source");
                found.push((entry.path(), text));
            }
        }
    }
    assert!(found.len() > 10, "{}", found.len());
    found
}

/// H3's two limits, and what it may never pass (T-M1-14, 199, 200).
#[test]
fn t199_t200_the_shipped_limits() {
    let sources = sources();
    let of = |name: &str| {
        let found = sources.iter().find(|(path, _)| path.ends_with(name));
        &found.expect("a source").1
    };
    let repair = of("repair.rs");
    for line in [
        "TESTS_TIMEOUT: Duration = Duration::from_secs(60)",
        "DROPS_TIMEOUT: Duration = Duration::from_secs(50)",
    ] {
        assert!(repair.contains(line), "{line}");
    }
    for word in ["remove_file", "set_pending", "record(", "prune"] {
        assert!(!repair.contains(word), "{word}");
    }
    assert!(of("gc.rs").contains("--prune=2.weeks.ago"));
    assert_eq!(holding("--prune"), ["gc.rs"]);
}

/// Where any source holds this text, by file name.
fn holding(what: &str) -> Vec<String> {
    let mut names: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| text.contains(what))
        .map(|(path, _)| {
            let name = path.file_name().expect("a name");
            name.to_string_lossy().into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn t139_t140_no_call_deletes_a_ref_or_shows_a_diff() {
    assert_eq!(holding("\"-d\""), ["repair.rs"], "H3's drop alone");
    for word in [
        "\"--delete\"",
        "\"--stdin\", \"delete",
        "\"delete ",
        "\"diff\"",
        "\"diff-tree\"",
        "\"log\"",
        "\"show\"",
        "\"--textconv\"",
        "\"reflog\"",
    ] {
        assert_eq!(holding(word), Vec::<String>::new(), "{word}");
    }
    // Only M2's resolver, which reads a user's checkout, asks what a symbolic ref names.
    let names = |text: &str| text.matches("\"symbolic-ref\"").count();
    for (path, text) in sources() {
        let reads = if path.ends_with("resolve/git.rs") {
            text.matches("&[\"symbolic-ref\", \"-q\", ").count()
        } else {
            0
        };
        assert_eq!(names(&text), reads, "{}", path.display());
    }
}

#[test]
fn t158_refs_are_never_written_as_files() {
    assert_eq!(
        holding("\"update-ref\""),
        ["operation.rs", "outside.rs", "repair.rs", "start.rs"]
    );
    let outside = sources();
    let (_, outside) = outside
        .iter()
        .find(|(path, _)| path.ends_with("outside.rs"))
        .expect("outside.rs");
    for word in ["fs::write", "File::create", "write_file", "rename"] {
        assert!(!outside.contains(word), "{word}");
    }
    for word in ["fs::remove_dir(", "remove_whole_file("] {
        assert_eq!(outside.matches(word).count(), 1, "a foreign live: {word}");
    }
    assert!(!outside.contains("remove_file("));
    assert!(!outside.contains("remove_dir_all"));
}

#[test]
fn t161_t171_only_a_caller_starts_fresh_and_the_folder_is_never_opened() {
    let calls: usize = sources()
        .iter()
        .map(|(_, text)| text.matches(".start_fresh()").count())
        .sum();
    assert_eq!(calls, 1, "the public call alone");
    assert_eq!(holding("memory_broken_dir("), ["fresh.rs"]);
    let sources = sources();
    let (_, fresh) = sources
        .iter()
        .find(|(path, _)| path.ends_with("fresh.rs"))
        .expect("fresh.rs");
    for word in [
        "read_dir",
        "File::",
        "fs::read",
        "fs::copy",
        "remove_dir_all",
        "remove_file",
    ] {
        assert!(!fresh.contains(word), "{word}");
    }
}
