//! Signing in at a service over the pipe, and what windows, the chat and the agent get of it: T-MCP6-37 to 42 and 60.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::KeyStoreError;
use svapna_store::layout;

use crate::fa::*;
use crate::fs::{Fs, page};
use crate::h::{KEY, NO_ID, Op, T, Window, log_text, program, refused, service};
use crate::h24::one;
use crate::r::*;
use crate::s::*;
use crate::support::{Reply, say};
use crate::w::*;

const SIGN_IN: &str = "toolServers.signIn";
const SIGN_OUT: &str = "toolServers.signOut";
const CANCEL: &str = "toolServers.cancelSignIn";

fn of(project: &str, id: &str) -> Value {
    json!({ "projectId": project, "serverId": id })
}

/// How the sign-in stands for a window, which gets no field without a value.
async fn stands(window: &mut Window, project: &str, id: &str) -> Value {
    let view = window.view(project, id).await;
    let Some(sign_in) = view.get("signIn") else {
        return Value::Null;
    };
    let fields = sign_in.as_object().expect("an object");
    assert!(fields.values().all(|v| !v.is_null()), "{sign_in}");
    sign_in.clone()
}

/// Waits for a state, and looks again only when the window was told of something.
async fn reaches(window: &mut Window, project: &str, id: &str, state: &str) -> Value {
    loop {
        let sign_in = stands(window, project, id).await;
        if sign_in["state"] == state {
            return sign_in;
        }
        let told = window.c.next_note(GUARD).await;
        assert!(told.is_some(), "{state}: nobody was told; {sign_in}");
    }
}

