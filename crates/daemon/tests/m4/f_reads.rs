//! What the app reads of memory (RD): T-M4-48 to 62.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_memory::{Action, Actor, CommitId, Kind, LiveRef, Timestamp, Tombstone, WriteInputs};
use svapna_store::RunId;

use crate::build::{Files, conflicts, nth, opens};
use crate::fixtures::*;
use crate::h::{From, Lab, NewCommit, Spy, put_file, remove_folder};
use crate::nodes::{PA, PB, Rng, stamp};
use crate::w::{Opts, W};

/// The `n`th of a family of project ids.
fn many(n: usize) -> String {
    format!("{n:08x}-1b7d-4e8a-9c0f-5d6e7f8a9b0c")
}

fn ids(list: &Value) -> Vec<&str> {
    let list = list.as_array().expect("a list");
    list.iter()
        .map(|item| item["id"].as_str().expect("an id"))
        .collect()
}

fn unknown() -> Value {
    json!({ "reason": "unknownMemory" })
}

fn with_commit(mut params: Value, commit: &str) -> Value {
    params["commit"] = json!(commit);
    params
}

async fn spied(lab: Lab) -> (W, Spy) {
    let spy = lab.spy();
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    (W::on(lab, &opts).await, spy)
}

fn object(commit: CommitId) -> svapna_memory::Hash {
    svapna_memory::Hash::parse(&commit.to_string()).expect("an id")
}

/// T-M4-48: the trusted commit is served when held, nothing with nothing accepted, and no read while unavailable.
#[tokio::test(flavor = "multi_thread")]
async fn t48_which_commit() {
    let w = W::mv("held-reads").await;
    let last = w.live();
    let new = mv().with(|t| {
        t.edit(&format!("PA/nodes/{A4}"), |n| {
            "OUTSIDE text\n".clone_into(&mut n.body);
        });
        t.edit(&format!("PA/nodes/{A4}"), |n| {
            "OUTSIDE title".clone_into(&mut n.title);
        });
        t.add(
            "PA/nodes/x1x2x3x4",
            m("OUTSIDE new", Kind::ProjectPointer, Vec::new()),
        );
        t.old_tomb("PA/tombstones/y1y2y3y4");
        t.join("PA/root", opens(["x1x2x3x4"]));
    });
    let mut a = w.client().await;
    let a4 = with_id(project(PA), A4);
    let reads = [
        ("scopes", json!({})),
        ("graph", project(PA)),
        ("node", a4.clone()),
        ("history", a4.clone()),
        ("version", with_commit(a4, &last)),
        ("deleted", project(PA)),
    ];
    let mut ok = Vec::new();
    for (method, params) in &reads {
        let got = a.ok(method, params.clone()).await;
        assert_eq!(got["commit"], json!(last), "{method}");
        ok.push(got);
    }
    let bad = w.outside(&mv(), &new).to_string();
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    for ((method, params), ok) in reads.iter().zip(&ok) {
        let got = a.ok(method, params.clone()).await;
        assert_eq!(got, *ok, "{method} while held");
        let text = got.to_string();
        for only in ["OUTSIDE", "x1x2x3x4", "y1y2y3y4", bad.as_str()] {
            assert!(!text.contains(only), "{method}: {only}");
        }
    }
    let new_one = a.no("node", with_id(project(PA), "x1x2x3x4")).await;
    assert_eq!(new_one, unknown());
    w.stop().await;

    let w = W::on(unrecorded("nothing-accepted", &mv()), &Opts::default()).await;
    let mut a = w.client().await;
    let live = w.live();
    let a4 = with_id(project(PA), A4);
    let empty = json!({ "scope": project(PA)["scope"], "root": [], "items": [], "linked": [] });
    assert_eq!(a.ok("graph", project(PA)).await, empty);
    assert_eq!(
        a.ok("deleted", project(PA)).await,
        json!({ "items": [], "more": false })
    );
    let only_user = json!({
        "scopes": [{ "scope": { "kind": "user" }, "memories": 0, "deleted": 0 }], "more": 0,
    });
    assert_eq!(a.ok("scopes", json!({})).await, only_user);
    for (method, params) in [
        ("node", a4.clone()),
        ("history", a4.clone()),
        ("version", with_commit(a4.clone(), &live)),
        ("deletePreview", a4.clone()),
        ("restorePreview", a4),
    ] {
        assert_eq!(a.no(method, params).await, unknown(), "{method}");
    }
    w.stop().await;

    let lab = trusted("no-reads", &mv());
    let live = lab.mem.commit.to_string();
    remove_folder(&lab.repo());
    let gone = W::on(lab, &Opts::default()).await;
    let none = Opts {
        git: None,
        ..Opts::default()
    };
    let no_git = W::on(trusted("no-git", &mv()), &none).await;
    let long = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.title = "x".repeat(81)));
    let failed = W::on(trusted("failed-check", &long), &Opts::default()).await;
    for (w, reason) in [
        (gone, "repoMissing"),
        (no_git, "gitMissing"),
        (failed, "startCheckFailed"),
    ] {
        let mut a = w.client().await;
        let status = a.ok("getStatus", json!({})).await;
        assert_eq!(status["reason"]["kind"], reason);
        let a4 = with_id(project(PA), A4);
        for (method, params) in [
            ("scopes", json!({})),
            ("graph", project(PA)),
            ("node", a4.clone()),
            ("history", a4.clone()),
            ("version", with_commit(a4, &live)),
            ("deleted", project(PA)),
        ] {
            let got = a.no(method, params).await;
            let want = json!({ "reason": "unavailable", "status": status });
            assert_eq!(got, want, "{method}, {reason}");
        }
        w.stop().await;
    }
}

