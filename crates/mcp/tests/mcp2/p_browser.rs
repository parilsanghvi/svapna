//! The port that waits for the browser, its answer, the exchange and everything that stops an attempt: T-MCP6-10, 11, 13 to 16, 18 and 67.

use std::net::TcpListener;
use std::time::Duration;

use futures_util::future::join_all;
use serde_json::json;
use svapna_mcp::Limits;
use svapna_protocol::{
    ToolServerFaultKind as Kind, ToolServerSignInFaultKind as Why, ToolServerSignInState as State,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

use crate::fa::*;
use crate::fs::{Flag, Seen, page, text_answer, text_page};
use crate::h::{failed, text};
use crate::h1::service;
use crate::p::*;

const WORDS: &str = "You can close this tab and go back to svapna.";

fn port_of(link: &str) -> u16 {
    split(&link_field(link, "redirect_uri")).0
}

/// Every request that isn't the right answer, by what is wrong with it.
fn wrong_answers(link: &str, good: &str) -> Vec<(&'static str, String)> {
    let (port, path) = split(good);
    let state = link_field(link, "state");
    let query = path.split_once('?').expect("a query").1;
    let get = |path: &str| request_for(&format!("http://localhost:{port}{path}"), "");
    let with_state = |state: &str| get(&format!("/callback?code=x&state={}", encoded(state)));
    let host = |line: &str| {
        let right = format!("Host: localhost:{port}\r\n");
        get(path).replace(&right, line)
    };
    let verb = |verb: &str| get(path).replacen("GET", verb, 1);
    vec![
        ("the root", get("/")),
        ("an icon", get("/favicon.ico")),
        ("a slash more", get(&format!("/callback/?{query}"))),
        ("a capital", get(&format!("/Callback?{query}"))),
        ("no state", get("/callback?code=x")),
        ("no fields", get("/callback")),
        ("another state", with_state("TESTONLY-another-state")),
        ("a letter less", with_state(&state[..state.len() - 1])),
        ("a letter more", with_state(&format!("{state}x"))),
        (
            "two states",
            get(&format!("{path}&state={}", encoded(&state))),
        ),
        ("two codes", get(&format!("{path}&code=x"))),
        ("a POST", verb("POST")),
        ("a HEAD", verb("HEAD")),
        ("an OPTIONS", verb("OPTIONS")),
        ("the number", host(&format!("Host: 127.0.0.1:{port}\r\n"))),
        ("no port", host("Host: localhost\r\n")),
        ("another port", host("Host: localhost:1\r\n")),
        (
            "another host",
            host(&format!("Host: evil.example:{port}\r\n")),
        ),
        ("no host", host("")),
        (
            "two hosts",
            host(&format!(
                "Host: localhost:{port}\r\nHost: localhost:{port}\r\n"
            )),
        ),
        (
            "an error with another state",
            get("/callback?error=access_denied&state=x"),
        ),
        ("no HTTP", "hello there\r\n\r\n".to_owned()),
    ]
}

/// T-MCP6-14: whatever else comes to the port gets a 404 and changes nothing, before there is a link too; the right answer works afterwards.
#[tokio::test]
async fn s14_only_the_right_answer() {
    let p = P::new("s14");
    let site = Site::new();
    let id = p.add_site("Wiki", &site);
    let hold = site.fa.holds(Door::Register);
    let pressing = p.presses(&id);
    p.wait("svapna registers", || site.fa.count(Door::Register) == 1)
        .await;
    let body = site.fa.seen(Door::Register)[0].body.clone();
    let back = body["redirect_uris"][0].as_str().expect("an address");
    assert!(!is_free(split(back).0), "the port is taken by then");
    let early = format!("{back}?code=x&state=x");
    let early = tokio::spawn(async move { visit(&early).await });
    tokio::task::yield_now().await;
    hold.set();
    let (link, _) = pressing.await.expect("the press").expect("a link");
    let early = early.await.expect("the early one");
    assert!(early.starts_with("HTTP/1.1 404"), "{early}");

    let good = site.fa.allow(&link);
    let port = port_of(&link);
    for (what, request) in wrong_answers(&link, &good) {
        let answer = sends("127.0.0.1", port, request.as_bytes()).await;
        let is_404 = answer.starts_with("HTTP/1.1 404");
        assert!(is_404 || what == "no HTTP", "{what}: {answer}");
        assert!(!answer.contains("svapna"), "{what}: {answer}");
        assert_eq!(p.state(&id), Some(State::Waiting), "{what}");
    }
    assert_eq!(site.fa.count(Door::Exchange), 0);
    assert!(visit(&good).await.contains(WORDS));
    p.is_signed(&id).await;
    site.fa.assert_strict();
}

/// T-MCP6-14: the page is the same to the byte after a yes, a no, an error and a wrong issuer, holds nothing of the request and loads nothing.
#[tokio::test]
async fn s14_the_page() {
    let p = P::new("s14b");
    let p = &p;
    let rests = [
        "",
        "error=access_denied",
        "error=server_error",
        "code=x&iss=http://x",
    ];
    let pages = join_all(rests.iter().enumerate().map(|(n, rest)| async move {
        let site = Site::new();
        let id = p.add_site(&format!("Row {n}"), &site);
        let link = p.link(&id).await;
        let back = if rest.is_empty() {
            site.fa.allow(&link)
        } else {
            back_with(&link, rest)
        };
        let answer = visit(&back).await;
        let state = link_field(&link, "state");
        assert!(!answer.contains(&state), "{answer}");
        answer
    }))
    .await;
    for one in &pages[1..] {
        assert_eq!(one, &pages[0]);
    }
    let (head, body) = pages[0].split_once("\r\n\r\n").expect("a head");
    let head = head.to_ascii_lowercase();
    for want in [
        "http/1.1 200",
        "cache-control: no-store",
        "referrer-policy: no-referrer",
        "x-content-type-options: nosniff",
        "content-security-policy: default-src 'none'",
    ] {
        assert!(head.contains(want), "{want}: {head}");
    }
    assert!(body.contains(WORDS), "{body}");
}

/// What the browser brings at a server whose details make the promise or don't, and what comes of it.
struct Brought {
    name: &'static str,
    promises: bool,
    /// The issuer in the answer; `BASE` is the right one.
    issuer: Option<&'static str>,
    /// What stands instead of FA's code.
    instead: Option<&'static str>,
    want: Option<Why>,
    words: Option<&'static str>,
}

const DENIED: &str = "error=access_denied&error_description=MARK-words";

fn brought() -> Vec<Brought> {
    let row = |name, promises, issuer, instead, want, words| Brought {
        name,
        promises,
        issuer,
        instead,
        want,
        words,
    };
    let other = Some(Why::UnsafeSignIn);
    let failed = Some(Why::SignInFailed);
    let server_error = Some("error=server_error&error_description=MARK-words");
    vec![
        row("Right", true, Some("BASE"), None, None, None),
        row("Right and a slash", true, Some("BASE/"), None, None, None),
        row("Missing", true, None, None, other, None),
        row("Missing at a no", true, None, Some(DENIED), other, None),
        row(
            "Another",
            true,
            Some("http://127.0.0.1:1"),
            None,
            other,
            None,
        ),
        row(
            "Another unasked",
            false,
            Some("http://x"),
            None,
            other,
            None,
        ),
        row(
            "Another at a no",
            false,
            Some("http://x"),
            Some(DENIED),
            other,
            None,
        ),
        row("Capitals", false, Some("HTTP"), None, other, None),
        row("Not promised", false, None, None, None, None),
        row(
            "A no",
            false,
            None,
            Some(DENIED),
            Some(Why::SignInDenied),
            Some("access_denied: MARK-words"),
        ),
        row(
            "An error",
            false,
            None,
            server_error,
            failed,
            Some("server_error: MARK-words"),
        ),
        row("Neither", false, None, Some("x=1"), failed, None),
        row(
            "A made-up code",
            false,
            None,
            Some("code=TESTONLY-a-made-up-code"),
            failed,
            Some("invalid_grant: no such code"),
        ),
    ]
}

async fn brings(p: &P, row: &Brought) {
    let (site, name) = (Site::new(), row.name);
    if row.promises {
        let field = "authorization_response_iss_parameter_supported";
        site.fa.says(field, json!(true));
    }
    let id = p.add_site(name, &site);
    let link = p.link(&id).await;
    let mut back = match row.instead {
        None => site.fa.allow(&link),
        Some(rest) => back_with(&link, rest),
    };
    if let Some(issuer) = row.issuer {
        let base = site.fa.base();
        let issuer = issuer.replace("BASE", &base);
        let issuer = if issuer == "HTTP" {
            base.to_uppercase()
        } else {
            issuer
        };
        back = format!("{back}&iss={}", encoded(&issuer));
    }
    assert!(visit(&back).await.contains(WORDS), "{name}");
    p.is_over(&id).await;
    let fault = p.fault(&id);
    assert_eq!(
        fault.as_ref().map(|f| f.kind),
        row.want,
        "{name}: {fault:?}"
    );
    let words = fault.as_ref().and_then(|f| f.server_text.as_deref());
    assert_eq!(words, row.words, "{name}");
    if row.words.is_none() {
        assert!(!format!("{fault:?}").contains("MARK"), "{name}: {fault:?}");
    }
    let sends_code = row.want.is_none() || name == "A made-up code";
    let sent = site.fa.count(Door::Exchange);
    assert_eq!(sent, usize::from(sends_code), "{name}");
    assert!(is_free(port_of(&link)), "{name}: one answer ends it");
    assert_eq!(p.places(&id).is_some(), row.want.is_none(), "{name}");
}

/// T-MCP6-16: the issuer is checked first, also for an error; then the error; then the code goes out once.
#[tokio::test]
async fn s16_right_state_and_then() {
    let p = P::new("s16");
    let rows = brought();
    join_all(rows.iter().map(|row| brings(&p, row))).await;
}

/// Free ports below those that Windows gives out by itself, for the `row`th time.
fn some_ports(row: u16, count: usize) -> Vec<u16> {
    let own = u16::try_from(std::process::id() % 400).expect("a small number");
    let start = 20_000 + own * 60 + row * 20;
    let free: Vec<u16> = (start..)
        .filter(|port| is_free(*port))
        .take(count)
        .collect();
    assert_eq!(free.len(), count);
    free
}

/// T-MCP6-13: svapna waits on both addresses of this PC and on no port that is taken on one of them; after ten it gives up and registers nothing.
#[tokio::test]
async fn s13_where_it_waits() {
    let rows: [(&str, &str, usize, Option<usize>); 6] = [
        ("127.0.0.1", "127.0.0.1", 0, Some(0)),
        ("::1", "127.0.0.1", 0, Some(0)),
        ("127.0.0.1", "127.0.0.1", 1, Some(1)),
        ("127.0.0.1", "::1", 1, Some(1)),
        ("127.0.0.1", "127.0.0.1", 9, Some(9)),
        ("127.0.0.1", "127.0.0.1", 10, None),
    ];
    for (row, (answers_on, taken_on, taken, want)) in (0..).zip(rows) {
        let ports = some_ports(row, 10);
        let held: Vec<TcpListener> = ports[..taken]
            .iter()
            .map(|port| TcpListener::bind((taken_on, *port)).expect("the port"))
            .collect();
        let opts = Opts {
            ports: ports.clone(),
            ..Opts::default()
        };
        let p = P::with("s13", opts);
        let site = Site::new();
        let id = p.add_site("Wiki", &site);
        let pressed = p.press(&id).await;
        let Some(want) = want else {
            assert_eq!(pressed, None);
            let fault = p.fault(&id).expect("a fault");
            let text = "svapna found no free port on this PC for the browser's answer.";
            assert_eq!((fault.kind, fault.text.as_str()), (Why::SignInFailed, text));
            assert_eq!(site.fa.count(Door::Register), 0);
            continue;
        };
        let (link, _) = pressed.expect("a link");
        assert_eq!(port_of(&link), ports[want], "{taken} taken on {taken_on}");
        let back = site.fa.allow(&link);
        let request = request_for(&back, "");
        let answer = sends(answers_on, ports[want], request.as_bytes()).await;
        assert!(answer.contains(WORDS), "{answers_on}: {answer}");
        p.is_signed(&id).await;
        drop(held);
    }
}

/// T-MCP6-13: when the browser brings nothing in time, the attempt says so and its port is closed.
#[tokio::test]
async fn s13_nobody_answers() {
    let limits = Limits {
        sign_in: Duration::from_millis(100),
        ..Limits::default()
    };
    let p = P::with(
        "s13b",
        Opts {
            limits,
            ..Opts::default()
        },
    );
    let site = Site::new();
    let id = p.add_site("Wiki", &site);
    let link = p.link(&id).await;
    p.is_over(&id).await;
    assert_eq!(p.why(&id), Some(Why::SignInTimedOut));
    assert_eq!(p.state(&id), Some(State::Needed));
    assert!(is_free(port_of(&link)));
    p.assert_nothing_kept(&id, "after the time");
}

/// T-MCP6-15: eight connections that say nothing don't keep the browser out; the oldest goes, and a browser with 60 KB of cookies gets its page.
#[tokio::test]
async fn s15_eight_that_say_nothing() {
    let p = P::new("s15");
    let site = Site::new();
    let id = p.add_site("Wiki", &site);
    let link = p.link(&id).await;
    let port = port_of(&link);
    let mut silent = Vec::new();
    for _ in 0..8 {
        silent.push(TcpStream::connect(("127.0.0.1", port)).await.expect("in"));
    }
    let cookies = format!("Cookie: big={}\r\n", "c".repeat(60 * 1024));
    let request = request_for(&site.fa.allow(&link), &cookies);
    let answer = sends("127.0.0.1", port, request.as_bytes()).await;
    assert!(answer.contains(WORDS), "{answer}");
    let mut first = silent.remove(0);
    let closed = tokio::time::timeout(GUARD, first.read(&mut [0_u8; 8])).await;
    let read = closed.expect("the oldest is closed");
    assert!(!read.is_ok_and(|count| count > 0));
    p.is_signed(&id).await;
}

/// T-MCP6-15: what is too large or too slow is closed without a page, and the attempt goes on.
#[tokio::test]
async fn s15_too_much_and_too_slow() {
    let limits = Limits {
        browser: Duration::from_millis(300),
        ..Limits::default()
    };
    let p = P::with(
        "s15b",
        Opts {
            limits,
            ..Opts::default()
        },
    );
    let site = Site::new();
    let id = p.add_site("Wiki", &site);
    let link = p.link(&id).await;
    let (port, good) = (port_of(&link), site.fa.allow(&link));
    let cookies = format!("Cookie: big={}\r\n", "c".repeat(65 * 1024));
    let endless = format!("GET /callback HTTP/1.1\r\nX: {}", "x".repeat(70 * 1024));
    for large in [request_for(&good, &cookies), endless] {
        let answer = sends("127.0.0.1", port, large.as_bytes()).await;
        assert_eq!(answer, "", "over 64 KB");
    }
    let dripping = async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.expect("in");
        let mut sent = 0;
        for byte in request_for(&good, "").bytes() {
            if stream.write_all(&[byte]).await.is_err() {
                break;
            }
            sent += 1;
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        sent
    };
    let sent = tokio::time::timeout(GUARD, dripping).await;
    let sent = sent.expect("the slow one is cut off");
    assert!(sent < 60, "the time doesn't begin anew: {sent} bytes");
    for _ in 0..100 {
        drop(TcpStream::connect(("127.0.0.1", port)).await.expect("in"));
    }
    assert_eq!(p.state(&id), Some(State::Waiting));
    assert!(visit(&good).await.contains(WORDS));
    p.is_signed(&id).await;
}

/// Where an attempt is when it is stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    Service,
    Details,
    Register,
    Browser,
    Exchange,
}

