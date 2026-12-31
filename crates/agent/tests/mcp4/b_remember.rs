//! What "Allow and remember", Undo and removing write and take away: T-MCP4-01, 09, 10, 16, 19 and 24 to 27.

use std::os::windows::fs::OpenOptionsExt as _;

use svapna_policy::{Decision, RuleDraft, RulePattern, ToolClass};
use svapna_protocol::ToolServersState;
use svapna_store::layout;

use crate::h::*;

const SHARE_READ: u32 = 1;

fn npm_ci() -> RuleDraft {
    RuleDraft {
        class: ToolClass::Shell,
        pattern: RulePattern::Shell {
            command: "npm".to_owned(),
            args: vec!["ci".to_owned()],
            exact: false,
        },
    }
}

/// T-MCP4-01 and 10: a remembered tool is that one tool of that server in that project, by its exact name, also after a restart.
#[test]
fn t01_one_tool_one_server_one_project() {
    let mut w = W::new("t01");
    let now = w.read_issue();
    let id = w.remember(&w.pa, &now);
    for _ in 0..2 {
        assert_eq!(w.covered(&w.pa, &now), Some(id.clone()));
        assert_eq!(w.covered(&w.pb, &now), None, "another project");
        let other = w.now(&w.other, now.tool.clone());
        assert_eq!(w.covered(&w.pa, &other), None, "another server");
        for name in [
            "post_comment",
            "Read_Issue",
            "read_issue ",
            "read_issue\u{200b}",
            "r\u{435}ad_issue",
        ] {
            let mut other = now.clone();
            name.clone_into(&mut other.tool.name);
            assert_eq!(w.covered(&w.pa, &other), None, "{name:?}");
        }
        w.restart();
    }
    let text = w.text(&w.pa);
    let version = &now.tool.version;
    for line in [
        format!("id = \"{id}\""),
        "class = \"outside\"".to_owned(),
        "verdict = \"allow\"".to_owned(),
        format!("server = \"{}\"", w.github),
        "tool = \"read_issue\"".to_owned(),
        format!("entry = \"{}\"", now.entry),
        format!("version = \"{version}\""),
    ] {
        assert!(text.lines().any(|own| own == line), "{line}: {text}");
    }
    let record = w.record(&w.pa, &id);
    assert_eq!(record["server"], w.github);
    assert_eq!(record["entry"], now.entry);
    let tool = serde_json::to_value(&now.tool).expect("JSON");
    assert_eq!(record["tool"], tool, "as the card showed it");
}

