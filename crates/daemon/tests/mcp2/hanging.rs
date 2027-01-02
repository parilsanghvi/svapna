//! Refreshes of a service that holds its answer back: T-MCP2-66 to 68.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::Semaphore;

use crate::fs::{Flag, Fs, Step, answer, tool_list};
use crate::h::*;
use crate::h24;
use crate::readings::{both_told, connection, edit, refresh, set_on, told, tool};
use crate::support::{self, Reply, gate, say};

/// Only a fault reaches it: svapna waits 30 seconds for a list.
const GUARD: Duration = Duration::from_secs(10);

/// What comes of `work`, which needs nothing that a service still holds back.
async fn soon<T>(what: &str, work: impl Future<Output = T>) -> T {
    let done = tokio::time::timeout(GUARD, work).await;
    done.unwrap_or_else(|_| panic!("{what}: nothing came of it within {GUARD:?}"))
}

fn tools(count: usize) -> Value {
    (0..count).map(|n| tool(&format!("tool_{n}"))).collect()
}

/// From now on the list waits for the flag, and then has three tools.
fn hold(fs: &Fs) -> Flag {
    let flag = Flag::default();
    let held = flag.clone();
    let list = tool_list(&tools(3));
    fs.on("tools/list", move |seen| {
        [vec![Step::Until(held.clone())], answer(seen, list.clone())].concat()
    });
    flag
}

/// Services whose first list of this many tools was read and told.
async fn added(
    t: &T,
    (a, b): (&mut Window, &mut Window),
    services: usize,
    count: usize,
) -> Vec<(Fs, String)> {
    let mut all = Vec::new();
    for n in 0..services {
        let fs = Fs::new();
        fs.tools(tools(count));
        let server = service(&format!("S{n}"), &fs.url(), Some(KEY));
        let id = a.add(&t.pa, &server).await;
        all.push((fs, id));
    }
    for (_, id) in &all {
        both_told(a, b, id, "after the add").await;
    }
    all
}

/// Sends a refresh and goes on without its answer, once the service was asked for its list this many times.
async fn begin(window: &mut Window, project: &str, (fs, id): (&Fs, &str), times: usize) {
    let asked = async {
        loop {
            tokio::time::sleep(Duration::from_millis(5)).await;
            if fs.count("tools/list") >= times {
                break;
            }
        }
    };
    tokio::select! {
        biased;
        early = refresh(window, project, id) => panic!("not held: {early}"),
        () = soon("the service was asked", asked) => {}
    }
}

/// The next answer to a request that was sent without waiting; other notes are kept.
async fn late(window: &mut Window) -> Value {
    let mut kept = Vec::new();
    let found = loop {
        let note = window.c.next_note(GUARD).await;
        let note = note.unwrap_or_else(|| panic!("no answer, only {kept:#?}"));
        if note.get("method").is_none() {
            break note;
        }
        kept.push(note);
    };
    for note in kept.into_iter().rev() {
        window.c.notes.push_front(note);
    }
    found
}

/// Whether nothing came but notes that nobody asked for.
fn has_only_notes(window: &Window) -> bool {
    let mut notes = window.c.notes.iter();
    notes.all(|note| note.get("method").is_some())
}

/// Asks for the list ten times, which is more work than a request sent before needs to get under way.
async fn rounds(window: &mut Window, project: &str) {
    for _ in 0..10 {
        let _ = window.list(project).await;
    }
}

#[track_caller]
fn assert_tools(connection: &Value, count: usize, what: &str) {
    assert_eq!(connection["tools"], count, "{what}: {connection}");
    assert!(connection["failure"].is_null(), "{what}: {connection}");
}

/// Two tasks of window A: one whose model has written "one" and writes "two" when the semaphore opens, and one with a card.
struct Tasks {
    writing: String,
    goes_on: Arc<Semaphore>,
    asking: String,
    card: Value,
}

