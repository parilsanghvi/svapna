//! Why a new code reference was refused, as the app is told (ER4): T-M4-168.

use serde_json::{Value, json};
use svapna_memory::{
    Action, Actor, CodeRef, MemoryError, Problem, RedactionValues, RefResult, RefResults,
    Unchecked, WriteInputs,
};
use svapna_store::Store;

use crate::build::{Files, named_ref, project_id};
use crate::fixtures::*;
use crate::nodes::PA;
use crate::w::{W, changes};

#[path = "../../src/memory/problems.rs"]
mod problems;
#[expect(dead_code, reason = "the daemon's reads use the rest")]
#[path = "../../src/memory/wire.rs"]
mod wire;

/// What the daemon's `wire.rs` refuses with.
mod serve {
    pub enum Refusal {
        InvalidParams,
        UnknownProject,
    }
}

const BAD: usize = 2;

fn code_ref(n: usize) -> CodeRef {
    named_ref(&format!("src/REF-TEXT-{n}.rs"), "REF-SYMBOL", "REF-BRANCH")
}

fn with_refs() -> Files {
    mv().with(|t| {
        t.edit(&format!("PA/nodes/{A4}"), |n| {
            n.code_refs = (0..4).map(code_ref).collect();
        });
    })
}

/// Results for all four references, with these in place of `Present`; `None` leaves one out.
fn results(other: &[(usize, Option<RefResult>)]) -> RefResults {
    let mut refs = RefResults::default();
    for n in 0..4 {
        let given = other.iter().find(|(k, _)| *k == n);
        if let Some(result) = given.map_or(Some(RefResult::Present), |(_, result)| *result) {
            refs.insert(project_id("PA"), code_ref(n), result);
        }
    }
    refs
}

/// The refused write's problems, as they would be sent.
fn sent(w: &W, store: &Store, refs: Option<RefResults>) -> Vec<Value> {
    let inputs = WriteInputs {
        values: RedactionValues::new(vec![("A_TOKEN".to_owned(), secret())]),
        refs,
    };
    let changes = changes(&mv(), &with_refs());
    let refused = w
        .repo()
        .write(&changes, w.head(), &inputs, Actor::User, Action::Edit);
    let problems: Vec<Problem> = match refused {
        Err(MemoryError::CheckFailed { problems }) => problems,
        other => panic!("expected a failed check, got {other:?}"),
    };
    let (sent, more) = problems::wire_problems(&problems, store);
    assert_eq!(more, 0);
    let sent = serde_json::to_value(sent).expect("json");
    assert!(!sent.to_string().contains("REF-"), "{sent}");
    sent.as_array().expect("problems").clone()
}

fn problem(index: usize, result: Option<&str>, cause: Option<&str>) -> Value {
    let mut want = json!({
        "code": "codeRefNotFound", "path": path(&format!("PA/nodes/{A4}")),
        "scope": project(PA)["scope"], "id": A4, "title": "CI refuses snapshots", "index": index,
    });
    if let Some(result) = result {
        want["result"] = json!(result);
    }
    if let Some(cause) = cause {
        want["cause"] = json!(cause);
    }
    want
}

/// T-M4-168: each result a reference can be refused with, and none at all.
#[tokio::test(flavor = "multi_thread")]
async fn t168_why_a_reference_was_refused() {
    let w = W::mv("refused-refs").await;
    let store = Store::open(w.lab().home.clone());
    let before = w.head();
    let rows = [
        (RefResult::CommitMissing, "commitMissing"),
        (RefResult::PathMissing, "pathMissing"),
        (RefResult::SymbolOnFolder, "symbolOnFolder"),
        (RefResult::SymbolMissing, "symbolMissing"),
    ];
    for (result, name) in rows {
        let got = sent(&w, &store, Some(results(&[(BAD, Some(result))])));
        assert_eq!(got, [problem(BAD, Some(name), None)], "{name}");
    }
    let causes = [
        (Unchecked::NoCheckout, "noCheckout"),
        (Unchecked::Mismatched, "mismatched"),
        (Unchecked::NotGit, "notGit"),
        (Unchecked::GitMissing, "gitMissing"),
        (Unchecked::GitTooOld, "gitTooOld"),
        (Unchecked::TimedOut, "timedOut"),
        (Unchecked::Cancelled, "cancelled"),
        (Unchecked::PartialClone, "partialClone"),
        (Unchecked::Invalid, "invalid"),
        (Unchecked::NotLocal, "notLocal"),
        (Unchecked::GitFailed, "gitFailed"),
        (Unchecked::NoDefaultBranch, "noDefaultBranch"),
        (Unchecked::CommitMissing, "commitMissing"),
    ];
    for (cause, name) in causes {
        let result = RefResult::Unchecked(cause);
        let got = sent(&w, &store, Some(results(&[(BAD, Some(result))])));
        let want = problem(BAD, Some("unchecked"), Some(name));
        assert_eq!(got, [want], "unchecked, {name}");
    }

    let unknown = [problem(BAD, None, None)];
    let mut elsewhere = results(&[(BAD, None)]);
    assert_eq!(sent(&w, &store, Some(elsewhere.clone())), unknown);
    elsewhere.insert(project_id("PB"), code_ref(BAD), RefResult::Present);
    assert_eq!(sent(&w, &store, Some(elsewhere)), unknown);
    let all: Vec<Value> = (0..4).map(|n| problem(n, None, None)).collect();
    assert_eq!(sent(&w, &store, None), all);

    let timed_out = RefResult::Unchecked(Unchecked::TimedOut);
    let two = [(1, Some(RefResult::PathMissing)), (3, Some(timed_out))];
    let got = sent(&w, &store, Some(results(&two)));
    let want = [
        problem(1, Some("pathMissing"), None),
        problem(3, Some("unchecked"), Some("timedOut")),
    ];
    assert_eq!(got, want);
    assert_eq!(w.head(), before);
    w.stop().await;
}
