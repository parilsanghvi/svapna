//! The first reading, `toolServers.refresh`, `toolServers.listRead` and the `connection` field: T-MCP2-38 to 40.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::fs::{Flag, Fs, Step, answer, text_page, tool_list};
use crate::h::*;

const LONG: Duration = Duration::from_secs(60);
const DESCRIPTION: &str = "MARK-DESCRIPTION-of-a-tool";

/// Waits for a `toolServers.listRead` of `id`; other notes are kept.
pub async fn told(window: &mut Window, id: &str, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    let want = json!({ "serverId": id });
    let mut kept = Vec::new();
    let found = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match window.c.next_note(left).await {
            Some(note) if note["method"] == "toolServers.listRead" && note["params"] == want => {
                break true;
            }
            Some(note) => kept.push(note),
            None => break false,
        }
    };
    for note in kept.into_iter().rev() {
        window.c.notes.push_front(note);
    }
    found
}

pub async fn both_told(a: &mut Window, b: &mut Window, id: &str, what: &str) {
    assert!(told(a, id, LONG).await, "{what}: window A");
    assert!(told(b, id, LONG).await, "{what}: window B");
}

pub async fn connection(window: &mut Window, project: &str, id: &str) -> Value {
    window.view(project, id).await["connection"].clone()
}

pub async fn edit(window: &mut Window, project: &str, id: &str, server: &Value) {
    let base = window.view(project, id).await["hash"].clone();
    let params = json!({ "serverId": id, "base": base, "server": server });
    let _ = window.done("toolServers.edit", params).await;
}

pub async fn set_on(window: &mut Window, id: &str, on: bool) {
    let params = json!({ "serverId": id, "on": on });
    let _ = window.done("toolServers.setOn", params).await;
}

pub async fn refresh(window: &mut Window, project: &str, id: &str) -> Value {
    let params = json!({ "projectId": project, "serverId": id });
    window.call("toolServers.refresh", params).await
}

#[track_caller]
fn assert_read(connection: &Value, tools: u32, left_out: u32) {
    let at = connection["readAt"].as_str().unwrap_or_default();
    assert!(at.len() >= 20 && at.ends_with('Z'), "{connection}");
    let want = json!({ "readAt": at, "tools": tools, "leftOut": left_out });
    assert_eq!(*connection, want);
}

pub fn tool(name: &str) -> Value {
    json!({ "name": name, "description": DESCRIPTION, "inputSchema": { "type": "object" } })
}

/// T-MCP2-38: svapna reads the list of an added service by itself, tells both windows, and the add never waits for it.
#[tokio::test]
async fn t38_after_an_add() {
    let (t, mut a, mut b) = T::new("mcp2-t38").await;
    let fs = Fs::new();
    let id = a.add(&t.pa, &service("GitHub", &fs.url(), Some(KEY))).await;
    both_told(&mut a, &mut b, &id, "after the add").await;
    assert_read(&connection(&mut b, &t.pa, &id).await, 3, 0);
    assert_eq!(fs.count("tools/list"), 1);

    let (slow, flag) = (Fs::new(), Flag::default());
    let held = flag.clone();
    slow.on("*", move |_| {
        let mut reply = vec![Step::Until(held.clone())];
        reply.extend(text_page(500, ""));
        reply
    });
    let began = Instant::now();
    let slow_id = a.add(&t.pa, &service("Slow", &slow.url(), None)).await;
    let took = began.elapsed();
    // A reading that nobody answers takes 30 seconds.
    assert!(took < Duration::from_secs(20), "the add waited: {took:?}");
    assert_eq!(connection(&mut a, &t.pa, &slow_id).await, Value::Null);
    flag.set();
    both_told(&mut a, &mut b, &slow_id, "the slow one").await;

    let gone = Fs::new();
    gone.close();
    let down = a.add(&t.pa, &service("Down", &gone.url(), None)).await;
    both_told(&mut a, &mut b, &down, "the one that is down").await;
    let state = connection(&mut b, &t.pa, &down).await;
    assert_eq!(state["failure"]["kind"], "notReached", "{state}");
    let sentence = state["failure"]["text"].as_str().expect("a sentence");
    assert!(sentence.contains("Down"), "{sentence}");
    assert_eq!(
        (&state["readAt"], &state["tools"]),
        (&Value::Null, &json!(0))
    );
    // The library names the address it couldn't reach, which may hold a key.
    assert!(
        !log_text().contains(&gone.url()),
        "the address is in the log"
    );
    t.swept(&[&a, &b], &[KEY]);
}

/// T-MCP2-38: a program and a service that is off aren't asked; a new address, and turning it on, are read at once.
#[tokio::test]
async fn t38_a_program_and_an_edit() {
    let (t, mut a, mut b) = T::new("mcp2-t38b").await;
    let marker = t.w.base.join("started.txt");
    let script = t.w.base.join("tool.cmd");
    let line = format!("@echo ran>\"{}\"\r\n", marker.display());
    std::fs::write(&script, line).expect("a program");
    let command = script.display().to_string();
    let tickets = program("Tickets", &command, &json!([]), ("TOKEN", KEY));
    let program_id = a.add(&t.pa, &tickets).await;

    let (one, two, three) = (Fs::new(), Fs::new(), Fs::new());
    let id = a
        .add(&t.pa, &service("GitHub", &one.url(), Some(KEY)))
        .await;
    both_told(&mut a, &mut b, &id, "the first address").await;
    edit(
        &mut a,
        &t.pa,
        &id,
        &service("GitHub", &two.url(), Some(KEY2)),
    )
    .await;
    both_told(&mut a, &mut b, &id, "the second address").await;
    assert_eq!((one.count("tools/list"), two.count("tools/list")), (1, 1));

    set_on(&mut a, &id, false).await;
    edit(
        &mut a,
        &t.pa,
        &id,
        &service("GitHub", &three.url(), Some(KEY)),
    )
    .await;
    assert!(
        !told(&mut a, &id, Duration::from_secs(2)).await,
        "it is off"
    );
    three.assert_untouched("a service that is off");
    assert_eq!(connection(&mut a, &t.pa, &id).await, Value::Null);
    set_on(&mut a, &id, true).await;
    both_told(&mut a, &mut b, &id, "turned on").await;
    assert_read(&connection(&mut a, &t.pa, &id).await, 3, 0);

    assert_eq!(connection(&mut a, &t.pa, &program_id).await, Value::Null);
    assert!(!marker.exists(), "the program was started");
}