/// T-MCP4-27: remembering again replaces every allow for the tool and nothing else, byte for byte.
#[test]
fn t27_remembered_again() {
    let w = W::new("t27");
    let old = w.read_issue();
    let first = w.remember(&w.pa, &old);
    let record = w.record(&w.pa, &first).to_string();
    let mine = w.text(&w.pa);
    let (_, mine) = mine.split_once("[[rule]]").expect("a rule");
    let twin = mine.replace(&first, &uid(7));
    let block = typed(1, "deny", &w.github, "tool = \"delete_repo\"\n");
    let rest = [
        format!("{NO_RULES}{SHELL}"),
        format!("{block}\n# the end\n[meta]\nowner = \"me\"\n"),
    ];
    let all = format!("{}\n[[rule]]{mine}\n[[rule]]{twin}{}", rest[0], rest[1]);
    w.put_accepted(&w.pa, &all);
    w.put_record(&w.pa, &uid(7), &record);
    let new = w.now(&w.github, tool("read_issue", "Reads more."));
    let id = w.remember(&w.pa, &new);
    assert!(id != first && id != uid(7), "a new id");
    let allows = w.ids(&w.pa, Decision::Allow);
    assert_eq!(allows, [uid(0xff), id.clone()], "one allow for the tool");
    assert_eq!(w.records(&w.pa), files_of(&[&id]));
    assert_eq!(w.covered(&w.pa, &new), Some(id.clone()));
    assert_eq!(w.covered(&w.pa, &old), None);
    let text = w.text(&w.pa);
    for part in [SHELL, &block, "owner = \"me\"\n", "# my rules\n"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    w.rules.remove_allow(&w.pa, &id).expect("undo");
    assert_eq!(w.ids(&w.pa, Decision::Allow), [uid(0xff)]);
}

/// T-MCP4-09 and 24: remembering takes out the approvals of servers that are gone, but only when the list of servers can be trusted; blocks stay.
#[test]
fn t24_the_rules_of_a_gone_server() {
    for row in ["all is well", "held rules", "damaged list", "held list"] {
        let w = W::new("t24");
        let gone = w.remember(&w.pa, &w.now(&w.other, tool("read_issue", "Reads.")));
        let kept = w.remember(&w.pa, &w.read_issue());
        w.servers.remove(&w.other).expect("remove");
        let text = format!("{}{}", w.text(&w.pa), typed(1, "deny", &w.other, ""));
        w.put_accepted(&w.pa, &text);
        w.put_record(&w.pa, &uid(9), "{}");
        let new = w.now(&w.github, tool("close_issue", "Closes."));
        let list = layout::tool_servers_path(&w.root.path);
        let servers = std::fs::read_to_string(&list).expect("the list");
        match row {
            "damaged list" => std::fs::write(&list, "[[server\n").expect("the list"),
            "held list" => {
                std::fs::write(&list, format!("{servers}\n# mine\n")).expect("the list");
                let state = w.servers.list(&w.pa).status.state;
                assert_eq!(state, ToolServersState::ChangedOutside);
            }
            "held rules" => w.put(&w.pa, &format!("{text}# mine\n")),
            _ => {}
        }
        let saved = w.rules.remember_outside(&w.pa, &new);
        let records = w.records(&w.pa);
        if row == "held rules" {
            assert_eq!(why(&saved), "held");
            assert_eq!(w.text(&w.pa), format!("{text}# mine\n"));
            assert_eq!(records, files_of(&[&gone, &kept, &uid(9)]));
            continue;
        }
        let new = saved.expect(row);
        let allows = w.ids(&w.pa, Decision::Allow);
        if row == "all is well" {
            assert_eq!(allows, [kept.clone(), new.clone()], "{row}");
            assert_eq!(records, files_of(&[&kept, &new]), "{row}");
        } else {
            assert_eq!(allows, [gone.clone(), kept.clone(), new.clone()], "{row}");
            assert_eq!(records, files_of(&[&gone, &kept, &new, &uid(9)]), "{row}");
        }
        assert_eq!(w.ids(&w.pa, Decision::Deny), [uid(1)], "{row}: the block");
    }
}

/// T-MCP4-25: a record that no rule names goes when a rule is saved or removed in its project, and nothing else goes.
#[test]
fn t25_what_is_left_over() {
    let w = W::new("t25");
    let fill = || {
        for project in [&w.pa, &w.pb] {
            w.put_record(project, &uid(9), "{}");
            w.put_record(project, "not an id", "{}");
        }
    };
    let inner = w.records_dir(&w.pa).join("a folder.json").join("mine.json");
    std::fs::create_dir_all(inner.parent().expect("a folder")).expect("the folder");
    std::fs::write(&inner, "{}").expect("a file");
    let left = files_of(&["not an id", &uid(9)]);
    fill();
    let id = w.remember(&w.pa, &w.read_issue());
    let own = files_of(&["a folder", &id]);
    assert_eq!(w.records(&w.pa), own);
    assert_eq!(w.records(&w.pb), left, "PB's own");
    assert!(inner.exists(), "a file in a folder");

    let shell = w.rules.add_allow(&w.pb, &npm_ci()).expect("a shell rule");
    fill();
    let _ = w.rules.remove(&w.pb, &shell).expect("removed");
    assert_eq!(w.records(&w.pb), Vec::<String>::new(), "after a removal");
    assert_eq!(w.records(&w.pa).len(), 4, "PA's own");
    let _ = w.rules.add_allow(&w.pa, &npm_ci()).expect("a shell rule");
    assert_eq!(w.records(&w.pa), own, "after another rule was saved");
}

/// T-MCP4-26: when the rule or its record can't be written, neither is there afterwards, and the older rule still counts.
#[test]
fn t26_a_write_that_fails() {
    let w = W::new("t26");
    let old = w.read_issue();
    let id = w.remember(&w.pa, &old);
    let (text, records) = (w.text(&w.pa), w.records(&w.pa));
    let new = w.now(&w.github, tool("read_issue", "Reads more."));
    let mut open = std::fs::OpenOptions::new();
    let held = open.read(true).share_mode(SHARE_READ).open(w.file(&w.pa));
    let held = held.expect("the rules file, held");
    let saved = w.rules.remember_outside(&w.pa, &new);
    assert_eq!(why(&saved), "store");
    drop(held);
    assert_eq!((w.text(&w.pa), w.records(&w.pa)), (text, records));
    assert_eq!(w.covered(&w.pa, &old), Some(id));

    std::fs::write(w.records_dir(&w.pb), "a file in the folder's place").expect("a file");
    let saved = w.rules.remember_outside(&w.pb, &old);
    assert_eq!(why(&saved), "store");
    assert!(!w.file(&w.pb).exists(), "a rule without its record");
}

/// T-MCP4-16 and 19: Undo and removing take exactly one rule with its record, and an older file has its old bytes again.
#[test]
fn t16_undo_and_removing() {
    let w = W::new("t16");
    let older = format!("{NO_RULES}{SHELL}\n[meta]\nowner = \"me\"\n");
    w.put_accepted(&w.pa, &older);
    let now = w.read_issue();
    let first = w.remember(&w.pa, &now);
    let with_first = w.text(&w.pa);
    assert!(with_first.contains(SHELL), "{with_first}");
    let post = w.now(&w.github, tool("post_comment", "Posts."));
    let second = w.remember(&w.pa, &post);
    assert_eq!(w.records(&w.pa), files_of(&[&first, &second]));
    let (verdict, _) = w.rules.remove(&w.pa, &second).expect("removed");
    assert_eq!(verdict, Decision::Allow);
    assert_eq!(w.text(&w.pa), with_first);
    assert_eq!(w.records(&w.pa), files_of(&[&first]));
    assert_eq!(w.covered(&w.pa, &post), None);
    assert_eq!(w.covered(&w.pa, &now), Some(first.clone()));
    w.rules.remove_allow(&w.pa, &first).expect("undone");
    assert_eq!(w.text(&w.pa), older);
    assert_eq!(w.records(&w.pa), Vec::<String>::new());
    assert_eq!(why(&w.rules.remove_allow(&w.pa, &first)), "unknownRule");
}
