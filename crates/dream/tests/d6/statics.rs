//! What the sources must hold: no chat and no check sets a dream's fields of a call (T-D6-38, PV1), and nothing wakes a sleeping PC (T-D6-57, MN3).

use std::path::{Path, PathBuf};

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

/// Who may set options of its own, and which: a chat (Claude C3 R1, R3, T1, C4 H4) and the strong check (C2 Q12, C6 J5).
const OWN_OPTIONS: [(&str, &[&str]); 2] = [
    (
        "agent/src/run.rs",
        &["signed_from", "reasoning_from", "notes", "cache"],
    ),
    ("judge/src/judge.rs", &["cache", "max_output_tokens"]),
];

/// The one option that a chat's summary sets on the chat's own request: the limit of its answer (b5 SU).
const SUMMARY_LIMIT: (&str, &str) = (
    "agent/src/run/summary.rs",
    "request.options.max_output_tokens = most;",
);

/// The text without its `CallOptions { .. }` values, and what stood inside each.
fn without_options(text: &str) -> (String, Vec<String>) {
    const OPEN: &str = "CallOptions {";
    let (mut rest, mut inside) = (String::new(), Vec::new());
    let mut left = text;
    while let Some(at) = left.find(OPEN) {
        let (before, value) = (&left[..at], &left[at + OPEN.len()..]);
        rest.push_str(before);
        if before.ends_with("-> ") {
            rest.push_str(OPEN);
            left = value;
            continue;
        }
        let mut depth = 1;
        let end = value
            .find(|c: char| {
                depth += i32::from(c == '{') - i32::from(c == '}');
                depth == 0
            })
            .expect("a closed value");
        inside.push(value[..end].to_owned());
        left = &value[end + 1..];
    }
    rest.push_str(left);
    (rest, inside)
}

/// The fields a value sets, and what it ends with.
fn fields(inside: &str) -> Vec<&str> {
    let mut depth = 0;
    inside
        .split(|c: char| {
            depth += i32::from("{([".contains(c)) - i32::from("})]".contains(c));
            c == ',' && depth == 0
        })
        .map(|one| one.split_once(": ").map_or(one, |(name, _)| name).trim())
        .filter(|name| !name.is_empty())
        .collect()
}

#[test]
fn t38_chats_and_judges_leave_the_new_fields_alone() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = here.parent().expect("crates");
    let mut users = Vec::new();
    for entry in std::fs::read_dir(crates).expect("crates").flatten() {
        let name = entry.file_name();
        if name == "dream" || name == "provider" {
            continue;
        }
        for file in sources(&entry.path().join("src")) {
            let text = std::fs::read_to_string(&file).expect("text");
            let path = file.strip_prefix(crates).expect("inside");
            let path = path.to_string_lossy().replace('\\', "/");
            for never in ["counted_input", "Tier::Flex"] {
                assert!(!text.contains(never), "{path}: {never}");
            }
            let own = OWN_OPTIONS.iter().find(|(file, _)| *file == path);
            let (rest, inside) = without_options(&text);
            let (file, line) = SUMMARY_LIMIT;
            let rest = if path == file {
                rest.replacen(line, "", 1)
            } else {
                rest
            };
            assert!(!rest.contains("max_output_tokens"), "{path}");
            if let Some((_, may)) = own {
                for one in &inside {
                    let set = fields(one);
                    let (last, set) = set.split_last().expect("fields");
                    assert!(
                        last.starts_with("..") && last.ends_with("CallOptions::default()"),
                        "{path}: {one}"
                    );
                    for field in set {
                        assert!(may.contains(field), "{path}: {field}");
                    }
                }
            } else {
                let named = text.matches("CallOptions").count();
                let default = text.matches("CallOptions::default()").count();
                assert_eq!(named, default, "{path}");
            }
            if text.contains("CallOptions") {
                users.push(path);
            }
        }
    }
    for user in [
        "agent/src/run.rs",
        "judge/src/completion.rs",
        "judge/src/judge.rs",
    ] {
        assert!(users.iter().any(|path| path == user), "{user}: {users:?}");
    }
}

#[test]
fn t57_nothing_wakes_the_pc_or_asks_for_the_screen() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = here.parent().expect("crates");
    let mut asks = 0;
    for entry in std::fs::read_dir(crates).expect("crates").flatten() {
        let src = entry.path().join("src");
        if !src.is_dir() {
            continue;
        }
        for file in sources(&src) {
            let text = std::fs::read_to_string(&file).expect("text");
            for word in [
                "WaitableTimer",
                "PowerRequestDisplayRequired",
                "PowerRequestAwayModeRequired",
                "PowerRequestExecutionRequired",
                "SetThreadExecutionState",
                "SetSuspendState",
                "ITaskService",
                "CreateServiceW",
            ] {
                assert!(!text.contains(word), "{}: {word}", file.display());
            }
            asks += text.matches("PowerSetRequest(").count();
        }
    }
    assert_eq!(asks, 1, "one place asks Windows to stay awake");
}