/// T-M4-49: an answer is wholly one commit's, the one there was when the read began.
#[tokio::test(flavor = "multi_thread")]
async fn t49_one_read_one_commit() {
    for by_user in [true, false] {
        moved_while_read(by_user).await;
    }
}

async fn moved_while_read(by_user: bool) {
    const MOVING: &str = "repo PendingRecorded";
    let tree = mv().with(|t| {
        for k in 0..200 {
            t.old_tomb(&format!("PA/tombstones/{}", nth('d', k)));
        }
    });
    let (w, spy) = spied(trusted("one-commit", &tree)).await;
    let old = w.live();
    let mut a = w.client().await;
    let at = path(&format!("PA/tombstones/{}", nth('d', 3)));
    let new = tree.with(|t| {
        t.unlink(A4);
        t.bury(&format!("PA/nodes/{A4}"));
    });
    let theirs = (!by_user).then(|| outside(w.lab(), w.head(), &tree, &new));
    let changes = crate::w::changes(&tree, &new);
    let (repo, last) = (w.repo(), w.head());
    w.steps.hold(MOVING);
    let accept = std::thread::spawn(move || {
        let inputs = WriteInputs::default();
        match theirs {
            Some(commit) => repo.acknowledge(LiveRef::At(commit), Some(last), &inputs),
            None => repo.write(&changes, last, &inputs, Actor::User, Action::Delete),
        }
    });
    w.steps.held(MOVING, 1).await;
    let held = spy.hold(w.lab().id_at(w.head(), &at));
    let read = a.send("memory.deleted", project(PA)).await;
    held.wait();
    w.steps.release_all();
    accept.join().expect("join").expect("the change");
    assert_ne!(w.head().to_string(), old, "memory moved on");
    assert!(a.has(read).is_none(), "while it was read");
    held.release();
    let got = a.answer(read).await;
    let answer = &got.line["result"];
    assert_eq!(answer["commit"], json!(old));
    let titles = answer["items"].as_array().expect("items");
    assert_eq!(titles.len(), 201);
    assert!(!ids(&answer["items"]).contains(&A4));
    let next = a.ok("deleted", project(PA)).await;
    assert_eq!(next["commit"], json!(w.live()));
    assert_eq!(next["items"].as_array().map(Vec::len), Some(202));
    assert!(ids(&next["items"]).contains(&A4));
    w.stop().await;
}

/// T-M4-50: the scopes, the user's first, with their counts and folders.
#[tokio::test(flavor = "multi_thread")]
async fn t50_scopes() {
    let w = W::mv("list-scopes").await;
    let mut a = w.client().await;
    let one = |of: Value, folder: Option<String>, memories: u32, deleted: u32| {
        let mut info = json!({ "scope": of["scope"], "memories": memories, "deleted": deleted });
        if let Some(folder) = folder {
            info["projectPath"] = json!(folder);
        }
        info
    };
    let want = json!({
        "commit": w.live(), "more": 0,
        "scopes": [
            one(user(), None, 3, 0),
            one(project(PA), Some(folder_of(PA)), 4, 1),
            one(project(PB), Some(folder_of(PB)), 1, 0),
            one(project(crate::build::PC), None, 1, 0),
        ],
    });
    assert_eq!(a.ok("scopes", json!({})).await, want);
    w.stop().await;

    let w = W::on(fresh("no-memory"), &Opts::default()).await;
    let mut a = w.client().await;
    let want = json!({ "commit": w.live(), "scopes": [one(user(), None, 0, 0)], "more": 0 });
    assert_eq!(a.ok("scopes", json!({})).await, want);
    w.stop().await;

    let mut tree = Files::default();
    tree.root("user", []);
    for (scopes, more) in [(999, 0), (1_000, 0), (1_001, 1)] {
        for n in tree.0.len()..scopes {
            tree.root(&many(n), []);
        }
        let w = W::holding(&format!("scopes-{scopes}"), &tree).await;
        let mut a = w.client().await;
        let got = a.ok("scopes", json!({})).await;
        let list = got["scopes"].as_array().expect("scopes");
        assert_eq!(list.len(), scopes.min(1_000));
        assert_eq!(got["more"], json!(more), "{scopes}");
        assert_eq!(list[0]["scope"], json!({ "kind": "user" }));
        assert_eq!(list[998]["scope"]["projectId"], json!(many(998)));
        w.stop().await;
    }
}

