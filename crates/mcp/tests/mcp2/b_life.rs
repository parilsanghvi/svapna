//! How long a program may take and what it may write: T-MCP2-08 and 10 to 13.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_mcp::{CallFailure, Fault, Limits, MAX_SERVER_TEXT_CHARS};
use svapna_protocol::ToolServerFaultKind as Kind;

use crate::h::*;
use crate::h1::{KEY, plain, program};

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// T-MCP2-08: a program ends the idle time after its last use, not before, and the next use starts a new one.
#[tokio::test]
async fn t08_idle() {
    let idle = secs(4);
    let w = World::with("t08", Limits { idle, ..limits() });
    let id = w.add(&fp("Tickets"));
    let short = w.chat("short", &json!({}));
    let long = w.chat("long", &json!({}));
    let looked = w.chat("looked", &json!({}));
    let slow = w.chat("slow", &json!({ "readyMs": 6000 }));

    let ended = async |chat: &Chat, last_use: Instant| {
        until(&format!("{} is ended", chat.id), LONG, || {
            !w.is_alive(chat.one_run().pid)
        })
        .await;
        let ran = last_use.elapsed();
        assert!(ran >= idle, "{}: ended after {ran:?}", chat.id);
    };
    let after_a_call = async {
        let last = Instant::now();
        let _ = text(w.call(&short, &id, json!({})).await);
        ended(&short, last).await;
        let _ = text(w.call(&short, &id, json!({})).await);
        assert_eq!(short.runs().len(), 2, "the next use starts a new one");
    };
    let after_a_long_call = async {
        let called = Instant::now();
        let input = json!({ "number": 1, "do": "sleep", "ms": 7000 });
        assert_eq!(text(w.call(&long, &id, input).await), "issue 1");
        ended(&long, called + secs(7)).await;
    };
    let after_a_lookup = async {
        let _ = text(w.call(&looked, &id, json!({})).await);
        tokio::time::sleep(secs(2)).await;
        let last = Instant::now();
        let _ = w.names(&looked, &id).await.expect("a list");
        ended(&looked, last).await;
    };
    let after_a_slow_start = async {
        let _ = text(w.call(&slow, &id, json!({})).await);
        let _ = slow.one_run();
    };
    tokio::join!(
        after_a_call,
        after_a_long_call,
        after_a_lookup,
        after_a_slow_start
    );
}

/// T-MCP2-08: a program doesn't end between `prepare` and `send`, and may when the prepared call is dropped.
#[tokio::test]
async fn t08_prepared_is_a_use() {
    let idle = secs(2);
    let w = World::with("t08b", Limits { idle, ..limits() });
    let chat = w.chat("ch1", &json!({}));
    let id = w.add(&fp("Tickets"));
    let who = chat.who("task-1");
    let shown = w.card(&who, &id, "read_issue").await.expect("a card");
    let ready = w.con.prepare(&who, &id, &shown).await.expect("ready");
    tokio::time::sleep(secs(5)).await;
    let sent = ready.send(object(json!({ "number": 4 }))).await;
    assert_eq!(text(sent), "issue 4");
    let ready = w.con.prepare(&who, &id, &shown).await.expect("ready");
    drop(ready);
    until("it ends after its idle time", LONG, || {
        w.processes().is_empty()
    })
    .await;
}

/// T-MCP2-10: a program that ends before it is ready is tried once for each use, with its exit code.
#[tokio::test]
async fn t10_ends_right_after_every_start() {
    let w = World::new("t10");
    let chat = w.chat("ch1", &json!({ "exit": 7 }));
    let id = w.add(&fp("Tickets"));
    for starts in 1..=3 {
        let e = w.call(&chat, &id, json!({})).await.expect_err("a failure");
        let Fault::StartFailed { code, .. } = &e.fault else {
            panic!("{e:?}")
        };
        assert_eq!((*code, e.may_have_run), (Some(7), false));
        assert!(e.fault.sentence("Tickets").contains('7'), "{e:?}");
        assert_eq!(chat.runs().len(), starts, "svapna starts nothing by itself");
    }
    w.all_gone("after the failures").await;
    assert_eq!(w.failure(&id), Some(Kind::StartFailed));
}

