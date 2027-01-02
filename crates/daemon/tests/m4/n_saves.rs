//! Saves in a running daemon: their order, races, answers and statuses (WR1 to WR5, SV2, SV4, SV5, OP7 to OP9). T-M4-19, 25, 29, 30, 37, 44, 83 to 92, 107, 115 to 119, 131 to 135.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_memory::{CodeRef, Kind, NodeFile};
use svapna_protocol::Secret;

use crate::build::{Files, PC, code_ref, nth, opens};
use crate::client::{C, assert_bad, assert_unknown_project, refusal};
use crate::co::Main;
use crate::fake::{Fake, Gate, World, c, file};
use crate::fixtures::*;
use crate::l_actions::*;
use crate::nodes::{PA, id};
use crate::w::{Keys, Moved, Opts, W, alone, look_after, until};

fn a4() -> String {
    format!("PA/nodes/{A4}")
}

fn plain(title: &str) -> NodeFile {
    m(title, Kind::ProjectConvention, Vec::new())
}

/// A code reference that the fake checkout holds.
pub fn there() -> CodeRef {
    CodeRef {
        commit: c(1),
        ..code_ref("src/a.rs")
    }
}

pub fn world() -> World {
    let mut world = World::default();
    world.commit(&c(1), &[("src/a.rs", file("one two"))]);
    world.set("refs/heads/main", &c(1));
    world.head = Some("refs/heads/main".to_owned());
    world
}

/// A daemon whose PA is a real folder that the fake git answers for.
pub async fn with_fake(label: &str, tree: &Files, opts: &Opts) -> (W, Arc<Fake>, Main) {
    let lab = trusted(label, tree);
    let main = Main::new(&format!("{label}-co"));
    record_at(&lab, PA, &[&main.c1], &main.co.dir.display().to_string());
    let w = W::on(lab, opts).await;
    let fake = Fake::new(world());
    w.daemon().memory_checkouts(fake.clone());
    (w, fake, main)
}

/// Holds every read of the fake git.
pub fn hold_all(fake: &Fake) -> Arc<Gate> {
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    fake.script(move |call, cancel| held.hold(call, cancel));
    gate
}

pub fn on(base: &str, mut params: Value) -> Value {
    params["base"] = json!(base);
    params
}

fn body_edit(t: &Files, at: &str, body: &str) -> Value {
    edited(t, at, &|n| body.clone_into(&mut n.body))
}

/// The `n`th of seven writes, each of which works on what the ones before it left.
pub async fn write_no(w: &W, a: &mut C, n: usize) -> (&'static str, Value) {
    let live = w.live();
    let t = tree_at(w, &live);
    let (method, params) = match n {
        0 => ("create", create_params("PA", "root", &plain("Fresh"))),
        1 => ("edit", body_edit(&t, &a4(), "edited\n")),
        2 => {
            let mut params = of("PA", A4);
            params["pinned"] = json!(!t.node(&a4()).pinned);
            ("pin", params)
        }
        3 => {
            let mut links = t.node(&format!("PA/nodes/{A1}")).links;
            links.reverse();
            ("relink", relink_params(&[("PA", A1, links)]))
        }
        4 => ("group", group_params("PA", "root", &[A1, A2])),
        5 => ("delete", delete_params("PA", A4, Value::Null)),
        _ => {
            let back = a.ok("restorePreview", of("PA", A4)).await;
            assert_eq!(back["deleted"], true, "{back}");
            let mut params = of("PA", A4);
            params["from"] = back["from"].clone();
            params["draft"] = back["draft"].clone();
            params["parent"] = json!(A1);
            ("restore", params)
        }
    };
    (method, on(&live, params))
}

/// Another window's write in another project.
async fn elsewhere(w: &W, b: &mut C) {
    let live = w.live();
    let pinned = tree_at(w, &live).node(&format!("PB/nodes/{B1}")).pinned;
    let mut params = of("PB", B1);
    params["pinned"] = json!(!pinned);
    b.ok("pin", on(&live, params)).await;
}

/// T-M4-44, 85, 91: every write is refused on an old base, then answered with the new commit, of which each window hears once.
#[tokio::test(flavor = "multi_thread")]
async fn t44_t85_t91_seven_writes() {
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let w = W::on(trusted("seven", &mv()), &opts).await;
    let (mut a, mut b) = (w.client().await, w.client().await);
    let mut told = 1;
    for n in 0..7 {
        a.status_no(told).await;
        b.status_no(told).await;
        let (method, params) = write_no(&w, &mut a, n).await;
        elsewhere(&w, &mut b).await;
        told += 1;
        let live = w.live();
        for c in [&a, &b] {
            let status = c.status_no(told).await;
            assert_eq!(
                (&status["state"], &status["commit"]),
                (&json!("ok"), &json!(live))
            );
        }
        let (reads, steps) = (keys.count(), w.steps.log().len());
        let got = a.no(method, params).await;
        assert_eq!(
            got,
            json!({ "reason": "staleBase", "commit": live }),
            "{method}"
        );
        assert_eq!((w.live(), keys.count()), (live, reads), "{method}");
        let later = w.steps.log().split_off(steps);
        assert!(
            !later.iter().any(|step| step.starts_with("repo ")),
            "{later:?}"
        );

        let (method, params) = write_no(&w, &mut a, n).await;
        let got = a.ok(method, params).await;
        let live = w.live();
        assert_eq!(got["commit"], json!(live), "{method}");
        let keys_of: Vec<_> = got
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect();
        let want: &[&str] = match method {
            "create" | "group" | "restore" => &["commit", "id"],
            "delete" => &["commit", "ids"],
            _ => &["commit"],
        };
        assert_eq!(keys_of, want, "{method}");
        assert_eq!(
            keys.count(),
            reads + 1,
            "{method}: the key store is read once"
        );
        told += 1;
        for c in [&a, &b] {
            assert_eq!(c.status_no(told).await["commit"], json!(live), "{method}");
        }
        let graph = b.ok("graph", project(PA)).await;
        assert_eq!(graph["commit"], json!(live), "{method}");
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!((a.statuses().len(), b.statuses().len()), (told, told));
    w.stop().await;
}

/// Sends one change and holds its answer: nobody hears of the change until the answer has gone.
async fn answer_first(w: &W, a: &mut C, b: &C, method: &str, params: Value) {
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (of_a, of_b) = (a.statuses().len(), b.statuses().len());
    let step = format!("ended memory.{method} ok");
    w.steps.hold(&step);
    let id = a.send(&format!("memory.{method}"), params).await;
    w.steps.held(&step, 1).await;
    let c = w.client().await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(a.has(id).is_none(), "{method}");
    assert_eq!(
        (a.statuses().len(), b.statuses().len()),
        (of_a, of_b),
        "{method}"
    );
    assert_eq!(c.statuses(), Vec::<Value>::new(), "{method}: a new window");
    w.steps.release_all();
    let answer = a.answer(id).await.line;
    assert!(answer.get("result").is_some(), "{method}: {answer}");
    let status = a.status_no(of_a + 1).await;
    assert_eq!(status["state"], "ok", "{method}");
    assert_eq!(status["commit"], json!(w.live()), "{method}");
    assert_eq!(b.status_no(of_b + 1).await, status, "{method}");
    assert_eq!(c.status_no(1).await, status, "{method}");
    let got = a.got();
    let answered = got.iter().position(|got| got.line["id"] == id);
    let heard = got
        .iter()
        .rposition(|got| got.line["method"] == "memory.status");
    assert!(answered < heard, "{method}: the status came first");
}

/// T-M4-25: a change's answer goes before every status it makes, on every connection.
#[tokio::test(flavor = "multi_thread")]
async fn t25_the_answer_first() {
    let w = W::mv("first").await;
    let (mut a, b) = (w.client().await, w.client().await);
    b.status_no(1).await;
    a.status_no(1).await;
    for n in 0..7 {
        let (method, params) = write_no(&w, &mut a, n).await;
        answer_first(&w, &mut a, &b, method, params).await;
    }
    for method in ["acknowledge", "revert"] {
        let last = w.live();
        let tree = tree_at(&w, &last);
        let new = tree.with(|t| t.edit(&format!("PB/nodes/{B1}"), |n| n.pinned = !n.pinned));
        let live = w.outside(&tree, &new);
        a.ok("getStatus", json!({})).await;
        a.state("held").await;
        b.state("held").await;
        let shown = json!({ "live": { "kind": "at", "commit": live.to_string() }, "last": last });
        answer_first(&w, &mut a, &b, method, shown).await;
    }
    w.stop().await;

    let w = W::on(unrecorded("first-fresh", &mv()), &Opts::default()).await;
    let (mut a, b) = (w.client().await, w.client().await);
    a.state("held").await;
    b.state("held").await;
    answer_first(
        &w,
        &mut a,
        &b,
        "startFresh",
        json!({ "seen": { "state": "held" } }),
    )
    .await;
    w.stop().await;

    let opts = Opts {
        git: None,
        ..Opts::default()
    };
    let w = W::on(trusted("first-recheck", &mv()), &opts).await;
    let (mut a, b) = (w.client().await, w.client().await);
    a.state("unavailable").await;
    b.state("unavailable").await;
    answer_first(&w, &mut a, &b, "recheck", json!({})).await;
    w.stop().await;
}

/// T-M4-83: with everything wrong at once, each refusal comes at its own step and nothing later is begun.
#[tokio::test(flavor = "multi_thread")]
async fn t83_the_order() {
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let (w, fake, _main) = with_fake("order", &mv(), &opts).await;
    let first = w.live();
    let mut a = w.client().await;
    elsewhere(&w, &mut a).await;
    let good = w.head();
    let tree = tree_at(&w, &w.live());
    w.outside(&tree, &tree.with(|t| t.edit(&a4(), |n| n.pinned = true)));
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    keys.break_it(true);
    let reads = keys.count();
    let mut node = plain(&"t".repeat(81));
    node.body = "+++\nx\n".to_owned();
    node.code_refs = vec![CodeRef {
        commit: c(9),
        ..there()
    }];
    let mut params = create_params(PZ, UNKNOWN, &node);
    params["base"] = json!(first[1..]);
    assert_bad("malformed", &a.call("memory.create", params.clone()).await);
    params["base"] = json!(first);
    assert_unknown_project(
        "the project",
        &a.call("memory.create", params.clone()).await,
    );
    params["scope"] = project(PA)["scope"].clone();
    let got = a.no("create", params.clone()).await;
    assert_eq!(
        (&got["reason"], &got["status"]["state"]),
        (&json!("held"), &json!("held"))
    );
    w.lab().set_live(good);
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "ok");
    let got = a.no("create", params.clone()).await;
    assert_eq!(
        got,
        json!({ "reason": "staleBase", "commit": good.to_string() })
    );
    params["base"] = json!(good.to_string());
    let got = a.no("create", params.clone()).await;
    assert_eq!(got, json!({ "reason": "badBody" }));
    params["draft"]["body"] = json!("fine");
    let got = a.no("create", params.clone()).await;
    assert_eq!(got, json!({ "reason": "badParent" }));
    params["parent"] = json!("root");
    assert_eq!(keys.count(), reads, "no key was read yet");
    let got = a.no("create", params.clone()).await;
    assert_eq!(got, json!({ "reason": "secretsUnavailable" }));
    assert_eq!(keys.count(), reads + 1);
    keys.break_it(false);
    assert_eq!(fake.take().len(), 0, "the checkout wasn't touched yet");
    let got = a.no("create", params.clone()).await;
    let problems = got["problems"].as_array().expect("problems");
    let mut codes: Vec<_> = problems
        .iter()
        .map(|p| p["code"].as_str().expect("code"))
        .collect();
    codes.sort_unstable();
    assert_eq!(codes, ["codeRefNotFound", "tooLong"], "{got}");
    assert!(!fake.take().is_empty());
    params["draft"]["title"] = json!("Short");
    params["draft"]["codeRefs"][0]["commit"] = json!(c(1));
    a.ok("create", params).await;
    w.stop().await;
}

