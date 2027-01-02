//! What is kept of a sign-in, where, and what a crash or a refusing key store leaves, and which of it is secret: T-MCP6-1 to 6, 58, 66 and 68.

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use serde_json::json;
use svapna_mcp::{Fault, Step, sha256_hex};
use svapna_protocol::{
    ToolServerFaultKind as Kind, ToolServerSignInFaultKind as Why, ToolServerSignInState as State,
    ToolServersFault, ToolServersState,
};
use svapna_provider::KeyStoreError;

use crate::env::entered;
use crate::fa::*;
use crate::fs::Flag;
use crate::h::{failed, text};
use crate::h1::{
    KEY, entry_of, hide, pa, program_lines, service, service_lines, service_with, uid, value,
    with_headers, without_entry,
};
use crate::ks::{Op, long_key};
use crate::p::*;

/// How often svapna deletes to empty one place.
const PARTS: usize = 29;

/// The newest token that a use sends.
fn last_token(site: &Site) -> String {
    site.tokens().pop().expect("a request")
}

fn bearer(n: usize) -> String {
    format!("Bearer {}", at(n))
}

/// T-MCP6-1: a sign-in lies in one of its two places, a renewal changes nothing but that, and a new one has new places and a new entry; kept values up to the limit are no hindrance.
#[tokio::test]
async fn s01_what_is_kept_and_where() {
    let mut p = P::new("s01");
    let site = Site::new();
    let whole = |seed| long_key(16_384, seed);
    let server = service_with("Wiki", &site.url(), "X-Api-Key", Some(value(&whole(1))));
    let more = [2, 3, 4].map(|n| entered(&format!("X-More-{n}"), &whole(n)));
    let id = p.add(&with_headers(server, more.into()));
    let before = p.fingerprint(&id);
    p.sign(&site, &id).await;
    let places = p.places(&id).expect("its places");
    assert_ne!(places[0], places[1]);
    assert!(matches!(p.both(&id), [Some(_), None]), "the first place");
    let (files, fingerprint) = (p.files(), p.fingerprint(&id));
    assert_ne!(fingerprint, before);

    // The second one is three parts longer, so a shorter one after it would leave some behind.
    for (n, in_second) in [(2, true), (3, false), (4, true)] {
        let long = if n == 2 {
            "r".repeat(3_600)
        } else {
            String::new()
        };
        site.fa.gives(move |answer| {
            let renewal = answer["refresh_token"].as_str().expect("a token");
            answer["refresh_token"] = json!(format!("{renewal}{long}"));
        });
        p.clock.on(3_590);
        assert!(p.call("ch1", &id).await.is_ok());
        let both = p.both(&id);
        assert_eq!(
            [both[0].is_some(), both[1].is_some()],
            [!in_second, in_second]
        );
        assert_eq!(p.kept(&id)["number"], n);
        assert_eq!(
            (p.files(), p.fingerprint(&id)),
            (files.clone(), fingerprint.clone())
        );
        p.restart();
        assert!(p.call("ch1", &id).await.is_ok());
        assert_eq!(last_token(&site), bearer(n), "after a new start");
    }
    let parts = p.entries(&id, &places[1]).len();
    assert!(parts <= 3, "the long one's parts are gone: {parts}");

    p.sign(&site, &id).await;
    let new = p.places(&id).expect("its places");
    assert!(new.iter().all(|place| !places.contains(place)));
    assert_ne!(p.fingerprint(&id), fingerprint);
    for place in &places {
        assert_eq!(p.entries(&id, place), Vec::<String>::new());
    }
    assert!(matches!(p.both(&id), [Some(_), None]));
    p.swept(&[&at(1), &at(4), &at(5), &rt(4)]);
}

fn sign_in_line(first: &str, second: &str) -> String {
    format!("signIn = {{ first = \"{first}\", second = \"{second}\" }}")
}

