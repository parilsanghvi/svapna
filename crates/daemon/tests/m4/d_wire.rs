//! What goes over the wire (WT): T-M4-32, 33, 35, 36, 38, 39.

use serde_json::{Value, json};
use svapna_memory::{Kind, NodeFile};
use tokio::io::AsyncWriteExt as _;

use crate::build::{PC, dream, evidence, opens};
use crate::client::{C, assert_bad, assert_unknown_project};
use crate::fixtures::*;
use crate::h::{put, snap};
use crate::nodes::PA;
use crate::support::say;
use crate::w::{Opts, W};

/// T-M4-32: which scopes a read takes, and which ids svapna doesn't know.
#[tokio::test(flavor = "multi_thread")]
async fn t32_scopes_and_project_ids() {
    let w = W::mv("scopes").await;
    let mut a = w.client().await;
    let before = snap(&w.lab().home.join("projects"));
    let live = w.live();
    for (method, with) in [
        ("graph", json!({})),
        ("node", json!({ "id": U1 })),
        ("history", json!({ "id": U1 })),
        ("deleted", json!({})),
    ] {
        let params = |scope: Value| {
            let mut params = with.clone();
            params["scope"] = scope;
            params
        };
        let name = format!("memory.{method}");
        a.ok(method, params(json!({ "kind": "user" }))).await;
        let of = |id: &str| params(json!({ "kind": "project", "projectId": id }));
        let is_list = method == "graph" || method == "deleted";
        for id in [PA, PE, PC] {
            if is_list {
                let got = a.ok(method, of(id)).await;
                assert_eq!(got["commit"], json!(live), "{method} {id}");
            } else {
                let got = a.no(method, of(id)).await;
                assert_eq!(got, json!({ "reason": "unknownMemory" }), "{method} {id}");
            }
        }
        for id in [PZ, &PA.to_uppercase(), r"..\..\x", "../../x", ""] {
            let got = a.call(&name, of(id)).await;
            assert_unknown_project(&format!("{method} {id:?}"), &got);
        }
        for scope in [json!({ "kind": "project" }), json!({ "kind": "team" })] {
            let got = a.call(&name, params(scope.clone())).await;
            assert_bad(&format!("{method} {scope}"), &got);
        }
    }
    for id in [PA, PE, PC] {
        let got = a.ok("counts", project(id)).await;
        assert_eq!(got, json!({ "tasks": 0, "items": [] }), "counts {id}");
    }
    a.ok("counts", user()).await;
    for id in [PZ, &PA.to_uppercase(), r"..\..\x", "../../x", ""] {
        let got = a.call("memory.counts", project(id)).await;
        assert_unknown_project(&format!("counts {id:?}"), &got);
    }
    for scope in [json!({ "kind": "project" }), json!({ "kind": "team" })] {
        let got = a.call("memory.counts", json!({ "scope": scope })).await;
        assert_bad(&format!("counts {scope}"), &got);
    }
    let empty = a.ok("graph", project(PE)).await;
    let none = json!({ "commit": live, "scope": project(PE)["scope"], "root": [], "items": [], "linked": [] });
    assert_eq!(empty, none);
    assert_eq!(snap(&w.lab().home.join("projects")), before);
    w.stop().await;
}

/// T-M4-33: memory of a project whose record is missing, newer or damaged still opens, with no folder named.
#[tokio::test(flavor = "multi_thread")]
async fn t33_no_readable_record() {
    let tree = mv().with(|t| t.join(&format!("PC/nodes/{C1}"), opens([U2])));
    let newer = json!({ "v": 9, "projectId": PC, "lastKnownPath": "C:\\never" }).to_string();
    for (label, record) in [
        ("none", None),
        ("newer", Some(newer)),
        ("damaged", Some("{".to_owned())),
    ] {
        let lab = trusted(&format!("record-{label}"), &tree);
        let folder = lab.home.join("projects");
        if let Some(record) = &record {
            put(&folder.join(format!("{PC}.json")), record);
        }
        let before = snap(&folder);
        let w = W::on(lab, &Opts::default()).await;
        let mut a = w.client().await;
        let graph = a.ok("graph", project(PC)).await;
        assert_eq!(graph["items"][0]["id"], C1, "{label}");
        let node = a.ok("node", with_id(project(PC), C1)).await;
        assert_eq!(node["node"]["title"], "Left behind", "{label}");
        let root =
            json!([{ "from": { "scope": project(PC)["scope"], "id": "root" }, "rel": "open" }]);
        assert_eq!(node["linkedFrom"], root, "{label}: no projectPath");
        let history = a.ok("history", with_id(project(PC), C1)).await;
        assert_eq!(
            history["versions"].as_array().map(Vec::len),
            Some(1),
            "{label}"
        );
        let linked = a.ok("node", with_id(user(), U2)).await;
        let from = linked["linkedFrom"].as_array().expect("a list");
        let from = from.iter().find(|from| from["from"]["id"] == C1);
        let from = from.expect("C1 links to it");
        assert!(from["from"].get("projectPath").is_none(), "{label}: {from}");
        assert_eq!(snap(&w.lab().home.join("projects")), before, "{label}");
        w.stop().await;
    }
}

