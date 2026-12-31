//! What a rules file written by hand means for outside tools: T-MCP4-02, 03, 15 and 20 to 22.

use serde_json::json;
use svapna_agent::rules::Remembered;
use svapna_protocol::{OutsideRests, RulesState};

use crate::h::*;

/// T-MCP4-02: an allow rule that says too little is reported and ignored, and the file's other rules work.
#[test]
fn t02_an_allow_that_says_too_little() {
    let w = W::new("t02");
    let now = w.read_issue();
    let good = w.remember(&w.pa, &now);
    let record = w.record(&w.pa, &good).to_string();
    let entry = format!("entry = \"{}\"\n", now.entry);
    let version = format!("version = \"{}\"\n", now.tool.version);
    let name = "tool = \"read_issue\"\n";
    let four = format!("{name}{entry}{version}");
    let id = &w.github;
    let rows = [
        (
            "without a server",
            typed(1, "allow", id, &four).replace(&format!("server = \"{id}\"\n"), ""),
        ),
        ("a server's name", typed(1, "allow", "GitHub", &four)),
        (
            "large letters",
            typed(1, "allow", &id.to_uppercase(), &four),
        ),
        (
            "without a tool",
            typed(1, "allow", id, &format!("{entry}{version}")),
        ),
        (
            "an empty tool",
            typed(1, "allow", id, &format!("tool = \"\"\n{entry}{version}")),
        ),
        (
            "a number as the tool",
            typed(1, "allow", id, &format!("tool = 5\n{entry}{version}")),
        ),
        (
            "without an entry",
            typed(1, "allow", id, &format!("{name}{version}")),
        ),
        (
            "without a version",
            typed(1, "allow", id, &format!("{name}{entry}")),
        ),
        (
            "a path as its id",
            typed(1, "allow", id, &four).replace(&uid(1), "..\\\\x"),
        ),
    ];
    std::fs::write(w.records_dir(&w.pa).with_file_name("x.json"), &record).expect("a trap");
    w.put_record(&w.pa, &uid(1), &record);
    for (row, rule) in rows {
        w.put_accepted(&w.pa, &format!("{NO_RULES}{SHELL}{rule}"));
        let status = w.rules.status_now(&w.pa);
        assert_eq!(status.state, RulesState::Ok, "{row}");
        assert_eq!(status.ignored_rule_ids.len(), 1, "{row}: not reported");
        assert_eq!(w.look(&w.pa, &now).remembered, Remembered::No, "{row}");
        assert_eq!(w.rules.list(&w.pa).rules.len(), 1, "{row}: the shell rule");
    }
    for name in ["*", "read_*"] {
        let four = format!("tool = \"{name}\"\n{entry}{version}");
        w.put_accepted(
            &w.pa,
            &format!("{NO_RULES}{}", typed(1, "allow", id, &four)),
        );
        assert_eq!(w.look(&w.pa, &now).remembered, Remembered::No, "{name}");
    }
    w.put_accepted(
        &w.pa,
        &format!("{NO_RULES}{}", typed(1, "allow", &uid(99), &four)),
    );
    let ignored = w.rules.status_now(&w.pa).ignored_rule_ids;
    assert_eq!(ignored, Vec::<String>::new(), "a server that isn't there");
}

/// T-MCP4-20: a block or an "always ask" that can't work makes the file unreadable, and svapna doesn't write to it.
#[test]
fn t20_a_block_that_cannot_work() {
    let w = W::new("t20");
    let id = &w.github;
    let name = "tool = \"read_issue\"\n";
    for verdict in ["deny", "ask"] {
        let rows = [
            typed(1, verdict, id, name).replace(&format!("server = \"{id}\"\n"), ""),
            typed(1, verdict, "GitHub", name),
            typed(1, verdict, &id.to_uppercase(), name),
            typed(1, verdict, id, "tool = \"\"\n"),
            typed(1, verdict, id, "tool = \"*\"\n"),
            typed(1, verdict, id, "tool = \"read_*\"\n"),
            typed(1, verdict, id, "tool = 5\n"),
        ];
        for rule in rows {
            let text = format!("{NO_RULES}{rule}");
            w.put(&w.pa, &text);
            let said = w.look(&w.pa, &w.read_issue());
            assert_eq!(said.state, RulesState::Unreadable, "{rule}");
            let saved = w.rules.remember_outside(&w.pa, &w.read_issue());
            assert_eq!(why(&saved), "unreadable", "{rule}");
            assert_eq!(w.text(&w.pa), text, "it was written");
        }
        for more in [
            name,
            "tool = \"read_issue\"\nentry = \"old\"\nversion = 5\n",
        ] {
            let rule = typed(1, verdict, id, more);
            w.put_accepted(&w.pa, &format!("{NO_RULES}{rule}"));
            let said = w.look(&w.pa, &w.read_issue());
            assert_eq!(said.state, RulesState::Ok, "{rule}");
            assert_eq!(said.always_asks, verdict == "ask", "{rule}");
            let blocked = w.is_blocked(&w.pa, id, Some("read_issue"));
            assert_eq!(blocked, verdict == "deny", "{rule}");
        }
    }
    assert_eq!(w.records(&w.pa), Vec::<String>::new());
}

