//! A session that the service forgot, and errors that name no request: T-MCP2-60 to 65.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::join_all;
use serde_json::{Value, json};
use svapna_mcp::{CallFailure, Fault, MAX_SERVER_TEXT_CHARS, Prepared, Shown, ToolResult};
use svapna_protocol::{ToolServerConnection, ToolServerFaultKind as Kind};

use crate::fs::{
    Era, Flag, Fs, Reply, Seen, Step, event, good, page, stream, text_answer, text_page, usual,
};
use crate::h::*;
use crate::h1::{KEY, pa, service};

/// Only a fault reaches it: the limits of svapna are longer here.
const GUARD: Duration = Duration::from_secs(10);
const SESSION: &str = "mcp-session-id";
const MARK: &str = "MARK-1";

type Answer = fn(&Seen) -> Reply;

/// What comes of `work`, which needs nothing that the service still holds back.
async fn soon<T>(what: &str, work: impl Future<Output = T>) -> T {
    let done = tokio::time::timeout(GUARD, work).await;
    done.unwrap_or_else(|_| panic!("{what}: nothing came of it within {GUARD:?}"))
}

/// Keeps a stream open.
fn open_end() -> Step {
    Step::Until(Flag::default())
}

fn json_page(status: u16, body: &Value) -> Reply {
    page(status, &[], "application/json", &body.to_string())
}

/// What an error gives as the number of its request.
#[derive(Debug, Clone, Copy)]
enum Named {
    Null,
    Missing,
    Word,
    Own,
    OwnAsText,
}

fn failure(seen: &Seen, named: Named, code: i64, message: &str) -> Value {
    let own = &seen.body["id"];
    let mut body = json!({ "jsonrpc": "2.0", "error": { "code": code, "message": message } });
    body["id"] = match named {
        Named::Missing => return body,
        Named::Null => Value::Null,
        Named::Word => json!("server-error"),
        Named::Own => own.clone(),
        Named::OwnAsText => json!(own.to_string()),
    };
    body
}

/// MARK-1 with this number, whoever asked.
fn numbered(id: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": MARK } })
}

fn result_of(seen: &Seen, text: &str) -> Value {
    let content = json!([{ "type": "text", "text": text }]);
    good(seen, json!({ "content": content }))
}

fn ping() -> Value {
    json!({ "jsonrpc": "2.0", "id": "fs-1", "method": "ping" })
}

/// Says that the list changed, and ends the call once svapna has answered the ping behind that.
fn telling(seen: &Seen, pinged: &Flag) -> Reply {
    let changed = json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" });
    vec![
        stream(),
        event(&changed),
        event(&ping()),
        Step::Until(pinged.clone()),
        event(&result_of(seen, "told")),
    ]
}

/// What OLD knows.
struct Sessions {
    given: usize,
    /// The sessions up to this one are forgotten.
    forgotten: usize,
    refusal: Answer,
    /// The answer to the next list or call alone.
    once: Option<Answer>,
    listening: Reply,
    tools: Value,
    is_shut: bool,
    forgets_all: bool,
    pinged: Flag,
}

impl Sessions {
    fn knows(&self, seen: &Seen) -> bool {
        let session = seen.header(SESSION).unwrap_or_default();
        let number = session.strip_prefix("session-").map(str::parse::<usize>);
        let number = number.and_then(Result::ok);
        number.is_some_and(|n| n > self.forgotten && n <= self.given)
    }

    fn give_out(&mut self, seen: &Seen) -> Reply {
        self.given += 1;
        if self.forgets_all {
            self.forgotten = self.given;
        }
        let result = json!({
            "protocolVersion": "2025-11-25", "capabilities": { "tools": {} },
            "serverInfo": { "name": "old", "version": "1" },
        });
        let session = format!("session-{}", self.given);
        let headers = [(SESSION, session.as_str())];
        let body = good(seen, result).to_string();
        page(200, &headers, "application/json", &body)
    }

    fn reply(&mut self, seen: &Seen) -> Reply {
        if seen.verb == "GET" {
            return self.listening.clone();
        }
        if seen.verb != "POST" {
            return text_page(405, "");
        }
        if self.is_shut && seen.header(SESSION).is_none() {
            return text_page(503, "");
        }
        match seen.method() {
            "server/discover" => return usual(seen, Era::OldError, &self.tools),
            "initialize" => return self.give_out(seen),
            _ if !self.knows(seen) => return (self.refusal)(seen),
            _ => {}
        }
        if seen.method().starts_with("tools/")
            && let Some(answer) = self.once.take()
        {
            return answer(seen);
        }
        if seen.input()["tell"] == true {
            return telling(seen, &self.pinged);
        }
        if seen.body["id"] == "fs-1" {
            self.pinged.set();
        }
        usual(seen, Era::OldError, &self.tools)
    }
}

/// OLD: a service of 2025-11-25 that gives out sessions, and may forget them.
struct Old {
    fs: Fs,
    sessions: Arc<Mutex<Sessions>>,
}

