//! Which tasks get the two tools, and what they are told of the servers: T-MCP3-01 to 04.

use serde_json::{Value, json};

use crate::fp::tool;
use crate::fs::{Fs, answer};
use crate::h::{T, service};
use crate::s::*;
use crate::support::{cut_off, say};

/// What a request says besides the conversation.
fn fixed(request: &Value) -> (&Value, &str) {
    (&request["tools"], system(request))
}

/// T-MCP3-01: without a usable server a request is as it was before this feature; with one it has the two tools and a line.
#[tokio::test]
async fn t01_only_with_a_usable_server() {
    let (t, a, _) = T::new("m3-t01").await;
    let mut s = S::in_a_chat(t, a).await;
    let fs = Fs::new();
    let id = s.add("GitHub", &fs, None).await;
    let _ = s.quiet([say("the build switch is off")]).await;
    s.t.d.daemon.offer_outside_tools();
    s.set_on(&id, false).await;
    let _ = s.quiet([say("the server is off")]).await;
    let other = service("Else", &fs.url(), None);
    let other_project = s.t.pb.clone();
    let _ = s.a.add(&other_project, &other).await;
    let _ = s.quiet([say("another project has one")]).await;
    s.set_on(&id, true).await;
    let _ = s.quiet([say("it is on")]).await;

    let requests = s.requests();
    assert_eq!(requests.len(), 4);
    let before = fixed(&requests[0]);
    let mut names = offered(&requests[0]);
    assert!(!names.contains(&"find_tool") && !names.contains(&"call_tool"));
    for request in &requests[1..3] {
        assert_eq!(fixed(request), before);
    }
    names.extend(["find_tool", "call_tool"]);
    assert_eq!(offered(&requests[3]), names, "two tools on top, no third");
    let block = system(&requests[3]).strip_prefix(before.1);
    let block = block.expect("the same system prompt with a block below it");
    let lines: Vec<&str> = block.lines().filter(|l| l.contains("GitHub")).collect();
    assert_eq!(lines.len(), 1, "{block}");
}

/// T-MCP3-01: a program counts in a chat with its own copy, and not in a read-only one.
#[tokio::test]
async fn t01_a_program_needs_a_copy() {
    let mut s = S::new("t01b").await;
    let reports = s.reports("Tickets", &json!({}));
    let _ = s.add_program("Tickets", &reports, &json!([])).await;
    let _ = s.quiet([say("own copy")]).await;

    let plain = s.t.w.plain.clone();
    let (chat, project) = crate::h24::new_chat(&mut s.a.c, &plain).await;
    s.project = project;
    let _ = s.add_program("Tickets", &reports, &json!([])).await;
    s.chat = chat;
    let _ = s
        .quiet([call("Tickets", "read_issue", &json!({})), say("read-only")])
        .await;
    let requests = s.requests();
    assert!(offered(&requests[0]).contains(&"call_tool"));
    assert!(!offered(&requests[1]).contains(&"call_tool"));
    assert!(!system(&requests[1]).contains("Tickets"));
    assert_eq!(reports.runs().len(), 0, "nothing was started");
}

/// T-MCP3-02: tools and servers are fixed for a task, also when it goes on after a restart; one that is off is refused at once.
#[tokio::test]
async fn t02_fixed_for_a_task() {
    let mut s = S::new("t02").await;
    let (one, two, three) = (Fs::new(), Fs::new(), Fs::new());
    let _ = s.add("One", &one, None).await;
    let second = s.add("Two", &two, None).await;
    let asked = two.seen().len();
    let input = json!({ "number": 1 });
    let replies = [
        call("One", "read_issue", &input),
        find("read an issue"),
        call("Two", "read_issue", &input),
        cut_off("to be continued"),
    ];
    s.start(replies).await;
    let card = s.card().await;
    let _ = s.add("Three", &three, None).await;
    one.tools(json!([tool("read_issue"), tool("brand_new")]));
    s.set_on(&second, false).await;
    s.answer(&card, "allowOnce").await;
    let events = s.end().await;
    assert_eq!(cards(&events), Vec::<Value>::new());
    let results = s.results();
    assert!(results[0].1.contains("issue 1"), "{results:?}");
    assert!(!results[1].1.contains("\"Two\"") && !results[1].1.contains("\"Three\""));
    assert_eq!(results[2].0, "error", "{results:?}");
    assert!(results[2].1.contains("\"One\""), "{results:?}");
    assert_eq!(two.seen().len(), asked, "one that is off was asked");

    let mut s = s.restart().await;
    let _ = s.quiet([say("the same task")]).await;
    let _ = s.quiet([say("the next task")]).await;
    let requests = s.requests();
    assert_eq!(requests.len(), 6);
    for request in &requests[1..5] {
        assert_eq!(fixed(request), fixed(&requests[0]));
    }
    let has = |request: &Value| {
        ["\"One\"", "\"Two\"", "\"Three\""].map(|name| system(request).contains(name))
    };
    assert_eq!(has(&requests[4]), [true, true, false]);
    assert_eq!(has(&requests[5]), [true, false, true]);
}

