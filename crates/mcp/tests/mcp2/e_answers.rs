//! What comes of a call: T-MCP2-42, 44, 45 and 48, and T-MCP1-55.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_mcp::{Fault, LeftOut, Limits, Part};
use svapna_protocol::{NewToolServerSetup, ToolServerFaultKind as Kind};

use crate::env;
use crate::fs::{
    Era, Flag, Fs, Reply, Seen, Step, answer, error, event, good, moved, page, stream, text_answer,
    text_page,
};
use crate::h::*;
use crate::h1::{KEY, program, service};

type Row = (&'static str, Kind, bool, fn(&Seen) -> Reply);

/// More than one message may hold.
fn nine_megabytes(seen: &Seen) -> Value {
    let text = "y".repeat(9 * 1024 * 1024);
    good(
        seen,
        json!({ "content": [{ "type": "text", "text": text }] }),
    )
}

const FAILURES: [Row; 14] = [
    ("401", Kind::NeedsSignIn, false, |_| text_page(401, "")),
    ("403", Kind::WrongKey, false, |_| text_page(403, "")),
    ("429", Kind::Busy, false, |_| text_page(429, "")),
    ("an error", Kind::ServerSaid, false, |seen| {
        error(seen, 200, -32000, "no such issue", &Value::Null)
    }),
    ("404", Kind::NotAToolServer, true, |_| text_page(404, "")),
    ("500", Kind::ServerError, true, |_| text_page(500, "")),
    ("503", Kind::ServerError, true, |_| text_page(503, "")),
    ("a redirect", Kind::MovedTo, true, |_| moved(307, "/v2")),
    ("a web page", Kind::NotAToolServer, true, |_| {
        page(200, &[], "text/html", "<html></html>")
    }),
    ("hangs up", Kind::ConnectionBroke, true, |_| Vec::new()),
    ("breaks off", Kind::ConnectionBroke, true, |_| {
        let params = json!({ "level": "info", "data": "x" });
        let half = json!({ "jsonrpc": "2.0", "method": "notifications/message", "params": params });
        vec![stream(), event(&half)]
    }),
    ("never answers", Kind::CallTimedOut, true, |_| {
        vec![Step::Wait(Duration::from_secs(40))]
    }),
    ("too large", Kind::TooLarge, true, |seen| {
        let body = nine_megabytes(seen).to_string();
        page(200, &[], "application/json", &body)
    }),
    ("too large an event", Kind::TooLarge, true, |seen| {
        vec![stream(), event(&nine_megabytes(seen))]
    }),
];

/// T-MCP2-21, 42, 48: every failure of a call has its kind, says whether the call may have run, and the call goes out once.
#[tokio::test]
async fn t42_the_call_may_have_run() {
    // Reading nine megabytes takes seconds in an unoptimized build on a busy PC.
    let call = Duration::from_secs(20);
    let w = World::with("t42", Limits { call, ..limits() });
    let chat = w.chat("ch1", &json!({}));
    let mut wrong = Vec::new();
    for (row, want, may_have_run, reply) in FAILURES {
        let fs = Fs::new();
        fs.on("tools/call", reply);
        let id = w.add(&service(row, &fs.url(), None));
        let e = w.call(&chat, &id, json!({})).await.expect_err(row);
        let sentence = e.fault.sentence("GitHub");
        assert!(sentence.contains("GitHub"), "{row}: {sentence}");
        let got = (e.fault.kind(), e.may_have_run);
        if got != (want, may_have_run) {
            wrong.push(format!("{row}: {got:?}, {sentence}"));
        }
        assert_eq!(fs.sent(), 1, "{row}");
        fs.as_usual();
        let next = w.call(&chat, &id, json!({ "number": 2 })).await;
        assert_eq!(text(next), "issue 2", "{row}: the next use works");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-MCP2-42: a refused connection means that the call never went out.
#[tokio::test]
async fn t42_nobody_listens() {
    let w = World::new("t42b");
    let chat = w.chat("ch1", &json!({}));
    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), None));
    let _ = w.names(&chat, &id).await.expect("a list");
    fs.close();
    let refused = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(refused, (Kind::NotReached, false));
}

