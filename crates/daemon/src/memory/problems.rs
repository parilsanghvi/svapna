//! The checker's problems as the app is sent them, within the wire's caps (M4 ER4, ER5).

use svapna_memory::{Detail, MemoryPath, Problem, RefResult};
use svapna_protocol::{MemoryProblem, MemoryProblemCode, MemoryRefResult, MemoryUncheckedCause};
use svapna_store::Store;

use super::wire::{count, project_path, scope_out, word};

const MAX_PROBLEMS: usize = 200;
const MAX_LISTED: usize = 20;
const MAX_PATH: usize = 1024;

/// A path cut at 1,024 bytes, and whether it was (ER5).
pub(super) fn cut_path(path: &str) -> (String, bool) {
    let end = path.floor_char_boundary(MAX_PATH);
    (path[..end].to_owned(), end < path.len())
}

/// The first 200 problems, a file's own errors first, and how many were left out (ER5).
pub(super) fn wire_problems(problems: &[Problem], store: &Store) -> (Vec<MemoryProblem>, u32) {
    let mut left_out = 0;
    let mut found = Vec::new();
    for problem in problems {
        if let Detail::More(more) = problem.detail {
            left_out += more;
        } else if let Some(code) = word(problem.code) {
            found.push((code, problem));
        } else {
            tracing::error!(code = problem.code, "a memory problem has no wire name");
            left_out += 1;
        }
    }
    found.sort_by_key(|(code, _)| !is_parse_error(*code));
    left_out += found.len().saturating_sub(MAX_PROBLEMS);
    found.truncate(MAX_PROBLEMS);
    let sent = found
        .into_iter()
        .map(|(code, problem)| wire_problem(code, problem, store))
        .collect();
    (sent, count(left_out))
}

/// Whether M1's parser gives this code (M1 Z26).
fn is_parse_error(code: MemoryProblemCode) -> bool {
    matches!(
        code,
        MemoryProblemCode::NotCanonical
            | MemoryProblemCode::NewerFormat
            | MemoryProblemCode::InvalidPath
            | MemoryProblemCode::TooLarge
    )
}

fn wire_problem(code: MemoryProblemCode, problem: &Problem, store: &Store) -> MemoryProblem {
    let file = MemoryPath::parse(&problem.path).ok();
    let (path, mut path_cut) = cut_path(&problem.path);
    let mut sent = MemoryProblem {
        code,
        path,
        scope: file.as_ref().map(|file| scope_out(file.scope())),
        id: file.as_ref().map(|file| file.id().to_string()),
        title: problem.title.clone(),
        field: problem.field.map(str::to_owned),
        index: problem.index.map(count),
        limit: None,
        actual: None,
        code_point: None,
        offset: None,
        name: None,
        result: None,
        cause: None,
        what: None,
        ids: None,
        paths: None,
        path_cut: None,
        project_path: None,
        count: None,
    };
    let whole = |listed: usize| (listed > MAX_LISTED).then(|| count(listed));
    match &problem.detail {
        Detail::None | Detail::More(_) => {}
        Detail::Offset(offset) => sent.offset = Some(count(*offset)),
        Detail::Cap(cap) => sent.what = Some(cap.as_str().to_owned()),
        Detail::Size { limit, actual } => {
            sent.limit = Some(count(*limit));
            sent.actual = Some(count(*actual));
        }
        Detail::TooMany {
            what,
            limit,
            actual,
        } => {
            sent.what = Some((*what).to_owned());
            sent.limit = Some(count(*limit));
            sent.actual = Some(count(*actual));
        }
        Detail::OpenOutput {
            project,
            limit,
            actual,
        } => {
            sent.project_path = project.as_ref().and_then(|id| project_path(store, id));
            sent.limit = Some(count(*limit));
            sent.actual = Some(count(*actual));
        }
        Detail::Character(bad) => {
            sent.code_point = Some(bad.code_point);
            sent.offset = Some(count(bad.offset));
        }
        Detail::Secret(name) => sent.name = Some(name.clone()),
        Detail::Target(id) => sent.ids = Some(vec![id.to_string()]),
        Detail::Ids(ids) => {
            sent.count = whole(ids.len());
            let first = ids.iter().take(MAX_LISTED);
            sent.ids = Some(first.map(ToString::to_string).collect());
        }
        Detail::Paths(paths) => {
            sent.count = whole(paths.len());
            let first = paths.iter().take(MAX_LISTED).map(|path| cut_path(path));
            let (first, cuts): (Vec<_>, Vec<_>) = first.unzip();
            path_cut |= cuts.contains(&true);
            sent.paths = Some(first);
        }
        Detail::Ref(result) => {
            if let Some((result, cause)) = result.map(ref_result) {
                sent.result = Some(result);
                sent.cause = cause;
            }
        }
    }
    sent.path_cut = path_cut.then_some(true);
    sent
}

fn ref_result(result: RefResult) -> (MemoryRefResult, Option<MemoryUncheckedCause>) {
    match result {
        RefResult::Present => (MemoryRefResult::Present, None),
        RefResult::CommitMissing => (MemoryRefResult::CommitMissing, None),
        RefResult::PathMissing => (MemoryRefResult::PathMissing, None),
        RefResult::SymbolOnFolder => (MemoryRefResult::SymbolOnFolder, None),
        RefResult::SymbolMissing => (MemoryRefResult::SymbolMissing, None),
        RefResult::Unchecked(cause) => (MemoryRefResult::Unchecked, word(cause.as_str())),
    }
}
