//! What the sources and the lock file must hold (T-M1-51, 155, 182).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.ancestors().nth(2).expect("the repo").to_path_buf()
}

fn read(path: &Path) -> String {
    let text = std::fs::read_to_string(path);
    text.unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// Each package in `Cargo.lock` with what it depends on; one of ours has no source.
fn packages() -> BTreeMap<String, (bool, Vec<String>)> {
    let lock = read(&root().join("Cargo.lock"));
    lock.split("[[package]]")
        .skip(1)
        .map(|part| {
            let field = |key: &str| {
                let start = format!("{key} = \"");
                part.lines()
                    .find_map(|l| Some(l.strip_prefix(&start)?.trim_end_matches('"').to_owned()))
            };
            let needs = part
                .lines()
                .filter_map(|l| l.strip_prefix(" \"")?.strip_suffix("\","))
                .map(|need| need.split(' ').next().unwrap_or(need).to_owned())
                .collect();
            let name = field("name").expect("a name");
            (name, (field("source").is_none(), needs))
        })
        .fold(BTreeMap::new(), |mut all, (name, (ours, needs))| {
            let entry: &mut (bool, Vec<String>) = all.entry(name).or_default();
            entry.0 |= ours;
            entry.1.extend::<Vec<String>>(needs);
            all
        })
}

/// Every package these reach, themselves included.
fn reach(all: &BTreeMap<String, (bool, Vec<String>)>, from: Vec<String>) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut next = from;
    while let Some(name) = next.pop() {
        if seen.insert(name.clone()) {
            next.extend(all[&name].1.clone());
        }
    }
    seen
}

fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("list").flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(sources(&path));
        } else {
            out.push(path);
        }
    }
    out
}

#[test]
fn t51_no_source_sets_immune() {
    let files = sources(&root().join("crates").join("memory").join("src"));
    assert!(files.len() > 10);
    for file in files {
        let text = read(&file);
        assert!(!text.contains("immune: true"), "{}", file.display());
        assert!(!text.contains("immune = true"), "{}", file.display());
    }
}

#[test]
fn t155_dependencies() {
    let all = packages();
    let memory = "svapna-memory".to_owned();
    let ours = reach(&all, vec![memory.clone()]);
    assert!(all[&memory].1.contains(&"svapna-store".to_owned()));
    assert!(!ours.contains("svapna-agent"), "{ours:?}");
    let others = all
        .iter()
        .filter(|(name, (ours, needs))| *ours && **name != memory && !needs.contains(&memory))
        .map(|(name, _)| name.clone())
        .collect();
    let others = reach(&all, others);
    let new: Vec<&String> = ours
        .iter()
        .filter(|name| **name != memory && !others.contains(*name))
        .collect();
    assert!(new.is_empty(), "only svapna-memory needs {new:?}");
}

#[test]
fn t182_what_the_reader_offers() {
    let src = root().join("crates").join("memory").join("src");
    let mut files = vec![src.join("read.rs")];
    for entry in std::fs::read_dir(src.join("read")).expect("list").flatten() {
        files.push(entry.path());
    }
    let mut found = BTreeSet::new();
    for file in files {
        let text = read(&file);
        for block in text.split("\nimpl MemoryReader {\n").skip(1) {
            let block = block.split("\n}\n").next().unwrap_or(block);
            found.extend(block.lines().filter_map(|line| {
                let name = line.strip_prefix("    pub fn ")?;
                Some(name.split('(').next()?.to_owned())
            }));
        }
    }
    let reads = [
        "trusted_commit",
        "read_tree",
        "tree_view",
        "read_node",
        "read_bench",
        "read_memory",
        "read_tombstones",
        "read_blob",
        "history",
        "memory_history",
        "history_goes_on",
        "find_run",
        "commits_since",
        "commits_since_dream",
        "whole_line",
        "commit_of",
        "is_on_line",
        "new_id",
        "read_live",
        "check_live",
    ];
    // `process_ids` is built for tests only.
    let rest = ["new", "stop", "starts", "process_ids"];
    let want: BTreeSet<String> = reads.into_iter().chain(rest).map(str::to_owned).collect();
    assert_eq!(found, want);
}