impl Tasks {
    async fn begin(t: &T, a: &mut Window) -> Self {
        let plain = t.w.plain.clone();
        let (writing, _) = h24::new_chat(&mut a.c, &plain).await;
        let (asking, _) = h24::new_chat(&mut a.c, &plain).await;
        let goes_on = gate();
        let piece = |text: &str| support::chunk(&[support::text(text)], None);
        let end = support::chunk(&[], Some("STOP"));
        let reply = Reply::sse(&[piece("one"), piece("two"), end])
            .with_step(1, support::Step::Gate(Arc::clone(&goes_on)))
            .with_step(3, support::Step::Gate(gate()));
        t.d.tt.push(reply);
        let sent = t.d.send(&mut a.c, &writing, "go").await;
        assert!(sent["result"].is_object(), "chat.send: {sent}");
        let _ = h24::until(&mut a.c, &writing, "textDelta").await;

        let input = json!({ "server": "Tickets", "tool": "read_issue", "input": { "number": 1 } });
        t.d.tt.push_all([h24::one("call_tool", &input), say("ok")]);
        let card = h24::send_to_prompt(&t.d, &mut a.c, &asking, "permissionAsked").await;
        Self {
            writing,
            goes_on,
            asking,
            card,
        }
    }

    /// Everything a user may do meanwhile, all in window A.
    async fn go_on(&self, t: &T, a: &mut Window, tickets: &Fs) {
        self.goes_on.add_permits(1);
        let wrote = soon("the text", h24::until(&mut a.c, &self.writing, "textDelta")).await;
        assert_eq!(wrote.last().expect("a piece")["text"], "two");

        let answering = h24::answer(&mut a.c, &self.asking, &self.card, "allowOnce");
        let taken = soon("the card", answering).await;
        assert!(taken["result"].is_object(), "{taken}");
        let events = soon("the step", t.d.collect(&mut a.c, &self.asking)).await;
        let (_, last) = events.last().expect("an end");
        assert_ne!(last["state"], "stopped", "{last}");
        assert_eq!(tickets.sent(), 1, "the step ran once");

        let spans = json!([{ "text": "more", "origin": "typed" }]);
        let message = json!({ "chatId": self.writing, "spans": spans });
        let _ = soon("the message", a.done("chat.queue", message)).await;
        let chat = json!({ "chatId": self.writing });
        let _ = soon("Stop", a.done("chat.cancel", chat)).await;
        let events = soon("the end", t.d.collect(&mut a.c, &self.writing)).await;
        let (_, last) = events.last().expect("an end");
        assert_eq!(last["state"], "stopped", "{last}");
    }
}

/// T-MCP2-66: while a service holds its list back, the window that refreshes it goes on with everything else.
async fn while_it_hangs(label: &str, is_new: bool) {
    let (t, mut a, mut b) = T::new(label).await;
    let (fs, tickets) = (Fs::new(), Fs::new());
    let server = service("Tickets", &tickets.url(), None);
    let other = a.add(&t.pa, &server).await;
    both_told(&mut a, &mut b, &other, "the other service").await;
    let github = service("GitHub", &fs.url(), Some(KEY));
    let mut id = String::new();
    if !is_new {
        fs.tools(tools(1));
        id = a.add(&t.pa, &github).await;
        both_told(&mut a, &mut b, &id, "after the add").await;
    }
    let tasks = Tasks::begin(&t, &mut a).await;

    let flag = hold(&fs);
    if is_new {
        id = soon("Save", a.add(&t.pa, &github)).await;
    }
    let times = if is_new { 1 } else { 2 };
    begin(&mut a, &t.pa, (&fs, &id), times).await;
    let before = soon("the list", connection(&mut a, &t.pa, &id)).await;
    if is_new {
        assert_eq!(before, Value::Null);
    } else {
        assert_tools(&before, 1, "before");
    }
    tasks.go_on(&t, &mut a, &tickets).await;
    assert!(has_only_notes(&a), "the refresh was answered too early");
    flag.set();
    let fresh = late(&mut a).await;
    assert_tools(&fresh["result"]["connection"], 3, "after");
    both_told(&mut a, &mut b, &id, "after the refresh").await;
    assert!(has_only_notes(&a), "a second answer");
}

