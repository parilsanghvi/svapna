//! The rules list and a server's tools: T-MCP5-39 and 40.

use serde_json::{Value, json};

use crate::fp::tool;
use crate::fs::Fs;
use crate::h::{NO_ID, service};
use crate::h24::rid;
use crate::r::*;
use crate::s::*;
use crate::support::say;

/// What the rules list says of a rule: the server's name, why it doesn't count, how the server stands, and whether the tool is unknown.
async fn shown(s: &mut S, rule: &str) -> Value {
    let project = json!({ "projectId": s.project });
    let list = s.a.done("rules.list", project).await;
    let rules = list["rules"].as_array().expect("rules");
    let own = rules.iter().find(|r| r["ruleId"] == rule);
    let own = &own.unwrap_or_else(|| panic!("no {rule}: {list}"))["outside"];
    json!([
        own["server"],
        own["rests"],
        own["serverState"],
        own["isUnknown"]
    ])
}

/// T-MCP5-39: a remembered tool that doesn't count says why, a server that is off keeps its name, and both are told.
#[tokio::test]
async fn t39_what_was_remembered() {
    let mut s = S::new("m5-t39").await;
    let (fs, other) = (Fs::new(), Fs::new());
    let mut rules = Vec::new();
    for name in ["Good", "Edited", "Bare", "Both", "Off", "Later"] {
        let id = s.add(name, &fs, None).await;
        let rule = remember(&mut s, name, "read_issue").await;
        if matches!(name, "Edited" | "Both" | "Later") {
            s.edit(&id, &service(name, &other.url(), None)).await;
        }
        if matches!(name, "Bare" | "Both") {
            let record = records_dir(&s, &s.project).join(format!("{rule}.json"));
            std::fs::remove_file(record).expect("delete the record");
        }
        if matches!(name, "Off" | "Later") {
            s.set_on(&id, false).await;
        }
        rules.push(rule);
    }
    let want = [
        json!(["Good", null, null, false]),
        json!(["Edited", "changed", null, false]),
        json!(["Bare", "noRecord", null, false]),
        json!(["Both", "noRecord", null, false]),
        json!(["Off", null, "off", false]),
        json!(["Later", "changed", "off", false]),
    ];
    let mut told = Vec::new();
    for rule in &rules {
        told.push(shown(&mut s, rule).await);
    }
    assert_eq!(told, want);
}