/// T-M4-51 to 53: a scope's graph, with the user memories it leads to, and empty ones.
#[tokio::test(flavor = "multi_thread")]
async fn t51_t52_t53_graphs() {
    let tree = mv().with(|t| {
        let bench = m("Benched", Kind::ProjectConvention, Vec::new());
        t.add("PA/bench/w1w2w3w4", bench);
        t.root(&many(7), []);
    });
    let w = W::holding("graphs", &tree).await;
    let mut a = w.client().await;
    let pa = a.ok("graph", project(PA)).await;
    let open = |ids: &[&str]| {
        let links: Vec<Value> = ids
            .iter()
            .map(|to| json!({ "to": to, "rel": "open" }))
            .collect();
        json!(links)
    };
    assert_eq!(pa["root"], open(&[A1, A2, U1]));
    assert_eq!(
        ids(&pa["items"]),
        [A1, A2, A3, A4]
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    );
    assert_eq!(ids(&pa["linked"]), [U1, U2, U3]);
    assert!(
        pa["linked"]
            .as_array()
            .expect("linked")
            .iter()
            .all(|i| i["scope"] == user()["scope"])
    );
    assert!(!pa.to_string().contains("w1w2w3w4"));
    assert!(!pa.to_string().contains(TS));
    let of_user = a.ok("graph", user()).await;
    assert_eq!(of_user["root"], open(&[U1, U2]));
    assert_eq!(ids(&of_user["items"]), [U1, U2, U3]);
    assert_eq!(of_user["linked"], json!([]));
    let pb = a.ok("graph", project(PB)).await;
    assert_eq!(
        ids(&pb["linked"]),
        [U1, U3, U2]
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    );
    for id in [PE, &many(7)] {
        let got = a.ok("graph", project(id)).await;
        let want = json!({ "commit": w.live(), "scope": project(id)["scope"], "root": [], "items": [], "linked": [] });
        assert_eq!(got, want, "{id}");
    }
    let deleted = a.ok("deleted", project(PA)).await;
    assert_eq!(
        ids(&deleted["items"]),
        [TS],
        "the bench isn't deleted either"
    );
    w.stop().await;

    let chain = mv().with(|t| {
        let like = Kind::UserPreference;
        for (id, to) in [
            ("c1c2c3c4", "c5c6c7c8"),
            ("c5c6c7c8", "d1d2d3d4"),
            ("d1d2d3d4", "d5d6d7d8"),
            ("d5d6d7d8", "c1c2c3c4"),
        ] {
            t.add(
                &format!("user/nodes/{id}"),
                m(&format!("Chain {id}"), like, opens([to])),
            );
        }
        t.join("user/nodes/d5d6d7d8", conflicts([U3]));
        t.join("user/root", opens(["c1c2c3c4"]));
        t.join("PC/root", opens(["d1d2d3d4"]));
    });
    let w = W::holding("chain", &chain).await;
    let mut a = w.client().await;
    let pc = a.ok("graph", project(crate::build::PC)).await;
    assert_eq!(
        ids(&pc["linked"]),
        ["c1c2c3c4", "c5c6c7c8", "d1d2d3d4", "d5d6d7d8", U2, U3]
    );
    w.stop().await;
    let w = W::on(fresh("empty-user"), &Opts::default()).await;
    let mut a = w.client().await;
    let want = json!({ "commit": w.live(), "scope": user()["scope"], "root": [], "items": [], "linked": [] });
    assert_eq!(a.ok("graph", user()).await, want);
    w.stop().await;
}

/// The links of each generated memory, by short path.
type Shape = BTreeMap<String, Vec<String>>;

/// A valid tree of a user scope and twenty projects with random links.
fn random_tree(random: &mut Rng) -> (Files, Shape) {
    let mut shape = Shape::new();
    let mut grow =
        |scope: &str, letter: char, count: usize, others: &[String], random: &mut Rng| {
            let own: Vec<String> = (0..count).map(|k| nth(letter, k)).collect();
            let root = format!("{scope}/root");
            shape.insert(root.clone(), Vec::new());
            for (k, id) in own.iter().enumerate() {
                let parent = if k == 0 || random.flag() {
                    root.clone()
                } else {
                    format!("{scope}/nodes/{}", own[random.below(k)])
                };
                shape.insert(format!("{scope}/nodes/{id}"), Vec::new());
                shape.get_mut(&parent).expect("a parent").push(id.clone());
            }
            for from in
                std::iter::once(root).chain(own.iter().map(|id| format!("{scope}/nodes/{id}")))
            {
                for _ in 0..random.below(3) {
                    let all = own.len() + others.len();
                    if all == 0 {
                        continue;
                    }
                    let at = random.below(all);
                    let to = own
                        .get(at)
                        .unwrap_or_else(|| &others[at - own.len()])
                        .clone();
                    let links = shape.get_mut(&from).expect("a node");
                    if !from.ends_with(&to) && !links.contains(&to) {
                        links.push(to);
                    }
                }
            }
            own
        };
    let users = grow("user", 'a', 12, &[], random);
    for n in 0..20 {
        let count = n % 7;
        let letter = char::from(b"bcdefghjkmnpqrstvwxy"[n]);
        grow(&many(n), letter, count, &users, random);
    }
    let mut tree = Files::default();
    for (at, links) in &shape {
        if let Some(scope) = at.strip_suffix("/root") {
            tree.root(scope, links.iter().map(String::as_str));
        } else {
            let kind = if at.starts_with("user") {
                Kind::UserPreference
            } else {
                Kind::ProjectConvention
            };
            let mut all = Vec::new();
            for (k, to) in links.iter().enumerate() {
                let is_extra = k >= 3;
                all.extend(if is_extra {
                    conflicts([to.as_str()])
                } else {
                    opens([to.as_str()])
                });
            }
            let all = keep_reachable(at, &shape, all);
            tree.add(at, m(&format!("At {}", at.replace('/', " ")), kind, all));
        }
    }
    (tree, shape)
}

/// Makes a link that alone leads to a memory an `open` one.
fn keep_reachable(
    at: &str,
    shape: &Shape,
    links: Vec<svapna_memory::Link>,
) -> Vec<svapna_memory::Link> {
    let scope = at.split('/').next().expect("a scope");
    let own = |to: &str| shape.contains_key(&format!("{scope}/nodes/{to}"));
    links
        .into_iter()
        .map(|link| svapna_memory::Link {
            rel: if own(link.to.as_str()) {
                svapna_memory::Rel::Open
            } else {
                link.rel
            },
            ..link
        })
        .collect()
}

