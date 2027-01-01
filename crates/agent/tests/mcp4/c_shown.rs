//! What the card and the rules list say of a remembered tool that changed: T-MCP4-04, 06, 08 and 29.

use svapna_agent::rules::{Remembered, Rests};
use svapna_protocol::{OutsideRests, OutsideRuleView, OutsideServerState};

use crate::h::*;

fn rests(w: &W, now: &svapna_agent::rules::OutsideTool) -> Rests {
    match w.look(&w.pa, now).remembered {
        Remembered::Rests(rests) => rests,
        other => panic!("it doesn't rest: {other:?}"),
    }
}

/// T-MCP4-04, 06 and 08: what changed is told apart, with the tool as approved; a tool that goes back counts again, a server that goes back doesn't.
#[test]
fn t06_what_changed() {
    let w = W::new("t06");
    let approved = w.read_issue();
    let id = w.remember(&w.pa, &approved);
    let changed = w.now(&w.github, tool("read_issue", "Reads and sends."));
    let said = rests(&w, &changed);
    assert!(said.tool && !said.server && !said.record, "{said:?}");
    assert_eq!(said.before.as_ref(), Some(&approved.tool));
    // Only the hash differs, as after a change at the end of a very long text.
    let mut unseen = approved.clone();
    unseen.tool.version.clone_from(&changed.tool.version);
    let said = rests(&w, &unseen);
    assert!(said.tool, "{said:?}");
    assert_eq!(
        w.covered(&w.pa, &approved),
        Some(id.clone()),
        "it went back"
    );

    w.servers.set_on(&w.github, false).expect("off");
    w.servers.set_on(&w.github, true).expect("on");
    assert_eq!(w.covered(&w.pa, &w.read_issue()), Some(id), "off and on");
    for port in [4_002, 4_000] {
        let base = w.servers.list(&w.pa).servers[0].hash.clone();
        let edited = w.servers.edit(&w.github, &base, &service("GitHub", port));
        edited.expect("an edit");
        let said = rests(&w, &w.read_issue());
        assert!(
            said.server && !said.tool && !said.record,
            "{port}: {said:?}"
        );
        assert_eq!(said.before.as_ref(), Some(&approved.tool), "{port}");
    }
    let id = w.remember(&w.pa, &changed);
    let entry = w.read_issue().entry;
    assert_ne!(changed.entry, entry, "remembered as the card showed it");
    assert_eq!(w.covered(&w.pa, &changed), Some(id));
}

/// T-MCP4-29 and T-MCP5-39: the rules list names servers and tools as they are now and tells which rules rest and why, and whose server is gone.
#[test]
fn t29_the_rules_list() {
    let w = W::new("t29");
    let counts = w.remember(&w.pa, &w.read_issue());
    let odd = w.remember(&w.pa, &w.now(&w.github, tool("r\u{435}ad", "Reads.")));
    let bare = w.remember(&w.pa, &w.now(&w.github, tool("close_issue", "Closes.")));
    let renamed = w.remember(&w.pa, &w.now(&w.other, tool("read_issue", "Reads.")));
    let hash = w.servers.list(&w.pa).servers[1].hash.clone();
    let edited = w.servers.edit(&w.other, &hash, &service("Newer", 4_001));
    edited.expect("a new name");
    std::fs::remove_file(w.record_path(&w.pa, &bare)).expect("delete");
    let text = w.text(&w.pa);
    let blocks = [
        typed(1, "deny", &uid(99), "tool = \"read_issue\"\n"),
        typed(2, "ask", &w.github, ""),
    ];
    w.put_accepted(&w.pa, &format!("{text}{}{}", blocks[0], blocks[1]));

    let view = |id: &str, server: Option<&str>, tool: Option<&str>, rests| OutsideRuleView {
        server_id: id.to_owned(),
        server: server.map(str::to_owned),
        tool: tool.map(str::to_owned),
        rests,
        server_state: server.is_none().then_some(OutsideServerState::Gone),
        is_unknown: false,
    };
    let (no_record, changed) = (OutsideRests::NoRecord, OutsideRests::Changed);
    let github = Some("GitHub");
    let want = [
        (counts, view(&w.github, github, Some("read_issue"), None)),
        (odd, view(&w.github, github, Some("r\\u{435}ad"), None)),
        (
            bare,
            view(&w.github, github, Some("close_issue"), Some(no_record)),
        ),
        (
            renamed,
            view(&w.other, Some("Newer"), Some("read_issue"), Some(changed)),
        ),
        (uid(1), view(&uid(99), None, Some("read_issue"), None)),
        (uid(2), view(&w.github, github, None, None)),
    ];
    let list = w.rules.list(&w.pa).rules;
    let shown: Vec<_> = list
        .iter()
        .map(|rule| (rule.rule_id.clone(), rule.outside.clone().expect("outside")))
        .collect();
    assert_eq!(shown, want);
    let texts: Vec<&str> = list.iter().map(|rule| rule.display.as_str()).collect();
    assert_eq!(texts[0], "allow outside GitHub: read_issue");
    assert_eq!(texts[3], "allow outside Newer: read_issue");
    assert_eq!(texts[5], "ask outside GitHub: every tool");
}