/// T-MCP2-48: a stream without end is cut by the call's time.
#[tokio::test]
async fn t48_a_stream_without_end() {
    let call = Duration::from_secs(3);
    let w = World::with("t48", Limits { call, ..limits() });
    let chat = w.chat("ch1", &json!({}));
    let fs = Fs::new();
    fs.on("tools/call", |_| {
        let note = json!({
            "jsonrpc": "2.0", "method": "notifications/progress",
            "params": { "progressToken": "p", "progress": 1 },
        });
        let bytes = format!("data: {note}\n\n").into_bytes();
        vec![stream(), Step::Forever(bytes)]
    });
    let id = w.add(&service("GitHub", &fs.url(), None));
    let e = w.call(&chat, &id, json!({})).await.expect_err("no end");
    assert_eq!(e.fault, Fault::CallTimedOut { seconds: 3 });
    assert!(e.may_have_run);
    fs.as_usual();
    let next = w.call(&chat, &id, json!({ "number": 2 })).await;
    assert_eq!(text(next), "issue 2");
}

const ABILITIES: [&str; 4] = ["elicitation", "sampling", "roots", "tasks"];

/// T-MCP2-44: a call that ends in a question or starts a long job isn't answered, and says why.
#[tokio::test]
async fn t44_a_call_that_ends_in_a_question() {
    let w = World::new("t44");
    let chat = w.chat("ch1", &json!({}));
    let question = json!({ "method": "elicitation/create", "params": {
        "mode": "form", "message": "Your name?",
        "requestedSchema": { "type": "object", "properties": {} },
    } });
    let asks = json!({
        "resultType": "input_required", "requestState": "s1", "inputRequests": { "q1": question },
    });
    let job = json!({
        "resultType": "task", "taskId": "t1", "status": "working", "ttlMs": null,
        "createdAt": "2026-12-31T10:00:00Z", "lastUpdatedAt": "2026-12-31T10:00:00Z",
    });
    for (row, result) in [("a question", asks), ("a long job", job)] {
        let fs = Fs::new();
        fs.on("tools/call", move |seen| answer(seen, result.clone()));
        let id = w.add(&service(row, &fs.url(), None));
        let e = w.call(&chat, &id, json!({})).await.expect_err(row);
        assert_eq!(e.fault, Fault::AsksInTheMiddle, "{row}");
        assert!(e.may_have_run, "{row}");
        let seen = fs.seen();
        let last = seen.last().expect("a request");
        assert_eq!((last.method(), fs.sent()), ("tools/call", 1), "{row}");
        let meta = &seen[0].body["params"]["_meta"];
        let offers = &meta["io.modelcontextprotocol/clientCapabilities"];
        for ability in ABILITIES {
            assert!(offers[ability].is_null(), "svapna offers {ability}");
        }
    }
}

/// T-MCP2-44: a question of the old form gets "not supported", and the call ends as the server then ends it.
#[tokio::test]
async fn t44_questions_of_the_old_form() {
    let w = World::new("t44b");
    let id = w.add(&fp("Tickets"));
    for how in ["askForm", "askText", "askFolders"] {
        let chat = w.chat(how, &json!({ "era": "old" }));
        let called = w.call(&chat, &id, json!({ "do": how })).await;
        assert_eq!(text(called), "went on without it", "{how}");
        let refusal = chat.answer();
        assert!(refusal["result"].is_null(), "{how}: {refusal}");
        assert!(refusal["error"]["code"].is_i64(), "{how}: {refusal}");
        let messages = chat.messages();
        let hello = messages.iter().find(|m| m["method"] == "initialize");
        let offers = &hello.expect("a hello")["params"]["capabilities"];
        for ability in ABILITIES {
            assert!(offers[ability].is_null(), "svapna offers {ability}");
        }
    }
}

