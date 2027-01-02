//! Which addresses a sign-in may use, and what its answers may hold: T-MCP6-17, 19, 20 and 23.

use futures_util::future::join_all;
use serde_json::{Value, json};
use svapna_mcp::Fault;
use svapna_protocol::{ToolServerSignInFaultKind as Why, ToolServerSignInState as State};

use crate::fa::*;
use crate::fs::{Fs, Reply, moved, page};
use crate::h::text;
use crate::p::*;

const PRIVATE: &str = "it leads into a private network";
const HTTP: &str = "the sign-in page isn't encrypted";

/// The words of the fault when FA has its token address there, or none when that is fine.
async fn token_address(p: &P, n: usize, address: &str) -> Option<String> {
    let site = Site::new();
    site.fa.says("token_endpoint", json!(address));
    let id = p.add_site(&format!("Row {n}"), &site);
    let pressed = p.press(&id).await;
    p.con.cancel_sign_in(&id).await;
    let fault = p.fault(&id);
    assert_eq!(pressed.is_none(), fault.is_some(), "{address}");
    assert_eq!(site.fa.count(Door::Exchange), 0);
    fault.map(|fault| fault.text)
}

async fn refused_as(p: &P, addresses: &[&str], why: Option<&str>) {
    let each = addresses.iter().enumerate();
    let faults = join_all(each.map(|(n, address)| token_address(p, n, address))).await;
    for (address, fault) in addresses.iter().zip(faults) {
        match (why, fault) {
            (None, None) => {}
            (Some(why), Some(fault)) => assert!(fault.contains(why), "{address}: {fault}"),
            (_, fault) => panic!("{address}: {fault:?}"),
        }
    }
}

/// T-MCP6-19, by the text, with the MCP server on this PC: numbers of private and special networks are refused in every form.
#[tokio::test]
async fn s19_private_numbers() {
    let rows = [
        "https://10.0.0.1/token",
        "https://172.16.0.1/token",
        "https://172.31.255.255/token",
        "https://192.168.1.1/token",
        "https://169.254.169.254/token",
        "https://100.64.0.1/token",
        "https://0.0.0.0/token",
        "https://224.0.0.1/token",
        "https://255.255.255.255/token",
        "https://0x0a.1/token",
        "https://167772161/token",
        "https://[::]/token",
        "https://[fe80::1]/token",
        "https://[fc00::1]/token",
        "https://[fd00::1]/token",
        "https://[ff02::1]/token",
        "https://[::ffff:10.0.0.1]/token",
        "https://[::10.0.0.1]/token",
        "https://[64:ff9b::a00:1]/token",
        "https://[2002:a00:1::]/token",
    ];
    refused_as(&P::new("s19"), &rows, Some(PRIVATE)).await;
}

/// T-MCP6-19: this PC's own addresses and public ones may be used; `http` to the web, a user name and a "#" part may not.
#[tokio::test]
async fn s19_what_else_counts() {
    let fine = [
        "http://127.0.0.1:1/token",
        "https://127.9.9.9/token",
        "http://[::1]:1/token",
        "http://localhost:1/token",
        "https://8.8.8.8/token",
        "https://172.32.0.1/token",
        "https://100.128.0.1/token",
        "https://[2606:4700::1111]/token",
        "https://[64:ff9b::808:808]/token",
        "https://login.example.test/token",
    ];
    let p = P::new("s19b");
    refused_as(&p, &fine, None).await;
    let refused = [
        "http://login.example.test/token",
        "http://10.0.0.1/token",
        "https://u:p@login.example.test/token",
        "https://u@login.example.test/token",
        "https://login.example.test/token#part",
    ];
    refused_as(&P::new("s19c"), &refused, Some(HTTP)).await;
    assert_eq!(p.names.asked(), Vec::<String>::new(), "not asked yet");
}

/// The requests of a sign-in that are made before anything is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// The service's details at its own address.
    Own,
    /// The same at another host, which the 401 names.
    Named,
    Details,
    Register,
    Exchange,
}

