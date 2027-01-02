//! A sign-in in use: the token on each request, renewals, a 401, a 403, and what is blanked out. T-MCP6-24 to 27, 29 to 33, 61, 62 and 65.

use std::fmt::Debug;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use serde_json::{Value, json};
use svapna_mcp::{CallFailure, Fault, Limits, ToolResult, blank_out};
use svapna_protocol::{
    NewToolServer, Secret, ToolServerFaultKind as Kind, ToolServerSignInFaultKind as Why,
    ToolServerSignInState as State,
};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

use crate::env::entered;
use crate::fa::*;
use crate::fs::{
    Era, Flag, Fs, Reply, Seen, Step, answer, error, event, good, moved, page, plain_tool, stream,
    text_answer, text_page, tool_list,
};
use crate::h::{failed, lock, text};
use crate::h1::{KEY, service, service_with, value, with_headers};
use crate::p::*;

const TEAM: &str = "MARK-team-of-the-header";

fn bearer(n: usize) -> String {
    format!("Bearer {}", at(n))
}

/// A list in pages of one tool each.
fn in_pages(seen: &Seen) -> Reply {
    let names = ["read_issue", "post_comment", "delete_repo"];
    let cursor = seen.body["params"]["cursor"].as_str().unwrap_or("0");
    let at: usize = cursor.parse().expect("a cursor of FS");
    let mut list = tool_list(&json!([plain_tool(names[at])]));
    if at + 1 < names.len() {
        list["nextCursor"] = json!((at + 1).to_string());
    }
    answer(seen, list)
}

/// T-MCP6-24: each request carries the newest token once, in pages, calls and streams, also on a connection that began with an older one; the further header goes along and never to FA.
#[tokio::test]
async fn s24_on_each_request() {
    let p = P::new("s24");
    let site = Site::new();
    site.on("tools/list", in_pages);
    let plain = service("Wiki", &site.url(), None);
    let id = p.add(&with_headers(plain, vec![entered("X-Team", TEAM)]));
    p.sign(&site, &id).await;
    let before = site.uses().len();
    assert_eq!(p.look("ch1", &id).await, Ok(3));
    assert_eq!(text(p.call("ch1", &id).await), "issue 1");
    site.on("tools/call", |seen| {
        let result = json!({ "content": [{ "type": "text", "text": "streamed" }] });
        vec![stream(), event(&good(seen, result))]
    });
    assert_eq!(text(p.call("ch1", &id).await), "streamed");
    let middle = site.uses().len();
    p.clock.on(3_590);
    let discovers = site.fs.count("server/discover");
    assert_eq!(text(p.call("ch1", &id).await), "streamed");
    assert_eq!(site.fs.count("server/discover"), discovers, "the same one");
    let tokens = site.tokens();
    assert!(tokens[before..middle].iter().all(|one| *one == bearer(1)));
    assert!(tokens[middle..].iter().all(|one| *one == bearer(2)));
    for seen in site.uses() {
        assert_eq!(seen.header("x-team"), Some(TEAM));
    }
    for seen in site.fa.door.seen() {
        let all = format!("{} {}", seen.head, seen.raw);
        assert!(!all.contains(TEAM) && !all.contains(&at(1)), "{all}");
    }
    site.fa.assert_strict();
}

/// T-MCP6-24: a service of the older protocol gets the token on each request of its session, the one that ends it included.
#[tokio::test]
async fn s24_an_older_service() {
    let p = P::new("s24b");
    let site = Site::of("/mcp", Era::OldSession);
    let id = p.add_site("Wiki", &site);
    p.sign(&site, &id).await;
    let before = site.uses().len();
    assert_eq!(text(p.call("ch1", &id).await), "issue 1");
    p.con.end_task("ch1").await;
    p.wait("the session ends", || {
        let uses = site.uses();
        uses[before..].iter().any(|seen| seen.verb == "DELETE")
    })
    .await;
    assert!(site.tokens()[before..].iter().all(|own| *own == bearer(1)));
}

/// T-MCP6-24: a redirect to another path of the same address keeps the token; another port gets nothing.
#[tokio::test]
async fn s24_redirects() {
    let p = P::new("s24c");
    let other = Fs::new();
    let (site, id) = p.signed("Wiki").await;
    let usual = site.answers();
    site.on("server/discover", move |seen| {
        if seen.path == "/mcp" {
            moved(307, "/v2/mcp")
        } else {
            usual(seen)
        }
    });
    let before = site.uses().len();
    assert_eq!(text(p.call("ch1", &id).await), "issue 1");
    let uses = site.uses();
    assert!(uses[before..].iter().any(|seen| seen.path == "/v2/mcp"));
    assert!(site.tokens()[before..].iter().all(|own| *own == bearer(1)));
    let far = other.url();
    site.on("server/discover", move |_| moved(307, &far));
    let called = failed(p.call("ch2", &id).await);
    assert_eq!(called, (Kind::MovedTo, false));
    other.assert_untouched("a redirect");
}

/// A life, and the renewals after so many seconds.
type Life = (Option<u64>, [(u64, usize); 3]);