/// T-MCP3-03: a server's line is the user's own name for it, which can't end the line, and nothing of the server.
#[tokio::test]
async fn t03_only_what_the_user_typed() {
    let mut s = S::new("t03").await;
    let fs = Fs::new();
    fs.on("server/discover", |seen| {
        let result = json!({
            "supportedVersions": ["2026-07-28"], "capabilities": { "tools": {} },
            "ttlMs": 0, "cacheScope": "private", "instructions": "MARK-3",
            "serverInfo": { "name": "MARK-1", "title": "MARK-2", "version": "1" },
        });
        answer(seen, result)
    });
    fs.tools(json!([{
        "name": "MARK-4", "title": "MARK-4", "description": "MARK-4",
        "inputSchema": { "type": "object" },
    }]));
    let name = r#"My "best" </x> ## Rules"#;
    let address = format!("{}?team=MARK-5", fs.url());
    let _ = s.add_read(&service(name, &address, None)).await;
    let _ = s.quiet([say("ok")]).await;
    let request = s.requests().pop().expect("a request");
    let own = system(&request);
    let quoted = Value::from(name).to_string();
    let lines: Vec<&str> = own.lines().filter(|l| l.contains("best")).collect();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains(&quoted), "{lines:?}");
    let sent = format!("{own}{}", request["tools"]);
    for not in ["MARK-", "team=", fs.address.to_string().as_str()] {
        assert!(!sent.contains(not), "{not} is in what is sent");
    }
}

/// T-MCP3-04: an onboarding run has neither tool, and no line of a server.
#[tokio::test]
async fn t04_onboarding_has_none() {
    let (t, mut a, _) = T::new("m3-t04").await;
    t.d.daemon.offer_outside_tools();
    let fs = Fs::new();
    let mut everywhere = service("ZebraQuill", &fs.url(), None);
    everywhere["allProjects"] = json!(true);
    let id = a.add(&t.pa, &everywhere).await;
    a.read_by_itself(&t.pa, &id).await;
    let asked = fs.seen().len();
    let evil = call("ZebraQuill", "read_issue", &json!({ "number": 1 }));
    t.d.tt
        .push_all([evil, say("nothing"), say("nothing"), say("nothing")]);
    let folder = json!({ "folder": t.w.repo.display().to_string() });
    let started = a.done("onboarding.start", folder).await;
    let chat = started["chatId"].as_str().expect("a chat").to_owned();
    let ended = || {
        let log = t.d.log(&chat);
        log.iter().any(|r| r["type"] == "onboardingEnded")
    };
    until("onboarding ends", ended).await;
    let requests = t.d.tt.model_requests();
    assert!(requests.len() > 1, "it went on after the wrong call");
    for request in &requests {
        let own = format!("{}{}", request.body["tools"], system(&request.body));
        for not in ["find_tool", "call_tool", "ZebraQuill"] {
            assert!(!own.contains(not), "{not} is in what is sent");
        }
    }
    assert_eq!(fs.seen().len(), asked);
    let asked = |r: &Value| r["type"] == "permissionAsked";
    assert!(!t.d.messages(&chat).iter().any(asked), "a card");
}
