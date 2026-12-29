//! What `rules.add` takes and refuses (RW2, N5): T-O9-56 and 57.

use serde_json::{Value, json};

use crate::h::*;

/// T-O9-56 (RW2, N5): an allow rule is `invalidRule`; no file, recorded hash, status or log line changes.
#[tokio::test]
async fn t56_allow_refused() {
    let text = format!("v = 1\n\n{}", shell_rule(1, "deny", &["git", "push"]));
    let (l, mut c) = L::seeded("t56", &text).await;
    let _ = l.list(&mut c).await;
    let before = (l.files(), l.logged());
    for rule in [
        json!({ "verdict": "allow", "class": "shell", "command": "npm test" }),
        json!({ "verdict": "allow", "class": "read", "glob": "docs/**" }),
        json!({ "verdict": "allow", "class": "write", "glob": "docs/**" }),
    ] {
        let r = l.add(&mut c, &l.hash(), &rule).await;
        refused(&r, "invalidRule", &rule.to_string());
    }
    assert_eq!((l.files(), l.logged()), before);
    assert_eq!(l.statuses(&mut c).await, Vec::<Value>::new());
}

/// T-O9-57 (RW2, P2.1 R4, R6): a wrong mix of fields, any `exact`, a command that isn't one simple command and a bad glob are `invalidRule` and write nothing.
#[tokio::test]
async fn t57_wrong_shapes() {
    let (l, mut c) = L::new("t57").await;
    let mut rows = vec![
        json!({ "verdict": "deny", "class": "shell", "glob": "a" }),
        json!({ "verdict": "deny", "class": "shell", "command": "a", "glob": "a" }),
        json!({ "verdict": "deny", "class": "shell" }),
        json!({ "verdict": "deny", "class": "shell", "command": "a", "exact": true }),
        json!({ "verdict": "ask", "class": "shell", "command": "a", "exact": false }),
        json!({ "verdict": "ask", "class": "shell", "command": "a", "exact": null }),
        json!({ "verdict": "deny", "class": "shell", "command": "a", "words": ["a"] }),
        json!({ "verdict": "deny", "class": "read", "command": "a" }),
        json!({ "verdict": "deny", "class": "read", "command": "a", "glob": "a" }),
        json!({ "verdict": "deny", "class": "read" }),
        json!({ "verdict": "deny", "class": "write", "glob": "a", "exact": true }),
        json!({ "verdict": "ask", "class": "read", "glob": "" }),
        json!({ "verdict": "ask", "class": "write", "glob": "[" }),
        json!({ "verdict": "judge", "class": "read", "glob": "a" }),
        json!({ "verdict": "deny", "class": "network", "glob": "a" }),
    ];
    let commands = [
        "",
        "  ",
        "a && b",
        "a || b",
        "a | b",
        "a; b",
        "a\nb",
        "a &",
        "$(x)",
        "a $(x)",
        "a `x`",
        "(a)",
        "a > f",
        "X=1 a",
        "a $UNKNOWN_o9",
        "a \"b",
        "\"\"",
    ];
    rows.extend(commands.map(deny));
    for rule in rows {
        let r = l.add(&mut c, &Value::Null, &rule).await;
        refused(&r, "invalidRule", &rule.to_string());
        assert_eq!(l.files(), (None, None), "{rule}");
    }
    assert_eq!(l.statuses(&mut c).await, Vec::<Value>::new());
}

/// T-O9-57 (RW2, P2.4 AU2): a typed command is split by the parser and stored with a new id and date; the project's next permission check uses each added rule.
#[tokio::test]
async fn t57_added_rules_apply_at_once() {
    let (l, mut c, chat) = L::with_clone("t57b").await;
    let calls = || {
        l.d.tt.push_all([
            one("run_shell", &json!({ "command": "rm -rf build" })),
            one(
                "run_shell",
                &json!({ "command": "python \"my dir/x.py\" --flag" }),
            ),
            one("run_shell", &json!({ "command": "python other.py" })),
            one("read_file", &json!({ "path": "docs/notes.md" })),
            say("ok"),
        ]);
    };
    calls();
    let ev = run_with(&l.d, &mut c, &chat, always("allowOnce")).await;
    assert_eq!(of_type(&ev, "permissionAsked").len(), 3, "the read runs");

    let read = json!({ "verdict": "ask", "class": "read", "glob": "docs/**" });
    let new = [
        l.added(&mut c, &deny("rm -rf build")).await,
        l.added(&mut c, &deny("python  \"my dir/x.py\"")).await,
        l.added(&mut c, &read).await,
    ];
    let text = rules_text(&l.d, &l.p);
    let tables: Vec<&str> = text.split("[[rule]]").skip(1).collect();
    let bodies = [
        "words = [\"rm\", \"-rf\", \"build\"]\nexact = false",
        "words = [\"python\", \"my dir/x.py\"]\nexact = false",
        "glob = \"docs/**\"",
    ];
    assert_eq!(tables.len(), bodies.len(), "{text}");
    let list = l.list(&mut c).await;
    assert_eq!(ids(&list), new.clone().map(|id| json!(id)));
    for (i, (table, body)) in tables.iter().zip(bodies).enumerate() {
        assert!(table.contains(body), "{text}");
        assert!(table.contains(&new[i]), "{text}");
        assert_eq!((new[i].len(), &new[i][14..15]), (36, "7"), "a UUIDv7");
        let created = list["rules"][i]["createdAt"].as_str().expect("createdAt");
        assert!(
            table.contains(created) && created.ends_with('Z'),
            "{created}"
        );
    }

    let before = verdicts(&l.d, &chat).len();
    calls();
    let ev = run_with(&l.d, &mut c, &chat, always("allowOnce")).await;
    let mut first = verdicts(&l.d, &chat)[before..].to_vec();
    // An answered prompt is judged again, under the same call.
    first.dedup_by_key(|v| v["callId"].clone());
    let decided: Vec<Value> = first.iter().map(|v| v["decision"].clone()).collect();
    assert_eq!(decided, ["deny", "deny", "ask", "ask"]);
    assert_eq!(of_type(&ev, "permissionAsked").len(), 2);
}