const SPOTS: [Spot; 5] = [
    Spot::Service,
    Spot::Details,
    Spot::Register,
    Spot::Browser,
    Spot::Exchange,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Cancel,
    Edit,
    Delete,
    Off,
    OffAndOn,
    End,
}

/// Brings an attempt to the spot, acts, lets go of what was held back, and looks at what is left.
async fn stopped_at(spot: Spot, act: Act) {
    let what = format!("{act:?} at {spot:?}");
    let p = P::new("s18");
    let site = Site::new();
    let id = p.add_site("Wiki", &site);
    let hold = match spot {
        Spot::Service => {
            let flag = Flag::default();
            let own = flag.clone();
            site.fs
                .on("server/discover", move |_| held(&own, text_page(500, "")));
            flag
        }
        Spot::Details => site.fa.holds(Door::Details),
        Spot::Register => site.fa.holds(Door::Register),
        Spot::Browser | Spot::Exchange => site.fa.holds(Door::Exchange),
    };
    let pressing = p.presses(&id);
    let mut port = None;
    if matches!(spot, Spot::Browser | Spot::Exchange) {
        p.wait("a link", || p.state(&id) == Some(State::Waiting))
            .await;
        let link = p.sign_in(&id).and_then(|s| s.link).expect("a link");
        port = Some(port_of(&link));
        if spot == Spot::Exchange {
            let _ = visit(&site.fa.allow(&link)).await;
        }
    }
    let door = match spot {
        Spot::Details => Some(Door::Details),
        Spot::Register => Some(Door::Register),
        Spot::Exchange => Some(Door::Exchange),
        Spot::Service | Spot::Browser => None,
    };
    p.wait("it is there", || {
        door.is_none_or(|door| site.fa.count(door) == 1) && !site.fs.seen().is_empty()
    })
    .await;
    match act {
        Act::Cancel => p.con.cancel_sign_in(&id).await,
        Act::Edit => p.edit(&id, &service("Renamed", &site.url(), None)).await,
        Act::Delete => p.remove(&id).await,
        Act::Off => p.set_on(&id, false).await,
        Act::OffAndOn => {
            p.set_on(&id, false).await;
            p.set_on(&id, true).await;
        }
        Act::End => p.con.end_all().await,
    }
    if act != Act::Delete {
        p.is_over(&id).await;
    }
    let given = pressing.await.expect("the press");
    assert_eq!(given.is_some(), port.is_some(), "{what}");
    let (files, kept) = (p.files(), p.ks.entries());
    if let Some(port) = port {
        p.wait("the port is free", || is_free(port)).await;
    }
    hold.set();
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!((p.files(), p.ks.entries()), (files, kept), "{what}");
    p.assert_nothing_kept(&id, &what);
    assert!(site.tokens().iter().all(String::is_empty), "{what}");
    if act != Act::Delete {
        let want = (act == Act::Edit).then_some(Why::SignInChanged);
        assert_eq!(p.why(&id), want, "{what}");
    }
}