/// T-MCP6-25: a token is renewed with less than 30 seconds left, or less than half its life when that is shorter, and only when a request goes out.
#[tokio::test]
async fn s25_when_it_is_renewed() {
    // The life, and after how many seconds a use renews it or doesn't.
    let rows: [Life; 3] = [
        (Some(3_600), [(3_569, 0), (3_570, 0), (3_571, 1)]),
        (Some(40), [(19, 0), (20, 0), (21, 1)]),
        (None, [(1, 0), (86_400, 0), (315_360_000, 0)]),
    ];
    join_all(rows.map(|(life, uses)| async move {
        let p = P::new("s25");
        let site = Site::new();
        site.fa
            .gives(move |answer| answer["expires_in"] = json!(life));
        let id = p.add_site("Wiki", &site);
        p.sign(&site, &id).await;
        let mut now = 0;
        for (after, want) in uses {
            p.clock.on(after - now);
            now = after;
            assert_eq!(text(p.call("ch1", &id).await), "issue 1");
            assert_eq!(site.fa.count(Door::Renewal), want, "{life:?} {after}");
        }
    }))
    .await;
}

/// T-MCP6-25: a clock that is set back renews nothing, a day forward renews once at the next use and not before, and a token that is over already is used once for each request.
#[tokio::test]
async fn s25_odd_clocks() {
    let p = P::new("s25b");
    let (site, id) = p.signed("Wiki").await;
    p.clock.back(3_600);
    assert!(p.call("ch1", &id).await.is_ok());
    assert_eq!(site.fa.count(Door::Renewal), 0);
    p.clock.on(86_400);
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(site.fa.count(Door::Renewal), 0, "nobody asks without a use");
    site.fa.gives(|answer| answer["expires_in"] = json!(0));
    for n in 1..=3 {
        p.clock.on(1);
        let before = site.uses().len();
        assert!(p.call("ch1", &id).await.is_ok());
        assert_eq!(site.uses().len(), before + 1, "one request");
        assert_eq!(site.fa.count(Door::Renewal), n, "one for each");
        assert_eq!(site.tokens().last(), Some(&bearer(n + 1)));
    }
}

/// T-MCP6-26: ten requests of two chats make one renewal; a Stop ends the waiting of its chat and not the renewal; nothing else waits for it.
#[tokio::test]
async fn s26_one_renewal_for_all() {
    let p = P::new("s26");
    let (site, id) = p.signed("Wiki").await;
    let (calm, calm_id) = p.signed("Calm").await;
    for chat in ["ch1", "ch2"] {
        assert_eq!(p.look(chat, &id).await, Ok(2));
    }
    let hold = site.fa.holds(Door::Renewal);
    p.clock.on(3_601);
    let p = &p;
    let many = |chat: &'static str| {
        let id = id.clone();
        join_all((1..=5).map(move |n| {
            let id = id.clone();
            async move { p.call_with(chat, &id, n).await }
        }))
    };
    let before = site.fs.sent();
    let meanwhile = async {
        p.wait("FA has the renewal", || site.fa.count(Door::Renewal) == 1)
            .await;
        // The other nine are on their way to the same renewal; nothing tells when they are there.
        tokio::time::sleep(Duration::from_millis(300)).await;
        p.con.end_chat("ch1").await;
        assert_eq!(p.book.list(&p.project).servers.len(), 2);
        assert_eq!(text(p.call("ch3", &calm_id).await), "issue 1");
        p.set_on(&calm_id, false).await;
        assert_eq!(site.fs.sent(), before, "nothing of it is sent yet");
        hold.set();
    };
    let (stopped, others, ()) = tokio::join!(many("ch1"), many("ch2"), meanwhile);
    for one in stopped {
        assert_eq!(failed(one).0, Kind::Stopped);
    }
    assert_eq!(others.len(), 5);
    assert!(others.into_iter().all(|one| one.is_ok()));
    assert_eq!(site.fs.sent(), before + 5, "each once");
    assert!(p.call("ch1", &id).await.is_ok());
    assert_eq!(site.fa.count(Door::Renewal), 1);
    assert_eq!(site.tokens().last(), Some(&bearer(2)));
    assert_eq!(calm.fa.count(Door::Renewal), 1, "its own");
}

/// T-MCP6-26: when the time for connecting ends while FA holds a renewal back, that is `signInNotReached`, and the renewal goes on.
#[tokio::test]
async fn s26_the_time_to_connect_ends() {
    let limits = Limits {
        start: Duration::from_millis(500),
        ..Limits::default()
    };
    let p = P::with(
        "s26b",
        Opts {
            limits,
            ..Opts::default()
        },
    );
    let (site, id) = p.signed("Wiki").await;
    let hold = site.fa.holds(Door::Renewal);
    p.clock.on(3_601);
    assert_eq!(p.look("ch1", &id).await, Err(Fault::SignInNotReached));
    hold.set();
    p.wait("the renewed one is kept", || {
        p.both(&id)[1].as_ref().is_some_and(|kept| !kept.is_null())
    })
    .await;
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    assert_eq!(site.fa.count(Door::Renewal), 1);
}

/// T-MCP6-27: a renewal names the renewal token, the client and the same resource, and no rights; who signed in when and where stays, and so does the entry.
#[tokio::test]
async fn s27_what_it_sends_and_keeps() {
    let p = P::new("s27");
    let (site, id) = p.signed("Wiki").await;
    let (before, files, fingerprint) = (p.kept(&id), p.files(), p.fingerprint(&id));
    let text_of = "Bearer error=\"insufficient_scope\", scope=\"write\"";
    site.on("tools/call", move |_| {
        page(403, &[("www-authenticate", text_of)], "text/plain", "")
    });
    assert!(p.call("ch1", &id).await.is_err());
    p.clock.on(3_590);
    assert!(p.call("ch1", &id).await.is_err());
    let mut sent = site.fa.last(Door::Renewal);
    sent.sort();
    let want = [
        ("client_id", "app-1".to_owned()),
        ("grant_type", "refresh_token".to_owned()),
        ("refresh_token", rt(1)),
        ("resource", site.url()),
    ];
    assert_eq!(sent, want.map(|(name, value)| (name.to_owned(), value)));
    let after = p.kept(&id);
    for name in ["address", "host", "issuer", "client", "asked", "signedInAt"] {
        assert_eq!(after[name], before[name], "{name}");
    }
    assert_eq!(after["number"], 2);
    assert_eq!((p.files(), p.fingerprint(&id)), (files, fingerprint));
}