/// Makes the request go to this address, or to FA's own one that answers so.
fn leads_to(site: &Site, ask: Ask, address: &str) {
    match ask {
        Ask::Own => {}
        Ask::Named => {
            site.is_bare();
            let text = format!("Bearer resource_metadata=\"{address}/details\"");
            site.challenges(&[&text]);
        }
        Ask::Details => {
            let servers = json!([address]);
            site.describes(|details| details["authorization_servers"] = servers);
        }
        Ask::Register => {
            let address = format!("{address}/register");
            site.fa.says("registration_endpoint", json!(address));
        }
        Ask::Exchange => {
            let address = format!("{address}/token");
            site.fa.says("token_endpoint", json!(address));
        }
    }
}

/// Goes the way until it fails; gives the kind and the words of the fault.
async fn until_it_fails(p: &P, name: &str, site: &Site, ask: Ask) -> (Why, String) {
    let id = p.add_site(name, site);
    if let Some((link, _)) = p.press(&id).await {
        assert_eq!(ask, Ask::Exchange, "{name}: a link");
        let _ = visit(&site.fa.allow(&link)).await;
        p.is_over(&id).await;
    }
    p.assert_nothing_kept(&id, name);
    let fault = p.fault(&id).unwrap_or_else(|| panic!("{name}: it worked"));
    (fault.kind, fault.text)
}

/// T-MCP6-20: no request of a sign-in goes to a name that stands for a private address, or to a private number.
#[tokio::test]
async fn s20_private_addresses() {
    let p = P::new("s20");
    p.names.knows("inside.example.test", "192.168.1.1");
    let asks = [Ask::Named, Ask::Details, Ask::Register, Ask::Exchange];
    let places = ["https://inside.example.test", "https://10.0.0.1"];
    let rows = asks.map(|ask| places.map(|place| (ask, place)));
    let p = &p;
    join_all(rows.concat().into_iter().map(|(ask, place)| async move {
        let name = format!("{ask:?} {}", place.trim_start_matches("https://"));
        let site = Site::new();
        leads_to(&site, ask, place);
        // The library itself passes over a number that the 401 names.
        if (ask, place) == (Ask::Named, places[1]) {
            let id = p.add_site(&name, &site);
            assert_eq!(p.press(&id).await, None, "{name}");
            assert!(p.why(&id).is_some(), "{name}");
            return;
        }
        let (kind, words) = until_it_fails(p, &name, &site, ask).await;
        assert_eq!(kind, Why::UnsafeSignIn, "{name}: {words}");
        assert!(words.contains(PRIVATE), "{name}: {words}");
    }))
    .await;
    let asked = p.names.asked();
    assert_ne!(asked.len(), 0);
    assert!(asked.iter().all(|name| name == "inside.example.test"));
}

/// T-MCP6-20: no request of a sign-in follows a redirect to another address, and no secret goes there.
#[tokio::test]
async fn s20_redirects() {
    let p = P::new("s20b");
    let other = Fs::new();
    let asks = [
        Ask::Own,
        Ask::Named,
        Ask::Details,
        Ask::Register,
        Ask::Exchange,
    ];
    let to = other.url_of("/elsewhere");
    let moves = [
        moved(302, &to),
        moved(307, &to),
        moved(307, "http://10.0.0.1/"),
    ];
    let p = &p;
    let rows = asks
        .iter()
        .flat_map(|ask| moves.iter().enumerate().map(move |(n, to)| (*ask, n, to)));
    join_all(rows.map(|(ask, n, to)| async move {
        let (site, far, to) = (Site::new(), Fs::new(), to.clone());
        let door = match ask {
            Ask::Own => {
                site.page(&site.details_path(), to.clone());
                None
            }
            Ask::Named => {
                leads_to(&site, ask, &far.url_of(""));
                None
            }
            Ask::Details => Some(Door::Details),
            Ask::Register => Some(Door::Register),
            Ask::Exchange => Some(Door::Exchange),
        };
        if let Some(door) = door {
            site.fa.instead(door, move |_| to.clone());
        } else {
            far.on("", move |_| to.clone());
        }
        let name = format!("{ask:?} {n}");
        let (kind, words) = until_it_fails(p, &name, &site, ask).await;
        assert_eq!(kind, Why::SignInFailed, "{name}: {words}");
        // Details may lie at more than one address.
        if let Some(door) = door.filter(|door| *door != Door::Details) {
            assert_eq!(site.fa.count(door), 1, "{name}: once");
        }
    }))
    .await;
    other.assert_untouched("a redirect");
}

