//! The keys of the user's tool servers are secrets for `/remember` and the preferences box: the daemon's half of T-432-01, 03 to 05, 08, 11 and 14 of i426-repairs-tests.md.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::{Value, json};

use crate::nodes::{PA, PB};
use crate::support::all_files;
use crate::w::Opts;
use crate::wire::Keys;
use crate::x::*;

const MK: &str = "TESTONLY-key-WsLpQnAzXkEdCjRfViTgBhYuNmOxJw";
const MK2: &str = "TESTONLY-key-PoLkMjNhBgVfCdXsZaQwErTyUiGvRb";

fn server(name: &str, setup: &Value) -> Value {
    json!({ "name": name, "allProjects": false, "setup": setup })
}

fn service(name: &str, address: &str, key: Option<&str>) -> Value {
    let mut setup = json!({
        "kind": "service", "address": address, "addressSecret": false, "header": "Authorization",
    });
    if let Some(key) = key {
        setup["key"] = json!({ "value": key });
    }
    server(name, &setup)
}

fn with_key(key: &str) -> Value {
    service("Tickets", "https://localhost:1/mcp", Some(key))
}

fn is_secret_of(name: &str) -> Value {
    json!({ "reason": "secret", "name": name })
}

fn is_secret() -> Value {
    is_secret_of("svapna key")
}

fn hidden(text: &str) -> Value {
    json!({ "secret": { "value": text } })
}

impl X {
    async fn done(&mut self, method: &str, params: Value) -> Value {
        let r = self.a.call(method, params).await;
        assert!(r.get("result").is_some(), "{method}: {r}");
        r["result"].clone()
    }

    async fn add_server(&mut self, project: &str, server: Value) -> String {
        let params = json!({ "projectId": project, "server": server });
        let added = self.done("toolServers.add", params).await;
        added["serverId"].as_str().expect("an id").to_owned()
    }

    async fn remember(&mut self, text: &str) -> Value {
        let chat = self.at.ch1.clone();
        self.a.call("pending.add", Self::rem(&chat, text)).await
    }
}

/// T-432-01: neither `/remember` nor the box takes the key of a server of another project; the box stores none of its lines then.
#[tokio::test(flavor = "multi_thread")]
async fn t432_01_remember_and_the_box() {
    let mut x = X::new("tool-keys").await;
    x.add_server(PB, with_key(MK)).await;
    let before = x.files();
    let text = format!("Log in with {MK} first");
    assert_refused("remember", &x.remember(&text).await, &is_secret());
    let r = x.save(json!([typed(&format!("Use pnpm.\n{text}"))])).await;
    let mut data = is_secret();
    data["line"] = json!(2);
    assert_refused("the box", &r, &data);
    assert_eq!((x.files(), told(&x.a)), (before, vec![]));
    for (path, bytes) in all_files(&x.home()) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(MK), "{}", path.display());
    }
    let sent = format!("{:?}{:?}", x.a.got(), x.b.got());
    assert!(!sent.contains(MK), "in an answer or an event");
    x.check("t432-01");
    x.w.stop().await;
}

/// T-432-03: pieces of an address without the tick are ordinary, and beside what is ticked so are a name before `=`, a host, a value of 7 characters and one without the tick.
#[tokio::test(flavor = "multi_thread")]
async fn t432_03_ordinary_words() {
    let mut x = X::new("tool-words").await;
    let address = "https://mcp.example.com/v1/open-00000001";
    x.add_server(PA, service("Asked", address, None)).await;
    let r = x.remember("Say open-00000001 here.").await;
    assert_eq!(r["result"]["added"], json!(true), "{r}");
    let secret = "https://mcp.example.com/v1/team-00000001?workspace_id=QUERY-aaaaaa";
    let mut ticked = service("Ticked", secret, None);
    ticked["setup"]["addressSecret"] = json!(true);
    x.add_server(PA, ticked).await;
    let in_plain = "in-plain-QaWsEdRfTgYh";
    let setup = json!({
        "kind": "program", "command": "npx",
        "args": [hidden("--workspace=ARGUMENT-1"), { "text": "--region=somewhere" }],
        "env": [
            { "name": "SHORT", "value": hidden("staging") },
            { "name": "LEVEL", "value": { "text": in_plain } },
        ],
    });
    x.add_server(PA, server("Program", &setup)).await;
    for word in [
        "staging",
        "mcp.example.com",
        "workspace_id",
        "--workspace",
        "--region=somewhere",
        in_plain,
    ] {
        let r = x.remember(&format!("Use {word} there.")).await;
        assert_eq!(r["result"]["added"], json!(true), "{word}: {r}");
    }
    x.check("t432-03");
    x.w.stop().await;
}