/// T-MCP6-2: an entry whose sign-in can't be right makes the list unreadable.
#[tokio::test]
async fn s02_an_entry_that_cannot_be_right() {
    let p = P::new("s02");
    let (one, two, key) = (uid(1), uid(2), uid(3));
    let good = sign_in_line(&one, &two);
    let here = service_lines("https://tools.example.test/mcp");
    let other = here.replace("\"Authorization\"", "\"X-Api-Key\"");
    let rows = [
        ("whole", format!("{here}\n{good}"), true),
        (
            "only first",
            format!("{here}\nsignIn = {{ first = \"{one}\" }}"),
            false,
        ),
        (
            "only second",
            format!("{here}\nsignIn = {{ second = \"{two}\" }}"),
            false,
        ),
        (
            "the same",
            format!("{here}\n{}", sign_in_line(&one, &one)),
            false,
        ),
        (
            "no id",
            format!("{here}\n{}", sign_in_line(&one, "two")),
            false,
        ),
        ("a text", format!("{here}\nsignIn = \"{one}\""), false),
        (
            "a program",
            format!("{}\n{good}", program_lines("npx")),
            false,
        ),
        ("a key", format!("{here}\nkey = \"{key}\"\n{good}"), false),
        (
            "a header in plain",
            format!("{other}\nheaders = {{ authorization = \"x\" }}\n{good}"),
            false,
        ),
        (
            "a kept header",
            format!("{other}\nheaders = {{ authorization = {{ secret = \"{key}\" }} }}\n{good}"),
            false,
        ),
        (
            "another key",
            format!("{other}\nkey = \"{key}\"\n{good}"),
            true,
        ),
    ];
    for (name, lines, is_fine) in rows {
        p.put(&format!(
            "v = 1\n{}",
            entry_of(&uid(9), "Wiki", &pa(), &lines)
        ));
        let status = p.book.list(&p.project).status;
        let want = (!is_fine).then_some(ToolServersFault::BadEntry);
        assert_eq!(status.fault, want, "{name}");
        let is_read = status.state != ToolServersState::Unreadable;
        assert_eq!(is_read, is_fine, "{name}");
    }
}

/// T-MCP6-2: a place that is another kept value's id is a bad entry too, and that value stays.
#[tokio::test]
async fn s02_the_id_of_another_value() {
    let mut p = P::new("s02b");
    let address = "https://tools.example.test/mcp?team=MARK-QUERY-7";
    let mut server = service_with("Wiki", address, "X-Api-Key", Some(value(KEY)));
    hide(&mut server, false, None);
    let id = p.add(&with_headers(server, vec![entered("X-Team", KEY)]));
    let (list, names) = (p.list(), p.ks.names());
    let ids: Vec<String> = names
        .iter()
        .filter(|name| name.ends_with("-0"))
        .map(|name| name[name.len() - 38..name.len() - 2].to_owned())
        .collect();
    assert_eq!(ids.len(), 3, "the key, the header and the rest");
    for one in ids {
        p.put(&format!(
            "{}\n{}\n",
            list.trim_end(),
            sign_in_line(&one, &uid(2))
        ));
        let status = p.book.list(&p.project).status;
        assert_eq!(status.fault, Some(ToolServersFault::BadEntry), "{one}");
        p.put(&list);
        p.restart();
        assert_eq!(p.ks.names(), names);
        assert_eq!(p.view(&id).name, "Wiki");
    }
}

/// What is made while the camera runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    First,
    Second,
    SignOut,
    Delete,
}

/// Takes an image after each step of a change and at five calls of the key store in between.
fn films(p: &P) -> Camera {
    let camera = p.camera();
    let own = camera.clone();
    p.book.set_step_hook(Arc::new(move |step: Step| {
        own.shoots(&format!("{step:?}"));
    }));
    for nth in [1, 2] {
        camera.shoots_at(Op::Write, nth);
    }
    for nth in [1, PARTS / 2, PARTS, 2 * PARTS] {
        camera.shoots_at(Op::Delete, nth);
    }
    camera
}

