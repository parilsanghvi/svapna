//! From the press to the link, and what is refused on the way: T-MCP6-7 to 9, 12, 55 to 57, 61 and 63.

use std::time::Duration;

use futures_util::future::join_all;
use serde_json::{Value, json};
use svapna_mcp::{Fault, Limits};
use svapna_protocol::{
    ToolServerFaultKind as Kind, ToolServerSignInFaultKind as Why, ToolServerSignInState as State,
};

use crate::fa::*;
use crate::fs::{Flag, Fs, Reply, Step, moved, page, text_page};
use crate::h::{failed, text};
use crate::h1::{hide, service};
use crate::p::*;

const AS_PATH: &str = "/.well-known/oauth-authorization-server";
const OPENID: &str = "/.well-known/openid-configuration";
const BARE_DETAILS: &str = "/.well-known/oauth-protected-resource";

const HTTP: &str = "the sign-in page isn't encrypted";
const PKCE: &str = "the service doesn't protect the browser's answer";
const RESOURCE: &str = "the service's description names another server";
const ISSUER: &str = "the answer came from somewhere else than the sign-in page";

/// What was asked of both servers from the `from`-th request to the service on, in order, each kind once in a row.
fn steps(site: &Site, from: usize) -> Vec<String> {
    let service = site.fs.seen().into_iter().skip(from).map(|seen| {
        let what = if seen.verb == "GET" {
            format!("FS {}", seen.path)
        } else {
            format!("FS {:?}", seen.header("authorization"))
        };
        (seen.at, what)
    });
    let page = site.fa.door.seen().into_iter();
    let page = page.map(|seen| (seen.at, format!("FA {}", seen.path)));
    let mut all: Vec<_> = service.chain(page).collect();
    all.sort_by_key(|(at, _)| *at);
    let mut steps: Vec<String> = all.into_iter().map(|(_, what)| what).collect();
    steps.dedup();
    steps
}

fn assert_registered(site: &Site, port: u16) {
    let body = site.fa.seen(Door::Register)[0].body.clone();
    let want = json!({
        "client_name": "svapna", "application_type": "native",
        "redirect_uris": [format!("http://localhost:{port}/callback")],
        "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"],
        "token_endpoint_auth_method": "none", "scope": "read offline_access",
    });
    assert_eq!(body, want);
}

/// T-MCP6-7: nothing before the press; then each step once and in order, the right link, and AT1 on every request.
#[tokio::test]
async fn s07_the_whole_way() {
    let mut p = P::new("s07");
    let site = Site::new();
    let id = p.add_site("Wiki", &site);
    for is_new in [false, true] {
        if is_new {
            p.restart();
        }
        let refreshed = p.con.refresh(&p.project, &id).await;
        assert_eq!(refreshed, Err(Fault::NeedsSignIn));
        assert_eq!(p.look("ch1", &id).await, Err(Fault::NeedsSignIn));
        let called = failed(p.call("ch1", &id).await);
        assert_eq!(called, (Kind::NeedsSignIn, false));
    }
    assert_eq!(p.state(&id), Some(State::Needed));
    assert_eq!(steps(&site, 0), ["FS None"], "before the press");

    let before = site.fs.seen().len();
    let (link, host) = p.press(&id).await.expect("a link");
    let details = format!("FS {BARE_DETAILS}/mcp");
    let want = [
        "FS None",
        &details,
        &format!("FA {AS_PATH}"),
        "FA /register",
    ];
    assert_eq!(steps(&site, before), want);
    let (port, _) = split(&link_field(&link, "redirect_uri"));
    assert_registered(&site, port);
    assert!(link.starts_with(&format!("{}/authorize?", site.fa.base())));
    assert_eq!(link_field(&link, "resource"), site.url());
    assert_eq!(link_field(&link, "scope"), "read offline_access");
    assert_eq!(host, "127.0.0.1");
    let waiting = p.sign_in(&id).expect("a sign-in");
    assert_eq!(
        (waiting.state, waiting.link),
        (State::Waiting, Some(link.clone()))
    );
    assert!(!is_free(port), "svapna waits there");

    let back = site.fa.allow(&link);
    let answer = visit(&back).await;
    assert!(answer.contains("You can close this tab and go back to svapna."));
    p.is_signed(&id).await;
    assert!(is_free(port), "the port is closed");
    let used = text(p.call("ch1", &id).await);
    assert_eq!(used, "issue 1");
    let after = steps(&site, before);
    let token = format!("FS {:?}", Some(format!("Bearer {}", at(1))));
    assert_eq!(after[want.len()..], ["FA /token".to_owned(), token]);
    for door in [Door::Details, Door::Register, Door::Exchange] {
        assert_eq!(site.fa.count(door), 1, "{door:?}");
    }
    let sent = site.fa.last(Door::Exchange);
    let verifier = field(&sent, "code_verifier").expect("the PKCE secret");
    let code = field(&sent, "code").expect("the code");
    site.fa.assert_strict();
    site.fs.assert_well_asked();
    p.swept(&[&at(1), &rt(1), verifier, code]);
}

/// T-MCP6-8: a service that works without a sign-in is read, and one that fails otherwise shows that; neither is asked for details.
#[tokio::test]
async fn s08_no_sign_in_needed() {
    let p = P::new("s08");
    let rows: [(&str, Option<Kind>); 3] = [
        ("Works", None),
        ("Fails", Some(Kind::ServerError)),
        ("Hangs up", Some(Kind::ConnectionBroke)),
    ];
    join_all(rows.map(|(name, want)| {
        let p = &p;
        async move {
            let site = Site::new();
            match want {
                None => site.fs.on("*", site.answers()),
                Some(Kind::ServerError) => site.fs.on("*", |_| text_page(500, "")),
                Some(_) => site.fs.on("*", |_| Vec::new()),
            }
            let id = p.add_site(name, &site);
            assert_eq!(p.press(&id).await, None, "{name}");
            assert_eq!(p.sign_in(&id), None, "{name}");
            assert_eq!(p.failure(&id), want, "{name}");
            let connection = p.con.connection(&p.project, &id).expect("a reading");
            assert_eq!(connection.read_at.is_some(), want.is_none(), "{name}");
            assert_eq!(site.fs.seen().len(), site.uses().len(), "{name}: details");
            assert!(site.fa.door.seen().is_empty(), "{name}");
            assert_eq!(p.places(&id), None, "{name}");
        }
    }))
    .await;
    assert_eq!(p.ks.names(), Vec::<String>::new());
}

