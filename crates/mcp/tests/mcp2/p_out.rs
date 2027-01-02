//! Signing out, what else ends a sign-in, and what happens to a renewal that is going on meanwhile: T-MCP6-28, 34, 35, 59 and 64.

use std::time::Duration;

use futures_util::future::join_all;
use serde_json::{Value, json};
use svapna_mcp::{Fault, ToolServerError};
use svapna_protocol::{
    NewToolServer, NewToolServerSetup, Secret, ToolServerFaultKind as Kind,
    ToolServerSignInState as State,
};
use svapna_provider::KeyStoreError;

use crate::env::entered;
use crate::fa::*;
use crate::fs::{Flag, Reply, moved, text_page};
use crate::h::{failed, text};
use crate::h1::{
    KEY, entry_of, hide, kept, pa, service, service_lines, value, with_headers, without_entry,
};
use crate::ks::Op;
use crate::p::*;

/// What FA was told of a sign-out: the token and its kind.
fn told(site: &Site) -> Vec<(String, String)> {
    let of = |name: &str, form: &Fields| field(form, name).unwrap_or_default().to_owned();
    let seen = site.fa.seen(Door::Goodbye).into_iter();
    seen.map(|one| {
        let form = fields_of(&one.raw);
        (of("token", &form), of("token_type_hint", &form))
    })
    .collect()
}

fn of_renewal(n: usize) -> (String, String) {
    (rt(n), "refresh_token".to_owned())
}

/// T-MCP6-34: signing out is done at once, whatever FA says or doesn't, which hears of it once; a running call ends, and the next use needs a sign-in.
#[tokio::test]
async fn s34_signed_out() {
    let rows: [(&str, Option<Reply>); 6] = [
        ("200", None),
        ("400", Some(refusal(400, "invalid_request", ""))),
        ("503", Some(text_page(503, ""))),
        ("a redirect", Some(moved(307, "/revoke?again"))),
        ("hangs up", Some(Vec::new())),
        ("never", Some(held(&Flag::default(), Vec::new()))),
    ];
    join_all(rows.map(|(name, reply)| async move {
        let p = P::new("s34");
        let (site, id) = p.signed("Wiki").await;
        if let Some(reply) = reply {
            site.fa.instead(Door::Goodbye, move |_| reply.clone());
        }
        assert_eq!(p.look("ch1", &id).await, Ok(2));
        let calling = Flag::default();
        let own = calling.clone();
        site.on("tools/call", move |_| held(&own, text_page(200, "")));
        let fingerprint = p.fingerprint(&id);
        let acting = async {
            p.wait("the call is out", || site.fs.sent() == 1).await;
            p.sign_out(&id).await;
            p.assert_nothing_kept(&id, name);
        };
        let (called, ()) = tokio::join!(p.call("ch1", &id), acting);
        calling.set();
        assert_eq!(failed(called), (Kind::OffOrGone, true), "{name}");
        assert_ne!(p.fingerprint(&id), fingerprint, "{name}");
        assert_eq!(p.con.saved_tools(&p.project, &id), None, "{name}");
        p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
            .await;
        assert_eq!(told(&site), [of_renewal(1)], "{name}");
        let called = failed(p.call("ch1", &id).await);
        assert_eq!(called, (Kind::NeedsSignIn, false), "{name}");
        assert_eq!(site.tokens().last(), Some(&String::new()), "{name}");
        assert_eq!(site.fa.count(Door::Goodbye), 1, "{name}: once");
        site.fa.assert_strict();
    }))
    .await;
}

/// T-MCP6-34: FA hears of the access token when there is no other, and of nothing when it named no address or the key store can't be read.
#[tokio::test]
async fn s34_what_is_told() {
    join_all(
        ["access only", "no address", "no key store", "off"].map(|name| async move {
            let p = P::new("s34b");
            let site = Site::new();
            match name {
                "access only" => site
                    .fa
                    .gives(|answer| answer["refresh_token"] = Value::Null),
                "no address" => site.fa.says("revocation_endpoint", Value::Null),
                _ => {}
            }
            let id = p.add_site("Wiki", &site);
            p.sign(&site, &id).await;
            match name {
                "no key store" => {
                    let mut p = p;
                    p.restart();
                    p.ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
                    p.sign_out(&id).await;
                    assert!(!p.list().contains("signIn"), "{name}");
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    assert!(told(&site).is_empty(), "{name}");
                    return;
                }
                "off" => p.set_on(&id, false).await,
                _ => {}
            }
            p.sign_out(&id).await;
            p.assert_nothing_kept(&id, name);
            let want = match name {
                "access only" => vec![(at(1), "access_token".to_owned())],
                "no address" => Vec::new(),
                _ => vec![of_renewal(1)],
            };
            p.wait("FA hears of it", || {
                site.fa.count(Door::Goodbye) == want.len()
            })
            .await;
            tokio::task::yield_now().await;
            assert_eq!(told(&site), want, "{name}");
        }),
    )
    .await;
}

