//! Runs the checker the way every case must hold (PU, NT), and writes each problem in one short line.

use std::sync::LazyLock;

use svapna_memory::{
    CheckHook, Detail, MemoryChecker, MemoryPath, NodeFile, PathKind, Problem, RedactionValues,
    RefResult, RefResults, Scope, TreeView,
};

use tracing::Dispatch;
use tracing::subscriber::NoSubscriber;

use crate::build::{Files, short};

pub type Values<'a> = &'a [(&'a str, &'a str)];

pub fn values(values: Values<'_>) -> RedactionValues {
    let own = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
    RedactionValues::new(values.iter().map(own).collect())
}

// With one dispatcher alive, another thread's first use of a log line would turn that line off for all.
static SECOND: LazyLock<Dispatch> = LazyLock::new(|| Dispatch::new(NoSubscriber::default()));

pub fn log_lines<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    LazyLock::force(&SECOND);
    crate::h::log_lines(f)
}

/// What a caller finds out about a tree's refs: all are there but those to `src/gone.ts`, whose commit isn't.
pub fn gathered(tree: &Files) -> RefResults {
    let mut results = RefResults::default();
    for (path, bytes) in &tree.0 {
        let Scope::Project(project) = path.scope() else {
            continue;
        };
        if path.kind() != PathKind::Node {
            continue;
        }
        for code_ref in NodeFile::parse(path, bytes).map_or(Vec::new(), |node| node.code_refs) {
            let result = if code_ref.path == "src/gone.ts" {
                RefResult::CommitMissing
            } else {
                RefResult::Present
            };
            results.insert(project.clone(), code_ref, result);
        }
    }
    results
}

/// [`check_with`] the results a caller gathers.
pub fn check(next: &Files, base: Option<&Files>, known: Values<'_>) -> Vec<Problem> {
    let refs = base.map(|_| gathered(next));
    check_with(next, base, known, refs.as_ref())
}

/// Everything the checker finds: twice the same, no secret or node text in it, and with a base the same as a check of the whole tree.
pub fn check_with(
    next: &Files,
    base: Option<&Files>,
    known: Values<'_>,
    refs: Option<&RefResults>,
) -> Vec<Problem> {
    let checker = MemoryChecker::new();
    let (tree, before) = (next.view(), base.map(Files::view));
    let before = before.as_ref().map(|tree| tree as &dyn TreeView);
    let secrets = values(known);
    let found = checker.check(&tree, before, &secrets, refs);
    assert_eq!(found, checker.check(&tree, before, &secrets, refs), "twice");
    let whole = MemoryChecker::new().check_whole(&tree, before, &secrets, refs);
    assert_eq!(found, whole, "the whole tree");
    for problem in &found {
        assert_leaks_nothing(problem, known);
        let path = MemoryPath::parse(&problem.path).ok();
        let id = path.map(|path| path.id().clone());
        assert_eq!(problem.id, id, "{problem:?}");
        assert!(problem.title.is_none() || !known.is_empty(), "{problem:?}");
    }
    found
}

/// NT for one problem.
pub fn assert_leaks_nothing(problem: &Problem, known: Values<'_>) {
    let said = format!("{problem:?} {problem:#?}");
    assert!(!said.contains("NODE-TEXT"), "{said}");
    assert!(!said.contains("REF-TEXT"), "{said}");
    for (name, value) in known.iter().filter(|(_, value)| !value.is_empty()) {
        let title = problem.title.as_deref().unwrap_or_default();
        assert!(!title.contains(value), "a title holds {name}");
        assert!(!problem.path.contains(value), "a path holds {name}");
        assert!(!said.contains(value), "a problem holds {name}");
    }
}

/// A check of the whole tree with no base and no values.
pub fn found(tree: &Files) -> Vec<String> {
    briefs(&check(tree, None, &[]))
}

/// A write that turns `base` into `next`.
pub fn against(base: &Files, next: &Files) -> Vec<String> {
    briefs(&check(next, Some(base), &[]))
}

pub fn briefs(problems: &[Problem]) -> Vec<String> {
    problems.iter().map(brief).collect()
}

/// `path code`, then the field, `#index` and detail it has.
pub fn brief(problem: &Problem) -> String {
    let field = problem.field.map(|field| format!(" {field}"));
    let index = problem.index.map(|index| format!(" #{index}"));
    let list = |items: Vec<&str>| format!(" {}", items.join(" "));
    let detail = match &problem.detail {
        Detail::None => String::new(),
        Detail::Offset(at) => format!(" @{at}"),
        Detail::Cap(what) => format!(" {what:?}"),
        Detail::Size { limit, actual } => format!(" {actual}>{limit}"),
        Detail::TooMany {
            what,
            limit,
            actual,
        } => format!(" {what} {actual}>{limit}"),
        Detail::OpenOutput {
            project,
            limit,
            actual,
        } => {
            let project = project.as_ref().map(|id| format!("projects/{id}"));
            let view = project.map_or("none".to_owned(), |id| short(&id));
            format!(" in {view} {actual}>{limit}")
        }
        Detail::Character(bad) => format!(" U+{:04X}@{}", bad.code_point, bad.offset),
        Detail::Secret(name) => format!(" {name}"),
        Detail::Target(id) => format!(" ->{id}"),
        Detail::Ids(ids) => list(ids.iter().map(svapna_memory::NodeId::as_str).collect()),
        Detail::Paths(paths) => {
            let paths: Vec<_> = paths.iter().map(|path| short(path)).collect();
            list(paths.iter().map(String::as_str).collect())
        }
        Detail::More(count) => format!(" {count}"),
        Detail::Ref(None) => " neverChecked".to_owned(),
        Detail::Ref(Some(result)) => format!(" {result:?}"),
    };
    let (field, index) = (field.unwrap_or_default(), index.unwrap_or_default());
    format!(
        "{} {}{field}{index}{detail}",
        short(&problem.path),
        problem.code
    )
}

/// Only the codes.
pub fn codes(found: &[String]) -> Vec<&str> {
    let code = |line: &String| line.find(' ').map(|at| at + 1);
    let code = |line| (line, code(line).unwrap_or(0));
    found
        .iter()
        .map(code)
        .map(|(line, at)| line[at..].split(' ').next().unwrap_or_default())
        .collect()
}

#[track_caller]
pub fn assert_valid(tree: &Files) {
    assert_eq!(
        found(tree),
        Vec::<String>::new(),
        "a tree with nothing wrong"
    );
}