/// T-MCP6-20: a `POST` follows no redirect at all, one to the same address included.
#[tokio::test]
async fn s20_a_post_stays() {
    let p = P::new("s20c");
    let p = &p;
    let rows = [
        (Ask::Register, Door::Register, "/register?again"),
        (Ask::Exchange, Door::Exchange, "/token?again"),
    ];
    join_all(rows.map(|(ask, door, to)| async move {
        let site = Site::new();
        site.fa.instead(door, move |_| moved(307, to));
        let (kind, _) = until_it_fails(p, &format!("{ask:?}"), &site, ask).await;
        assert_eq!(kind, Why::SignInFailed, "{ask:?}");
        let paths = site.fa.door.seen().into_iter().map(|seen| seen.path);
        assert!(!paths.collect::<Vec<String>>().contains(&to.to_owned()));
    }))
    .await;
}

/// T-MCP6-20: a renewal and the news of a sign-out follow no redirect either, and go to no private address.
#[tokio::test]
async fn s20_after_the_sign_in() {
    let p = P::new("s20d");
    p.names.knows("inside.example.test", "192.168.1.1");
    let other = Fs::new();
    let (site, id) = p.signed("Moved").await;
    let to = moved(307, &other.url_of("/elsewhere"));
    for door in [Door::Renewal, Door::Goodbye] {
        let to = to.clone();
        site.fa.instead(door, move |_| to.clone());
    }
    let inside = Site::new();
    let far = "https://inside.example.test/revoke";
    inside.fa.says("revocation_endpoint", json!(far));
    let inside_id = p.add_site("Inside", &inside);
    p.sign(&inside, &inside_id).await;

    assert_eq!(p.look("ch1", &id).await, Ok(2));
    p.clock.on(3_590);
    let kept = p.kept(&id);
    let used = text(p.call("ch1", &id).await);
    assert_eq!(used, "issue 1", "the token has ten seconds left");
    assert_eq!(p.kept(&id), kept);
    for id in [&id, &inside_id] {
        p.sign_out(id).await;
        assert_ne!(p.state(id), Some(State::Done));
    }
    p.assert_nothing_kept(&id, "signed out all the same");
    p.assert_nothing_kept(&inside_id, "signed out all the same");
    p.wait("both tried", || {
        site.fa.count(Door::Goodbye) == 1 && !p.names.asked().is_empty()
    })
    .await;
    assert_eq!(site.fa.count(Door::Renewal), 1);
    other.assert_untouched("a redirect");
}

/// T-MCP6-23: after the sign-in only its two addresses count, whatever a later answer names, and nobody looks for details again.
#[tokio::test]
async fn s23_two_addresses_and_no_more() {
    let p = P::new("s23");
    let other = Fa::new();
    let (site, id) = p.signed("Wiki").await;
    let (details, pages) = (site.fa.count(Door::Details), site.fs.seen().len());
    let far = other.base();
    let text_of = format!("Bearer resource_metadata=\"{far}/x\"");
    site.challenges(&[&text_of]);
    site.describes(|details| details["authorization_servers"] = json!([far]));
    for name in ["token_endpoint", "revocation_endpoint"] {
        site.fa.says(name, json!(format!("{far}/token")));
    }
    site.fa.gives(move |answer| {
        answer["token_endpoint"] = json!(format!("{far}/token"));
        answer["issuer"] = json!(far);
    });
    for n in 1..=2 {
        site.fa.spoils();
        assert_eq!(text(p.call("ch1", &id).await), "issue 1");
        assert_eq!(site.fa.count(Door::Renewal), n);
    }
    p.sign_out(&id).await;
    p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
        .await;
    assert_eq!(site.fa.count(Door::Details), details);
    let new = site.fs.seen().split_off(pages);
    assert!(new.iter().all(|seen| seen.verb != "GET"), "{new:?}");
    other.door.assert_untouched("another address");
    site.fa.assert_strict();
}