/// T-MCP6-18: Cancel, a delete and the end of svapna stop an attempt wherever it is, free its port and keep nothing of what comes later.
#[tokio::test]
async fn s18_cancelled_or_gone() {
    let acts = [Act::Cancel, Act::Delete, Act::End];
    let rows = acts.map(|act| SPOTS.map(|spot| stopped_at(spot, act)));
    join_all(rows.into_iter().flatten()).await;
}

/// T-MCP6-18: so do the switch and an edit, which says so.
#[tokio::test]
async fn s18_off_or_edited() {
    let acts = [Act::Off, Act::OffAndOn, Act::Edit];
    let rows = acts.map(|act| SPOTS.map(|spot| stopped_at(spot, act)));
    join_all(rows.into_iter().flatten()).await;
}

/// T-MCP6-18: a second press while the first one still looks for the way leaves the first without a link.
#[tokio::test]
async fn s18_pressed_twice() {
    join_all([Door::Details, Door::Register].map(|door| async move {
        let p = P::new("s18d");
        let site = Site::new();
        let id = p.add_site("Wiki", &site);
        let hold = site.fa.holds(door);
        let first = p.presses(&id);
        p.wait("FA is asked", || site.fa.count(door) == 1).await;
        let second = p.presses(&id);
        assert_eq!(first.await.expect("the first"), None, "{door:?}");
        hold.set();
        let (link, _) = second.await.expect("the second").expect("a link");
        let _ = visit(&site.fa.allow(&link)).await;
        p.is_signed(&id).await;
        assert_eq!(site.fa.count(Door::Exchange), 1, "{door:?}");
    }))
    .await;
}