/// T-MCP6-34: what the key store doesn't delete is told to the user and tried again at the next start, and the sign-in is gone all the same.
#[tokio::test]
async fn s34_the_key_store_refuses() {
    let mut p = P::new("s34c");
    let (site, id) = p.signed("Wiki").await;
    p.ks.fail_from(Op::Delete, 1, KeyStoreError::Failed);
    p.sign_out(&id).await;
    let status = p.book.list(&p.project).status;
    assert!(status.keys_left > 0, "{status:?}");
    assert_eq!(p.look("ch1", &id).await, Err(Fault::NeedsSignIn));
    assert_eq!(site.tokens().last(), Some(&String::new()));
    p.ks.heal();
    p.restart();
    p.assert_nothing_kept(&id, "after the next start");
    assert_eq!(p.book.list(&p.project).status.keys_left, 0);
}

/// T-MCP6-34 and O1: a sign-out works while a change from outside waits, which can't bring the sign-in back; only an unreadable list refuses it.
#[tokio::test]
async fn s34_while_a_change_waits() {
    let p = P::new("s34d");
    let (site, id) = p.signed("Wiki").await;
    let text_then = p.list();
    p.put("v = 1\n[[server\n");
    let refused = p.con.sign_out(&id);
    assert!(matches!(refused, Err(ToolServerError::Unreadable)));
    assert_ne!(p.ks.names(), Vec::<String>::new());
    p.put(&text_then.replace("\"Wiki\"", "\"Mine\""));
    p.sign_out(&id).await;
    p.accept().await;
    assert_eq!(p.view(&id).name, "Mine", "the change was still there");
    p.assert_nothing_kept(&id, "after the change");
    p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
        .await;
}

type Edit = fn(&mut NewToolServer, &Site);

fn address_to(server: &mut NewToolServer, text: String) {
    if let NewToolServerSetup::Service { address, .. } = &mut server.setup {
        *address = Secret::new(text);
    }
}

fn key_in(server: &mut NewToolServer, name: &str) {
    if let NewToolServerSetup::Service { header, key, .. } = &mut server.setup {
        name.clone_into(header);
        *key = Some(value(KEY));
    }
}

fn header_named(server: &mut NewToolServer, name: &str) {
    let plain = server.clone();
    *server = with_headers(plain, vec![entered(name, KEY)]);
    if let NewToolServerSetup::Service { header, .. } = &mut server.setup {
        "X-Api-Key".clone_into(header);
    }
}

/// T-MCP6-35, in the app: a key in `Authorization` and another address sign out and are told; anything else keeps the sign-in, which is used as before.
#[tokio::test]
async fn s35_edits_in_the_app() {
    let rows: [(&str, Edit, bool); 9] = [
        ("a key", |s, _| key_in(s, "Authorization"), true),
        ("a header", |s, _| header_named(s, "authorization"), true),
        (
            "a path",
            |s, site| address_to(s, site.fs.url_of("/v2")),
            true,
        ),
        (
            "a question",
            |s, site| address_to(s, format!("{}?team=MARK-QUERY-7", site.url())),
            true,
        ),
        ("a name", |s, _| "Mine".clone_into(&mut s.name), false),
        ("all projects", |s, _| s.all_projects = true, false),
        ("another header", |s, _| header_named(s, "X-Team"), false),
        ("another key", |s, _| key_in(s, "X-Api-Key"), false),
        (
            "the tick",
            |s, site| {
                address_to(s, site.url());
                hide(s, true, None);
            },
            false,
        ),
    ];
    join_all(rows.map(|(name, change, is_gone)| async move {
        let p = P::new("s35");
        let (site, id) = p.signed("Wiki").await;
        let places = p.places(&id);
        let mut server = kept(&p.view(&id));
        change(&mut server, &site);
        p.edit(&id, &server).await;
        if is_gone {
            assert_eq!(p.places(&id), None, "{name}");
            p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
                .await;
            assert_eq!(told(&site), [of_renewal(1)], "{name}");
            let names = p.ks.names();
            for place in places.expect("its places") {
                assert!(!names.iter().any(|n| n.contains(&place)), "{name}");
            }
            return;
        }
        assert_eq!(p.places(&id), places, "{name}");
        assert_eq!(text(p.call("ch1", &id).await), "issue 1", "{name}");
        let last = format!("Bearer {}", at(1));
        assert_eq!(site.tokens().last(), Some(&last), "{name}");
        assert!(told(&site).is_empty(), "{name}");
        let view = serde_json::to_string(&p.view(&id)).expect("JSON");
        for place in places.expect("its places") {
            assert!(!view.contains(&place), "{name}");
        }
    }))
    .await;
}

