//! Memory on the wire (M4 WT, ER): T-M4-31, 34 and 159, from m4-memory-daemon-tests.md.

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    MemoryCap, MemoryDeletedParams, MemoryDeletedResult, MemoryDraft, MemoryGetStatusParams,
    MemoryGraphParams, MemoryGraphResult, MemoryGuardCheck, MemoryHistoryParams,
    MemoryHistoryResult, MemoryLive, MemoryNodeParams, MemoryNodeResult, MemoryOutsideChangeParams,
    MemoryOutsideChangeResult, MemoryOutsideFileParams, MemoryOutsideFileResult, MemoryProblem,
    MemoryProblemCode, MemoryRefusal, MemoryRefusedData, MemoryScope, MemoryScopesParams,
    MemoryScopesResult, MemoryStatus, MemoryVersionParams, MemoryVersionResult, method,
};

/// Reads the JSON the spec names and writes the same again.
fn golden<T: Serialize + DeserializeOwned + PartialEq + Debug>(want: &Value) -> T {
    let read: T = serde_json::from_value(want.clone()).unwrap_or_else(|e| panic!("{e}: {want}"));
    let wrote = serde_json::to_value(&read).expect("json");
    assert_eq!(&wrote, want);
    assert_eq!(serde_json::from_value::<T>(wrote).expect("reads"), read);
    read
}

/// The golden with every optional field, and again with each of them left out.
fn golden_less<T: Serialize + DeserializeOwned + PartialEq + Debug>(
    full: &Value,
    optional: &[&str],
) {
    golden::<T>(full);
    let mut bare = full.clone();
    for key in optional {
        let gone = bare.as_object_mut().expect("an object").remove(*key);
        assert!(gone.is_some(), "{key} isn't in the golden");
    }
    golden::<T>(&bare);
    for key in full.as_object().expect("an object").keys() {
        let mut without = full.clone();
        without.as_object_mut().expect("an object").remove(key);
        let read = serde_json::from_value::<T>(without);
        assert_eq!(read.is_ok(), optional.contains(&key.as_str()), "{key}");
    }
}

fn commit() -> String {
    "ab".repeat(32)
}

fn pa() -> Value {
    json!({ "kind": "project", "projectId": "0190a1b2-0000-7000-8000-000000000001" })
}

fn problem() -> Value {
    json!({
        "code": "tooLong", "path": "user/nodes/q1w2e3r4.md", "scope": { "kind": "user" }, "id": "q1w2e3r4",
        "title": "Small commits", "field": "title", "index": 1, "limit": 80, "actual": 81, "codePoint": 8238,
        "offset": 7, "name": "GITHUB_TOKEN", "result": "unchecked", "cause": "timedOut", "what": "links",
        "ids": ["q1w2e3r4"], "paths": ["user/nodes/q1w2e3r4.md"], "pathCut": true, "projectPath": "E:\\work",
        "count": 21,
    })
}

const PROBLEM_OPTIONAL: [&str; 18] = [
    "scope",
    "id",
    "title",
    "field",
    "index",
    "limit",
    "actual",
    "codePoint",
    "offset",
    "name",
    "result",
    "cause",
    "what",
    "ids",
    "paths",
    "pathCut",
    "projectPath",
    "count",
];

fn node() -> Value {
    json!({
        "id": "c5d6e7f8", "scope": pa(), "title": "Snapshot flag", "kind": "projectConvention",
        "summary": "How snapshots are updated.", "openWhen": "Changing a snapshot",
        "links": [{ "to": "q1w2e3r4", "rel": "open" }, { "to": "g9h1i2j3", "rel": "conflicts" }],
        "codeRefs": [
            { "path": "src/a.rs", "symbol": "run", "branch": "main", "commit": "cd".repeat(20) },
            { "path": "src/b.rs", "commit": "cd".repeat(20) },
        ],
        "pinned": true, "protected": false, "author": "dream", "model": "m", "dreamLogic": "1",
        "created": "2026-12-01T10:00:00Z", "updated": "2026-12-02T10:00:00Z",
        "evidence": [{
            "date": "2026-12-01", "hash": "ef".repeat(32), "source": "toolOutput",
            "projectId": "0190a1b2-0000-7000-8000-000000000001", "snippet": "said so",
        }],
        "body": "Run it twice.\n",
    })
}

fn status() -> Value {
    json!({
        "state": "unavailable",
        "reason": {
            "kind": "startCheckFailed", "check": "5", "path": "user/root.md", "problems": [problem()], "more": 3,
        },
        "commit": commit(), "live": { "kind": "at", "commit": commit() }, "canRevert": false,
        "canAcknowledge": false, "canStartFresh": true, "dataFolder": "E:\\home",
    })
}