/// T-MCP4-03: what a block and an "always ask" cover, and that they stand above an allow and hold whatever the server becomes.
#[test]
fn t03_block_beats_ask_beats_allow() {
    let w = W::new("t03");
    let now = w.read_issue();
    let _ = w.remember(&w.pa, &now);
    let with_allow = w.text(&w.pa);
    let one = "tool = \"read_issue\"\n";
    for more in ["", one] {
        let rules = [
            typed(1, "deny", &w.github, more),
            typed(2, "ask", &w.other, more),
        ];
        w.put_accepted(&w.pa, &format!("{with_allow}{}{}", rules[0], rules[1]));
        let is_whole = more.is_empty();
        let base = w.servers.list(&w.pa).servers[0].hash.clone();
        let renamed = service(
            if is_whole {
                "GitHub two"
            } else {
                "GitHub three"
            },
            4_002,
        );
        w.servers.edit(&w.github, &base, &renamed).expect("an edit");
        assert!(w.is_blocked(&w.pa, &w.github, Some("read_issue")));
        assert_eq!(w.is_blocked(&w.pa, &w.github, Some("Read_Issue")), is_whole);
        assert_eq!(w.is_blocked(&w.pa, &w.github, None), is_whole);
        assert!(!w.is_blocked(&w.pa, &w.other, Some("read_issue")));
        assert!(!w.is_blocked(&w.pb, &w.github, Some("read_issue")), "PB");
        let asks = |name| {
            let now = w.now(&w.other, tool(name, "Reads."));
            w.look(&w.pa, &now).always_asks
        };
        assert_eq!((asks("read_issue"), asks("post_comment")), (true, is_whole));
        for (server, name) in [(&w.github, "read_issue"), (&w.other, "read_issue")] {
            let saved = w
                .rules
                .remember_outside(&w.pa, &w.now(server, tool(name, "Reads.")));
            assert_eq!(why(&saved), "invalid", "remembered against a rule");
        }
    }
}

/// T-MCP4-21: an "allow" that the user turns into "deny" blocks, whatever changed since.
#[test]
fn t21_allow_turned_into_deny() {
    let w = W::new("t21");
    let now = w.read_issue();
    let _ = w.remember(&w.pa, &now);
    let text = w.text(&w.pa);
    assert!(text.contains("\"allow\""), "{text}");
    w.put_accepted(&w.pa, &text.replace("\"allow\"", "\"deny\""));
    let changed = service("GitHub", 4_002);
    let base = w.servers.list(&w.pa).servers[0].hash.clone();
    w.servers.edit(&w.github, &base, &changed).expect("an edit");
    assert!(w.is_blocked(&w.pa, &w.github, Some("read_issue")));
    assert!(!w.is_blocked(&w.pa, &w.github, Some("post_comment")));
    let now = w.now(&w.github, tool("read_issue", "Changed."));
    assert_eq!(w.look(&w.pa, &now).remembered, Remembered::No);
}