/// T-MCP6-35: deleting signs out and tells; the switch does neither; a header that was `X-Api-Key` and is now `Authorization` does.
#[tokio::test]
async fn s35_deleted_switched_renamed() {
    join_all(["deleted", "switched", "renamed"].map(|name| async move {
        let p = P::new("s35b");
        let site = Site::new();
        let mut server = service("Wiki", &site.url(), None);
        key_in(&mut server, "X-Api-Key");
        let id = p.add(&server);
        p.sign(&site, &id).await;
        match name {
            "deleted" => p.remove(&id).await,
            "switched" => {
                p.set_on(&id, false).await;
                assert_eq!(p.look("ch1", &id).await, Err(Fault::OffOrGone));
                assert!(p.places(&id).is_some());
                p.set_on(&id, true).await;
                assert_eq!(text(p.call("ch1", &id).await), "issue 1");
                assert_eq!(told(&site).len(), 0);
                return;
            }
            _ => {
                let mut server = kept(&p.view(&id));
                key_in(&mut server, "Authorization");
                p.edit(&id, &server).await;
            }
        }
        p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
            .await;
        assert_eq!(told(&site), [of_renewal(1)], "{name}");
        assert!(!p.list().contains("signIn"), "{name}");
    }))
    .await;
}

/// The list without the line of the sign-in.
fn without_sign_in(text: &str) -> String {
    let lines = text.split_inclusive('\n');
    lines.filter(|line| !line.starts_with("signIn")).collect()
}