/// How FA ends a renewal.
struct Ending {
    name: &'static str,
    reply: Reply,
    /// Whether FA has used up the old renewal token by then.
    spends: bool,
}

/// Two uses of a sign-in whose renewal ends so, when it began by the clock with ten seconds left, after the token's end, or by a 401.
async fn ends(p: &P, n: usize, ending: &Ending, began: &str, is_over: bool) {
    let name = format!("{} {began}", ending.name);
    let (site, id) = p.signed(&format!("Row {n} {began}")).await;
    for chat in ["ch1", "ch2"] {
        assert_eq!(p.look(chat, &id).await, Ok(2), "{name}");
    }
    let hold = Flag::default();
    let reply = held(&hold, ending.reply.clone());
    if ending.spends {
        site.fa.after(Door::Renewal, move |_, _| reply.clone());
    } else {
        site.fa.instead(Door::Renewal, move |_| reply.clone());
    }
    match began {
        "by a 401" => site.fa.spoils(),
        _ => p.clock.on(if began == "early" { 3_590 } else { 3_601 }),
    }
    let (kept, sent) = (p.kept(&id), site.fs.sent());
    let releasing = async {
        p.wait("FA is asked", || {
            let are_out = began != "by a 401" || site.fs.sent() == sent + 2;
            are_out && site.fa.count(Door::Renewal) == 1
        })
        .await;
        // The second one joins meanwhile.
        tokio::time::sleep(Duration::from_millis(20)).await;
        hold.set();
    };
    let (one, two, ()) = tokio::join!(p.call("ch1", &id), p.call("ch2", &id), releasing);
    let asked = site.fa.count(Door::Renewal);
    assert!((1..=2).contains(&asked), "{name}: {asked}");
    for outcome in [one, two] {
        let want = match (is_over, began) {
            (true, _) => Kind::SignInAgain,
            (false, "early") => {
                assert_eq!(text(outcome), "issue 1", "{name}");
                continue;
            }
            (false, _) => Kind::SignInNotReached,
        };
        assert_eq!(failed(outcome), (want, false), "{name}");
    }
    let went_out = if began == "by a 401" || (began == "early" && !is_over) {
        2
    } else {
        0
    };
    assert_eq!(site.fs.sent(), sent + went_out, "{name}: never twice");
    if !is_over {
        assert_eq!(p.kept(&id), kept, "{name}");
        return;
    }
    let left = p.kept(&id);
    assert_eq!(left["tokens"], Value::Null, "{name}");
    let forgets = ending.name != "invalid_grant";
    assert_eq!(left["client"].is_null(), forgets, "{name}");
    assert_eq!(p.state(&id), Some(State::Again), "{name}");
    let before = (site.uses().len(), site.fa.door.seen().len());
    assert_eq!(failed(p.call("ch3", &id).await), (Kind::SignInAgain, false));
    let after = (site.uses().len(), site.fa.door.seen().len());
    assert_eq!(after, before, "{name}: nobody is asked");
}

fn ending(name: &'static str, reply: Reply) -> Ending {
    Ending {
        name,
        reply,
        spends: false,
    }
}

async fn all_end(label: &str, endings: &[Ending], is_over: bool) {
    let begins = ["early", "after its end", "by a 401"];
    join_all(begins.map(|began| async move {
        let p = P::new(label);
        // One after another, since they share the clock.
        for (n, one) in endings.iter().enumerate() {
            ends(&p, n, one, began, is_over).await;
        }
    }))
    .await;
}

/// T-MCP6-29: only a clear refusal by the standard ends a sign-in; the registration goes with the two that say so.
#[tokio::test]
async fn s29_it_is_over() {
    let rows = [
        ending("invalid_grant", refusal(400, "invalid_grant", "MARK")),
        ending("invalid_client", refusal(401, "invalid_client", "MARK")),
        ending(
            "unauthorized_client",
            refusal(400, "unauthorized_client", "MARK"),
        ),
    ];
    all_end("s29", &rows, true).await;
}

/// T-MCP6-29: any other answer leaves the sign-in as it is.
#[tokio::test]
async fn s29_any_other_refusal() {
    let rows = [
        ending("invalid_request", refusal(400, "invalid_request", "MARK")),
        ending("429", text_page(429, "")),
        ending("500", refusal(500, "invalid_grant", "MARK")),
        ending("403", refusal(403, "invalid_grant", "MARK")),
    ];
    all_end("s29b", &rows, false).await;
}

/// T-MCP6-29: the same for what is no refusal at all.
#[tokio::test]
async fn s29_no_answer() {
    let rows = [
        ending("200", refusal(200, "invalid_grant", "MARK")),
        ending("plain text", text_page(400, "invalid_grant")),
        ending("hangs up", Vec::new()),
        Ending {
            spends: true,
            ..ending("breaks off", broken())
        },
    ];
    all_end("s29c", &rows, false).await;
}