/// T-MCP6-18: of two presses only the second one's link works, and the old sign-in works until the new one is kept.
#[tokio::test]
async fn s18_a_second_press() {
    let p = P::new("s18b");
    let (site, id) = p.signed("Wiki").await;
    site.on("tools/call", |seen| text_answer(seen, "fine"));
    let old = p.link(&id).await;
    let new = p.link(&id).await;
    assert_ne!(link_field(&old, "state"), link_field(&new, "state"));
    let stale = back_with(&old, "code=x");
    let answer = if port_of(&old) == port_of(&new) {
        visit(&stale).await
    } else {
        assert!(is_free(port_of(&old)), "nobody is there any more");
        String::new()
    };
    assert!(!answer.contains(WORDS), "{answer}");
    assert_eq!(text(p.call("ch1", &id).await), "fine");
    let hold = site.fa.holds(Door::Exchange);
    let _ = visit(&site.fa.allow(&new)).await;
    p.wait("the exchange", || site.fa.count(Door::Exchange) == 2)
        .await;
    assert_eq!(p.state(&id), Some(State::Finishing));
    assert_eq!(text(p.call("ch2", &id).await), "fine");
    hold.set();
    p.is_signed(&id).await;
    assert_eq!(p.kept(&id)["tokens"]["access"], at(2));
    assert_eq!(site.fa.count(Door::Goodbye), 0, "FA never hears of the end");
}

