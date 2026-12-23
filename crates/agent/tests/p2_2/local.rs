//! Fixtures for the local check (G2), shared with P2.8: git data the check can't confirm, and which spy calls run in the checkout.

use std::path::Path;

use serde_json::{Value, json};

use crate::h::{Lab, Spy, put};

/// A local path in a form the rule doesn't know.
pub fn unknown_form(path: &Path) -> String {
    format!("//?/{}", path.display().to_string().replace('\\', "/"))
}

pub fn include(git_dir: &Path) -> String {
    let target = unknown_form(&git_dir.join("no-such-file"));
    format!("\n[include]\n\tpath = \"{target}\"\n")
}

pub fn not_local(git_dir: &Path) {
    let config = git_dir.join("config");
    let text = std::fs::read_to_string(&config).expect("settings");
    std::fs::write(&config, text + &include(git_dir)).expect("settings");
}

/// The repo's settings as they are now, put back on drop.
pub struct Restore {
    file: std::path::PathBuf,
    text: Vec<u8>,
}

impl Restore {
    pub fn settings(repo: &Path) -> Self {
        let file = repo.join(".git").join("config");
        let text = std::fs::read(&file).expect("settings");
        Self { file, text }
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = std::fs::write(&self.file, &self.text);
    }
}

fn inside(folder: &str, repo: &Path) -> bool {
    let full = |p: &Path| std::fs::canonicalize(p).ok();
    match (full(Path::new(folder)), full(repo)) {
        (Some(folder), Some(repo)) => folder.starts_with(repo),
        _ => false,
    }
}

fn args_of(call: &Value) -> Vec<&str> {
    let args = call["args"].as_array().expect("args");
    args.iter().filter_map(Value::as_str).collect()
}

/// Whether a call reads `repo`: it runs there, names its git folder, or fetches from it.
pub fn reads(call: &Value, repo: &Path) -> bool {
    let args = args_of(call);
    let there = args.windows(2).any(|w| w[0] == "-C" && inside(w[1], repo));
    let named = args
        .iter()
        .filter_map(|a| a.strip_prefix("--git-dir="))
        .any(|dir| inside(dir, repo));
    let fetched = call["sub"] == "fetch" && args.iter().any(|a| inside(a, repo));
    there || named || fetched
}

/// Whether a call lists the working tree.
pub fn lists_tree(call: &Value) -> bool {
    let args = args_of(call);
    call["sub"] == "status" || (call["sub"] == "ls-files" && args.contains(&"--others"))
}

pub fn brief(calls: &[Value]) -> Vec<String> {
    calls
        .iter()
        .map(|c| {
            let args = args_of(c);
            let sub = c["sub"].as_str().unwrap_or("");
            let at = args.iter().position(|a| *a == sub).unwrap_or(0);
            args[at..].join(" ")
        })
        .collect()
}

/// A spy that runs `after` once call `k` of an operation that makes `calls` is over.
pub fn after_call(lab: &Lab, calls: &[Value], k: usize, after: &Value) -> Spy {
    let sub = &calls[k]["sub"];
    let nth = calls[..=k].iter().filter(|c| c["sub"] == *sub).count();
    lab.spy(&json!({ "hooks": [{ "sub": sub, "nth": nth, "after": after }] }))
}

pub fn stop_action(repo: &Path) -> Value {
    let git_dir = repo.join(".git");
    json!([{ "append": git_dir.join("config"), "text": include(&git_dir) }])
}

/// Runs `op` with the checkout changed after each call that has a later read of it, and asserts no later read starts; answers how many calls that was.
pub fn stops_after_each(lab: &Lab, dry: &[Value], op: &mut dyn FnMut(&Spy, &str)) -> usize {
    let mut tried = 0;
    for k in 0..dry.len() {
        if !dry[k + 1..].iter().any(|c| reads(c, &lab.repo)) {
            continue;
        }
        tried += 1;
        let settings = Restore::settings(&lab.repo);
        let spy = after_call(lab, dry, k, &stop_action(&lab.repo));
        let what = format!("after call {k}, `{}`", brief(&dry[k..=k])[0]);
        op(&spy, &what);
        drop(settings);
        let calls = spy.calls();
        assert!(calls.len() > k, "{what}: {:?}", brief(&calls));
        let late: Vec<Value> = calls[k + 1..]
            .iter()
            .filter(|c| reads(c, &lab.repo))
            .cloned()
            .collect();
        assert!(late.is_empty(), "{what}: {:?}", brief(&late));
    }
    tried
}

/// A pointer file that can't be confirmed, in `folder`.
pub fn junk(folder: &Path) {
    put(folder, ".git", "junk\n");
}