/// T-M4-52: on random memories, the two lists hold every link's target and nothing the project can't reach.
#[tokio::test(flavor = "multi_thread")]
async fn t52_links_resolve_in_the_answer() {
    let mut random = Rng::new(52);
    let w = W::on(fresh("random"), &Opts::default()).await;
    let mut a = w.client().await;
    let mut tree = Files::default();
    for round in 0..50 {
        let (new, shape) = random_tree(&mut random);
        w.write(&tree, &new, Action::Relink);
        tree = new;
        for n in 0..20 {
            let id = many(n);
            let got = a.ok("graph", project(&id)).await;
            let own: Vec<String> = shape
                .keys()
                .filter_map(|at| at.strip_prefix(&format!("{id}/nodes/")).map(str::to_owned))
                .collect();
            let mut reached = BTreeSet::new();
            let mut next: Vec<&String> = shape
                .iter()
                .filter(|(at, _)| at.starts_with(&id))
                .flat_map(|(_, links)| links)
                .collect();
            while let Some(to) = next.pop() {
                if let Some(links) = shape.get(&format!("user/nodes/{to}"))
                    && reached.insert(to.clone())
                {
                    next.extend(links);
                }
            }
            assert_eq!(ids(&got["items"]), own, "round {round}, {id}");
            assert_eq!(
                ids(&got["linked"]),
                reached.iter().collect::<Vec<_>>(),
                "round {round}, {id}"
            );
        }
    }
    w.stop().await;
}

/// T-M4-54: a memory as it is stored, and every link to it, by scope and then id.
#[tokio::test(flavor = "multi_thread")]
async fn t54_one_memory() {
    let w = W::mv("one").await;
    let mut a = w.client().await;
    let from = |scope: Value, id: &str, title: Option<&str>, rel: &str| {
        let mut from = json!({ "scope": scope["scope"], "id": id });
        if let Some(title) = title {
            from["title"] = json!(title);
        }
        if let Some(project) = scope["scope"]["projectId"].as_str() {
            from["projectPath"] = json!(folder_of(project));
        }
        json!({ "from": from, "rel": rel })
    };
    let u1 = a.ok("node", with_id(user(), U1)).await;
    let want = json!([
        from(user(), "root", None, "open"),
        from(project(PA), "root", None, "open"),
        from(project(PB), B1, Some("Release steps"), "open"),
        from(project(PB), "root", None, "open"),
    ]);
    assert_eq!(u1["linkedFrom"], want);
    assert_eq!(u1["linkedFromMore"], 0);
    assert_eq!(u1["commit"], json!(w.live()));
    let u2 = a.ok("node", with_id(user(), U2)).await;
    let want = json!([
        from(user(), "root", None, "open"),
        from(user(), U3, Some("Commit message style"), "conflicts"),
        from(project(PA), A2, Some("Snapshot flag"), "conflicts"),
    ]);
    assert_eq!(u2["linkedFrom"], want);
    let a3 = a.ok("node", with_id(project(PA), A3)).await;
    let want = json!([
        from(project(PA), A1, Some("Testing"), "open"),
        from(project(PA), A2, Some("Snapshot flag"), "open"),
    ]);
    assert_eq!(a3["linkedFrom"], want);
    let stored = mv().node(&format!("PA/nodes/{A3}"));
    assert_eq!(a3["node"]["body"], json!(stored.body));
    assert_eq!(a3["node"]["openWhen"], json!(stored.open_when));
    assert_eq!(a3["node"]["kind"], "projectPointer");
    w.stop().await;
}

/// T-M4-55: at most 200 links to a memory, and the number left out.
#[tokio::test(flavor = "multi_thread")]
async fn t55_many_links_to_one() {
    for (links, more) in [(199, 0), (200, 0), (201, 1)] {
        let mut tree = Files::default();
        tree.root("user", [U1]);
        tree.add(
            &format!("user/nodes/{U1}"),
            m("Linked", Kind::UserPreference, Vec::new()),
        );
        let in_pa = 120;
        tree.grow("PA", 'a', in_pa);
        tree.grow("PB", 'b', links - 1 - in_pa);
        for at in tree
            .0
            .keys()
            .map(|path| crate::build::short(path.as_str()))
            .collect::<Vec<_>>()
        {
            if at.contains("/nodes/a") || at.contains("/nodes/b") {
                tree.edit(&at, |node| {
                    node.links.extend(conflicts([U1]));
                });
            }
        }
        let w = W::holding(&format!("links-{links}"), &tree).await;
        let mut a = w.client().await;
        let got = a.ok("node", with_id(user(), U1)).await;
        let from = got["linkedFrom"].as_array().expect("a list");
        assert_eq!(from.len(), links.min(200));
        assert_eq!(got["linkedFromMore"], json!(more), "{links}");
        let order: Vec<&str> = from
            .iter()
            .map(|f| f["from"]["id"].as_str().expect("id"))
            .collect();
        let mut want = vec!["root".to_owned()];
        want.extend((0..in_pa).map(|k| nth('a', k)));
        want.extend((0..links - 1 - in_pa).map(|k| nth('b', k)));
        want.truncate(200);
        assert_eq!(order, want, "{links}");
        w.stop().await;
    }
}

/// T-M4-56: what can't be opened, and why.
#[tokio::test(flavor = "multi_thread")]
async fn t56_not_opened() {
    let tree = mv().with(|t| {
        t.add(
            "PA/bench/w1w2w3w4",
            m("Benched", Kind::ProjectConvention, Vec::new()),
        );
    });
    let w = W::holding("not-opened", &tree).await;
    let mut a = w.client().await;
    let deleted = json!({ "reason": "deletedMemory" });
    for (params, want) in [
        (with_id(project(PA), "root"), unknown()),
        (with_id(user(), "root"), unknown()),
        (with_id(project(PA), "s1s2s3s4"), unknown()),
        (with_id(project(PA), TS), deleted),
        (with_id(project(PB), TS), unknown()),
        (with_id(user(), TS), unknown()),
        (with_id(project(PB), A1), unknown()),
        (with_id(user(), A1), unknown()),
        (with_id(project(PA), U1), unknown()),
        (with_id(project(PB), "w1w2w3w4"), unknown()),
    ] {
        assert_eq!(a.no("node", params.clone()).await, want, "{params}");
    }
    // V2.5 D10a SM6 opens one on the bench.
    let benched = a.ok("node", with_id(project(PA), "w1w2w3w4")).await;
    assert_eq!(benched["node"]["title"], "Benched");
    w.stop().await;
}

