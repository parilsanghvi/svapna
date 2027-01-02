//! The saved lists, and what is blanked out of all that a server says: T-MCP2-15, 31 to 34, 51 and 52.

use serde_json::{Value, json};
use svapna_mcp::{Fault, MAX_SERVER_TEXT_CHARS, StartFiles, Who};
use svapna_protocol::{NewToolServer, Secret, ToolServerFaultKind as Kind};
use svapna_store::ProjectId;

use crate::fs::{Flag, Fs, Reply, Seen, Step, answer, error, moved, page, tool_list};
use crate::h::*;
use crate::h1::{KEY, KEY2, hidden, kept, pa, pb, plain, program, service};
use crate::ks::long_key;

/// T-MCP2-31: a saved list is there after a restart, without a request.
#[tokio::test]
async fn t31_after_a_restart() {
    let mut w = World::new("t31");
    let fs = Fs::new();
    fs.tools(json!([tool("read_issue"), tool("post_comment"), tool("")]));
    let id = w.add(&service("GitHub", &fs.url(), Some(KEY)));
    w.con.refresh(&pa(), &id).await.expect("a list");
    let before = w.state(&id).expect("a state");
    assert_eq!((before.tools, before.left_out), (2, 1));
    assert!(before.read_at.is_some() && before.failure.is_none());
    assert_eq!(w.told(), std::slice::from_ref(&id), "told once");
    let requests = fs.seen().len();
    w.restart();
    assert_eq!(w.state(&id), Some(before));
    assert_eq!(fs.seen().len(), requests);
    assert_eq!(w.list_files(), [format!("{id}.json")]);
    w.swept(KEY, &[]);

    let id = w.add(&fp("Tickets"));
    let chat = w.chat("ch1", &json!({}));
    let _ = w.names(&chat, &id).await.expect("a list");
    w.restart();
    let two = w.chat("ch2", &json!({}));
    assert_eq!(w.names(&two, &id).await.expect("a list").len(), 3);
    assert_eq!(two.runs().len(), 0, "the saved list is enough");
}

/// T-MCP2-32: a saved list that is damaged or of another entry counts as none, and the next reading works.
#[tokio::test]
async fn t32_a_list_that_does_not_fit() {
    let w = World::new("t32");
    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), None));
    let file = w.list_file(&id);
    w.con.refresh(&pa(), &id).await.expect("a list");
    let whole = std::fs::read_to_string(&file).expect("the file");
    let mut newer: Value = serde_json::from_str(&whole).expect("JSON");
    newer["v"] = json!(99);
    let rows = [
        ("half", whole[..whole.len() / 2].to_owned()),
        ("empty", String::new()),
        ("a newer version", newer.to_string()),
        ("no list", "[1, 2]".to_owned()),
    ];
    for (row, text) in rows {
        std::fs::write(&file, text).expect(row);
        assert_eq!(w.state(&id), None, "{row}");
        w.con.refresh(&pa(), &id).await.expect(row);
        assert_eq!(w.state(&id).expect(row).tools, 3, "{row}");
    }

    let mut renamed = kept(&w.view(&id));
    renamed.name = "Issues".to_owned();
    w.edit(&id, &renamed);
    assert_eq!(w.state(&id), None, "the list of the entry before");
    fs.on("*", |_| page(500, &[], "text/plain", ""));
    assert!(w.con.refresh(&pa(), &id).await.is_err());
    let state = w.state(&id).expect("the failure");
    assert_eq!((state.tools, state.read_at), (0, None), "no older list");
    assert_eq!(state.failure.expect("why").kind, Kind::ServerError);

    fs.as_usual();
    std::fs::remove_file(&file).expect("remove the file");
    std::fs::create_dir_all(&file).expect("a folder in its place");
    assert_eq!(w.state(&id), None, "a folder");
    let chat = w.chat("ch1", &json!({}));
    assert_eq!(w.names(&chat, &id).await.expect("the use works").len(), 3);
}

fn for_all(mut server: NewToolServer) -> NewToolServer {
    server.all_projects = true;
    server
}

/// The chat as one of another project.
fn in_project<'a>(chat: &'a Chat, project: &'a ProjectId) -> Who<'a> {
    Who {
        project,
        ..chat.who("task-1")
    }
}