/// T-MCP6-3: whatever a crash leaves of a sign-in, a sign-out or a deletion, the next start makes it all as it was or all done.
#[tokio::test]
async fn s03_a_crash_in_a_change() {
    join_all(
        [Act::First, Act::Second, Act::SignOut, Act::Delete].map(|act| async move {
            let p = P::new("s03");
            let site = Site::new();
            let id = p.add_site("Wiki", &site);
            if act != Act::First {
                p.sign(&site, &id).await;
            }
            let before = (p.list(), p.ks.entries());
            let camera = if matches!(act, Act::First | Act::Second) {
                let link = p.link(&id).await;
                let camera = films(&p);
                let _ = visit(&site.fa.allow(&link)).await;
                p.is_signed(&id).await;
                camera
            } else {
                let camera = films(&p);
                if act == Act::Delete {
                    p.remove(&id).await;
                } else {
                    p.sign_out(&id).await;
                }
                camera
            };
            p.book.set_step_hook(Arc::new(|_: Step| {}));
            p.ks.heal();
            let after = (p.list(), p.ks.entries());
            let images = camera.taken();
            assert!(images.len() >= 7, "{act:?}: {}", images.len());
            for image in images {
                let what = format!("{act:?}, {}", image.name);
                let is_early = ["Write 1", "Write 2", "Recorded", "ValuesKept"];
                let want = if is_early.contains(&image.name.as_str()) {
                    &before
                } else {
                    &after
                };
                let p = p.start(image);
                assert_eq!(p.list(), want.0, "{what}");
                assert_eq!(p.ks.entries(), want.1, "{what}");
                let status = p.book.list(&p.project).status;
                assert_eq!(status.state, ToolServersState::Ok, "{what}");
                assert_eq!(status.keys_left, 0, "{what}");
            }
        }),
    )
    .await;
}

/// T-MCP6-4: after a crash while a renewed sign-in is kept the whole one with the highest number counts; where that is the older one, its used-up token is refused once and svapna asks for a new sign-in.
#[tokio::test]
async fn s04_a_crash_in_a_renewal() {
    join_all([true, false].map(|from_first| async move {
        let p = P::new("s04");
        let site = Site::new();
        site.fa.gives(|answer| {
            let access = answer["access_token"].as_str().expect("a token");
            answer["access_token"] = json!(format!("{access}{}", "a".repeat(2_500)));
        });
        let id = p.add_site("Wiki", &site);
        p.sign(&site, &id).await;
        if !from_first {
            p.clock.on(3_590);
            assert!(p.call("ch0", &id).await.is_ok());
        }
        let places = p.places(&id).expect("its places");
        let old = usize::from(!from_first);
        let writes = p.entries(&id, &places[old]).len();
        assert!(writes >= 4, "three parts and the head: {writes}");
        assert_eq!(p.look("ch1", &id).await, Ok(2));
        p.clock.on(3_601);
        let camera = p.camera();
        for nth in [1, 2, writes] {
            camera.shoots_at(Op::Write, nth);
        }
        for nth in [1, PARTS + 1, PARTS + PARTS / 2] {
            camera.shoots_at(Op::Delete, nth);
        }
        assert!(p.call("ch1", &id).await.is_ok());
        p.ks.heal();
        let images = camera.taken();
        assert_eq!(images.len(), 6);
        for image in images {
            let what = format!("from the first: {from_first}, {}", image.name);
            let is_whole = [PARTS + 1, PARTS + PARTS / 2]
                .iter()
                .any(|nth| image.name == format!("Delete {nth}"));
            let p = p.start(image);
            let asked = site.fa.count(Door::Renewal);
            let called = p.call("ch1", &id).await;
            if is_whole {
                assert_eq!(text(called), "issue 1", "{what}");
                assert_eq!(site.fa.count(Door::Renewal), asked, "{what}");
            } else {
                assert_eq!(failed(called), (Kind::SignInAgain, false), "{what}");
                assert_eq!(p.state(&id), Some(State::Again), "{what}");
                let called = failed(p.call("ch1", &id).await);
                assert_eq!(called, (Kind::SignInAgain, false), "{what}");
                assert_eq!(site.fa.count(Door::Renewal), asked + 1, "{what}");
            }
            let _ = p.kept(&id);
        }
    }))
    .await;
}

