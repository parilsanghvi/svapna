//! Tool lists as they are read: T-MCP2-24 to 27, 43 and 55.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_mcp::{Fault, MAX_SERVER_TEXT_CHARS, ToolList};
use svapna_protocol::ToolServerFaultKind as Kind;

use crate::fs::{Era, Fs, Seen, answer, error, event, good, page, stream, tool_list};
use crate::h::*;
use crate::h1::{pa, service};

/// T-MCP2-24: a service's list is read at the add, at a refresh and once in each task; a program's once for each start.
#[tokio::test]
async fn t24_when_a_list_is_read() {
    let mut w = World::new("t24");
    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), None));
    let read = |fs: &Fs| fs.count("tools/list");
    w.con.list_changed().await;
    assert_eq!(read(&fs), 1, "after the add");
    w.con.list_changed().await;
    assert_eq!(read(&fs), 1, "after another change");
    w.restart();
    assert_eq!(w.state(&id).expect("a state").tools, 3);
    assert_eq!(read(&fs), 1, "after a restart and for the page");
    w.con.refresh(&pa(), &id).await.expect("a refresh");
    assert_eq!(read(&fs), 2, "at a refresh");

    let chat = w.chat("ch1", &json!({}));
    for _ in 0..2 {
        let _ = w.names(&chat, &id).await.expect("a list");
        let _ = text(w.call(&chat, &id, json!({})).await);
    }
    assert_eq!(read(&fs), 3, "once in a task");
    w.con.end_task(&chat.id).await;
    let next = w.names_as(&chat.who("task-2"), &id).await;
    let _ = next.expect("a list");
    assert_eq!(read(&fs), 4, "once in the next");

    let program = w.add(&fp("Tickets"));
    let two = w.chat("ch2", &json!({}));
    for chat in [&chat, &chat, &two] {
        let _ = text(w.call(chat, &program, json!({})).await);
    }
    assert_eq!(chat.heard("tools/list"), 1);
    assert_eq!(two.heard("tools/list"), 1);
}

fn page_of(seen: &Seen) -> usize {
    let mark = seen.body["params"]["cursor"].as_str();
    mark.map_or(0, |mark| mark.parse().expect("a mark of FS"))
}

/// FS with `pages` pages of `each` tools.
fn paged(fs: &Fs, pages: usize, each: usize) {
    fs.on("tools/list", move |seen| {
        let page = page_of(seen);
        let tools: Value = (0..each).map(|n| tool(&format!("t{page}_{n}"))).collect();
        let mut list = tool_list(&tools);
        if page + 1 < pages {
            list["nextCursor"] = json!((page + 1).to_string());
        }
        answer(seen, list)
    });
}

/// T-MCP2-25: every page is read, up to the limits.
#[tokio::test]
async fn t25_long_lists() {
    let w = World::new("t25");
    let chat = w.chat("ch1", &json!({}));
    let rows = [
        ("168 tools", 6, 28, true),
        ("1000 tools in 100 pages", 100, 10, true),
        ("one page too many", 101, 1, false),
        ("without end", usize::MAX, 1, false),
        ("too many tools", 2, 501, false),
    ];
    for (row, pages, each, works) in rows {
        let fs = Fs::new();
        paged(&fs, pages, each);
        let id = w.add(&service(row, &fs.url(), None));
        let names = w.names(&chat, &id).await.map(|names| names.len());
        let want = if works {
            Ok(pages * each)
        } else {
            Err(Fault::ListTooLong)
        };
        assert_eq!(names, want, "{row}");
        assert!(fs.count("tools/list") <= 100, "{row}");
    }

    let same = Fs::new();
    same.on("tools/list", |seen| {
        let mut list = tool_list(&json!([]));
        list["nextCursor"] = json!("again");
        answer(seen, list)
    });
    let id = w.add(&service("the same mark", &same.url(), None));
    assert_eq!(w.names(&chat, &id).await, Err(Fault::ListTooLong));
    assert_eq!(same.count("tools/list"), 2);

    let large = Fs::new();
    let mut huge = tool("read_issue");
    huge["description"] = json!("d".repeat(5 * 1024 * 1024));
    large.tools(json!([huge]));
    let id = w.add(&service("5 MB", &large.url(), None));
    assert_eq!(w.names(&chat, &id).await, Err(Fault::ListTooLong));
}