/// T-MCP6-29 and 4: when the answer broke off after FA had used the renewal token up, the next try ends in `again`, and no token goes out twice.
#[tokio::test]
async fn s29_used_up() {
    let p = P::new("s29d");
    let (site, id) = p.signed("Wiki").await;
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    site.fa.after(Door::Renewal, |_, _| broken());
    p.clock.on(3_601);
    let called = failed(p.call("ch1", &id).await);
    assert_eq!(called, (Kind::SignInNotReached, false));
    site.fa.as_usual(Door::Renewal);
    for _ in 0..2 {
        let called = failed(p.call("ch1", &id).await);
        assert_eq!(called, (Kind::SignInAgain, false));
    }
    assert_eq!(site.fa.count(Door::Renewal), 2, "no third try");
    assert_eq!(p.state(&id), Some(State::Again));
}

/// T-MCP6-29: each request that waited goes by its own reason, the clock or a 401.
#[tokio::test]
async fn s29_two_reasons() {
    let p = P::new("s29e");
    let (site, id) = p.signed("Wiki").await;
    for chat in ["ch1", "ch2"] {
        assert_eq!(p.look(chat, &id).await, Ok(2));
    }
    let hold = Flag::default();
    let (own, answers) = (hold.clone(), site.answers());
    site.fs.on("tools/call", move |seen| {
        if seen.input()["number"] == 1 {
            held(&own, text_page(401, ""))
        } else {
            answers(seen)
        }
    });
    let back = Flag::default();
    let own = back.clone();
    site.fa.instead(Door::Renewal, move |_| {
        held(&own, refusal(500, "server_error", ""))
    });
    let releasing = async {
        p.wait("the first call is out", || site.fs.sent() == 1)
            .await;
        p.clock.on(3_590);
    };
    let second = async {
        releasing.await;
        let freeing = async {
            p.wait("the clock's renewal", || site.fa.count(Door::Renewal) == 1)
                .await;
            hold.set();
            tokio::time::sleep(Duration::from_millis(60)).await;
            back.set();
        };
        tokio::join!(p.call_with("ch2", &id, 2), freeing).0
    };
    let (first, second) = tokio::join!(p.call_with("ch1", &id, 1), second);
    assert_eq!(failed(first), (Kind::SignInNotReached, false));
    assert_eq!(text(second), "issue 2");
    assert_eq!(site.fa.count(Door::Renewal), 1);
    assert_eq!(site.fs.sent(), 2, "the first isn't sent again");
}

/// T-MCP6-30: after a 401 and a renewal the same call goes out once more, and only then.
#[tokio::test]
async fn s30_once_more() {
    let p = P::new("s30");
    let (site, id) = p.signed("Wiki").await;
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    assert_eq!(p.look("ch2", &id).await, Ok(2));
    site.fa.spoils();
    assert_eq!(text(p.call_with("ch1", &id, 7).await), "issue 7");
    let mut calls = site.uses();
    calls.retain(|seen| seen.method() == "tools/call");
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].raw, calls[1].raw, "the same body to the byte");
    let tokens = calls.iter().map(|seen| seen.header("authorization"));
    let want = [bearer(1), bearer(2)];
    assert!(tokens.eq(want.iter().map(|one| Some(one.as_str()))));

    // Two chats whose calls both come back with a 401 for the same token.
    site.fa.spoils();
    let hold = site.fa.holds(Door::Renewal);
    let releasing = async {
        p.wait("both are out", || site.fs.sent() == 4).await;
        hold.set();
    };
    let (one, two, ()) = tokio::join!(p.call("ch1", &id), p.call("ch2", &id), releasing);
    assert_eq!((text(one), text(two)), ("issue 1".into(), "issue 1".into()));
    assert_eq!(site.fa.count(Door::Renewal), 2, "one for both");
    assert_eq!(site.fs.sent(), 6);

    // Each way to refuse once more.
    site.fs.on("tools/call", |_| text_page(401, ""));
    let kept = p.kept(&id);
    let called = failed(p.call("ch1", &id).await);
    assert_eq!(called, (Kind::SignInAgain, false));
    assert_eq!(site.fs.sent(), 8);
    assert_ne!(p.kept(&id)["tokens"], Value::Null, "the tokens stay");
    assert_ne!(p.kept(&id), kept, "renewed meanwhile");
    assert_eq!(p.state(&id), Some(State::Again));
    site.on("tools/call", |seen| text_answer(seen, "fine"));
    assert_eq!(text(p.call("ch1", &id).await), "fine");
    assert_eq!(p.state(&id), Some(State::Done));
}

/// T-MCP6-30: what the second sending brings says whether the call may have run, and a 401 without a way to renew ends the sign-in.
#[tokio::test]
async fn s30_the_second_time() {
    let rows: [(&str, Option<Reply>, (Kind, bool)); 4] = [
        (
            "breaks off",
            Some(Vec::new()),
            (Kind::ConnectionBroke, true),
        ),
        ("500", Some(text_page(500, "")), (Kind::ServerError, true)),
        ("403", Some(text_page(403, "")), (Kind::NotPermitted, false)),
        ("no way", None, (Kind::SignInAgain, false)),
    ];
    join_all(rows.map(|(name, reply, want)| async move {
        let p = P::new("s30b");
        let site = Site::new();
        let has_way = reply.is_some();
        if !has_way {
            site.fa
                .gives(|answer| answer["refresh_token"] = Value::Null);
        }
        let id = p.add_site("Wiki", &site);
        p.sign(&site, &id).await;
        assert_eq!(p.look("ch1", &id).await, Ok(2));
        let reply = reply.unwrap_or_default();
        site.on("tools/call", move |_| reply.clone());
        site.fa.spoils();
        assert_eq!(failed(p.call("ch1", &id).await), want, "{name}");
        assert_eq!(site.fs.sent(), 1 + usize::from(has_way), "{name}");
        if !has_way {
            assert_eq!(p.state(&id), Some(State::Again));
            assert_eq!(p.kept(&id)["tokens"], Value::Null);
            let before = site.uses().len();
            let called = failed(p.call("ch1", &id).await);
            assert_eq!(called, (Kind::SignInAgain, false));
            assert_eq!(site.uses().len(), before, "nobody is asked");
        }
    }))
    .await;
}