/// T-MCP2-66: a service that was just saved, and that the page refreshes at once.
#[tokio::test]
async fn t66_a_new_service_hangs() {
    while_it_hangs("mcp2-t66", true).await;
}

/// T-MCP2-66: a service with an older list.
#[tokio::test]
async fn t66_a_known_service_hangs() {
    while_it_hangs("mcp2-t66b", false).await;
}

/// T-MCP2-67 a and d: two refreshes of one window run side by side, each with its own answer, and a daemon that quits doesn't wait for one.
#[tokio::test]
async fn t67_two_services_and_quit() {
    let (t, mut a, mut b) = T::new("mcp2-t67").await;
    let all = added(&t, (&mut a, &mut b), 2, 1).await;
    let [(one, one_id), (two, two_id)] = all.as_slice() else {
        panic!("two services");
    };
    let (first, second) = (hold(one), hold(two));
    begin(&mut a, &t.pa, (one, one_id), 2).await;
    begin(&mut a, &t.pa, (two, two_id), 2).await;
    second.set();
    let early = late(&mut a).await;
    assert_tools(&early["result"]["connection"], 3, "the second service");
    assert_tools(&connection(&mut b, &t.pa, one_id).await, 1, "still held");
    first.set();
    let last = late(&mut a).await;
    assert_tools(&last["result"]["connection"], 3, "the first service");
    let number = |answer: &Value| answer["id"].as_i64().expect("a number");
    assert!(
        number(&early) > number(&last),
        "each has its own number: {early} {last}"
    );

    let _held = hold(one);
    begin(&mut a, &t.pa, (one, one_id), 3).await;
    let T { w, d, .. } = t;
    let _ = soon("the daemon's end", d.daemon.stop())
        .await
        .expect("stop");
    drop((w, d.home));
}

/// T-MCP2-67 b and c: a reading goes on when the window that asked is gone, and serves who asks next or nobody.
#[tokio::test]
async fn t67_a_window_that_closes() {
    let (t, mut a, mut b) = T::new("mcp2-t67b").await;
    let mut other = Window::open(&t.d).await;
    let all = added(&t, (&mut a, &mut b), 3, 1).await;
    let mut readings = Vec::new();
    for ((fs, id), row) in all
        .iter()
        .zip(["both ask", "one asks later", "nobody asks"])
    {
        let flag = hold(fs);
        let mut closing = Window::open(&t.d).await;
        begin(&mut closing, &t.pa, (fs, id), 2).await;
        if row != "both ask" {
            closing.c.close();
            rounds(&mut other, &t.pa).await;
        }
        if row == "nobody asks" {
            flag.set();
        } else {
            let releasing = async {
                rounds(&mut other, &t.pa).await;
                closing.c.close();
                rounds(&mut other, &t.pa).await;
                flag.set();
            };
            let (fresh, ()) = tokio::join!(refresh(&mut b, &t.pa, id), releasing);
            assert_tools(&fresh["result"]["connection"], 3, row);
        }
        assert!(told(&mut b, id, GUARD).await, "{row}: window B is told");
        assert_tools(&connection(&mut b, &t.pa, id).await, 3, row);
        let mut new = Window::open(&t.d).await;
        let _ = new.list(&t.pa).await;
        assert!(has_only_notes(&new), "{row}: an answer meant for another");
        readings.push((row, fs.count("tools/list")));
    }
    let want = [("both ask", 2), ("one asks later", 2), ("nobody asks", 2)];
    assert_eq!(readings, want, "the first reading and one more");
}

/// What the user does to an entry during its refresh.
#[derive(Debug, Clone, Copy)]
enum Change {
    Address,
    Name,
    Off,
    Delete,
}