/// T-M4-35: the shapes of a memory, a list item and a reference, and what they leave out.
#[tokio::test(flavor = "multi_thread")]
async fn t35_shapes() {
    let w = W::mv("shapes").await;
    let mut a = w.client().await;
    let node = a.ok("node", with_id(project(PA), A2)).await;
    let want = json!({
        "id": A2, "scope": project(PA)["scope"], "title": "Snapshot flag",
        "kind": "projectConvention",
        "summary": "NODE-TEXT-snapshot-flag-summary",
        "openWhen": "NODE-TEXT-snapshot-flag-when",
        "links": [{ "to": A3, "rel": "open" }, { "to": U2, "rel": "conflicts" }],
        "codeRefs": [
            { "path": "src/snap.rs", "commit": crate::build::COMMIT },
            { "path": "src/lib.rs", "symbol": "snapshot", "branch": "main", "commit": crate::build::COMMIT },
        ],
        "pinned": false, "protected": false, "author": "user",
        "created": "2026-12-18T10:00:00Z", "updated": "2026-12-18T10:00:00Z",
        "evidence": [], "body": "NODE-TEXT-snapshot-flag-body\n",
    });
    assert_eq!(node["node"], want);
    let root = json!([{
        "from": { "scope": project(PA)["scope"], "id": "root", "projectPath": folder_of(PA) },
        "rel": "open",
    }]);
    assert_eq!(node["linkedFrom"], root, "a root has no title");
    let graph = a.ok("graph", project(PA)).await;
    let item = json!({
        "id": A2, "scope": project(PA)["scope"], "title": "Snapshot flag",
        "kind": "projectConvention", "links": want["links"], "pinned": false,
        "protected": false, "codeRefCount": 2,
    });
    let items = graph["items"].as_array().expect("items");
    assert!(items.contains(&item), "{items:?}");
    let by_user = a.ok("node", with_id(user(), U1)).await;
    let from = &by_user["linkedFrom"][0]["from"];
    assert_eq!(*from, json!({ "scope": { "kind": "user" }, "id": "root" }));
    w.stop().await;

    let dreamt = NodeFile {
        author: dream(),
        evidence: vec![evidence("PA", "NODE-TEXT said")],
        pinned: true,
        ..m("Dreamt", Kind::ProjectConvention, Vec::new())
    };
    let tree = mv().with(|t| t.add(&format!("PA/nodes/{A4}"), dreamt));
    let w = W::holding("dreamt", &tree).await;
    let mut a = w.client().await;
    let node = a.ok("node", with_id(project(PA), A4)).await["node"].clone();
    assert_eq!(node["author"], "dream");
    assert_eq!(node["model"], "model-a");
    assert_eq!(node["dreamLogic"], "1");
    assert!(node.get("immune").is_none(), "{node}");
    let said = json!([{
        "date": "2026-12-17", "hash": crate::nodes::H1, "source": "userTyped",
        "projectId": PA, "snippet": "NODE-TEXT said",
    }]);
    assert_eq!(node["evidence"], said);
    w.stop().await;
}

