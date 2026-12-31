//! A program that has to start: the stages in the chat, and the files on its card; T-MCP5-35 and 36.

use serde_json::{Value, json};

use crate::fs::Fs;
use crate::h::{KEY, Window};
use crate::s::*;
use crate::support::{Reply, say};
use crate::w::*;

fn use_it(server: &str) -> [Reply; 2] {
    let input = json!({ "number": 1 });
    [call(server, "read_issue", &input), say("ok")]
}

/// A list as the stages of one server.
fn of(server: &str, all: &[&str]) -> Vec<(String, String)> {
    let one = |stage: &&str| (server.to_owned(), (*stage).to_owned());
    all.iter().map(one).collect()
}

/// T-MCP5-35: every call that is sent says so with its tool, and a start that it needed stands before that, with the call's id and before its result; a denied call and a lookup call nothing, and they come again.
#[tokio::test]
async fn t35_the_stages() {
    let mut s = S::new("m5-t35").await;
    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, None).await;
    let events = s.run(use_it("GitHub"), "allowOnce").await;
    let called = of("GitHub", &["calling"]);
    assert_eq!(stages(&events), called, "a service");
    let events = s.run(use_it("GitHub"), "deny").await;
    assert!(stages(&events).is_empty(), "nothing was sent");
    let plan = json!({});
    let reports = ["Tickets", "One", "Two"].map(|name| s.reports(name, &plan));
    let none = json!([]);
    let _ = s.add_program("Tickets", &reports[0], &none).await;

    let events = s.run(use_it("Tickets"), "allowOnce").await;
    assert_eq!(
        stages(&events),
        of("Tickets", &["startingFirst", "calling"])
    );
    let at = |kind: &str| events.iter().rposition(|e| e["type"] == kind);
    let (told, ended) = (at("toolProgress"), at("toolResult"));
    let [told, ended] = [told, ended].map(|at| at.expect("an event"));
    assert!(told < ended, "{events:#?}");
    let call_id = &events[ended]["callId"];
    let own: Vec<&Value> = events
        .iter()
        .filter(|e| e["type"] == "toolProgress")
        .collect();
    assert!(own.iter().all(|e| e["callId"] == *call_id), "{events:#?}");
    let tools: Vec<Option<&Value>> = own.iter().map(|e| e.get("tool")).collect();
    assert_eq!(tools, [None, Some(&json!("read_issue"))], "{events:#?}");
    let events = s.run(use_it("Tickets"), "allowOnce").await;
    let called = of("Tickets", &["calling"]);
    assert_eq!(stages(&events), called, "it runs already");
    let mut window = Window::open(&s.t.d).await;
    let again = replayed(&s.t.d, &s.chat, &mut window).await;
    let all = stages(&again);
    let own: Vec<_> = all
        .into_iter()
        .filter(|(who, _)| who == "Tickets")
        .collect();
    assert_eq!(own, of("Tickets", &["startingFirst", "calling", "calling"]));

    let _ = s.new_chat().await;
    let events = s.run(use_it("Tickets"), "allowOnce").await;
    assert_eq!(stages(&events), of("Tickets", &["starting", "calling"]));

    let _ = s.add_program("One", &reports[1], &none).await;
    let _ = s.add_program("Two", &reports[2], &none).await;
    // A task keeps the servers it began with.
    let _ = s.new_chat().await;
    let events = s.quiet([find("issue"), say("ok")]).await;
    let mut found = stages(&events);
    found.sort();
    let both = [of("One", &["startingFirst"]), of("Two", &["startingFirst"])];
    assert_eq!(found, both.concat(), "a lookup starts what it must");

    let broken = s.reports("Broken", &json!({ "exit": 3 }));
    let _ = s.add_program("Broken", &broken, &none).await;
    let _ = s.new_chat().await;
    let events = s.quiet(use_it("Broken")).await;
    assert_eq!(stages(&events), of("Broken", &["startingFirst"]));
    assert_eq!(went(&lines(&events)[0]), ("notStarted", false));
    s.close().await;
}

/// T-MCP5-35: a start that the user hasn't allowed yet has no stage, and one that he refuses never gets one.
#[tokio::test]
async fn t35_no_stage_without_a_start() {
    let mut s = S::new("m5-t35b").await;
    let reports = s.reports("Tickets", &json!({}));
    let args = json!([{ "text": "src/a.txt" }]);
    let _ = s.add_program("Tickets", &reports, &args).await;
    s.put("src/a.txt", "changed");
    let mut wrong = Vec::new();
    for replies in [use_it("Tickets"), [find("issue"), say("ok")]] {
        let events = s.run(replies, "deny").await;
        assert_eq!(cards(&events)[0]["outside"]["kind"], "start");
        wrong.extend(stages(&events));
    }
    assert_eq!(reports.runs().len(), 0);
    assert!(wrong.is_empty(), "nothing was started: {wrong:?}");
}