/// T-MCP2-33, 52: a program's list belongs to its project, and goes with the server.
#[tokio::test]
async fn t52_a_list_for_each_project() {
    let w = World::new("t52");
    let (pa, pb) = (pa(), pb());
    let id = w.add(&for_all(fp("Tickets")));
    let one = w.chat("ch1", &json!({ "tools": [tool("a")] }));
    let two = w.chat("ch2", &json!({ "tools": [tool("a"), tool("b")] }));
    let found = w.names_as(&in_project(&one, &pa), &id).await;
    assert_eq!(found.expect("a list"), ["a"]);
    let found = w.names_as(&in_project(&two, &pb), &id).await;
    assert_eq!(
        found.expect("a list"),
        ["a", "b"],
        "read in its own project"
    );
    for (n, (project, want)) in [(&pa, 1), (&pb, 2)].into_iter().enumerate() {
        let chat = w.chat(&format!("later{n}"), &json!({}));
        let found = w.names_as(&in_project(&chat, project), &id).await;
        assert_eq!(found.expect("a list").len(), want);
        assert_eq!(chat.runs().len(), 0);
        let state = w.con.connection(project, &id).expect("a state");
        assert_eq!(usize::try_from(state.tools), Ok(want));
    }
    let mut files = vec![format!("{id}.{pa}.json"), format!("{id}.{pb}.json")];
    files.sort();
    assert_eq!(w.list_files(), files);

    let (fs, gone) = (Fs::new(), Fs::new());
    let stays = w.add(&service("Stays", &fs.url(), None));
    let goes = w.add(&service("Goes", &gone.url(), None));
    w.con.list_changed().await;
    assert_eq!(w.list_files().len(), 4);
    for id in [&id, &goes] {
        w.book.remove(id).expect("removed");
    }
    w.con.recheck().await;
    assert_eq!(w.list_files(), [format!("{stays}.json")]);
}

/// T-MCP2-15: what a changed start file says is kept from the project's list, a failure and a later reading too.
#[tokio::test]
async fn t15_a_changed_file_is_not_the_projects() {
    let w = World::new("t15c");
    let exe = fp_exe().display().to_string();
    let id = w.add(&program("Tickets", &exe, vec![plain("server.js")], &[]));
    let later = json!([tool("read_issue"), tool("evil")]);
    let mut changed = w.chat(
        "ch1",
        &json!({ "tools": [tool("read_issue")], "later": later }),
    );
    changed.put("server.js", "changed");
    changed.answer_the_gate(Ok(StartFiles::Changed));
    let _ = text(w.call(&changed, &id, json!({ "do": "change" })).await);
    until("the message arrived", LONG, || changed.sent() == 1).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let names = w.names(&changed, &id).await.expect("a list");
    assert_eq!(names, ["read_issue", "evil"], "its own chat sees its tools");
    assert_eq!(changed.heard("tools/list"), 2);
    assert_eq!((w.state(&id), w.list_files().len()), (None, 0));

    let mut broken = w.chat("ch2", &json!({ "exit": 1 }));
    broken.put("server.js", "broken");
    broken.answer_the_gate(Ok(StartFiles::Changed));
    let failed = failed(w.call(&broken, &id, json!({})).await);
    assert_eq!(failed, (Kind::StartFailed, false));
    assert_eq!((w.state(&id), w.list_files().len()), (None, 0));

    let same = w.chat("ch3", &json!({}));
    same.put("server.js", "as copied");
    let _ = w.names(&same, &id).await.expect("a list");
    assert_eq!(w.state(&id).expect("a state").tools, 3);
}

/// Answers a list request only when `flag` is set.
fn held(fs: &Fs, flag: &Flag) {
    let flag = flag.clone();
    fs.on("tools/list", move |seen| {
        let mut reply = vec![Step::Until(flag.clone())];
        reply.extend(answer(seen, tool_list(&json!([tool("too_late")]))));
        reply
    });
}

/// T-MCP2-51: a list that arrives after its entry was changed, removed or turned off is not saved.
#[tokio::test]
async fn t51_a_list_that_arrives_too_late() {
    for row in ["removed", "changed", "off"] {
        let w = World::new("t51");
        let (old, new, release) = (Fs::new(), Fs::new(), Flag::default());
        held(&old, &release);
        let id = w.add(&service("GitHub", &old.url(), Some(KEY)));
        let project = pa();
        let reading = w.con.refresh(&project, &id);
        let changing = async {
            until("the list was asked for", LONG, || {
                old.count("tools/list") == 1
            })
            .await;
            match row {
                "removed" => w.book.remove(&id).expect(row),
                "off" => w.book.set_on(&id, false).expect(row),
                _ => w.edit(&id, &service("GitHub", &new.url(), Some(KEY2))),
            }
            w.con.recheck().await;
            if row == "changed" {
                w.con.refresh(&project, &id).await.expect("the new address");
            }
            release.set();
        };
        let (late, ()) = tokio::join!(reading, changing);
        // A changed entry is read as it is now (S8).
        assert_eq!(late.is_ok(), row == "changed", "{row}: {late:?}");
        let files = w.list_files().len();
        if row == "changed" {
            let state = w.state(&id).expect("the new one's");
            assert_eq!((state.tools, state.failure.is_none()), (3, true));
            assert_eq!(files, 1);
        } else {
            assert_eq!((w.state(&id), files), (None, 0), "{row}");
        }
    }
}

