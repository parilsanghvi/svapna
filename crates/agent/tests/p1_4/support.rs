//! A tool harness: a fixture folder, a separate svapna home, and the loop's tool context for them.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use svapna_agent::tools::{self, Sandbox, ToolContext, ToolRun};

use crate::fixture::{F0, Root};

/// F0 plus a home and the tool context.
pub struct T {
    pub f: F0,
    pub home: Root,
    pub ctx: ToolContext,
}

impl T {
    pub fn new(label: &str) -> Self {
        let f = F0::new(label);
        let home = Root::new(&format!("{label}-home"));
        let ctx = context(&f.repo, &home.path, None);
        Self { f, home, ctx }
    }

    /// Rebuilds the context (after the fixture changed, or with excludes).
    pub fn refresh(&mut self, excludes: Option<PathBuf>) {
        self.ctx = context(&self.f.repo, &self.home.path, excludes);
    }

    /// Runs one call that passes layer 1 (checked first).
    pub fn run(&self, name: &str, args: &Value) -> ToolRun {
        let args = obj(args);
        tools::validate(name, &args).unwrap_or_else(|e| panic!("{name} {args:?}: {e}"));
        tools::run(&self.ctx, name, &args)
    }

    pub fn read(&self, path: &str) -> ToolRun {
        self.run("read_file", &json!({ "path": path }))
    }

    pub fn list(&self, args: &Value) -> ToolRun {
        self.run("list", args)
    }

    pub fn search(&self, args: &Value) -> ToolRun {
        self.run("search", args)
    }
}

/// Whether `SVAPNA_TESTS_FULL` is exactly `1`: full strength, which checks the upper time limits (C24.23).
pub fn full() -> bool {
    std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1")
}

pub fn context(folder: &Path, home: &Path, excludes: Option<PathBuf>) -> ToolContext {
    ToolContext {
        sandbox: Sandbox::new(folder, home),
        global_excludes: excludes,
    }
}

pub fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// Asserts a refusal: an error result whose text says it was refused.
#[track_caller]
pub fn assert_refused(run: &ToolRun, what: &str) {
    assert!(!run.ok, "{what}: not refused: {run:?}");
    assert!(
        run.model_text.starts_with("refused"),
        "{what}: not a refusal: {}",
        run.model_text
    );
    assert!(!run.display.contains('\n'), "{what}: display");
}

/// Asserts a tool error (any kind).
#[track_caller]
pub fn assert_error(run: &ToolRun, what: &str) {
    assert!(!run.ok, "{what}: expected an error: {run:?}");
}

/// The listed lines of a `list` result (without its notes).
pub fn listed(run: &ToolRun) -> Vec<String> {
    assert!(run.ok, "list failed: {}", run.model_text);
    run.model_text
        .lines()
        .take_while(|l| !l.is_empty())
        .filter(|l| !l.starts_with('('))
        .map(str::to_owned)
        .collect()
}

/// The match lines of a `search` result.
pub fn matches(run: &ToolRun) -> Vec<String> {
    assert!(run.ok, "search failed: {}", run.model_text);
    run.model_text
        .lines()
        .take_while(|l| !l.is_empty())
        .filter(|l| !l.starts_with('('))
        .map(str::to_owned)
        .collect()
}

/// Asserts no text of `run` (model copy, full copy, display) holds `needle`.
#[track_caller]
pub fn assert_no_leak(run: &ToolRun, needle: &str, what: &str) {
    for text in [&run.model_text, &run.full_text, &run.display] {
        assert!(!text.contains(needle), "{what}: leaked {needle}: {text}");
    }
}