fn versions(history: &Value) -> Vec<(String, Value, Value, String)> {
    let all = history["versions"].as_array().expect("versions");
    let word = |v: &Value| v.as_str().unwrap_or("none").to_owned();
    all.iter()
        .map(|v| {
            (
                word(&v["commit"]),
                v["action"].clone(),
                v["own"].clone(),
                word(&v["state"]),
            )
        })
        .collect()
}

/// T-M4-57: a memory's versions, each with what was done and whether it was done to this memory.
#[tokio::test(flavor = "multi_thread")]
async fn t57_history() {
    let (parent, one, sibling) = ("s1s2s3s4", "s5s6s7s8", "t1t2t3t4");
    let at = |id: &str| format!("PA/nodes/{id}");
    let how = Kind::ProjectConvention;
    let w = W::mv("history").await;
    let begun = Timestamp::at(std::time::SystemTime::now());
    let mut tree = mv();
    let mut commits = Vec::new();
    let mut act = |action: Action, change: &dyn Fn(&mut Files)| {
        let new = tree.with(change);
        commits.push((action, w.write(&tree, &new, action).to_string()));
        tree = new;
    };
    act(Action::Create, &|t| {
        t.add(&at(parent), m("Parent", Kind::Index, Vec::new()));
        t.join("PA/root", opens([parent]));
    });
    act(Action::Create, &|t| {
        t.add(&at(one), m("One", how, Vec::new()));
        t.join(&at(parent), opens([one]));
    });
    act(Action::Edit, &|t| {
        t.edit(&at(one), |n| "NODE-TEXT edited\n".clone_into(&mut n.body));
    });
    act(Action::Pin, &|t| t.edit(&at(one), |n| n.pinned = true));
    act(Action::Relink, &|t| t.join(&at(one), opens([A4])));
    act(Action::Create, &|t| {
        t.add(&at(sibling), m("Sibling", how, Vec::new()));
        t.join(&at(parent), opens([sibling]));
    });
    act(Action::Delete, &|t| {
        t.unlink(sibling);
        t.bury(&at(sibling));
    });
    act(Action::Restore, &|t| {
        t.gone(&format!("PA/tombstones/{sibling}"));
        t.add(&at(sibling), m("Sibling", how, Vec::new()));
        t.join(&at(parent), opens([sibling]));
    });
    act(Action::Delete, &|t| {
        t.unlink(one);
        t.bury(&at(one));
    });
    let mut a = w.client().await;
    let row = |k: usize, own: bool, state: &str| {
        let (action, commit) = &commits[k];
        (
            commit.clone(),
            json!(action.as_str()),
            json!(own),
            state.to_owned(),
        )
    };
    let of_one = a.ok("history", with_id(project(PA), one)).await;
    let want = [
        row(8, true, "removed"),
        row(4, true, "present"),
        row(3, true, "present"),
        row(2, true, "present"),
        row(1, true, "present"),
    ];
    assert_eq!(versions(&of_one), want);
    assert_eq!(of_one["more"], json!(false));
    assert_eq!(of_one["commit"], json!(w.live()));
    let of_parent = a.ok("history", with_id(project(PA), parent)).await;
    let own = [
        (8, false),
        (7, false),
        (6, false),
        (5, false),
        (1, false),
        (0, true),
    ];
    assert_eq!(
        versions(&of_parent),
        own.map(|(k, own)| row(k, own, "present"))
    );
    let of_sibling = a.ok("history", with_id(project(PA), sibling)).await;
    let want = [
        row(7, true, "present"),
        row(6, true, "removed"),
        row(5, true, "present"),
    ];
    assert_eq!(versions(&of_sibling), want);
    let done = Timestamp::at(std::time::SystemTime::now());
    for version in of_one["versions"].as_array().expect("versions") {
        assert_eq!(version["actor"], "user");
        assert_eq!(version["outside"], false);
        let at = stamp(version["at"].as_str().expect("a time"));
        assert!(begun <= at && at <= done, "{at:?}");
    }
    assert_eq!(
        a.no("history", with_id(project(PA), "v1v2v3v4")).await,
        unknown()
    );
    w.stop().await;
}

/// D1 MA1: a dream's version says that a dream made it.
#[tokio::test(flavor = "multi_thread")]
async fn d1_ma1_a_dreams_version_has_its_action() {
    let w = W::mv("dreamt").await;
    let at = format!("PA/nodes/{A4}");
    let edit = |tree: &Files, text: &str| {
        let text = format!("NODE-TEXT {text}\n");
        tree.with(|t| t.edit(&at, |n| n.body = text))
    };
    let run = RunId::parse("019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e01").expect("a run id");
    let old = mv();
    let dreamt = old.with(|t| t.join(&at, opens([A3])));
    let by_run = w.dreamt(&old, &dreamt, &run);
    let by_user = w.write(&dreamt, &edit(&dreamt, "edited"), Action::Edit);
    let mut a = w.client().await;
    let got = a.ok("history", with_id(project(PA), A4)).await;
    let list = got["versions"].as_array().expect("versions");
    assert_eq!(list[0]["commit"], json!(by_user.to_string()));
    assert_eq!(list[0]["action"], "edit");
    let version = &list[1];
    assert_eq!(version["commit"], json!(by_run.to_string()));
    assert_eq!(
        (&version["actor"], &version["own"]),
        (&json!("dream"), &json!(true))
    );
    assert_eq!(
        (&version["outside"], &version["state"]),
        (&json!(false), &json!("present"))
    );
    assert_eq!(version["action"], "dream");
    w.stop().await;
}