/// T-MCP5-39: a server that the project doesn't have is gone, one of another project too and without its name; a tool is unknown only when a list was read that doesn't have it.
#[tokio::test]
async fn t39_what_isnt_there() {
    let mut s = S::new("m5-t39b").await;
    let (fs, dead) = (Fs::new(), Fs::new());
    let here = s.add("GitHub", &fs, None).await;
    let deleted = s.add("Deleted", &fs, None).await;
    let of_it = json!({ "serverId": deleted });
    let _ = s.a.done("toolServers.remove", of_it).await;
    let pb = s.t.pb.clone();
    let foreign = s.a.add(&pb, &service("Foreign", &fs.url(), None)).await;
    let mut ticked = service("Shared", &fs.url(), None);
    ticked["allProjects"] = json!(true);
    let shared = s.a.add(&pb, &ticked).await;
    s.a.read_by_itself(&pb, &shared).await;
    let reports = s.reports("Tickets", &json!({}));
    let unread = s.add_program("Tickets", &reports, &json!([])).await;
    dead.close();
    let failed = s.add("Dead", &dead, None).await;
    let rows = [
        (
            &here,
            "deny",
            Some("read_issue"),
            json!(["GitHub", null, null, false]),
        ),
        (
            &here,
            "ask",
            Some("no_such"),
            json!(["GitHub", null, null, true]),
        ),
        (&here, "ask", None, json!(["GitHub", null, null, false])),
        (
            &deleted,
            "deny",
            Some("no_such"),
            json!([null, null, "gone", false]),
        ),
        (
            &foreign,
            "ask",
            Some("read_issue"),
            json!([null, null, "gone", false]),
        ),
        (
            &shared,
            "ask",
            Some("no_such"),
            json!(["Shared", null, null, true]),
        ),
        (
            &unread,
            "ask",
            Some("no_such"),
            json!(["Tickets", null, null, false]),
        ),
        (
            &failed,
            "ask",
            Some("no_such"),
            json!(["Dead", null, null, false]),
        ),
    ];
    let mut wrong = Vec::new();
    for (n, (server, verdict, tool, want)) in (1..).zip(rows) {
        add_rule(&mut s, n, verdict, server, tool).await;
        let told = shown(&mut s, &rid(n)).await;
        if told != want {
            wrong.push(format!("{n}: {told}, not {want}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(reports.runs().len(), 0, "the list started a program");
}

/// What `toolServers.tools` answers.
async fn tools_of(s: &mut S, id: &str) -> Value {
    let params = json!({ "projectId": s.project, "serverId": id });
    s.a.done("toolServers.tools", params).await
}

/// T-MCP5-40: a server's tools come from what was read, in its order, with codes for odd letters and a long description cut and marked; nothing read isn't an empty list, a failed reading leaves the old one, and nothing is asked or started.
#[tokio::test]
async fn t40_a_servers_tools() {
    let mut s = S::new("m5-t40").await;
    let (fs, bare) = (Fs::new(), Fs::new());
    let long = "Reads. ".repeat(3_000);
    let mut first = tool("read_issue");
    first["description"] = json!(long);
    let mut silent = tool("silent");
    silent["description"] = Value::Null;
    let odd = tool("a\u{435}d");
    fs.tools(json!([first, odd, silent, tool("add")]));
    let id = s.add("GitHub", &fs, None).await;
    let asked = fs.count("tools/list");
    let read = tools_of(&mut s, &id).await;
    assert_eq!(fs.count("tools/list"), asked, "the server was asked");
    let tools = read["tools"].as_array().expect("tools");
    let names: Vec<&Value> = tools.iter().map(|t| &t["name"]).collect();
    assert_eq!(names, ["read_issue", "a\\u{435}d", "silent", "add"]);
    let shown = tools[0]["description"].as_str().expect("a text");
    assert!(shown.len() > 100 && shown.len() < long.len() && long.starts_with(shown));
    let is_cut: Vec<bool> = tools.iter().map(|t| t["isCut"] == true).collect();
    assert_eq!(is_cut, [true, false, false, false]);
    assert_eq!(tools[2].get("description"), None);
    assert_eq!(tools[3]["description"], "The tool add.");

    fs.close();
    let of_it = json!({ "projectId": s.project, "serverId": id });
    let _ = s.a.call("toolServers.refresh", of_it).await;
    assert_eq!(tools_of(&mut s, &id).await, read, "after a failed reading");

    bare.tools(json!([]));
    let empty = s.add("Empty", &bare, None).await;
    assert_eq!(tools_of(&mut s, &empty).await, json!({ "tools": [] }));
    let reports = s.reports("Tickets", &json!({}));
    let program = s.add_program("Tickets", &reports, &json!([])).await;
    assert_eq!(tools_of(&mut s, &program).await, json!({}), "never read");
    assert_eq!(reports.runs().len(), 0, "it was started");
    let _ = s.quiet([find("issue"), say("ok")]).await;
    let known = tools_of(&mut s, &program).await;
    assert_eq!(known["tools"].as_array().map(Vec::len), Some(3));
    s.close().await;
}

/// T-MCP5-40: another project's server and an unknown one give no tools, and one that is off still has the list that was read.
#[tokio::test]
async fn t40_not_in_this_project() {
    let mut s = S::new("m5-t40b").await;
    let fs = Fs::new();
    let pb = s.t.pb.clone();
    let foreign = s.a.add(&pb, &service("Foreign", &fs.url(), None)).await;
    s.a.read_by_itself(&pb, &foreign).await;
    for id in [foreign.as_str(), NO_ID] {
        let params = json!({ "projectId": s.project, "serverId": id });
        let answer = s.a.call("toolServers.tools", params).await;
        assert!(answer["result"]["tools"].is_null(), "{answer}");
        assert!(!answer.to_string().contains("read_issue"), "{answer}");
    }
    let id = s.add("GitHub", &fs, None).await;
    let read = tools_of(&mut s, &id).await;
    assert_eq!(read["tools"].as_array().map(Vec::len), Some(3));
    s.set_on(&id, false).await;
    assert_eq!(tools_of(&mut s, &id).await, read, "it was read before");
}