/// Both writes stop just before memory's own call, then go on together; gives the winner and the loser.
async fn race(w: &W, keys: &Keys, two: &mut [C; 2], asks: [(&str, Value); 2]) -> (usize, Value) {
    let before = w.steps.count("repo CommitBuilt");
    let base = w.live();
    keys.steps.hold("key");
    let mut ids = Vec::new();
    for (c, (method, params)) in two.iter_mut().zip(asks) {
        ids.push(c.send(&format!("memory.{method}"), on(&base, params)).await);
    }
    keys.steps.held("key", 2).await;
    keys.steps.release_all();
    let answers = [
        two[0].answer(ids[0]).await.line,
        two[1].answer(ids[1]).await.line,
    ];
    let won = usize::from(answers[0].get("result").is_none());
    let live = w.live();
    assert_eq!(answers[won]["result"]["commit"], json!(live), "{answers:?}");
    let lost = refusal(&answers[1 - won]);
    assert_eq!(lost, json!({ "reason": "staleBase", "commit": live }));
    let parent = w.lab().hg(&["rev-parse", &format!("{live}^@")]);
    assert_eq!(parent.trim(), base, "one commit");
    assert_eq!(
        w.steps.count("repo CommitBuilt"),
        before + 1,
        "the loser wrote nothing"
    );
    (won, answers[won]["result"].clone())
}

/// T-M4-84: two windows save at once: one commit, and the other can send its own again.
#[tokio::test(flavor = "multi_thread")]
async fn t84_two_windows() {
    const ROUNDS: usize = 12;
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let tree = mv().with(|t| {
        for k in 0..ROUNDS {
            t.add(
                &format!("PB/nodes/{}", nth('e', k)),
                plain(&format!("Entry {k}")),
            );
        }
        let entries: Vec<_> = (0..ROUNDS).map(|k| nth('e', k)).collect();
        t.join("PB/root", opens(entries.iter().map(String::as_str)));
    });
    let w = W::on(trusted("race", &tree), &opts).await;
    let mut two = [w.client().await, w.client().await];
    let mut wins = [0, 0];
    for round in 0..ROUNDS {
        let now = |w: &W| tree_at(w, &w.live());
        let texts_of = |part: &str| [0, 1].map(|n| format!("round {round} {part} window {n}\n"));
        for (part, at) in [
            ("one", [a4(), a4()]),
            ("two", [a4(), format!("PA/nodes/{A2}")]),
        ] {
            let at = [&*at[0], &*at[1]];
            let texts = texts_of(part);
            let of_two = |at: [&str; 2]| {
                let t = now(&w);
                [0, 1].map(|n| ("edit", body_edit(&t, at[n], &texts[n])))
            };
            let old = now(&w);
            let asks = of_two(at);
            let (won, _) = race(&w, &keys, &mut two, asks.clone()).await;
            wins[won] += 1;
            let t = now(&w);
            assert_eq!(t.node(at[won]).body, texts[won]);
            if at[0] != at[1] {
                assert_eq!(t.node(at[1 - won]), old.node(at[1 - won]));
            }
            let (method, params) = asks[1 - won].clone();
            two[1 - won].ok(method, on(&w.live(), params)).await;
            assert_eq!(now(&w).node(at[1 - won]).body, texts[1 - won]);
        }

        let entry = nth('e', round);
        let at = format!("PB/nodes/{entry}");
        let asks = [
            ("edit", body_edit(&now(&w), &at, "raced\n")),
            ("delete", delete_params("PB", &entry, Value::Null)),
        ];
        let (won, _) = race(&w, &keys, &mut two, asks.clone()).await;
        let (method, params) = asks[1 - won].clone();
        if won == 0 {
            two[1].ok(method, on(&w.live(), params)).await;
        } else {
            let got = two[0].no(method, on(&w.live(), params)).await;
            assert_eq!(got, json!({ "reason": "deletedMemory" }));
        }

        let made = plain(&format!("Made in {round}"));
        let mut group = group_params("PB", "root", &[B1]);
        group["title"] = json!(format!("Group of {round}"));
        let asks = [("create", create_params("PA", A1, &made)), ("group", group)];
        let (won, done) = race(&w, &keys, &mut two, asks).await;
        let id = done["id"].as_str().expect("an id").to_owned();
        let scope = ["PA", "PB"][won];
        // Taken away again, so that every round starts alike.
        let choice = if won == 1 { keep("root") } else { Value::Null };
        two[0]
            .ok("delete", on(&w.live(), delete_params(scope, &id, choice)))
            .await;
    }
    assert_eq!(wins[0] + wins[1], 2 * ROUNDS);
    w.stop().await;
}

/// T-M4-86: memory moves while a save looks its references up; the save writes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t86_memory_moves_meanwhile() {
    for label in ["saved", "outside", "fresh", "unavailable"] {
        let (w, fake, _main) = with_fake(&format!("moves-{label}"), &mv(), &Opts::default()).await;
        let (mut a, mut b) = (w.client().await, w.client().await);
        let gate = hold_all(&fake);
        let params = edited(&mv(), &a4(), &|n| n.code_refs.push(there()));
        let id = a.send("memory.edit", on(&w.live(), params)).await;
        until("the look-up", || gate.held() == 1).await;
        let mut want = json!({});
        match label {
            "saved" => {
                elsewhere(&w, &mut b).await;
                want = json!({ "reason": "staleBase", "commit": w.live() });
            }
            "outside" => {
                w.outside(&mv(), &mv().with(|t| t.edit(&a4(), |n| n.pinned = true)));
            }
            _ => {
                let blob = w.lab().id_at(w.head(), &path(&a4()));
                w.lab().damage(blob, |bytes| bytes.truncate(4));
                let commit = json!(w.head().to_string());
                let mut version = with_id(project(PA), A4);
                version["commit"] = commit;
                let got = b.no("version", version).await;
                assert_eq!(got["reason"], "unavailable", "{got}");
                if label == "fresh" {
                    let seen = json!({ "state": "unavailable", "reasonKind": got["status"]["reason"]["kind"] });
                    b.ok("startFresh", json!({ "seen": seen })).await;
                    want = json!({ "reason": "staleBase", "commit": w.live() });
                }
            }
        }
        let live = w.live();
        assert!(a.has(id).is_none(), "{label}");
        gate.open();
        let got = refusal(&a.answer(id).await.line);
        match label {
            "outside" => assert_eq!(
                (&got["reason"], &got["status"]["state"]),
                (&json!("held"), &json!("held"))
            ),
            "unavailable" => assert_eq!(got["reason"], "unavailable", "{got}"),
            _ => assert_eq!(got, want, "{label}"),
        }
        assert_eq!(w.live(), live, "{label}");
        w.stop().await;
    }
}

