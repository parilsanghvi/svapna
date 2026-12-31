//! Every refusal on the wire, in its order: T-MCP1-22, 26, 28 to 30, 34, 39 and 42 to 45.

use serde_json::{Value, json};
use svapna_daemon_lib::provider::KeyStoreError;

use crate::h::*;

const BAD: &str = "v = 1\n[[server\n";

/// The six changes on one server, each with the params of a window that saw the state before.
fn changes(t: &T, id: &str, base: &Value, hash: &Value) -> Vec<(&'static str, Value)> {
    let new = service("New", SITE, Some(KEY2));
    vec![
        ("add", json!({ "projectId": t.pa, "server": new })),
        (
            "edit",
            json!({ "serverId": id, "base": base, "server": new }),
        ),
        ("setOn", json!({ "serverId": id, "on": false })),
        ("remove", json!({ "serverId": id })),
        ("acceptChange", json!({ "hash": hash })),
        ("putBack", json!({ "hash": hash })),
    ]
}

/// T-MCP1-26, 28, 30: an unreadable list refuses every change but putBack, before the server is looked up.
#[tokio::test]
async fn t26_unreadable() {
    let (t, mut a, _b) = T::new("t26").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    a.read_by_itself(&t.pa, &id).await;
    let view = a.view(&t.pa, &id).await;
    let text = t.text();
    t.put(BAD);
    let listed = a.list(&t.pa).await;
    let status = &listed["status"];
    assert_eq!(status["state"], "unreadable");
    assert_eq!(status["fault"], "notToml");
    assert_eq!(status["canPutBack"], true);
    assert_eq!(listed["servers"][0]["name"], "S1", "still shown");
    let before = t.disk();
    for server in [id.as_str(), NO_ID] {
        for (name, params) in changes(&t, server, &view["hash"], &status["hash"]) {
            if name != "putBack" {
                let r = a.call(&format!("toolServers.{name}"), params).await;
                refused(&r, "toolServersUnreadable", name);
            }
        }
    }
    let unknown = json!({ "projectId": NO_ID, "server": service("New", SITE, None) });
    let r = a.call("toolServers.add", unknown).await;
    refused(&r, "unknownProject", "the project comes first");
    assert_eq!(t.disk(), before);
    let hash = json!({ "hash": status["hash"] });
    assert_eq!(a.done("toolServers.putBack", hash).await, json!({}));
    assert_eq!(t.text(), text);
}

/// T-MCP1-22, 29, 34: unknown ids, a stale base, a held change and another hash, in that order.
#[tokio::test]
async fn t22_unknown_held_and_stale() {
    let (t, mut a, _b) = T::new("t22").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    a.read_by_itself(&t.pa, &id).await;
    let base = a.view(&t.pa, &id).await["hash"].clone();
    let old = a.list(&t.pa).await["status"]["hash"].clone();
    for project in ["nope", NO_ID] {
        let r = a
            .call("toolServers.list", json!({ "projectId": project }))
            .await;
        refused(&r, "unknownProject", project);
    }
    for (name, params) in changes(&t, NO_ID, &base, &old) {
        if ["edit", "setOn", "remove"].contains(&name) {
            let r = a.call(&format!("toolServers.{name}"), params).await;
            refused(&r, "unknownServer", name);
        }
    }
    t.put(&t.text().replace("\"S1\"", "\"Mine\""));
    let before = t.disk();
    let edit =
        |base: &Value, server: Value| json!({ "serverId": id, "base": base, "server": server });
    let new = service("New", SITE, Some(KEY2));
    let rows = [
        ("edit", edit(&json!("0"), new.clone()), "outOfDate"),
        ("edit", edit(&base, new), "toolServersHeld"),
        (
            "edit",
            edit(&base, service("", SITE, None)),
            "toolServersHeld",
        ),
        (
            "setOn",
            json!({ "serverId": id, "on": true }),
            "toolServersHeld",
        ),
        ("acceptChange", json!({ "hash": old }), "hashMismatch"),
        ("putBack", json!({ "hash": old }), "hashMismatch"),
        (
            "add",
            json!({ "projectId": t.pa, "server": service("mine", SITE, None) }),
            "toolServersHeld",
        ),
    ];
    for (name, params, want) in rows {
        let r = a.call(&format!("toolServers.{name}"), params).await;
        refused(&r, want, name);
    }
    assert_eq!(t.disk(), before);
}