/// T-M4-34 (WT2, WT5): the shapes as they go over the wire, with each optional field and without.
#[test]
fn t34_shapes() {
    golden::<MemoryScope>(&json!({ "kind": "user" }));
    golden::<MemoryScope>(&pa());
    golden_less::<MemoryProblem>(&problem(), &PROBLEM_OPTIONAL);
    golden_less::<MemoryStatus>(&status(), &["reason", "commit", "live", "dataFolder"]);
    golden_less::<svapna_protocol::MemoryReason>(
        &status()["reason"],
        &["check", "path", "problems", "more"],
    );
    for live in [
        json!({ "kind": "at", "commit": commit() }),
        json!({ "kind": "absent" }),
        json!({ "kind": "foreign" }),
    ] {
        golden::<MemoryLive>(&live);
    }
    golden_less::<svapna_protocol::MemoryNode>(&node(), &["model", "dreamLogic"]);
    let mut draft = node();
    for key in [
        "id",
        "scope",
        "protected",
        "author",
        "model",
        "dreamLogic",
        "created",
        "updated",
        "evidence",
    ] {
        draft.as_object_mut().expect("an object").remove(key);
    }
    golden_less::<MemoryDraft>(&draft, &[]);
    let whole = json!({ "scope": pa(), "id": "c5d6e7f8", "title": "Snapshot flag", "projectPath": "E:\\work" });
    golden_less::<svapna_protocol::MemoryRef>(&whole, &["title", "projectPath"]);
}

/// T-M4-34 (WT2, RD, OC): each method's params and answer.
#[test]
fn t34_methods() {
    let item = json!({
        "id": "c5d6e7f8", "scope": pa(), "title": "Snapshot flag", "kind": "projectPointer",
        "links": [{ "to": "q1w2e3r4", "rel": "open" }], "pinned": false, "protected": true, "codeRefCount": 2,
    });
    golden::<MemoryGetStatusParams>(&json!({}));
    golden::<MemoryScopesParams>(&json!({}));
    let info = json!({ "scope": pa(), "projectPath": "E:\\work", "memories": 4, "deleted": 1 });
    golden_less::<svapna_protocol::MemoryScopeInfo>(&info, &["projectPath"]);
    golden_less::<MemoryScopesResult>(
        &json!({ "commit": commit(), "scopes": [info], "more": 0 }),
        &["commit"],
    );
    golden_less::<MemoryGraphParams>(&json!({ "scope": pa() }), &[]);
    let graph = json!({
        "commit": commit(), "scope": pa(), "root": [{ "to": "c5d6e7f8", "rel": "open" }], "items": [item],
        "linked": [item],
    });
    golden_less::<MemoryGraphResult>(&graph, &["commit"]);
    let one = json!({ "scope": pa(), "id": "c5d6e7f8" });
    golden_less::<MemoryNodeParams>(&one, &[]);
    golden_less::<MemoryHistoryParams>(&one, &[]);
    golden_less::<MemoryDeletedParams>(&one, &["id"]);
    let from = json!({ "scope": { "kind": "user" }, "id": "root" });
    let answer = json!({
        "commit": commit(), "node": node(), "linkedFrom": [{ "from": from, "rel": "open" }], "linkedFromMore": 1,
    });
    golden_less::<MemoryNodeResult>(&answer, &[]);
    let version = json!({
        "commit": commit(), "at": "2026-12-01T10:00:00Z", "actor": "svapna", "action": "relink", "own": false,
        "outside": false, "state": "present",
    });
    golden_less::<svapna_protocol::MemoryVersion>(&version, &["at", "actor", "action", "own"]);
    let history = json!({ "commit": commit(), "versions": [version], "more": true });
    golden_less::<MemoryHistoryResult>(&history, &[]);
    let asked = json!({ "scope": pa(), "id": "c5d6e7f8", "commit": commit() });
    golden_less::<MemoryVersionParams>(&asked, &[]);
    golden_less::<MemoryVersionResult>(&json!({ "commit": commit(), "node": node() }), &[]);
    let gone = json!({ "id": "t1t2t3t4", "title": "Old", "deleted": "2026-12-01T10:00:00Z" });
    let deleted = json!({ "commit": commit(), "items": [gone], "more": false });
    golden_less::<MemoryDeletedResult>(&deleted, &["commit"]);
    golden_less::<MemoryOutsideChangeParams>(&json!({ "after": "user/root.md" }), &["after"]);
    let file = json!({
        "path": "user/nodes/q1w2e3r4.md", "change": "changed", "what": "memory", "scope": { "kind": "user" },
        "id": "q1w2e3r4", "title": "Small commits",
    });
    golden_less::<svapna_protocol::MemoryOutsideEntry>(&file, &["scope", "id", "title"]);
    let live = json!({ "kind": "at", "commit": commit() });
    let change = json!({
        "last": commit(), "live": live, "files": [file], "more": 1, "capped": "entries",
        "unexpected": [{ "path": "README.md", "cut": false }], "unexpectedMore": 2,
    });
    golden_less::<MemoryOutsideChangeResult>(&change, &["last", "capped"]);
    let opened = json!({ "live": live, "last": commit(), "path": "user/root.md", "skip": 400 });
    golden_less::<MemoryOutsideFileParams>(&opened, &["last", "skip"]);
    let lines = json!({
        "entries": [
            { "op": "same", "text": "a" }, { "op": "add", "text": "b" }, { "op": "del", "text": "c" },
            { "op": "skip", "count": 9 },
        ],
        "cut": true, "binary": false, "lineEndingsOnly": false,
    });
    golden_less::<MemoryOutsideFileResult>(&lines, &[]);
}

