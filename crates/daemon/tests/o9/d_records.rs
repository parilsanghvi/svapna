//! What a change keeps, tells and logs, who may make one, and the wire's names (RW2 to RW5): T-O9-59 and 61 to 63.

use serde_json::{Value, json};
use svapna_protocol::{InvalidParamsReason, method};

use crate::h::*;

/// T-O9-59 (RW2, RW3): an add and a remove keep every other byte, record the new hash, and each tell every connection once.
#[tokio::test]
async fn t59_writes_keep_the_file() {
    let deny_push = shell_rule(2, "deny", &["git", "push"]);
    let text = format!(
        "# my rules\nv = 1\nnote = \"mine\" # kept\n\n{}{deny_push}{}",
        shell_rule(1, "allow", &["cargo", "build"])
            .replace("createdAt", "why = \"mine\"\ncreatedAt"),
        path_rule(3, "read", "ask", "docs/**"),
    );
    let (l, mut c) = L::seeded("t59", &text).await;
    let mut other = l.d.client().await;
    let _ = l.list(&mut c).await;
    assert_eq!(l.statuses(&mut c).await, Vec::<Value>::new());

    let new = l.added(&mut c, &deny("rm -rf build")).await;
    let after_add = rules_text(&l.d, &l.p);
    assert!(after_add.starts_with(text.trim_end()), "{after_add}");
    told_once(&l, [&mut c, &mut other]).await;

    l.removed(&mut c, &new).await;
    assert_eq!(rules_text(&l.d, &l.p), text);
    told_once(&l, [&mut c, &mut other]).await;

    l.removed(&mut c, &rid(2)).await;
    assert_eq!(rules_text(&l.d, &l.p), text.replace(&deny_push, ""));
    told_once(&l, [&mut c, &mut other]).await;
}

async fn told_once(l: &L, connections: [&mut Client; 2]) {
    assert_eq!(l.recorded(), l.hash());
    for c in connections {
        let told = l.statuses(c).await;
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0]["state"], "ok");
        assert_eq!(told[0]["hash"], l.hash());
        assert_eq!(l.list(c).await["state"], "ok");
    }
}

/// T-O9-61 (RW4, P2.4 C1): a process in the agent's job gets -32004 on all three methods, and nothing changes.
#[tokio::test]
async fn t61_agent_refused() {
    let (l, mut c, chat) = L::with_clone("t61").await;
    let text = format!("v = 1\n\n{}", shell_rule(2, "deny", &["git", "push"]));
    seed_rules(l.d.home(), &l.p, &text);
    let files = l.files();
    let rows = [
        ("rules.list", json!({ "projectId": l.p })),
        (
            "rules.add",
            json!({ "projectId": l.p, "baseHash": l.hash(), "rule": deny("rm") }),
        ),
        (
            "rules.remove",
            json!({ "projectId": l.p, "ruleId": rid(2) }),
        ),
    ];
    let probes = rows.map(|(name, params)| {
        let frame = json!({ "jsonrpc": "2.0", "id": 2, "method": name, "params": params });
        Probe::new(&l.w, &l.d, name, &[hello_frame(), frame])
    });
    for probe in &probes {
        l.d.tt
            .push(one("run_shell", &json!({ "command": probe.command() })));
    }
    l.d.tt.push(say("ok"));
    let _ = run_with(&l.d, &mut c, &chat, always("allowOnce")).await;
    for probe in &probes {
        let out = probe.output();
        let first = out
            .lines()
            .find_map(|line| line.strip_prefix("FIRST "))
            .unwrap_or_else(|| panic!("the probe never connected: {out}"));
        let first: Value = serde_json::from_str(first).unwrap_or_else(|e| panic!("{e}: {out}"));
        assert_eq!(first["error"]["code"], -32004, "{out}");
        assert!(!out.contains("\"result\""), "{out}");
    }
    assert_eq!(l.files(), files);
}

/// T-O9-62 (RW5): each add and each removal from the list logs one line with the project, rule, verdict and change, never the pattern.
#[tokio::test]
async fn t62_one_line_per_change() {
    const CANARY: &str = "ZqPattern-91c";
    let (l, mut c) = L::new("t62").await;
    for rule in [
        deny(&format!("echo {CANARY}")),
        json!({ "verdict": "ask", "class": "read", "glob": format!("{CANARY}/**") }),
    ] {
        let before = l.logged().len();
        let id = l.added(&mut c, &rule).await;
        assert!(rules_text(&l.d, &l.p).contains(CANARY));
        l.removed(&mut c, &id).await;
        let lines = l.logged()[before..].to_vec();
        assert_eq!(lines.len(), 2, "{lines:?}");
        for (line, change) in lines.iter().zip(["add", "remove"]) {
            let values: Vec<&Value> = line.as_object().expect("line").values().collect();
            for want in [&json!(l.p), &json!(id), &rule["verdict"], &json!(change)] {
                assert!(values.contains(&want), "{want}: {line}");
            }
        }
    }
    assert!(!log_text().contains(CANARY));
}

/// T-O9-63 (RW4, RW5): the relay's list, the new reasons and the generated types; V2.3 raises the protocol version once, and O1 did; M4 WT5 raised it again.
#[test]
fn t63_bookkeeping() {
    let relay = read("app/src-tauri/src/relay.rs");
    let list = relay
        .split_once("pub const ALLOWED_METHODS")
        .and_then(|(_, rest)| rest.split_once("];"))
        .expect("the relay's list")
        .0;
    for name in ["RULES_LIST", "RULES_ADD", "RULES_REMOVE"] {
        assert!(list.contains(&format!("method::{name},")), "{name}");
    }
    assert_eq!(method::RULES_LIST, "rules.list");
    assert_eq!(method::RULES_ADD, "rules.add");
    let reasons = read("app/src/generated/InvalidParamsReason.ts");
    for (reason, wire) in [
        (InvalidParamsReason::InvalidRule, "invalidRule"),
        (InvalidParamsReason::RulesHeld, "rulesHeld"),
        (InvalidParamsReason::RulesUnreadable, "rulesUnreadable"),
    ] {
        assert_eq!(json!(reason), wire);
        assert!(reasons.contains(&format!("\"{wire}\"")), "{wire}");
    }
    for name in [
        "InvalidParamsReason",
        "NewRule",
        "RuleClass",
        "RuleVerdict",
        "RuleView",
        "RulesAddParams",
        "RulesAddResult",
        "RulesListParams",
        "RulesListResult",
        "RulesRemoveParams",
        "RulesRemoveResult",
    ] {
        assert_eq!(
            read(&format!("app/src/generated/{name}.ts")),
            read(&format!("crates/protocol/bindings/{name}.ts")),
            "{name}"
        );
    }
    assert_eq!(svapna_protocol::PROTOCOL_VERSION, 18);
}