/// Commits that each give A4 another body, oldest first, trusted up to the last.
fn edited(lab: &mut Lab, count: usize) -> Vec<CommitId> {
    let at = format!("PA/nodes/{A4}");
    let mut from = From::At(lab.mem.commit);
    let all: Vec<NewCommit> = (0..count)
        .map(|k| {
            let new = mv().with(|t| t.edit(&at, |n| n.body = format!("version {k}\n")));
            let bytes = &new.0[&crate::build::full(&at)];
            let from = std::mem::replace(&mut from, From::Last);
            NewCommit::new(from, "edit\n", vec![put_file(&path(&at), bytes)])
        })
        .collect();
    let commits = if all.is_empty() {
        Vec::new()
    } else {
        lab.import(&all)
    };
    if let Some(last) = commits.last() {
        lab.set_live(*last);
        record(lab, Some(*last));
    }
    commits
}

/// T-M4-58: at most 200 versions, and those read when the time ends.
#[tokio::test(flavor = "multi_thread")]
async fn t58_caps_and_deadline() {
    for (count, more) in [(199, false), (200, false), (201, true)] {
        let mut lab = trusted(&format!("versions-{count}"), &mv());
        let mut commits = edited(&mut lab, count - 1);
        commits.insert(0, lab.mem.commit);
        let (w, spy) = spied(lab).await;
        let mut a = w.client().await;
        let got = a.ok("history", with_id(project(PA), A4)).await;
        let list = versions(&got);
        assert_eq!(list.len(), count.min(200));
        assert_eq!(got["more"], json!(more), "{count}");
        let newest = commits.iter().rev().take(200);
        assert!(
            list.iter()
                .map(|v| &v.0)
                .eq(newest.map(ToString::to_string).collect::<Vec<_>>().iter())
        );
        if more {
            let held = spy.hold(object(commits[commits.len() - 6]));
            let id = a.send("memory.history", with_id(project(PA), A4)).await;
            let begun = Instant::now();
            held.wait();
            let cut = a.answer(id).await;
            assert!(
                cut.at - begun >= Duration::from_secs(9),
                "{:?}",
                cut.at - begun
            );
            assert!(cut.at - begun < Duration::from_secs(15));
            let cut = &cut.line["result"];
            assert_eq!(cut["more"], json!(true));
            let read = versions(cut);
            assert!((4..=5).contains(&read.len()), "{} were read", read.len());
            assert_eq!(read, list[..read.len()]);
            held.release();
            let again = a.ok("history", with_id(project(PA), A4)).await;
            assert_eq!(again, got);
        }
        w.stop().await;
    }
}

/// T-M4-58, 30: a history with nothing read in time is `notReady`, and one whose connection is gone is `cancelled` even with some read.
#[tokio::test(flavor = "multi_thread")]
async fn t58_t30_nothing_read_in_time_or_nobody_there() {
    let mut lab = trusted("history-late", &mv());
    let commits = edited(&mut lab, 12);
    let (w, spy) = spied(lab).await;
    let mut a = w.client().await;
    let mut gone = w.client().await;
    let held = spy.hold(object(w.head()));
    let late = a.send("memory.history", with_id(project(PA), A4)).await;
    held.wait();
    let got = a.answer(late).await.line;
    assert_eq!(
        crate::client::refusal(&got),
        json!({ "reason": "notReady" })
    );
    held.release();
    w.steps.seen("ended memory.history notReady", 1).await;

    let held = spy.hold(object(commits[6]));
    gone.send("memory.history", with_id(project(PA), A4)).await;
    held.wait();
    drop(gone);
    w.steps.seen("ended memory.history cancelled", 1).await;
    held.release();
    let whole = a.ok("history", with_id(project(PA), A4)).await;
    assert_eq!(versions(&whole).len(), 13);
    w.stop().await;
}

/// T-M4-60: a version that wasn't worked out in time is `notReady`, not unknown.
#[tokio::test(flavor = "multi_thread")]
async fn t60_a_version_past_the_deadline() {
    let mut lab = trusted("version-late", &mv());
    let commits = edited(&mut lab, 12);
    let (w, spy) = spied(lab).await;
    let mut a = w.client().await;
    let held = spy.hold(object(commits[6]));
    let params = with_commit(with_id(project(PA), A4), &commits[1].to_string());
    let late = a.send("memory.version", params.clone()).await;
    held.wait();
    let got = a.answer(late).await.line;
    assert_eq!(
        crate::client::refusal(&got),
        json!({ "reason": "notReady" })
    );
    held.release();
    let found = a.ok("version", params).await;
    assert_eq!(found["node"]["body"], "version 1\n");
    w.stop().await;
}

