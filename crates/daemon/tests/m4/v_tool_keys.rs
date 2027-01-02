//! The keys of the user's tool servers are secrets for memory: the daemon's half of T-432-01, 02, 04, 06 and 08 of i426-repairs-tests.md.

use serde_json::{Value, json};

use crate::client::C;
use crate::fixtures::*;
use crate::l_actions::*;
use crate::n_saves::{on, write_no};
use crate::nodes::{PA, PB};
use crate::support::all_files;
use crate::w::{Keys, Opts, W};

const MK: &str = "TESTONLY-key-WsLpQnAzXkEdCjRfViTgBhYuNmOxJw";

/// A service of this project whose key is MK; its id.
async fn with_server(a: &mut C, project: &str) -> String {
    let setup = json!({
        "kind": "service", "address": "https://localhost:1/mcp", "addressSecret": false,
        "header": "Authorization", "key": { "value": MK },
    });
    with_setup(a, project, &setup).await
}

async fn with_setup(a: &mut C, project: &str, setup: &Value) -> String {
    let server = json!({ "name": "Tickets", "allProjects": false, "setup": setup });
    let params = json!({ "projectId": project, "server": server });
    let r = a.call("toolServers.add", params).await;
    let id = r["result"]["serverId"].as_str();
    id.unwrap_or_else(|| panic!("toolServers.add: {r}"))
        .to_owned()
}

/// Fails unless the only secret found is the key, in this field.
#[track_caller]
fn assert_found(what: &str, got: &Value, field: &str) {
    assert_found_of(what, got, field, ("svapna key", MK));
}

/// The same for the secret with this name and this value.
#[track_caller]
fn assert_found_of(what: &str, got: &Value, field: &str, (name, value): (&str, &str)) {
    assert_eq!(got["reason"], "checkFailed", "{what}: {got}");
    let problems = got["problems"].as_array().expect("problems");
    let found: Vec<_> = problems.iter().filter(|p| p["code"] == "secret").collect();
    assert_eq!(found.len(), 1, "{what}: {got}");
    assert_eq!(found[0]["name"], name, "{what}: {got}");
    assert_eq!(found[0]["field"], field, "{what}: {got}");
    assert!(!got.to_string().contains(value), "{what}: {got}");
}

/// T-432-01, 02: the Memory page refuses the key of a server of another project, switched off, in a memory of a project and in one of the user's.
#[tokio::test(flavor = "multi_thread")]
async fn t432_01_the_memory_page() {
    let w = W::mv("tool-keys").await;
    let mut a = w.client().await;
    let id = with_server(&mut a, PB).await;
    let off = json!({ "serverId": id, "on": false });
    let r = a.call("toolServers.setOn", off).await;
    assert!(r.get("result").is_some(), "{r}");
    let first = w.live();
    let t = tree_at(&w, &first);
    for (scope, id) in [("PA", A4), ("user", U2)] {
        for field in ["title", "summary", "openWhen", "body"] {
            let text = format!("Log in with {MK} first");
            let mut edit = edited(&t, &format!("{scope}/nodes/{id}"), &|_| {});
            edit["draft"][field] = json!(text);
            let mut create = create_params(scope, "root", &m("Fresh", how(scope), Vec::new()));
            create["draft"][field] = json!(text);
            let mut restore = edit.clone();
            restore["from"] = json!(first);
            let mut asks = vec![("edit", edit), ("create", create), ("restore", restore)];
            if field != "body" {
                let entry = if scope == "PA" { A1 } else { U1 };
                let mut group = group_params(scope, "root", &[entry]);
                group[field] = json!(text);
                asks.push(("group", group));
            }
            for (method, params) in asks {
                let got = a.no(method, on(&first, params)).await;
                assert_found(&format!("{method} in {scope}, {field}"), &got, field);
            }
        }
    }
    assert_eq!(w.live(), first);
    for got in a.got() {
        assert!(!got.line.to_string().contains(MK), "a window was sent it");
    }
    let lab = w.stop().await;
    for (path, bytes) in all_files(&lab.home) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(MK), "{}", path.display());
    }
}

/// T-432-08: the Memory page says the variable's own name, and an argument's part goes by the one of every key.
#[tokio::test(flavor = "multi_thread")]
async fn t432_08_the_name_of_a_secret() {
    const VALUE: &str = "QaWsEdRfTg-00001";
    const TOKEN: &str = "ZxCvBnMkLp-00002";
    let w = W::mv("tool-keys-names").await;
    let mut a = w.client().await;
    let hidden = |text: &str| json!({ "secret": { "value": text } });
    let setup = json!({
        "kind": "program", "command": "npx", "args": [hidden(&format!("--token={TOKEN}"))],
        "env": [{ "name": "NODE_ENV", "value": hidden(VALUE) }],
    });
    with_setup(&mut a, PB, &setup).await;
    let first = w.live();
    let t = tree_at(&w, &first);
    for secret in [("NODE_ENV", VALUE), ("svapna key", TOKEN)] {
        for field in ["title", "summary", "openWhen", "body"] {
            let mut edit = edited(&t, &format!("PA/nodes/{A4}"), &|_| {});
            edit["draft"][field] = json!(format!("Set {} first", secret.1));
            let got = a.no("edit", on(&first, edit)).await;
            assert_found_of(field, &got, field, secret);
        }
    }
    assert_eq!(w.live(), first);
    w.stop().await;
}