/// What the test lays into the two places; the first one holds odd numbers, the second one even ones.
#[derive(Clone, Copy)]
enum Lies {
    Nothing,
    Whole(u64),
    PartMissing,
    WrongHash,
    NoJson,
    OtherVersion,
    OtherPath,
    OtherQuery,
}

fn lays(p: &P, (site, id): (&Site, &str), place: &str, lies: Lies) {
    let like = &p.places(id).expect("its places")[0];
    let mut kept = p.held(id, like).expect("a sign-in");
    let other = |rest: &str| json!(sha256_hex(format!("{}{rest}", site.url()).as_bytes()));
    match lies {
        Lies::Nothing => return,
        Lies::Whole(number) => kept["number"] = json!(number),
        Lies::OtherVersion => kept["v"] = json!(9),
        Lies::OtherPath => kept["address"] = other("/x"),
        Lies::OtherQuery => kept["address"] = other("?team=7"),
        Lies::PartMissing | Lies::WrongHash | Lies::NoJson => {}
    }
    if matches!(lies, Lies::NoJson) {
        p.lay(id, place, "TESTONLY no JSON", like);
        return;
    }
    p.lay(id, place, &kept.to_string(), like);
    let last = p.entries(id, place).pop().expect("a part");
    match lies {
        Lies::PartMissing => p.ks.tamper(&last, None),
        Lies::WrongHash => p.ks.tamper(&last, Some("TESTONLY another text")),
        _ => {}
    }
}

/// T-MCP6-5: of two places the whole one with the highest number counts, for this whole address only; what is older, broken or for another address is emptied.
#[tokio::test]
async fn s05_what_counts() {
    let rows = [
        (
            "the second is newer",
            Lies::Whole(3),
            Lies::Whole(4),
            Some(1),
        ),
        (
            "the first is newer",
            Lies::Whole(5),
            Lies::Whole(4),
            Some(0),
        ),
        (
            "a part is missing",
            Lies::Whole(5),
            Lies::PartMissing,
            Some(0),
        ),
        ("a wrong hash", Lies::Whole(5), Lies::WrongHash, Some(0)),
        ("no JSON", Lies::Whole(5), Lies::NoJson, Some(0)),
        (
            "another version",
            Lies::Whole(5),
            Lies::OtherVersion,
            Some(0),
        ),
        ("only the second", Lies::Nothing, Lies::Whole(2), Some(1)),
        ("both broken", Lies::NoJson, Lies::WrongHash, None),
        ("another path", Lies::OtherPath, Lies::Nothing, None),
        ("another question", Lies::OtherQuery, Lies::Nothing, None),
    ];
    join_all(rows.map(|(name, first, second, want)| async move {
        let mut p = P::new("s05");
        let (site, id) = p.signed("Wiki").await;
        let places = p.places(&id).expect("its places");
        lays(&p, (&site, &id), &places[1], second);
        lays(&p, (&site, &id), &places[0], first);
        if matches!(first, Lies::Nothing) {
            for entry in p.entries(&id, &places[0]) {
                p.ks.tamper(&entry, None);
            }
        }
        p.restart();
        let before = site.tokens().len();
        let called = p.call("ch1", &id).await;
        let both = p.both(&id);
        let filled = [both[0].is_some(), both[1].is_some()];
        assert_eq!(filled, [want == Some(0), want == Some(1)], "{name}");
        if want.is_some() {
            assert_eq!(text(called), "issue 1", "{name}");
            assert_eq!(last_token(&site), bearer(1), "{name}");
        } else {
            assert_eq!(failed(called), (Kind::NeedsSignIn, false), "{name}");
            let sent = &site.tokens()[before..];
            assert!(sent.iter().all(String::is_empty), "{name}");
            assert_eq!(p.state(&id), Some(State::Needed), "{name}");
        }
    }))
    .await;
}