/// T-MCP6-23: a kept address that svapna wouldn't take is never used, and the sign-in stays.
#[tokio::test]
async fn s23_a_kept_address_that_is_not_allowed() {
    let p = P::new("s23b");
    let p = &p;
    let rows = ["http://10.0.0.1/", "https://u:p@evil.example/"];
    join_all(rows.iter().enumerate().map(|(n, address)| async move {
        let site = Site::new();
        let id = p.add_site(&format!("Row {n}"), &site);
        p.sign(&site, &id).await;
        let [first, _] = p.places(&id).expect("its places");
        let mut kept = p.kept(&id);
        kept["tokenUrl"] = json!(address);
        p.lay(&id, &first, &kept.to_string(), &first);
        site.fa.spoils();
        let called = p.call("ch1", &id).await.expect_err("no renewal");
        assert_eq!(called.fault, Fault::SignInNotReached);
        assert!(!called.may_have_run);
        assert_eq!(p.kept(&id), kept, "{address}");
        assert_eq!(site.fa.count(Door::Renewal), 0);
    }))
    .await;
    assert_eq!(p.names.asked(), Vec::<String>::new());
}

type Change = fn(&mut Value);

/// The answers with tokens that svapna takes.
const TAKEN: [(&str, Change); 8] = [
    ("small letters", |a| a["token_type"] = json!("bearer")),
    ("capitals", |a| a["token_type"] = json!("BEARER")),
    ("no rights", |a| a["scope"] = Value::Null),
    ("fewer rights", |a| a["scope"] = json!("read")),
    ("no renewal token", |a| a["refresh_token"] = Value::Null),
    ("no end", |a| a["expires_in"] = Value::Null),
    ("a far end", |a| {
        a["expires_in"] = json!(1_000_000_000_000_000_000_u64);
    }),
    ("unknown fields", |a| a["id_token"] = json!("MARK")),
];

/// The answers it doesn't take; `None` stands for one that isn't such an answer at all.
const NOT_TAKEN: [(&str, Option<Change>); 15] = [
    ("no kind", Some(|a| a["token_type"] = Value::Null)),
    ("mac", Some(|a| a["token_type"] = json!("mac"))),
    ("DPoP", Some(|a| a["token_type"] = json!("DPoP"))),
    ("empty", Some(|a| a["access_token"] = json!(""))),
    ("missing", Some(|a| a["access_token"] = Value::Null)),
    ("a number", Some(|a| a["access_token"] = json!(5))),
    ("a space", Some(|a| a["access_token"] = json!("BAD 1"))),
    (
        "a line end",
        Some(|a| a["access_token"] = json!("BAD\r\nX: y")),
    ),
    ("a letter", Some(|a| a["access_token"] = json!("BAD\u{e9}"))),
    ("a null", Some(|a| a["access_token"] = json!("BAD\u{0}"))),
    (
        "too long",
        Some(|a| a["access_token"] = json!("B".repeat(16_400))),
    ),
    ("negative", Some(|a| a["expires_in"] = json!(-5))),
    ("a text as end", Some(|a| a["expires_in"] = json!("soon"))),
    (
        "an error in it",
        Some(|a| a["error"] = json!("server_error")),
    ),
    ("a web page", None),
];

fn web_page() -> Reply {
    page(200, &[], "text/html", "<html></html>")
}

/// T-MCP6-17 at the exchange: what svapna takes is kept and used; without rights, those it asked for count.
#[tokio::test]
async fn s17_taken_at_the_exchange() {
    let p = P::new("s17");
    let p = &p;
    let long: Change = |a| a["access_token"] = json!("L".repeat(12_000));
    let rows = TAKEN.into_iter().chain([("a long one", long)]);
    join_all(rows.map(|(name, change)| async move {
        let site = Site::new();
        site.fa.gives(change);
        let id = p.add_site(name, &site);
        p.sign(&site, &id).await;
        assert_eq!(text(p.call("ch1", &id).await), "issue 1", "{name}");
        let shown = p.sign_in(&id).expect("a sign-in");
        let rights = shown.rights.expect("rights").join(" ");
        let want = match name {
            "fewer rights" => "read",
            _ => "read offline_access",
        };
        assert_eq!(rights, want, "{name}");
        assert_eq!(shown.renews, name != "no renewal token", "{name}");
        assert_eq!(site.fa.count(Door::Renewal), 0, "{name}");
    }))
    .await;
}