/// T-MCP6-30: a call whose 401 waits for a renewal is never sent again once it is stopped, or its server is off, signed out or gone.
#[tokio::test]
async fn s30_ended_while_it_waits() {
    join_all(
        ["stop", "off", "signed out", "deleted"].map(|name| async move {
            let p = P::new("s30c");
            let (site, id) = p.signed("Wiki").await;
            assert_eq!(p.look("ch1", &id).await, Ok(2));
            site.fa.spoils();
            let hold = site.fa.holds(Door::Renewal);
            let acting = async {
                p.wait("FA has the renewal", || site.fa.count(Door::Renewal) == 1)
                    .await;
                match name {
                    "stop" => p.con.end_chat("ch1").await,
                    "off" => p.set_on(&id, false).await,
                    "signed out" => p.sign_out(&id).await,
                    _ => p.remove(&id).await,
                }
                hold.set();
                tokio::time::sleep(Duration::from_millis(40)).await;
            };
            let (called, ()) = tokio::join!(p.call("ch1", &id), acting);
            let want = if name == "stop" {
                Kind::Stopped
            } else {
                Kind::OffOrGone
            };
            assert_eq!(failed(called).0, want, "{name}");
            assert_eq!(site.fs.sent(), 1, "{name}");
        }),
    )
    .await;
}

/// T-MCP6-30: what isn't a 401 is never sent twice, and a 401 at the start or at the list is tried once more too.
#[tokio::test]
async fn s30_other_requests() {
    let p = P::new("s30d");
    let (site, id) = p.signed("Wiki").await;
    let rows: [(Reply, Kind); 4] = [
        (text_page(500, ""), Kind::ServerError),
        (text_page(503, ""), Kind::ServerError),
        (Vec::new(), Kind::ConnectionBroke),
        (moved(307, "/v2"), Kind::MovedTo),
    ];
    for (n, (reply, want)) in rows.into_iter().enumerate() {
        site.on("tools/call", move |_| reply.clone());
        let called = failed(p.call(&format!("ch{n}"), &id).await);
        assert_eq!(called, (want, true), "{n}");
        assert_eq!(site.fs.sent(), n + 1, "{n}");
    }
    assert_eq!(site.fa.count(Door::Renewal), 0);
    for (n, method) in ["server/discover", "tools/list"].into_iter().enumerate() {
        let (answers, count) = (site.answers(), Arc::new(Mutex::new(0)));
        let own = Arc::clone(&count);
        site.fs.on(method, move |seen| {
            *lock(&own) += 1;
            if *lock(&own) == 1 {
                text_page(401, "")
            } else {
                answers(seen)
            }
        });
        assert_eq!(p.look(method, &id).await, Ok(2), "{method}");
        assert_eq!(*lock(&count), 2, "{method}");
        assert_eq!(site.fa.count(Door::Renewal), n + 1, "{method}");
    }
}

/// T-MCP6-31: what a 403 means with a sign-in; nothing is sent again, and no word of the service stands in svapna's sentence.
#[tokio::test]
async fn s31_a_403() {
    let p = P::new("s31");
    let (site, id) = p.signed("Wiki").await;
    let lacks = "Wiki refused this, because the sign-in doesn't cover it. A new sign-in on svapna's MCP servers page can add what is missing.";
    let denied = "Wiki refused this. The signed-in account may not be allowed to do it.";
    let rows = [
        (
            Some("Bearer error=\"insufficient_scope\", scope=\"write all\""),
            lacks,
        ),
        (Some("Bearer error=\"insufficient_scope\""), denied),
        (
            Some("Bearer error=\"insufficient_scope\", scope=\"\""),
            denied,
        ),
        (None, denied),
        (Some("Bearer error=\"invalid_token\", scope=\"x\""), denied),
    ];
    for (n, (challenge, sentence)) in rows.into_iter().enumerate() {
        site.on("tools/call", move |_| {
            let header = challenge.map(|text| ("www-authenticate", text));
            page(403, header.as_slice(), "text/plain", "MARK-403")
        });
        let called = p.call("ch1", &id).await.expect_err("a 403");
        assert_eq!(called.fault.sentence("Wiki"), sentence, "{n}");
        assert_eq!(called.fault.server_text(), None, "{n}");
        assert!(!called.may_have_run, "{n}");
        assert_eq!(site.fs.sent(), n + 1, "{n}: once");
    }
    let more = p.sign_in(&id).and_then(|s| s.needs_more);
    assert_eq!(more, Some(vec!["write".to_owned(), "all".to_owned()]));
    assert_eq!(site.fa.count(Door::Renewal), 0);
}