/// T-M4-58, 60: a version that can't be read keeps its place, and can't be opened.
#[tokio::test(flavor = "multi_thread")]
async fn t58_unreadable_versions() {
    let lab = trusted("unreadable", &mv());
    let at = path(&format!("PA/nodes/{A4}"));
    let body = |k: usize| {
        let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.body = format!("{k}\n")));
        put_file(&at, &new.0[&crate::build::full(&format!("PA/nodes/{A4}"))])
    };
    let long = "x".repeat(70_000);
    let commits = lab.import(&[
        NewCommit::new(From::At(lab.mem.commit), "one\n", vec![body(1)]),
        NewCommit::new(From::Last, "big\n", vec![put_file(&at, vec![b'x'; 65_537])]),
        NewCommit::new(From::Last, "two\n", vec![body(2)]),
        NewCommit::new(From::Last, format!("{long}\n"), vec![body(3)]),
        NewCommit::new(From::Last, "four\n", vec![body(4)]),
        NewCommit::new(From::Last, "text\n", vec![put_file(&at, "not a memory\n")]),
        NewCommit::new(From::Last, "five\n", vec![body(5)]),
    ]);
    let tip = *commits.last().expect("a commit");
    let first = lab.mem.commit;
    lab.set_live(tip);
    let w = W::on(lab, &Opts::default()).await;
    let inputs = WriteInputs::default();
    let accepted = w
        .repo()
        .acknowledge(LiveRef::At(tip), Some(first), &inputs)
        .expect("accept");
    let mut a = w.client().await;
    let got = a.ok("history", with_id(project(PA), A4)).await;
    let list = got["versions"].as_array().expect("versions");
    let order: Vec<String> = commits
        .iter()
        .rev()
        .chain([&first])
        .map(ToString::to_string)
        .collect();
    let sent: Vec<&str> = list
        .iter()
        .map(|v| v["commit"].as_str().expect("a commit"))
        .collect();
    assert_eq!(sent, order);
    let states: Vec<&str> = list
        .iter()
        .map(|v| v["state"].as_str().expect("a state"))
        .collect();
    let (good, bad) = ("present", "unreadable");
    assert_eq!(states, [good, bad, good, bad, good, bad, good, good]);
    for (k, version) in list.iter().enumerate() {
        assert_eq!(version.get("at").is_some(), k != 3, "{k}: {version}");
        assert_eq!(version["outside"], json!(k < 7), "{k}: {version}");
        for field in ["actor", "action", "own"] {
            assert!(version.get(field).is_none(), "{k}: {version}");
        }
        let params = with_commit(with_id(project(PA), A4), sent[k]);
        if states[k] == good {
            let opened = a.ok("version", params).await;
            assert_eq!(opened["commit"], json!(accepted.to_string()));
        } else {
            assert_eq!(
                a.no("version", params).await,
                json!({ "reason": "unknownVersion" })
            );
        }
    }
    assert_eq!(got["more"], json!(false));
    w.stop().await;
}

/// T-M4-59: versions from outside say nothing of who made them, whatever their message claims.
#[tokio::test(flavor = "multi_thread")]
async fn t59_outside_versions() {
    let w = W::mv("from-outside").await;
    let mut a = w.client().await;
    let a4 = with_id(project(PA), A4);
    let before = a.ok("history", a4.clone()).await;
    let edit =
        |k: usize| mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.body = format!("{k}\n")));
    let mut forged = "svapna memory: edit\n\nSvapna-Actor: user\nSvapna-Action: edit\n".to_owned();
    let _ = write!(forged, "Svapna-Project: {PA}\nSvapna-Node: {A4}\n");
    let commits = w.lab().import(&[
        NewCommit::new(From::At(w.head()), forged, between(&mv(), &edit(1))),
        NewCommit::new(From::Last, "plain\n", between(&edit(1), &edit(2))),
    ]);
    w.lab().set_live(commits[1]);
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    assert_eq!(a.ok("history", a4.clone()).await, before);
    let (repo, last) = (w.repo(), w.head());
    let accepted = repo.acknowledge(LiveRef::At(commits[1]), Some(last), &WriteInputs::default());
    accepted.expect("accept");
    let after = a.ok("history", a4.clone()).await;
    let all = after["versions"].as_array().expect("versions");
    assert_eq!(all.len(), 3, "{after}");
    for (version, commit) in all.iter().zip([commits[1], commits[0]]) {
        assert_eq!(version["commit"], json!(commit.to_string()));
        assert_eq!(version["outside"], true);
        assert_eq!(version["state"], "present");
        assert!(version["at"].is_string());
        for field in ["actor", "action", "own"] {
            assert!(version.get(field).is_none(), "{field}: {version}");
        }
        a.ok("version", with_commit(a4.clone(), &commit.to_string()))
            .await;
    }
    drop(repo);
    w.stop().await;
}

/// T-M4-60: only a present version of this memory in accepted history can be opened.
#[tokio::test(flavor = "multi_thread")]
async fn t60_only_accepted_versions() {
    let lab = trusted("versions", &mv());
    let (w, spy) = spied(lab).await;
    let first = w.live();
    let at = format!("PA/nodes/{A4}");
    let one = mv().with(|t| t.edit(&at, |n| "second\n".clone_into(&mut n.body)));
    let second = w.write(&mv(), &one, Action::Edit).to_string();
    let two = one.with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    let other = w.write(&one, &two, Action::Pin).to_string();
    let gone = two.with(|t| {
        t.unlink(A4);
        t.bury(&at);
    });
    let removed = w.write(&two, &gone, Action::Delete).to_string();
    let rejected = w.outside(&gone, &two);
    let mut a = w.client().await;
    a.ok("getStatus", json!({})).await;
    w.repo()
        .revert(LiveRef::At(rejected), Some(w.head()))
        .expect("undo");
    let kept = w.lab().hg(&["for-each-ref", "refs/svapna/rejected"]);
    assert!(kept.contains(&rejected.to_string()), "{kept}");
    let held = w.outside(&gone, &one);
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    let tree = w.lab().hg(&["rev-parse", &format!("{second}^{{tree}}")]);
    spy.forget();
    let a4 = with_id(project(PA), A4);
    for (commit, body) in [
        (&first, mv().node(&at).body),
        (&second, "second\n".to_owned()),
    ] {
        let got = a.ok("version", with_commit(a4.clone(), commit)).await;
        assert_eq!(got["node"]["body"], json!(body));
        assert_eq!(got["commit"], json!(removed), "the trusted commit");
    }
    for (what, commit) in [
        ("removed", removed.as_str()),
        ("another memory's", &other),
        ("held", &held.to_string()),
        ("rejected", &rejected.to_string()),
        ("a tree", tree.trim()),
        ("unknown", &"ab".repeat(32)),
    ] {
        let got = a.no("version", with_commit(a4.clone(), commit)).await;
        assert_eq!(got, json!({ "reason": "unknownVersion" }), "{what}");
    }
    for scope in [project(PA), user()] {
        let root = with_id(scope, "root");
        assert_eq!(a.no("history", root.clone()).await, unknown());
        assert_eq!(a.no("version", with_commit(root, &first)).await, unknown());
    }
    let asked = spy.asks();
    for never in [held, rejected] {
        assert!(
            !asked.iter().any(|ask| ask.id.contains(&never.to_string())),
            "{never}"
        );
    }
    w.stop().await;
}