/// T-MCP6-17 at the exchange: what it doesn't take ends the attempt, goes out once, and leaves the old sign-in as it was.
#[tokio::test]
async fn s17_not_taken_at_the_exchange() {
    let p = P::new("s17b");
    let p = &p;
    join_all(NOT_TAKEN.map(|(name, change)| async move {
        let site = Site::new();
        let id = p.add_site(name, &site);
        p.sign(&site, &id).await;
        let kept = (p.places(&id), p.kept(&id));
        match change {
            Some(change) => site.fa.gives(change),
            None => site.fa.after(Door::Exchange, |_, _| web_page()),
        }
        let link = p.link(&id).await;
        let _ = visit(&site.fa.allow(&link)).await;
        p.is_over(&id).await;
        assert_eq!(p.why(&id), Some(Why::SignInFailed), "{name}");
        assert_eq!((p.places(&id), p.kept(&id)), kept, "{name}");
        assert_eq!(site.fa.count(Door::Exchange), 2, "{name}");
        assert_eq!(text(p.call("ch1", &id).await), "issue 1", "{name}");
        let tokens = site.tokens();
        let first = format!("Bearer {}", at(1));
        let others = tokens.iter().filter(|t| !t.is_empty() && **t != first);
        assert_eq!(others.count(), 0, "{name}");
    }))
    .await;
}

/// T-MCP6-17: an answer that breaks off in its middle fails like one that can't be used, and the code isn't sent again.
#[tokio::test]
async fn s17_broken_off() {
    let p = P::new("s17d");
    let site = Site::new();
    site.fa.after(Door::Exchange, |_, _| broken());
    let id = p.add_site("Wiki", &site);
    let link = p.link(&id).await;
    let _ = visit(&site.fa.allow(&link)).await;
    p.is_over(&id).await;
    assert_eq!(site.fa.count(Door::Exchange), 1);
    p.assert_nothing_kept(&id, "broken off");
    assert_eq!(p.why(&id), Some(Why::SignInFailed));
}

/// Renews each row's sign-in with ten seconds left, and looks at what was used and kept.
async fn renewed(label: &str, rows: Vec<(&'static str, Option<Change>)>, is_taken: bool) {
    let p = P::new(label);
    let p = &p;
    let signed = join_all(rows.iter().map(|(name, _)| p.signed(name))).await;
    // With the connection open, the call is one request and so one renewal.
    for (_, id) in &signed {
        assert_eq!(p.look("ch1", id).await, Ok(2));
    }
    p.clock.on(3_590);
    join_all(
        rows.into_iter()
            .zip(signed)
            .map(|(row, (site, id))| async move {
                let (name, change) = row;
                match change {
                    Some(change) => site.fa.gives(change),
                    None => site.fa.after(Door::Renewal, |_, _| web_page()),
                }
                let before = p.kept(&id);
                assert_eq!(text(p.call("ch1", &id).await), "issue 1", "{name}");
                let used = site.tokens().pop().expect("a request");
                let token = if is_taken { at(2) } else { at(1) };
                assert_eq!(used, format!("Bearer {token}"), "{name}");
                let kept = p.kept(&id);
                assert_eq!(kept == before, !is_taken, "{name}");
                let keeps_old = !is_taken || name == "no renewal token";
                let renewal = if keeps_old { rt(1) } else { rt(2) };
                assert_eq!(kept["tokens"]["renewal"], renewal, "{name}");
                let rights = if name == "fewer rights" {
                    json!(["read"])
                } else {
                    json!(["read", "offline_access"])
                };
                assert_eq!(kept["granted"], rights, "{name}");
            }),
    )
    .await;
}

/// T-MCP6-17 and 27 at a renewal: what svapna takes is used and kept; without a new renewal token or rights the old ones stay.
#[tokio::test]
async fn s17_taken_at_a_renewal() {
    let rows = TAKEN.map(|(name, change)| (name, Some(change)));
    renewed("s17e", rows.into(), true).await;
}

/// T-MCP6-17 at a renewal: what svapna doesn't take changes nothing, and the old token is used to its end.
#[tokio::test]
async fn s17_not_taken_at_a_renewal() {
    renewed("s17f", NOT_TAKEN.into(), false).await;
}