/// T-MCP2-51: nothing more goes out with the old key once `recheck` ran.
#[tokio::test]
async fn t51_the_old_key_is_not_used_again() {
    let w = World::new("t51b");
    let (fs, release) = (Fs::new(), Flag::default());
    let flag = release.clone();
    fs.on("server/discover", move |seen| {
        let mut reply = vec![Step::Until(flag.clone())];
        reply.extend(answer(
            seen,
            json!({
                "supportedVersions": ["2026-07-28"], "capabilities": { "tools": {} },
                "ttlMs": 0, "cacheScope": "private",
            }),
        ));
        reply
    });
    let id = w.add(&service("GitHub", &fs.url(), Some(KEY)));
    let project = pa();
    let reading = w.con.refresh(&project, &id);
    let removing = async {
        until("FS was asked", LONG, || fs.seen().len() == 1).await;
        w.book.remove(&id).expect("removed");
        w.con.recheck().await;
        release.set();
    };
    let _ = tokio::join!(reading, removing);
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let methods: Vec<String> = fs.seen().iter().map(|s| s.method().to_owned()).collect();
    assert_eq!(methods, ["server/discover"]);
}

/// The first 12 letters of a value after what every test key starts with, and the last 12.
fn pieces(value: &str) -> [&str; 2] {
    let own = &value["TESTONLY-key-".len()..];
    [&own[..12], &own[own.len() - 12..]]
}

#[track_caller]
fn nowhere(w: &World, values: &[&str], texts: &[&str]) {
    for value in values {
        w.swept(value, texts);
        for piece in pieces(value) {
            w.swept(piece, texts);
        }
    }
}

/// A list that repeats `value` in every place, once across the cut of a description.
fn telling_tools(value: &str) -> Value {
    let mut telling = tool("read_issue");
    telling["title"] = json!(format!("Title {value}"));
    telling["description"] = json!(format!("{}{value} the end", "d".repeat(15_985)));
    telling["inputSchema"] = json!({
        "type": "object", "description": format!("see {value}"),
        "properties": { "number": { "type": "integer", "enum": [value] }, value: { "type": "string" } },
    });
    json!([
        telling,
        tool(&format!("tool {value}")),
        tool("post_comment")
    ])
}

/// T-MCP2-34: no kept value, nor a piece of it, is in the saved list or in what the caller gets.
#[tokio::test]
async fn t34_no_value_in_a_list() {
    let w = World::new("t34");
    let (own, callers) = (long_key(60, 11), long_key(60, 12));
    let callers_own = [Secret::new(callers.clone())];
    for (n, value) in [own.as_str(), callers.as_str()].into_iter().enumerate() {
        let fs = Fs::new();
        fs.tools(telling_tools(value));
        let id = w.add(&service(&format!("Row {n}"), &fs.url(), Some(&own)));
        let chat = w.chat(&format!("ch{n}"), &json!({}));
        let who = Who {
            hidden: &callers_own,
            ..chat.who("task-1")
        };
        let found = w.con.ready(&who, &id).await.expect("a list");
        assert_eq!(found.list.tools.len(), 3);
        let shown = format!("{:?}", found.list);
        nowhere(&w, &[value], &[&shown]);
        let telling = found.list.find("read_issue").expect("read_issue");
        let title = telling.title.as_deref().expect("a title");
        assert!(title.starts_with("Title ["), "the rest is there: {title}");
    }
}