/// T-M4-87: a save is the first to meet an outside commit; every window hears once, and the commit stays.
#[tokio::test(flavor = "multi_thread")]
async fn t87_first_seen_at_a_save() {
    let w = W::mv("meets").await;
    let (mut a, b) = (w.client().await, w.client().await);
    a.status_no(1).await;
    b.status_no(1).await;
    let base = w.live();
    let live = w.outside(&mv(), &mv().with(|t| t.edit(&a4(), |n| n.pinned = true)));
    let params = create_params("PA", "root", &plain("Fresh"));
    let got = a.no("create", on(&base, params)).await;
    assert_eq!(got["reason"], "held", "{got}");
    assert_eq!(
        got["status"]["live"],
        json!({ "kind": "at", "commit": live.to_string() })
    );
    assert_eq!(a.status_no(2).await, got["status"]);
    assert_eq!(b.status_no(2).await, got["status"]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!((a.statuses().len(), b.statuses().len()), (2, 2));
    assert_eq!(w.live(), live.to_string());
    w.stop().await;
}

/// The writing methods with params that are right on any memory.
pub fn eleven(
    base: &str,
    reason: Option<&str>,
    state: &str,
    live: &str,
    last: Option<&str>,
) -> Vec<(&'static str, Value)> {
    let node = plain("Fresh");
    let mut pin = of("PA", A4);
    pin["pinned"] = json!(true);
    let mut restore = of("PA", TS);
    restore["from"] = json!(base);
    restore["draft"] = draft_json(&node);
    restore["parent"] = json!("root");
    let mut shown = json!({ "live": { "kind": "at", "commit": live } });
    if let Some(last) = last {
        shown["last"] = json!(last);
    }
    let mut seen = json!({ "state": state });
    if let Some(reason) = reason {
        seen["reasonKind"] = json!(reason);
    }
    let mut writes = vec![
        ("create", create_params("PA", "root", &node)),
        ("edit", body_edit(&mv(), &a4(), "x\n")),
        ("pin", pin),
        ("relink", relink_params(&[("PA", A4, opens([U1]))])),
        ("group", group_params("PA", "root", &[A1])),
        ("delete", delete_params("PA", A4, Value::Null)),
        ("restore", restore),
    ];
    for (_, params) in &mut writes {
        params["base"] = json!(base);
    }
    writes.extend([
        ("acknowledge", shown.clone()),
        ("revert", shown),
        ("startFresh", json!({ "seen": seen })),
        ("recheck", json!({})),
    ]);
    writes
}

/// T-M4-88: what each writing method says in each state but `ok`.
#[tokio::test(flavor = "multi_thread")]
async fn t88_no_write_unless_ok() {
    let all = |reason: &'static str| [reason; 7];
    let opts = Opts::default();
    opts.steps.hold("repo FirstRecorded");
    let w = W::starting(fresh("not-ok-starting"), &opts);
    let mut a = w.client().await;
    let zero = "0".repeat(64);
    for (method, params) in eleven(&zero, None, "starting", &zero, Some(&zero)) {
        assert_eq!(
            a.no(method, params).await,
            json!({ "reason": "notReady" }),
            "{method}"
        );
    }
    w.stop().await;

    for label in ["held", "held0", "guard", "git"] {
        let lab = if label == "held0" {
            unrecorded("not-ok-held0", &mv())
        } else {
            trusted(&format!("not-ok-{label}"), &mv())
        };
        let first = lab.mem.commit;
        if label == "held" {
            outside(
                &lab,
                first,
                &mv(),
                &mv().with(|t| t.edit(&a4(), |n| n.pinned = true)),
            );
        }
        if label == "guard" {
            crate::h::put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n");
        }
        let opts = Opts {
            git: (label != "git").then(crate::h::real_git),
            ..Opts::default()
        };
        let w = W::on(lab, &opts).await;
        let mut a = w.client().await;
        let status = a.ok("getStatus", json!({})).await;
        let state = status["state"].as_str().expect("a state").to_owned();
        let reason = status["reason"]["kind"].as_str().map(str::to_owned);
        let live = w.live();
        let last = first.to_string();
        let last = (label != "held0").then_some(&*last);
        let (seven, rest) = match label {
            "held" => (all("held"), ["", "", "notAllowed", ""]),
            "held0" => (all("held"), ["", "noLast", "", ""]),
            "guard" => (all("unavailable"), ["notHeld", "notHeld", "", ""]),
            _ => (all("unavailable"), ["notHeld", "notHeld", "notAllowed", ""]),
        };
        let want: Vec<_> = seven.into_iter().chain(rest).collect();
        let methods = eleven(&first.to_string(), reason.as_deref(), &state, &live, last);
        for ((method, params), want) in methods.into_iter().zip(want) {
            if want.is_empty() {
                continue;
            }
            let got = a.no(method, params).await;
            assert_eq!(got["reason"], want, "{label} {method}: {got}");
            assert_eq!(got["status"], status, "{label} {method}");
            assert_eq!(w.live(), live, "{label} {method}");
        }
        w.stop().await;
    }
}

/// T-M4-29, 45, 89: a change that meets a tidy waits as long as it takes; reads give up at their limit, and a new window is told at once.
#[tokio::test(flavor = "multi_thread")]
async fn t29_t89_during_a_tidy() {
    const GC: &str = "repo ReaderStopped";
    let clock = Moved::default();
    let opts = Opts {
        clock: Some(clock.clone()),
        ..Opts::default()
    };
    let w = W::on(trusted("tidy-save", &mv()), &opts).await;
    let (mut a, mut b) = (w.client().await, w.client().await);
    elsewhere(&w, &mut a).await;
    w.steps.hold(GC);
    clock.on(&w.steps, Duration::from_mins(10)).await;
    w.steps.held(GC, 1).await;
    let told = a.status_no(2).await;
    let base = w.live();
    let begun = Instant::now();
    let mut waiting = Vec::new();
    let params = create_params("PA", "root", &plain("Fresh"));
    waiting.push(("create", a.send("memory.create", on(&base, params)).await));
    waiting.push(("recheck", a.send("memory.recheck", json!({})).await));
    let restart = json!({ "seen": { "state": "ok" } });
    waiting.push(("startFresh", a.send("memory.startFresh", restart).await));
    let status = b.send("memory.getStatus", json!({})).await;
    let c = w.client().await;
    let first = c.status_no(1).await;
    assert_eq!(
        first, told,
        "a new window hears of memory while changes wait"
    );
    assert!(begun.elapsed() < Duration::from_secs(5), "and at once");
    let got = b.answer(status).await;
    assert_eq!(refusal(&got.line), json!({ "reason": "notReady" }));
    assert!(got.at - begun >= Duration::from_millis(9_980));
    tokio::time::sleep(Duration::from_secs(1)).await;
    for (method, id) in &waiting {
        assert!(a.has(*id).is_none(), "{method}");
    }
    assert_eq!(w.live(), base);
    w.steps.release_all();
    for (method, id) in waiting {
        let got = a.answer(id).await.line;
        if method == "startFresh" {
            assert_eq!(refusal(&got)["reason"], "notAllowed", "{got}");
        } else {
            assert!(got.get("result").is_some(), "{method}: {got}");
        }
    }
    assert_ne!(w.live(), base);
    assert_eq!(c.status_no(2).await["commit"], json!(w.live()));
    b.ok("graph", project(PA)).await;
    w.lab().hg(&["fsck", "--strict"]);
    w.stop().await;
}

/// T-M4-89: an accept and an undo wait for a tidy that began before the outside commit came.
#[tokio::test(flavor = "multi_thread")]
async fn t89_accept_and_undo_during_a_tidy() {
    const GC: &str = "repo ReaderStopped";
    for method in ["acknowledge", "revert"] {
        let clock = Moved::default();
        let opts = Opts {
            clock: Some(clock.clone()),
            ..Opts::default()
        };
        let w = W::on(trusted(&format!("tidy-{method}"), &mv()), &opts).await;
        let mut a = w.client().await;
        elsewhere(&w, &mut a).await;
        let last = w.live();
        let tree = tree_at(&w, &last);
        w.steps.hold(GC);
        clock.on(&w.steps, Duration::from_mins(10)).await;
        w.steps.held(GC, 1).await;
        let live = w.outside(&tree, &tree.with(|t| t.edit(&a4(), |n| n.pinned = true)));
        let shown = json!({ "live": { "kind": "at", "commit": live.to_string() }, "last": last });
        let id = a.send(&format!("memory.{method}"), shown).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(a.has(id).is_none(), "{method}");
        w.steps.release_all();
        let got = a.answer(id).await.line;
        assert_eq!(got["result"]["state"], "ok", "{method}: {got}");
        assert_eq!(
            tree_at(&w, &w.live()).node(&a4()).pinned,
            method == "acknowledge"
        );
        a.ok("graph", project(PA)).await;
        w.stop().await;
    }
}

/// T-M4-90: the same request after a lost answer is refused, and nothing is done twice.
#[tokio::test(flavor = "multi_thread")]
async fn t90_the_answer_was_lost() {
    let w = W::mv("lost-answer").await;
    let mut b = w.client().await;
    for n in [0, 4, 5, 6] {
        let (method, params) = write_no(&w, &mut b, n).await;
        let before = tree_at(&w, &w.live()).0.len();
        let mut a = w.client().await;
        let step = format!("ended memory.{method} ok");
        w.steps.hold(&step);
        a.send(&format!("memory.{method}"), params.clone()).await;
        w.steps.held(&step, 1).await;
        drop(a);
        w.steps.release_all();
        let live = w.live();
        let mut a = w.client().await;
        let got = a.no(method, params).await;
        assert_eq!(
            got,
            json!({ "reason": "staleBase", "commit": live }),
            "{method}"
        );
        let more = usize::from(n < 5);
        assert_eq!(tree_at(&w, &w.live()).0.len(), before + more, "{method}");
    }
    w.stop().await;
}

/// T-M4-92: an action that changes nothing is answered at once, with nothing read for it and nobody told.
#[tokio::test(flavor = "multi_thread")]
async fn t92_nothing_changes() {
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let protected = mv().with(|t| t.edit(&a4(), |n| n.protected = true));
    let (w, fake, _main) = with_fake("nothing", &protected, &opts).await;
    let mut a = w.client().await;
    a.status_no(1).await;
    let old = w.live();
    elsewhere(&w, &mut a).await;
    a.status_no(2).await;
    let base = w.live();
    let t = tree_at(&w, &base);
    let mut typed = edited(&t, &a4(), &|_| {});
    let body = t.node(&a4()).body.replace('\n', "\r\n") + "\r\n\r\n";
    typed["draft"]["body"] = json!(body);
    let mut pin = of("PA", A4);
    pin["pinned"] = json!(false);
    let restore = |id: &str| {
        let mut params = of("PA", id);
        params["from"] = json!(old);
        params["draft"] = draft_json(&t.node(&format!("PA/nodes/{id}")));
        params
    };
    let steps = w.steps.log().len();
    let reads = keys.count();
    let links = |id: &str| t.node(&format!("PA/nodes/{id}")).links;
    keys.break_it(true);
    for (method, params) in [
        ("edit", edited(&t, &a4(), &|_| {})),
        ("edit", typed),
        ("edit", edited(&t, &format!("PA/nodes/{A2}"), &|_| {})),
        ("pin", pin),
        (
            "relink",
            relink_params(&[("PA", A1, links(A1)), ("PA", A2, links(A2))]),
        ),
        ("restore", restore(A4)),
    ] {
        let got = a.ok(method, on(&base, params.clone())).await;
        assert_eq!(got["commit"], json!(base), "{method}");
        let got = a.no(method, on(&old, params)).await;
        assert_eq!(got["reason"], "staleBase", "{method}");
    }
    keys.break_it(false);
    assert_eq!((w.live(), keys.count()), (base.clone(), reads));
    assert_eq!(fake.take().len(), 0);
    let later = w.steps.log().split_off(steps);
    assert!(
        !later
            .iter()
            .any(|step| step.starts_with("repo ") || step == "publishing"),
        "{later:?}"
    );
    assert_eq!(a.statuses().len(), 2);
    a.ok("restore", on(&base, restore(A2))).await;
    assert_ne!(w.live(), base, "it is protected now");
    assert!(
        tree_at(&w, &w.live())
            .node(&format!("PA/nodes/{A2}"))
            .protected
    );
    w.stop().await;
}

/// T-M4-107: what a delete would do, whatever memory's state, with nothing written.
#[tokio::test(flavor = "multi_thread")]
async fn t107_delete_previews() {
    let w = W::holding("previews", &mo()).await;
    let mut a = w.client().await;
    let live = w.live();
    let orphan = |id: &str, title: &str| json!({ "scope": project(PA)["scope"], "id": id, "title": title, "projectPath": folder_of(PA) });
    let root = json!({ "from": { "scope": project(PA)["scope"], "id": "root", "projectPath": folder_of(PA) }, "rel": "open" });
    let first = json!({ "from": orphan(O1, "First"), "rel": "open" });
    let of_h = json!({
        "commit": live, "linkedFrom": [first, root], "linkedFromMore": 0,
        "orphans": [orphan(O1, "First"), orphan(O3, "Third"), orphan(O2, "Second")],
        "orphansMore": 0, "keepUnder": "root",
    });
    assert_eq!(a.ok("deletePreview", of("PA", H)).await, of_h);
    let of_k2 = a.ok("deletePreview", of("PA", K2)).await;
    assert_eq!(of_k2["orphans"], json!([]), "{of_k2}");
    assert_eq!(of_k2["linkedFrom"].as_array().map(Vec::len), Some(2));
    assert!(of_k2.get("keepUnder").is_none(), "{of_k2}");
    for (scope, id, reason) in [
        ("PA", "root", "unknownMemory"),
        ("PA", UNKNOWN, "unknownMemory"),
        ("PB", H, "unknownMemory"),
        ("PA", TS, "deletedMemory"),
    ] {
        let got = a.no("deletePreview", of(scope, id)).await;
        assert_eq!(got, json!({ "reason": reason }), "{id} of {scope}");
    }
    w.outside(
        &mo(),
        &mo().with(|t| t.edit(&format!("PA/nodes/{H}"), |n| n.pinned = true)),
    );
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    assert_eq!(a.ok("deletePreview", of("PA", H)).await, of_h, "while held");
    w.stop().await;

    let w = W::mv("previews-mv").await;
    let mut a = w.client().await;
    let got = a.ok("deletePreview", of("user", U1)).await;
    let from: Vec<_> = got["linkedFrom"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|from| from["from"]["id"].clone())
        .collect();
    assert_eq!(from.len(), 4, "{got}");
    assert_eq!(got["orphans"][0]["id"], U3, "{got}");
    assert!(got["orphans"][0].get("projectPath").is_none(), "{got}");
    w.stop().await;

    for (count, more) in [(200, 0), (201, 1)] {
        let w = W::holding(&format!("previews-{count}"), &deep(count, false)).await;
        let mut a = w.client().await;
        let got = a.ok("deletePreview", of("PA", H)).await;
        assert_eq!(got["orphans"].as_array().map(Vec::len), Some(200));
        assert_eq!(got["orphansMore"], json!(more));
        let short = on(&w.live(), delete_params("PA", H, also(count - 1)));
        let got = a.no("delete", short).await;
        assert_eq!(got, json!({ "reason": "wouldOrphan", "count": count }));
        w.stop().await;
    }
}

/// T-M4-100, 116 to 119: previews of a restore, and restores of an older version and of a deleted memory.
#[tokio::test(flavor = "multi_thread")]
async fn t116_to_t119_restores() {
    let at = format!("PA/nodes/{A2}");
    let tree = mv().with(|t| {
        t.edit(&at, |n| {
            n.author = crate::build::dream();
            n.evidence = vec![crate::build::evidence("PA", "NODE-TEXT e")];
            n.code_refs.clear();
        });
        t.join(&format!("PA/nodes/{A3}"), opens([A2]));
        t.join(&format!("PA/nodes/{A4}"), crate::build::conflicts([A2]));
        t.join(&format!("PA/nodes/{A1}"), opens([A2]));
    });
    let w = W::holding("restores", &tree).await;
    let mut a = w.client().await;
    let first = w.live();
    let v1 = tree.node(&at);
    let t = tree_at(&w, &w.live());
    let edit = edited(&t, &at, &|n| {
        n.title = "Second".to_owned();
        n.pinned = true;
        n.links = opens([A3, U1]);
        n.links.extend(crate::build::conflicts([U2]));
    });
    let second = a.ok("edit", on(&first, edit)).await["commit"].clone();
    let with = |params: Value, key: &str, value: Value| {
        let mut params = params;
        params[key] = value;
        params
    };
    let old = a
        .ok("restorePreview", with(of("PA", A2), "commit", json!(first)))
        .await;
    let mut draft = draft_json(&v1);
    draft["pinned"] = json!(true);
    let want = json!({ "commit": second, "from": first, "draft": draft, "droppedLinks": [], "deleted": false, "parents": [] });
    assert_eq!(old, want, "the pin is today's");
    let newest = a.ok("restorePreview", of("PA", A2)).await;
    assert_eq!(
        (&newest["from"], &newest["draft"]["title"]),
        (&second, &json!("Second"))
    );

    let restore = |from: &Value, draft: &Value, parent: Option<&str>| {
        let mut params = of("PA", A2);
        params["from"] = from.clone();
        params["draft"] = draft.clone();
        if let Some(parent) = parent {
            params["parent"] = json!(parent);
        }
        params
    };
    for parent in ["root", A1, UNKNOWN] {
        let got = a
            .no(
                "restore",
                on(&w.live(), restore(&json!(first), &draft, Some(parent))),
            )
            .await;
        assert_eq!(got, json!({ "reason": "badParent" }), "{parent}");
    }
    let mut other = draft.clone();
    other["kind"] = json!("index");
    let got = a
        .call(
            "memory.restore",
            on(&w.live(), restore(&json!(first), &other, None)),
        )
        .await;
    assert_bad("another kind", &got);
    let mut typed = draft.clone();
    typed["title"] = json!("Typed");
    let before = tree_at(&w, &w.live());
    let done = a
        .ok(
            "restore",
            on(&w.live(), restore(&json!(first), &typed, None)),
        )
        .await;
    assert_eq!(done["id"], A2);
    let after = tree_at(&w, &w.live());
    let mut want = v1.clone();
    want.title = "Typed".to_owned();
    want.pinned = true;
    want.protected = true;
    want.updated = after.node(&at).updated;
    assert_eq!(after.node(&at), want);
    let message = w.lab().hg(&["log", "-1", "--format=%B", &w.live()]);
    let mut said = message_of(&before, &after, "restore");
    said += &format!("Svapna-Restore: {A2}\n");
    assert_eq!(message.trim_end(), said.trim_end());

    // What a deleted memory linked to, and who linked to it, when it was last there.
    let base = w.live();
    let links = opens([A3, A4, U1, U2]);
    a.ok("relink", on(&base, relink_params(&[("PA", A2, links)])))
        .await;
    let last = w.live();
    a.ok("delete", on(&last, delete_params("PA", A2, Value::Null)))
        .await;
    a.ok(
        "delete",
        on(&w.live(), delete_params("PA", A4, Value::Null)),
    )
    .await;
    a.ok(
        "delete",
        on(&w.live(), delete_params("user", U2, Value::Null)),
    )
    .await;
    let live = w.live();
    let back = a.ok("restorePreview", of("PA", A2)).await;
    assert_eq!(
        (&back["from"], &back["deleted"]),
        (&json!(last), &json!(true)),
        "{back}"
    );
    assert_eq!(back["draft"]["links"], links_json(&opens([A3, U1])));
    let dropped = json!([
        { "to": A4, "rel": "open", "title": "CI refuses snapshots" },
        { "to": U2, "rel": "open", "title": "Plain words" },
    ]);
    assert_eq!(back["droppedLinks"], dropped);
    let parents: Vec<_> = back["parents"]
        .as_array()
        .expect("parents")
        .iter()
        .map(|p| p["id"].clone())
        .collect();
    assert_eq!(parents, ["root", A1, A3], "nearest first; {back}");
    assert_eq!(w.live(), live, "a preview writes nothing");
    for (id_, commit, reason) in [
        (UNKNOWN, None, "unknownMemory"),
        ("root", None, "unknownMemory"),
        (A2, Some(live.clone()), "unknownVersion"),
        (A2, Some("0".repeat(64)), "unknownVersion"),
    ] {
        let mut params = of("PA", id_);
        if let Some(commit) = &commit {
            params["commit"] = json!(commit);
        }
        let got = a.no("restorePreview", params.clone()).await;
        assert_eq!(
            got,
            json!({ "reason": reason }),
            "preview of {id_} at {commit:?}"
        );
        params["from"] = json!(commit.unwrap_or_else(|| first.clone()));
        params.as_object_mut().expect("params").remove("commit");
        params["draft"] = back["draft"].clone();
        params["parent"] = json!("root");
        let got = a.no("restore", on(&live, params)).await;
        assert_eq!(got, json!({ "reason": reason }), "restore of {id_}");
    }
    let got = a
        .no(
            "restore",
            on(&live, restore(&back["from"], &back["draft"], None)),
        )
        .await;
    assert_eq!(
        got,
        json!({ "reason": "badParent" }),
        "a deleted one needs a parent"
    );
    let mut same_title = back["draft"].clone();
    same_title["title"] = json!("testing ");
    let got = a
        .no(
            "restore",
            on(&live, restore(&back["from"], &same_title, Some(A3))),
        )
        .await;
    assert_eq!(got["problems"][0]["code"], "duplicateTitle", "{got}");
    assert_eq!(
        got["problems"][0]["ids"].as_array().map(Vec::len),
        Some(2),
        "{got}"
    );
    let again = restore(&back["from"], &back["draft"], Some(A3));
    a.ok("restore", on(&live, again.clone())).await;
    let t = tree_at(&w, &w.live());
    assert!(!t.0.contains_key(&crate::build::full(&format!("PA/tombstones/{A2}"))));
    assert!(t.0.contains_key(&crate::build::full(&format!("PA/tombstones/{A4}"))));
    assert_eq!(
        t.node(&format!("PA/nodes/{A3}")).links.last(),
        opens([A2]).first()
    );
    assert_eq!(
        (
            t.node(&at).author,
            t.node(&at).evidence,
            t.node(&at).created
        ),
        (v1.author, v1.evidence, v1.created)
    );
    let got = a.no("restore", on(&live, again.clone())).await;
    assert_eq!(got["reason"], "staleBase");
    let got = a.no("restore", on(&w.live(), again)).await;
    assert_eq!(got, json!({ "reason": "badParent" }), "it is there now");
    w.stop().await;
}

fn message_of(before: &Files, after: &Files, word: &str) -> String {
    crate::l_actions::message(before, after, word)
}

/// T-M4-95: a deleted memory comes back into a scope whose root an accepted outside change took away.
#[tokio::test(flavor = "multi_thread")]
async fn t95_no_root_any_more() {
    let gone = mv().with(|t| t.bury(&format!("PC/nodes/{C1}")));
    let gone = gone.with(|t| t.root("PC", []));
    let lab = trusted("no-root", &mv());
    let first = lab.mem.commit;
    let next = outside(&lab, first, &mv(), &gone);
    let bare = gone.with(|t| t.gone("PC/root"));
    record(&lab, Some(outside(&lab, next, &gone, &bare)));
    let w = W::on(lab, &Opts::default()).await;
    let mut a = w.client().await;
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "ok");
    let back = a.ok("restorePreview", of("PC", C1)).await;
    assert_eq!(
        (&back["from"], &back["parents"]),
        (&json!(first.to_string()), &json!([])),
        "{back}"
    );
    let mut params = of("PC", C1);
    params["from"] = back["from"].clone();
    params["draft"] = back["draft"].clone();
    for parent in [A1, C1] {
        params["parent"] = json!(parent);
        let got = a.no("restore", on(&w.live(), params.clone())).await;
        assert_eq!(got, json!({ "reason": "badParent" }), "{parent}");
    }
    params["parent"] = json!("root");
    a.ok("restore", on(&w.live(), params)).await;
    let graph = a.ok("graph", project(crate::build::PC)).await;
    assert_eq!(graph["root"], json!([{ "to": C1, "rel": "open" }]));
    w.stop().await;
}