/// T-MCP2-10: a program that ends in the middle of a call may have done it, and the next use starts a new one.
#[tokio::test]
async fn t10_ends_during_a_call() {
    let w = World::new("t10b");
    let chat = w.chat("ch1", &json!({}));
    let id = w.add(&fp("Tickets"));
    let died = w.call(&chat, &id, json!({ "do": "exit" })).await;
    let CallFailure {
        fault,
        may_have_run,
    } = died.expect_err("a failure");
    assert!(may_have_run);
    assert!(
        matches!(fault, Fault::EndedByItself { code: Some(3), .. }),
        "{fault:?}"
    );
    assert_eq!((chat.runs().len(), chat.sent()), (1, 1));
    let _ = text(w.call(&chat, &id, json!({})).await);
    assert_eq!((chat.runs().len(), chat.sent()), (2, 2));
}

/// T-MCP2-10: after a program ended between two calls, the next use starts a new one.
#[tokio::test]
async fn t10_ends_between_two_calls() {
    let w = World::new("t10c");
    let chat = w.chat("ch1", &json!({ "exitAfterListMs": 0 }));
    let id = w.add(&fp("Tickets"));
    let _ = w.names(&chat, &id).await.expect("a list");
    w.all_gone("the first program").await;
    // The end of the pipe has to reach the library too.
    tokio::time::sleep(secs(1)).await;
    chat.plan(&json!({}));
    let next = w.call(&chat, &id, json!({ "number": 2 })).await;
    assert_eq!(text(next), "issue 2");
    assert_eq!((chat.runs().len(), chat.sent()), (2, 1));
}

/// T-MCP2-11: what isn't there or is no program can't start, and says so.
#[tokio::test]
async fn t11_not_there() {
    let w = World::new("t11");
    let chat = w.chat("ch1", &json!({}));
    let text_file = chat.reports.join("text.exe");
    std::fs::write(&text_file, "this is no program").expect("a file");
    for command in ["no-such-tool-7", &text_file.display().to_string()] {
        let id = w.add(&program(command_name(command), command, Vec::new(), &[]));
        let not = Fault::NotInstalled {
            command: command.to_owned(),
        };
        assert!(not.sentence("Tickets").contains(command));
        let called = w.call(&chat, &id, json!({})).await;
        assert_eq!(called, Err(CallFailure::unsent(not)));
        assert_eq!(w.failure(&id), Some(Kind::NotInstalled));
    }
}

fn command_name(command: &str) -> &str {
    command.rsplit('\\').next().unwrap_or(command)
}

/// T-MCP2-11: the last lines of a failed start stand apart from svapna's sentence, without the key and without control characters.
#[tokio::test]
async fn t11_the_last_words() {
    let w = World::new("t11b");
    let exe = fp_exe().display().to_string();
    let id = w.add(&program("Tickets", &exe, Vec::new(), &[("TOKEN", KEY)]));
    let long = format!("{}\nthe very last line é", "x".repeat(20_000));
    let bad = format!("\u{1b}[31mbad token {KEY}\u{1b}[0m\u{7}\r\ngo away\r\n");
    for (row, errors) in [("short", bad), ("long", long)] {
        let chat = w.chat(row, &json!({ "exit": 1, "errors": errors }));
        let e = w.call(&chat, &id, json!({})).await.expect_err(row);
        assert_eq!(e.fault.kind(), Kind::StartFailed, "{row}: {e:?}");
        let said = e.fault.server_text().expect(row).to_owned();
        assert!(!said.contains(KEY), "{row}: the key is shown");
        assert!(said.chars().count() <= MAX_SERVER_TEXT_CHARS, "{row}");
        assert!(
            !said.chars().any(|c| c.is_control() && c != '\n'),
            "{row}: {said:?}"
        );
        let sentence = e.fault.sentence("Tickets");
        assert!(!sentence.contains("go away"), "{row}: {sentence}");
        if row == "short" {
            assert!(said.starts_with("bad token ["), "{said:?}");
            assert!(said.ends_with("]\ngo away"), "{said:?}");
        } else {
            assert!(said.ends_with("xx\nthe very last line é"), "{row}");
        }
        w.swept(KEY, &[&words(&e.fault)]);
    }
}