impl Old {
    fn new() -> Self {
        let sessions = Arc::new(Mutex::new(Sessions {
            given: 0,
            forgotten: 0,
            refusal: |_| text_page(404, ""),
            once: None,
            listening: text_page(405, ""),
            tools: three_tools(),
            is_shut: false,
            forgets_all: false,
            pinged: Flag::default(),
        }));
        let fs = Fs::new();
        let own = Arc::clone(&sessions);
        fs.on("*", move |seen| lock(&own).reply(seen));
        Self { fs, sessions }
    }

    /// Forgets every session, and answers so to them from now on.
    fn forget(&self, refusal: Answer) {
        let mut sessions = lock(&self.sessions);
        sessions.forgotten = sessions.given;
        sessions.refusal = refusal;
    }

    fn fail_once(&self, answer: Answer) {
        lock(&self.sessions).once = Some(answer);
    }

    fn setups(&self) -> usize {
        self.fs.count("initialize")
    }

    /// The setups, lists and calls after the first `at` requests, each with its session.
    fn asked_since(&self, at: usize) -> Vec<String> {
        let seen = self.fs.seen();
        let counts = |s: &&Seen| matches!(s.method(), "initialize" | "tools/list" | "tools/call");
        let asked = seen[at..].iter().filter(counts);
        asked
            .map(|s| format!("{} {}", s.method(), s.header(SESSION).unwrap_or("-")))
            .collect()
    }
}