/// T-M4-19: a tidy takes nothing away that a user can go back to.
#[tokio::test(flavor = "multi_thread")]
async fn t19_a_tidy_keeps_history() {
    let clock = Moved::default();
    let opts = Opts {
        clock: Some(clock.clone()),
        ..Opts::default()
    };
    let w = W::on(trusted("keeps", &mv()), &opts).await;
    let mut a = w.client().await;
    for n in 0..3 {
        let params = body_edit(&tree_at(&w, &w.live()), &a4(), &format!("edit {n}\n"));
        a.ok("edit", on(&w.live(), params)).await;
    }
    a.ok(
        "delete",
        on(&w.live(), delete_params("PA", A4, Value::Null)),
    )
    .await;
    let last = w.live();
    let t = tree_at(&w, &last);
    let live = w.outside(
        &t,
        &t.with(|t| t.edit(&format!("PB/nodes/{B1}"), |n| n.pinned = true)),
    );
    let shown = json!({ "live": { "kind": "at", "commit": live.to_string() }, "last": last });
    a.ok("revert", shown).await;
    let history = a.ok("history", with_id(project(PA), A4)).await;
    let mut before = Vec::new();
    for version in history["versions"].as_array().expect("versions") {
        if version["state"] == "present" {
            let mut params = with_id(project(PA), A4);
            params["commit"] = version["commit"].clone();
            before.push((params.clone(), a.ok("version", params).await));
        }
    }
    assert_eq!(before.len(), 4, "{history}");
    let old = std::time::SystemTime::now() - Duration::from_hours(30 * 24);
    let mut aged = 0;
    for entry in walk_files(&w.lab().repo().join("objects")) {
        let mut allowed = std::fs::metadata(&entry).expect("it").permissions();
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "a file of the test's own lab"
        )]
        allowed.set_readonly(false);
        std::fs::set_permissions(&entry, allowed).expect("writable");
        let object = std::fs::File::options()
            .write(true)
            .open(&entry)
            .expect("open");
        object.set_modified(old).expect("its time");
        aged += 1;
    }
    assert!(aged > 20, "{aged}");
    let looked = look_after(&clock, &w.steps, Duration::from_mins(10)).await;
    assert_eq!(looked, "Tidied");
    assert_eq!(a.ok("history", with_id(project(PA), A4)).await, history);
    for (params, version) in before {
        assert_eq!(a.ok("version", params).await, version);
    }
    let refs = w
        .lab()
        .hg(&["for-each-ref", "--format=%(refname) %(objectname)"]);
    assert!(
        refs.contains("refs/svapna/rejected/") && refs.contains(&live.to_string()),
        "{refs}"
    );
    let (method, params) = write_no(&w, &mut a, 6).await;
    a.ok(method, params).await;
    w.stop().await;
}