/// T-MCP2-44: a ping during a call gets its answer, and a message is ignored.
#[tokio::test]
async fn t44_a_ping_and_a_message() {
    let w = World::new("t44c");
    let chat = w.chat("ch1", &json!({}));
    let fs = Fs::of(Era::OldSession);
    let answered = Flag::default();
    let wait = answered.clone();
    fs.on("", move |seen| {
        if seen.body["id"] == "fs-1" && !seen.body["result"].is_null() {
            answered.set();
        }
        page(202, &[], "text/plain", "")
    });
    fs.on("tools/call", move |seen| {
        let params = json!({ "level": "info", "data": "MARK-3" });
        let message =
            json!({ "jsonrpc": "2.0", "method": "notifications/message", "params": params });
        let ping = json!({ "jsonrpc": "2.0", "id": "fs-1", "method": "ping" });
        let result = json!({ "content": [{ "type": "text", "text": "pinged" }] });
        vec![
            stream(),
            event(&message),
            event(&ping),
            Step::Until(wait.clone()),
            event(&good(seen, result)),
        ]
    });
    let id = w.add(&service("GitHub", &fs.url(), None));
    assert_eq!(text(w.call(&chat, &id, json!({})).await), "pinged");
}

/// T-MCP2-44: a question in one call doesn't change what another call at the same time ends with.
#[tokio::test]
async fn t44_a_question_belongs_to_its_own_call() {
    let w = World::new("t44d");
    let chat = w.chat("ch1", &json!({}));
    let fs = Fs::of(Era::OldSession);
    let id = w.add(&service("GitHub", &fs.url(), None));
    let _ = w.names(&chat, &id).await.expect("a list");
    let (both, refused) = (Flag::default(), Flag::default());
    let done = refused.clone();
    fs.on("", move |seen| {
        if seen.body["id"] == "fs-1" {
            done.set();
        }
        page(202, &[], "text/plain", "")
    });
    let started = both.clone();
    fs.on("tools/call", move |seen| {
        if seen.input()["number"] == 1 {
            let ask = json!({ "jsonrpc": "2.0", "id": "fs-1", "method": "roots/list" });
            let result = json!({ "content": [{ "type": "text", "text": "went on" }] });
            return vec![
                stream(),
                Step::Until(started.clone()),
                event(&ask),
                Step::Until(refused.clone()),
                event(&good(seen, result)),
            ];
        }
        let mut reply = vec![Step::Until(refused.clone())];
        reply.extend(error(seen, 200, -32000, "no such issue", &Value::Null));
        reply
    });
    let releasing = async {
        until("both calls reached FS", LONG, || fs.sent() == 2).await;
        both.set();
    };
    let (one, two, ()) = tokio::join!(
        w.call(&chat, &id, json!({ "number": 1 })),
        w.call(&chat, &id, json!({ "number": 2 })),
        releasing
    );
    assert_eq!(text(one), "went on");
    assert_eq!(failed(two), (Kind::ServerSaid, false));
}