/// T-MCP6-8, second row: where the service works without a sign-in by now, a press on a good one reads the tools without the token and leaves it as it is.
#[tokio::test]
async fn s08_a_good_sign_in_stays() {
    let p = P::new("s08b");
    let (site, id) = p.signed("Wiki").await;
    let (files, kept) = (p.files(), p.kept(&id));
    let (asked, before) = (site.fa.door.seen().len(), site.fs.seen().len());
    site.fs.on("*", site.answers());
    let hold = Flag::default();
    let (held_back, answers) = (hold.clone(), site.answers());
    site.fs.on("tools/list", move |seen| {
        let reply = answers(seen);
        if seen.header("authorization").is_some() {
            held(&held_back, reply)
        } else {
            reply
        }
    });
    let refreshing = p.con.refresh(&p.project, &id);
    let pressing = async {
        p.wait("the reading with the token is on its way", || {
            site.fs.count("tools/list") > 1
        })
        .await;
        let pressed = p.press(&id).await;
        hold.set();
        pressed
    };
    let (refreshed, pressed) = tokio::join!(refreshing, pressing);
    assert_eq!((refreshed, pressed), (Ok(()), None));
    p.con.cancel_sign_in(&id).await;
    assert_eq!(site.fa.door.seen().len(), asked, "nobody is asked");
    let new = site.fs.seen().split_off(before);
    assert!(
        new.iter()
            .any(|seen| seen.header("authorization").is_none())
    );
    assert_eq!((p.files(), p.kept(&id)), (files, kept));
}

/// One press at a service that the row has set up.
struct Row {
    name: String,
    site: Site,
    /// What follows its address in the list.
    query: &'static str,
}

fn row(name: &str, path: &str, set_up: impl FnOnce(&Site)) -> Row {
    let site = Site::at(path);
    set_up(&site);
    Row {
        name: name.to_owned(),
        site,
        query: "",
    }
}

/// Presses at each row's service side by side; a link is given up again.
async fn press_all(p: &P, rows: &[Row]) -> Vec<(String, Option<String>)> {
    join_all(rows.iter().enumerate().map(|(n, row)| async move {
        let address = format!("{}{}", row.site.url(), row.query);
        let id = p.add(&service(&format!("Row {n}"), &address, None));
        let link = p.press(&id).await.map(|(link, _)| link);
        p.con.cancel_sign_in(&id).await;
        if link.is_some() {
            assert_eq!(p.fault(&id), None, "{}", row.name);
        }
        (id, link)
    }))
    .await
}

fn resource(named: impl Into<String>) -> impl FnOnce(&Site) {
    let named = named.into();
    move |site: &Site| site.describes(|details| details["resource"] = json!(named))
}

fn good_rows() -> Vec<Row> {
    let mut rows = vec![
        row("where the 401 says", "/mcp", |site| {
            let details = document(&site.details());
            site.is_bare();
            site.page("/odd/place", details);
            let address = site.fs.url_of("/odd/place");
            site.challenges(&[&format!("Bearer resource_metadata=\"{address}\"")]);
        }),
        row("at the well-known place with the path", "/mcp", |site| {
            site.challenges(&["Bearer"]);
        }),
        row("at the one without", "/a/mcp", |site| {
            let details = document(&site.details());
            site.is_bare();
            site.page(BARE_DETAILS, details);
        }),
        row("a slash in one name of a bare issuer", "/mcp", |site| {
            let issuer = format!("{}/", site.fa.base());
            site.describes(|details| details["authorization_servers"] = json!([issuer]));
        }),
        row("only as openid", "/mcp", |site| {
            site.fa.lies_at(&[OPENID]);
        }),
        row("the first names itself nowhere", "/mcp", |site| {
            let (gone, base) = (site.fs.url_of("/gone"), site.fa.base());
            site.describes(|details| details["authorization_servers"] = json!([gone, base]));
        }),
    ];
    let named = [
        "Basic realm=\"a, b\", Bearer resource_metadata=\"URL\"",
        "Bearer error_description=\"sign in, please\", resource_metadata=\"URL\"",
    ];
    for text in named {
        rows.push(row(text, "/mcp", |site| {
            let address = site.fs.url_of(&site.details_path());
            site.challenges(&[&text.replace("URL", &address)]);
        }));
    }
    rows.push(row("two headers", "/mcp", |site| {
        let address = site.fs.url_of(&site.details_path());
        let bearer = format!("Bearer resource_metadata=\"{address}\"");
        site.challenges(&["Basic realm=\"x\"", &bearer]);
    }));
    for place in [
        format!("{AS_PATH}/t1"),
        format!("{OPENID}/t1"),
        format!("/t1{OPENID}"),
    ] {
        rows.push(row(&format!("an issuer at {place}"), "/mcp", |site| {
            let issuer = format!("{}/t1", site.fa.base());
            site.fa.says("issuer", json!(issuer));
            site.fa.lies_at(&[&place]);
            site.describes(|details| details["authorization_servers"] = json!([issuer]));
        }));
    }
    for parent in ["/a/mcp", "/a", "", "/"] {
        rows.push(row(&format!("the name {parent:?}"), "/a/mcp", |site| {
            resource(site.fs.url_of(parent))(site);
        }));
    }
    let mut asked = row("a \"?\" part", "/mcp", |_| {});
    asked.query = "?team=MARK-QUERY-7";
    rows.push(asked);
    rows
}