fn walk_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(walk_files(&path));
        } else {
            found.push(path);
        }
    }
    found
}

/// T-M4-37: 64 KiB of text goes on to memory, and one byte more is refused unread.
#[tokio::test(flavor = "multi_thread")]
async fn t37_request_sizes() {
    const LIMIT: usize = 64 * 1024;
    let w = W::mv("sizes").await;
    let mut a = w.client().await;
    let live = w.live();
    let base = |params: Value| on(&live, params);
    let sum = |draft: &Value| {
        let text = |v: &Value| v.as_str().map_or(0, str::len);
        let whole: usize = ["title", "summary", "openWhen", "body"]
            .iter()
            .map(|key| text(&draft[*key]))
            .sum();
        let links: usize = draft["links"]
            .as_array()
            .expect("links")
            .iter()
            .map(|link| text(&link["to"]))
            .sum();
        let refs = draft["codeRefs"].as_array().expect("refs").iter();
        let refs: usize = refs
            .flat_map(|r| ["path", "symbol", "branch", "commit"].map(|key| text(&r[key])))
            .sum();
        whole + links + refs
    };
    let mut node = plain("Fresh");
    node.links = opens([A1, A2]);
    node.code_refs = vec![crate::build::named_ref("src/a.rs", "f", "main")];
    let draft = draft_json(&node);
    for field in [
        "title", "summary", "openWhen", "body", "path", "symbol", "branch", "commit",
    ] {
        for letter in ["x", "\u{1f600}", "\r\n"] {
            let mut full = draft.clone();
            let place = if full.get(field).is_some() {
                &mut full[field]
            } else {
                &mut full["codeRefs"][0][field]
            };
            *place = json!("");
            let room = LIMIT - sum(&full);
            let text = letter.repeat(room / letter.len()) + &"y".repeat(room % letter.len());
            for (more, fits) in [("", true), ("z", false)] {
                let mut sent = full.clone();
                let place = if sent.get(field).is_some() {
                    &mut sent[field]
                } else {
                    &mut sent["codeRefs"][0][field]
                };
                *place = json!(format!("{text}{more}"));
                assert_eq!(sum(&sent), LIMIT + more.len());
                let mut params = base(create_params("PA", "root", &node));
                params["draft"] = sent;
                let got = a.call("memory.create", params).await;
                let what = format!("{field} of {letter:?}{more}");
                if fits {
                    let reason = refusal(&got)["reason"].clone();
                    assert!(
                        reason == "tooLarge" || reason == "checkFailed",
                        "{what}: {got}"
                    );
                } else {
                    assert_bad(&what, &got);
                }
            }
        }
    }
    let mut group = base(group_params("PA", "root", &[A1]));
    let rest = group["title"].as_str().expect("title").len()
        + group["openWhen"].as_str().expect("when").len();
    group["summary"] = json!("s".repeat(LIMIT - rest));
    assert_eq!(a.no("group", group.clone()).await["reason"], "tooLarge");
    group["summary"] = json!("s".repeat(LIMIT - rest + 1));
    assert_bad("group", &a.call("memory.group", group).await);

    let item = |n: usize| json!({ "scope": project(PA)["scope"], "id": nth('e', n), "links": [] });
    let links = |n: usize| {
        (0..n)
            .map(|k| json!({ "to": nth('e', k), "rel": "open" }))
            .collect::<Value>()
    };
    let mut wide = item(0);
    let relink = |items: Vec<Value>| base(json!({ "changes": items }));
    for (what, items, fits) in [
        ("no items", Vec::new(), false),
        ("one", vec![item(0)], true),
        ("50", (0..50).map(item).collect(), true),
        ("51", (0..51).map(item).collect(), false),
        ("one twice", vec![item(0), item(1), item(0)], false),
        (
            "30 links",
            vec![{
                wide["links"] = links(30);
                wide.clone()
            }],
            true,
        ),
        (
            "31 links",
            vec![{
                wide["links"] = links(31);
                wide.clone()
            }],
            false,
        ),
    ] {
        let got = a.call("memory.relink", relink(items)).await;
        if fits {
            assert_eq!(refusal(&got)["reason"], "unknownMemory", "{what}");
        } else {
            assert_bad(what, &got);
        }
    }
    let roots = mv();
    let roots = relink_params(&[
        ("PA", "root", roots.node("PA/root").links),
        ("PB", "root", roots.node("PB/root").links),
    ]);
    assert_eq!(
        a.ok("relink", base(roots)).await["commit"],
        json!(live),
        "two scopes' roots"
    );
    w.stop().await;
}