/// T-MCP6-5: while one place can't be read, or the list can't, nothing is asked and nothing is emptied.
#[tokio::test]
async fn s05_not_now() {
    let mut p = P::new("s05b");
    let (site, id) = p.signed("Wiki").await;
    let places = p.places(&id).expect("its places");
    lays(&p, (&site, &id), &places[1], Lies::Whole(4));
    p.restart();
    let (entries, list) = (p.ks.entries(), p.list());
    let asked = |site: &Site| (site.fs.seen().len(), site.fa.door.seen().len());
    let before = asked(&site);
    let of_first = p.entries(&id, &places[0]).len();
    p.ks.fail_from(Op::Read, of_first + 1, KeyStoreError::Unavailable);
    let called = failed(p.call("ch1", &id).await);
    assert_eq!(called, (Kind::KeyUnavailable, false));
    assert_eq!(p.state(&id), Some(State::Unavailable));
    p.ks.heal();
    p.put("v = 1\n[[server\n");
    assert_eq!(p.look("ch1", &id).await, Err(Fault::ListUnreadable));
    assert_eq!((asked(&site), p.ks.entries()), (before, entries));
    p.put(&list);
    assert!(
        p.call("ch1", &id).await.is_ok(),
        "once it can be read again"
    );
    assert_eq!(p.kept(&id)["number"], 4);
}

/// T-MCP6-6: a sign-in that the key store doesn't take leaves nothing of itself, and an older one goes on working.
#[tokio::test]
async fn s06_a_sign_in_is_not_stored() {
    join_all([false, true].map(|has_old| async move {
        let p = P::new("s06");
        let site = Site::new();
        let id = p.add_site("Wiki", &site);
        if has_old {
            p.sign(&site, &id).await;
        }
        let before = (p.list(), p.ks.entries());
        let link = p.link(&id).await;
        p.ks.fail_from(Op::Write, 2, KeyStoreError::Failed);
        let _ = visit(&site.fa.allow(&link)).await;
        p.is_over(&id).await;
        p.ks.heal();
        assert_eq!(p.why(&id), Some(Why::SignInNotStored));
        assert_eq!((p.list(), p.ks.entries()), before);
        assert_eq!(p.call("ch1", &id).await.is_ok(), has_old);
    }))
    .await;
}

/// T-MCP6-6: a renewed sign-in that the key store doesn't take is used from memory, without asking FA again, and written at the next use that works.
#[tokio::test]
async fn s06_a_renewal_is_not_stored() {
    join_all(["refused", "read back wrong"].map(|name| async move {
        let mut p = P::new("s06b");
        let (site, id) = p.signed("Wiki").await;
        let places = p.places(&id).expect("its places");
        assert_eq!(p.look("ch1", &id).await, Ok(2));
        p.clock.on(3_601);
        let hold = site.fa.holds(Door::Renewal);
        let acting = async {
            p.wait("FA has the renewal", || site.fa.count(Door::Renewal) == 1)
                .await;
            if name == "refused" {
                p.ks.fail_from(Op::Write, 1, KeyStoreError::Failed);
            } else {
                let (ks, start) = (p.ks.clone(), places[1].clone());
                p.ks.run_at(Op::Read, 1, move || {
                    let mut names = ks.names();
                    names.retain(|one| one.ends_with(&format!("{start}-1")));
                    ks.tamper(&names[0], Some("TESTONLY another text"));
                });
            }
            hold.set();
        };
        let (called, ()) = tokio::join!(p.call("ch1", &id), acting);
        assert_eq!(text(called), "issue 1", "{name}");
        if name == "refused" {
            assert!(p.call("ch1", &id).await.is_ok(), "refused again");
            assert!(p.held(&id, &places[0]).is_some(), "the old one is there");
            p.ks.heal();
        }
        assert!(p.call("ch1", &id).await.is_ok(), "{name}");
        assert_eq!(last_token(&site), bearer(2), "{name}");
        assert_eq!(p.kept(&id)["number"], 2, "{name}");
        p.restart();
        assert!(p.call("ch1", &id).await.is_ok(), "{name}");
        assert_eq!(last_token(&site), bearer(2), "{name}");
        assert_eq!(site.fa.count(Door::Renewal), 1, "{name}");
    }))
    .await;
}

