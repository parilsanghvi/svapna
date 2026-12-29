//! What the sources and the lock file must hold (T-D1-68).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const US: &str = "svapna-dream";

fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.ancestors().nth(2).expect("the repo").to_path_buf()
}

fn read(path: &Path) -> String {
    let text = std::fs::read_to_string(path);
    text.unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// What each package in `Cargo.lock` depends on.
fn packages() -> BTreeMap<String, Vec<String>> {
    let lock = read(&root().join("Cargo.lock"));
    let mut all = BTreeMap::<String, Vec<String>>::new();
    for part in lock.split("[[package]]").skip(1) {
        let name = part
            .lines()
            .find_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"'));
        let needs = part
            .lines()
            .filter_map(|l| l.strip_prefix(" \"")?.strip_suffix("\","));
        let needs = needs.map(|need| need.split(' ').next().unwrap_or(need).to_owned());
        all.entry(name.expect("a name").to_owned())
            .or_default()
            .extend(needs);
    }
    all
}

fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("list").flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out
}

#[test]
fn t68_dependencies() {
    let all = packages();
    let ours = |name: &String| name.starts_with("svapna-");
    let direct: BTreeSet<&str> = all[US]
        .iter()
        .filter(|name| ours(name))
        .map(String::as_str)
        .collect();
    let want = [
        US,
        "svapna-memory",
        "svapna-protocol",
        "svapna-provider",
        "svapna-store",
        "svapna-winsys",
    ];
    assert_eq!(direct, BTreeSet::from(want));
    let (mut seen, mut next) = (BTreeSet::new(), vec![US.to_owned()]);
    while let Some(name) = next.pop() {
        if seen.insert(name.clone()) {
            next.extend(all[&name].clone());
        }
    }
    for never in ["svapna-agent", "svapna-judge"] {
        assert!(!seen.contains(never), "{never}: {seen:?}");
    }
    // Its tests turn its own `test-support` on, so the lock file has it under itself.
    let users = all
        .iter()
        .filter(|(name, needs)| *name != US && needs.iter().any(|need| need == US));
    let users: Vec<&String> = users.map(|(name, _)| name).collect();
    assert_eq!(users, ["svapna-daemon"], "who needs it");
    let members = read(&root().join("Cargo.toml"));
    assert!(
        members.contains("\"crates/dream\""),
        "`cargo deny` covers the workspace's crates"
    );
}

#[test]
fn t68_callers() {
    let mut dirs = vec![root().join("app").join("src-tauri").join("src")];
    for entry in std::fs::read_dir(root().join("crates"))
        .expect("crates")
        .flatten()
    {
        dirs.push(entry.path().join("src"));
    }
    let dream = root().join("crates").join("dream");
    let memory = root().join("crates").join("memory");
    let layout = root().join("crates/store/src/layout.rs");
    let config = root().join("crates/store/src/config.rs");
    let paths = [
        "dreams_dir",
        "dream_runs_dir",
        "dream_run_dir",
        "dream_candidates",
        "dream_pending",
        "dreams_broken",
    ];
    let calls = ["write_run(", "at_live(", "find_run("];
    let mut seen = 0;
    for file in dirs.iter().flat_map(|dir| sources(dir)) {
        if file.starts_with(&dream) {
            continue;
        }
        seen += 1;
        let (mut text, name) = (read(&file), file.display());
        if file == config {
            // The keys of `[dreams]` in config.toml, no folder.
            text = text.replacen("table(root, \"dreams\", ", "", 1);
            text = text.replace("(\"dreams\", ", "");
        }
        if file != layout {
            for path in paths
                .iter()
                .chain(&["\"dreams\"", "\"dreams\\\\", "\"dreams/"])
            {
                assert!(!text.contains(path), "{name}: {path}");
            }
        }
        if !file.starts_with(&memory) {
            for call in calls {
                assert!(!text.contains(call), "{name}: {call}");
            }
        }
    }
    assert!(seen > 100, "{seen}");
}

#[test]
fn t68_memory_is_changed_through_one_call() {
    let mut writes = 0;
    for file in sources(&root().join("crates").join("dream").join("src")) {
        let text: String = read(&file).split_whitespace().collect();
        writes += text.matches(".write_run(").count();
        for other in [
            "memory.write(",
            "repo.write(",
            "memory.start_fresh(",
            "repo.start_fresh(",
            ".acknowledge(",
            ".revert(",
            ".recheck(",
            ".check_outside(",
            ".gc(",
        ] {
            assert!(!text.contains(other), "{}: {other}", file.display());
        }
    }
    assert_eq!(writes, 1);
}