/// T-MCP6-9, the good rows: each description that the standard allows ends in a link, and the "?" part of the address goes nowhere.
#[tokio::test]
async fn s09_good_descriptions() {
    let p = P::new("s09");
    let rows = good_rows();
    let pressed = press_all(&p, &rows).await;
    for (row, (id, link)) in rows.iter().zip(pressed) {
        let link = link.unwrap_or_else(|| panic!("{}: {:?}", row.name, p.fault(&id)));
        assert!(!link.contains("MARK-QUERY"), "{}", row.name);
        for seen in row.site.fa.door.seen() {
            let all = format!("{} {}", seen.head, seen.raw);
            assert!(!all.contains("MARK-QUERY"), "{}: {all}", row.name);
        }
        assert_eq!(row.site.fa.count(Door::Register), 1, "{}", row.name);
        row.site.fa.assert_strict();
    }
}

type Want = (Why, Option<&'static str>);

const NO_SIGN_IN: Want = (Why::NoSignIn, None);
const FAILED: Want = (Why::SignInFailed, None);
const NOT_REACHED: Want = (Why::SignInServerNotReached, None);

fn unsafe_for(why: &'static str) -> Want {
    (Why::UnsafeSignIn, Some(why))
}

/// Each row's fault, with nothing registered, kept or given out.
async fn all_fail(p: &P, rows: Vec<(Row, Want)>) -> Vec<Row> {
    let (rows, wants): (Vec<Row>, Vec<Want>) = rows.into_iter().unzip();
    let pressed = press_all(p, &rows).await;
    for ((row, (kind, why)), (id, link)) in rows.iter().zip(wants).zip(pressed) {
        let fault = p.fault(&id).unwrap_or_else(|| panic!("{}: fine", row.name));
        assert_eq!(fault.kind, kind, "{}: {}", row.name, fault.text);
        if let Some(why) = why {
            assert!(fault.text.contains(why), "{}: {}", row.name, fault.text);
        }
        assert_eq!((link, fault.server_text), (None, None), "{}", row.name);
        assert_eq!(row.site.fa.count(Door::Register), 0, "{}", row.name);
        assert_eq!(p.state(&id), Some(State::Needed), "{}", row.name);
    }
    assert!(!p.list().contains("signIn"), "{}", p.list());
    assert_eq!(p.ks.names(), Vec::<String>::new());
    rows
}

/// The service answers at the addresses that the library guesses.
fn only_guesses(site: &Site) {
    site.is_bare();
    for path in ["/authorize", "/token", "/register"] {
        site.page(path, document(&json!({ "client_id": "guessed" })));
    }
}

/// T-MCP6-9, the bad descriptions of the service.
#[tokio::test]
async fn s09_bad_services() {
    let p = P::new("s09c");
    let mut rows = vec![
        (row("nothing", "/mcp", only_guesses), NO_SIGN_IN),
        (
            row("no server is named", "/mcp", |site| {
                site.challenges(&["Bearer"]);
                site.describes(|details| details["authorization_servers"] = json!([]));
            }),
            NO_SIGN_IN,
        ),
        (
            row("no name", "/mcp", |site| {
                let servers = json!({ "authorization_servers": [site.fa.base()] });
                site.page(&site.details_path(), document(&servers));
            }),
            unsafe_for(RESOURCE),
        ),
        (
            row("another port", "/mcp", |site| {
                resource(format!("{}/mcp", site.fa.base()))(site);
            }),
            unsafe_for(RESOURCE),
        ),
        (
            row("a host that begins alike", "/mcp", |site| {
                let alike = site.url().replace("127.0.0.1", "127.0.0.1.example.test");
                resource(alike)(site);
            }),
            unsafe_for(RESOURCE),
        ),
    ];
    for path in ["/b", "/a/mc", "/a/mcp/", "/a/mcp/x", "/a/mcp?team=7"] {
        let name = format!("the name {path}");
        let bad = row(&name, "/a/mcp", |site| {
            resource(site.fs.url_of(path))(site);
        });
        rows.push((bad, unsafe_for(RESOURCE)));
    }
    let pages: [(&str, Reply); 3] = [
        ("not JSON", text_page(200, "{no")),
        ("a web page", page(200, &[], "text/html", "<html></html>")),
        ("a wrong type", document(&json!({ "resource": 5 }))),
    ];
    for (name, reply) in pages {
        let bad = row(name, "/mcp", |site| site.page(&site.details_path(), reply));
        rows.push((bad, FAILED));
    }
    let _ = all_fail(&p, rows).await;
}

/// T-MCP6-9: where nothing says where to sign in, it is `noSignIn` also when the 401 named the description, or when none of the named servers describes itself.
#[tokio::test]
async fn s09_no_server_to_ask() {
    let p = P::new("s09d");
    let named = |servers: fn(&Site) -> Value| {
        row("the named servers", "/mcp", |site| {
            let servers = servers(site);
            site.describes(|details| details["authorization_servers"] = servers);
        })
    };
    let rows = vec![
        (named(|_| json!([])), NO_SIGN_IN),
        (named(|_| Value::Null), NO_SIGN_IN),
        (
            named(|site| json!([site.fs.url_of("/one"), site.fs.url_of("/two")])),
            NO_SIGN_IN,
        ),
    ];
    let _ = all_fail(&p, rows).await;
}

/// T-MCP6-9, the bad descriptions of the sign-in server.
#[tokio::test]
async fn s09_bad_sign_in_servers() {
    let p = P::new("s09e");
    let far = "http://login.example.test/x";
    let mut rows = Vec::new();
    let fields: [(&str, Value, Want); 11] = [
        ("issuer", json!("http://127.0.0.1:1"), unsafe_for(ISSUER)),
        ("issuer", Value::Null, unsafe_for(ISSUER)),
        (
            "code_challenge_methods_supported",
            Value::Null,
            unsafe_for(PKCE),
        ),
        (
            "code_challenge_methods_supported",
            json!(["plain"]),
            unsafe_for(PKCE),
        ),
        ("authorization_endpoint", json!(far), unsafe_for(HTTP)),
        ("token_endpoint", json!(far), unsafe_for(HTTP)),
        ("registration_endpoint", json!(far), unsafe_for(HTTP)),
        ("revocation_endpoint", json!(far), unsafe_for(HTTP)),
        (
            "registration_endpoint",
            Value::Null,
            (Why::NoRegistration, None),
        ),
        ("scopes_supported", json!("read"), FAILED),
        ("token_endpoint", json!(5), FAILED),
    ];
    for (name, value, want) in fields {
        let bad = row(&format!("{name}: {value}"), "/mcp", |site| {
            site.fa.says(name, value);
        });
        rows.push((bad, want));
    }
    let slash = row("a path and a slash more", "/mcp", |site| {
        let issuer = format!("{}/t1", site.fa.base());
        site.fa.says("issuer", json!(format!("{issuer}/")));
        site.fa.lies_at(&[&format!("{AS_PATH}/t1")]);
        site.describes(|details| details["authorization_servers"] = json!([issuer]));
    });
    rows.push((slash, unsafe_for(ISSUER)));
    let capitals = row("capital letters", "/mcp", |site| {
        let base = site.fa.base().replace("127.0.0.1", "localhost");
        site.fa
            .says("issuer", json!(base.replace("localhost", "LOCALHOST")));
        site.describes(|details| details["authorization_servers"] = json!([base]));
    });
    rows.push((capitals, unsafe_for(ISSUER)));
    for reply in [text_page(200, "{no"), page(200, &[], "text/html", "<html>")] {
        let bad = row("no JSON", "/mcp", |site| {
            site.fa.instead(Door::Details, move |_| reply.clone());
        });
        rows.push((bad, FAILED));
    }
    let gone = row("not there", "/mcp", |site| {
        site.fa.instead(Door::Details, |_| Vec::new());
    });
    rows.push((gone, NOT_REACHED));
    let _ = all_fail(&p, rows).await;
}

/// T-MCP6-9: the first of two sign-in servers decides; the second isn't asked when the first describes itself, well or badly, or can't be reached.
#[tokio::test]
async fn s09_two_sign_in_servers() {
    let p = P::new("s09f");
    let rows: [(&str, Option<Why>); 3] = [
        ("good", None),
        ("bad", Some(Why::UnsafeSignIn)),
        ("not there", Some(Why::SignInServerNotReached)),
    ];
    join_all(rows.map(|(name, want)| {
        let p = &p;
        async move {
            let (site, second) = (Site::new(), Fa::new());
            match name {
                "bad" => site.fa.says("issuer", json!("http://127.0.0.1:1")),
                "not there" => site.fa.instead(Door::Details, |_| Vec::new()),
                _ => {}
            }
            let servers = json!([site.fa.base(), second.base()]);
            site.describes(|details| details["authorization_servers"] = servers);
            let id = p.add_site(name, &site);
            assert_eq!(p.press(&id).await.is_some(), want.is_none(), "{name}");
            assert_eq!(p.why(&id), want, "{name}");
            assert!(second.door.seen().is_empty(), "{name}");
            p.con.cancel_sign_in(&id).await;
        }
    }))
    .await;
}

/// T-MCP6-61: of 20 named sign-in servers the first good one is used; of more than 20 nobody is asked; and finding ends after 20 documents.
#[tokio::test]
async fn s61_many_sign_in_servers() {
    let p = P::new("s61");
    let p = &p;
    let rows = [("first of 20", 20), ("first of 21", 21), ("last of 20", 20)];
    join_all(rows.map(|(name, count)| async move {
        let site = Site::new();
        let gone = (1..count).map(|n| site.fs.url_of(&format!("/gone{n}")));
        let mut servers: Vec<String> = gone.collect();
        let at = if name == "last of 20" { count - 1 } else { 0 };
        servers.insert(at, site.fa.base());
        site.describes(|details| details["authorization_servers"] = json!(servers));
        let id = p.add_site(name, &site);
        let link = p.press(&id).await;
        p.con.cancel_sign_in(&id).await;
        let seen = site.fs.seen();
        let asked = seen.iter().filter(|one| one.path.contains("gone")).count();
        if name == "first of 20" {
            assert!(link.is_some(), "{:?}", p.fault(&id));
            return;
        }
        assert_eq!(
            (link, p.why(&id)),
            (None, Some(Why::SignInFailed)),
            "{name}"
        );
        assert!(site.fa.door.seen().is_empty(), "{name}");
        let most = if count > 20 { 0 } else { 19 };
        assert!(asked <= most, "{name}: {asked} documents");
    }))
    .await;
}

/// T-MCP6-61: nearly 1 MB of rights in the service's details, or a 401 whose header is full of them, holds nobody up; the link would be too long.
#[tokio::test]
async fn s61_many_rights_before_the_link() {
    let p = P::new("s61b");
    for name in ["In the details", "In the header"] {
        let site = Site::new();
        if name == "In the details" {
            let rights = many_rights(20, 43_000);
            site.describes(|details| details["scopes_supported"] = json!(rights));
            let address = site.fs.url_of(&site.details_path());
            site.challenges(&[&format!("Bearer resource_metadata=\"{address}\"")]);
        } else {
            site.asks_for(&many_rights(5, 50_000).join(" "));
        }
        let id = p.add_site(name, &site);
        let took = best_of_three(async || {
            assert_eq!(p.press(&id).await, None, "{name}");
        })
        .await;
        assert_eq!(p.why(&id), Some(Why::SignInFailed), "{name}");
        assert!(took < SOON, "{name}: {took:?}");
    }
}

/// T-MCP6-9: finding has a limit of its own for all of it, and the one that didn't answer is named.
#[tokio::test]
async fn s09_finding_takes_too_long() {
    let limits = Limits {
        find: Duration::from_millis(300),
        ..Limits::default()
    };
    let p = P::with(
        "s09g",
        Opts {
            limits,
            ..Opts::default()
        },
    );
    let site = Site::new();
    let base = site.fa.base().replace("127.0.0.1", "localhost");
    site.fa.says("issuer", json!(base));
    site.describes(|details| details["authorization_servers"] = json!([base]));
    let hold = site.fa.holds(Door::Details);
    let id = p.add_site("Wiki", &site);
    assert_eq!(p.press(&id).await, None);
    hold.set();
    let fault = p.fault(&id).expect("a fault");
    assert_eq!(fault.kind, Why::SignInServerNotReached);
    assert!(fault.text.starts_with("localhost "), "{}", fault.text);
    assert_eq!(site.fa.count(Door::Register), 0);
}

/// The service has the sign-in server's details at its own address and none of its own.
fn older(site: &Site, path: &str, change: impl FnOnce(&mut Value, &Site)) {
    site.is_bare();
    let mut details = site.fa.details();
    details["issuer"] = json!(site.fs.url_of(""));
    change(&mut details, site);
    site.page(path, document(&details));
}

/// T-MCP6-55: the older way works to the end and through a renewal, with the address as entered as its `resource`.
#[tokio::test]
async fn s55_the_older_way() {
    let p = P::new("s55");
    for (name, slash) in [("Plain", ""), ("With a slash", "/")] {
        let site = Site::new();
        older(&site, AS_PATH, |details, site| {
            details["issuer"] = json!(format!("{}{slash}", site.fs.url_of("")));
            details["authorization_response_iss_parameter_supported"] = json!(true);
        });
        let address = format!("{}?team=MARK-QUERY-7", site.url());
        let id = p.add(&service(name, &address, None));
        let link = p.link(&id).await;
        assert_eq!(link_field(&link, "resource"), site.url(), "{name}");
        let issuer = encoded(&site.fs.url_of(""));
        let back = format!("{}&iss={issuer}", site.fa.allow(&link));
        let _ = visit(&back).await;
        p.is_signed(&id).await;
        p.clock.on(3_590);
        assert_eq!(text(p.call("ch1", &id).await), "issue 1", "{name}");
        assert_eq!(site.fa.count(Door::Renewal), 1, "{name}");
        for seen in site.fa.door.seen() {
            assert!(!seen.raw.contains("MARK-QUERY"), "{name}: {}", seen.raw);
        }
        site.fa.assert_strict();
    }
}

/// T-MCP6-55: a sign-in page at another host than the issuer's gives no link where the answers don't name the issuer.
#[tokio::test]
async fn s55_a_page_at_another_host() {
    let p = P::new("s55b");
    let site = Site::new();
    older(&site, AS_PATH, |_, _| {});
    let id = p.add_site("Wiki", &site);
    assert!(p.press(&id).await.is_none());
    let fault = p.fault(&id).expect("a fault");
    assert_eq!(fault.kind, Why::UnsafeSignIn);
    assert!(fault.text.contains(PKCE), "{}", fault.text);
}

/// T-MCP6-55: what the older way takes, and what it doesn't.
#[tokio::test]
async fn s55_not_the_older_way() {
    let p = P::new("s55c");
    let under_path = format!("{AS_PATH}/mcp");
    let rows = vec![
        (
            row("the server's own address as issuer", "/mcp", |site| {
                older(site, &under_path, |details, site| {
                    details["issuer"] = json!(site.url());
                });
            }),
            NO_SIGN_IN,
        ),
        (row("only elsewhere", "/mcp", Site::is_bare), NO_SIGN_IN),
        (
            row("without S256", "/mcp", |site| {
                older(site, AS_PATH, |details, _| {
                    details["code_challenge_methods_supported"] = json!(["plain"]);
                });
            }),
            unsafe_for(PKCE),
        ),
        (
            row("no registration", "/mcp", |site| {
                older(site, AS_PATH, |details, _| {
                    details["registration_endpoint"] = Value::Null;
                });
            }),
            (Why::NoRegistration, None),
        ),
        (
            row("bad details beside it", "/mcp", |site| {
                older(site, AS_PATH, |_, _| {});
                site.describes(|details| details["resource"] = json!("http://127.0.0.1:1/mcp"));
            }),
            unsafe_for(RESOURCE),
        ),
    ];
    for row in all_fail(&p, rows).await {
        assert!(row.site.fa.door.seen().is_empty(), "{}", row.name);
    }
}

/// T-MCP6-55: an issuer that isn't exactly the service's own scheme, host and port is `noSignIn`.
#[tokio::test]
async fn s55_another_issuer() {
    let p = P::new("s55d");
    let issuers: [fn(&Site) -> String; 4] = [
        |_| "https://login.example.test".to_owned(),
        |site| site.fa.base(),
        |site| site.fs.url_of("").replace("http:", "https:"),
        |site| site.fs.url_of("/t1"),
    ];
    let rows = issuers.map(|issuer| {
        let bad = row("another issuer", "/mcp", |site| {
            older(site, AS_PATH, |details, site| {
                details["issuer"] = json!(issuer(site));
            });
        });
        (bad, NO_SIGN_IN)
    });
    let _ = all_fail(&p, rows.into()).await;
}

/// T-MCP6-55: a service that has both uses the sign-in server that its own details name.
#[tokio::test]
async fn s55_its_own_details_win() {
    let p = P::new("s55e");
    let site = Site::new();
    let (own, other) = (document(&site.details()), Fa::new());
    older(&site, AS_PATH, |details, _| {
        details["registration_endpoint"] = json!(format!("{}/register", other.base()));
    });
    site.page(&site.details_path(), own);
    let id = p.add_site("Wiki", &site);
    p.sign(&site, &id).await;
    assert!(other.door.seen().is_empty());
    site.fa.assert_strict();
}

/// An open service whose calls want a sign-in, with the details of its 401 at a place of their own.
fn open_site() -> Site {
    let site = Site::new();
    site.is_open();
    let details = document(&site.details());
    site.is_bare();
    site.page("/for/calls", details);
    let address = site.fs.url_of("/for/calls");
    let text = format!("Bearer resource_metadata=\"{address}\", scope=\"write\"");
    site.challenges(&[&text]);
    site
}

/// T-MCP6-56: svapna remembers the 401 of a call where connecting works without a sign-in, and the last one counts.
#[tokio::test]
async fn s56_a_call_that_wanted_one() {
    let p = P::new("s56");
    let site = open_site();
    let id = p.add_site("Wiki", &site);
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    assert_eq!(p.press(&id).await, None, "nothing wanted one yet");
    assert_eq!(p.state(&id), None);

    let good = site.fs.url_of("/for/calls");
    site.challenges(&["Bearer resource_metadata=\"http://127.0.0.1:1/x\""]);
    assert_eq!(failed(p.call("ch1", &id).await), (Kind::NeedsSignIn, false));
    site.challenges(&[&format!(
        "Bearer resource_metadata=\"{good}\", scope=\"write\""
    )]);
    assert_eq!(failed(p.call("ch1", &id).await), (Kind::NeedsSignIn, false));
    assert_eq!(p.look("ch2", &id).await, Ok(2));
    assert_eq!(p.state(&id), Some(State::Needed), "also after a reading");
    let link = p.link(&id).await;
    assert_eq!(link_field(&link, "scope"), "write offline_access");
    assert_eq!(
        steps(&site, 0)
            .iter()
            .filter(|s| s.contains("/for/calls"))
            .count(),
        1
    );
    let _ = visit(&site.fa.allow(&link)).await;
    p.is_signed(&id).await;
    assert_eq!(text(p.call("ch3", &id).await), "issue 1");
}

/// T-MCP6-56: that 401 is forgotten with a new start, an edit and a sign-out, and neither another server's nor a 403 counts.
#[tokio::test]
async fn s56_forgotten() {
    let rows = ["a new start", "an edit", "a sign-out", "another's", "a 403"];
    join_all(rows.map(|name| async move {
        let mut p = P::new("s56b");
        let (site, other) = (open_site(), open_site());
        let id = p.add_site("Wiki", &site);
        let other_id = p.add_site("Other", &other);
        if name == "a 403" {
            site.fs.on("tools/call", |_| text_page(403, ""));
        }
        let called = if name == "another's" { &other_id } else { &id };
        assert!(p.call("ch1", called).await.is_err(), "{name}");
        match name {
            "a new start" => p.restart(),
            "an edit" => p.edit(&id, &service("Renamed", &site.url(), None)).await,
            "a sign-out" => {
                p.sign(&site, &id).await;
                p.sign_out(&id).await;
                // FA hears of it in the background.
                p.wait("the goodbye", || site.fa.count(Door::Goodbye) == 1)
                    .await;
            }
            _ => {}
        }
        let asked = site.fa.door.seen().len();
        assert_eq!(p.press(&id).await, None, "{name}");
        assert_eq!(p.sign_in(&id), None, "{name}");
        assert_eq!(site.fa.door.seen().len(), asked, "{name}");
        let connection = p.con.connection(&p.project, &id).expect("a reading");
        assert_eq!((connection.tools, connection.failure), (2, None), "{name}");
    }))
    .await;
}

/// T-MCP6-56: where connecting works, a sign-in that has run out or lacks a right still gets a link.
#[tokio::test]
async fn s56_a_sign_in_that_is_not_enough() {
    join_all(["run out", "lacks a right"].map(|name| async move {
        let p = P::new("s56c");
        let (site, id) = p.signed("Wiki").await;
        site.fs.on("*", site.answers());
        site.describes(|details| details["scopes_supported"] = json!(["read"]));
        if name == "run out" {
            p.clock.on(3_600);
            site.fa
                .instead(Door::Renewal, |_| refusal(400, "invalid_grant", ""));
            let called = failed(p.call("ch1", &id).await);
            assert_eq!(called, (Kind::SignInAgain, false));
            assert_eq!(p.state(&id), Some(State::Again));
        } else {
            let text = "Bearer error=\"insufficient_scope\", scope=\"write\"";
            site.fs.on("tools/call", move |_| {
                page(403, &[("www-authenticate", text)], "text/plain", "")
            });
            let called = failed(p.call("ch1", &id).await);
            assert_eq!(called, (Kind::NeedsMoreRights, false));
        }
        let link = p.link(&id).await;
        let asks = link_field(&link, "scope");
        assert_eq!(asks.contains("write"), name != "run out", "{name}: {asks}");
    }))
    .await;
}

const IN_PATH: &str = "MARK-1-in-the-path";
const IN_QUERY: &str = "MARK-2-in-the-query";

/// A press at a service with both marks in its address, whose details name `named`.
async fn secret_press(p: &P, name: &str, ticked: bool, named: Option<&str>) -> Option<String> {
    let site = Site::at(&format!("/team/{IN_PATH}/mcp"));
    match named {
        Some(path) => resource(site.fs.url_of(path))(&site),
        None => older(&site, AS_PATH, |_, _| {}),
    }
    let mut server = service(name, &format!("{}?key={IN_QUERY}", site.url()), None);
    hide(&mut server, ticked, None);
    let id = p.add(&server);
    let link = p.press(&id).await.map(|(link, _)| link);
    let view = serde_json::to_string(&p.sign_in(&id)).expect("JSON");
    let sent = site.fa.door.seen();
    let sent: Vec<String> = sent
        .iter()
        .map(|s| format!("{} {}", s.head, s.raw))
        .collect();
    for text in sent.iter().chain(&link).chain([&view]) {
        assert!(!text.contains(IN_QUERY), "{name}: {text}");
        assert!(!ticked || !text.contains(IN_PATH), "{name}: {text}");
    }
    if link.is_none() {
        assert_eq!(p.why(&id), Some(Why::NoSignIn), "{name}");
        assert_eq!(site.fa.count(Door::Register), 0, "{name}");
    }
    p.con.cancel_sign_in(&id).await;
    link
}

/// T-MCP6-57: a path ticked as secret never goes along, and the "?" part never does.
#[tokio::test]
async fn s57_no_secret_goes_along() {
    let p = P::new("s57");
    let whole = format!("/team/{IN_PATH}/mcp");
    let parent = format!("/team/{IN_PATH}");
    let rows = [
        ("Not ticked", false, Some(whole.as_str()), true),
        ("The whole", true, Some(whole.as_str()), false),
        ("The host", true, Some("/"), true),
        ("A parent with it", true, Some(parent.as_str()), false),
        ("The older way", true, None, false),
    ];
    let p = &p;
    join_all(rows.map(|(name, ticked, named, has_link)| async move {
        let link = secret_press(p, name, ticked, named).await;
        assert_eq!(link.is_some(), has_link, "{name}");
    }))
    .await;
}

/// T-MCP6-57: any part of a path that the user ticked as secret counts as secret.
#[tokio::test]
async fn s57_a_parent_without_the_secret() {
    let p = P::new("s57b");
    let link = secret_press(&p, "A parent", true, Some("/team")).await;
    assert!(link.is_none());
}

/// T-MCP6-63: a `resource` in the sign-in server's own description doesn't hide that the link would name the ticked path.
#[tokio::test]
async fn s63_a_name_in_the_other_description() {
    let p = P::new("s63");
    let site = Site::at(&format!("/team/{IN_PATH}/mcp"));
    site.fa.says("resource", json!(site.fs.url_of("/")));
    let mut server = service("Wiki", &site.url(), None);
    hide(&mut server, true, None);
    let id = p.add(&server);
    assert_eq!(p.press(&id).await, None);
    assert_eq!(p.why(&id), Some(Why::NoSignIn));
    for seen in site.fa.door.seen() {
        let all = format!("{} {}", seen.head, seen.raw);
        assert!(!all.contains(IN_PATH), "{all}");
    }
    let view = serde_json::to_string(&p.sign_in(&id)).expect("JSON");
    assert!(!view.contains(IN_PATH), "{view}");
}

/// T-MCP6-63: where the service names a parent and no sign-in server, the older way uses that name in the link, at the exchange and at each renewal, to the letter.
#[tokio::test]
async fn s63_one_name_all_the_way() {
    let p = P::new("s63b");
    for parent in ["/a", "", "/"] {
        let site = Site::at("/a/mcp");
        older(&site, AS_PATH, |details, _| {
            details["authorization_response_iss_parameter_supported"] = json!(true);
        });
        let named = site.fs.url_of(parent);
        site.page(
            &site.details_path(),
            document(&json!({ "resource": named })),
        );
        let id = p.add_site(&format!("Row {}", parent.len()), &site);
        let link = p.link(&id).await;
        assert_eq!(link_field(&link, "resource"), named);
        let issuer = encoded(&site.fs.url_of(""));
        let _ = visit(&format!("{}&iss={issuer}", site.fa.allow(&link))).await;
        p.is_signed(&id).await;
        for _ in 0..2 {
            p.clock.on(3_590);
            assert_eq!(text(p.call("ch1", &id).await), "issue 1", "{parent}");
        }
        let mut sent = site.fa.seen(Door::Exchange);
        sent.extend(site.fa.seen(Door::Renewal));
        assert_eq!(sent.len(), 3, "{parent}");
        for seen in sent {
            let form = fields_of(&seen.raw);
            assert_eq!(field(&form, "resource"), Some(named.as_str()));
        }
        site.fa.assert_strict();
    }
}

/// The fault of a press where FA's sign-in page has this address, or the link and its host.
async fn at_page(p: &P, n: usize, address: &str) -> Result<(String, String), Why> {
    let site = Site::new();
    let address = address.replace("BASE", &site.fa.base());
    site.fa.says("authorization_endpoint", json!(address));
    site.fa.says(
        "authorization_response_iss_parameter_supported",
        json!(true),
    );
    let id = p.add_site(&format!("Row {n}"), &site);
    let pressed = p.press(&id).await;
    let seen = pressed.ok_or_else(|| {
        let fault = p.fault(&id).expect("a fault");
        let shown = format!("{:?}", p.sign_in(&id));
        assert!(!shown.contains(&address), "{shown}");
        fault.kind
    });
    p.con.cancel_sign_in(&id).await;
    seen
}

/// T-MCP6-12: the link keeps what the sign-in page's address has, and a page that isn't on the encrypted web gives none.
#[tokio::test]
async fn s12_the_link() {
    let p = P::new("s12");
    p.names.knows("printer.example.test", "192.168.1.1");
    let rows = [
        "BASE/authorize?tenant=7",
        "http://login.example.test/authorize",
        "javascript:alert(1)",
        "file:///c:/x.exe",
        "https://good.example@evil.example/",
        "https://login.example.test/authorize#part",
        "https://b\u{fc}cher.example.test/authorize",
        "https://printer.example.test/authorize",
    ];
    let pressed = rows.iter().enumerate();
    let pressed = join_all(pressed.map(|(n, address)| at_page(&p, n, address))).await;
    let (link, _) = pressed[0].as_ref().expect("a link");
    assert_eq!(link_field(link, "tenant"), "7");
    assert_eq!(link_field(link, "response_type"), "code");
    for (row, seen) in rows.iter().zip(&pressed).skip(1).take(5) {
        let why = seen.as_ref().expect_err(row);
        assert!(
            matches!(why, Why::UnsafeSignIn | Why::SignInFailed),
            "{row}"
        );
    }
    let (_, host) = pressed[6].as_ref().expect("a link");
    assert_eq!(host, "xn--bcher-kva.example.test");
    assert!(pressed[7].is_ok(), "svapna never connects there");
    assert_eq!(p.names.asked(), Vec::<String>::new());
}

/// T-MCP6-12: a link of 8,192 characters is given out, and one of 8,193 isn't.
#[tokio::test]
async fn s12_the_longest_link() {
    let p = P::new("s12b");
    let site = Site::new();
    site.asks_for("r");
    let id = p.add_site("Wiki", &site);
    let short = p.link(&id).await.chars().count();
    for (length, is_fine) in [(8_192, true), (8_193, false)] {
        site.asks_for(&"r".repeat(length - short + 1));
        let pressed = p.press(&id).await;
        let given = pressed.map(|(link, _)| link.chars().count());
        assert_eq!(given, is_fine.then_some(length), "{length}");
        let want = (!is_fine).then_some(Why::SignInFailed);
        assert_eq!(p.why(&id), want, "{length}");
    }
}

/// T-MCP6-9 and A3: a description is followed to three other places of the same address, and not to a fourth.
#[tokio::test]
async fn s20_three_redirects() {
    let p = P::new("s20r");
    let p = &p;
    join_all([(3, true), (4, false)].map(|(moves, is_fine)| async move {
        let site = Site::new();
        let last = document(&site.details());
        for n in 0..moves {
            let to = format!("/step/{}", n + 1);
            let from = if n == 0 {
                site.details_path()
            } else {
                format!("/step/{n}")
            };
            site.page(&from, moved(302, &to));
        }
        site.page(&format!("/step/{moves}"), last);
        let id = p.add_site(&format!("Moves {moves}"), &site);
        assert_eq!(p.press(&id).await.is_some(), is_fine, "{moves}");
        let want = (!is_fine).then_some(Why::SignInFailed);
        assert_eq!(p.why(&id), want, "{moves}");
        let asked = site.fs.seen();
        let asked = asked.iter().filter(|s| s.path.starts_with("/step")).count();
        assert_eq!(asked, 3, "{moves}");
        p.con.cancel_sign_in(&id).await;
    }))
    .await;
}

/// T-MCP6-22: behind a proxy only the name of the sign-in server goes there, and nothing where all of it is on this PC or in a private network.
#[tokio::test]
async fn s22_the_proxy() {
    let proxy = Fs::new();
    proxy.on("", |_| text_page(502, ""));
    let opts = Opts {
        proxy: Some(proxy.url_of("")),
        ..Opts::default()
    };
    let p = P::with("s22", opts);
    let (site, id) = p.signed("Here").await;
    p.clock.on(3_590);
    assert!(p.call("ch1", &id).await.is_ok());
    p.sign_out(&id).await;
    p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
        .await;
    for (name, server) in [
        ("A number", "https://10.0.0.1"),
        ("A number inside", "https://[::ffff:10.0.0.1]"),
        ("A local name", "https://printer.local"),
        ("With a dot", "https://printer.local."),
        ("This PC's", "https://a.localhost."),
    ] {
        let site = Site::new();
        site.describes(|details| details["authorization_servers"] = json!([server]));
        let id = p.add_site(name, &site);
        assert_eq!(p.press(&id).await, None, "{name}");
        let fault = p.fault(&id).expect("a fault");
        assert!(fault.text.contains("private network"), "{}", fault.text);
    }
    proxy.assert_untouched("the proxy");

    let site = Site::new();
    site.describes(|details| {
        details["authorization_servers"] = json!(["https://login.example.test"]);
    });
    let id = p.add_site("Far", &site);
    assert_eq!(p.press(&id).await, None);
    assert_eq!(p.why(&id), Some(Why::SignInServerNotReached));
    let asked = proxy.seen();
    assert!(!asked.is_empty());
    for seen in asked {
        let what = (seen.verb.as_str(), seen.path.as_str(), seen.raw.as_str());
        assert_eq!(what, ("CONNECT", "login.example.test:443", ""));
        assert!(!seen.head.contains("well-known"), "{}", seen.head);
    }
    assert_eq!(p.names.asked(), Vec::<String>::new(), "the proxy looks up");
}

/// T-MCP6-21: an answer of 1 MB less a byte is taken, one with a byte more isn't, and one that never ends is cut.
#[tokio::test]
async fn s21_the_size_of_an_answer() {
    const MB: usize = 1024 * 1024;
    let p = P::new("s21");
    let padded = |value: &Value, size: usize| -> Reply {
        let text = value.to_string();
        let text = format!("{text}{}", " ".repeat(size - text.len()));
        page(200, &[], "application/json", &text)
    };
    let endless = || {
        let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\r\n";
        vec![
            Step::Send(head.as_bytes().to_vec()),
            Step::Forever(vec![b' '; 256 * 1024]),
        ]
    };
    let mut rows = Vec::new();
    for of_service in [true, false] {
        for (size, want) in [(MB - 1, None), (MB + 1, Some(FAILED)), (0, Some(FAILED))] {
            let site = Site::new();
            let details = if of_service {
                site.details()
            } else {
                site.fa.details()
            };
            let reply = if size == 0 {
                endless()
            } else {
                padded(&details, size)
            };
            if of_service {
                site.page(&site.details_path(), reply);
            } else {
                site.fa.instead(Door::Details, move |_| reply.clone());
            }
            rows.push((site, want, format!("Service {of_service} {size}")));
        }
    }
    let p = &p;
    join_all(rows.iter().map(|(site, want, name)| async move {
        let id = p.add_site(name, site);
        assert_eq!(p.press(&id).await.is_some(), want.is_none(), "{name}");
        assert_eq!(p.why(&id), want.map(|(kind, _)| kind), "{name}");
        p.con.cancel_sign_in(&id).await;
    }))
    .await;
}

/// T-MCP6-21: an answer that comes byte by byte, or stops after its head, ends at the limit for one answer.
#[tokio::test]
async fn s21_a_slow_answer() {
    let limits = Limits {
        answer: Duration::from_millis(200),
        ..Limits::default()
    };
    let p = P::with(
        "s21b",
        Opts {
            limits,
            ..Opts::default()
        },
    );
    let p = &p;
    let rows = [Door::Details, Door::Register].map(|door| [(door, false), (door, true)]);
    join_all(rows.concat().into_iter().map(|(door, drips)| async move {
        let head = "HTTP/1.1 200 OK\r\ncontent-length: 900\r\n\r\n";
        let (site, never) = (Site::new(), Flag::default());
        let rest = if drips {
            Step::Forever(b" ".to_vec())
        } else {
            Step::Until(never.clone())
        };
        let reply = vec![Step::Send(head.as_bytes().to_vec()), rest];
        site.fa.instead(door, move |_| reply.clone());
        let id = p.add_site(&format!("{door:?} {drips}"), &site);
        assert_eq!(p.press(&id).await, None, "{door:?} {drips}");
        assert_eq!(p.why(&id), Some(Why::SignInServerNotReached), "{door:?}");
        never.set();
    }))
    .await;
}

/// T-MCP6-44: svapna's own times for a sign-in.
#[test]
fn s44_the_normal_times() {
    let limits = Limits::default();
    let seconds = [limits.find, limits.answer, limits.sign_in, limits.browser];
    assert_eq!(seconds.map(|time| time.as_secs()), [30, 30, 600, 5]);
}
