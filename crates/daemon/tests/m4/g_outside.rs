//! A change made outside svapna, as the user is shown it (OC): T-M4-63 to 78, and SL's part of 134.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::auto::scripts::diff_entries;
use svapna_memory::{Action, CommitId, Kind, LiveRef, NodeFile};
use svapna_protocol::Secret;

use crate::build::{Files, nth, opens};
use crate::client::{C, refusal};
use crate::fixtures::*;
use crate::h::{Lab, Spy, put, remove_folder};
use crate::nodes::{PA, PB, Rng};
use crate::w::{Keys, Opts, W, alone};

#[expect(
    clippy::needless_pass_by_value,
    reason = "it takes a commit or its text"
)]
fn at(commit: impl ToString) -> Value {
    json!({ "kind": "at", "commit": commit.to_string() })
}

/// The params that open one file of the change now on `live`.
fn shown(w: &W, path: &str) -> Value {
    let mut params = json!({ "live": at(w.live()), "path": path });
    if let Some(last) = w.repo().status().last {
        params["last"] = json!(last.to_string());
    }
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

/// A4's file.
fn a4() -> String {
    path(&format!("PA/nodes/{A4}"))
}

/// T-M4-63: every kind of change, the user's files first, and what lies outside the layout.
#[tokio::test(flavor = "multi_thread")]
async fn t63_what_changed() {
    let w = W::mv("changed").await;
    let new = mv().with(|t| {
        t.add(
            "PB/nodes/x1x2x3x4",
            m("Added", Kind::ProjectPointer, Vec::new()),
        );
        t.gone(&format!("PA/nodes/{A4}"));
        t.edit(&format!("PA/nodes/{A2}"), |n| {
            "other\n".clone_into(&mut n.body);
        });
        t.root("PA", [A2, A1, U1]);
        for id in [U3, U1] {
            t.edit(&format!("user/nodes/{id}"), |n| {
                "other\n".clone_into(&mut n.body);
            });
        }
        t.old_tomb("PB/tombstones/y1y2y3y4");
        t.add(
            "PA/bench/w1w2w3w4",
            m("Benched", Kind::ProjectConvention, Vec::new()),
        );
    });
    let mut changes = between(&mv(), &new);
    changes.push(put_raw("README.md", b"NODE-TEXT readme\n"));
    let live = outside_with(w.lab(), w.head(), changes);
    let mut a = w.client().await;
    let got = a.ok("outsideChange", json!({})).await;
    let file =
        |of: &str, change: &str, what: &str, scope: &Value, id: &str, title: Option<&str>| {
            let mut file = json!({
                "path": path(of), "change": change, "what": what, "scope": scope["scope"], "id": id,
            });
            if let Some(title) = title {
                file["title"] = json!(title);
            }
            file
        };
    let (pa, pb) = (project(PA), project(PB));
    let mut files = vec![
        file(
            "PA/bench/w1w2w3w4",
            "added",
            "bench",
            &pa,
            "w1w2w3w4",
            Some("Benched"),
        ),
        file(
            &format!("PA/nodes/{A2}"),
            "changed",
            "memory",
            &pa,
            A2,
            Some("Snapshot flag"),
        ),
        file(
            &format!("PA/nodes/{A4}"),
            "removed",
            "memory",
            &pa,
            A4,
            Some("CI refuses snapshots"),
        ),
        file("PA/root", "changed", "root", &pa, "root", None),
        file(
            "PB/nodes/x1x2x3x4",
            "added",
            "memory",
            &pb,
            "x1x2x3x4",
            Some("Added"),
        ),
        file(
            "PB/tombstones/y1y2y3y4",
            "added",
            "deletedEntry",
            &pb,
            "y1y2y3y4",
            Some("NODE-TEXT gone"),
        ),
    ];
    files.sort_by_key(|file| file["path"].as_str().expect("a path").to_owned());
    let of_user = [(U1, "Small commits"), (U3, "Commit message style")].map(|(id, title)| {
        let of = format!("user/nodes/{id}");
        file(&of, "changed", "memory", &user(), id, Some(title))
    });
    let files: Vec<Value> = of_user.into_iter().chain(files).collect();
    let want = json!({
        "last": w.head().to_string(), "live": at(live), "files": files, "more": 0,
        "unexpected": [{ "path": "README.md", "cut": false }], "unexpectedMore": 0,
    });
    assert_eq!(got, want);
    w.stop().await;
}

/// T-M4-64: the answer is for `live` as it is now, and only while memory is held.
#[tokio::test(flavor = "multi_thread")]
async fn t64_needs_a_hold() {
    let w = W::mv("holds").await;
    let good = w.head();
    let (mut a, b) = (w.client().await, w.client().await);
    b.status_no(1).await;
    let not_held = |got: &Value, state: &str| {
        assert_eq!(got["reason"], "notHeld", "{got}");
        assert_eq!(got["status"]["state"], state, "{got}");
    };
    let file = json!({ "live": at(good), "last": good.to_string(), "path": a4() });
    not_held(&a.no("outsideChange", json!({})).await, "ok");
    not_held(&a.no("outsideFile", file.clone()).await, "ok");
    let one = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    let two = mv().with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    let (mut told, x) = (1, w.outside(&mv(), &one));
    for (method, params) in [("outsideChange", json!({})), ("outsideFile", file)] {
        w.lab().set_live(x);
        a.ok("getStatus", json!({})).await;
        assert_eq!(b.status_no(told + 1).await["state"], "held");
        w.lab().set_live(good);
        not_held(&a.no(method, params).await, "ok");
        assert_eq!(b.status_no(told + 2).await["state"], "ok", "{method}");
        told += 2;
    }
    w.lab().set_live(x);
    a.ok("getStatus", json!({})).await;
    let y = w.outside(&mv(), &two);
    let got = a.ok("outsideChange", json!({})).await;
    assert_eq!(got["live"], at(y));
    assert_eq!(got["files"].as_array().map(Vec::len), Some(1));
    assert_eq!(got["files"][0]["id"], A2);
    assert_eq!(b.status_no(told + 2).await["live"], at(y));
    w.stop().await;

    let gone = trusted("holds-gone", &mv());
    remove_folder(&gone.repo());
    let w = W::on(gone, &Opts::default()).await;
    let mut a = w.client().await;
    not_held(&a.no("outsideChange", json!({})).await, "unavailable");
    let file = json!({ "live": at(good), "path": a4() });
    not_held(&a.no("outsideFile", file).await, "unavailable");
    w.stop().await;

    let lab = trusted("holds-starting", &mv());
    let bad = outside(&lab, lab.mem.commit, &mv(), &one);
    let spy = lab.spy();
    let slow = spy.hold(lab.id_at(lab.mem.commit, &a4()));
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    let w = W::starting(lab, &opts);
    let mut a = w.client().await;
    slow.wait();
    let change = a.send("memory.outsideChange", json!({})).await;
    let file = json!({ "live": at(bad), "last": w.lab().mem.commit.to_string(), "path": a4() });
    let file = a.send("memory.outsideFile", file).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(a.has(change).is_none() && a.has(file).is_none());
    assert_eq!(a.status_no(1).await["state"], "starting");
    slow.release();
    assert_eq!(a.answer(change).await.line["result"]["live"], at(bad));
    let entries = a.answer(file).await.line["result"]["entries"].clone();
    assert!(
        entries.as_array().is_some_and(|e| !e.is_empty()),
        "{entries}"
    );
    w.stop().await;
}

/// This many new memories of the user's, then of PB's, in OC1's order.
fn many(users: usize, in_pb: usize) -> Vec<String> {
    let of_user = (0..users).map(|k| format!("user/nodes/{}", nth('b', k)));
    let of_pb = (0..in_pb).map(|k| format!("PB/nodes/{}", nth('b', k)));
    of_user.chain(of_pb).collect()
}

/// T-M4-64: memory that is lost while a file is read has no change to show any more.
#[tokio::test(flavor = "multi_thread")]
async fn t64_lost_while_read() {
    let w = W::mv("lost").await;
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    w.outside(&mv(), &new);
    let mut a = w.client().await;
    a.ok("getStatus", json!({})).await;
    let blob = w.lab().id_at(w.head(), &a4());
    let params = shown(&w, &a4());
    w.lab().damage(blob, |bytes| bytes.truncate(4));
    let got = a.no("outsideFile", params).await;
    assert_eq!(got["reason"], "notHeld", "{got}");
    assert_eq!(got["status"]["state"], "unavailable", "{got}");
    assert_eq!(a.state("unavailable").await, got["status"]);
    w.stop().await;
}

/// T-M4-65, 75: a thousand files a call, the user's first, the rest with `after`, and a file past the first thousand still opens.
#[tokio::test(flavor = "multi_thread")]
async fn t65_a_thousand_and_the_rest() {
    let w = W::mv("thousand").await;
    let mut a = w.client().await;
    let listed = |got: &Value| -> Vec<String> {
        let files = got["files"].as_array().expect("files").iter();
        files
            .map(|file| file["path"].as_str().expect("a path").to_owned())
            .collect()
    };
    for (users, count, more) in [(3, 1_000, 0), (3, 1_001, 1), (1_200, 2_500, 1_500)] {
        let new = many(users, count - users);
        let tree = mv().with(|t| {
            for at in &new {
                t.add(at, m("Many", Kind::ProjectPointer, Vec::new()));
            }
        });
        w.outside(&mv(), &tree);
        let all: Vec<String> = new.iter().map(|at| path(at)).collect();
        let mut got = a.ok("outsideChange", json!({})).await;
        assert_eq!(got["more"], json!(more), "{count}");
        let first = listed(&got);
        let of_user = first.iter().filter(|path| path.starts_with("user/"));
        assert_eq!(of_user.count(), users.min(1_000), "{count}: the user's");
        let mut seen = Vec::new();
        loop {
            let part = listed(&got);
            assert_eq!(part.len(), (count - seen.len()).min(1_000), "{count}");
            seen.extend(part);
            assert_eq!(got["more"], json!(count - seen.len()), "{count}");
            if seen.len() == count {
                break;
            }
            got = a.ok("outsideChange", json!({ "after": seen.last() })).await;
        }
        assert!(seen == all, "{count}: each once, in order");
        for k in [0, users - 1, users, 499, count - 1] {
            let after = &all[k];
            let got = a.ok("outsideChange", json!({ "after": after })).await;
            let left = &all[k + 1..];
            let want = &left[..left.len().min(1_000)];
            assert!(listed(&got) == want, "{count}: after {after}");
            let more = left.len() - want.len();
            assert_eq!(got["more"], json!(more), "{count}: after {after}");
        }
        let last = a
            .ok("outsideFile", shown(&w, all.last().expect("a file")))
            .await;
        assert_eq!(last["entries"][0]["op"], "add");
    }
    w.stop().await;
}

fn titled(title: &str) -> NodeFile {
    NodeFile {
        title: title.to_owned(),
        ..m("Row", Kind::ProjectConvention, Vec::new())
    }
}

/// T-M4-66, 137: a title goes out only when it could be shown anywhere, and never one from the older version in its place.
#[tokio::test(flavor = "multi_thread")]
async fn t66_which_titles() {
    let value = secret();
    if !alone("g_outside::t66_which_titles", &[("GITHUB_TOKEN", &value)]) {
        return;
    }
    let keys = Keys::default();
    let held = crate::support::canary_key();
    let rows = 10;
    let old = mv().with(|t| {
        for k in 0..rows {
            t.add(
                &format!("PA/nodes/{}", nth('r', k)),
                titled(&format!("Old {k}")),
            );
        }
        t.join(
            "PA/root",
            (0..rows)
                .flat_map(|k| opens([nth('r', k).as_str()]))
                .collect(),
        );
    });
    let lab = trusted("titles", &old);
    let entry = svapna_daemon_lib::gemini_entry(&lab.home).expect("entry");
    svapna_daemon_lib::provider::KeyStore::set(&keys.inner, &entry, &Secret::new(held.clone()))
        .expect("a key");
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let w = W::on(lab, &opts).await;
    let marker = format!("-----BEGIN {} KEY-----", "PRIVATE");
    let good = "\u{1f600}".repeat(80);
    let titles = [
        good.clone(),
        "x".repeat(81),
        "a\nb".to_owned(),
        "a\u{202e}b".to_owned(),
        format!("has {value} in it"),
        format!("has {held} in it"),
        marker,
        "plain".to_owned(),
    ];
    let new = old.with(|t| {
        for (k, title) in titles.iter().enumerate() {
            t.add(&format!("PA/nodes/{}", nth('r', k)), titled(title));
        }
        t.raw(&format!("PA/nodes/{}", nth('r', 8)), "not a memory\n");
        t.raw("PA/nodes/x1x2x3x4", "not a memory\n");
        t.add("PA/nodes/y1y2y3y4", titled(&value));
    });
    w.outside(&old, &new);
    let mut a = w.client().await;
    let before = keys.count();
    let got = a.ok("outsideChange", json!({})).await;
    assert_eq!(keys.count(), before + 1, "the key store is read once");
    let title = |id: &str| {
        let files = got["files"].as_array().expect("files");
        let file = files.iter().find(|file| file["id"] == id);
        file.unwrap_or_else(|| panic!("{id} isn't listed"))
            .get("title")
            .cloned()
    };
    assert_eq!(title(&nth('r', 0)), Some(json!(good)));
    for k in 1..=6 {
        assert_eq!(title(&nth('r', k)), None, "row {k}");
    }
    assert_eq!(title(&nth('r', 7)), Some(json!("plain")));
    assert_eq!(
        title(&nth('r', 8)),
        Some(json!("Old 8")),
        "the last good one"
    );
    assert_eq!(title("x1x2x3x4"), None);
    assert_eq!(title("y1y2y3y4"), None);
    for hidden in [&value, &held] {
        assert!(!got.to_string().contains(hidden.as_str()));
    }
    w.stop().await;
}

/// T-M4-67, 134: with no list of secrets there are no titles; the key store is read for this method alone.
#[tokio::test(flavor = "multi_thread")]
async fn t67_t134_no_list_no_titles() {
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let w = W::on(trusted("no-list", &mv()), &opts).await;
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    w.outside(&mv(), &new);
    let mut a = w.client().await;
    let start = keys.count();
    let a4_id = with_id(project(PA), A4);
    for (method, params) in [
        ("getStatus", json!({})),
        ("scopes", json!({})),
        ("graph", project(PA)),
        ("node", a4_id.clone()),
        ("history", a4_id),
        ("deleted", project(PA)),
        ("outsideFile", shown(&w, &a4())),
    ] {
        a.ok(method, params).await;
        assert_eq!(keys.count(), start, "{method} read the key store");
    }
    let titles = |got: &Value| {
        let files = got["files"].as_array().expect("files");
        files
            .iter()
            .filter(|file| file.get("title").is_some())
            .count()
    };
    keys.break_it(true);
    let got = a.ok("outsideChange", json!({})).await;
    assert_eq!(
        (got["files"].as_array().map(Vec::len), titles(&got)),
        (Some(1), 0)
    );
    a.ok("outsideFile", shown(&w, &a4())).await;
    keys.break_it(false);
    let got = a.ok("outsideChange", json!({})).await;
    assert_eq!(titles(&got), 1, "back with no restart");
    assert_eq!(keys.count(), start + 2, "once a call");
    w.stop().await;
}

/// A commit over one of the caps, or just under it.
pub fn capped_commit(lab: &Lab, label: &str) -> CommitId {
    let blob = lab.object("blob", b"x\n");
    let under = |names: &[String]| {
        let list: Vec<_> = names
            .iter()
            .map(|n| ("100644", n.as_bytes(), blob))
            .collect();
        let nodes = lab.raw_tree(&[("40000", b"nodes", lab.raw_tree(&list))]);
        let top = lab.raw_tree(&[("40000", b"user", nodes)]);
        lab.raw_commit(top, &[lab.mem.commit], b"many\n")
    };
    let names = |count: usize, long: usize| -> Vec<String> {
        (0..count)
            .map(|k| format!("f{k:06}{}", "n".repeat(long)))
            .collect()
    };
    match label {
        "entries-100000" => under(&names(99_998, 0)),
        "entries-100001" => under(&names(99_999, 0)),
        "tree" => under(&names(42_000, 170)),
        "total" => {
            let names = names(9_900, 760);
            let list: Vec<_> = names
                .iter()
                .map(|n| ("100644", n.as_bytes(), blob))
                .collect();
            let nodes = lab.raw_tree(&[("40000", b"nodes", lab.raw_tree(&list))]);
            let ids: Vec<String> = (0..9)
                .map(|k| format!("{k:08x}-1b7d-4e8a-9c0f-5d6e7f8a9b0c"))
                .collect();
            let projects: Vec<_> = ids
                .iter()
                .map(|id| ("40000", id.as_bytes(), nodes))
                .collect();
            let top = lab.raw_tree(&[("40000", b"projects", lab.raw_tree(&projects))]);
            lab.raw_commit(top, &[lab.mem.commit], b"big folders\n")
        }
        "gibibyte" => {
            let big = lab.dir.join("big.bin");
            let file = std::fs::File::create(&big).expect("create");
            file.set_len(1 << 30).expect("1 GiB");
            drop(file);
            let id = lab.hg(&[
                "hash-object",
                "-w",
                "--no-filters",
                &big.display().to_string(),
            ]);
            std::fs::remove_file(&big).expect("remove");
            let id = svapna_memory::Hash::parse(id.trim()).expect("an id");
            let tree = lab.raw_tree(&[("100644", b"big.bin", id)]);
            lab.raw_commit(tree, &[lab.mem.commit], b"big\n")
        }
        other => panic!("no such row: {other}"),
    }
}

/// T-M4-68: past a cap the answer names it, and the change can still be undone.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "heavy: trees of 100,000 entries and a file of 1 GiB; run before the PR"]
async fn t68_caps() {
    for (label, capped) in [
        ("entries-100000", None),
        ("entries-100001", Some("entries")),
        ("total", Some("total")),
        ("gibibyte", None),
        ("tree", Some("tree")),
    ] {
        let lab = trusted(label, &mv());
        let commit = capped_commit(&lab, label);
        lab.set_live(commit);
        let (w, spy) = spied(lab).await;
        let mut a = w.client().await;
        assert_eq!(
            a.ok("getStatus", json!({})).await["state"],
            "held",
            "{label}"
        );
        let id = a.send("memory.outsideChange", json!({})).await;
        let got = a.answer(id).await;
        let result = &got.line["result"];
        assert!(result.is_object(), "{label}: {}", got.line);
        assert_eq!(
            result.get("capped").and_then(Value::as_str),
            capped,
            "{label}"
        );
        assert!(got.bytes < 4 << 20, "{label}: {} bytes", got.bytes);
        if label == "gibibyte" {
            assert_eq!(
                result["unexpected"],
                json!([{ "path": "big.bin", "cut": false }])
            );
            assert!(!spy.read_content(w.lab().id_at(commit, "big.bin")));
        }
        let (repo, last) = (w.repo(), w.repo().status().last);
        repo.revert(LiveRef::At(commit), last).expect("undo");
        assert_eq!(a.ok("getStatus", json!({})).await["state"], "ok", "{label}");
        w.stop().await;
    }
}

/// T-M4-69: with nothing accepted every file is new, and with no readable `live` there is nothing to list.
#[tokio::test(flavor = "multi_thread")]
async fn t69_no_last_or_no_live() {
    let w = W::on(unrecorded("no-last", &mv()), &Opts::default()).await;
    let mut a = w.client().await;
    let got = a.ok("outsideChange", json!({})).await;
    assert!(got.get("last").is_none(), "{got}");
    let files = got["files"].as_array().expect("files");
    assert_eq!(files.len(), mv().0.len());
    assert!(files.iter().all(|file| file["change"] == "added"));
    let file = json!({ "live": at(w.live()), "path": a4() });
    let opened = a.ok("outsideFile", file).await;
    assert!(
        opened["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .all(|e| e["op"] == "add")
    );
    w.stop().await;

    let missing = "ab".repeat(32);
    for (label, text, kind) in [
        ("live-gone", None, "absent"),
        (
            "live-ref",
            Some("ref: refs/heads/NODE-TEXT\n".to_owned()),
            "foreign",
        ),
        ("live-missing", Some(format!("{missing}\n")), "foreign"),
    ] {
        let w = W::mv(label).await;
        let mut a = w.client().await;
        match &text {
            Some(text) => put(&w.lab().live_file(), text),
            None => std::fs::remove_file(w.lab().live_file()).expect("remove"),
        }
        let got = a.ok("outsideChange", json!({})).await;
        let want = json!({
            "last": w.head().to_string(), "live": { "kind": kind }, "files": [], "more": 0,
            "unexpected": [], "unexpectedMore": 0,
        });
        assert_eq!(got, want, "{label}");
        let file = json!({ "live": { "kind": kind }, "last": w.head().to_string(), "path": a4() });
        let refused = a.no("outsideFile", file).await;
        assert_eq!(
            refused,
            json!({ "reason": "outsideUnreadable", "what": "live" }),
            "{label}"
        );
        w.stop().await;
    }
}

/// T-M4-70: a commit too slow to read is `notReady` at 20 seconds, and can still be undone.
#[tokio::test(flavor = "multi_thread")]
async fn t70_too_slow() {
    let (w, spy) = spied(trusted("too-slow", &mv())).await;
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    let live = w.outside(&mv(), &new);
    let mut a = w.client().await;
    a.ok("getStatus", json!({})).await;
    let tree = w.lab().hg(&["rev-parse", &format!("{live}^{{tree}}")]);
    let held = spy.hold(svapna_memory::Hash::parse(tree.trim()).expect("an id"));
    let begun = Instant::now();
    let id = a.send("memory.outsideChange", json!({})).await;
    held.wait();
    let got = a.answer(id).await;
    assert_eq!(refusal(&got.line), json!({ "reason": "notReady" }));
    let took = got.at - begun;
    assert!(took >= Duration::from_millis(19_980), "{took:?}");
    assert!(took < Duration::from_secs(26), "{took:?}");
    w.repo()
        .revert(LiveRef::At(live), Some(w.head()))
        .expect("undo");
    assert_eq!(a.state("ok").await["commit"], json!(w.live()));
    held.release();
    w.stop().await;
}

/// T-M4-71: the two trees are compared by svapna: no diff program, no filter and no process but the reader.
#[tokio::test(flavor = "multi_thread")]
async fn t71_no_git_diff() {
    let (w, spy) = spied(trusted("no-diff", &mv())).await;
    let new = mv().with(|t| {
        t.edit(&format!("PA/nodes/{A4}"), |n| {
            "NODE-TEXT new\n".clone_into(&mut n.body);
        });
    });
    let mut changes = between(&mv(), &new);
    changes.push(put_raw(
        ".gitattributes",
        b"* diff=mark textconv=mark filter=mark\n",
    ));
    let live = outside_with(w.lab(), w.head(), changes);
    let mut a = w.client().await;
    a.ok("getStatus", json!({})).await;
    spy.forget();
    let change = a.ok("outsideChange", json!({})).await;
    assert_eq!(change["unexpected"][0]["path"], ".gitattributes");
    let file = a.ok("outsideFile", shown(&w, &a4())).await;
    assert_eq!(
        file["entries"],
        json!(expected(&mv(), &new, &format!("PA/nodes/{A4}")))
    );
    assert!(
        spy.started().iter().all(|call| call.sub == "cat-file"),
        "{:?}",
        spy.subs()
    );
    assert!(!spy.read_content(w.lab().id_at(live, ".gitattributes")));
    w.stop().await;
}

/// What A3's own diff makes of a file's two versions.
fn expected(old: &Files, new: &Files, of: &str) -> Vec<Value> {
    let text = |tree: &Files| {
        let bytes = tree.0.get(&crate::build::full(of));
        bytes.map_or_else(String::new, |bytes| {
            String::from_utf8(bytes.clone()).expect("text")
        })
    };
    diff_values(&text(old), &text(new))
}

fn diff_values(old: &str, new: &str) -> Vec<Value> {
    let all = diff_entries(old, new);
    all.iter()
        .map(|e| serde_json::to_value(e).expect("json"))
        .collect()
}

/// In each run of changed lines the removed ones stand first.
fn assert_removed_first(what: &str, entries: &[Value]) {
    for run in entries.split(|e| e["op"] == "same" || e["op"] == "skip") {
        assert!(run.is_sorted_by_key(|e| e["op"] == "add"), "{what}");
    }
}

/// T-M4-72: one file's lines, added, removed and changed.
#[tokio::test(flavor = "multi_thread")]
async fn t72_one_file() {
    let body: Vec<String> = (0..100).map(|k| format!("line {k}")).collect();
    let text = |lines: &[String]| format!("{}\n", lines.join("\n"));
    let at = format!("PA/nodes/{A2}");
    let old = mv().with(|t| t.edit(&at, |n| n.body = text(&body)));
    let mut far = body.clone();
    far[10] = "changed ten".to_owned();
    far[80] = "changed eighty".to_owned();
    let new = old.with(|t| {
        t.edit(&at, |n| n.body = text(&far));
        t.gone(&format!("PA/nodes/{A4}"));
        t.add(
            "PB/nodes/x1x2x3x4",
            m("Added", Kind::ProjectPointer, Vec::new()),
        );
    });
    let w = W::holding("one-file", &old).await;
    w.outside(&old, &new);
    let mut a = w.client().await;
    let mut open = async |of: &str| {
        let got = a.ok("outsideFile", shown(&w, &path(of))).await;
        for flag in ["cut", "binary", "lineEndingsOnly"] {
            assert_eq!(got[flag], json!(false), "{of}: {flag}");
        }
        assert_eq!(got["entries"], json!(expected(&old, &new, of)), "{of}");
        got["entries"].as_array().expect("entries").clone()
    };
    let ops = |entries: &[Value]| -> Vec<String> {
        entries
            .iter()
            .map(|e| e["op"].as_str().expect("an op").to_owned())
            .collect()
    };
    let added = open("PB/nodes/x1x2x3x4").await;
    assert!(ops(&added).iter().all(|op| op == "add"));
    let removed = open(&format!("PA/nodes/{A4}")).await;
    assert!(ops(&removed).iter().all(|op| op == "del"));
    let changed = open(&at).await;
    assert_removed_first("changed", &changed);
    let kinds = ops(&changed);
    let one = ["same", "same", "same", "del", "add", "same", "same", "same"];
    let first = kinds.iter().position(|op| op == "same").expect("a line");
    assert_eq!(kinds[first..first + 8], one);
    assert_eq!(kinds[first + 8], "skip");
    assert_eq!(changed[first + 8]["count"], 80 - 14 - 3);
    assert_eq!(kinds[first + 9..first + 17], one);
    w.stop().await;
}

/// Follows `skip` to the end of a file's change; gives the calls.
async fn walk(a: &mut C, w: &W, of: &str) -> Vec<Vec<Value>> {
    let mut calls: Vec<Vec<Value>> = Vec::new();
    loop {
        let mut params = shown(w, &path(of));
        let skip: usize = calls.iter().map(Vec::len).sum();
        if skip > 0 {
            params["skip"] = json!(skip);
        }
        let got = a.ok("outsideFile", params).await;
        let entries = got["entries"].as_array().expect("entries").clone();
        assert!(!entries.is_empty(), "{of}: an empty call at {skip}");
        assert!(entries.len() <= 400, "{of}: {} entries", entries.len());
        let bytes: usize = entries
            .iter()
            .filter_map(|e| e["text"].as_str().map(str::len))
            .sum();
        assert!(bytes <= 32_768 || entries.len() == 1, "{of}: {bytes} bytes");
        calls.push(entries);
        if got["cut"] == json!(false) {
            return calls;
        }
    }
}

/// T-M4-72, 73: the removed lines of a run come first on every page, also where A3's view would be cut and where a run lies across calls.
#[tokio::test(flavor = "multi_thread")]
async fn t72_t73_removed_first_across_calls() {
    let lines = |word: &str, count: usize, pad: usize| -> String {
        let pad = "x".repeat(pad);
        (0..count).map(|k| format!("{word}{k}{pad}\n")).collect()
    };
    let rows = [
        ("201", 200, lines("n", 201, 0), 2),
        ("a run over three calls", 300, lines("n", 600, 0), 3),
        ("by its bytes", 30, lines("n", 30, 2_000), 2),
        (
            "one long line",
            1,
            format!("{}\n", "n".repeat(40 * 1024)),
            2,
        ),
    ];
    let at = |k: usize| format!("PB/nodes/{}", nth('b', k));
    let whole = |body: &str| format!("start\n{body}end\n");
    let old = mv().with(|t| {
        let ids: Vec<String> = (0..rows.len()).map(|k| nth('b', k)).collect();
        t.join("PB/root", opens(ids.iter().map(String::as_str)));
        for (k, (_, count, _, _)) in rows.iter().enumerate() {
            let body = lines("o", *count, 0);
            let node = m(&format!("Row {k}"), Kind::ProjectConvention, Vec::new());
            t.add(&at(k), NodeFile { body, ..node });
        }
    });
    let new = old.with(|t| {
        for (k, (_, _, text, _)) in rows.iter().enumerate() {
            t.raw(&at(k), whole(text));
        }
    });
    let w = W::holding("removed-first", &old).await;
    w.outside(&old, &new);
    let mut a = w.client().await;
    for (k, (label, _, _, least)) in rows.iter().enumerate() {
        let calls = walk(&mut a, &w, &at(k)).await;
        assert!(calls.len() >= *least, "{label}: {} calls", calls.len());
        let joined = calls.concat();
        assert_removed_first(label, &joined);
        assert_eq!(joined, expected(&old, &new, &at(k)), "{label}");
        let first = joined
            .iter()
            .find(|e| e["op"] != "same" && e["op"] != "skip");
        assert_eq!(first.expect("a change")["op"], "del", "{label}");
    }
    w.stop().await;
}

/// T-M4-73: a long change comes in whole lines, at most 400 or 32 KiB a call, and following it gives each line once.
#[tokio::test(flavor = "multi_thread")]
async fn t73_every_line() {
    let lines = |count: usize, bytes: usize| -> String {
        (0..count)
            .map(|k| format!("{k:06}{}\n", "x".repeat(bytes - 6)))
            .collect()
    };
    let four = "\u{1f600}";
    let over = format!(
        "{}{}\n{four}\n",
        lines(3, 8_192),
        "y".repeat(32_768 - 3 * 8_192 - 2)
    );
    let rows: Vec<(&str, String, Vec<usize>)> = vec![
        ("400", lines(400, 10), vec![400]),
        ("401", lines(401, 10), vec![400, 1]),
        ("1500", lines(1_500, 10), vec![400, 400, 400, 300]),
        ("whole", lines(4, 8_192), vec![4]),
        ("one more", format!("{}z\n", lines(4, 8_192)), vec![4, 1]),
        ("four bytes", over, vec![4, 1]),
        (
            "a long line",
            format!("{}{}\nend\n", lines(10, 1_024), "l".repeat(27_000)),
            vec![10, 2],
        ),
        (
            "40 KB",
            format!("a\n{}\nb\n", "l".repeat(40_000)),
            vec![1, 1, 1],
        ),
        ("exact", format!("{}\nb\n", "l".repeat(32_768)), vec![1, 1]),
        ("65000", format!("{}\n", "l".repeat(65_000)), vec![1]),
    ];
    let w = W::mv("lines").await;
    let mut a = w.client().await;
    let raw = |k: usize| format!("PB/nodes/{}", nth('b', k));
    let mut random = Rng::new(73);
    let mut texts: Vec<String> = rows.iter().map(|row| row.1.clone()).collect();
    for _ in 0..60 {
        let mut text = String::new();
        while text.len() < 60_000 && random.below(40) != 0 {
            let most = [3, 80, 2_000, 40_000][random.below(4)];
            let length = random.below(most).min(65_000 - text.len());
            text.push_str(&"abc \u{e9}"[..3].repeat(length / 3));
            text.push_str(["\n", "\n", "\u{e9}\n", "\u{1f600}\n"][random.below(4)]);
        }
        text.push_str("end\n");
        texts.push(text);
    }
    let new = mv().with(|t| {
        for (k, text) in texts.iter().enumerate() {
            t.raw(&raw(k), text.as_bytes());
        }
        let long = format!("{}\n", "n".repeat(65_000));
        t.raw(&format!("PA/nodes/{A4}"), long);
    });
    w.outside(&mv(), &new);
    for (k, text) in texts.iter().enumerate() {
        let calls = walk(&mut a, &w, &raw(k)).await;
        if let Some((label, _, sizes)) = rows.get(k) {
            assert_eq!(
                calls.iter().map(Vec::len).collect::<Vec<_>>(),
                *sizes,
                "{label}"
            );
        }
        assert_eq!(calls.concat(), diff_values("", text), "file {k}");
    }
    let of = format!("PA/nodes/{A4}");
    let calls = walk(&mut a, &w, &of).await;
    assert_eq!(calls.concat(), expected(&mv(), &new, &of));
    let alone = calls
        .iter()
        .find(|call| call[0]["text"].as_str().map(str::len) == Some(65_000));
    assert_eq!(alone.map(Vec::len), Some(1), "the long line alone");
    for skip in [1, 7, 4_000_000_000_u32] {
        let mut params = shown(&w, &path(&raw(7)));
        params["skip"] = json!(skip);
        let past = a.ok("outsideFile", params).await;
        if skip == 1 {
            assert_eq!(
                past["entries"][0]["text"].as_str().map(str::len),
                Some(40_000)
            );
        } else {
            assert_eq!(
                (&past["entries"], &past["cut"]),
                (&json!([]), &json!(false))
            );
        }
    }
    w.stop().await;
}

/// T-M4-74: bytes that aren't text, and line endings alone.
#[tokio::test(flavor = "multi_thread")]
async fn t74_binary_and_line_endings() {
    let old = mv();
    let bytes = |of: &str| old.0[&crate::build::full(of)].clone();
    let crlf = |of: &str| {
        String::from_utf8(bytes(of))
            .expect("text")
            .replace('\n', "\r\n")
    };
    let at = |id: &str| format!("PA/nodes/{id}");
    let mut nul = bytes(&at(A2));
    nul.push(0);
    let mut cut = bytes(&format!("user/nodes/{U2}"));
    assert_eq!(cut.pop(), Some(b'\n'));
    let new = old.with(|t| {
        t.raw(&at(A1), vec![0xff, 0xfe, b'\n']);
        t.raw(&at(A2), nul);
        t.raw(&at(A3), crlf(&at(A3)));
        t.raw(&at(A4), crlf(&at(A4)).replace("-body", "-BODY"));
        t.raw("PB/nodes/x1x2x3x4", "one\r\ntwo\r\n");
        t.raw(&format!("user/nodes/{U2}"), cut);
    });
    let w = W::holding("binary", &old).await;
    w.outside(&old, &new);
    let mut a = w.client().await;
    let mut open = async |of: &str| a.ok("outsideFile", shown(&w, &path(of))).await;
    let binary = json!({ "entries": [], "cut": false, "binary": true, "lineEndingsOnly": false });
    assert_eq!(open(&at(A1)).await, binary);
    assert_eq!(open(&at(A2)).await, binary);
    let touched = |got: &Value| {
        let entries = got["entries"].as_array().expect("entries");
        entries
            .iter()
            .filter(|e| e["op"] == "add" || e["op"] == "del")
            .count()
    };
    let endings = open(&at(A3)).await;
    assert_eq!(
        (touched(&endings), &endings["lineEndingsOnly"]),
        (0, &json!(true))
    );
    let both = open(&at(A4)).await;
    assert_eq!(
        (touched(&both), &both["lineEndingsOnly"]),
        (2, &json!(false)),
        "{both}"
    );
    let added = open("PB/nodes/x1x2x3x4").await;
    assert_eq!(
        (touched(&added), &added["lineEndingsOnly"]),
        (2, &json!(false))
    );
    let last = open(&format!("user/nodes/{U2}")).await;
    assert!(
        touched(&last) > 0 || last["lineEndingsOnly"] == json!(true),
        "shown as unchanged: {last}"
    );
    w.stop().await;
}

/// T-M4-75: only a file of the list opens, and nothing is read for any other.
#[tokio::test(flavor = "multi_thread")]
async fn t75_only_listed_paths() {
    let (w, spy) = spied(trusted("listed", &mv())).await;
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    let mut changes = between(&mv(), &new);
    changes.push(put_raw("README.md", b"NODE-TEXT readme\n"));
    changes.push(put_raw("user/extra.md", b"NODE-TEXT extra\n"));
    let live = outside_with(w.lab(), w.head(), changes);
    let mut a = w.client().await;
    a.ok("outsideChange", json!({})).await;
    spy.forget();
    let unlisted = path(&format!("PA/nodes/{A2}"));
    let upper = a4().to_uppercase();
    for path in [
        "README.md",
        "user/extra.md",
        &unlisted,
        "../memory.state.json",
        "user/nodes",
        "HEAD",
        &upper,
        "",
        "user/nodes/../root.md",
        "C:\\Windows\\win.ini",
        "user\\root.md",
    ] {
        let got = a.no("outsideFile", shown(&w, path)).await;
        assert_eq!(got, json!({ "reason": "unknownPath" }), "{path:?}");
    }
    for (commit, of) in [
        (live, "README.md"),
        (live, "user/extra.md"),
        (live, unlisted.as_str()),
    ] {
        assert!(
            !spy.read_content(w.lab().id_at(commit, of)),
            "{of} was read"
        );
    }
    a.ok("outsideFile", shown(&w, &a4())).await;
    w.stop().await;
}

/// T-M4-76: paths outside the layout, however long or odd.
#[tokio::test(flavor = "multi_thread")]
async fn t76_odd_paths() {
    let long = |last: &str, total: usize| "e".repeat(total - last.len()) + last;
    let longer = long("e", 1_025);
    let whole = long("w", 1_024);
    let split = long("\u{20ac}", 1_026);
    let w = W::mv("odd-paths").await;
    let mut a = w.client().await;
    let blob = w.lab().object("blob", b"x\n");
    let odd: Vec<u8> = [b"bad".as_slice(), &[0xff, 0xfe], b"end"].concat();
    let turned = "a\u{202e}b\nc";
    let folder = w.lab().raw_tree(&[("100644", b"inside", blob)]);
    let tree = w.lab().raw_tree(&[
        ("100644", turned.as_bytes(), blob),
        ("100644", &odd, blob),
        ("100644", longer.as_bytes(), blob),
        ("100644", whole.as_bytes(), blob),
        ("100644", split.as_bytes(), blob),
        ("40000", b"zz", folder),
    ]);
    let live = w.lab().raw_commit(tree, &[w.head()], b"odd\n");
    w.lab().set_live(live);
    let got = a.ok("outsideChange", json!({})).await;
    let sent: BTreeSet<(String, bool)> = got["unexpected"]
        .as_array()
        .expect("unexpected")
        .iter()
        .map(|u| {
            (
                u["path"].as_str().expect("a path").to_owned(),
                u["cut"] == json!(true),
            )
        })
        .collect();
    let want: BTreeSet<(String, bool)> = [
        (whole, false),
        (longer[..1_024].to_owned(), true),
        (split[..1_023].to_owned(), true),
        (turned.to_owned(), false),
        ("bad\u{fffd}\u{fffd}end".to_owned(), false),
        ("zz".to_owned(), false),
    ]
    .into();
    assert_eq!(sent, want);
    assert_eq!(got["unexpectedMore"], 0);
    let good = w.head();
    for (count, more) in [(100, 0), (101, 1)] {
        let changes = (0..count)
            .map(|k| put_raw(&format!("extra-{k:03}"), b"x\n"))
            .collect();
        outside_with(w.lab(), good, changes);
        let got = a.ok("outsideChange", json!({})).await;
        assert_eq!(got["unexpected"].as_array().map(Vec::len), Some(100));
        assert_eq!(got["unexpectedMore"], json!(more));
    }
    w.stop().await;
}

/// T-M4-77: a file that can't be read is listed and refused; a folder that can't be is refused as a whole; undo works for each.
#[tokio::test(flavor = "multi_thread")]
async fn t77_unreadable() {
    for label in ["too-large", "no-folder", "other-folder"] {
        unreadable(label).await;
    }
}

/// T-M4-77: a file whose object is gone from the disk.
#[tokio::test(flavor = "multi_thread")]
async fn t77_a_missing_file() {
    unreadable("missing").await;
}

/// T-M4-77: a file whose object holds other bytes.
#[tokio::test(flavor = "multi_thread")]
async fn t77_a_replaced_file() {
    unreadable("replaced").await;
}

async fn unreadable(label: &str) {
    let new = mv().with(|t| {
        t.edit(&format!("PA/nodes/{A2}"), |n| {
            "fine\n".clone_into(&mut n.body);
        });
        t.edit(&format!("PA/nodes/{A4}"), |n| {
            "TO-BREAK\n".clone_into(&mut n.body);
        });
    });
    let w = W::mv(label).await;
    let mut changes = between(&mv(), &new);
    if label == "too-large" {
        changes.push(put_raw(&a4(), &vec![b'x'; 65_537]));
    }
    let live = outside_with(w.lab(), w.head(), changes);
    let blob = w.lab().id_at(live, &a4());
    let folder = w.lab().id_at(live, &format!("projects/{PA}/nodes"));
    let evil = w.lab().object("blob", b"REPLACED-BYTES\n");
    match label {
        "missing" => std::fs::remove_file(w.lab().loose(blob)).expect("remove"),
        "replaced" => w.lab().put_in_place_of(blob, evil),
        "no-folder" => std::fs::remove_file(w.lab().loose(folder)).expect("remove"),
        "other-folder" => {
            let other = w.lab().raw_tree(&[("100644", b"REPLACED-NAME", evil)]);
            w.lab().put_in_place_of(folder, other);
        }
        _ => {}
    }
    let mut a = w.client().await;
    assert_eq!(
        a.ok("getStatus", json!({})).await["state"],
        "held",
        "{label}"
    );
    if label.ends_with("folder") {
        let got = a.no("outsideChange", json!({})).await;
        assert_eq!(got["reason"], "outsideUnreadable", "{label}: {got}");
        assert_eq!(got["what"], "path", "{label}: {got}");
    } else {
        let got = a.ok("outsideChange", json!({})).await;
        let files = got["files"].as_array().expect("files");
        assert_eq!(files.len(), 2, "{label}");
        assert_eq!(files[0]["title"], "Snapshot flag");
        assert_eq!(files[1]["path"], json!(a4()));
        let refused = a.no("outsideFile", shown(&w, &a4())).await;
        let what = if label == "too-large" {
            "tooLarge"
        } else {
            "path"
        };
        let want = json!({ "reason": "outsideUnreadable", "path": a4(), "what": what });
        assert_eq!(refused, want, "{label}");
        a.ok("outsideFile", shown(&w, &path(&format!("PA/nodes/{A2}"))))
            .await;
    }
    assert_eq!(
        a.ok("getStatus", json!({})).await["state"],
        "held",
        "{label}"
    );
    for got in a.got() {
        assert!(
            !got.line.to_string().contains("REPLACED"),
            "{label}: {}",
            got.line
        );
    }
    w.repo()
        .revert(LiveRef::At(live), Some(w.head()))
        .expect("undo");
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "ok", "{label}");
    w.stop().await;
}

/// T-M4-78: a file opens only for the change the user was shown.
#[tokio::test(flavor = "multi_thread")]
async fn t78_the_change_shown() {
    let keys = Keys::default();
    let lab = trusted("shown", &mv());
    let first = lab.mem.commit;
    let spy = lab.spy();
    let opts = Opts {
        git: Some(spy.located()),
        keys: keys.clone(),
        ..Opts::default()
    };
    let w = W::on(lab, &opts).await;
    let one = mv().with(|t| {
        t.edit(&format!("PA/nodes/{A4}"), |n| {
            "one\n".clone_into(&mut n.body);
        });
    });
    let last = w.write(&mv(), &one, Action::Edit);
    let new = one.with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    let live = w.outside(&one, &new);
    let mut a = w.client().await;
    let status = a.ok("getStatus", json!({})).await;
    let right = json!({ "live": at(live), "last": last.to_string(), "path": a4() });
    a.ok("outsideFile", right.clone()).await;
    let with = |key: &str, value: Value| {
        let mut params = right.clone();
        params[key] = value;
        params
    };
    let mut no_last = right.clone();
    no_last.as_object_mut().expect("params").remove("last");
    spy.forget();
    let reads = keys.count();
    for (what, params) in [
        ("another live", with("live", at(first))),
        ("another last", with("last", json!(first.to_string()))),
        ("no last", no_last),
        ("absent", with("live", json!({ "kind": "absent" }))),
        ("foreign", with("live", json!({ "kind": "foreign" }))),
        ("another live, and no such path", {
            let mut params = with("live", at(first));
            params["path"] = json!("nowhere");
            params
        }),
    ] {
        let got = a.no("outsideFile", params).await;
        assert_eq!(
            got,
            json!({ "reason": "staleChange", "status": status }),
            "{what}"
        );
    }
    let whole = spy
        .asks()
        .into_iter()
        .filter(|ask| ask.id.contains(&live.to_string()));
    assert!(whole.count() <= 6, "nothing but where live is");
    assert!(!spy.read_content(w.lab().id_at(live, &a4())));
    assert_eq!(keys.count(), reads);
    w.lab().set_live(last);
    let got = a.no("outsideFile", right).await;
    assert_eq!(
        (&got["reason"], &got["status"]["state"]),
        (&json!("notHeld"), &json!("ok"))
    );
    w.stop().await;

    let w = W::on(unrecorded("shown-no-last", &mv()), &Opts::default()).await;
    let mut a = w.client().await;
    let live = w.live();
    let got = a
        .no(
            "outsideFile",
            json!({ "live": at(&live), "last": live, "path": a4() }),
        )
        .await;
    assert_eq!(got["reason"], "staleChange", "{got}");
    w.stop().await;
}