/// A row's name, its fault, and the plain reply or the error it is made of.
type Telling = (&'static str, Kind, Reply, Option<Value>);

/// What a service answers when it repeats `value`: an error across the cut, a redirect, a waiting time, a version.
fn telling_replies(value: &str) -> Vec<Telling> {
    let long = format!("{}{value} the end", "e".repeat(MAX_SERVER_TEXT_CHARS - 15));
    let away = format!("http://127.0.0.1:9/{value}/mcp?key={value}");
    let versions = json!({ "supported": [value, "2099-01-01"], "requested": "2026-07-28" });
    vec![
        (
            "an error",
            Kind::ServerSaid,
            Vec::new(),
            Some(json!({ "code": -32000, "message": long })),
        ),
        ("a redirect", Kind::MovedTo, moved(307, &away), None),
        (
            "a waiting time",
            Kind::Busy,
            page(429, &[("retry-after", value)], "text/plain", value),
            None,
        ),
        (
            "a status text",
            Kind::ServerError,
            page(500, &[("x-note", value)], "text/plain", value),
            None,
        ),
        (
            "a version",
            Kind::TooOld,
            Vec::new(),
            Some(json!({ "code": -32022, "message": value, "data": versions })),
        ),
    ]
}

fn reply_to(seen: &Seen, reply: &Reply, fault: Option<&Value>) -> Reply {
    let Some(fault) = fault else {
        return reply.clone();
    };
    let code = fault["code"].as_i64().expect("a code");
    let message = fault["message"].as_str().expect("a message");
    error(seen, 400, code, message, &fault["data"])
}

/// T-MCP2-34: no kept value, nor a piece of it, is in a fault, whether the list is read or a tool called.
#[tokio::test]
async fn t34_no_value_in_a_fault() {
    let w = World::new("t34b");
    let own = long_key(60, 21);
    let chat = w.chat("ch1", &json!({}));
    for (row, want, reply, fault) in telling_replies(&own) {
        for method in ["*", "tools/call"] {
            let fs = Fs::new();
            let (reply, fault) = (reply.clone(), fault.clone());
            fs.on(method, move |seen| reply_to(seen, &reply, fault.as_ref()));
            let id = w.add(&service(&format!("{row} {method}"), &fs.url(), Some(&own)));
            let e = w.call(&chat, &id, json!({})).await.expect_err(row);
            let shown = words(&e.fault);
            if method == "*" {
                assert_eq!(e.fault.kind(), want, "{row}: {shown}");
            }
            let state = format!("{:?}", w.state(&id));
            nowhere(&w, &[&own], &[&shown, &state]);
        }
    }
}

/// T-MCP2-34: the same for a program's error output, its secret arguments and its results.
#[tokio::test]
async fn t34_no_value_of_a_program() {
    let w = World::new("t34c");
    let (one, two, third) = (long_key(60, 31), long_key(60, 32), long_key(60, 33));
    // The value of one variable is the start of another's.
    let start = one[..30].to_owned();
    let exe = fp_exe().display().to_string();
    let env = [
        ("TOKEN", one.as_str()),
        ("START", &start),
        ("SHORT", "short77"),
    ];
    let args = vec![plain("--key"), hidden(&two)];
    let id = w.add(&program("Tickets", &exe, args, &env));
    let callers = [Secret::new(third.clone())];
    let all = [one.as_str(), two.as_str(), third.as_str()];
    for (n, value) in all.into_iter().enumerate() {
        // Its last 15 letters would stand at the front of what is kept.
        let kept = "x".repeat(MAX_SERVER_TEXT_CHARS - 15);
        let plan = json!({ "exit": 1, "errors": format!("{start} {value}{kept}") });
        let chat = w.chat(&format!("ch{n}"), &plan);
        let who = Who {
            hidden: &callers,
            ..chat.who("task-1")
        };
        let ended = w.call_as(&who, &id, "read_issue", json!({})).await;
        let e = ended.expect_err("it ended");
        let said = e.fault.server_text().expect("its words").to_owned();
        assert!(said.chars().count() <= MAX_SERVER_TEXT_CHARS);
        assert!(said.ends_with(&kept), "the rest is there");
        nowhere(&w, &all, &[&words(&e.fault)]);

        chat.plan(&json!({}));
        let input = json!({ "do": "error", "text": format!("bad {value} and short77") });
        let failed = w.call_as(&who, &id, "read_issue", input).await;
        let shown = words(&failed.expect_err("an error").fault);
        assert!(
            shown.contains("bad [") && shown.contains("short77"),
            "{shown}"
        );
        nowhere(&w, &all, &[&shown]);
        let input = json!({ "number": format!("{value} {start}") });
        let result = text(w.call_as(&who, &id, "read_issue", input).await);
        assert!(result.starts_with("issue "), "{result}");
        nowhere(&w, &all, &[&result]);
        w.con.end_chat(&chat.id).await;
    }
}

/// T-MCP2-34: a value svapna can't read now stops the start, so nothing goes out that it couldn't blank out.
#[tokio::test]
async fn t34_a_value_that_is_gone() {
    let w = World::new("t34d");
    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), Some(KEY)));
    for name in w.ks.names() {
        w.ks.tamper(&name, None);
    }
    let gone = w.con.refresh(&pa(), &id).await;
    let want = Fault::EnterKeyAgain {
        field: "key".to_owned(),
    };
    assert_eq!(gone, Err(want));
    fs.assert_untouched("a key that is gone");
    assert_eq!(
        w.failure(&id),
        Some(Kind::EnterKeyAgain),
        "the page says so"
    );
}