async fn make(window: &mut Window, project: &str, id: &str, change: Change, new: &Fs) {
    match change {
        Change::Address => {
            let server = service(&format!("New {id}"), &new.url(), Some(KEY2));
            edit(window, project, id, &server).await;
        }
        Change::Name => {
            let view = window.view(project, id).await;
            let address = view["setup"]["address"].as_str().expect("an address");
            let mut server = service(&format!("New {id}"), address, None);
            server["setup"]["key"] = json!({ "keep": view["setup"]["key"]["valueId"] });
            edit(window, project, id, &server).await;
        }
        Change::Off => set_on(window, id, false).await,
        Change::Delete => {
            let server = json!({ "serverId": id });
            let _ = window.done("toolServers.remove", server).await;
        }
    }
}

/// Window A refreshes the service, which is held, and A or B changes its entry.
async fn change_it(
    t: &T,
    (a, b): (&mut Window, &mut Window),
    (fs, id): (&Fs, &str),
    (change, from_a): (Change, bool),
) {
    let row = format!("{change:?}, from window {}", if from_a { "A" } else { "B" });
    let (new, flag) = (Fs::new(), hold(fs));
    new.tools(tools(1));
    begin(a, &t.pa, (fs, id), 2).await;
    let sent = fs.seen().len();
    let who = if from_a { &mut *a } else { &mut *b };
    soon(&row, make(who, &t.pa, id, change, &new)).await;
    if matches!(change, Change::Name) {
        flag.set();
    }
    let answer = late(a).await;
    flag.set();
    rounds(b, &t.pa).await;
    match change {
        Change::Address => {
            assert_tools(&answer["result"]["connection"], 1, &row);
            // svapna's own reading after the edit joins this one unless it is over by then.
            let readings = new.count("tools/list");
            assert!((1..=2).contains(&readings), "{row}: {readings} readings");
            let has_key = new.seen().iter().any(|s| s.head.contains(KEY));
            assert!(!has_key, "{row}: the old key at the new address");
            let view = b.view(&t.pa, id).await;
            assert_eq!(view["setup"]["address"], new.url(), "{row}");
            assert_tools(&view["connection"], 1, &row);
        }
        Change::Name => {
            assert_tools(&answer["result"]["connection"], 3, &row);
            let view = b.view(&t.pa, id).await;
            assert_eq!(view["name"], format!("New {id}"), "{row}");
            assert_tools(&view["connection"], 3, &row);
        }
        Change::Off => {
            refused(&answer, "unknownServer", &row);
            assert_eq!(fs.seen().len(), sent, "{row}");
            let view = b.view(&t.pa, id).await;
            assert_eq!(view["on"], false, "{row}");
            assert!(view["connection"]["failure"].is_null(), "{row}: {view}");
        }
        Change::Delete => {
            refused(&answer, "unknownServer", &row);
            assert_eq!(fs.seen().len(), sent, "{row}");
            let list = b.list(&t.pa).await.to_string();
            assert!(!list.contains(id), "{row}: {list}");
            let file = t.d.home().join("tool-lists").join(format!("{id}.json"));
            assert!(!file.exists(), "{row}: its list is still there");
        }
    }
    let _ = a.list(&t.pa).await;
    assert!(has_only_notes(a), "{row}: a second answer");
}

/// Each change once from window A, which waits for the refresh, and once from B.
async fn change_each(label: &str, changes: [Change; 2]) {
    let (t, mut a, mut b) = T::new(label).await;
    let all = added(&t, (&mut a, &mut b), 4, 3).await;
    let rows = changes.iter().flat_map(|c| [(*c, true), (*c, false)]);
    for ((fs, id), row) in all.iter().zip(rows) {
        change_it(&t, (&mut a, &mut b), (fs, id), row).await;
    }
}

/// T-MCP2-68 a and b: a refresh goes over to the changed entry without waiting for the old one's answer.
#[tokio::test]
async fn t68_an_entry_that_changes() {
    change_each("mcp2-t68", [Change::Address, Change::Name]).await;
}

/// T-MCP2-68 c and d: a refresh of an entry that is turned off or deleted meanwhile is refused at once.
#[tokio::test]
async fn t68_an_entry_that_goes() {
    change_each("mcp2-t68b", [Change::Off, Change::Delete]).await;
}