/// T-M4-131: what a file can't hold is `tooLarge`; what M2 won't have is its problem, counted once cleaned.
#[tokio::test(flavor = "multi_thread")]
async fn t131_too_large() {
    let w = W::mv("too-large").await;
    let mut a = w.client().await;
    let create = |change: &dyn Fn(&mut Value)| {
        let mut params = create_params("PA", "root", &plain("Fresh"));
        change(&mut params["draft"]);
        params
    };
    let quotes = create(&|draft| draft["title"] = json!("\"".repeat(40_000)));
    let got = a.no("create", on(&w.live(), quotes)).await;
    assert_eq!(got, json!({ "reason": "tooLarge" }));
    for (body, actual) in [
        (format!("{}\n", "b".repeat(3_000)), 3_001),
        (format!("\t{}\n", "b".repeat(2_997)), 3_002),
        ("é".repeat(1_500), 3_001),
    ] {
        let params = create(&|draft| draft["body"] = json!(body));
        let got = a.no("create", on(&w.live(), params)).await;
        let problem = &got["problems"][0];
        assert_eq!(
            (&problem["code"], &problem["field"]),
            (&json!("tooLong"), &json!("body")),
            "{got}"
        );
        assert_eq!(
            (&problem["limit"], &problem["actual"]),
            (&json!(3_000), &json!(actual)),
            "{got}"
        );
    }
    let body = "\u{ad}".to_owned() + &"b".repeat(2_999) + "\r\n\r\n";
    let params = create(&|draft| draft["body"] = json!(body));
    let made = a.ok("create", on(&w.live(), params)).await;
    let made = made["id"].as_str().expect("an id");
    let stored = a.ok("node", with_id(project(PA), made)).await;
    assert_eq!(stored["node"]["body"].as_str().map(str::len), Some(3_000));
    w.stop().await;
}

/// T-M4-127 to 129, 132: what is typed is stored clean by every method, and what M2 refuses is said with its place.
#[tokio::test(flavor = "multi_thread")]
async fn t127_to_t132_typed() {
    let (w, fake, _main) = with_fake("typed", &mv(), &Opts::default()).await;
    let mut a = w.client().await;
    let typed = json!({
        "title": "\u{ad}Ti\ttle", "kind": "projectConvention", "summary": " s\u{ad}\t ", "openWhen": "e\u{301}é",
        "links": [], "codeRefs": [], "pinned": false, "body": "\u{ad}a\tb\r\nc\r\n\r\n",
    });
    let clean = |got: &Value| {
        assert_eq!(got["title"], "Ti tle", "{got}");
        assert_eq!(got["summary"], " s  ", "{got}");
        assert_eq!(got["openWhen"], "e\u{301}é", "{got}");
        assert_eq!(got["body"], "a    b\nc\n", "{got}");
    };
    let mut params = json!({ "scope": project(PA)["scope"], "parent": "root", "draft": typed });
    let made = a.ok("create", on(&w.live(), params.clone())).await["id"].clone();
    let made = made.as_str().expect("an id");
    let first = w.live();
    clean(&a.ok("node", with_id(project(PA), made)).await["node"]);
    let same = json!({ "scope": project(PA)["scope"], "id": made, "draft": typed });
    let got = a.ok("edit", on(&w.live(), same.clone())).await;
    assert_eq!(
        got["commit"],
        json!(first),
        "typed again, it is the same text"
    );
    let mut back = same;
    back["from"] = json!(first);
    let got = a.ok("restore", on(&w.live(), back)).await;
    assert_eq!(got["commit"], json!(first), "restored as typed too");

    params["draft"]["title"] = json!("\u{ad}\u{ad}");
    let got = a.no("create", on(&w.live(), params.clone())).await;
    let problem = &got["problems"][0];
    assert_eq!(
        (&problem["code"], &problem["field"]),
        (&json!("empty"), &json!("title")),
        "{got}"
    );
    for (field, text, point, offset) in [
        ("title", "é\u{ad}ab\u{200b}", 0x200b, 4),
        ("title", "a\u{202e}", 0x202e, 1),
        ("summary", "bell\u{7}", 7, 4),
        ("title", "two\nlines", 10, 3),
        ("body", "\u{ad}\t\u{2028}", 0x2028, 4),
    ] {
        let mut params = params.clone();
        params["draft"]["title"] = json!("Another");
        params["draft"][field] = json!(text);
        let got = a.no("create", on(&w.live(), params)).await;
        let problem = &got["problems"][0];
        let want = json!(["badCharacter", field, point, offset]);
        assert_eq!(
            json!([
                problem["code"],
                problem["field"],
                problem["codePoint"],
                problem["offset"]
            ]),
            want,
            "{got}"
        );
    }
    params["draft"]["title"] = json!("Another");
    assert_eq!(fake.take().len(), 0);
    let good = json!({ "path": "src/a.rs", "symbol": "o\u{ad}ne", "commit": c(1) });
    for (key, text) in [
        ("path", "src/\u{ad}a.rs"),
        ("path", "src/\ta.rs"),
        ("symbol", "o\tne"),
        ("branch", "ma\tin"),
        ("branch", "ma\u{ad}in"),
    ] {
        let mut bad = good.clone();
        bad[key] = json!(text);
        params["draft"]["codeRefs"] = json!([bad]);
        let got = a.no("create", on(&w.live(), params.clone())).await;
        assert_eq!(got["reason"], "checkFailed", "{key} {text:?}: {got}");
        assert_eq!(fake.take().len(), 0, "{key} {text:?}");
    }
    params["draft"]["codeRefs"] = json!([good]);
    let made = a.ok("create", on(&w.live(), params)).await["id"].clone();
    let stored = a
        .ok("node", with_id(project(PA), made.as_str().expect("id")))
        .await;
    assert_eq!(stored["node"]["codeRefs"][0]["symbol"], "one");
    let searched = fake.take();
    let searched: Vec<_> = searched
        .iter()
        .filter(|call| call.form == crate::fake::Form::V2)
        .collect();
    assert_eq!(searched.len(), 1);
    assert_eq!(
        searched[0].searched().0,
        "one",
        "the cleaned symbol is looked for"
    );
    w.stop().await;
}