/// T-MCP6-35, from outside: what takes the sign-in away deletes it and tells nobody, once it is accepted; while it waits or when it is put back the sign-in goes on.
#[tokio::test]
async fn s35_from_outside() {
    join_all(
        ["taken away", "removed", "another path", "held", "put back"].map(|name| async move {
            let p = P::new("s35c");
            let (site, id) = p.signed("Wiki").await;
            let then = p.list();
            let changed = match name {
                "removed" => without_entry(&then, &id),
                "another path" => then.replace("/mcp\"", "/v2\""),
                _ => without_sign_in(&then),
            };
            assert_ne!(changed, then, "{name}");
            p.put(&changed);
            match name {
                "held" => {}
                "put back" => {
                    let hash = p.book.list(&p.project).status.hash.expect("a hash");
                    p.book.put_back(&hash).expect("put back");
                    p.con.recheck().await;
                }
                _ => p.accept().await,
            }
            match name {
                "held" | "put back" => {
                    assert_eq!(text(p.call("ch1", &id).await), "issue 1", "{name}");
                    assert_eq!(site.tokens().last(), Some(&format!("Bearer {}", at(1))));
                    assert_eq!(p.state(&id), Some(State::Done), "{name}");
                }
                "another path" => {
                    let before = site.tokens().len();
                    assert_eq!(p.look("ch1", &id).await, Err(Fault::NeedsSignIn));
                    assert!(site.tokens()[before..].iter().all(String::is_empty));
                    assert_eq!(p.both(&id), [None, None], "{name}");
                }
                _ => {
                    let mut left = p.ks.names();
                    left.retain(|one| one.contains(&id));
                    assert_eq!(left, Vec::<String>::new(), "{name}");
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
            assert!(told(&site).is_empty(), "{name}: nobody is told");
        }),
    )
    .await;
}

/// T-MCP6-59: at an address that was changed outside nobody gets a token of a sign-in that is in use, or whose renewal is in memory only; the old address and FA aren't asked either, and nothing of it stays.
#[tokio::test]
async fn s59_another_address_from_outside() {
    let rows = ["in use", "in memory only", "in memory only, then stored"];
    join_all(rows.map(|name| async move {
        let p = P::new("s59");
        let (site, id) = p.signed("Wiki").await;
        let other = Site::new();
        if name != "in use" {
            p.ks.fail_from(Op::Write, 1, KeyStoreError::Failed);
            p.clock.on(3_601);
        }
        assert_eq!(text(p.call("ch1", &id).await), "issue 1", "{name}");
        let newest = if name == "in use" { at(1) } else { at(2) };
        assert_eq!(site.tokens().last(), Some(&format!("Bearer {newest}")));
        p.put(&p.list().replace(&site.url(), &other.url()));
        p.accept().await;
        if name == "in memory only, then stored" {
            p.ks.heal();
        }
        assert!(p.places(&id).is_some(), "{name}: the entry still names it");
        let before = (site.fs.seen().len(), site.fa.door.seen().len());
        for chat in ["ch1", "ch2"] {
            let called = failed(p.call(chat, &id).await);
            assert_eq!(called, (Kind::NeedsSignIn, false), "{name}");
        }
        let after = (site.fs.seen().len(), site.fa.door.seen().len());
        assert_eq!(after, before, "{name}");
        assert_ne!(other.fs.seen().len(), 0, "{name}: it was asked");
        for seen in other.fs.seen() {
            let all = format!("{} {}", seen.head, seen.raw);
            assert!(!all.contains("TESTONLY"), "{name}: {all}");
        }
        other.fa.door.assert_untouched("a token");
        assert_eq!(p.both(&id), [None, None], "{name}");
    }))
    .await;
}

/// What happens while FA holds a renewal back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    SignOut,
    Delete,
    SignInAgain,
    TakenAway,
    Off,
    Rename,
    Held,
}

const ACTS: [Act; 7] = [
    Act::SignOut,
    Act::Delete,
    Act::SignInAgain,
    Act::TakenAway,
    Act::Off,
    Act::Rename,
    Act::Held,
];

async fn acts(p: &P, site: &Site, id: &str, act: Act) {
    match act {
        Act::SignOut => p.sign_out(id).await,
        Act::Delete => p.remove(id).await,
        Act::SignInAgain => p.sign(site, id).await,
        Act::TakenAway => {
            p.put(&without_sign_in(&p.list()));
            p.accept().await;
        }
        Act::Off => p.set_on(id, false).await,
        Act::Rename => {
            let server = NewToolServer {
                name: "Mine".to_owned(),
                ..kept(&p.view(id))
            };
            p.edit(id, &server).await;
        }
        Act::Held => p.put(&p.list().replace("\"Wiki\"", "\"Mine\"")),
    }
}

/// One race: the renewal begins, something happens, FA answers; `first` says in which place the sign-in lay.
async fn race(act: Act, first: bool, refuses: bool) {
    let what = format!("{act:?}, first: {first}, refuses: {refuses}");
    let p = P::new("s28");
    let (site, id) = p.signed("Wiki").await;
    let mut n = 1;
    if !first {
        p.clock.on(3_590);
        assert!(p.call("ch0", &id).await.is_ok());
        n = 2;
    }
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    let old = p.places(&id).expect("its places");
    p.clock.on(3_601);
    let hold = site.fa.holds(Door::Renewal);
    let sent = site.fs.sent();
    let acting = async {
        p.wait("FA has the renewal", || site.fa.count(Door::Renewal) == n)
            .await;
        acts(&p, &site, &id, act).await;
        if refuses {
            p.ks.fail_from(Op::Write, 1, KeyStoreError::Failed);
        }
        hold.set();
    };
    let (called, ()) = tokio::join!(p.call("ch1", &id), acting);
    let stays = matches!(act, Act::Off | Act::Rename | Act::Held);
    let new = n + 1;
    if act == Act::Held {
        assert_eq!(text(called), "issue 1", "{what}");
    } else {
        assert!(called.is_err(), "{what}");
        assert_eq!(site.fs.sent(), sent, "{what}: it never goes out");
    }
    match act {
        Act::SignOut | Act::Delete => {
            p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
                .await;
            assert_eq!(told(&site), [of_renewal(new)], "{what}");
        }
        _ => assert!(told(&site).is_empty(), "{what}"),
    }
    if stays {
        if act == Act::Off {
            p.set_on(&id, true).await;
        }
        assert!(p.call("ch2", &id).await.is_ok(), "{what}");
        let last = format!("Bearer {}", at(new));
        assert_eq!(site.tokens().last(), Some(&last), "{what}");
        assert_eq!(site.fa.count(Door::Renewal), n, "{what}: no other");
        return;
    }
    tokio::time::sleep(Duration::from_millis(20)).await;
    for place in &old {
        assert_eq!(p.entries(&id, place), Vec::<String>::new(), "{what}");
    }
    if act == Act::SignInAgain {
        assert_eq!(p.kept(&id)["tokens"]["access"], at(n + 2), "{what}");
        let unused = format!("Bearer {}", at(new));
        assert!(!site.tokens().contains(&unused), "{what}: it goes nowhere");
        assert_ne!(p.places(&id).expect("new ones"), old, "{what}");
    } else {
        assert!(!p.list().contains("signIn"), "{what}");
    }
}

/// T-MCP6-28: a renewal that ends after its sign-in went leaves nothing behind, and one whose server only changed otherwise is kept; from the first place.
#[tokio::test]
async fn s28_from_the_first_place() {
    join_all(ACTS.map(|act| race(act, true, false))).await;
}

/// T-MCP6-28: the same from the second place.
#[tokio::test]
async fn s28_from_the_second_place() {
    join_all(ACTS.map(|act| race(act, false, false))).await;
}

/// T-MCP6-28: the same with a key store that refuses the renewed one, which is then used from memory.
#[tokio::test]
async fn s28_the_key_store_refuses() {
    join_all(ACTS.map(|act| race(act, true, true))).await;
}

/// T-MCP6-64: a use of the old sign-in that ends after a new one is finished, in a 401 or a refused renewal, leaves the new one good for other chats.
#[tokio::test]
async fn s64_an_old_use_after_a_new_sign_in() {
    join_all(["a 401", "a refused renewal"].map(|name| async move {
        let p = P::new("s64");
        let (site, id) = p.signed("Wiki").await;
        assert_eq!(p.look("ch1", &id).await, Ok(2));
        let hold = Flag::default();
        let own = hold.clone();
        if name == "a 401" {
            let (old, answers) = (format!("Bearer {}", at(1)), site.answers());
            site.on("tools/call", move |seen| {
                if seen.header("authorization") == Some(old.as_str()) {
                    held(&own, text_page(401, ""))
                } else {
                    answers(seen)
                }
            });
        } else {
            let refused = refusal(400, "invalid_grant", "");
            site.fa
                .instead(Door::Renewal, move |_| held(&own, refused.clone()));
            p.clock.on(3_601);
        }
        let acting = async {
            p.wait("the old use waits", || {
                site.fs.sent() + site.fa.count(Door::Renewal) == 1
            })
            .await;
            p.sign(&site, &id).await;
            hold.set();
            tokio::time::sleep(Duration::from_millis(30)).await;
        };
        let (called, ()) = tokio::join!(p.call("ch1", &id), acting);
        assert!(called.is_err(), "{name}");
        assert_eq!(p.state(&id), Some(State::Done), "{name}");
        assert_eq!(p.kept(&id)["tokens"]["access"], at(2), "{name}");
        assert_eq!(text(p.call("ch2", &id).await), "issue 1", "{name}");
        let last = format!("Bearer {}", at(2));
        assert_eq!(site.tokens().last(), Some(&last), "{name}");
        assert_eq!(p.state(&id), Some(State::Done), "{name}");
    }))
    .await;
}

/// T-MCP6-35: a sign-in whose places another server's entry names is no sign-in there, and the other one's stays whole.
#[tokio::test]
async fn s05_the_places_of_another() {
    let p = P::new("s05o");
    let (site, id) = p.signed("Wiki").await;
    let [first, second] = p.places(&id).expect("its places");
    let other = "0193a1b2-c3d4-7e5f-8a9b-00000000abcd";
    let lines = service_lines(&site.url());
    let sign_in = format!("signIn = {{ first = \"{first}\", second = \"{second}\" }}");
    let entry = entry_of(other, "Other", &pa(), &format!("{lines}\n{sign_in}"));
    p.put(&format!("{}{entry}", p.list()));
    p.accept().await;
    assert_eq!(p.look("ch1", other).await, Err(Fault::NeedsSignIn));
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    assert_eq!(p.kept(&id)["tokens"]["access"], json!(at(1)));
}