/// T-M4-36: every string goes out as it is stored, hostile ones included, one valid line each.
#[tokio::test(flavor = "multi_thread")]
async fn t36_text_as_stored() {
    let odd = "}],\"x\":1 <script>alert(1)</script> \\n &amp;";
    let plain = NodeFile {
        title: "\"}],\"x\":1".to_owned(),
        summary: odd.to_owned(),
        open_when: "  spaces kept  ".trim().to_owned(),
        body: format!("\n\n  {odd}\n\n\nr\u{e9}sum\u{e9} \u{1f600}\n"),
        ..m("x", Kind::ProjectConvention, Vec::new())
    };
    let tree = mv().with(|t| t.add(&format!("PA/nodes/{A4}"), plain.clone()));
    let w = W::holding("raw", &tree).await;
    let mut a = w.client().await;
    let check = |node: &Value, of: &NodeFile| {
        assert_eq!(node["title"], json!(of.title));
        assert_eq!(node["summary"], json!(of.summary));
        assert_eq!(node["openWhen"], json!(of.open_when));
        assert_eq!(node["body"], json!(of.body));
    };
    check(
        &a.ok("node", with_id(project(PA), A4)).await["node"],
        &plain,
    );
    let graph = a.ok("graph", project(PA)).await;
    let items = graph["items"].as_array().expect("items");
    let item = items.iter().find(|item| item["id"] == A4).expect("A4");
    assert_eq!(item["title"], json!(plain.title));

    let hostile = NodeFile {
        title: "a\u{202e}b\u{200b}c\u{2028}d\u{7}".to_owned(),
        summary: "\u{2066}hidden\u{2069}\u{1b}[31m".to_owned(),
        body: "line\u{2028}line\u{85}\u{0}\u{feff}<!-- x -->\n".to_owned(),
        ..plain
    };
    let bad = tree.with(|t| t.add(&format!("PA/nodes/{A4}"), hostile.clone()));
    let middle = outside(w.lab(), w.head(), &tree, &bad);
    let after = outside(w.lab(), middle, &bad, &tree);
    a.ok("getStatus", json!({})).await;
    let inputs = svapna_memory::WriteInputs::default();
    let last = w.repo().status().last;
    let live = svapna_memory::LiveRef::At(after);
    w.repo().acknowledge(live, last, &inputs).expect("accept");
    let mut version = with_id(project(PA), A4);
    version["commit"] = json!(middle.to_string());
    let id = a.send("memory.version", version).await;
    let got = a.answer(id).await;
    check(&got.line["result"]["node"], &hostile);
    w.stop().await;
}

/// T-M4-38: params without the method's form are refused before memory is touched, and never quoted.
#[tokio::test(flavor = "multi_thread")]
async fn t38_malformed_params() {
    let w = W::mv("malformed").await;
    let mut a = w.client().await;
    let live = w.live();
    let version = |commit: Value| {
        let mut params = with_id(project(PA), A4);
        params["commit"] = commit;
        params
    };
    let file = |live: Value| json!({ "live": live, "path": "user/root.md" });
    let at = |commit: &str| json!({ "kind": "at", "commit": commit });
    let mut rows = vec![
        ("graph", json!({})),
        ("graph", json!([project(PA)["scope"]])),
        ("graph", json!({ "scope": "user" })),
        (
            "graph",
            json!({ "scope": { "kind": "project", "projectId": 7 } }),
        ),
        ("node", project(PA)),
        ("node", json!({ "scope": project(PA)["scope"], "id": 7 })),
        ("node", json!({ "id": A4 })),
        ("deleted", with_id(project(PA), "../x")),
        ("deleted", with_id(project(PA), "NODE-TEXT")),
        ("version", with_id(project(PA), A4)),
        ("version", version(json!(live[..63]))),
        ("version", version(json!(live.to_uppercase()))),
        ("version", version(json!("live"))),
        ("version", version(json!(live.len()))),
        ("version", version(json!(format!("{live}\n")))),
        ("outsideChange", json!({ "after": 1 })),
        ("outsideFile", json!({ "path": "user/root.md" })),
        ("outsideFile", json!({ "live": at(&live) })),
        ("outsideFile", file(at("NODE-TEXT"))),
        ("outsideFile", file(at(&live[..63]))),
        ("outsideFile", file(json!({ "kind": "somewhere" }))),
        ("outsideFile", file(json!({ "kind": "at" }))),
        (
            "outsideFile",
            json!({ "live": at(&live), "last": "x", "path": "p" }),
        ),
        (
            "outsideFile",
            json!({ "live": at(&live), "path": "p", "skip": -1 }),
        ),
        ("counts", json!({})),
        ("counts", json!({ "scope": "user" })),
        ("counts", json!([project(PA)["scope"]])),
        ("chatNotices", json!({})),
        ("chatNotices", json!({ "chatId": 7 })),
        ("chatNotices", json!({ "chatId": "../x" })),
        ("chatNotices", json!({ "chatId": "NODE-TEXT" })),
        ("chatNotices", json!({ "chatId": PA.to_uppercase() })),
    ];
    let bad_ids = [
        "k3m9q2x",
        "k3m9q2xaa",
        "k3m9q2xi",
        "K3M9Q2XA",
        "../x",
        "",
        "k3m9q2x\u{e4}",
    ];
    for method in ["node", "history"] {
        rows.extend(bad_ids.map(|id| (method, with_id(project(PA), id))));
    }
    rows.extend(bad_ids.map(|id| {
        ("version", {
            let mut params = version(json!(live));
            params["id"] = json!(id);
            params
        })
    }));
    let starts = w.repo().reader().starts();
    for (method, params) in rows {
        let got = a.call(&format!("memory.{method}"), params.clone()).await;
        assert_bad(&format!("{method} {params}"), &got);
        assert_eq!(got["error"]["message"], "Invalid params", "{params}");
    }
    assert_eq!(w.repo().reader().starts(), starts);
    for method in ["getStatus", "scopes"] {
        let got = a.call(&format!("memory.{method}"), json!([])).await;
        assert_bad(&format!("{method} []"), &got);
    }
    w.stop().await;
}