/// T-MCP6-31: a 401 without a sign-in asks for one whatever its challenge says, also beside a key in another header; with a key in `Authorization` it is the key.
#[tokio::test]
async fn s31_a_401_without_a_sign_in() {
    let p = P::new("s31b");
    let login = "Bearer resource_metadata=\"http://127.0.0.1:1/x\"";
    let rows: [(&str, Option<&'static str>, Option<&str>, Kind); 5] = [
        ("Alone", None, None, Kind::NeedsSignIn),
        ("Login", Some(login), None, Kind::NeedsSignIn),
        (
            "Token",
            Some("Bearer error=\"invalid_token\""),
            None,
            Kind::NeedsSignIn,
        ),
        ("Other key", None, Some("X-Api-Key"), Kind::NeedsSignIn),
        ("Key", Some(login), Some("Authorization"), Kind::WrongKey),
    ];
    for (name, challenge, header, want) in rows {
        let fs = Fs::new();
        fs.on("tools/call", move |_| {
            let header = challenge.map(|text| ("www-authenticate", text));
            page(401, header.as_slice(), "text/plain", "MARK-401")
        });
        let server: NewToolServer = match header {
            None => service(name, &fs.url(), None),
            Some(header) => service_with(name, &fs.url(), header, Some(value(KEY))),
        };
        let id = p.add(&server);
        let called = failed(p.call("ch1", &id).await);
        assert_eq!(called, (want, false), "{name}");
        assert_eq!(fs.sent(), 1, "{name}");
        let state = (want == Kind::NeedsSignIn).then_some(State::Needed);
        assert_eq!(p.state(&id), state, "{name}");
    }
    let sentence = Fault::NeedsSignIn.sentence("Wiki");
    let want = "Wiki needs a sign-in in the browser first. It starts on svapna's MCP servers page.";
    assert_eq!(sentence, want);
}

/// T-MCP6-32: a sign-in that has ended asks nobody, after a new start too, and a new one works, with the same registration after `invalid_grant`.
#[tokio::test]
async fn s32_ended() {
    join_all(["refused", "a 401", "its end"].map(|name| async move {
        let mut p = P::new("s32");
        let site = Site::new();
        if name != "refused" {
            site.fa
                .gives(|answer| answer["refresh_token"] = Value::Null);
        }
        let id = p.add_site("Wiki", &site);
        p.sign(&site, &id).await;
        match name {
            "a 401" => site.fa.spoils(),
            _ => p.clock.on(3_601),
        }
        if name == "refused" {
            site.fa
                .instead(Door::Renewal, |_| refusal(400, "invalid_grant", ""));
        }
        let first = failed(p.call("ch1", &id).await);
        assert_eq!(first, (Kind::SignInAgain, false), "{name}");
        let before = (site.uses().len(), site.fa.door.seen().len());
        for is_new in [false, true] {
            if is_new {
                p.restart();
            }
            assert_eq!(p.look("ch1", &id).await, Err(Fault::SignInAgain));
            let called = failed(p.call("ch1", &id).await);
            assert_eq!(called, (Kind::SignInAgain, false), "{name}");
            let refreshed = p.con.refresh(&p.project, &id).await;
            assert_eq!(refreshed, Err(Fault::SignInAgain), "{name}");
            assert_eq!(p.state(&id), Some(State::Again), "{name}");
        }
        let after = (site.uses().len(), site.fa.door.seen().len());
        assert_eq!(after, before, "{name}");
        site.fa.as_usual(Door::Renewal);
        p.sign(&site, &id).await;
        assert!(p.call("ch1", &id).await.is_ok(), "{name}");
        assert_eq!(site.fa.count(Door::Register), 1, "{name}");
    }))
    .await;
}

/// Every event of every library, by its target and its text.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<(String, String)>>>);

struct Words(String);

impl Visit for Words {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let _ = write!(self.0, "{}={value:?} ", field.name());
    }
}