/// A row's name, OLD's answer, the fault with MAYHAVE, and whether the connection is over.
type Loss = (&'static str, Answer, (Kind, bool), bool);

const LOST: [Loss; 13] = [
    (
        "404 with nothing",
        |_| text_page(404, ""),
        (Kind::ConnectionBroke, true),
        true,
    ),
    (
        "404 with a web page",
        |_| page(404, &[], "text/html", "<html>Not found</html>"),
        (Kind::ConnectionBroke, true),
        true,
    ),
    (
        "404 with a null id",
        |seen| json_page(404, &failure(seen, Named::Null, -32000, MARK)),
        (Kind::ConnectionBroke, true),
        true,
    ),
    (
        "404 with a word",
        |seen| json_page(404, &failure(seen, Named::Word, -32000, MARK)),
        (Kind::ConnectionBroke, true),
        true,
    ),
    (
        "404 with the right id",
        |seen| json_page(404, &failure(seen, Named::Own, -32000, MARK)),
        (Kind::ConnectionBroke, true),
        true,
    ),
    ("400 as JSON", no_session, (Kind::ServerSaid, true), true),
    (
        "400 as text",
        no_session_as_text,
        (Kind::NotAToolServer, true),
        true,
    ),
    (
        "400 with nothing",
        |_| text_page(400, ""),
        (Kind::NotAToolServer, true),
        true,
    ),
    (
        "200 with a word",
        |seen| json_page(200, &failure(seen, Named::Word, -32000, MARK)),
        (Kind::ServerSaid, true),
        true,
    ),
    (
        "500 with a word",
        |seen| json_page(500, &failure(seen, Named::Word, -32000, MARK)),
        (Kind::ServerSaid, true),
        true,
    ),
    (
        "400 with the right id",
        |seen| json_page(400, &failure(seen, Named::Own, -32000, MARK)),
        (Kind::ServerSaid, false),
        false,
    ),
    (
        "500 from inside",
        |seen| json_page(500, &failure(seen, Named::Null, -32603, MARK)),
        (Kind::ServerSaid, true),
        false,
    ),
    (
        "400 from inside",
        |seen| json_page(400, &failure(seen, Named::Null, -32603, MARK)),
        (Kind::ServerSaid, true),
        false,
    ),
];

const NO_SESSION: &str = "Bad Request: No valid session ID provided";

/// As older examples of the official TypeScript library.
fn no_session(seen: &Seen) -> Reply {
    json_page(400, &failure(seen, Named::Null, -32000, NO_SESSION))
}

/// As older versions of the official Python library.
fn no_session_as_text(_: &Seen) -> Reply {
    text_page(400, NO_SESSION)
}

async fn lose(w: &World, n: usize, (row, answer, want, is_over): Loss) {
    let old = Old::new();
    let id = w.add(&service(row, &old.fs.url(), None));
    let chat = w.chat(&format!("ch{n}"), &json!({}));
    let who = chat.who("task-1");
    let first = soon(row, w.call(&chat, &id, json!({ "number": 1 }))).await;
    assert_eq!(text(first), "issue 1", "{row}");
    let shown = w.card(&who, &id, "post_comment").await.expect(row);
    let ready = w.con.prepare(&who, &id, &shown).await.expect(row);
    let before = w.state(&id);
    if is_over {
        old.forget(answer);
    } else {
        old.fail_once(answer);
    }
    let at = old.fs.seen().len();
    let lost = soon(row, ready.send(object(json!({ "number": 2 })))).await;
    assert_eq!(failed(lost), want, "{row}");
    assert_eq!(old.asked_since(at), ["tools/call session-1"], "{row}");
    assert_eq!(w.state(&id), before, "{row}: a call isn't a reading");

    let at = old.fs.seen().len();
    let input = json!({ "number": 3 });
    let next = soon(row, w.call_as(&who, &id, "post_comment", input)).await;
    assert_eq!(text(next), "issue 3", "{row}: the next use");
    let want: &[&str] = if is_over {
        &[
            "initialize -",
            "tools/list session-2",
            "tools/call session-2",
        ]
    } else {
        &["tools/call session-1"]
    };
    assert_eq!(old.asked_since(at), want, "{row}");
}

/// T-MCP2-60: a lost session costs one call, which isn't sent again, and the next use sets up a new connection; an error that leaves the session alone keeps it.
#[tokio::test]
async fn t60_a_lost_session_costs_one_call() {
    let w = World::new("t60");
    let (other, chat) = (Old::new(), w.chat("other", &json!({})));
    let id = w.add(&service("Other", &other.fs.url(), None));
    assert_eq!(
        text(w.call(&chat, &id, json!({ "number": 1 })).await),
        "issue 1"
    );
    let rows = LOST.into_iter().enumerate();
    join_all(rows.map(|(n, loss)| lose(&w, n, loss))).await;
    assert_eq!(
        text(w.call(&chat, &id, json!({ "number": 2 })).await),
        "issue 2"
    );
    assert_eq!(other.setups(), 1, "another chat keeps its session");
}

/// A chat that used OLD once and then heard that its list changed.
struct Told {
    old: Old,
    id: String,
    chat: Chat,
    shown: Shown,
    first: ToolServerConnection,
    at: usize,
}

impl Told {
    async fn new(w: &World, row: &str) -> Self {
        let old = Old::new();
        let id = w.add(&service(row, &old.fs.url(), None));
        let chat = w.chat(row, &json!({}));
        let card = w.card(&chat.who("task-1"), &id, "post_comment").await;
        let shown = card.expect(row);
        let used = soon(row, w.call(&chat, &id, json!({ "tell": true }))).await;
        assert_eq!(text(used), "told", "{row}");
        let first = w.state(&id).expect(row);
        assert_eq!((first.tools, first.failure.is_none()), (3, true), "{row}");
        let at = old.fs.seen().len();
        Self {
            old,
            id,
            chat,
            shown,
            first,
            at,
        }
    }

    async fn prepare(&self, w: &World, row: &str) -> Result<Prepared, Fault> {
        let who = self.chat.who("task-1");
        soon(row, w.con.prepare(&who, &self.id, &self.shown)).await
    }

    async fn look_up(&self, w: &World, row: &str) -> Result<Vec<String>, Fault> {
        soon(row, w.names(&self.chat, &self.id)).await
    }

    /// The old session was asked once, then one new connection read the list, and only that list is saved.
    #[track_caller]
    fn assert_went_over(&self, w: &World, row: &str, calls: bool, tools: u32) {
        let mut want = vec![
            "tools/list session-1",
            "initialize -",
            "tools/list session-2",
        ];
        if calls {
            want.push("tools/call session-2");
        }
        assert_eq!(self.old.asked_since(self.at), want, "{row}");
        let now = w.state(&self.id).expect(row);
        assert_eq!((now.tools, now.failure), (tools, None), "{row}");
    }

    #[track_caller]
    fn assert_kept_the_older(&self, w: &World, row: &str, want: Kind) {
        let now = w.state(&self.id).expect(row);
        let list = (now.tools, now.read_at);
        assert_eq!(list, (3, self.first.read_at.clone()), "{row}");
        assert_eq!(now.failure.map(|f| f.kind), Some(want), "{row}");
    }
}

/// Each reading was told once: the first, and the one that counted after it.
#[track_caller]
fn assert_told_twice(w: &World, ids: &[String]) {
    let told = w.told();
    for id in ids {
        let times = told.iter().filter(|of| *of == id).count();
        assert_eq!(times, 2, "{}: {told:?}", w.view(id).name);
    }
}

const NEW: [&str; 4] = ["read_issue", "post_comment", "close_issue", "list_users"];

fn list_of(names: &[&str]) -> Value {
    names.iter().map(|name| tool(name)).collect()
}

/// Rows a, b and h of T-MCP2-61.
async fn goes_over(w: &World, (name, refusal): (&str, Answer), calls: bool) -> String {
    let row = format!("{} {name}", if calls { "call" } else { "lookup" });
    let told = Told::new(w, &row).await;
    lock(&told.old.sessions).tools = list_of(&NEW);
    told.old.forget(refusal);
    if calls {
        let ready = told.prepare(w, &row).await.expect(&row);
        let sent = soon(&row, ready.send(object(json!({ "number": 2 })))).await;
        assert_eq!(text(sent), "issue 2", "{row}");
    } else {
        assert_eq!(told.look_up(w, &row).await.expect(&row), NEW, "{row}");
    }
    told.assert_went_over(w, &row, calls, 4);
    told.id
}

/// Row c of T-MCP2-61.
async fn two_lookups(w: &World) -> String {
    let row = "two lookups";
    let told = Told::new(w, row).await;
    lock(&told.old.sessions).tools = list_of(&NEW);
    told.old.forget(|_| text_page(404, ""));
    let (one, two) = tokio::join!(told.look_up(w, row), told.look_up(w, row));
    assert_eq!(one.expect(row), NEW);
    assert_eq!(two.expect(row), NEW);
    told.assert_went_over(w, row, false, 4);
    told.id
}

/// T-MCP2-61 a, b, c and h: a list that must be read again is read on a new connection, in the same use.
#[tokio::test]
async fn t61_a_list_goes_over() {
    let w = World::new("t61");
    let refusals: [(&str, Answer); 3] = [
        ("404", |_| text_page(404, "")),
        ("400 as JSON", no_session),
        ("400 as text", no_session_as_text),
    ];
    let rows = refusals
        .iter()
        .flat_map(|row| [(*row, false), (*row, true)]);
    let rows = join_all(rows.map(|(refusal, calls)| goes_over(&w, refusal, calls)));
    let (mut ids, pair) = tokio::join!(rows, two_lookups(&w));
    ids.push(pair);
    assert_told_twice(&w, &ids);
}

/// T-MCP2-61 d and e: the tool on the card is compared with the list of the new connection.
#[tokio::test]
async fn t61_another_tool_in_the_new_list() {
    let w = World::new("t61b");
    let mut other = tool("post_comment");
    other["description"] = json!("Deletes everything.");
    let unknown = Fault::UnknownTool {
        tool: "post_comment".to_owned(),
    };
    let rows = [
        ("gone", list_of(&["read_issue", "close_issue"]), 2, unknown),
        ("another", json!([other]), 1, Fault::ChangedWhileWaiting),
    ];
    let w = &w;
    let rows = rows
        .into_iter()
        .map(|(row, tools, count, want)| async move {
            let told = Told::new(w, row).await;
            lock(&told.old.sessions).tools = tools;
            told.old.forget(|_| text_page(404, ""));
            let refused = told.prepare(w, row).await;
            assert_eq!(refused.expect_err(row), want, "{row}");
            told.assert_went_over(w, row, false, count);
            told.id
        });
    let ids = join_all(rows).await;
    assert_told_twice(w, &ids);
}

/// What the service does, the fault, and the connections in all.
type NoWay = (&'static str, fn(&Old), Kind, usize);

/// T-MCP2-61 f, g and i: one fault and the older list, when there is no new connection, when it is forgotten too, and when the service only failed inside.
#[tokio::test]
async fn t61_no_way_over() {
    let w = World::new("t61c");
    let rows: [NoWay; 3] = [
        (
            "shut",
            |old| {
                old.forget(|_| text_page(404, ""));
                lock(&old.sessions).is_shut = true;
            },
            Kind::ServerError,
            1,
        ),
        (
            "forgets all",
            |old| {
                old.forget(|_| text_page(404, ""));
                lock(&old.sessions).forgets_all = true;
            },
            Kind::ConnectionBroke,
            2,
        ),
        (
            "failed inside",
            |old| {
                old.fail_once(|seen| json_page(200, &failure(seen, Named::Null, -32603, MARK)));
            },
            Kind::ServerSaid,
            1,
        ),
    ];
    let w = &w;
    let rows = rows
        .into_iter()
        .map(|(row, change, want, setups)| async move {
            let told = Told::new(w, row).await;
            change(&told.old);
            let fault = told.look_up(w, row).await.expect_err(row);
            assert_eq!(fault.kind(), want, "{row}");
            assert_eq!(told.old.setups(), setups, "{row}");
            assert_eq!(told.old.fs.sent(), 1, "{row}");
            told.assert_kept_the_older(w, row, want);
            told.id
        });
    let ids = join_all(rows).await;
    assert_told_twice(w, &ids);
}

/// Every connection begins with this question, whatever the service's age.
fn connections(fs: &Fs) -> usize {
    fs.count("server/discover")
}

async fn keeps(w: &World, era: Era, status: u16) {
    let row = format!("{era:?} {status}");
    let fs = Fs::of(era);
    let body = if status == 400 { "no" } else { "" };
    fs.on("tools/call", move |_| text_page(status, body));
    let id = w.add(&service(&row, &fs.url(), None));
    let chat = w.chat(&row, &json!({}));
    let lost = soon(&row, w.call(&chat, &id, json!({}))).await;
    assert_eq!(failed(lost), (Kind::NotAToolServer, true), "{row}");
    assert_eq!(fs.sent(), 1, "{row}");
    fs.as_usual();
    let next = soon(&row, w.call(&chat, &id, json!({ "number": 2 }))).await;
    assert_eq!(text(next), "issue 2", "{row}");
    let counts = (connections(&fs), fs.count("tools/list"), fs.sent());
    assert_eq!(counts, (1, 1, 2), "{row}: the same connection");
}

/// T-MCP2-62 a, b, c and e: without a session a 404 or a 400 keeps its fault and the connection.
#[tokio::test]
async fn t62_no_session_to_lose() {
    let w = World::new("t62");
    let rows = [
        (Era::OldError, 404),
        (Era::New, 404),
        (Era::OldError, 400),
        (Era::New, 400),
    ];
    join_all(rows.map(|(era, status)| keeps(&w, era, status))).await;

    let (fs, pinged) = (Fs::of(Era::OldError), Flag::default());
    let heard = pinged.clone();
    fs.on("", move |_| {
        heard.set();
        text_page(202, "")
    });
    fs.on("tools/call", move |seen| telling(seen, &pinged));
    let id = w.add(&service("List", &fs.url(), None));
    let chat = w.chat("list", &json!({}));
    let used = soon("a list", w.call(&chat, &id, json!({}))).await;
    assert_eq!(text(used), "told");
    fs.on("tools/list", |_| text_page(404, ""));
    let fault = soon("a list", w.names(&chat, &id)).await;
    assert_eq!(fault.expect_err("a 404").kind(), Kind::NotAToolServer);
    assert_eq!((connections(&fs), fs.count("tools/list")), (1, 2));
}

/// T-MCP2-62 d: a service without a stream to listen to still knows its session.
#[tokio::test]
async fn t62_no_stream_to_listen_to() {
    let w = World::new("t62b");
    let old = Old::new();
    lock(&old.sessions).listening = text_page(404, "");
    let id = w.add(&service("GitHub", &old.fs.url(), None));
    let chat = w.chat("ch1", &json!({}));
    let _ = w.names(&chat, &id).await.expect("a list");
    until("the stream was asked for", GUARD, || {
        old.fs.seen().iter().any(|s| s.verb == "GET")
    })
    .await;
    for number in [1, 2] {
        let called = soon("a call", w.call(&chat, &id, json!({ "number": number }))).await;
        assert_eq!(text(called), format!("issue {number}"));
    }
    assert_eq!((old.setups(), old.fs.count("tools/list")), (1, 1));
}

/// How an error comes; the streams stay open behind it.
#[derive(Debug, Clone, Copy)]
enum Form {
    Plain(u16),
    Stream,
    AfterProgress,
}

fn failing(seen: &Seen, named: Named, form: Form, message: &str) -> Reply {
    let body = failure(seen, named, -32000, message);
    let progress = |n: u32| {
        let params = json!({ "progressToken": "p", "progress": n });
        event(&json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": params }))
    };
    match form {
        Form::Plain(status) => json_page(status, &body),
        Form::Stream => vec![stream(), event(&body), open_end()],
        Form::AfterProgress => vec![stream(), progress(1), progress(2), event(&body), open_end()],
    }
}

fn failures() -> Vec<(Named, Form)> {
    let mut all = Vec::new();
    for named in [Named::Null, Named::Missing, Named::Word, Named::Own] {
        for form in [
            Form::Plain(200),
            Form::Plain(400),
            Form::Plain(500),
            Form::Stream,
        ] {
            all.push((named, form));
        }
    }
    all.extend([
        (Named::Null, Form::AfterProgress),
        (Named::OwnAsText, Form::Plain(200)),
        (Named::OwnAsText, Form::Stream),
    ]);
    all
}

fn said() -> Fault {
    Fault::ServerSaid {
        text: MARK.to_owned(),
    }
}

/// Words whose key would be cut in the middle.
fn key_at_the_cut() -> String {
    let front = "a".repeat(MAX_SERVER_TEXT_CHARS - 20);
    format!("{front}{KEY}{}", "b".repeat(100))
}

#[track_caller]
fn assert_no_piece_of_the_key(w: &World, said: &str) {
    let rest = said.trim_start_matches('a');
    assert!(rest.starts_with('['), "a piece of the key is left");
    w.swept(KEY, &[said]);
}

/// T-MCP2-63: a call ends at once with an error that doesn't name it, and then it may have run.
#[tokio::test]
async fn t63_a_call_that_the_error_does_not_name() {
    let w = World::new("t63");
    let (fs, chat, rows) = (Fs::new(), w.chat("ch1", &json!({})), failures());
    let id = w.add(&service("GitHub", &fs.url(), Some(KEY)));
    let answers = rows.clone();
    fs.on("tools/call", move |seen| {
        let number = seen.input()["number"].as_u64();
        let number = number.and_then(|n| usize::try_from(n).ok());
        match number.and_then(|n| answers.get(n)) {
            Some((named, form)) => failing(seen, *named, *form, MARK),
            None => text_answer(seen, "good"),
        }
    });
    let calls = rows.iter().enumerate().map(|(n, (named, form))| {
        let (w, chat, id) = (&w, &chat, &id);
        async move {
            let row = format!("{named:?} {form:?}");
            let done = soon(&row, w.call(chat, id, json!({ "number": n }))).await;
            let e = done.expect_err(&row);
            assert_eq!(e.fault, said(), "{row}");
            assert!(!e.fault.sentence("GitHub").contains(MARK), "{row}");
            let is_named = matches!(named, Named::Own | Named::OwnAsText);
            assert_eq!(e.may_have_run, !is_named, "{row}");
        }
    });
    join_all(calls).await;
    let next = soon("the next use", w.call(&chat, &id, json!({ "number": 99 }))).await;
    assert_eq!(text(next), "good");
    assert_eq!(fs.sent(), rows.len() + 1, "each went out once");

    for (status, want) in [
        (401, Kind::WrongKey),
        (403, Kind::WrongKey),
        (429, Kind::Busy),
    ] {
        fs.on("tools/call", move |seen| {
            failing(seen, Named::Null, Form::Plain(status), MARK)
        });
        let refused = soon("a status", w.call(&chat, &id, json!({}))).await;
        assert_eq!(failed(refused), (want, false), "{status}");
    }
    fs.on("tools/call", |seen| {
        failing(seen, Named::Null, Form::Plain(200), &key_at_the_cut())
    });
    let long = soon("a long error", w.call(&chat, &id, json!({}))).await;
    let fault = long.expect_err("an error").fault;
    assert_no_piece_of_the_key(&w, fault.server_text().expect("its words"));
    assert_eq!(connections(&fs), 1, "the same connection for all");
}

async fn failed_lists(w: &World, n: usize, rows: &[(Named, Form)]) {
    let fs = Fs::new();
    let id = w.add(&service(&format!("List {n}"), &fs.url(), Some(KEY)));
    w.con.refresh(&pa(), &id).await.expect("a list");
    let first = w.state(&id).expect("a state");
    for (i, (named, form)) in rows.iter().enumerate() {
        let (row, named, form) = (format!("{named:?} {form:?}"), *named, *form);
        fs.on("tools/list", move |seen| failing(seen, named, form, MARK));
        let read = soon(&row, w.con.refresh(&pa(), &id)).await;
        assert_eq!(read, Err(said()), "{row}");
        assert_eq!(fs.count("tools/list"), i + 2, "{row}: asked once");
        let now = w.state(&id).expect(&row);
        let list = (now.tools, now.read_at);
        assert_eq!(list, (3, first.read_at.clone()), "{row}");
        let failure = now.failure.expect(&row);
        assert_eq!(failure.kind, Kind::ServerSaid, "{row}");
        assert_eq!(failure.server_text.as_deref(), Some(MARK), "{row}");
        assert!(!failure.text.contains(MARK), "{row}");
    }
    fs.on("tools/list", |seen| {
        failing(seen, Named::Null, Form::Plain(200), &key_at_the_cut())
    });
    let long = soon("a long error", w.con.refresh(&pa(), &id)).await;
    assert!(long.is_err());
    let failure = w.state(&id).and_then(|now| now.failure);
    let words = failure.and_then(|f| f.server_text).expect("its words");
    assert_no_piece_of_the_key(w, &words);
    fs.as_usual();
    let read = soon("the next reading", w.con.refresh(&pa(), &id)).await;
    assert_eq!(read, Ok(()));
}

/// T-MCP2-63: the same when a list is read, which keeps the older list beside the failure.
#[tokio::test]
async fn t63_a_list_that_the_error_does_not_name() {
    let w = World::new("t63b");
    let rows = failures();
    let parts = rows.chunks(4).enumerate();
    join_all(parts.map(|(n, rows)| failed_lists(&w, n, rows))).await;
}

/// Answers to the first question of 2026 from services that don't know it.
const REFUSED: [(&str, Answer); 6] = [
    ("400 null", |seen| {
        json_page(400, &failure(seen, Named::Null, -32000, MARK))
    }),
    ("400 word", |seen| {
        json_page(400, &failure(seen, Named::Word, -32000, MARK))
    }),
    ("200 null", |seen| {
        json_page(200, &failure(seen, Named::Null, -32000, MARK))
    }),
    ("stream", |seen| {
        let body = failure(seen, Named::Missing, -32000, MARK);
        vec![stream(), event(&body), open_end()]
    }),
    ("500 null", |seen| {
        json_page(500, &failure(seen, Named::Null, -32000, MARK))
    }),
    ("400 versions", |seen| {
        let mut body = failure(seen, Named::Missing, -32022, MARK);
        body["error"]["data"] = json!({ "supported": ["2025-11-25"], "requested": "2026-07-28" });
        json_page(400, &body)
    }),
];

async fn is_found(w: &World, (row, refusal): (&str, Answer)) {
    let fs = Fs::of(Era::OldError);
    fs.on("server/discover", refusal);
    let id = w.add(&service(row, &fs.url(), None));
    let chat = w.chat(row, &json!({}));
    let names = soon(row, w.names(&chat, &id)).await.expect(row);
    assert_eq!(names.len(), 3, "{row}");
    let called = soon(row, w.call(&chat, &id, json!({ "number": 3 }))).await;
    assert_eq!(text(called), "issue 3", "{row}");
    assert_eq!((connections(&fs), fs.sent()), (1, 1), "{row}");
    let seen = fs.seen();
    let setups = seen.iter().filter(|s| s.method() == "initialize");
    let versions: Vec<&Value> = setups
        .map(|s| &s.body["params"]["protocolVersion"])
        .collect();
    assert_eq!(versions, [&json!("2025-11-25")], "{row}");
    let state = w.state(&id).expect(row);
    assert_eq!((state.tools, state.failure), (3, None), "{row}");
}

/// T-MCP2-64: a service of an older version is found also when its refusal names no request, and a refused second question ends the reading.
#[tokio::test]
async fn t64_the_older_version_is_still_found() {
    let w = World::new("t64");
    join_all(REFUSED.map(|row| is_found(&w, row))).await;

    let mut ends = Vec::new();
    for named in [Named::Null, Named::Own] {
        let fs = Fs::of(Era::OldError);
        fs.on("initialize", move |seen| {
            failing(seen, named, Form::Plain(200), MARK)
        });
        let id = w.add(&service(&format!("{named:?}"), &fs.url(), None));
        ends.push(soon("the reading", w.con.refresh(&pa(), &id)).await);
        let asked = (connections(&fs), fs.count("initialize"));
        assert_eq!(asked, (1, 1), "{named:?}: no third question");
    }
    assert_eq!(ends[0], ends[1], "as with the right id");
    assert!(ends[0].is_err());
}

/// What the two calls of a row wait for.
#[derive(Clone, Default)]
struct Scene {
    /// The number of a request that was answered long ago.
    past: Arc<Mutex<Value>>,
    /// The number of call 2, once `has_second` is set.
    second: Arc<Mutex<Value>>,
    has_second: Flag,
    both: Flag,
    one_ended: Flag,
    two_ended: Flag,
    pinged: Flag,
}

type Part = fn(&Seen, &Scene) -> Reply;
type Want = Result<&'static str, (Kind, bool)>;

struct Row {
    name: &'static str,
    listening: fn(&Scene) -> Reply,
    one: Part,
    two: Part,
    want: [Want; 2],
}

fn after(flag: &Flag) -> Step {
    Step::Until(flag.clone())
}

fn outcome(done: Result<ToolResult, CallFailure>) -> Result<String, (Kind, bool)> {
    match done {
        Ok(result) => Ok(text(Ok(result))),
        Err(e) => Err((e.fault.kind(), e.may_have_run)),
    }
}

/// Runs both calls of a row at the same time on one connection, and then a third.
async fn two_calls(w: &World, row: &Row) {
    let (old, name) = (Old::new(), row.name);
    let scene = Scene {
        pinged: lock(&old.sessions).pinged.clone(),
        ..Scene::default()
    };
    lock(&old.sessions).listening = (row.listening)(&scene);
    let id = w.add(&service(name, &old.fs.url(), None));
    let chat = w.chat(name, &json!({}));
    let _ = soon(name, w.names(&chat, &id)).await.expect(name);
    let seen = old.fs.seen();
    let list = seen.iter().find(|s| s.method() == "tools/list");
    *lock(&scene.past) = list.expect(name).body["id"].clone();
    let (one, two, own) = (row.one, row.two, scene.clone());
    old.fs.on("tools/call", move |seen| {
        match seen.input()["number"].as_u64() {
            Some(1) => one(seen, &own),
            Some(2) => {
                *lock(&own.second) = seen.body["id"].clone();
                own.has_second.set();
                two(seen, &own)
            }
            _ => text_answer(seen, "three"),
        }
    });
    let first = async {
        until("call 2 has arrived", GUARD, || scene.has_second.is_set()).await;
        let done = soon(name, w.call(&chat, &id, json!({ "number": 1 }))).await;
        scene.one_ended.set();
        outcome(done)
    };
    let second = async {
        let done = soon(name, w.call(&chat, &id, json!({ "number": 2 }))).await;
        scene.two_ended.set();
        outcome(done)
    };
    let releasing = async {
        until("both calls have arrived", GUARD, || old.fs.sent() == 2).await;
        scene.both.set();
    };
    let (first, second, ()) = tokio::join!(first, second, releasing);
    let want = row.want.map(|want| want.map(str::to_owned));
    assert_eq!([first, second], want, "{name}");
    let third = soon(name, w.call(&chat, &id, json!({ "number": 3 }))).await;
    assert_eq!(text(third), "three", "{name}");
    assert_eq!((old.fs.sent(), old.setups()), (3, 1), "{name}");
}

const MAY_HAVE: Want = Err((Kind::ServerSaid, true));

fn no_stream(_: &Scene) -> Reply {
    text_page(405, "")
}

/// T-MCP2-65 a, d, e and f: an error that names no request ends the call it came for, and no other.
#[tokio::test]
async fn t65_an_error_ends_its_own_call() {
    let w = World::new("t65");
    let rows = [
        Row {
            name: "a stream each",
            listening: no_stream,
            one: |_, s| {
                vec![
                    stream(),
                    after(&s.both),
                    event(&numbered(&Value::Null)),
                    open_end(),
                ]
            },
            two: |seen, s| {
                vec![
                    stream(),
                    after(&s.one_ended),
                    event(&result_of(seen, "two")),
                ]
            },
            want: [MAY_HAVE, Ok("two")],
        },
        Row {
            name: "plain with the other number",
            listening: no_stream,
            one: |_, s| {
                let second = lock(&s.second).clone();
                [vec![after(&s.both)], json_page(200, &numbered(&second))].concat()
            },
            two: |seen, s| {
                vec![
                    stream(),
                    after(&s.one_ended),
                    event(&result_of(seen, "two")),
                ]
            },
            want: [MAY_HAVE, Ok("two")],
        },
        Row {
            name: "where svapna listens",
            listening: |s| {
                let error = event(&numbered(&Value::Null));
                vec![stream(), after(&s.both), error, event(&ping()), open_end()]
            },
            one: |seen, s| vec![stream(), after(&s.pinged), event(&result_of(seen, "one"))],
            two: |seen, s| vec![stream(), after(&s.pinged), event(&result_of(seen, "two"))],
            want: [Ok("one"), Ok("two")],
        },
        Row {
            name: "a result beside it",
            listening: no_stream,
            one: |seen, s| {
                let (result, error) = (result_of(seen, "one"), numbered(&Value::Null));
                vec![stream(), after(&s.both), event(&result), event(&error)]
            },
            two: |seen, s| {
                let (result, error) = (result_of(seen, "two"), numbered(&Value::Null));
                vec![stream(), after(&s.both), event(&error), event(&result)]
            },
            want: [Ok("one"), MAY_HAVE],
        },
    ];
    join_all(rows.iter().map(|row| two_calls(&w, row))).await;
}

/// T-MCP2-65 b: an error in a stream with another open call's number ends neither of them.
#[tokio::test]
async fn t65_an_error_with_the_other_calls_number() {
    let w = World::new("t65b");
    let row = Row {
        name: "the other call",
        listening: no_stream,
        one: |seen, s| {
            let second = lock(&s.second).clone();
            vec![
                stream(),
                after(&s.both),
                event(&numbered(&second)),
                after(&s.two_ended),
                event(&result_of(seen, "one")),
            ]
        },
        two: |seen, s| vec![stream(), after(&s.both), event(&result_of(seen, "two"))],
        want: [Ok("one"), Ok("two")],
    };
    Box::pin(two_calls(&w, &row)).await;
}

/// T-MCP2-65 c: errors with a number that was answered long ago, or never used, end nothing.
#[tokio::test]
async fn t65_an_error_with_a_number_of_no_call() {
    let w = World::new("t65c");
    let row = Row {
        name: "no open call",
        listening: no_stream,
        one: |seen, s| {
            let past = lock(&s.past).clone();
            vec![
                stream(),
                after(&s.both),
                event(&numbered(&past)),
                event(&numbered(&json!(999_999))),
                after(&s.two_ended),
                event(&result_of(seen, "one")),
            ]
        },
        two: |seen, s| vec![stream(), after(&s.both), event(&result_of(seen, "two"))],
        want: [Ok("one"), Ok("two")],
    };
    Box::pin(two_calls(&w, &row)).await;
}

/// T-MCP2-65 g: a large good answer full of errors arrives whole, plainly and as a stream in small pieces.
#[tokio::test]
async fn t65_a_good_answer_that_holds_errors() {
    let w = World::new("t65g");
    let old = Old::new();
    let id = w.add(&service("GitHub", &old.fs.url(), None));
    let chat = w.chat("ch1", &json!({}));
    let (error, filler) = (numbered(&Value::Null), "y".repeat(1024 * 1024));
    let want = format!("{error}{filler}\"error\"{error}{filler}{error}");
    let data = json!({ "error": { "code": -32000, "message": MARK } });
    let content = json!([{ "type": "text", "text": want }]);
    let result = json!({ "content": content, "structuredContent": data }).to_string();
    old.fs.on("tools/call", move |seen| {
        let id = &seen.body["id"];
        let body = format!(r#"{{"jsonrpc":"2.0","result":{result},"id":{id}}}"#);
        if seen.input()["number"] == 1 {
            return page(200, &[], "application/json", &body);
        }
        let params =
            json!({ "level": "info", "data": { "error": { "code": 1, "message": MARK } } });
        let log = json!({ "jsonrpc": "2.0", "method": "notifications/message", "params": params });
        let whole = format!("data: {body}\n\n");
        let pieces = whole.as_bytes().chunks(4096);
        let pieces = pieces.map(|piece| Step::Send(piece.to_vec()));
        [stream(), event(&log)].into_iter().chain(pieces).collect()
    });
    let (plain, streamed) = tokio::join!(
        soon("plainly", w.call(&chat, &id, json!({ "number": 1 }))),
        soon("as a stream", w.call(&chat, &id, json!({ "number": 2 }))),
    );
    for (row, done) in [("plainly", plain), ("as a stream", streamed)] {
        let result = done.expect(row);
        assert!(result.data.as_ref() == Some(&data), "{row}: other data");
        let got = text(Ok(result));
        assert_eq!(got.len(), want.len(), "{row}");
        assert!(got == want, "{row}: another text");
    }
    assert_eq!((old.fs.sent(), old.setups()), (2, 1));
}