pub fn set_key(w: &W, keys: &Keys, key: Option<&str>) {
    use svapna_daemon_lib::provider::KeyStore as _;
    let entry = svapna_daemon_lib::gemini_entry(&w.lab().home).expect("entry");
    match key {
        Some(key) => keys
            .inner
            .set(&entry, &Secret::new(key.to_owned()))
            .expect("a key"),
        None => keys.inner.delete(&entry).expect("no key"),
    }
}

/// T-M4-133, 137, 138: a secret in any field is refused by its name, never by its value, and no git is asked about it.
#[tokio::test(flavor = "multi_thread")]
async fn t133_t138_secrets() {
    let value = secret();
    if !alone("n_saves::t133_t138_secrets", &[("GITHUB_TOKEN", &value)]) {
        return;
    }
    let logged = crate::w::Logged::start();
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let (w, fake, _main) = with_fake("secrets", &mv(), &opts).await;
    let key = crate::support::canary_key();
    set_key(&w, &keys, Some(&key));
    let mut a = w.client().await;
    let first = w.live();
    let marker = format!("-----BEGIN {} KEY-----", "PRIVATE");
    let t = tree_at(&w, &first);
    let clean = json!({ "path": "src/a.rs", "commit": c(1) });
    for (name, held) in [
        ("GITHUB_TOKEN", &value),
        ("svapna key", &key),
        ("private key", &marker),
    ] {
        for field in ["title", "summary", "openWhen", "body", "symbol"] {
            let text = format!("x {held} x");
            let mut draft = draft_json(&t.node(&a4()));
            if field == "symbol" {
                draft["codeRefs"] =
                    json!([clean, { "path": "src/a.rs", "symbol": text, "commit": c(1) }]);
            } else {
                draft[field] = json!(text);
            }
            let mut create =
                json!({ "scope": project(PA)["scope"], "parent": "root", "draft": draft });
            if field != "title" {
                create["draft"]["title"] = json!("Fresh");
            }
            let edit = json!({ "scope": project(PA)["scope"], "id": A4, "draft": draft });
            let mut restore = edit.clone();
            restore["from"] = json!(first);
            let mut asks = vec![("create", create), ("edit", edit), ("restore", restore)];
            if ["title", "summary", "openWhen"].contains(&field) {
                let mut group = group_params("PA", "root", &[A1]);
                group[field] = json!(text);
                asks.push(("group", group));
            }
            for (method, params) in asks {
                let got = a.no(method, on(&first, params)).await;
                let what = format!("{method}, {name} in {field}: {got}");
                assert_eq!(got["reason"], "checkFailed", "{what}");
                let problems = got["problems"].as_array().expect("problems");
                let secret: Vec<_> = problems.iter().filter(|p| p["code"] == "secret").collect();
                assert_eq!(secret.len(), 1, "{what}");
                assert_eq!(secret[0]["name"], name, "{what}");
                if field == "symbol" {
                    assert_eq!(secret[0]["index"], 1, "{what}");
                } else {
                    assert_eq!(secret[0]["field"], field, "{what}");
                }
                assert_eq!(secret[0].get("title").is_none(), field == "title", "{what}");
                assert!(!got.to_string().contains(held.as_str()), "{method} {field}");
            }
        }
    }
    assert_eq!(w.live(), first);
    let asked = fake.take();
    assert!(!asked.is_empty(), "the clean one beside it was looked up");
    for call in asked {
        for held in [&value, &key, &marker] {
            assert!(!call.holds(held), "{:?}", call.form);
        }
    }
    let text = logged.text();
    for held in [&value, &key] {
        assert!(!text.contains(held.as_str()), "a secret was logged");
    }
    assert!(!text.contains("GITHUB_TOKEN"), "nor is its name");
    w.stop().await;
}

/// T-M4-115, 134: each save goes by the secrets there are at that moment and the keys removed in this run (Claude C1 N5), a deleted memory's title among what is checked.
#[tokio::test(flavor = "multi_thread")]
async fn t115_t134_the_list_is_fresh() {
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let w = W::on(trusted("fresh-list", &mv()), &opts).await;
    let mut a = w.client().await;
    let word = secret();
    let edit = |t: &Files, change: &dyn Fn(&mut NodeFile)| edited(t, &a4(), change);
    let params = edit(&mv(), &|n| n.body = format!("{word}\n"));
    a.ok("edit", on(&w.live(), params)).await;
    set_key(&w, &keys, Some(&word));
    let t = tree_at(&w, &w.live());
    let other = body_edit(&t, &format!("PA/nodes/{A2}"), "other\n");
    a.ok("edit", on(&w.live(), other)).await;
    let params = edit(&t, &|n| n.summary.push('!'));
    let got = a.no("edit", on(&w.live(), params.clone())).await;
    assert_eq!(
        (&got["problems"][0]["code"], &got["problems"][0]["field"]),
        (&json!("secret"), &json!("body")),
        "{got}"
    );
    set_key(&w, &keys, None);
    let removed = a.no("edit", on(&w.live(), params.clone())).await;
    assert_eq!(removed["problems"], got["problems"], "it stays hidden");
    drop(a);
    let w = W::on(w.stop().await, &opts).await;
    let mut a = w.client().await;
    a.ok("edit", on(&w.live(), params)).await;

    let params = edit(&tree_at(&w, &w.live()), &|n| {
        n.body = "plain\n".to_owned();
        n.title = format!("Old {word}");
    });
    a.ok("edit", on(&w.live(), params)).await;
    set_key(&w, &keys, Some(&word));
    let delete = || delete_params("PA", A4, Value::Null);
    let before = w.live();
    let got = a.no("delete", on(&before, delete())).await;
    let problem = &got["problems"][0];
    assert_eq!(got["problems"].as_array().map(Vec::len), Some(1), "{got}");
    assert_eq!(
        (&problem["code"], &problem["name"]),
        (&json!("secret"), &json!("svapna key")),
        "{got}"
    );
    assert_eq!(problem["path"], json!(path(&format!("PA/tombstones/{A4}"))));
    assert_eq!(
        (&problem["id"], &problem["scope"]),
        (&json!(A4), &project(PA)["scope"])
    );
    assert!(problem.get("title").is_none(), "{got}");
    assert_eq!(w.live(), before);
    let params = edit(&tree_at(&w, &before), &|n| n.title = "Clean".to_owned());
    a.ok("edit", on(&before, params)).await;
    a.ok("delete", on(&w.live(), delete())).await;
    w.stop().await;
}

/// T-M4-135: with no list there is no save, and never one with a shorter list.
#[tokio::test(flavor = "multi_thread")]
async fn t135_no_list_no_save() {
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let w = W::on(trusted("no-list-save", &mv()), &opts).await;
    let mut a = w.client().await;
    for n in 0..7 {
        let (method, params) = write_no(&w, &mut a, n).await;
        keys.break_it(true);
        let (live, steps) = (w.live(), w.steps.log().len());
        let got = a.no(method, params.clone()).await;
        assert_eq!(got, json!({ "reason": "secretsUnavailable" }), "{method}");
        assert_eq!(w.live(), live, "{method}");
        let later = w.steps.log().split_off(steps);
        assert!(
            !later.iter().any(|step| step.starts_with("repo ")),
            "{method}: {later:?}"
        );
        a.ok("deletePreview", of("PA", A1)).await;
        a.ok("recheck", json!({})).await;
        keys.break_it(false);
        a.ok(method, params).await;
    }
    w.stop().await;
}