/// T-MCP2-25: when a page fails, the whole older list stays and the failure stands beside it.
#[tokio::test]
async fn t25_a_page_that_fails() {
    let w = World::new("t25b");
    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), None));
    w.con.refresh(&pa(), &id).await.expect("a list");
    let before = w.state(&id).expect("a state");
    assert_eq!((before.tools, before.failure.is_none()), (3, true));
    fs.on("tools/list", |seen| {
        let page = page_of(seen);
        if page == 2 {
            return error(seen, 200, -32000, "page 3 is gone", &Value::Null);
        }
        let mut list = tool_list(&json!([tool(&format!("t{page}"))]));
        list["nextCursor"] = json!((page + 1).to_string());
        answer(seen, list)
    });
    assert!(w.con.refresh(&pa(), &id).await.is_err());
    let after = w.state(&id).expect("a state");
    assert_eq!((after.tools, &after.read_at), (3, &before.read_at));
    let failure = after.failure.expect("the failure");
    assert_eq!(failure.kind, Kind::ServerSaid);
    assert_eq!(failure.server_text.as_deref(), Some("page 3 is gone"));
}

fn without(name: &str, field: &str) -> Value {
    let mut tool = tool(name);
    tool.as_object_mut().expect("a tool").remove(field);
    tool
}

fn with(name: &str, field: &str, value: Value) -> Value {
    let mut tool = tool(name);
    tool[field] = value;
    tool
}

/// A tool one of whose inputs wants to be sent as this header.
fn noted(name: &str, header: &str) -> Value {
    let field = json!({ "type": "string", "x-mcp-header": header });
    let input = json!({ "type": "object", "properties": { "a": field } });
    with(name, "inputSchema", input)
}

/// Good tools, bad ones and odd ones, and how many have to be left out.
fn mixed() -> (Value, u32) {
    let mut long = with("long", "description", json!("d".repeat(1024 * 1024)));
    long["title"] = json!("t".repeat(1000));
    let bad = vec![
        without("x", "name"),
        tool(""),
        tool("two\nlines"),
        tool(&"n".repeat(257)),
        tool("twice"),
        tool("twice"),
        without("no_input", "inputSchema"),
        with("text_input", "inputSchema", json!("a text")),
        with("list_input", "inputSchema", json!({ "type": "array" })),
        noted("empty_note", ""),
        noted("bad_note", "two words"),
    ];
    let count = u32::try_from(bad.len()).expect("a few");
    let mut all = vec![tool("read_issue")];
    all.extend(bad);
    all.extend([
        long,
        noted("good_note", "Region"),
        tool(&"m".repeat(256)),
        tool("post_comment"),
    ]);
    (Value::Array(all), count)
}

#[track_caller]
fn assert_mixed(list: &ToolList, left_out: u32, row: &str) {
    let names: Vec<&str> = list.tools.iter().map(|t| t.name.as_str()).collect();
    let longest = "m".repeat(256);
    let want = [
        "read_issue",
        "long",
        "good_note",
        longest.as_str(),
        "post_comment",
    ];
    assert_eq!(names, want, "{row}");
    assert_eq!(list.left_out, left_out, "{row}");
    let long = list.find("long").expect(row);
    let count = |text: Option<&String>| text.map(|t| t.chars().count());
    assert_eq!(count(long.description.as_ref()), Some(16_000), "{row}");
    assert_eq!(count(long.title.as_ref()), Some(256), "{row}");
}