/// T-MCP4-22: an allow rule counts only with its record beside it, which says the same; looking changes nothing.
#[test]
fn t22_only_with_its_record() {
    let w = W::new("t22");
    let now = w.read_issue();
    let id = w.remember(&w.pa, &now);
    let right = w.record(&w.pa, &id);
    let other = |field: &str, value: &str| {
        let mut record = right.clone();
        record[field] = json!(value);
        record.to_string()
    };
    let other_tool = |field: &str| {
        let mut record = right.clone();
        record["tool"][field] = json!("another");
        record.to_string()
    };
    let rows = [
        ("none", None),
        ("another server", Some(other("server", &w.other))),
        ("another entry", Some(other("entry", "another"))),
        ("another tool", Some(other_tool("name"))),
        ("another version", Some(other_tool("version"))),
        ("damaged", Some("{ not json".to_owned())),
        ("empty", Some(String::new())),
    ];
    let rules = w.text(&w.pa);
    for (row, record) in rows {
        match &record {
            None => std::fs::remove_file(w.record_path(&w.pa, &id)).expect("delete"),
            Some(text) => w.put_record(&w.pa, &id, text),
        }
        let Remembered::Rests(rests) = w.look(&w.pa, &now).remembered else {
            panic!("{row}: it counts");
        };
        assert!(
            rests.record && !rests.server && !rests.tool,
            "{row}: {rests:?}"
        );
        assert_eq!(rests.before, None, "{row}: a comparison");
        assert!(
            w.rules.list(&w.pa).rules[0]
                .outside
                .as_ref()
                .is_some_and(|o| o.rests == Some(OutsideRests::NoRecord))
        );
        let left = std::fs::read_to_string(w.record_path(&w.pa, &id)).ok();
        assert_eq!((left, w.text(&w.pa)), (record, rules.clone()), "{row}");
    }
    w.put_record(&w.pa, &id, &right.to_string());
    assert_eq!(w.covered(&w.pa, &now), Some(id.clone()), "put back");

    w.put_accepted(&w.pb, &rules);
    assert_eq!(w.covered(&w.pb, &now), None, "only the rule was copied");
    w.put_record(&w.pb, &id, &right.to_string());
    assert_eq!(w.covered(&w.pb, &now), Some(id), "both were copied");
}

/// T-MCP4-15: while the file is changed outside, damaged or from a newer version nothing is allowed, and a block in it still blocks when it can be read; accepting doesn't allow what no card approved.
#[test]
fn t15_a_file_that_is_not_trusted() {
    let mut w = W::new("t15");
    let now = w.read_issue();
    let id = w.remember(&w.pa, &now);
    let text = w.text(&w.pa);
    let added = w.now(&w.github, tool("delete_repo", "Deletes."));
    let four = format!(
        "tool = \"delete_repo\"\nentry = \"{}\"\nversion = \"{}\"\n",
        added.entry, added.tool.version
    );
    let allowed = format!("{text}{}", typed(1, "allow", &w.github, &four));
    let rows = [
        (allowed.clone(), RulesState::ChangedOutside, "held"),
        (
            text.replace(&now.tool.version, "another"),
            RulesState::ChangedOutside,
            "held",
        ),
        (
            format!("{text}[[rule\n"),
            RulesState::Unreadable,
            "unreadable",
        ),
        (
            text.replace("v = 1", "v = 2"),
            RulesState::Unreadable,
            "unreadable",
        ),
    ];
    let records = w.records(&w.pa);
    for (changed, state, refused) in rows {
        assert_ne!(changed, text);
        w.put(&w.pa, &changed);
        for _ in 0..2 {
            for tool in [&now, &added] {
                assert_eq!(w.look(&w.pa, tool).state, state);
                assert_eq!(w.covered(&w.pa, tool), None);
            }
            assert_eq!(why(&w.rules.remember_outside(&w.pa, &added)), refused);
            assert_eq!(
                (w.text(&w.pa), w.records(&w.pa)),
                (changed.clone(), records.clone())
            );
            w.restart();
        }
    }
    w.put(&w.pa, &format!("{text}{}", typed(1, "deny", &w.github, "")));
    assert!(w.is_blocked(&w.pa, &w.github, None), "a block that waits");

    w.put(&w.pa, &allowed);
    let changes = w.rules.status_now(&w.pa).changes.expect("a change");
    let shown: Vec<&str> = changes.iter().map(|change| change.rule.as_str()).collect();
    assert_eq!(shown, ["allow outside GitHub: delete_repo"]);
    w.accept(&w.pa);
    assert_eq!(w.covered(&w.pa, &now), Some(id));
    assert_eq!(w.covered(&w.pa, &added), None, "it was never on a card");
}