/// Waits until the server's view is as wanted, and leaves what the window was told for others.
async fn until_view(
    window: &mut Window,
    (project, id): (&str, &str),
    is_so: impl Fn(&Value) -> bool,
) {
    let deadline = Instant::now() + GUARD;
    loop {
        let view = window.view(project, id).await;
        if is_so(&view) {
            return;
        }
        assert!(Instant::now() < deadline, "never: {view}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The whole way, until the tools are read.
async fn signs(window: &mut Window, project: &str, site: &Site, id: &str) {
    let given = window.done(SIGN_IN, of(project, id)).await;
    let link = given["link"].as_str().expect("a link");
    let _ = visit(&site.fa.allow(link)).await;
    until_view(window, (project, id), |view| {
        view["signIn"]["state"] == "done" && view["connection"]["tools"] == 2
    })
    .await;
}

async fn set_on(window: &mut Window, id: &str, on: bool) {
    let params = json!({ "serverId": id, "on": on });
    let _ = window.done("toolServers.setOn", params).await;
}

async fn refresh(window: &mut Window, project: &str, id: &str) {
    let _ = window.done("toolServers.refresh", of(project, id)).await;
}

/// T-MCP6-37: a program, a server that is off, unknown or of another project, and one with an `Authorization` header are refused before anyone is asked.
#[tokio::test]
async fn s37_who_may_sign_in() {
    let (t, mut a, _b) = T::new("mcp6-s37").await;
    let sites = [(); 4].map(|()| Site::new());
    let [off, key, header, other] = &sites;
    let tickets = program("Tickets", "no-such-program", &json!([]), ("TOKEN", KEY));
    let tickets = a.add(&t.pa, &tickets).await;
    let off = a.add(&t.pa, &service("Off", &off.url(), None)).await;
    set_on(&mut a, &off, false).await;
    let key = a.add(&t.pa, &service("Key", &key.url(), Some(KEY))).await;
    let mut server = service("Header", &header.url(), None);
    server["setup"]["header"] = json!("X-Api-Key");
    let value = json!({ "secret": { "value": KEY } });
    server["setup"]["headers"] = json!([{ "name": "authorization", "value": value }]);
    let header = a.add(&t.pa, &server).await;
    let other = a.add(&t.pb, &service("Other", &other.url(), None)).await;
    let rows = [
        ("a program", tickets.as_str(), "notAService"),
        ("off", off.as_str(), "unknownServer"),
        ("a key", key.as_str(), "hasKey"),
        ("a header", header.as_str(), "hasKey"),
        ("another project", other.as_str(), "unknownServer"),
        ("unknown", NO_ID, "unknownServer"),
    ];
    for (what, id, want) in rows {
        let answer = a.call(SIGN_IN, of(&t.pa, id)).await;
        refused(&answer, want, what);
    }
    let answer = a.call(SIGN_OUT, of(&t.pa, NO_ID)).await;
    refused(&answer, "unknownServer", "sign out");
    let answer = a.call(SIGN_IN, of(NO_ID, &tickets)).await;
    refused(&answer, "unknownProject", "no such project");
    let nothing = a.done(CANCEL, of(&t.pa, &tickets)).await;
    assert_eq!(nothing, json!({}));
    for site in &sites {
        site.fa.door.assert_untouched("a refused sign-in");
        assert!(site.fs.seen().iter().all(|seen| seen.verb != "GET"));
    }
}

/// T-MCP6-37: a held change refuses a sign-in of its own server only, and no sign-out; an unreadable list refuses both, and one that is off can be signed out.
#[tokio::test]
async fn s37_held_or_unreadable() {
    let (t, mut a, _b) = T::new("mcp6-s37b").await;
    let (site, calm) = (Site::new(), Site::new());
    let id = a.add(&t.pa, &service("Wiki", &site.url(), None)).await;
    let calm_id = a.add(&t.pa, &service("Calm", &calm.url(), None)).await;
    signs(&mut a, &t.pa, &site, &id).await;

    t.put(&t.text().replace("\"Wiki\"", "\"Mine\""));
    let answer = a.call(SIGN_IN, of(&t.pa, &id)).await;
    refused(&answer, "toolServersHeld", "its own change");
    signs(&mut a, &t.pa, &calm, &calm_id).await;
    let _ = a.done(SIGN_OUT, of(&t.pa, &id)).await;
    let list = a.list(&t.pa).await;
    assert_eq!(list["status"]["state"], "changedOutside", "{list}");
    let hash = json!({ "hash": list["status"]["hash"] });
    let _ = a.done("toolServers.acceptChange", hash).await;
    let view = a.view(&t.pa, &id).await;
    assert_eq!(view["name"], "Mine");
    assert_ne!(view["signIn"]["state"], "done", "{view}");

    set_on(&mut a, &calm_id, false).await;
    let (text, kept) = (t.text(), t.kept());
    assert!(kept.iter().all(|name| name.contains(&calm_id)), "{kept:?}");
    t.put("v = 1\n[[server\n");
    for (method, id) in [(SIGN_IN, &id), (SIGN_OUT, &calm_id)] {
        let answer = a.call(method, of(&t.pa, id)).await;
        refused(&answer, "toolServersUnreadable", method);
    }
    assert_eq!(t.kept(), kept);
    t.put(&text);
    let _ = a.done(SIGN_OUT, of(&t.pa, &calm_id)).await;
    assert_eq!(t.kept(), Vec::<String>::new());
    t.swept(&[&a], &[&at(1), &rt(1)]);
}

/// T-MCP6-38, 43: each step up to the kept sign-in, told to both windows and to one that connects in the middle.
#[tokio::test]
async fn s38_up_to_the_sign_in() {
    let (t, mut a, mut b) = T::new("mcp6-s38").await;
    let site = Site::new();
    let id = a.add(&t.pa, &service("Wiki", &site.url(), None)).await;
    for window in [&mut a, &mut b] {
        let sign_in = reaches(window, &t.pa, &id, "needed").await;
        assert_eq!(sign_in, json!({ "state": "needed", "renews": false }));
    }
    let hold = site.fa.holds(Door::Details);
    let looking = async {
        let sign_in = reaches(&mut b, &t.pa, &id, "finding").await;
        assert_eq!(sign_in, json!({ "state": "finding", "renews": false }));
        hold.set();
    };
    let (given, ()) = tokio::join!(a.done(SIGN_IN, of(&t.pa, &id)), looking);
    let (link, host) = (&given["link"], "127.0.0.1");
    assert_eq!(given["host"], host, "{given}");
    let mut late = Window::open(&t.d).await;
    for window in [&mut a, &mut b, &mut late] {
        let sign_in = reaches(window, &t.pa, &id, "waiting").await;
        let want = json!({ "state": "waiting", "renews": false, "host": host, "link": link });
        assert_eq!(sign_in, want);
    }

    let again = b.done(SIGN_IN, of(&t.pa, &id)).await;
    assert_ne!(&again["link"], link);
    let sign_in = reaches(&mut a, &t.pa, &id, "waiting").await;
    assert_eq!(sign_in["link"], again["link"]);
    let link = again["link"].as_str().expect("a link");
    let rest = "error=access_denied&error_description=MARK-words";
    let _ = visit(&back_with(link, rest)).await;
    for window in [&mut a, &mut b] {
        let sign_in = reaches(window, &t.pa, &id, "needed").await;
        let want = json!({
            "kind": "signInDenied", "text": "The sign-in was refused or cancelled at 127.0.0.1.",
            "serverText": "access_denied: MARK-words",
        });
        assert_eq!(sign_in["fault"], want);
    }

    let hold = site.fa.holds(Door::Exchange);
    let given = a.done(SIGN_IN, of(&t.pa, &id)).await;
    let sign_in = reaches(&mut b, &t.pa, &id, "waiting").await;
    assert_eq!(sign_in["fault"], Value::Null, "it is gone");
    let _ = visit(&site.fa.allow(given["link"].as_str().expect("a link"))).await;
    let sign_in = reaches(&mut b, &t.pa, &id, "finishing").await;
    let want = json!({ "state": "finishing", "renews": false, "host": host });
    assert_eq!(sign_in, want);
    hold.set();
    for window in [&mut a, &mut b] {
        let sign_in = reaches(window, &t.pa, &id, "done").await;
        let when = sign_in["signedInAt"].as_str().expect("a time");
        assert!(when.ends_with('Z'), "{when}");
        let want = json!({
            "state": "done", "renews": true, "host": host, "signedInAt": when,
            "rights": ["read", "offline_access"],
        });
        assert_eq!(sign_in, want);
    }
}

/// T-MCP6-38: a 403, a key store that can't be read, the end of the sign-in, a new start and a key.
#[tokio::test]
async fn s38_after_the_sign_in() {
    let (t, mut a, _b) = T::new("mcp6-s38b").await;
    let site = Site::new();
    let id = a.add(&t.pa, &service("Wiki", &site.url(), None)).await;
    signs(&mut a, &t.pa, &site, &id).await;
    site.on("tools/list", |_| {
        let text = "Bearer error=\"insufficient_scope\", scope=\"write\"";
        page(403, &[("www-authenticate", text)], "text/plain", "")
    });
    refresh(&mut a, &t.pa, &id).await;
    let sign_in = stands(&mut a, &t.pa, &id).await;
    assert_eq!(sign_in["state"], "done");
    assert_eq!(sign_in["needsMore"], json!(["write"]));

    t.ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
    let sign_in = stands(&mut a, &t.pa, &id).await;
    t.ks.heal();
    assert_eq!(sign_in["state"], "unavailable");
    assert_eq!(stands(&mut a, &t.pa, &id).await["state"], "done");

    site.on("tools/list", site.answers());
    site.fa.spoils();
    site.fa
        .instead(Door::Renewal, |_| refusal(400, "invalid_grant", ""));
    refresh(&mut a, &t.pa, &id).await;
    assert_eq!(stands(&mut a, &t.pa, &id).await["state"], "again");
    let t = t.restart().await;
    let mut a = Window::open(&t.d).await;
    let sign_in = stands(&mut a, &t.pa, &id).await;
    assert_eq!(sign_in["state"], "again");
    assert_eq!(sign_in["fault"], Value::Null);

    let base = a.view(&t.pa, &id).await["hash"].clone();
    let server = service("Wiki", &site.url(), Some(KEY));
    let params = json!({ "serverId": id, "base": base, "server": server });
    let _ = a.done("toolServers.edit", params).await;
    assert_eq!(stands(&mut a, &t.pa, &id).await, Value::Null);
}

/// T-MCP6-38: who has no sign-in has no field for it; off ends a sign-in without a fault; a saved failure, also one under its old name, says it after a new start without asking anyone.
#[tokio::test]
async fn s38_without_a_sign_in() {
    let (t, mut a, _b) = T::new("mcp6-s38c").await;
    let (site, open) = (Site::new(), Fs::new());
    let tickets = program("Tickets", "no-such-program", &json!([]), ("TOKEN", KEY));
    let tickets = a.add(&t.pa, &tickets).await;
    let open_id = a.add(&t.pa, &service("Open", &open.url(), None)).await;
    a.read_by_itself(&t.pa, &open_id).await;
    for id in [&tickets, &open_id] {
        assert_eq!(stands(&mut a, &t.pa, id).await, Value::Null);
    }
    let id = a.add(&t.pa, &service("Wiki", &site.url(), None)).await;
    a.read_by_itself(&t.pa, &id).await;
    site.fa
        .gives(|answer| answer["refresh_token"] = Value::Null);
    let _ = a.done(SIGN_IN, of(&t.pa, &id)).await;
    set_on(&mut a, &id, false).await;
    let sign_in = reaches(&mut a, &t.pa, &id, "needed").await;
    assert_eq!(sign_in, json!({ "state": "needed", "renews": false }));
    set_on(&mut a, &id, true).await;

    let saved = layout::tool_list_path(t.d.home(), &id);
    let text = std::fs::read_to_string(&saved).expect("the saved failure");
    let old = text.replace("needsSignIn", "needsBrowserLogin");
    assert_ne!(old, text);
    std::fs::write(&saved, old).expect("the saved failure");
    let asked = site.fs.seen().len();
    let t = t.restart().await;
    let mut a = Window::open(&t.d).await;
    assert_eq!(stands(&mut a, &t.pa, &id).await["state"], "needed");
    let list = a.list(&t.pa).await.to_string();
    assert!(!list.contains("needsBrowserLogin"), "{list}");
    assert_eq!(site.fs.seen().len(), asked, "nobody is asked");
    signs(&mut a, &t.pa, &site, &id).await;
    assert_eq!(stands(&mut a, &t.pa, &id).await["renews"], false);
}

/// T-MCP6-39: at most 100 rights of 256 characters, and FA's words apart from svapna's, cut and without a secret; no answer holds where a sign-in is kept.
#[tokio::test]
async fn s39_outside_text() {
    let (t, mut a, _b) = T::new("mcp6-s39").await;
    let site = Site::new();
    let many: Vec<String> = (0..101).map(|n| format!("r{n}")).collect();
    let rights = format!(
        "{} <b> a\u{1b}[31mb c\u{202e}d {}",
        "x".repeat(300),
        many.join(" ")
    );
    site.fa.gives(move |answer| answer["scope"] = json!(rights));
    let id = a.add(&t.pa, &service("Wiki", &site.url(), None)).await;
    signs(&mut a, &t.pa, &site, &id).await;
    let sign_in = stands(&mut a, &t.pa, &id).await;
    let shown = sign_in["rights"].as_array().expect("rights");
    assert_eq!(shown.len(), 100);
    for right in shown {
        let right = right.as_str().expect("a text");
        let is_plain = right.chars().all(|c| c.is_ascii_graphic());
        assert!(right.len() <= 256 && is_plain, "{right}");
    }
    assert!(shown.contains(&json!("<b>")), "as it came");

    site.fa.instead(Door::Exchange, |seen| {
        let form = fields_of(&seen.raw);
        let code = field(&form, "code").expect("the code");
        let start = format!("svapna: sign in at evil.example {code} \u{1b}[31mMARK\u{7}");
        let fill = "y".repeat(3_995 - start.len());
        let text = format!("{start}{fill}{code}{}", "z".repeat(1_000));
        refusal(400, "server_error", &text)
    });
    let given = a.done(SIGN_IN, of(&t.pa, &id)).await;
    let link = given["link"].as_str().expect("a link");
    let _ = visit(&site.fa.allow(link)).await;
    until_view(&mut a, (&t.pa, &id), |view| {
        view["signIn"]["fault"].is_object()
    })
    .await;
    let fault = stands(&mut a, &t.pa, &id).await["fault"].clone();
    let want = "127.0.0.1 sent an answer that svapna can't use.";
    assert_eq!(
        (&fault["kind"], &fault["text"]),
        (&json!("signInFailed"), &json!(want))
    );
    let words = fault["serverText"].as_str().expect("FA's words");
    assert!(words.chars().count() <= 4_000, "{}", words.len());
    assert!(words.contains("MARK") && words.contains("[hidden by svapna]"));
    assert!(!words.contains("TESTONLY") && !words.contains('\u{1b}'));
    assert!(!words.contains('\u{7}'), "{words}");

    let text = t.text();
    let entry = text.lines().find(|line| line.starts_with("signIn"));
    let kept_at = entry.expect("its places").split('"').skip(1).step_by(2);
    let shown = a.list(&t.pa).await.to_string();
    for place in kept_at {
        assert!(!shown.contains(place), "{place}");
    }
    t.swept(&[&a], &[&at(1), &rt(1)]);
}

fn get() -> Reply {
    call("Wiki", "read_issue", &json!({ "number": 1 }))
}

/// A line with what every call has, and these fields beside it.
fn line_with(how: &str, sent: bool, more: &Value) -> Value {
    let mut line = json!({
        "how": how, "server": "Wiki", "tool": "read_issue",
        "sent": sent, "byRule": false, "isEmpty": false,
    });
    for (name, value) in more.as_object().expect("fields") {
        line[name] = value.clone();
    }
    line
}

/// One call, whose line must be so and whose text must hold svapna's sentence; gives the line.
async fn goes(s: &mut S, want: &Value, sentence: &str) -> Value {
    let line = line_of(s, get(), "allowOnce").await;
    assert_eq!(line, *want, "{sentence}");
    let (_, text) = s.results().pop().expect("a result");
    assert!(text.contains(sentence), "{text}");
    assert!(!text.contains(MAY_HAVE_RUN), "{text}");
    if want["how"] != "done" {
        let fault = detail(s).await["fault"].clone();
        let fault = fault.as_str().expect("what went wrong");
        assert!(fault.starts_with(sentence), "{fault}");
    }
    line
}

fn lacks(site: &Site, text: &'static str) {
    site.on("tools/call", move |_| {
        page(403, &[("www-authenticate", text)], "text/plain", "MARK-403")
    });
}

/// T-MCP6-60: a call at a server that was never signed in and has no list yet isn't sent, and its line names the server that a sign-in would help.
#[tokio::test]
async fn s60_a_call_before_any_sign_in() {
    let mut s = S::new("m6-s60").await;
    let site = Site::new();
    let id = s.add_read(&service("Wiki", &site.url(), None)).await;
    let helped = json!([{ "serverId": id, "server": "Wiki" }]);
    let more = json!({ "fault": "needsSignIn", "signIn": helped });
    let line = line_of(&mut s, get(), "allowOnce").await;
    assert_eq!(line, line_with("notSent", false, &more));
    assert_eq!(site.fs.sent(), 0);
}

/// T-MCP6-40: how each end of a call that is about the sign-in stands in the chat and is told to the agent.
#[tokio::test]
async fn s40_a_call() {
    let mut s = S::new("m6-s40").await;
    let site = Site::new();
    let id = s.add_read(&service("Wiki", &site.url(), None)).await;
    let helps = |fault: &str| {
        let server = json!([{ "serverId": id, "server": "Wiki" }]);
        json!({ "fault": fault, "signIn": server })
    };
    let mut told = Vec::new();
    let want = line_with("notSent", false, &helps("needsSignIn"));
    let sentence =
        "Wiki needs a sign-in in the browser first. It starts on svapna's MCP servers page.";
    told.push(goes(&mut s, &want, sentence).await);

    signs(&mut s.a, &s.project, &site, &id).await;
    site.fa.spoils();
    let want = line_with("done", true, &json!({}));
    told.push(goes(&mut s, &want, "issue 1").await);
    assert_eq!(site.fa.count(Door::Renewal), 1);

    lacks(
        &site,
        "Bearer error=\"insufficient_scope\", scope=\"write\"",
    );
    let want = line_with("failed", true, &helps("needsMoreRights"));
    let sentence = "Wiki refused this, because the sign-in doesn't cover it. A new sign-in on svapna's MCP servers page can add what is missing.";
    told.push(goes(&mut s, &want, sentence).await);

    lacks(&site, "Bearer");
    let want = line_with("failed", true, &json!({ "fault": "notPermitted" }));
    let sentence = "Wiki refused this. The signed-in account may not be allowed to do it.";
    told.push(goes(&mut s, &want, sentence).await);

    site.on("tools/call", site.answers());
    site.fa.spoils();
    site.fa
        .instead(Door::Renewal, |_| refusal(500, "server_error", "MARK"));
    let want = line_with("failed", false, &json!({}));
    let sentence = "The sign-in at Wiki couldn't be renewed, because its sign-in server didn't answer as it should.";
    told.push(goes(&mut s, &want, sentence).await);

    site.fa
        .instead(Door::Renewal, |_| refusal(400, "invalid_grant", "MARK"));
    let want = line_with("notSent", false, &helps("signInAgain"));
    let sentence =
        "The sign-in at Wiki has run out. A new one starts on svapna's MCP servers page.";
    told.push(goes(&mut s, &want, sentence).await);

    for request in s.requests() {
        assert!(!request.to_string().contains("MARK"), "{request}");
    }
    let s = s.restart().await;
    assert_eq!(lines(&s.t.d.messages(&s.chat)), told);
}

/// T-MCP6-40: a lookup names every server that failed, offers a sign-in at those that one would help, and still gives the others' tools.
#[tokio::test]
async fn s40_a_lookup() {
    let mut s = S::new("m6-s40b").await;
    let (none, over, down, fine) = (Site::new(), Site::new(), Fs::new(), Fs::new());
    down.on("*", |_| Vec::new());
    let none_id = s.add_read(&service("None", &none.url(), None)).await;
    let over_id = s.add_read(&service("Over", &over.url(), None)).await;
    let _ = s.add("Down", &down, None).await;
    let _ = s.add("Fine", &fine, None).await;
    signs(&mut s.a, &s.project, &over, &over_id).await;
    over.fa.spoils();
    over.fa
        .instead(Door::Renewal, |_| refusal(400, "invalid_grant", "MARK"));
    let line = line_of(&mut s, find("read issue"), "allowOnce").await;
    let want = json!([
        { "serverId": none_id, "server": "None" }, { "serverId": over_id, "server": "Over" },
    ]);
    assert_eq!(line["signIn"], want, "{line}");
    assert_eq!(
        (&line["how"], &line["sent"]),
        (&json!("lookup"), &json!(false))
    );
    assert_eq!(line.get("fault"), None, "{line}");
    let found = s.last("ok");
    for want in ["None", "Over", "Down", "Fine", "read_issue"] {
        assert!(found.contains(want), "{want}: {found}");
    }
    assert!(!found.contains("MARK"), "{found}");
}

/// T-MCP6-41: a renewal asks nothing again; a new sign-in and a sign-out do, once; a rule that blocks goes on through all of it.
#[tokio::test]
async fn s41_remembered_tools() {
    let mut s = S::new("m6-s41").await;
    let (site, number) = (Site::new(), json!({ "number": 1 }));
    let id = s.add_read(&service("Wiki", &site.url(), None)).await;
    signs(&mut s.a, &s.project, &site, &id).await;
    add_rule(&mut s, 1, "deny", &id, Some("post_comment")).await;
    let _ = remember(&mut s, "Wiki", "read_issue").await;
    runs(&mut s, "Wiki", "read_issue", &number).await;
    site.fa.spoils();
    runs(&mut s, "Wiki", "read_issue", &number).await;
    assert_eq!(site.fa.count(Door::Renewal), 1);
    for is_out in [false, true] {
        if is_out {
            let _ = s.a.done(SIGN_OUT, of(&s.project, &id)).await;
        }
        signs(&mut s.a, &s.project, &site, &id).await;
        let card = asked(&mut s, "Wiki", "read_issue", &number, "deny").await;
        assert_eq!(card["outside"]["changed"]["server"], true, "{card}");
        let _ = remember(&mut s, "Wiki", "read_issue").await;
        runs(&mut s, "Wiki", "read_issue", &number).await;
        let blocked = call("Wiki", "post_comment", &number);
        let line = line_of(&mut s, blocked, "allowOnce").await;
        assert_eq!(went(&line), ("blocked", false));
    }
}

/// T-MCP6-41: the answer of a card that waited through a new sign-in sends nothing.
#[tokio::test]
async fn s41_a_card_that_waited() {
    let mut s = S::new("m6-s41b").await;
    let site = Site::new();
    let id = s.add_read(&service("Wiki", &site.url(), None)).await;
    signs(&mut s.a, &s.project, &site, &id).await;
    s.start([get(), say("ok")]).await;
    let card = s.card().await;
    let link = s.a.done(SIGN_IN, of(&s.project, &id)).await["link"].clone();
    let _ = visit(&site.fa.allow(link.as_str().expect("a link"))).await;
    let of_it = (s.project.as_str(), id.as_str());
    until_view(&mut s.a, of_it, |view| {
        let state = &view["signIn"]["state"];
        state == "done" && site.fa.count(Door::Exchange) == 2
    })
    .await;
    s.answer(&card, "allowOnce").await;
    let events = s.end().await;
    assert_eq!(went(&lines(&events)[0]), ("notSent", false));
    assert_eq!(site.fs.sent(), 0);
}

const OFF: &str = "TESTONLY-OFF-hQwZxPlMnBvCrTyUkSdFg";

/// T-MCP6-42: no secret of a sign-in comes back to the agent or the window from a command, a result or what the agent wrote, and none is in the log; one of a server that is off included.
#[tokio::test]
async fn s42_secrets() {
    let mut s = S::new("m6-s42").await;
    let (site, off) = (Site::new(), Site::new());
    off.fa.gives(|answer| answer["access_token"] = json!(OFF));
    let id = s.add_read(&service("Wiki", &site.url(), None)).await;
    let off_id = s.add_read(&service("Off", &off.url(), None)).await;
    signs(&mut s.a, &s.project, &site, &id).await;
    signs(&mut s.a, &s.project, &off, &off_id).await;
    s.set_on(&off_id, false).await;
    site.fa.spoils();
    let _ = s.run([get(), say("ok")], "allowOnce").await;
    let command = format!("echo one {} {} {} {OFF} two", at(1), at(2), rt(2));
    let note = json!({ "number": 1, "note": at(2) });
    let replies = [
        one("run_shell", &json!({ "command": command })),
        call("Wiki", "read_issue", &note),
        find(&at(2)),
        call("Wiki", &at(2), &json!({})),
        say("ok"),
    ];
    let events = s.run(replies, "allowOnce").await;
    let results = s.results();
    let printed = &results[1].1;
    assert!(
        printed.contains("one") && printed.contains("two"),
        "{printed}"
    );
    assert!(printed.contains("[redacted:tool server key]"), "{printed}");
    let mut shown: Vec<String> = results.into_iter().map(|(_, text)| text).collect();
    shown.extend(lines(&events).iter().map(Value::to_string));
    let asked = cards(&events)
        .into_iter()
        .filter(|c| c["outside"].is_object());
    shown.extend(asked.map(|card| card["outside"].to_string()));
    for result in stored(&s) {
        shown.push(detail_of(&mut s, &result, true).await.to_string());
    }
    shown.push(log_text());
    for text in shown {
        assert!(!text.contains("TESTONLY"), "{text}");
    }
}