/// T-M4-39: a connection that doesn't read is owed one status, the newest, and loses nothing else.
#[tokio::test(flavor = "multi_thread")]
async fn t39_latest_status_only() {
    let w = W::mv("latest").await;
    let folder = chat_folder(w.lab());
    let mut c = w.chat_client().await;
    let chat = w.d().create(&mut c, &folder).await;
    w.tt.push(say("done"));
    w.d().run(&mut c, &chat, "hello").await;
    let (mut pipe, rest) = C::unread(&w.lab().home).await;
    let subscribe = json!({ "jsonrpc": "2.0", "id": 7, "method": "chat.subscribe", "params": { "chatId": chat, "afterSeq": 0 } });
    pipe.write_all(format!("{subscribe}\n").as_bytes())
        .await
        .expect("write");
    let mut asked = 0;
    loop {
        let ask = json!({ "jsonrpc": "2.0", "id": 100 + asked, "method": "memory.graph", "params": project(PA) });
        pipe.write_all(format!("{ask}\n").as_bytes())
            .await
            .expect("write");
        asked += 1;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while w.steps.count("ended memory.graph ok") < asked && std::time::Instant::now() < until {
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
        if w.steps.count("ended memory.graph ok") < asked {
            break;
        }
        assert!(asked < 1_000, "the pipe never filled");
    }
    let last = 99 + i64::try_from(asked).expect("a count");
    let good = w.head();
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    let bad = w.outside(&mv(), &new);
    let mut a = w.client().await;
    for k in 0..50 {
        w.lab().set_live(if k % 2 == 0 { bad } else { good });
        let state = a.ok("getStatus", json!({})).await["state"].clone();
        assert_eq!(state, if k % 2 == 0 { "held" } else { "ok" });
    }
    w.steps.seen("publishing", 50).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut b = C::reading(pipe, &rest);
    b.answer(last).await;
    let end = b.ok("getStatus", json!({})).await;
    assert_eq!(end["state"], "ok");
    let statuses = b.statuses();
    assert!(statuses.len() <= 4, "{} statuses were kept", statuses.len());
    assert_eq!(statuses.last(), Some(&end));
    let got = b.got();
    let answers: Vec<i64> = got
        .iter()
        .filter_map(|got| got.line["id"].as_i64())
        .collect();
    let of_graphs = answers.iter().filter(|id| (100..=last).contains(*id));
    assert_eq!(of_graphs.count(), asked);
    let events = got.iter().filter(|got| got.line["method"] == "chat.event");
    assert!(events.count() > 0, "its chat's events");
    w.tt.push(say("more"));
    a.say(&chat, "again").await;
    let before = b.got().len();
    crate::w::until("the chat goes on", || {
        b.got()
            .iter()
            .skip(before.saturating_sub(1))
            .any(|got| got.line["method"] == "chat.event")
    })
    .await;
    w.stop().await;
}
