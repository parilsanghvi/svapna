//! One door into memory, by the source text (T-D3-58).

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    own.parent().expect("crates").to_path_buf()
}

/// Every source file of a crate, by its path below `src`.
fn sources(name: &str) -> Vec<(String, String)> {
    fn walk(dir: &Path, all: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            if entry.file_type().expect("its type").is_dir() {
                walk(&entry.path(), all);
            } else {
                all.push(entry.path());
            }
        }
    }
    let src = root().join(name).join("src");
    let mut all = Vec::new();
    walk(&src, &mut all);
    let read = all.into_iter().map(|path| {
        let below = path.strip_prefix(&src).expect("below src");
        let text = std::fs::read_to_string(&path).expect("a source file");
        (below.to_string_lossy().replace('\\', "/"), text)
    });
    read.collect()
}

/// The files that have this text, one entry for each time.
fn places(files: &[(String, String)], text: &str) -> Vec<String> {
    let each = files
        .iter()
        .flat_map(|(name, body)| body.matches(text).map(move |_| name.clone()));
    each.collect()
}

#[test]
fn t58_one_door_into_memory() {
    let dream = sources("dream");
    assert_eq!(places(&dream, ".write_run("), ["commit.rs"]);
    assert_eq!(
        places(&dream, ".commit_with("),
        ["commit.rs", "writer/commit.rs"]
    );
    assert_eq!(places(&dream, "pub(crate) fn commit_with("), ["commit.rs"]);
    assert_eq!(places(&dream, "pub fn commit_night("), ["writer/commit.rs"]);
    let (_, commit) = dream
        .iter()
        .find(|(name, _)| name == "commit.rs")
        .expect("commit.rs");
    let (before, _) = commit
        .split_once("    pub fn commit(")
        .expect("the closure's form");
    let last = before.trim_end().rsplit('\n').next().expect("a line");
    assert_eq!(last.trim(), "#[cfg(feature = \"test-support\")]");
    for other in [
        ".acknowledge(",
        ".revert(",
        "memory.write(",
        "memory.start_fresh(",
    ] {
        assert_eq!(places(&dream, other), Vec::<String>::new(), "{other}");
    }
    for word in [
        "rusqlite",
        "INSERT INTO",
        "CREATE TABLE",
        "memory.git",
        "memory.state.json",
    ] {
        assert_eq!(places(&dream, word), Vec::<String>::new(), "{word}");
    }
}

#[test]
fn t58_memory_knows_nothing_of_dreams() {
    let memory = sources("memory");
    assert_eq!(places(&memory, "svapna_dream"), Vec::<String>::new());
    let manifest = std::fs::read_to_string(root().join("memory").join("Cargo.toml"));
    assert!(!manifest.expect("the manifest").contains("svapna-dream"));
}

/// Only names, counts and flags go into the night's line.
#[test]
fn t58_the_writer_has_one_line_of_its_own() {
    let all = sources("dream").into_iter();
    let writer: Vec<_> = all
        .filter(|(name, _)| name.starts_with("writer/"))
        .collect();
    assert_eq!(places(&writer, "tracing::info!"), ["writer/commit.rs"]);
    assert_eq!(places(&writer, "tracing::warn!"), ["writer/commit.rs"]);
}