/// T-MCP1-39, 42 to 45 (C5): a refused entry names the field and the problem, never what was entered.
#[tokio::test]
async fn t42_refused_entries() {
    let (t, mut a, mut b) = T::new("t42").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    let view = a.view(&t.pa, &id).await;
    let before = t.disk();
    let mut reserved = service("New", SITE, Some(KEY2));
    reserved["setup"]["header"] = json!("Cookie");
    let mut kept = service("New", SITE, None);
    kept["setup"]["key"] = json!({ "keep": view["setup"]["key"]["valueId"] });
    let none = json!([]);
    let line = json!([{ "text": "a" }, { "secret": { "value": format!("{KEY2}\n") } }]);
    let env = |name: &str, value: &str| program("New", "npx", &none, (name, value));
    for (server, want) in [
        (service("", SITE, None), "invalidServer name empty"),
        (service("s1", SITE, None), "invalidServer name nameTaken"),
        (
            service("g\u{456}thub", SITE, None),
            "invalidServer name mixedLetters",
        ),
        (
            service("New", "http://example.test/", Some(KEY2)),
            "invalidServer address needsHttps",
        ),
        (
            service("New", &format!("https://a:{KEY2}@example.test/"), None),
            "invalidServer address loginInAddress",
        ),
        (
            service("New", &format!("{SITE}#{KEY2}"), None),
            "invalidServer address fragmentInAddress",
        ),
        (
            service("New", SITE, Some(&format!("{KEY2}\u{E9}"))),
            "invalidServer key badCharacter",
        ),
        (service("New", SITE, Some(" ")), "invalidServer key empty"),
        (reserved, "invalidServer header reservedHeader"),
        (kept, "enterKeyAgain key"),
        (
            program("New", "tools\\x.exe", &none, ("A", "x")),
            "invalidServer command notABareNameOrFullPath",
        ),
        (
            program("New", "npx", &line, ("A", "x")),
            "invalidServer args.1 badCharacter",
        ),
        (env("A=B", KEY2), "invalidServer env badCharacter"),
        (
            env("TOKEN", &format!("{KEY2}\0")),
            "invalidServer env.TOKEN badCharacter",
        ),
        (
            env("TOKEN", &"x".repeat(16_385)),
            "invalidServer env.TOKEN tooLong",
        ),
    ] {
        let r = a
            .call(
                "toolServers.add",
                json!({ "projectId": t.pa, "server": server }),
            )
            .await;
        refused(&r, want, want);
        let letters = r["error"]["data"].get("message");
        let want = want.ends_with("mixedLetters").then(|| json!("\u{456}"));
        assert_eq!(letters, want.as_ref(), "{r}");
    }
    let edit = |server: Value| json!({ "serverId": id, "base": view["hash"], "server": server });
    let mut far = kept_of(&view);
    far["setup"]["address"] = json!("https://other.example.test/mcp");
    for (server, want) in [
        (env("TOKEN", KEY2), "invalidServer kind kindChanged"),
        (far, "enterKeyAgain key"),
    ] {
        let r = b.call("toolServers.edit", edit(server)).await;
        refused(&r, want, want);
    }
    let r = a
        .call(
            "toolServers.add",
            json!({ "projectId": t.pa, "server": { "name": KEY2 } }),
        )
        .await;
    assert_eq!(code(&r), Some(-32602), "params without a setup: {r}");
    assert_eq!(t.disk(), before);
    t.swept(&[&a, &b], &[KEY, KEY2]);
}

/// A shown service as sent when its key stays.
fn kept_of(view: &Value) -> Value {
    let mut server = service("S1", SITE, None);
    server["setup"]["key"] = json!({ "keep": view["setup"]["key"]["valueId"] });
    server
}

/// T-MCP1-14, 17, 43: what a key store that fails answers.
#[tokio::test]
async fn t14_the_key_store_fails() {
    let (t, mut a, _b) = T::new("t14").await;
    let args = json!([{ "secret": { "value": KEY } }]);
    let id = a.add(&t.pa, &program("S1", "npx", &args, ("A", "x"))).await;
    let view = a.view(&t.pa, &id).await;
    let before = t.disk();
    t.ks.fail_at(Op::Write, 1, KeyStoreError::Failed);
    let params = json!({ "projectId": t.pa, "server": service("New", SITE, Some(KEY2)) });
    let r = a.call("toolServers.add", params).await;
    refused(&r, "keyNotStored", "a write");
    let (list, _, entries) = t.disk();
    assert_eq!((list, entries), (before.0, before.2));

    t.ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
    let keep = json!([{ "secret": { "keep": view["setup"]["args"][0]["kept"]["valueId"] } }]);
    let edited = program("S1", "npx", &keep, ("A", "y"));
    let params = json!({ "serverId": id, "base": view["hash"], "server": edited });
    let r = a.call("toolServers.edit", params).await;
    refused(&r, "keyUnavailable", "a read");
    let shown = a.view(&t.pa, &id).await;
    assert_eq!(shown["setup"]["args"][0]["kept"]["state"], "unavailable");
    t.ks.heal();
    let shown = a.view(&t.pa, &id).await;
    assert_eq!(shown, view);
}

/// T-MCP1-30: nothing to put back without an accepted list.
#[tokio::test]
async fn t30_not_offered() {
    let (t, mut a, _b) = T::new("t30").await;
    t.put("v = 1\n# by hand\n");
    let status = a.list(&t.pa).await["status"].clone();
    assert_eq!(status["state"], "changedOutside");
    assert_eq!(status["changes"], json!([]));
    assert_eq!(status["canPutBack"], false);
    let r = a
        .call("toolServers.putBack", json!({ "hash": status["hash"] }))
        .await;
    refused(&r, "notOffered", "putBack");
    let hash = json!({ "hash": status["hash"] });
    assert_eq!(a.done("toolServers.acceptChange", hash).await, json!({}));
    assert_eq!(a.list(&t.pa).await["status"]["state"], "ok");
}

/// T-MCP1-36: a list that another program keeps open is the store's error, and nothing changed.
#[tokio::test]
async fn t36_a_busy_list() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let (t, mut a, _b) = T::new("t36").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    let before = t.disk();
    let held = std::fs::OpenOptions::new()
        .write(true)
        .share_mode(1)
        .open(t.list_path())
        .expect("the list");
    let r = a
        .call("toolServers.remove", json!({ "serverId": id }))
        .await;
    drop(held);
    assert_eq!(code(&r), Some(-32010), "{r}");
    assert_eq!(r["error"]["data"]["file"], "tool-servers.toml");
    let (list, _, entries) = t.disk();
    assert_eq!((list, entries), (before.0, before.2));
    let _ = a.view(&t.pa, &id).await;
}