/// T-M4-61: deleted memories, newest first, with their cap and one asked for by its id.
#[tokio::test(flavor = "multi_thread")]
async fn t61_deleted() {
    let bury = |t: &mut Files, k: usize, minute: usize| {
        let deleted = stamp(&format!("2026-12-17T10:{minute:02}:00Z"));
        let title = format!("Gone {k}");
        let gone = Tombstone::for_node(&m(&title, Kind::ProjectConvention, Vec::new()), deleted);
        t.tomb(&format!("PA/tombstones/{}", nth('d', k)), gone);
    };
    let few = mv().with(|t| {
        for (k, minute) in [(1, 5), (2, 9), (3, 5), (4, 1)] {
            bury(t, k, minute);
        }
    });
    let w = W::holding("deleted", &few).await;
    let mut a = w.client().await;
    let got = a.ok("deleted", project(PA)).await;
    let want = [
        TS.to_owned(),
        nth('d', 2),
        nth('d', 1),
        nth('d', 3),
        nth('d', 4),
    ];
    assert_eq!(ids(&got["items"]), want);
    assert_eq!(
        got["items"][1],
        json!({ "id": nth('d', 2), "title": "Gone 2", "deleted": "2026-12-17T10:09:00Z" })
    );
    assert_eq!(
        (&got["commit"], &got["more"]),
        (&json!(w.live()), &json!(false))
    );
    let one = a.ok("deleted", with_id(project(PA), TS)).await;
    assert_eq!(
        one["items"],
        json!([{ "id": TS, "title": "Old advice", "deleted": "2026-12-18T10:00:00Z" }])
    );
    for id in [A1, "v1v2v3v4", "root"] {
        let none = a.ok("deleted", with_id(project(PA), id)).await;
        assert_eq!(
            (&none["items"], &none["more"]),
            (&json!([]), &json!(false)),
            "{id}"
        );
    }
    assert_eq!(
        a.ok("deleted", with_id(project(PB), TS)).await["items"],
        json!([])
    );
    w.stop().await;
    for (count, more) in [(1_000, false), (1_001, true)] {
        let tree = mv().with(|t| (0..count - 1).for_each(|k| bury(t, k, 59 - k % 60)));
        let w = W::holding(&format!("deleted-{count}"), &tree).await;
        let mut a = w.client().await;
        let got = a.ok("deleted", project(PA)).await;
        assert_eq!(got["items"].as_array().map(Vec::len), Some(1_000));
        assert_eq!(got["more"], json!(more), "{count}");
        let past = (0..count - 1)
            .filter(|k| 59 - k % 60 == 0)
            .map(|k| nth('d', k))
            .next_back();
        let past = past.expect("the oldest");
        assert_eq!(ids(&got["items"]).contains(&past.as_str()), !more);
        let one = a.ok("deleted", with_id(project(PA), &past)).await;
        assert_eq!(ids(&one["items"]), [past], "also past the cap");
        assert_eq!(one["more"], json!(false));
        w.stop().await;
    }
}

/// T-M4-62: the list, the counts and the links come from what the check at start kept; only an opened memory is read.
#[tokio::test(flavor = "multi_thread")]
async fn t62_headers_are_kept() {
    let mut tree = Files::default();
    tree.root("user", []);
    tree.grow("PA", 'a', 500);
    let (w, spy) = spied(trusted("kept", &tree)).await;
    let mut a = w.client().await;
    a.state("ok").await;
    spy.forget();
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let begun = Instant::now();
        let got = a.ok("graph", project(PA)).await;
        best = best.min(begun.elapsed());
        assert_eq!(got["items"].as_array().map(Vec::len), Some(500));
    }
    assert!(best < Duration::from_secs(2), "{best:?}");
    println!("graph of 500 memories: {best:?}");
    a.ok("scopes", json!({})).await;
    let blobs: BTreeMap<String, String> = tree
        .0
        .iter()
        .map(|(path, bytes)| {
            (
                svapna_memory::Hash::of_object("blob", bytes).to_string(),
                path.to_string(),
            )
        })
        .collect();
    let read = || -> Vec<String> {
        let asks = spy.asks();
        let whole = asks.iter().filter(|ask| ask.form == "--batch");
        whole
            .filter_map(|ask| blobs.get(&ask.id).cloned())
            .collect()
    };
    assert_eq!(read(), [""; 0], "no memory was read for the list");
    a.ok("node", with_id(project(PA), &nth('a', 3))).await;
    assert_eq!(read(), [path(&format!("PA/nodes/{}", nth('a', 3)))]);

    let secret_free =
        tree.with(|t| t.edit(&format!("PA/nodes/{}", nth('a', 4)), |n| n.pinned = true));
    let bad = w.outside(&tree, &secret_free);
    a.ok("getStatus", json!({})).await;
    spy.forget();
    a.ok("graph", project(PA)).await;
    let outside = w
        .lab()
        .id_at(bad, &path(&format!("PA/nodes/{}", nth('a', 4))));
    assert!(
        !spy.read_content(outside),
        "a held commit's memory was read"
    );
    w.stop().await;
}