/// T-MCP5-35: a program that ended while the call's card waited starts again after the yes, and the chat says so.
#[tokio::test]
async fn t35_it_starts_again() {
    let mut s = S::new("m5-t35c").await;
    let reports = s.reports("Tickets", &json!({}));
    let id = s.add_program("Tickets", &reports, &json!([])).await;
    let _ = s.run(use_it("Tickets"), "allowOnce").await;
    let before = s.t.d.messages(&s.chat).len();
    s.start(use_it("Tickets")).await;
    let card = s.card().await;
    s.set_on(&id, false).await;
    ended(&reports).await;
    s.set_on(&id, true).await;
    s.answer(&card, "allowOnce").await;
    let _ = s.end().await;
    assert_eq!(reports.runs().len(), 2);
    let records = s.t.d.messages(&s.chat);
    let line = lines(&records[before..]).remove(0);
    assert_eq!(went(&line), ("done", true), "{line}");
    let want = of("Tickets", &["starting", "calling"]);
    assert_eq!(stages(&records[before..]), want);
    s.close().await;
}

/// The start card of a program that names these files.
async fn start_card(s: &mut S, files: &[&str]) -> Value {
    let reports = s.reports("Tickets", &json!({}));
    let mut args: Vec<Value> = files.iter().map(|file| json!({ "text": file })).collect();
    args.push(json!({ "secret": { "value": KEY } }));
    let _ = s.add_program("Tickets", &reports, &json!(args)).await;
    let events = s.run(use_it("Tickets"), "deny").await;
    assert_eq!(reports.runs().len(), 0);
    let card = cards(&events).remove(0);
    assert_eq!(card["outside"]["kind"], "start");
    card
}

/// T-MCP5-36: the start card shows a changed file's difference, a new file's text, that a file is no text, and of a secret file only its path; it cuts openly, leaves out what didn't change, and holds no kept value.
#[tokio::test]
async fn t36_the_files_on_the_start_card() {
    let mut s = S::new("m5-t36").await;
    s.put("src/a.txt", &format!("a1\nkey {KEY}\na3\n"));
    s.put("src/new.txt", &format!("made by the agent\n{KEY}\n"));
    s.put("src/data.bin", "a\0b");
    s.put(".env", "CANARY=MARK-1\n");
    s.put("src/long.txt", &"one more line\n".repeat(500));
    let named = [
        "src/a.txt",
        "src/new.txt",
        "src/data.bin",
        ".env",
        "src/long.txt",
        "src/b.txt",
    ];
    let card = start_card(&mut s, &named).await;
    let files = card["outside"]["files"].as_array().expect("files");
    let paths: Vec<&str> = files.iter().filter_map(|f| f["path"].as_str()).collect();
    assert_eq!(paths, named[..5], "in the command's order");

    let changed = &files[0];
    assert_eq!(changed["diffAgainst"], "baseline", "{changed}");
    assert_eq!(changed.get("content"), None, "{changed}");
    let diff = changed["diff"].as_array().expect("a difference");
    let of_kind = |kind: &str| -> Vec<&str> {
        let own = diff.iter().filter(|line| line["op"] == kind);
        own.filter_map(|line| line["text"].as_str()).collect()
    };
    assert_eq!(
        (of_kind("same"), of_kind("del")),
        (vec!["a1", "a3"], vec!["a2"])
    );
    let added = of_kind("add");
    assert!(added.len() == 1 && added[0].starts_with("key "), "{diff:?}");

    let new = &files[1];
    let text = new["content"].as_str().expect("its text");
    assert!(text.starts_with("made by the agent\n"), "{text}");
    assert_eq!(new.get("diff"), None, "{new}");
    let binary = &files[2];
    assert_eq!(binary["binary"], true, "{binary}");
    let is_drawn = |view: &Value| view.get("content").is_some() || view.get("diff").is_some();
    assert!(!is_drawn(binary), "{binary}");
    assert_eq!(files[3], json!({ "path": ".env" }), "only its path");
    let long = &files[4];
    let shown = long["content"].as_str().map(|text| text.lines().count());
    assert_eq!(long["truncated"], true, "{long}");
    assert!(shown.is_some_and(|lines| (1..500).contains(&lines)));
    let cards = s.t.d.messages(&s.chat);
    let mut cards = cards.iter().filter(|r| r["type"] == "permissionAsked");
    let has_none = |text: &str| !text.contains(KEY) && !text.contains("MARK-1");
    assert!(cards.all(|card| has_none(&card.to_string())));
}

/// T-MCP5-36: a changed file is shown by its difference also when the command writes its name in other letters, and no half of a key is left where a text is cut.
#[tokio::test]
async fn t36_letters_and_cuts() {
    let mut s = S::new("m5-t36b").await;
    s.put("src/a.txt", "a1\nchanged\na3\n");
    // The card shows 32 KiB of a text at most.
    let fill = "y".repeat(32 * 1024 - 25);
    s.put("src/cut.txt", &format!("{fill}{KEY}\n"));
    let card = start_card(&mut s, &["SRC/A.TXT", "src/cut.txt"]).await;
    let files = card["outside"]["files"].as_array().expect("files");
    assert_eq!(files.len(), 2);
    let mut wrong = Vec::new();
    if files[0].get("diff").is_none() {
        wrong.push(format!("it looks like a new file: {}", files[0]));
    }
    let text = files[1]["content"].as_str().unwrap_or_default();
    if text.contains(&KEY[..20]) {
        let end = text.trim_start_matches('y');
        wrong.push(format!("half a key at the cut: {end}"));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