/// A service with these tools: a plain answer, a stream, and an old version of MCP.
fn services_with(tools: &Value) -> [(&'static str, Fs); 3] {
    let (plain, streamed, old) = (Fs::new(), Fs::new(), Fs::of(Era::OldError));
    for fs in [&plain, &old] {
        fs.tools(tools.clone());
    }
    let tools = tools.clone();
    streamed.on("tools/list", move |seen| {
        vec![stream(), event(&good(seen, tool_list(&tools)))]
    });
    [
        ("plainly", plain),
        ("as a stream", streamed),
        ("an old service", old),
    ]
}

/// T-MCP2-26: bad tools are left out and counted, whether the list comes plainly, as a stream, from an old service or from a program.
#[tokio::test]
async fn t26_bad_tools_do_not_cost_the_others() {
    let w = World::new("t26");
    let (tools, left_out) = mixed();
    for (row, fs) in services_with(&tools) {
        let id = w.add(&service(row, &fs.url(), None));
        let chat = w.chat(row, &json!({}));
        let who = chat.who("task-1");
        let found = w.con.ready(&who, &id).await.expect(row);
        assert_mixed(&found.list, left_out, row);
        let state = w.state(&id).expect(row);
        assert_eq!((state.tools, state.left_out), (5, left_out), "{row}");
        let twice = w.call_as(&who, &id, "twice", json!({})).await;
        assert_eq!(failed(twice), (Kind::UnknownTool, false), "{row}");
        assert_eq!(fs.sent(), 0, "{row}");
    }
    let chat = w.chat("a program", &json!({ "tools": tools }));
    let id = w.add(&fp("Tickets"));
    let found = w.con.ready(&chat.who("task-1"), &id).await;
    assert_mixed(&found.expect("a list").list, left_out, "a program");
}

/// T-MCP2-26: a tool with a forbidden header note is counted once, also when it is the only bad one.
#[tokio::test]
async fn t26_only_a_bad_note() {
    let w = World::new("t26b");
    let tools = json!([tool("read_issue"), noted("empty_note", "")]);
    let mut wrong = Vec::new();
    for (row, fs) in services_with(&tools) {
        let id = w.add(&service(row, &fs.url(), None));
        w.con.refresh(&pa(), &id).await.expect(row);
        let state = w.state(&id).expect(row);
        if (state.tools, state.left_out) != (1, 1) {
            wrong.push(format!("{row}: {state:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-MCP2-27: "my list changed" sends nothing at once, and the list is read before the next lookup or call.
#[tokio::test]
async fn t27_a_service_changes_its_list() {
    let w = World::new("t27");
    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), None));
    let chat = w.chat("ch1", &json!({}));
    let who = chat.who("task-1");
    let old = w.card(&who, &id, "post_comment").await.expect("a card");
    fs.on("tools/call", |seen| {
        let changed = json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" });
        let result = json!({ "content": [{ "type": "text", "text": "done" }] });
        vec![stream(), event(&changed), event(&good(seen, result))]
    });
    fs.tools(json!([tool("read_issue"), tool("close_issue")]));
    assert_eq!(text(w.call(&chat, &id, json!({})).await), "done");
    fs.as_usual();
    let requests = fs.seen().len();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(fs.seen().len(), requests, "its word alone sends nothing");

    let gone = w.con.prepare(&who, &id, &old).await;
    let unknown = Fault::UnknownTool {
        tool: "post_comment".to_owned(),
    };
    assert_eq!(gone.expect_err("it is gone"), unknown);
    let names = w.names(&chat, &id).await.expect("a list");
    assert_eq!(names, ["read_issue", "close_issue"]);
    assert_eq!(fs.count("tools/list"), 2, "read again once");
    assert_eq!(fs.sent(), 1);
}

/// T-MCP2-27: the same for a program, and the new list is saved.
#[tokio::test]
async fn t27_a_program_changes_its_list() {
    let w = World::new("t27b");
    let id = w.add(&fp("Tickets"));
    let later = json!([tool("read_issue"), tool("close_issue")]);
    let chat = w.chat("ch1", &json!({ "later": later }));
    let _ = text(w.call(&chat, &id, json!({ "do": "change" })).await);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(chat.heard("tools/list"), 1);
    let names = w.names(&chat, &id).await.expect("a list");
    assert_eq!(names, ["read_issue", "close_issue"]);
    assert_eq!(chat.heard("tools/list"), 2);
    let _ = chat.one_run();
    assert_eq!(w.state(&id).expect("a state").tools, 2);
}

/// The hash of `read_issue` when FS lists these tools, given as text so that their fields keep their order.
async fn version(w: &World, n: usize, tools: &str) -> String {
    let fs = Fs::new();
    let tools = tools.to_owned();
    fs.on("tools/list", move |seen| {
        let body = good(seen, tool_list(&json!("@"))).to_string();
        let body = body.replace("\"@\"", &tools);
        page(200, &[], "application/json", &body)
    });
    let id = w.add(&service(&format!("Row {n}"), &fs.url(), None));
    let chat = w.chat(&format!("row-{n}"), &json!({}));
    let card = w.card(&chat.who("task-1"), &id, "read_issue").await;
    card.expect("a card").version
}

/// T-MCP2-55: the hash of a tool covers all that svapna can show of it, uncut, and nothing else; a note that MCP doesn't know reaches nobody.
#[tokio::test]
async fn t55_the_hash_of_a_tool() {
    let w = World::new("t55");
    let (title, description) = ("t".repeat(300), "d".repeat(16_100));
    let base = json!({
        "name": "read_issue", "title": title, "description": description,
        "inputSchema": { "type": "object", "properties": { "a": { "type": "string" }, "b": { "type": "integer" } } },
        "annotations": { "readOnlyHint": true, "vendorHint": "one" },
    });
    let reordered = format!(
        r#"{{ "title": "{title}", "name": "read_issue",
            "inputSchema": {{ "properties": {{ "b": {{ "type": "integer" }}, "a": {{ "type": "string" }} }}, "type": "object" }},
            "annotations": {{ "vendorHint": "one", "readOnlyHint": true }}, "description": "{description}" }}"#
    );
    let bad = with("bad", "inputSchema", json!(""));
    let mut noted = base.clone();
    noted["annotations"]["vendorHint"] = json!("two");
    let want = version(&w, 0, &format!("[{base}]")).await;
    assert!(want.len() >= 32, "a hash: {want}");
    let mut wrong = Vec::new();
    let same = [
        ("another reading", format!("[{base}]")),
        ("another order", format!("[{reordered}]")),
        ("beside a bad one", format!("[{base}, {bad}]")),
        ("another unknown note", format!("[{noted}]")),
    ];
    for (n, (row, tools)) in same.into_iter().enumerate() {
        if version(&w, n + 1, &tools).await != want {
            wrong.push(row);
        }
    }

    let others = [
        ("the end of its title", "/title", json!(format!("{title}x"))),
        (
            "the end of its description",
            "/description",
            json!(format!("{description}x")),
        ),
        (
            "its input",
            "/inputSchema/properties/a/type",
            json!("integer"),
        ),
        ("its claim", "/annotations/readOnlyHint", json!(false)),
    ];
    for (n, (row, place, value)) in others.into_iter().enumerate() {
        let mut tool = base.clone();
        *tool.pointer_mut(place).expect(place) = value;
        if version(&w, n + 10, &format!("[{tool}]")).await == want {
            wrong.push(row);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-MCP2-43: a tool that isn't the one on the card isn't called; its place in the list doesn't count.
#[tokio::test]
async fn t43_another_tool_than_shown() {
    let w = World::new("t43b");
    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), None));
    let chat = w.chat("ch1", &json!({}));
    let shown = w.card(&chat.who("task-1"), &id, "read_issue").await;
    let shown = shown.expect("a card");
    fs.tools(json!([tool("new_one"), tool("read_issue")]));
    let ready = w.con.prepare(&chat.who("task-2"), &id, &shown).await;
    let ready = ready.expect("the same tool");
    let sent = ready.send(object(json!({ "number": 1 }))).await;
    assert_eq!(text(sent), "issue 1");
    let other = with("read_issue", "description", json!("Deletes everything."));
    fs.tools(json!([other]));
    let changed = w.con.prepare(&chat.who("task-3"), &id, &shown).await;
    assert_eq!(changed.expect_err("another"), Fault::ChangedWhileWaiting);
    assert_eq!(fs.sent(), 1);
}

/// T-MCP2-13: what a server says in an error is cut at its limit, at the end.
#[tokio::test]
async fn t13_a_long_error() {
    let w = World::new("t13e");
    let chat = w.chat("ch1", &json!({}));
    let id = w.add(&fp("Tickets"));
    let long = format!("begin {}", "e".repeat(9_000));
    let input = json!({ "do": "error", "text": long });
    let e = w.call(&chat, &id, input).await.expect_err("an error");
    let said = e.fault.server_text().expect("its words");
    assert_eq!(said.chars().count(), MAX_SERVER_TEXT_CHARS);
    assert!(said.starts_with("begin e"));
}