/// T-MCP6-18: a change from outside while the browser is away ends in `signInChanged`, held or accepted, and so does a list that can't be read.
#[tokio::test]
async fn s18_changed_outside() {
    join_all(["held", "accepted", "unreadable"].map(|name| async move {
        let p = P::new("s18c");
        let site = Site::new();
        let id = p.add_site("Wiki", &site);
        let link = p.link(&id).await;
        let text = p.list();
        if name == "unreadable" {
            p.put("v = 1\n[[server\n");
        } else {
            p.put(&text.replace("\"Wiki\"", "\"Mine\""));
        }
        if name == "accepted" {
            p.accept().await;
            p.is_over(&id).await;
            assert!(is_free(port_of(&link)), "the attempt is over");
        } else {
            let _ = visit(&site.fa.allow(&link)).await;
            p.is_over(&id).await;
        }
        assert_eq!(p.why(&id), Some(Why::SignInChanged), "{name}");
        assert!(!p.list().contains("signIn"), "{name}");
        assert_eq!(p.ks.names(), Vec::<String>::new(), "{name}");
        assert!(site.tokens().iter().all(String::is_empty), "{name}");
    }))
    .await;
}

/// T-MCP6-67: a change from outside or in the app stops the attempt also when a window asked for the list before svapna looks at what the change means.
#[tokio::test]
async fn s67_a_window_was_first() {
    join_all(["outside", "in the app"].map(|name| async move {
        let p = P::new("s67");
        let site = Site::new();
        let id = p.add_site("Wiki", &site);
        let link = p.link(&id).await;
        if name == "outside" {
            p.put(&p.list().replace("\"Wiki\"", "\"Mine\""));
            let hash = p.book.list(&p.project).status.hash;
            let accepted = p.book.accept_change(&hash.expect("a hash"));
            accepted.expect("accepted");
        } else {
            let (base, server) = (p.view(&id).hash, service("Mine", &site.url(), None));
            p.con.edit(&id, &base, &server).expect("edited");
        }
        assert!(p.sign_in(&id).is_some(), "{name}: a window asks");
        p.con.recheck().await;
        p.is_over(&id).await;
        assert_eq!(p.why(&id), Some(Why::SignInChanged), "{name}");
        assert!(is_free(port_of(&link)), "{name}");
        p.assert_nothing_kept(&id, name);
    }))
    .await;
}

