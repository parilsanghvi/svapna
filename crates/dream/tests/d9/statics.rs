//! What the sources must hold (T-D9-23 and 45, the static rows).

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.ancestors().nth(2).expect("the repo").to_path_buf()
}

fn sources(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("list").flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source");
            out.push((path, text));
        }
    }
    out
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect()
}

#[test]
fn t23_no_tool_reaches_the_list() {
    let words = [
        "PendingList",
        "PENDING_",
        "SET_PREFERENCES",
        "svapna_dream",
        "preferences_path",
    ];
    for name in ["agent", "judge", "policy", "provider"] {
        let all = sources(&root().join("crates").join(name).join("src"));
        assert!(!all.is_empty(), "{name}");
        for (path, text) in all {
            for word in words {
                assert!(!text.contains(word), "{}: {word}", path.display());
            }
        }
    }
    let daemon = sources(&root().join("crates/daemon/src"));
    let users: Vec<_> = daemon
        .iter()
        .filter(|(_, text)| text.contains("PendingList"))
        .map(|(path, _)| path.file_name().expect("a name").to_owned())
        .collect();
    assert_eq!(users, ["pending.rs"]);
}

#[test]
fn t45_the_list_writes_only_through_dream_state() {
    let src = root().join("crates/dream/src");
    let mut own = sources(&src.join("pending"));
    for name in ["pending.rs", "prefs.rs"] {
        let path = src.join(name);
        let text = std::fs::read_to_string(&path).expect(name);
        own.push((path, text));
    }
    let mut changes = 0;
    for (path, text) in own {
        let text = squeezed(&text)
            .replace("prefs::", "")
            .replace("BoxFile::", "");
        changes += text.matches(".change_with(").count();
        for never in [
            "std::fs",
            "fs::",
            "File::",
            ".carry_out(",
            ".append(folders",
            "memory.write",
            "write_run",
            "MemoryRepo",
        ] {
            assert!(!text.contains(never), "{}: {never}", path.display());
        }
    }
    assert_eq!(changes, 4, "add, drop, save and the start");
    let lib = std::fs::read_to_string(src.join("lib.rs")).expect("lib.rs");
    for hidden in ["pub(crate) fn change_with", "pub(crate) fn look"] {
        assert!(lib.contains(hidden), "D1 C10: {hidden}");
    }
}

#[test]
fn t45_nothing_logs_a_text() {
    let mut own = sources(&root().join("crates/dream/src/pending"));
    for name in [
        "dream/src/pending.rs",
        "dream/src/prefs.rs",
        "daemon/src/pending.rs",
    ] {
        let path = root().join("crates").join(name);
        let text = std::fs::read_to_string(&path).expect(name);
        own.push((path, text));
    }
    let mut lines = 0;
    for (path, text) in own {
        for call in text.split("tracing::").skip(1) {
            let call = call.split(");").next().expect("a call");
            lines += 1;
            for word in ["text", "spans", "words", "line."] {
                let named = call.split('"').step_by(2).any(|code| code.contains(word));
                assert!(!named, "{}: {call}", path.display());
            }
        }
    }
    assert!(lines > 5, "{lines}");
}