/// T-MCP2-45: the parts of a result in their order, with what was left out and of which kind.
#[tokio::test]
async fn t45_what_a_result_holds() {
    let w = World::new("t45");
    let chat = w.chat("ch1", &json!({}));
    let fs = Fs::new();
    let id = w.add(&service("GitHub", &fs.url(), None));
    let inside = json!({ "uri": "file:///a.txt", "mimeType": "text/plain", "text": "inside" });
    let bytes = json!({ "uri": "file:///a.bin", "mimeType": "application/zip", "blob": "aGk=" });
    let content = json!([
        { "type": "text", "text": "first" },
        { "type": "image", "data": "aGk=", "mimeType": "image/png" },
        { "type": "audio", "data": "aGk=", "mimeType": "audio/wav" },
        { "type": "resource", "resource": inside },
        { "type": "resource", "resource": bytes },
        { "type": "resource_link", "uri": "https://docs.example.test/x", "name": "a document" },
        { "type": "text", "text": "last" },
    ]);
    let data = json!({ "count": 2, "names": ["a"] });
    let result = json!({ "content": content, "structuredContent": data });
    fs.on("tools/call", move |seen| answer(seen, result.clone()));
    let result = w.call(&chat, &id, json!({})).await.expect("a result");
    let left_out = |what, kind: &str| Part::LeftOut {
        what,
        media_type: Some(kind.to_owned()),
    };
    let words = |text: &str| Part::Text(text.to_owned());
    let want = [
        words("first"),
        left_out(LeftOut::Picture, "image/png"),
        left_out(LeftOut::Sound, "audio/wav"),
        words("inside"),
        left_out(LeftOut::File, "application/zip"),
        words("https://docs.example.test/x"),
        words("last"),
    ];
    assert_eq!(result.parts, want);
    assert_eq!((result.data, result.is_error), (Some(data), false));

    fs.on("tools/call", |seen| answer(seen, json!({ "content": [] })));
    let empty = w.call(&chat, &id, json!({})).await.expect("a result");
    assert_eq!(empty.parts.len(), 0);
    assert_eq!((empty.data, empty.is_error), (None, false));
    fs.on("tools/call", |seen| {
        let content = json!([{ "type": "text", "text": "no such issue" }]);
        answer(seen, json!({ "content": content, "isError": true }))
    });
    let marked = w.call(&chat, &id, json!({})).await.expect("no fault");
    assert_eq!(marked.parts, [words("no such issue")]);
    assert!(marked.is_error);
    fs.on("tools/call", |seen| text_answer(seen, "good again"));
    assert_eq!(text(w.call(&chat, &id, json!({})).await), "good again");
}

/// T-MCP1-55: a program gets its ticked and its plain value exactly, and only the ticked one is blanked out of what it sends.
#[tokio::test]
async fn t55_only_a_ticked_value_is_blanked_out() {
    let w = World::new("t55");
    let level = "MARK-1 full detail";
    let both = format!("{level} and {KEY}");
    let shown = format!("{level} and [");
    let mut server = program("Tickets", &fp_exe().display().to_string(), vec![], &[]);
    if let NewToolServerSetup::Program { env, .. } = &mut server.setup {
        *env = vec![env::in_plain("LEVEL", level), env::entered("TOKEN", KEY)];
    }
    let id = w.add(&server);
    let ends = w.chat("ch1", &json!({ "exit": 1, "errors": both }));
    let ended = w.call(&ends, &id, json!({})).await.expect_err("it ended");
    let errors = words(&ended.fault);

    let mut telling = tool("read_issue");
    telling["description"] = json!(both);
    let chat = w.chat("ch2", &json!({ "tools": [telling] }));
    let result = text(w.call(&chat, &id, json!({ "number": both })).await);
    let input = json!({ "do": "error", "text": both });
    let failed = w.call(&chat, &id, input).await.expect_err("an error");
    let error = words(&failed.fault);
    let who = chat.who("task-1");
    let found = w.con.ready(&who, &id).await.expect("a list");
    let found = found.list.find("read_issue").expect("read_issue");
    let description = found.description.clone().expect("a description");

    let run = chat.one_run();
    assert_eq!(run.env["LEVEL"], level);
    assert!(run.env["TOKEN"] == KEY, "the ticked value differs");
    for (place, said) in [
        ("the error output", &errors),
        ("a result", &result),
        ("an error", &error),
        ("a description", &description),
    ] {
        assert!(!said.contains(KEY), "{place} has the ticked value");
        assert!(said.contains(&shown), "{place}: {said}");
        w.swept(KEY, &[said]);
    }
}
