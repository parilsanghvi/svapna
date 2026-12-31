//! MCP4 tests of an outside rule's form (T-MCP4-NN), written by the test agent from mcp4-remembering-tests.md: which rules are valid, and how a tool's name is shown.

use std::collections::BTreeSet;

use svapna_policy::{
    Decision, Rule, RulePattern, RuleProblem, RuleSet, RuleSource, ToolClass, plain_name,
};

const RULE: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000001";
const SERVER: &str = "0193a1b2-c3d4-7e5f-8a9b-00000000000a";

/// Server, tool, entry and version; an empty text stands for a field that isn't there.
type Fields = [&'static str; 4];

const ALL: Fields = [SERVER, "read_issue", "an entry", "a version"];

fn rule(verdict: Decision, [server, tool, entry, version]: Fields) -> Rule {
    let given = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    Rule {
        id: RULE.to_owned(),
        class: ToolClass::Outside,
        pattern: RulePattern::Outside {
            server: server.to_owned(),
            tool: given(tool),
            entry: given(entry),
            version: given(version),
        },
        verdict,
        source: RuleSource::User,
    }
}

/// Why a rule is invalid; `None` when it is good.
fn fault(rule: &Rule) -> Option<RuleProblem> {
    let set = RuleSet::new(vec![rule.clone()]);
    set.invalid().first().map(|invalid| invalid.problem)
}

/// T-MCP4-02: an allow rule needs all four fields and ids as svapna writes them.
#[test]
fn t02_an_allow_needs_all_four() {
    let is_good = |fields: Fields| fault(&rule(Decision::Allow, fields)).is_none();
    assert!(is_good(ALL));
    for at in 0..ALL.len() {
        let mut fields = ALL;
        fields[at] = "";
        assert!(!is_good(fields), "without field {at}");
    }
    for server in [
        "GitHub",
        "0193A1B2-C3D4-7E5F-8A9B-00000000000A",
        "0193a1b2c3d47e5f8a9b00000000000a",
        "{0193a1b2-c3d4-7e5f-8a9b-00000000000a}",
        "..\\0193a1b2-c3d4-7e5f-8a9b-00000000000a",
    ] {
        let mut fields = ALL;
        fields[0] = server;
        assert!(!is_good(fields), "{server}");
    }
    for id in ["..\\x", "", "0193A1B2-C3D4-7E5F-8A9B-000000000001"] {
        let mut odd = rule(Decision::Allow, ALL);
        id.clone_into(&mut odd.id);
        assert!(fault(&odd).is_some(), "the rule's own id {id:?}");
    }
}

/// T-MCP4-20 and 21: a block needs a server's id, takes no pattern, may leave the tool out, and doesn't look at an entry or a version.
#[test]
fn t20_a_block_that_cannot_work() {
    for verdict in [Decision::Deny, Decision::Ask] {
        for good in [ALL, [SERVER, "", "", ""], [SERVER, "read_issue", "", ""]] {
            assert_eq!(fault(&rule(verdict, good)), None, "{verdict} {good:?}");
        }
        for (server, tool) in [
            ("", "read_issue"),
            ("GitHub", "read_issue"),
            ("0193A1B2-C3D4-7E5F-8A9B-00000000000A", ""),
            (SERVER, "*"),
            (SERVER, "read_*"),
        ] {
            let bad = rule(verdict, [server, tool, "", ""]);
            assert!(fault(&bad).is_some(), "{verdict} {server} {tool}");
        }
        let mut empty = rule(verdict, ALL);
        empty.pattern = RulePattern::Outside {
            server: SERVER.to_owned(),
            tool: Some(String::new()),
            entry: None,
            version: None,
        };
        assert!(fault(&empty).is_some(), "{verdict} with an empty tool");
    }
}

/// T-MCP4-10: names that look the same are shown so that they don't, in characters everybody can see.
#[test]
fn t10_names_that_look_the_same() {
    let names = [
        "read_issue",
        "Read_Issue",
        "read_issue ",
        "read_issue\u{200b}",
        "r\u{435}ad_issue",
        "caf\u{e9}",
        "cafe\u{301}",
        // The code of U+200B, typed out by the server.
        "read_issue\\u{200b}",
    ];
    let shown: BTreeSet<String> = names.iter().map(|name| plain_name(name)).collect();
    assert_eq!(shown.len(), names.len(), "two look the same: {shown:?}");
    for text in &shown {
        assert!(text.chars().all(|c| c.is_ascii_graphic()), "{text:?}");
    }
    assert_eq!(plain_name("read_issue"), "read_issue");
    let text = rule(Decision::Allow, [SERVER, "r\u{435}ad", "e", "v"]).to_string();
    assert_eq!(
        text,
        format!("allow outside {SERVER}: {}", plain_name("r\u{435}ad"))
    );
}