fn how(scope: &str) -> svapna_memory::Kind {
    if scope == "user" {
        svapna_memory::Kind::UserPreference
    } else {
        svapna_memory::Kind::ProjectConvention
    }
}

/// T-432-01: a change made outside svapna that holds the key is found by the check and refused by the accept.
#[tokio::test(flavor = "multi_thread")]
async fn t432_01_a_change_outside() {
    let w = W::mv("tool-keys-outside").await;
    let mut a = w.client().await;
    with_server(&mut a, PA).await;
    let last = w.live();
    let new = mv().with(|t| {
        t.edit(&format!("PA/nodes/{A4}"), |n| {
            n.body = format!("Log in with {MK} first\n");
        });
    });
    let live = w.outside(&mv(), &new);
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    let shown = json!({
        "live": { "kind": "at", "commit": live.to_string() }, "last": last, "checkId": "x",
    });
    let mut found = a.ok("checkOutside", shown.clone()).await;
    found["reason"] = json!("checkFailed");
    assert_found("checkOutside", &found, "body");
    let refused = a.no("acknowledge", shown.clone()).await;
    assert_found("acknowledge", &refused, "body");
    assert_eq!(a.ok("revert", shown).await["state"], "ok");
    w.stop().await;
}

/// T-432-04 a, d: while the key of any project's server can't be read, no write goes through, whatever its text; reading and the check go on.
#[tokio::test(flavor = "multi_thread")]
async fn t432_04_no_list_no_save() {
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let w = W::on(trusted("tool-keys-locked", &mv()), &opts).await;
    let mut a = w.client().await;
    let server = with_server(&mut a, PB).await;
    for n in 0..7 {
        let (method, params) = write_no(&w, &mut a, n).await;
        keys.lock_server(Some(&server));
        let live = w.live();
        let got = a.no(method, params.clone()).await;
        assert_eq!(got, json!({ "reason": "secretsUnavailable" }), "{method}");
        assert_eq!(w.live(), live, "{method}");
        a.ok("node", of("PA", A1)).await;
        a.ok("deletePreview", of("PA", A1)).await;
        assert_eq!(a.ok("recheck", json!({})).await["state"], "ok", "{method}");
        keys.lock_server(None);
        a.ok(method, params).await;
    }
    w.stop().await;
}

/// T-432-04: what was changed outside can be put back while the key can't be read.
#[tokio::test(flavor = "multi_thread")]
async fn t432_04_revert_needs_no_list() {
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let w = W::on(trusted("tool-keys-revert", &mv()), &opts).await;
    let mut a = w.client().await;
    let server = with_server(&mut a, PB).await;
    let last = w.live();
    let new = mv().with(|t| {
        t.edit(&format!("PA/nodes/{A4}"), |n| {
            "changed outside\n".clone_into(&mut n.body);
        });
    });
    let live = w.outside(&mv(), &new);
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    keys.lock_server(Some(&server));
    let shown = json!({
        "live": { "kind": "at", "commit": live.to_string() }, "last": last, "checkId": "x",
    });
    let got = a.no("acknowledge", shown.clone()).await;
    assert_eq!(got, json!({ "reason": "secretsUnavailable" }));
    assert_eq!(a.ok("revert", shown).await["state"], "ok");
    assert!(tree_at(&w, &w.live()) == mv());
    w.stop().await;
}

/// T-432-06: a memory that held the key before svapna knew it blocks nothing; only what is written anew is looked at.
#[tokio::test(flavor = "multi_thread")]
async fn t432_06_what_memory_already_holds() {
    let opts = Opts::default();
    let w = W::on(trusted("tool-keys-before", &mv()), &opts).await;
    let mut a = w.client().await;
    let at = format!("PA/nodes/{A4}");
    let held = edited(&mv(), &at, &|n| n.body = format!("Log in with {MK}\n"));
    a.ok("edit", on(&w.live(), held)).await;
    with_server(&mut a, PA).await;
    drop(a);
    let w = W::on(w.stop().await, &opts).await;
    let mut a = w.client().await;
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "ok");
    let t = tree_at(&w, &w.live());
    let other = edited(&t, &format!("PA/nodes/{A2}"), &|n| {
        "other\n".clone_into(&mut n.body);
    });
    a.ok("edit", on(&w.live(), other)).await;
    let keeps = edited(&t, &at, &|n| n.summary.push('!'));
    let got = a.no("edit", on(&w.live(), keeps)).await;
    assert_found("an edit that keeps it", &got, "body");
    let without = edited(&t, &at, &|n| "Log in\n".clone_into(&mut n.body));
    a.ok("edit", on(&w.live(), without)).await;
    w.stop().await;
}
