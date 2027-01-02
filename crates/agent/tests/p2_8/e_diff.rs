//! The git calls of a review card's diff (O6 K4, K1): T-O6-53 f, over the spy git.

use serde_json::{Value, json};
use svapna_agent::workspace::review_diff;
use svapna_protocol::GatePathStatus;

use crate::w::*;

fn args_of(call: &Value) -> Vec<&str> {
    let args = call["args"].as_array().expect("args");
    args.iter().filter_map(Value::as_str).collect()
}

/// T-O6-53 f, item 36 (K4): commits only, the path behind `--` and literal, no attribute's driver, never `--binary`; a hidden secret file starts no read of its bytes.
#[test]
fn t53_the_git_calls() {
    let w = world("o6-53f");
    let base = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
    let edit = |clone: &std::path::Path| {
        put(clone, "src/c.txt", "C\n");
        put(clone, ".env", "s\n");
    };
    let head = w.task(T1, "done", edit).expect("a commit");
    let base_tree = w
        .lab
        .hg(&w.clone, &["rev-parse", &format!("{base}^{{tree}}")]);
    let git = snap(&w.clone.join(".git"));
    for (path, shown) in [("src/c.txt", true), (".env", false)] {
        let spy = w.lab.spy(&json!({}));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let commits = (Some(base.as_str()), head.as_str());
        let diff = review_diff(
            &env,
            &w.lab.store,
            &w.chat,
            commits,
            path,
            false,
            false,
            &|_| None,
        )
        .expect("a read")
        .expect("a listed path");
        assert_eq!(diff.text.is_some(), shown, "{path}");
        let mut calls = spy.calls();
        calls.retain(|c| args_of(c).last() != Some(&"--version"));
        assert!(!calls.is_empty());
        for call in &calls {
            let sub = call["sub"].as_str().unwrap_or("");
            assert!(
                ["rev-parse", "cat-file", "diff-tree"].contains(&sub),
                "only reads of commits: {call}"
            );
            assert!(!args_of(call).contains(&"--binary"), "{call}");
        }
        let named: Vec<Vec<&str>> = calls
            .iter()
            .map(args_of)
            .filter(|args| args.contains(&"--"))
            .collect();
        assert_eq!(named.len(), usize::from(shown), "{path}: {named:?}");
        for args in named {
            for flag in [
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "--text",
                "--literal-pathspecs",
            ] {
                assert!(args.contains(&flag), "{flag}: {args:?}");
            }
            let end = args.len() - 4;
            assert_eq!(args[end..], [&base_tree, head.as_str(), "--", path]);
        }
        let blobs = calls
            .iter()
            .filter(|c| args_of(c).windows(2).any(|a| a == ["cat-file", "blob"]))
            .count();
        assert_eq!(blobs, if shown { 2 } else { 0 }, "{path}");
    }
    same_snap(&git, &snap(&w.clone.join(".git")), "the clone's .git");
}

/// K1: a card with no base commit compares its head with the empty tree.
#[test]
fn t53_from_nothing() {
    let w = world("o6-53n");
    let edit = |clone: &std::path::Path| {
        put(clone, "src/c.txt", "C\n");
    };
    let head = w.task(T1, "done", edit).expect("a commit");
    let store = &w.lab.store;
    let diff = review_diff(
        &w.lab.env,
        store,
        &w.chat,
        (None, &head),
        "README.md",
        false,
        false,
        &|_| None,
    )
    .expect("a read")
    .expect("a listed path");
    assert_eq!(diff.status, GatePathStatus::Added);
    let text = diff.text.expect("a text");
    assert!(text.ends_with("@@ -0,0 +1 @@\n+# readme\n"), "{text}");
}