/// The names of a generated union, or the fields of a generated type, as the app has them.
fn generated(name: &str) -> String {
    let path = folder().join(format!("{name}.ts"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/generated")
}

fn union(name: &str) -> Vec<String> {
    let text = generated(name);
    let list = text.split(" = ").nth(1).expect("a union");
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// T-M4-34, 159 (ER2, OC1): the closed lists hold exactly the spec's names.
#[test]
fn t34_t159_closed_lists() {
    let reasons = [
        "held",
        "unavailable",
        "notReady",
        "busy",
        "shuttingDown",
        "staleBase",
        "staleView",
        "staleChange",
        "notHeld",
        "noLast",
        "notAllowed",
        "unknownMemory",
        "deletedMemory",
        "unknownVersion",
        "unknownPath",
        "badParent",
        "badEntries",
        "badBody",
        "wouldOrphan",
        "tooManyChanges",
        "tooLarge",
        "checkFailed",
        "outsideUnreadable",
        "outsideNewer",
        "secretsUnavailable",
        "noHead",
        "noCommits",
        "cancelled",
    ];
    let lists: [(&str, &[&str]); 9] = [
        ("MemoryRefusal", &reasons),
        ("MemoryState", &["starting", "ok", "held", "unavailable"]),
        (
            "MemoryOutsideFault",
            &["live", "commit", "path", "tooLarge", "invalidPath"],
        ),
        ("MemoryCap", &["file", "commit", "tree", "entries", "total"]),
        (
            "MemoryFileKind",
            &["memory", "root", "deletedEntry", "bench"],
        ),
        ("MemoryFileChange", &["added", "removed", "changed"]),
        ("MemoryVersionState", &["present", "removed", "unreadable"]),
        (
            "MemoryGuardCheck",
            &["1", "3", "4", "5", "configChangedDuringCall", "template"],
        ),
        (
            "MemoryReasonKind",
            &[
                "gitMissing",
                "gitTooOld",
                "guardFailed",
                "repoMissing",
                "newerFormat",
                "corruptObject",
                "readerFailed",
                "startCheckFailed",
                "ioFailed",
            ],
        ),
    ];
    for (name, want) in lists {
        assert_eq!(union(name), want, "{name}");
    }
    for name in reasons {
        golden::<MemoryRefusal>(&json!(name));
    }
    for name in union("MemoryState") {
        golden::<svapna_protocol::MemoryState>(&json!(name));
    }
    for name in union("MemoryOutsideFault") {
        golden::<svapna_protocol::MemoryOutsideFault>(&json!(name));
    }
    for name in union("MemoryFileKind") {
        golden::<svapna_protocol::MemoryFileKind>(&json!(name));
    }
    for name in union("MemoryFileChange") {
        golden::<svapna_protocol::MemoryFileChange>(&json!(name));
    }
    for name in union("MemoryVersionState") {
        golden::<svapna_protocol::MemoryVersionState>(&json!(name));
    }
    for name in union("MemoryCap") {
        golden::<MemoryCap>(&json!(name));
    }
    for name in union("MemoryGuardCheck") {
        golden::<MemoryGuardCheck>(&json!(name));
    }
    for name in union("MemoryProblemCode") {
        golden::<MemoryProblemCode>(&json!(name));
    }
}

/// T-M4-34: M2 GR6's results and causes, with ST's two.
#[test]
fn t34_code_reference_lists() {
    let results = [
        "present",
        "commitMissing",
        "pathMissing",
        "symbolOnFolder",
        "symbolMissing",
        "unchecked",
    ];
    assert_eq!(union("MemoryRefResult"), results);
    for name in results {
        golden::<svapna_protocol::MemoryRefResult>(&json!(name));
    }
    let causes = [
        "noCheckout",
        "mismatched",
        "notGit",
        "gitMissing",
        "gitTooOld",
        "timedOut",
        "cancelled",
        "partialClone",
        "invalid",
        "notLocal",
        "gitFailed",
        "noDefaultBranch",
        "commitMissing",
    ];
    assert_eq!(union("MemoryUncheckedCause"), causes);
    for name in causes {
        golden::<svapna_protocol::MemoryUncheckedCause>(&json!(name));
    }
}

/// T-M4-159 (ER1, ER2): what each refusal carries, and its code.
#[test]
fn t159_refusals() {
    assert_eq!(svapna_protocol::ErrorCode::MemoryRefused.code(), -32_011);
    let status = json!({
        "state": "ok", "commit": commit(), "canRevert": false, "canAcknowledge": false, "canStartFresh": false,
    });
    for reason in [
        "held",
        "unavailable",
        "staleChange",
        "notHeld",
        "noLast",
        "notAllowed",
    ] {
        golden::<MemoryRefusedData>(&json!({ "reason": reason, "status": status }));
    }
    for reason in ["staleBase", "staleView"] {
        golden::<MemoryRefusedData>(&json!({ "reason": reason, "commit": commit() }));
    }
    for reason in [
        "notReady",
        "busy",
        "shuttingDown",
        "unknownMemory",
        "deletedMemory",
        "unknownVersion",
        "unknownPath",
        "badParent",
        "badEntries",
        "badBody",
        "tooManyChanges",
        "tooLarge",
        "secretsUnavailable",
        "cancelled",
        "noHead",
        "noCommits",
    ] {
        golden::<MemoryRefusedData>(&json!({ "reason": reason }));
    }
    golden::<MemoryRefusedData>(&json!({ "reason": "wouldOrphan", "count": 2 }));
    golden::<MemoryRefusedData>(
        &json!({ "reason": "checkFailed", "problems": [problem()], "more": 1 }),
    );
    for what in ["live", "commit", "path", "tooLarge", "invalidPath"] {
        golden::<MemoryRefusedData>(&json!({ "reason": "outsideUnreadable", "what": what }));
    }
    let of = json!({ "reason": "outsideUnreadable", "path": "user/root.md", "what": "path" });
    golden::<MemoryRefusedData>(&of);
    golden::<MemoryRefusedData>(&json!({ "reason": "outsideNewer", "path": "user/root.md" }));
    golden::<MemoryRefusedData>(&json!({ "reason": "noHead", "cause": "notGit" }));
}

/// T-M4-31 (SV6): a list that was cut says how many are missing, and only `history` and `deleted` say just that there are more.
#[test]
fn t31_more_is_a_number() {
    let mut flags = Vec::new();
    let mut numbers = 0;
    for entry in std::fs::read_dir(folder())
        .expect("the generated types")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().replace(".ts", "");
        if !name.starts_with("Memory") {
            continue;
        }
        for line in generated(&name).lines() {
            let Some((field, kind)) = line.split_once(':') else {
                continue;
            };
            if field != "more" && !field.trim_end_matches('?').ends_with("More") && field != "more?"
            {
                continue;
            }
            let reason = name == "MemoryReason" || name == "MemoryRefusedData";
            assert_eq!(field.ends_with('?'), reason, "{name}: {line}");
            match kind.trim_start().split(',').next().expect("a type") {
                "boolean" => flags.push(name.clone()),
                kind => {
                    assert!(
                        kind == "number" || (reason && kind == "number | null"),
                        "{name}: {line}"
                    );
                    numbers += 1;
                }
            }
        }
    }
    flags.sort();
    assert_eq!(flags, ["MemoryDeletedResult", "MemoryHistoryResult"]);
    assert!(numbers >= 6, "{numbers}");
}

/// T-M4-22 (WT5): the methods' names.
#[test]
fn t22_names() {
    let names = [
        method::MEMORY_GET_STATUS,
        method::MEMORY_SCOPES,
        method::MEMORY_GRAPH,
        method::MEMORY_NODE,
        method::MEMORY_HISTORY,
        method::MEMORY_VERSION,
        method::MEMORY_DELETED,
        method::MEMORY_OUTSIDE_CHANGE,
        method::MEMORY_OUTSIDE_FILE,
        method::MEMORY_STATUS,
    ];
    let want = [
        "getStatus",
        "scopes",
        "graph",
        "node",
        "history",
        "version",
        "deleted",
        "outsideChange",
        "outsideFile",
        "status",
    ];
    assert_eq!(
        names.map(str::to_owned),
        want.map(|name| format!("memory.{name}"))
    );
}