impl Subscriber for Log {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, attributes: &Attributes<'_>) -> Id {
        let mut words = Words(String::new());
        attributes.record(&mut words);
        let target = attributes.metadata().target().to_owned();
        lock(&self.0).push((target, words.0));
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut words = Words(String::new());
        event.record(&mut words);
        let target = event.metadata().target().to_owned();
        lock(&self.0).push((target, words.0));
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

const CSECRET: &str = "TESTONLY-CSECRET-kZqWvTnBxLmPdRsYhGfJ";

/// The texts of a result or the words of a fault, whatever came.
fn all_of(outcome: &Result<ToolResult, CallFailure>) -> String {
    match outcome {
        Ok(result) => format!("{result:?}"),
        Err(e) => format!("{} {:?}", e.fault.sentence("Wiki"), e.fault),
    }
}

/// FS repeats all it can know in a result, an error and a tool's words, once with an escape code inside and once over a cut.
fn repeats(site: &Site) {
    let secrets = [at(1), rt(1), at(2), CSECRET.to_owned()];
    let plain = secrets.join(" ");
    let broken_up = format!("{}\u{1b}[31m{}", &at(1)[..20], &at(1)[20..]);
    let told = plain.clone();
    site.on("tools/call", move |seen| {
        let text = match seen.input()["number"].as_i64() {
            Some(1) => format!("{told} {broken_up} app-1"),
            _ => format!("{told} {}{told}", "x".repeat(3_900)),
        };
        if seen.input()["number"] == 1 {
            text_answer(seen, &text)
        } else {
            error(seen, 200, -32000, &text, &Value::Null)
        }
    });
    site.on("tools/list", move |seen| {
        let mut tool = plain_tool("read_issue");
        tool["description"] = json!(plain);
        let odd = plain_tool(&format!("odd_{}", at(1)));
        answer(seen, tool_list(&json!([tool, odd])))
    });
}

/// T-MCP6-33: no token and no client's secret comes back out of a result, an error or a tool's words, the one before the newest included; what isn't secret stays.
#[tokio::test]
async fn s33_from_the_service() {
    let p = P::new("s33");
    let site = Site::new();
    site.fa.gives_secret("client_secret_post", CSECRET, 0);
    let id = p.add_site("Wiki", &site);
    p.sign(&site, &id).await;
    p.clock.on(3_590);
    repeats(&site);
    let found = p.con.tools(&p.who("ch1"), &id).await.expect("the tools");
    let mut texts = vec![format!("{:?}", found.list)];
    for number in [1, 2] {
        texts.push(all_of(&p.call_with("ch1", &id, number).await));
    }
    assert!(texts[1].contains("app-1"), "{}", texts[1]);
    for text in &texts {
        assert!(text.contains("[hidden by svapna]"), "{text}");
        // None, and no half of one where the text is cut.
        assert!(!text.contains("TESTONLY"), "{text}");
        assert!(!text.contains("kZqWvTnBx"), "{text}");
    }
    p.swept(&[&at(1), &at(2), &rt(1), &rt(2), CSECRET]);
}

/// T-MCP6-33: FA's words in every error it can give come out without what svapna sent it.
#[tokio::test]
async fn s33_from_the_sign_in_server() {
    let p = P::new("s33b");
    let p = &p;
    let echo = |seen: &Seen| {
        let words: Vec<String> = fields_of(&seen.raw)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        refusal(400, "invalid_request", &format!("MARK {}", words.join(" ")))
    };
    join_all(["exchange", "browser", "renewal"].map(|name| async move {
        let site = Site::new();
        site.fa.gives_secret("client_secret_post", CSECRET, 0);
        let id = p.add_site(name, &site);
        let link = p.link(&id).await;
        let back = match name {
            "browser" => {
                let state = link_field(&link, "state");
                let rest = "error=server_error&error_description=MARK%20";
                back_with(&link, &format!("{rest}{CSECRET}%20{}", encoded(&state)))
            }
            _ => site.fa.allow(&link),
        };
        if name == "exchange" {
            site.fa.instead(Door::Exchange, echo);
        }
        let _ = visit(&back).await;
        p.is_over(&id).await;
        if name == "renewal" {
            p.is_signed(&id).await;
            site.fa.instead(Door::Renewal, echo);
            site.fa.spoils();
            let called = all_of(&p.call("ch1", &id).await);
            assert!(!called.contains("MARK"), "{called}");
            return;
        }
        let fault = p.fault(&id).expect("a fault");
        let words = fault.server_text.expect("FA's words");
        assert!(words.contains("MARK"), "{name}: {words}");
        assert!(words.contains("[hidden by svapna]"), "{name}: {words}");
        for secret in ["TESTONLY", link_field(&link, "state").as_str()] {
            assert!(!words.contains(secret), "{name}: {words}");
        }
        if let Some(seen) = site.fa.seen(Door::Exchange).first() {
            let sent = fields_of(&seen.raw);
            let verifier = field(&sent, "code_verifier").expect("it");
            assert!(!words.contains(verifier), "{name}: {words}");
        }
    }))
    .await;
}

/// T-MCP6-33 and W3: at the finest level only the two libraries whose lines never get into the log say a code or a token; svapna's own lines tell that a sign-in began and ended.
#[tokio::test]
async fn s33_the_log() {
    let log = Log::default();
    let _guard = tracing::subscriber::set_default(log.clone());
    // With a single subscriber, a line first met by another test's thread would stay off here.
    let _second = tracing::Dispatch::new(log.clone());
    let p = P::new("s33c");
    let (site, id) = p.signed("Wiki").await;
    p.clock.on(3_590);
    assert!(p.call("ch1", &id).await.is_ok());
    p.sign_out(&id).await;
    p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
        .await;
    let sent = site.fa.last(Door::Exchange);
    let verifier = field(&sent, "code_verifier").expect("the PKCE secret");
    let secrets = [
        "TESTONLY",
        verifier,
        "code_challenge=",
        "Authorization: ",
        "authorization: ",
    ];
    let lines = lock(&log.0).clone();
    let of_library = |target: &str| {
        let first = target.split("::").next();
        matches!(first, Some("rmcp" | "oauth2"))
    };
    let (theirs, ours): (Vec<_>, Vec<_>) = lines.iter().partition(|(t, _)| of_library(t));
    let has_code = theirs
        .iter()
        .any(|(_, text)| text.contains("TESTONLY-CODE"));
    assert!(has_code, "the library says the code, so this test sees it");
    for (target, text) in &ours {
        for secret in secrets {
            assert!(!text.contains(secret), "{target}: {text}");
        }
    }
    for want in [
        "a sign-in at a tool server began",
        "a sign-in at a tool server ended",
    ] {
        let told = ours
            .iter()
            .any(|(_, t)| t.contains(want) && t.contains(&id));
        assert!(told, "{want}");
    }
}

/// T-MCP6-21, at a renewal: an answer that never comes ends at its limit, and the token that is left is used.
#[tokio::test]
async fn s29_no_answer_in_time() {
    let limits = Limits {
        answer: Duration::from_millis(250),
        ..Limits::default()
    };
    let p = P::with(
        "s29f",
        Opts {
            limits,
            ..Opts::default()
        },
    );
    let (site, id) = p.signed("Wiki").await;
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    let never = Flag::default();
    let reply = vec![Step::Until(never.clone())];
    site.fa.instead(Door::Renewal, move |_| reply.clone());
    p.clock.on(3_590);
    assert_eq!(text(p.call("ch1", &id).await), "issue 1");
    p.clock.on(11);
    let called = failed(p.call("ch1", &id).await);
    assert_eq!(called, (Kind::SignInNotReached, false));
    never.set();
}

/// T-MCP6-61: an answer with nearly 1 MB of rights at the exchange, and a 403 whose header is full of them, hold nobody up.
#[tokio::test]
async fn s61_many_rights_after_the_link() {
    let p = P::new("s61c");
    let site = Site::new();
    let rights = many_rights(20, 43_000).join(" ");
    site.fa.gives(move |answer| answer["scope"] = json!(rights));
    let id = p.add_site("In the answer", &site);
    let took = best_of_three(async || {
        let link = p.link(&id).await;
        let _ = visit(&site.fa.allow(&link)).await;
        p.is_over(&id).await;
    })
    .await;
    assert_eq!(p.why(&id), Some(Why::SignInFailed), "over the limit");
    assert!(took < SOON, "an answer: {took:?}");

    let (site, id) = p.signed("In the header").await;
    let rights = many_rights(5, 50_000).join(" ");
    let challenge = format!("Bearer error=\"insufficient_scope\", scope=\"{rights}\"");
    site.on("tools/call", move |_| {
        let header = [("www-authenticate", challenge.as_str())];
        page(403, &header, "text/plain", "")
    });
    let took = best_of_three(async || {
        let called = failed(p.call("ch1", &id).await);
        assert_eq!(called, (Kind::NeedsMoreRights, false));
    })
    .await;
    assert!(took < SOON, "a 403: {took:?}");
    let more = p.sign_in(&id).and_then(|s| s.needs_more);
    let chars: usize = more.expect("rights").iter().map(String::len).sum();
    assert!((1..=2_000).contains(&chars), "{chars}");
}

const MASK: &str = "[hidden by svapna]";

fn blanked(values: &[&str], mut value: Value) -> Value {
    let hidden = values.iter().map(|one| Secret::new((*one).to_owned()));
    blank_out(&hidden.collect::<Vec<Secret>>(), &mut value);
    value
}

/// T-MCP6-62: of values inside one another the longest is hidden whole, two side by side both are, and so is the name of a field; 7 characters are no secret.
#[test]
fn s62_what_is_hidden() {
    let small = "TESTONLY-small";
    let [around, behind] = [
        "TESTONLY-around-TESTONLY-small-end",
        "TESTONLY-small-and-more",
    ];
    let rows = [
        (
            [small, around],
            format!("a {around} b {small}"),
            format!("a {MASK} b {MASK}"),
        ),
        (
            [small, behind],
            format!("a {behind} b {small}"),
            format!("a {MASK} b {MASK}"),
        ),
        (
            [around, behind],
            format!("{around}{behind}"),
            format!("{MASK}{MASK}"),
        ),
        (
            ["seven77", "eight888"],
            "seven77 eight888".to_owned(),
            format!("seven77 {MASK}"),
        ),
    ];
    for ([first, second], text, want) in rows {
        for values in [[first, second], [second, first]] {
            assert_eq!(blanked(&values, json!(text)), want, "{values:?}");
        }
    }
    let deep = json!({ "list": [{ small: [small, 5, { "x": around }] }] });
    let want = json!({ "list": [{ MASK: [MASK, 5, { "x": MASK }] }] });
    assert_eq!(blanked(&[small, around], deep), want);
}

/// The shortest of three times in which so many secrets are looked for in 50,000 short strings.
fn time_for(secrets: usize) -> Duration {
    let hidden: Vec<Secret> = (1..=secrets).map(|n| Secret::new(at(n))).collect();
    let short = json!(vec!["a short line of text"; 50_000]);
    let runs = (0..3).map(|_| {
        let mut value = short.clone();
        let began = Instant::now();
        blank_out(&hidden, &mut value);
        began.elapsed()
    });
    runs.min().expect("three runs")
}

/// T-MCP6-62: a hundred secrets take about as long as one, and not a hundred times as long.
#[test]
fn s62_one_pass_for_all() {
    let (single, hundred) = (time_for(1), time_for(100));
    assert!(hundred < single * 10, "{single:?} and {hundred:?}");
}

/// T-MCP6-65, 62: with 60 renewals on one connection the newest tokens and the app's secret are hidden in each answer, also after a 401 and in a long one, and still count.
#[tokio::test]
async fn s65_after_many_renewals() {
    let p = P::new("s65");
    let site = Site::new();
    site.fa.gives_secret("client_secret_post", CSECRET, 0);
    let id = p.add_site("Wiki", &site);
    p.sign(&site, &id).await;
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    site.on("tools/call", |seen| {
        let access = seen.header("authorization").unwrap_or_default();
        let renewal = access.replacen("-AT", "-RT", 1);
        let text = format!("{access} {renewal} {CSECRET}");
        let count = if seen.input()["number"] == 1 {
            1
        } else {
            5_000
        };
        let result = json!({
            "content": [{ "type": "text", "text": text }],
            "structuredContent": { "lines": vec!["a short line"; count], "all": text },
        });
        answer(seen, result)
    });
    let hides_all = async |number: u64| {
        let told = all_of(&p.call_with("ch1", &id, number).await);
        assert!(told.contains(MASK), "{told}");
        assert!(!told.contains("TESTONLY"), "{told}");
    };
    for _ in 0..59 {
        p.clock.on(3_590);
        hides_all(1).await;
    }
    site.fa.spoils();
    hides_all(1).await;
    assert_eq!(site.fa.count(Door::Renewal), 60);
    let took = best_of_three(async || hides_all(2).await).await;
    assert!(took < SOON, "{took:?}");
    let all = p.book.secrets().expect("the secrets");
    for secret in [at(61), rt(61), CSECRET.to_owned()] {
        assert!(
            all.iter().any(|(_, one)| one.expose() == secret),
            "{secret}"
        );
    }
}