/// T-432-08, 11: a refusal says the variable's or the header's own name, and one name for a part of an argument or an address; it never says what it found.
#[tokio::test(flavor = "multi_thread")]
async fn t432_08_the_name_of_a_secret() {
    let mut x = X::new("tool-names").await;
    let address = "https://mcp.example.com/v1/team-00000001?workspace_id=QUERY-aaaaaa";
    let mut ticked = service("Ticked", address, None);
    ticked["setup"]["addressSecret"] = json!(true);
    ticked["setup"]["headers"] =
        json!([{ "name": "X-Team", "value": hidden("Team HEADER-00001") }]);
    x.add_server(PB, ticked).await;
    let setup = json!({
        "kind": "program", "command": "npx", "args": [hidden("--token=ARGUMENT-1")],
        "env": [{ "name": "NODE_ENV", "value": hidden("VARIABLE-1") }],
    });
    let program = x.add_server(PA, server("Program", &setup)).await;
    let before = x.files();
    for is_removed in [false, true] {
        for (word, name) in [
            ("VARIABLE-1", "NODE_ENV"),
            ("HEADER-00001", "X-Team"),
            ("ARGUMENT-1", "svapna key"),
            ("team-00000001", "svapna key"),
            ("QUERY-aaaaaa", "svapna key"),
        ] {
            let text = format!("Say {word} here.");
            let mut data = is_secret_of(name);
            let at = format!("{word}, removed: {is_removed}");
            assert_refused(&at, &x.remember(&text).await, &data);
            let r = x.save(json!([typed(&format!("Use pnpm.\n{text}"))])).await;
            data["line"] = json!(2);
            assert_refused(&format!("the box: {at}"), &r, &data);
        }
        if !is_removed {
            let params = json!({ "serverId": program });
            x.done("toolServers.remove", params).await;
        }
    }
    assert_eq!(x.files(), before);
    x.check("t432-08");
    x.w.stop().await;
}

/// T-432-14: a plain word counts only under a name that says that it is a secret.
#[tokio::test(flavor = "multi_thread")]
async fn t432_14_plain_words() {
    let mut x = X::new("tool-plain").await;
    let setup = json!({
        "kind": "program", "command": "npx", "args": [],
        "env": [
            { "name": "NODE_ENV", "value": hidden("production") },
            { "name": "DB_PASSWORD", "value": hidden("hunterhunter") },
        ],
    });
    x.add_server(PA, server("Program", &setup)).await;
    let before = x.files();
    let r = x.remember("Say hunterhunter here.").await;
    assert_refused("the password", &r, &is_secret_of("DB_PASSWORD"));
    assert_eq!(x.files(), before);
    let r = x.remember("Never test in production.").await;
    assert_eq!(r["result"]["added"], json!(true), "{r}");
    x.check("t432-14");
    x.w.stop().await;
}

/// T-432-04: while a server's key can't be read nothing is stored, whatever the text; it works again by itself.
#[tokio::test(flavor = "multi_thread")]
async fn t432_04_no_list_nothing_stored() {
    let keys = Keys::default();
    let opts = Opts {
        key_store: Some(Arc::new(keys.clone())),
        ..Opts::default()
    };
    let mut x = X::with("tool-locked", opts).await;
    x.add_server(PB, with_key(MK)).await;
    let before = x.files();
    keys.are_servers_locked.store(true, Ordering::SeqCst);
    let unavailable = json!({ "reason": "secretsUnavailable" });
    let key = x.w.d().key.clone();
    for text in ["Use tabs.".to_owned(), format!("The key is {key}.")] {
        assert_refused("remember", &x.remember(&text).await, &unavailable);
        let r = x.save(json!([typed(&text)])).await;
        assert_refused("the box", &r, &unavailable);
    }
    assert_eq!(x.files(), before);
    keys.are_servers_locked.store(false, Ordering::SeqCst);
    let r = x.remember("Use tabs.").await;
    assert_eq!(r["result"]["added"], json!(true), "{r}");
    x.w.stop().await;
}

/// T-432-05: a key counts from the moment its server is added, and a replaced or removed one until the restart.
#[tokio::test(flavor = "multi_thread")]
async fn t432_05_until_the_restart() {
    let mut x = X::new("tool-fresh").await;
    let r = x.remember(&format!("One {MK}")).await;
    assert_eq!(r["result"]["added"], json!(true), "no server yet: {r}");
    let id = x.add_server(PA, with_key(MK)).await;
    let r = x.remember(&format!("Two {MK}")).await;
    assert_refused("the new key", &r, &is_secret());
    let list = x.done("toolServers.list", json!({ "projectId": PA })).await;
    let base = list["servers"][0]["hash"].clone();
    let edit = json!({ "serverId": id, "base": base, "server": with_key(MK2) });
    x.done("toolServers.edit", edit).await;
    for key in [MK, MK2] {
        let r = x.remember(&format!("Three {key}")).await;
        assert_refused("after the change", &r, &is_secret());
    }
    x.done("toolServers.remove", json!({ "serverId": id }))
        .await;
    for key in [MK, MK2] {
        let r = x.remember(&format!("Four {key}")).await;
        assert_refused("after the removal", &r, &is_secret());
    }
    let mut x = x.restart().await;
    for key in [MK, MK2] {
        let r = x.remember(&format!("Five {key}")).await;
        assert_eq!(r["result"]["added"], json!(true), "after a start: {r}");
    }
    x.check("t432-05");
    x.w.stop().await;
}