/// T-MCP6-6: when svapna ends with a renewed sign-in only in memory, the next start ends in `again`; signed out or deleted, nothing of it is used.
#[tokio::test]
async fn s06_only_in_memory() {
    join_all(["ends", "signed out", "deleted"].map(|name| async move {
        let mut p = P::new("s06c");
        let (site, id) = p.signed("Wiki").await;
        assert_eq!(p.look("ch1", &id).await, Ok(2));
        p.ks.fail_from(Op::Write, 1, KeyStoreError::Failed);
        p.clock.on(3_601);
        assert!(p.call("ch1", &id).await.is_ok());
        let sent = site.tokens().len();
        let fault = match name {
            "ends" => {
                p.ks.heal();
                p.restart();
                Kind::SignInAgain
            }
            "signed out" => {
                p.sign_out(&id).await;
                Kind::NeedsSignIn
            }
            _ => {
                p.remove(&id).await;
                Kind::OffOrGone
            }
        };
        assert_eq!(failed(p.call("ch1", &id).await), (fault, false), "{name}");
        assert!(site.tokens()[sent..].iter().all(String::is_empty), "{name}");
        if name == "ends" {
            assert_eq!(p.state(&id), Some(State::Again));
            return;
        }
        p.wait("FA hears of it", || site.fa.count(Door::Goodbye) == 1)
            .await;
        let told = site.fa.last(Door::Goodbye);
        assert_eq!(field(&told, "token"), Some(rt(2).as_str()), "{name}");
    }))
    .await;
}

/// T-MCP6-1: a server without a sign-in stays as it was before there were any.
#[tokio::test]
async fn s01_nothing_without_a_press() {
    let p = P::new("s01b");
    let site = Site::new();
    let id = p.add(&service("Wiki", &site.url(), None));
    let files = p.files();
    assert_eq!(p.look("ch1", &id).await, Err(Fault::NeedsSignIn));
    assert_eq!(p.files(), files);
    p.assert_nothing_kept(&id, "before a press");
}

const APP_SECRET: &str = "TESTONLY-CSECRET-kZqWvTnBxLmPdRsYhGfJ";

/// What svapna's memories may not hold, each as `name: value`, in the order of their letters; `None` while that can't be told.
fn counted(p: &P) -> Option<Vec<String>> {
    let all = p.book.secrets()?;
    let each = all.iter();
    let lines = each.map(|(name, secret)| format!("{name}: {}", secret.expose()));
    let mut lines: Vec<String> = lines.collect();
    lines.sort();
    Some(lines)
}

/// The same lines for the app's secret and the tokens of the first `n` answers.
fn of_tokens(n: usize) -> Vec<String> {
    let tokens = (1..=n).flat_map(|one| [at(one), rt(one)]);
    let all = tokens.chain([APP_SECRET.to_owned()]);
    let mut lines: Vec<String> = all.map(|secret| format!("svapna key: {secret}")).collect();
    lines.sort();
    lines
}

/// A sign-in of an app that has a secret.
async fn signed_as_an_app(p: &P) -> (Site, String) {
    let site = Site::new();
    site.fa.gives_secret("client_secret_post", APP_SECRET, 0);
    let id = p.add_site("Wiki", &site);
    p.sign(&site, &id).await;
    (site, id)
}

/// T-MCP6-58: the secrets of a sign-in count before anyone uses it in this run, the old tokens after a renewal too, and nothing else of it; while the key store can't be read, nobody can tell.
#[tokio::test]
async fn s58_what_is_secret_of_a_sign_in() {
    let mut p = P::new("s58");
    let (site, id) = signed_as_an_app(&p).await;
    p.restart();
    for answers in [1, 2] {
        if answers == 2 {
            p.clock.on(3_590);
            assert!(p.call("ch1", &id).await.is_ok());
            assert_eq!(site.fa.count(Door::Renewal), 1);
        }
        p.ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
        assert_eq!(counted(&p), None, "{answers}");
        p.ks.heal();
        assert_eq!(counted(&p), Some(of_tokens(answers)), "{answers}");
    }
}