/// T-M4-30, 86: a save whose window closes while its references are looked up writes nothing; one already begun ends as it would.
#[tokio::test(flavor = "multi_thread")]
async fn t30_a_closed_window() {
    let (w, fake, _main) = with_fake("closing", &mv(), &Opts::default()).await;
    let mut b = w.client().await;
    b.status_no(1).await;
    let gate = hold_all(&fake);
    let mut a = w.client().await;
    let live = w.live();
    let mut node = plain("Fresh");
    node.code_refs = vec![there()];
    let params = create_params("PA", "root", &node);
    a.send("memory.create", on(&live, params.clone())).await;
    until("the look-up", || gate.held() == 1).await;
    drop(a);
    w.steps.seen("ended memory.create cancelled", 1).await;
    until("its git ends", || gate.cancelled() == 1).await;
    gate.open();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(w.live(), live);
    assert!(!w.steps.log().iter().any(|step| step == "repo BlobsStored"));
    assert_eq!(b.statuses().len(), 1);

    fake.unscript();
    let mut a = w.client().await;
    w.steps.hold("repo RefMoved");
    a.send("memory.create", on(&live, params)).await;
    w.steps.held("repo RefMoved", 1).await;
    drop(a);
    tokio::time::sleep(Duration::from_millis(300)).await;
    w.steps.release_all();
    assert_eq!(b.status_no(2).await["commit"], json!(w.live()));
    assert_ne!(w.live(), live);
    for method in ["acknowledge", "revert"] {
        let last = w.live();
        let t = tree_at(&w, &last);
        let new = t.with(|t| t.edit(&format!("PB/nodes/{B1}"), |n| n.pinned = !n.pinned));
        let live = w.outside(&t, &new);
        b.ok("getStatus", json!({})).await;
        b.state("held").await;
        let told = b.statuses().len();
        let mut a = w.client().await;
        w.steps.hold("repo RefMoved");
        let shown = json!({ "live": { "kind": "at", "commit": live.to_string() }, "last": last });
        a.send(&format!("memory.{method}"), shown).await;
        w.steps.held("repo RefMoved", 1).await;
        drop(a);
        tokio::time::sleep(Duration::from_millis(300)).await;
        w.steps.release_all();
        let status = b.status_no(told + 1).await;
        assert_eq!(
            (&status["state"], &status["commit"]),
            (&json!("ok"), &json!(w.live())),
            "{method}"
        );
        assert_ne!(w.live(), live.to_string(), "{method}");
    }
    w.stop().await;
}

/// T-M4-32, 38: scopes and params of the writing methods.
#[tokio::test(flavor = "multi_thread")]
async fn t32_t38_params_of_writes() {
    let w = W::mv("write-params").await;
    let mut a = w.client().await;
    let live = w.live();
    let good = eleven(&live, None, "ok", &live, None);
    let starts = w.repo().reader().starts();
    let mut rows: Vec<(String, &str, Value)> = Vec::new();
    for (method, params) in &good {
        rows.push((format!("{method} []"), method, json!([])));
        let keys: Vec<_> = params
            .as_object()
            .expect("params")
            .keys()
            .cloned()
            .collect();
        for key in keys {
            if (*method, key.as_str()) == ("restore", "parent") || key == "last" {
                continue;
            }
            for bad in [None, Some(json!(7)), Some(Value::Null)] {
                let mut params = params.clone();
                match &bad {
                    Some(bad) => params[&key] = bad.clone(),
                    None => drop(params.as_object_mut().expect("params").remove(&key)),
                }
                rows.push((format!("{method} {key} {bad:?}"), method, params));
            }
        }
        if params.get("base").is_some() {
            for bad in [&live[..63], &live.to_uppercase(), "live", ""] {
                rows.push((format!("{method} base"), method, on(bad, params.clone())));
            }
        }
    }
    for bad in ["k3m9q2x", "k3m9q2xi", "../x", "K3M9Q2XA", ""] {
        let put = |method: &'static str, at: &str| {
            let (_, params) = good.iter().find(|(name, _)| *name == method).expect("it");
            let mut params = params.clone();
            *params.pointer_mut(at).expect("a place") = json!(bad);
            (format!("{method} {at} {bad:?}"), method, params)
        };
        let keep = delete_params("PA", A4, keep(bad));
        rows.extend([
            put("create", "/parent"),
            put("edit", "/id"),
            put("pin", "/id"),
            put("delete", "/id"),
            put("restore", "/id"),
            put("restore", "/parent"),
            put("group", "/from"),
            put("group", "/entries/0"),
            put("relink", "/changes/0/id"),
            put("relink", "/changes/0/links/0/to"),
            (format!("keep under {bad:?}"), "delete", on(&live, keep)),
        ]);
    }
    let delete = |orphans: Value| on(&live, delete_params("PA", A4, orphans));
    let with = |method: &str, at: &str, value: Value| {
        let (_, params) = good.iter().find(|(name, _)| *name == method).expect("it");
        let mut params = params.clone();
        *params.pointer_mut(at).expect("a place") = value;
        params
    };
    rows.extend([
        (
            "a count that is missing".to_owned(),
            "delete",
            delete(json!({ "kind": "delete" })),
        ),
        (
            "a count below zero".to_owned(),
            "delete",
            delete(json!({ "kind": "delete", "count": -1 })),
        ),
        (
            "another choice".to_owned(),
            "delete",
            delete(json!({ "kind": "drop" })),
        ),
        (
            "another kind".to_owned(),
            "create",
            with("create", "/draft/kind", json!("note")),
        ),
        (
            "another rel".to_owned(),
            "relink",
            with("relink", "/changes/0/links/0/rel", json!("next")),
        ),
        (
            "another state".to_owned(),
            "startFresh",
            json!({ "seen": { "state": "fine" } }),
        ),
        (
            "another reason".to_owned(),
            "startFresh",
            json!({ "seen": { "state": "ok", "reasonKind": "x" } }),
        ),
        (
            "a live of another kind".to_owned(),
            "revert",
            json!({ "live": { "kind": "somewhere" } }),
        ),
        ("no live".to_owned(), "acknowledge", json!({})),
    ]);
    for (what, method, params) in rows {
        let got = a.call(&format!("memory.{method}"), params).await;
        assert_bad(&what, &got);
        assert_eq!(got["error"]["message"], "Invalid params", "{what}");
    }
    assert_eq!(w.repo().reader().starts(), starts);
    for bad in [PZ, &PA.to_uppercase(), r"..\..\x", ""] {
        for (method, params) in &good[..7] {
            let mut params = params.clone();
            let scope = json!({ "kind": "project", "projectId": bad });
            if *method == "relink" {
                params["changes"][0]["scope"] = scope;
            } else {
                params["scope"] = scope;
            }
            let got = a.call(&format!("memory.{method}"), params).await;
            assert_unknown_project(&format!("{method} {bad:?}"), &got);
        }
    }
    assert_eq!(w.live(), live);
    w.stop().await;
}

/// T-M4-33: a project whose record is gone or can't be read keeps its memory, which can be changed but gets no new code reference.
#[tokio::test(flavor = "multi_thread")]
async fn t33_writes_with_no_record() {
    let newer = json!({ "v": 9, "projectId": PC, "lastKnownPath": "C:\\never" }).to_string();
    for (label, text) in [
        ("none", None),
        ("newer", Some(newer)),
        ("damaged", Some("{".to_owned())),
    ] {
        let lab = trusted(&format!("writes-{label}"), &mv());
        let folder = lab.home.join("projects");
        if let Some(text) = &text {
            crate::h::put(&folder.join(format!("{PC}.json")), text);
        }
        let before = crate::h::snap(&folder);
        let w = W::on(lab, &Opts::default()).await;
        let mut a = w.client().await;
        let at = format!("PC/nodes/{C1}");
        let now = |w: &W| tree_at(w, &w.live());
        a.ok("edit", on(&w.live(), body_edit(&now(&w), &at, "x\n")))
            .await;
        let params = edited(&now(&w), &at, &|n| n.code_refs = vec![there()]);
        let got = a.no("edit", on(&w.live(), params)).await;
        let problem = &got["problems"][0];
        let why = [&problem["code"], &problem["result"], &problem["cause"]];
        assert_eq!(
            why,
            ["codeRefNotFound", "unchecked", "noCheckout"],
            "{label}: {got}"
        );
        let params = create_params("PC", "root", &plain("Fresh"));
        a.ok("create", on(&w.live(), params)).await;
        a.ok(
            "delete",
            on(&w.live(), delete_params("PC", C1, Value::Null)),
        )
        .await;
        assert!(
            crate::h::snap(&folder) == before,
            "{label}: a record was made or repaired"
        );
        w.stop().await;
    }
}

/// T-M4-93: what the user may not send changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t93_fields_nobody_asked_for() {
    let w = W::mv("extra").await;
    let mut a = w.client().await;
    let mut params = create_params("PA", "root", &plain("Fresh"));
    for (key, value) in [
        ("author", json!("dream")),
        ("model", json!("model-a")),
        ("dreamLogic", json!("1")),
        ("protected", json!(false)),
        ("immune", json!(true)),
        ("created", json!("2020-01-01T00:00:00Z")),
        ("updated", json!("2020-01-01T00:00:00Z")),
        ("id", json!(NEW)),
        ("evidence", json!([1])),
        ("scope", json!("user")),
    ] {
        params["draft"][key] = value;
    }
    let got = a.call("memory.create", on(&w.live(), params)).await;
    if let Some(made) = got["result"]["id"].as_str() {
        assert_ne!(made, NEW);
        let stored = tree_at(&w, &w.live()).node(&format!("PA/nodes/{made}"));
        let want = NodeFile {
            id: id(made),
            protected: true,
            created: stored.updated.clone(),
            updated: stored.updated.clone(),
            scope: svapna_memory::ScopeKind::Project,
            ..plain("Fresh")
        };
        assert_eq!(stored, want);
        assert!(
            stored.created.as_str() > "2026-12-20",
            "{:?}",
            stored.created
        );
    } else {
        assert_bad("fields of memory's own", &got);
    }
    w.stop().await;
}