fn times(first_start: Duration, start: Duration) -> Limits {
    Limits {
        first_start,
        start,
        ..limits()
    }
}

/// T-MCP2-12: a first start gets the long time and a later one the short time; a first start that timed out is still a first one.
#[tokio::test]
async fn t12_slow_starts() {
    let w = World::with("t12", times(secs(40), secs(5)));
    let slow = json!({ "readyMs": 8000 });
    let id = w.add(&fp("Tickets"));
    let one = w.chat("ch1", &slow);
    let first = w.call(&one, &id, json!({ "number": 1 })).await;
    assert_eq!(text(first), "issue 1", "slower than a later start may be");

    let two = w.chat("ch2", &slow);
    let late = w.call(&two, &id, json!({})).await;
    let timed_out = Fault::StartTimedOut {
        seconds: 5,
        may_download: false,
    };
    assert_eq!(late, Err(CallFailure::unsent(timed_out)));
    until("the slow one is gone", GONE, || {
        !w.is_alive(two.one_run().pid)
    })
    .await;
    assert_eq!(w.failure(&id), Some(Kind::StartTimedOut));
    let three = w.chat("ch3", &json!({}));
    let known = w.names(&three, &id).await.expect("the older list stays");
    assert_eq!((known.len(), three.runs().len()), (3, 0));
}

/// T-MCP2-12: a program that says nothing, or never gives its list, is ended at the first start's time, and the next try has as much.
#[tokio::test]
async fn t12_silent_starts() {
    let w = World::with("t12b", times(secs(6), secs(1)));
    let timed_out = Fault::StartTimedOut {
        seconds: 6,
        may_download: true,
    };
    let sentence = timed_out.sentence("Tickets");
    assert!(sentence.contains("download"), "{sentence}");
    let rows = [
        ("silent", json!({ "era": "silent" })),
        ("no list", json!({ "list": "never" })),
    ];
    for (row, plan) in rows {
        let id = w.add(&program(row, &fp_exe().display().to_string(), vec![], &[]));
        let chat = w.chat(row, &plan);
        let late = w.call(&chat, &id, json!({})).await;
        let want = CallFailure::unsent(timed_out.clone());
        assert_eq!(late, Err(want), "{row}");
        assert_eq!(chat.runs().len(), 1, "{row}");
        assert_eq!(w.failure(&id), Some(Kind::StartTimedOut), "{row}");
        // A saved failure is no list, so a lookup starts the program again, with the long time.
        let looked = w.names(&chat, &id).await;
        assert_eq!(looked, Err(timed_out.clone()), "{row}");
        assert_eq!(chat.runs().len(), 2, "{row}");
        w.all_gone(row).await;
        assert_eq!(chat.sent(), 0, "{row}");
    }
}

/// T-MCP2-56: the time a start has begins when the gate has answered.
#[tokio::test]
async fn t56_the_gate_takes_its_time() {
    let w = World::with("t56", times(secs(10), secs(10)));
    let mut chat = w.chat("ch1", &json!({}));
    let file = chat.put("server.js", "one").display().to_string();
    let exe = fp_exe().display().to_string();
    let id = w.add(&program("Tickets", &exe, vec![plain(&file)], &[]));
    chat.slow_gate(secs(14));
    let answer = w.call(&chat, &id, json!({ "number": 1 })).await;
    assert_eq!(text(answer), "issue 1");
    assert_eq!(chat.asked().len(), 1);
    let _ = chat.one_run();
}

