//! `rules.list` (RW1): T-O9-54 and 55.

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;

/// T-O9-54 (RW1): every rule's fields, a null hash with no file, the file's current rules while changed outside, none while unreadable.
#[tokio::test]
async fn t54_shape_in_each_state() {
    let (l, mut c) = L::new("t54").await;
    let none = l.list(&mut c).await;
    assert_eq!(none["state"], "ok");
    assert_eq!(none.get("hash"), Some(&Value::Null), "{none}");
    assert_eq!(none["rules"], json!([]));
    for unknown in ["nope", NO_PROJECT] {
        let r = c.call("rules.list", json!({ "projectId": unknown })).await;
        refused(&r, "unknownProject", unknown);
    }

    let undated = path_rule(4, "read", "ask", "docs/**")
        .lines()
        .filter(|l| !l.starts_with("createdAt"))
        .map(|l| format!("{l}\n"))
        .collect::<String>();
    let text = format!(
        "v = 1\n\n{}{}{}{undated}{}",
        shell_rule(1, "allow", &["npm", "test"]).replace("exact = false", "exact = true"),
        shell_rule(2, "allow", &["python"]),
        path_rule(3, "write", "deny", "secrets/**"),
        shell_rule(5, "deny", &["git", "push"]),
    );
    let (l, mut c) = L::seeded("t54b", &text).await;
    let got = l.list(&mut c).await;
    assert_eq!(got["state"], "ok");
    assert_eq!(got["hash"], l.hash());
    assert!(same(
        Path::new(got["file"].as_str().expect("file")),
        &rules_file(&l.d, &l.p)
    ));
    let at = "2026-11-30T09:12:00Z";
    let want = json!([
        { "ruleId": rid(1), "verdict": "allow", "class": "shell", "display": "allow shell npm test (exact)", "exact": true, "createdAt": at, "interpreter": null },
        { "ruleId": rid(2), "verdict": "allow", "class": "shell", "display": "allow shell python", "exact": false, "createdAt": at, "interpreter": "python" },
        { "ruleId": rid(3), "verdict": "deny", "class": "write", "display": "deny write secrets/**", "createdAt": at, "interpreter": null },
        { "ruleId": rid(4), "verdict": "ask", "class": "read", "display": "ask read docs/**", "interpreter": null },
        { "ruleId": rid(5), "verdict": "deny", "class": "shell", "display": "deny shell git push", "createdAt": at, "interpreter": null },
    ]);
    assert_eq!(got["rules"], want);

    l.put(&format!("{text}{}", shell_rule(6, "deny", &["rm"])));
    let held = l.list(&mut c).await;
    assert_eq!(held["state"], "changedOutside");
    assert_eq!(held["hash"], l.hash());
    assert_eq!(ids(&held), [1, 2, 3, 4, 5, 6].map(|n| json!(rid(n))));

    l.put(UNREADABLE);
    let bad = l.list(&mut c).await;
    assert_eq!(bad["state"], "unreadable");
    assert_eq!(bad["rules"], json!([]));
}

/// T-O9-54 (RW1, P2.4 R2): an allow rule that fails P2.1 R6 isn't listed; `rules.status` names it and a removal by id takes it out.
#[tokio::test]
async fn t54_invalid_allow_rule() {
    let text = format!(
        "v = 1\n\n{}{}",
        shell_rule(1, "allow", &["npm", "test"]),
        path_rule(2, "read", "allow", "["),
    );
    let (l, mut c) = L::seeded("t54c", &text).await;
    let got = l.list(&mut c).await;
    assert_eq!(got["state"], "ok");
    assert_eq!(ids(&got), [json!(rid(1))]);
    let _ = l.added(&mut c, &deny("rm")).await;
    let told = l.statuses(&mut c).await;
    assert_eq!(told[0]["ignoredRuleIds"], json!([rid(2)]), "{told:?}");
    l.removed(&mut c, &rid(2)).await;
    let told = l.statuses(&mut c).await;
    assert_eq!(told[0]["ignoredRuleIds"], json!([]), "{told:?}");
}

/// T-O9-55 (RW1, O9-Q3): the command word for a prefix allow rule on each of P2.1 P4's interpreters, else null; the code holds no list of its own.
#[tokio::test]
async fn t55_interpreter_word() {
    const P4: [&str; 17] = [
        "bash", "sh", "zsh", "dash", "ksh", "python", "python3", "py", "pypy", "node", "deno",
        "bun", "perl", "ruby", "php", "lua", "Rscript",
    ];
    let mut text = "v = 1\n\n".to_owned();
    let mut want = Vec::new();
    for (n, word) in (1..).zip(P4) {
        text += &shell_rule(n, "allow", &[word]);
        want.push(json!(word));
    }
    let exact = shell_rule(33, "allow", &["python"]).replace("exact = false", "exact = true");
    for rule in [
        shell_rule(31, "allow", &["pwsh"]),
        shell_rule(32, "allow", &["npm", "python"]),
        exact,
        shell_rule(34, "deny", &["python"]),
        shell_rule(35, "ask", &["python"]),
        path_rule(36, "read", "allow", "python"),
        path_rule(37, "write", "allow", "python"),
    ] {
        text += &rule;
        want.push(Value::Null);
    }
    let (l, mut c) = L::seeded("t55", &text).await;
    let list = l.list(&mut c).await;
    let got: Vec<Value> = list["rules"]
        .as_array()
        .expect("rules")
        .iter()
        .map(|r| r["interpreter"].clone())
        .collect();
    assert_eq!(got, want, "{list}");

    let book = read("crates/agent/src/rules.rs");
    assert!(book.contains("names_interpreter("));
    for (file, code) in [
        ("agent", book.to_lowercase()),
        ("daemon", read("crates/daemon/src/rules.rs").to_lowercase()),
    ] {
        for word in P4.iter().chain(&["pwsh", "powershell", "cmd"]) {
            let literal = format!("\"{}\"", word.to_lowercase());
            assert!(!code.contains(&literal), "{file}: {word}");
        }
    }
}