/// The rights of the link that a press gives when the 401, the service and the sign-in server say so.
async fn asks(p: &P, n: usize, (said, own, theirs): (&str, &str, &str)) -> Option<String> {
    let site = Site::new();
    if said.is_empty() {
        let address = site.fs.url_of(&site.details_path());
        site.challenges(&[&format!("Bearer resource_metadata=\"{address}\"")]);
    } else {
        site.asks_for(said);
    }
    let list = |rights: &str| json!(rights.split_whitespace().collect::<Vec<&str>>());
    if !own.is_empty() {
        site.describes(|details| details["scopes_supported"] = list(own));
    }
    site.fa.says("scopes_supported", list(theirs));
    let id = p.add_site(&format!("Row {n}"), &site);
    let link = p.link(&id).await;
    p.con.cancel_sign_in(&id).await;
    let (_, query) = link.split_once('?').expect("fields");
    field(&fields_of(query), "scope").map(str::to_owned)
}

/// T-MCP6-10: the link asks for what the 401 names, else for the service's own list, and never for the sign-in server's.
#[tokio::test]
async fn s10_which_rights() {
    let p = P::new("s10");
    let rows = [
        (
            ("a b", "c", "a b c d offline_access"),
            Some("a b offline_access"),
        ),
        (("", "c d", "x offline_access"), Some("c d offline_access")),
        (("", "c", "x"), Some("c")),
        (("", "", "x offline_access"), None),
        (
            ("a offline_access", "", "offline_access"),
            Some("a offline_access"),
        ),
    ];
    let each = rows.iter().enumerate();
    let asked = join_all(each.map(|(n, (row, _))| asks(&p, n, *row))).await;
    for ((row, want), asked) in rows.iter().zip(asked) {
        assert_eq!(asked.as_deref(), *want, "{row:?}");
    }
}

fn lacks(site: &Site, rights: &str) {
    let text = format!("Bearer error=\"insufficient_scope\", scope=\"{rights}\"");
    site.on("tools/call", move |_| {
        let headers = [("www-authenticate", text.as_str())];
        page(403, &headers, "text/plain", "")
    });
}