/// T-MCP2-12: the end of the chat ends a start that waits, and nothing of it is left when `end_chat` returns.
#[tokio::test]
async fn t12_ended_while_it_starts() {
    let w = World::new("t12c");
    let id = w.add(&fp("Tickets"));
    let plan = json!({ "era": "silent", "bye": 1500 });
    let chat = w.chat("ch1", &plan);
    let ending = async {
        until("FP was asked", LONG, || chat.heard("server/discover") == 1).await;
        w.con.end_chat(&chat.id).await;
        assert!(!w.is_alive(chat.one_run().pid), "gone when it returns");
    };
    let (called, ()) = tokio::join!(w.call(&chat, &id, json!({})), ending);
    assert_eq!(called, Err(CallFailure::unsent(Fault::Stopped)));
    assert_eq!(chat.said_bye(), 0, "a start gets no time to leave");
    assert_eq!(w.state(&id), None, "the user's own stop is no failure");
}

/// T-MCP2-13: noise between the messages changes no result.
#[tokio::test]
async fn t13_untidy_output() {
    let w = World::new("t13");
    let banner = "Starting the tool server...\nready";
    let chat = w.chat("ch1", &json!({ "banner": banner }));
    let id = w.add(&fp("Tickets"));
    for (n, how) in ["", "junk", "flood", "pieces", "stranger", "twice", ""]
        .into_iter()
        .enumerate()
    {
        let answer = w.call(&chat, &id, json!({ "number": n, "do": how })).await;
        assert_eq!(text(answer), format!("issue {n}"), "{how}");
    }
    let _ = chat.one_run();
}

/// T-MCP2-13, 47: an answer over 8 MB is an error, and the program ends without the time to leave.
#[tokio::test]
async fn t13_an_answer_that_is_too_large() {
    let w = World::new("t13b");
    let chat = w.chat("ch1", &json!({ "bye": 1500 }));
    let id = w.add(&fp("Tickets"));
    let large = w.call(&chat, &id, json!({ "do": "large" })).await;
    let e = large.expect_err("9 MB");
    assert_eq!(e.fault, Fault::TooLarge { limit_mb: 8 });
    assert!(e.may_have_run);
    w.all_gone("after a broken limit").await;
    assert_eq!(chat.said_bye(), 0, "no time to leave");
    let _ = text(w.call(&chat, &id, json!({})).await);
    assert_eq!(chat.runs().len(), 2);
}

/// T-MCP2-13: a line that never ends is cut by the call's time or the size.
#[tokio::test]
async fn t13_a_line_without_end() {
    let call = secs(5);
    let w = World::with("t13c", Limits { call, ..limits() });
    let chat = w.chat("ch1", &json!({}));
    let id = w.add(&fp("Tickets"));
    let (kind, may_have_run) = failed(w.call(&chat, &id, json!({ "do": "endless" })).await);
    assert!(
        [Kind::CallTimedOut, Kind::TooLarge].contains(&kind),
        "{kind:?}"
    );
    assert!(may_have_run);
    w.con.end_chat(&chat.id).await;
    w.assert_nothing_runs("after the end of the chat");
}

/// T-MCP2-13: a server's error is its own words, and a call that takes too long is cut.
#[tokio::test]
async fn t13_errors_and_the_calls_time() {
    let call = secs(3);
    let w = World::with("t13d", Limits { call, ..limits() });
    let chat = w.chat("ch1", &json!({}));
    let id = w.add(&fp("Tickets"));
    let input: Value = json!({ "do": "error", "text": "no such issue" });
    let e = w.call(&chat, &id, input).await.expect_err("an error");
    assert_eq!(e.fault.server_text(), Some("no such issue"));
    assert_eq!((e.fault.kind(), e.may_have_run), (Kind::ServerSaid, false));
    assert!(!e.fault.sentence("Tickets").contains("no such issue"));
    let slow = json!({ "do": "sleep", "ms": 60_000 });
    let e = w.call(&chat, &id, slow).await.expect_err("too slow");
    assert_eq!(e.fault, Fault::CallTimedOut { seconds: 3 });
    assert!(e.may_have_run);
}
