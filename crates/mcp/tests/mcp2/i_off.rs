//! Off, removed, changed, side by side, and the checks before a call: T-MCP2-29, 30, 35, 43 and 49.

use std::time::Duration;

use futures_util::future::join_all;
use serde_json::json;
use svapna_mcp::{Fault, Limits, Shown, Who};
use svapna_protocol::{NewToolServer, ToolServerFaultKind as Kind};

use crate::fs::{Flag, Fs, Step, text_answer};
use crate::h::*;
use crate::h1::{KEY, KEY2, pa, pb, plain, program, service};

/// What happens to an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Off,
    Removed,
    Edited,
}

const CHANGES: [Change; 3] = [Change::Off, Change::Removed, Change::Edited];

fn make(w: &World, id: &str, change: Change, edited: &NewToolServer) {
    match change {
        Change::Off => w.book.set_on(id, false).expect("off"),
        Change::Removed => w.book.remove(id).expect("removed"),
        Change::Edited => w.edit(id, edited),
    }
}

/// FP with one argument, so that its runs can be told from another's.
fn marked(name: &str, mark: &str) -> NewToolServer {
    let exe = fp_exe().display().to_string();
    program(name, &exe, vec![plain(mark)], &[])
}

fn runs_of(chat: &Chat, mark: &str) -> Vec<Run> {
    let mut runs = chat.runs();
    runs.retain(|run| run.args == [mark]);
    runs
}

/// T-MCP2-29 a: off, removed or changed holds for the next use at once, before `recheck` too.
#[tokio::test]
async fn t29_at_once() {
    for change in CHANGES {
        let w = World::new("t29");
        let fs = Fs::new();
        let chat = w.chat("ch1", &json!({}));
        let who = chat.who("task-1");
        let servers = [
            (marked("Tickets", "old"), marked("Tickets", "new")),
            (
                service("GitHub", &fs.url(), Some(KEY)),
                service("GitHub", &fs.url(), Some(KEY2)),
            ),
        ];
        for (server, edited) in servers {
            let row = format!("{change:?}, {}", server.name);
            let id = w.add(&server);
            let shown = w.card(&who, &id, "read_issue").await.expect(&row);
            let (runs, requests) = (chat.runs().len(), fs.seen().len());
            make(&w, &id, change, &edited);
            let want = if change == Change::Edited {
                Fault::ChangedWhileWaiting
            } else {
                Fault::OffOrGone
            };
            for rechecked in [false, true] {
                let row = format!("{row}, rechecked: {rechecked}");
                if rechecked {
                    w.con.recheck().await;
                }
                let ready = w.con.prepare(&who, &id, &shown).await;
                assert_eq!(ready.expect_err(&row), want, "{row}");
                if change != Change::Edited {
                    let looked = w.names(&chat, &id).await;
                    assert_eq!(looked, Err(Fault::OffOrGone), "{row}");
                }
                assert_eq!(chat.runs().len(), runs, "{row}");
                assert_eq!(fs.seen().len(), requests, "{row}");
            }
            w.assert_nothing_runs(&row);
            assert_eq!((chat.sent(), fs.sent()), (0, 0), "{row}");
        }
    }
}

/// T-MCP2-29 c: a running call of a service ends with its entry, and may have run.
#[tokio::test]
async fn t29_during_a_call() {
    for change in CHANGES {
        let w = World::new("t29c");
        let (fs, release) = (Fs::new(), Flag::default());
        let chat = w.chat("ch1", &json!({}));
        let id = w.add(&service("GitHub", &fs.url(), Some(KEY)));
        let flag = release.clone();
        fs.on("tools/call", move |_| vec![Step::Until(flag.clone())]);
        let changing = async {
            until("the call reached FS", LONG, || fs.sent() == 1).await;
            make(&w, &id, change, &service("GitHub", &fs.url(), Some(KEY2)));
            w.con.recheck().await;
        };
        let (called, ()) = tokio::join!(w.call(&chat, &id, json!({})), changing);
        assert_eq!(failed(called), (Kind::OffOrGone, true), "{change:?}");
        release.set();
        assert_eq!(fs.sent(), 1, "{change:?}");
    }
}

/// T-MCP2-30: 20 calls of each of two chats get their own answers, and the end of one chat leaves the other's alone.
#[tokio::test]
async fn t30_two_chats_on_one_service() {
    let w = World::new("t30");
    let (fs, release) = (Fs::new(), Flag::default());
    let (one, two) = (w.chat("ch1", &json!({})), w.chat("ch2", &json!({})));
    let id = w.add(&service("GitHub", &fs.url(), None));
    for chat in [&one, &two] {
        let _ = w.names(chat, &id).await.expect("a list");
    }
    let flag = release.clone();
    fs.on("tools/call", move |seen| {
        let number = seen.input()["number"].as_u64().expect("a number");
        // Later calls are answered first; the odd ones of the first chat wait for the test.
        let wait = if number < 100 && number % 2 == 1 {
            Step::Until(flag.clone())
        } else {
            Step::Wait(Duration::from_millis(400 - number % 100 * 20))
        };
        let mut reply = vec![wait];
        reply.extend(text_answer(seen, &format!("issue {number}")));
        reply
    });
    let ones = join_all((0..20).map(|n| w.call(&one, &id, json!({ "number": n }))));
    let twos = join_all((100..120).map(|n| w.call(&two, &id, json!({ "number": n }))));
    let ending = async {
        until("every call reached FS", LONG, || fs.sent() == 40).await;
        w.con.end_chat(&one.id).await;
        release.set();
    };
    let (ones, twos, ()) = tokio::join!(ones, twos, ending);
    for (n, outcome) in ones.into_iter().enumerate() {
        if n % 2 == 0 && outcome.is_ok() {
            assert_eq!(text(outcome), format!("issue {n}"));
        } else {
            assert_eq!(failed(outcome), (Kind::Stopped, true), "call {n}");
        }
    }
    for (n, outcome) in twos.into_iter().enumerate() {
        assert_eq!(text(outcome), format!("issue {}", n + 100));
    }
    assert_eq!(fs.sent(), 40, "none was sent again");
}