fn sorted(text: &str) -> Vec<String> {
    let mut words: Vec<String> = text.split(' ').map(str::to_owned).collect();
    words.sort();
    words
}

/// T-MCP6-10: what a 403 named is remembered, shown, asked for with the next sign-in and gone after it; never more than 2,000 characters, and no right cut in two.
#[tokio::test]
async fn s10_more_rights() {
    let p = P::new("s10b");
    let (site, id) = p.signed("Wiki").await;
    let more = |p: &P| p.sign_in(&id).expect("a sign-in").needs_more;
    for (right, want) in [("b", vec!["b"]), ("c", vec!["b", "c"])] {
        lacks(&site, right);
        let called = failed(p.call("ch1", &id).await);
        assert_eq!(called, (Kind::NeedsMoreRights, false));
        let want: Vec<String> = want.into_iter().map(str::to_owned).collect();
        assert_eq!(more(&p), Some(want));
    }
    let link = p.link(&id).await;
    let asked = sorted(&link_field(&link, "scope"));
    assert_eq!(asked, ["b", "c", "offline_access", "read"]);
    let _ = visit(&site.fa.allow(&link)).await;
    p.is_signed(&id).await;
    assert_eq!(more(&p), None, "a new sign-in has them");

    let long: Vec<String> = (0..21).map(|n| format!("{n:0100}")).collect();
    lacks(&site, &long.join(" "));
    let _ = failed(p.call("ch1", &id).await);
    lacks(&site, "one-more-right");
    let _ = failed(p.call("ch1", &id).await);
    let named = more(&p).expect("rights");
    let sum: usize = named.iter().map(String::len).sum();
    assert!(sum <= 2_000, "{sum}");
    assert_eq!(named[..20], long[..20], "none is cut in two");

    p.edit(&id, &service("Renamed", &site.url(), None)).await;
    assert_eq!(more(&p), None, "an edit forgets them");
    let link = p.link(&id).await;
    assert!(!link.contains("one-more-right") && !link.contains(&long[0]));
}

/// T-MCP6-10: after `invalid_scope` the next press leaves out what svapna had added; when it had added nothing, it is a plain failure with FA's words.
#[tokio::test]
async fn s10_asks_too_much() {
    let p = P::new("s10c");
    let p = &p;
    let rows = [(true, true), (false, true), (true, false)];
    join_all(rows.map(|(in_browser, adds)| async move {
        let name = format!("Browser {in_browser} adds {adds}");
        let site = Site::new();
        if !adds {
            site.fa.says("scopes_supported", json!(["read"]));
        }
        let id = p.add_site(&name, &site);
        let link = p.link(&id).await;
        if in_browser {
            let rest = "error=invalid_scope&error_description=MARK-words";
            let _ = visit(&back_with(&link, rest)).await;
        } else {
            let refused = |_: &Seen| refusal(400, "invalid_scope", "MARK-words");
            site.fa.instead(Door::Exchange, refused);
            let _ = visit(&site.fa.allow(&link)).await;
        }
        p.is_over(&id).await;
        let fault = p.fault(&id).expect("a fault");
        if adds {
            assert_eq!((fault.kind, fault.server_text), (Why::AsksTooMuch, None));
        } else {
            let words = Some("invalid_scope: MARK-words".to_owned());
            assert_eq!((fault.kind, fault.server_text), (Why::SignInFailed, words));
        }
        let next = p.link(&id).await;
        assert_eq!(link_field(&next, "scope"), "read", "{name}");
    }))
    .await;
}

/// T-MCP6-11: the registration is used again for the same sign-in server when its port is free, and never elsewhere.
#[tokio::test]
async fn s11_one_registration() {
    let names = [
        "free",
        "taken on 127.0.0.1",
        "taken on ::1",
        "another server",
    ];
    join_all(names.map(|name| async move {
        let p = P::new("s11");
        let site = Site::new();
        let id = p.add_site("Wiki", &site);
        p.sign(&site, &id).await;
        let client = p.kept(&id)["client"].clone();
        let number = client["port"].as_u64().expect("a port");
        let port = u16::try_from(number).expect("a port");
        let held = match name {
            "taken on 127.0.0.1" => Some(TcpListener::bind(("127.0.0.1", port))),
            "taken on ::1" => Some(TcpListener::bind(("::1", port))),
            _ => None,
        };
        let held = held.map(|bound| bound.expect("the old port"));
        let second = Fa::new();
        if name == "another server" {
            let servers = json!([second.base()]);
            site.describes(|details| details["authorization_servers"] = servers);
        }
        let link = p.link(&id).await;
        let counts = [site.fa.count(Door::Register), second.count(Door::Register)];
        let want = match name {
            "free" => [1, 0],
            "another server" => [1, 1],
            _ => [2, 0],
        };
        assert_eq!(counts, want, "{name}");
        let (own, new) = (link_field(&link, "client_id"), port_of(&link));
        if name == "free" {
            assert_eq!((json!(own), new), (client["id"].clone(), port));
        } else {
            assert_ne!(new, port, "{name}");
        }
        for seen in second.door.seen() {
            assert!(!seen.raw.contains(&at(1)), "{name}");
        }
        drop(held);
    }))
    .await;
}