/// T-MCP6-58: they still count once the sign-in is gone, also when nobody used it in this run.
#[tokio::test]
async fn s58_secret_after_it_is_gone() {
    let ways = ["signed out", "deleted", "taken out outside"];
    let rows = ways.map(|way| [true, false].map(|is_used| (way, is_used)));
    join_all(rows.into_iter().flatten().map(|(way, is_used)| async move {
        let mut p = P::new("s58b");
        let (_site, id) = signed_as_an_app(&p).await;
        if !is_used {
            p.restart();
        }
        match way {
            "signed out" => p.sign_out(&id).await,
            "deleted" => p.remove(&id).await,
            _ => {
                p.put(&without_entry(&p.list(), &id));
                p.accept().await;
            }
        }
        p.assert_nothing_kept(&id, way);
        assert_eq!(counted(&p), Some(of_tokens(1)), "{way}, used: {is_used}");
    }))
    .await;
}

/// T-MCP6-66: the old tokens count too once the server has another address, changed outside and accepted, also when nobody used the sign-in in this run.
#[tokio::test]
async fn s66_secret_after_another_address() {
    let rows = ["another path", "another host"].map(|way| [(way, true), (way, false)]);
    join_all(rows.concat().into_iter().map(|(way, is_used)| async move {
        let mut p = P::new("s66");
        let (site, id) = signed_as_an_app(&p).await;
        let other = Site::new();
        if !is_used {
            p.restart();
        }
        let address = if way == "another path" {
            site.fs.url_of("/v2")
        } else {
            other.url()
        };
        p.put(&p.list().replace(&site.url(), &address));
        p.accept().await;
        assert_eq!(p.look("ch1", &id).await, Err(Fault::NeedsSignIn));
        assert_eq!(p.both(&id), [None, None], "{way}");
        assert_eq!(counted(&p), Some(of_tokens(1)), "{way}, used: {is_used}");
    }))
    .await;
}

/// T-MCP6-68: while a renewed sign-in that the key store had refused is written again, a further renewal ends; the newest one is kept, in one place, and used after a new start.
#[tokio::test]
async fn s68_written_again_beside_a_renewal() {
    let mut p = P::new("s68");
    let (site, id) = p.signed("Wiki").await;
    assert_eq!(p.look("ch1", &id).await, Ok(2));
    p.ks.fail_from(Op::Write, 1, KeyStoreError::Failed);
    p.clock.on(3_601);
    assert!(p.call("ch1", &id).await.is_ok(), "used from memory");
    p.clock.on(3_601);
    let hold = site.fa.holds(Door::Renewal);
    let acting = async {
        p.wait("FA has the second renewal", || {
            site.fa.count(Door::Renewal) == 2
        })
        .await;
        p.ks.heal();
        let (con, project, view) = (Arc::clone(&p.con), p.project.clone(), p.view(&id));
        let (reached, go) = (Flag::default(), Flag::default());
        let (here, onward) = (reached.clone(), go.clone());
        p.ks.run_at(Op::Write, 1, move || {
            here.set();
            let began = Instant::now();
            while !onward.is_set() && began.elapsed() < GUARD {
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        let looking = tokio::task::spawn_blocking(move || con.sign_in_view(&project, &view));
        p.wait("the older one is being written", || reached.is_set())
            .await;
        hold.set();
        tokio::time::sleep(Duration::from_millis(40)).await;
        go.set();
        looking.await.expect("the view")
    };
    let (called, view) = tokio::join!(p.call("ch1", &id), acting);
    assert_eq!(text(called), "issue 1");
    assert!(view.is_some());
    assert_eq!(last_token(&site), bearer(3));
    let tokens = p.kept(&id)["tokens"].clone();
    assert_eq!(
        (&tokens["access"], &tokens["renewal"]),
        (&json!(at(3)), &json!(rt(3)))
    );
    p.restart();
    assert!(p.call("ch1", &id).await.is_ok());
    assert_eq!(last_token(&site), bearer(3));
    assert_eq!(site.fa.count(Door::Renewal), 2);
}