/// T-MCP2-35: `recheck` ends the connections of a changed entry in every chat, and no other.
#[tokio::test]
async fn t35_only_what_changed() {
    let w = World::new("t35");
    let (first, second) = (Fs::new(), Fs::new());
    let programs = [w.add(&marked("One", "one")), w.add(&marked("Two", "two"))];
    let services = [
        w.add(&service("First", &first.url(), Some(KEY))),
        w.add(&service("Second", &second.url(), Some(KEY))),
    ];
    let chats = [w.chat("ch1", &json!({})), w.chat("ch2", &json!({}))];
    let use_all = async || {
        for chat in &chats {
            for id in programs.iter().chain(&services) {
                let _ = text(w.call(chat, id, json!({})).await);
            }
        }
    };
    let starts = |mark: &str| chats.each_ref().map(|chat| runs_of(chat, mark).len());
    let lists = || [&first, &second].map(|fs| fs.count("tools/list"));

    use_all().await;
    w.con.recheck().await;
    use_all().await;
    assert_eq!((starts("one"), starts("two")), ([1, 1], [1, 1]));
    assert_eq!(lists(), [2, 2], "nothing changed, nothing ended");

    w.book.set_on(&programs[0], false).expect("off");
    w.edit(&services[0], &service("First", &first.url(), Some(KEY2)));
    w.con.recheck().await;
    for chat in &chats {
        assert!(!w.is_alive(runs_of(chat, "one")[0].pid), "{}", chat.id);
        assert!(w.is_alive(runs_of(chat, "two")[0].pid), "{}", chat.id);
    }
    w.book.set_on(&programs[0], true).expect("on");
    use_all().await;
    assert_eq!((starts("one"), starts("two")), ([2, 2], [1, 1]));
    assert_eq!(lists(), [4, 2], "only the changed one is asked anew");
}

/// T-MCP2-35: a server that is taken out of a chat's project ends there.
#[tokio::test]
async fn t35_out_of_the_project() {
    let w = World::new("t35b");
    let project = pb();
    let mut server = fp("Tickets");
    server.all_projects = true;
    let id = w.add(&server);
    let chat = w.chat("ch1", &json!({}));
    let who = Who {
        project: &project,
        ..chat.who("task-1")
    };
    let used = w.call_as(&who, &id, "read_issue", json!({})).await;
    let _ = text(used);
    server.all_projects = false;
    w.edit(&id, &server);
    w.con.recheck().await;
    assert!(!w.is_alive(chat.one_run().pid));
    let gone = w.names_as(&who, &id).await;
    assert_eq!(gone, Err(Fault::OffOrGone));
    let _ = chat.one_run();
}

/// T-MCP2-43: what is checked before a call, in its order, and that a failed check opens nothing.
#[tokio::test]
async fn t43_the_order_of_the_checks() {
    let w = World::new("t43");
    let fs = Fs::new();
    let chat = w.chat("ch1", &json!({}));
    let who = chat.who("task-1");
    let project = pb();
    let elsewhere = Who {
        project: &project,
        ..who
    };
    let id = w.add(&service("GitHub", &fs.url(), None));
    let shown = |fingerprint: &str, tool: &str| Shown {
        fingerprint: fingerprint.to_owned(),
        tool: tool.to_owned(),
        version: "another".to_owned(),
    };
    let now = w.fingerprint(&id);
    let old = shown("an old one", "no_such_tool");
    let other = w.con.prepare(&elsewhere, &id, &shown(&now, "x")).await;
    assert_eq!(other.expect_err("not its server"), Fault::OffOrGone);
    let changed = w.con.prepare(&who, &id, &old).await;
    assert_eq!(changed.expect_err("changed"), Fault::ChangedWhileWaiting);
    w.book.set_on(&id, false).expect("off");
    let off = w.con.prepare(&who, &id, &old).await;
    assert_eq!(off.expect_err("off"), Fault::OffOrGone);
    fs.assert_untouched("the first three checks");

    w.book.set_on(&id, true).expect("on");
    let now = w.fingerprint(&id);
    let unknown = w.con.prepare(&who, &id, &shown(&now, "no_such_tool")).await;
    let want = Fault::UnknownTool {
        tool: "no_such_tool".to_owned(),
    };
    assert_eq!(unknown.expect_err("no such tool"), want);
    let other = w.con.prepare(&who, &id, &shown(&now, "read_issue")).await;
    assert_eq!(other.expect_err("another"), Fault::ChangedWhileWaiting);
    assert_eq!(fs.sent(), 0);
    assert_eq!(w.con.refresh(&pa(), &id).await, Ok(()));
}

/// T-MCP2-49: the times the user gets.
#[test]
fn t49_the_normal_limits() {
    let normal = Limits::default();
    let times = [normal.first_start, normal.start, normal.call, normal.idle];
    assert_eq!(times.map(|time| time.as_secs()), [180, 30, 300, 600]);
}