/// T-MCP6-11: svapna registers anew when the secret has ended, and after an attempt with the old registration that came to nothing.
#[tokio::test]
async fn s11_registers_anew() {
    join_all(
        ["the secret ended", "cancelled", "denied"].map(|name| async move {
            let p = P::new("s11b");
            let site = Site::new();
            if name == "the secret ended" {
                let now = std::time::SystemTime::now();
                let since = now.duration_since(std::time::UNIX_EPOCH).expect("a time");
                let ends = since.as_secs() + 1_000;
                site.fa.gives_secret("client_secret_basic", SECRET, ends);
            }
            let id = p.add_site("Wiki", &site);
            p.sign(&site, &id).await;
            if name == "the secret ended" {
                p.clock.on(1_001);
            } else {
                let link = p.link(&id).await;
                assert_eq!(site.fa.count(Door::Register), 1, "{name}");
                if name == "denied" {
                    let _ = visit(&back_with(&link, "error=access_denied")).await;
                    p.is_over(&id).await;
                } else {
                    p.con.cancel_sign_in(&id).await;
                }
            }
            let _ = p.link(&id).await;
            assert_eq!(site.fa.count(Door::Register), 2, "{name}");
        }),
    )
    .await;
}

const SECRET: &str = "TESTONLY-CSECRET-a:b%c+d-kZqWvTnBxLmPdRs";

/// T-MCP6-11 and 27: a client's secret goes along in the way the sign-in server said, at the exchange, a renewal and the news of a sign-out.
#[tokio::test]
async fn s11_the_way_of_a_secret() {
    let p = P::new("s11c");
    let p = &p;
    let ways = ["client_secret_basic", "client_secret_post"];
    let signed = join_all(ways.map(|way| async move {
        let site = Site::new();
        site.fa.gives_secret(way, SECRET, 0);
        let id = p.add_site(way, &site);
        p.sign(&site, &id).await;
        (site, id)
    }))
    .await;
    p.clock.on(3_590);
    for (site, id) in signed {
        assert_eq!(text(p.call("ch1", &id).await), "issue 1");
        p.sign_out(&id).await;
        p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
            .await;
        assert_eq!(site.fa.count(Door::Renewal), 1);
        site.fa.assert_strict();
    }
    p.swept(&[SECRET]);
}

/// T-MCP6-11: a registration that is refused gives its words without control characters, and one without an id is unusable.
#[tokio::test]
async fn s11_a_refused_registration() {
    let p = P::new("s11d");
    let p = &p;
    let rows = [
        (
            refusal(403, "access_denied", "MARK only \u{1b}[31mfriends"),
            Why::NoRegistration,
            Some("access_denied: MARK only friends"),
        ),
        (
            page(400, &[], "text/html", "<html>MARK</html>"),
            Why::NoRegistration,
            None,
        ),
        (
            page(201, &[], "application/json", "{\"redirect_uris\":[]}"),
            Why::SignInFailed,
            None,
        ),
    ];
    join_all(rows.into_iter().enumerate().map(|(n, row)| async move {
        let (reply, kind, words) = row;
        let site = Site::new();
        site.fa.instead(Door::Register, move |_| reply.clone());
        let id = p.add_site(&format!("Row {n}"), &site);
        assert_eq!(p.press(&id).await, None, "{n}");
        let fault = p.fault(&id).expect("a fault");
        let said = (fault.kind, fault.server_text.as_deref());
        assert_eq!(said, (kind, words), "{n}");
        let back = site.fa.seen(Door::Register)[0].body["redirect_uris"][0].clone();
        let (port, _) = split(back.as_str().expect("an address"));
        assert!(is_free(port), "{n}: the port is free again");
        p.assert_nothing_kept(&id, "a refused registration");
    }))
    .await;
}