/// T-MCP2-39: a refresh answers with the new state, a failure beside the older list, and refuses what it can't read.
#[tokio::test]
async fn t39_refresh() {
    let (t, mut a, mut b) = T::new("mcp2-t39").await;
    let fs = Fs::new();
    let id = a.add(&t.pa, &service("GitHub", &fs.url(), Some(KEY))).await;
    both_told(&mut a, &mut b, &id, "after the add").await;
    fs.tools(json!([tool("read_issue"), tool("close_issue")]));
    let fresh = refresh(&mut a, &t.pa, &id).await;
    let fresh = &fresh["result"]["connection"];
    assert_read(fresh, 2, 0);
    both_told(&mut a, &mut b, &id, "after the refresh").await;
    assert_eq!(connection(&mut b, &t.pa, &id).await, *fresh);

    fs.on("*", |_| text_page(503, ""));
    let failed = refresh(&mut a, &t.pa, &id).await;
    let failed = &failed["result"]["connection"];
    assert_eq!(failed["failure"]["kind"], "serverError", "{failed}");
    assert_eq!(
        (&failed["tools"], &failed["readAt"]),
        (&json!(2), &fresh["readAt"])
    );
    both_told(&mut a, &mut b, &id, "after the failure").await;

    let requests = fs.seen().len();
    let none = refresh(&mut a, &t.pa, NO_ID).await;
    refused(&none, "unknownServer", "an unknown id");
    let other = refresh(&mut a, &t.pb, &id).await;
    refused(&other, "unknownServer", "another project's");
    set_on(&mut a, &id, false).await;
    let off = refresh(&mut a, &t.pa, &id).await;
    refused(&off, "unknownServer", "a service that is off");
    let tickets = program("Tickets", "no-such-tool-7", &json!([]), ("TOKEN", KEY));
    let tickets = a.add(&t.pa, &tickets).await;
    let program = refresh(&mut a, &t.pa, &tickets).await;
    refused(&program, "notAService", "a program");
    assert_eq!(fs.seen().len(), requests);
    t.swept(&[&a, &b], &[KEY]);
}

/// T-MCP2-39: a refresh without the key says so in its state, and sends nothing.
#[tokio::test]
async fn t39_the_key_is_gone() {
    let (t, mut a, mut b) = T::new("mcp2-t39b").await;
    let fs = Fs::new();
    let id = a.add(&t.pa, &service("GitHub", &fs.url(), Some(KEY))).await;
    both_told(&mut a, &mut b, &id, "after the add").await;
    let requests = fs.seen().len();
    for name in t.kept() {
        t.ks.tamper(&name, None);
    }
    let answer = refresh(&mut a, &t.pa, &id).await;
    let state = &answer["result"]["connection"];
    assert_eq!(state["failure"]["kind"], "enterKeyAgain", "{answer}");
    assert_eq!(fs.seen().len(), requests);
}

/// T-MCP2-40: the field in each state of a server, the same after a restart, and never a description or the key.
#[tokio::test]
async fn t40_the_connection_field() {
    let (t, mut a, mut b) = T::new("mcp2-t40").await;
    let (fs, flag) = (Fs::new(), Flag::default());
    let held = flag.clone();
    let nameless = json!({ "inputSchema": { "type": "object" } });
    let tools = json!([tool("read_issue"), nameless, tool("two\nlines")]);
    let list = tool_list(&tools);
    fs.on("tools/list", move |seen| {
        let mut reply = vec![Step::Until(held.clone())];
        reply.extend(answer(seen, list.clone()));
        reply
    });
    let id = a.add(&t.pa, &service("GitHub", &fs.url(), Some(KEY))).await;
    let shown = a.view(&t.pa, &id).await;
    let fields = shown.as_object().expect("a server");
    assert!(!fields.contains_key("connection"), "nothing was read yet");
    flag.set();
    both_told(&mut a, &mut b, &id, "after the add").await;
    let read = connection(&mut a, &t.pa, &id).await;
    assert_read(&read, 1, 2);

    let broken = Fs::new();
    broken.on("*", |_| text_page(500, KEY));
    let bad = service("Broken", &broken.url(), Some(KEY));
    let bad = a.add(&t.pa, &bad).await;
    both_told(&mut a, &mut b, &bad, "the broken one").await;
    let failed = connection(&mut a, &t.pa, &bad).await;
    assert_eq!(failed["failure"]["kind"], "serverError", "{failed}");
    assert!(failed.get("readAt").is_none(), "{failed}");
    let listed = b.list(&t.pa).await.to_string();
    assert!(!listed.contains(DESCRIPTION));
    t.swept(&[&a, &b], &[KEY]);

    let requests = (fs.seen().len(), broken.seen().len());
    let t = t.restart().await;
    let mut a = Window::open(&t.d).await;
    assert_eq!(connection(&mut a, &t.pa, &id).await, read);
    assert_eq!(connection(&mut a, &t.pa, &bad).await, failed);
    assert_eq!((fs.seen().len(), broken.seen().len()), requests);
    t.swept(&[&a], &[KEY]);
}
