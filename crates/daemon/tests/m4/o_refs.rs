//! What a checkout says of code references, asked for or before a save (CC, CO, WR3): T-M4-10, 23, 26, 28, 139 to 153.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_memory::{CodeRef, Kind};
use svapna_store::git::modes::GuardedGit;

use crate::build::{Files, PC};
use crate::client::{C, assert_bad, assert_unknown_project, refusal};
use crate::co::{Co, Edit, Main, at, on_branch, put_text, with_symbol};
use crate::fake::{Fake, Form, Gate, Real, c, forms};
use crate::fixtures::*;
use crate::h::{put, real_git, snap};
use crate::l_actions::{UNKNOWN, create_params, edited, tree_at};
use crate::n_saves::{hold_all, on, set_key, there, with_fake, world};
use crate::nodes::{PA, PB};
use crate::support::canary_key;
use crate::w::{Keys, Logged, Moved, Opts, W, alone, look_after, until};

fn a4() -> String {
    format!("PA/nodes/{A4}")
}

/// The standard memory with these references on A4 and none elsewhere.
fn with_refs(refs: Vec<CodeRef>) -> Files {
    mv().with(|t| {
        t.edit(&a4(), |n| n.code_refs = refs);
        t.edit(&format!("PA/nodes/{A2}"), |n| n.code_refs.clear());
    })
}

/// The params of PA's check, or of one memory's.
fn check(commit: &str, id: Option<&str>, name: &str) -> Value {
    let mut params = json!({ "projectId": PA, "commit": commit, "checkId": name });
    if let Some(id) = id {
        params["id"] = json!(id);
    }
    params
}

/// A daemon on this memory whose PA is this checkout, looked up with the real git.
async fn with_co(label: &str, tree: &Files, main: &Main) -> (W, Arc<Real>) {
    let lab = trusted(label, tree);
    record_at(&lab, PA, &[&main.c1], &main.co.dir.display().to_string());
    let w = W::on(lab, &Opts::default()).await;
    let real = real(&w, true);
    (w, real)
}

/// Has the daemon look references up with the real git, logged, or with none.
fn real(w: &W, git: bool) -> Arc<Real> {
    let git = git.then(real_git);
    let guarded = GuardedGit::new(git, w.lab().home.clone(), Arc::new(crate::lab::Paused));
    let real = Real::new(guarded);
    w.daemon().memory_checkouts(real.clone());
    real
}

/// One reference's state on the wire.
fn state(id: &str, index: usize, states: [&str; 3], tip: Option<usize>, rest: &Value) -> Value {
    let [at_commit, at_tip, symbol] = states;
    let mut want = json!({
        "id": id, "index": index, "atCommit": at_commit, "atTip": at_tip, "symbol": symbol,
        "stale": false, "commitGone": false,
    });
    if let Some(tip) = tip {
        want["tip"] = json!(tip);
    }
    for (key, value) in rest.as_object().expect("an object") {
        want[key] = value.clone();
    }
    want
}

/// T-M4-144, 145: each reference as M2 finds it, with each tip sent once, and symbols searched for one memory alone.
#[tokio::test(flavor = "multi_thread")]
async fn t144_t145_a_check() {
    let main = Main::new("check-co");
    let co = &main.co;
    let c1 = main.c1.clone();
    let c2 = co.commit(
        "refs/heads/main",
        &[&c1],
        &[put_text("src/a.ts", "other\n"), Edit::Gone("Readme.md")],
    );
    let c3 = co.commit(
        "refs/heads/feat",
        &[&c2],
        &[put_text(
            "src/a.ts",
            "function runSnapshots() {} // moved\n",
        )],
    );
    let of_main = |code_ref| on_branch(code_ref, "main");
    let a_ts = || at(&c1, "src/a.ts");
    let refs = vec![
        of_main(at(&c1, "app/i/route.ts")),
        of_main(at(&c1, "Readme.md")),
        of_main(CodeRef {
            commit: c(7),
            ..a_ts()
        }),
        of_main(with_symbol(a_ts(), "runSnapshots")),
        of_main(with_symbol(at(&c1, "app/[id]/route.ts"), "inBrackets")),
        at(&c1, "(group)/page.ts"),
        with_symbol(a_ts(), "runSnapshots"),
        on_branch(with_symbol(a_ts(), "runSnapshots"), "feat"),
        of_main(at(&c1, "src/nowhere.ts")),
        CodeRef {
            commit: c(7),
            ..with_symbol(a_ts(), "gone")
        },
    ];
    let tree = with_refs(refs).with(|t| {
        t.edit(&format!("PA/nodes/{A1}"), |n| {
            n.code_refs = (0..10).map(|_| of_main(a_ts())).collect();
            for (k, code_ref) in n.code_refs.iter_mut().enumerate() {
                code_ref.path = ["*", "-x.ts", "link.ts", "src"][k % 4].to_owned();
                code_ref.commit = [&c1, &c2, &c3][k / 4].clone();
            }
        });
    });
    let (w, real) = with_co("check", &tree, &main).await;
    let mut a = w.client().await;
    let live = w.live();
    let whole = a.ok("checkCodeRefs", check(&live, None, "one")).await;
    let calls = real.take();
    assert!(calls.len() <= 4, "{:?}", forms(&calls));
    assert!(
        !forms(&calls).contains(&Form::V2),
        "no symbol is searched for"
    );
    let none = json!({});
    let gone = json!({ "stale": true });
    let no_commit = json!({ "commitGone": true });
    let mut lost = no_commit.clone();
    lost["cause"] = json!("commitMissing");
    let of_a4 = |changed: &str, in_feat: &str, alone: &str| {
        let changed_rest = if changed == "missing" { &gone } else { &none };
        [
            state(A4, 0, ["present", "present", "none"], Some(0), &none),
            state(A4, 1, ["present", "pathMissing", "none"], Some(0), &gone),
            state(
                A4,
                2,
                ["commitMissing", "present", "none"],
                Some(0),
                &no_commit,
            ),
            state(
                A4,
                3,
                ["present", "present", changed],
                Some(0),
                changed_rest,
            ),
            state(A4, 4, ["present", "present", "present"], Some(0), &none),
            state(A4, 5, ["present", "none", "none"], None, &none),
            state(A4, 6, ["present", "none", alone], None, &none),
            state(A4, 7, ["present", "present", in_feat], Some(1), &none),
            state(
                A4,
                8,
                ["pathMissing", "pathMissing", "none"],
                Some(0),
                &gone,
            ),
            state(A4, 9, ["commitMissing", "none", "unchecked"], None, &lost),
        ]
    };
    let mut want: Vec<Value> = (0..10)
        .map(|k| state(A1, k, ["present", "present", "none"], Some(0), &none))
        .collect();
    want.extend(of_a4("notCheckedYet", "notCheckedYet", "notCheckedYet"));
    let tips = json!([
        { "ref": "refs/heads/main", "commit": c2 },
        { "ref": "refs/heads/feat", "commit": c3 },
    ]);
    assert_eq!(whole["refs"], json!(want), "{whole:#}");
    assert_eq!((&whole["commit"], &whole["tips"]), (&json!(live), &tips));

    let one = a.ok("checkCodeRefs", check(&live, Some(A4), "one")).await;
    assert_eq!(one["refs"], json!(of_a4("missing", "present", "present")));
    assert_eq!((&one["commit"], &one["tips"]), (&json!(live), &tips));
    let searches = real.take().iter().filter(|c| c.form == Form::V2).count();
    assert_eq!(
        searches, 3,
        "the two changed files and the one with no branch"
    );
    w.stop().await;
}

/// T-M4-145: a memory with ten symbols costs ten searches at most.
#[tokio::test(flavor = "multi_thread")]
async fn t145_ten_symbols() {
    let refs = (0..10).map(|k| CodeRef {
        symbol: Some(format!("word{k}")),
        ..there()
    });
    let (w, fake, _main) = with_fake("symbols", &with_refs(refs.collect()), &Opts::default()).await;
    let words: Vec<_> = (0..9).map(|k| format!("word{k}")).collect();
    fake.change(|world| world.put(&c(1), "src/a.rs", crate::fake::file(&words.join(" "))));
    let mut a = w.client().await;
    let got = a.ok("checkCodeRefs", check(&w.live(), Some(A4), "x")).await;
    let refs = got["refs"].as_array().expect("refs");
    let symbols: Vec<_> = refs.iter().map(|r| r["symbol"].clone()).collect();
    let mut want = vec![json!("present"); 9];
    want.push(json!("missing"));
    assert_eq!(symbols, want);
    assert_eq!(fake.count(Form::V2), 10);
    assert_eq!(got["tips"], json!([]));
    w.stop().await;
}

/// T-M4-146: checks that are refused or have nothing to look at, none of which touches the checkout.
#[tokio::test(flavor = "multi_thread")]
async fn t146_checks_that_dont_run() {
    let (w, fake, _main) = with_fake("no-check", &with_refs(vec![there()]), &Opts::default()).await;
    let mut a = w.client().await;
    let old = w.live();
    let t = tree_at(&w, &old);
    let edit = edited(&t, &format!("PA/nodes/{A2}"), &|n| n.pinned = true);
    a.ok("edit", on(&old, edit)).await;
    let live = w.live();
    let stale = json!({ "reason": "staleView", "commit": live });
    let mut unsaid = check(&live, None, "x");
    unsaid.as_object_mut().expect("params").remove("commit");
    let mut unsaid_one = unsaid.clone();
    unsaid_one["id"] = json!(A4);
    for (what, params) in [
        ("an older commit", check(&old, None, "x")),
        ("an older commit of one", check(&old, Some(A4), "x")),
        (
            "an older commit, and no such memory",
            check(&old, Some(UNKNOWN), "x"),
        ),
        ("no commit", unsaid.clone()),
        ("no commit of one", unsaid_one.clone()),
    ] {
        assert_eq!(a.no("checkCodeRefs", params).await, stale, "{what}");
    }
    for id in ["root", UNKNOWN, TS, B1, U1] {
        let got = a.no("checkCodeRefs", check(&live, Some(id), "x")).await;
        assert_eq!(got, json!({ "reason": "unknownMemory" }), "{id}");
    }
    let empty = json!({ "commit": live, "refs": [], "tips": [] });
    let of = |project: &str| {
        let mut params = check(&live, None, "x");
        params["projectId"] = json!(project);
        params
    };
    assert_eq!(
        a.ok("checkCodeRefs", check(&live, Some(A2), "x")).await,
        empty
    );
    for project in [PB, PE, PC] {
        assert_eq!(a.ok("checkCodeRefs", of(project)).await, empty, "{project}");
    }
    for bad in [PZ, &PA.to_uppercase(), r"..\x", ""] {
        let got = a.call("memory.checkCodeRefs", of(bad)).await;
        assert_unknown_project(bad, &got);
        let got = a.call("memory.head", json!({ "projectId": bad })).await;
        assert_unknown_project(bad, &got);
    }
    assert_eq!(fake.take().len(), 0);

    let t = tree_at(&w, &live);
    let moved = w.outside(&t, &t.with(|t| t.edit(&a4(), |n| n.code_refs.clear())));
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    let got = a.ok("checkCodeRefs", check(&live, None, "x")).await;
    assert_eq!(
        got["refs"].as_array().map(Vec::len),
        Some(1),
        "the accepted memory's"
    );
    let outside = moved.to_string();
    assert_eq!(
        a.no("checkCodeRefs", check(&outside, None, "x")).await,
        stale
    );
    let blob = w.lab().id_at(w.head(), &path(&a4()));
    w.lab().damage(blob, |bytes| bytes.truncate(4));
    a.no("node", with_id(project(PA), A4)).await;
    let got = a.no("checkCodeRefs", check(&live, None, "x")).await;
    assert_eq!(got["reason"], "unavailable", "{got}");
    w.stop().await;

    let lab = unrecorded("no-check-held0", &with_refs(vec![there()]));
    let w = W::on(lab, &Opts::default()).await;
    let fake = Fake::new(world());
    w.daemon().memory_checkouts(fake.clone());
    let mut a = w.client().await;
    for params in [unsaid, unsaid_one] {
        let got = a.ok("checkCodeRefs", params).await;
        assert_eq!(got, json!({ "refs": [], "tips": [] }));
    }
    let got = a.no("checkCodeRefs", check(&w.live(), None, "x")).await;
    assert_eq!(got, json!({ "reason": "staleView" }), "nothing is accepted");
    assert_eq!(fake.take().len(), 0);
    w.stop().await;
}

/// T-M4-147: two windows share one check, and it ends with the last who waits for it.
#[tokio::test(flavor = "multi_thread")]
async fn t147_two_windows_one_check() {
    if !alone("o_refs::t147_two_windows_one_check", &[]) {
        return;
    }
    let log = Logged::start();
    let looked = || log.lines("project probe timing").len();
    let refs = vec![there(), on_branch(there(), "main")];
    let (w, fake, _main) = with_fake("shared", &with_refs(refs), &Opts::default()).await;
    let (mut a, mut b) = (w.client().await, w.client().await);
    let live = w.live();
    let cancel = |name: &str| json!({ "checkId": name });
    let cancelled = json!({ "reason": "cancelled" });
    a.ok("checkCodeRefs", check(&live, None, "free")).await;
    let alone = fake.take().len();

    for how in ["one cancels", "one closes", "both cancel"] {
        let gate = hold_all(&fake);
        let before = looked();
        let mut c = w.client().await;
        let first = c
            .send("memory.checkCodeRefs", check(&live, None, "x"))
            .await;
        until("the first", || gate.held() == 1).await;
        let second = b
            .send("memory.checkCodeRefs", check(&live, None, "x"))
            .await;
        until("the second", || looked() == before + 2).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(gate.held(), 1, "{how}: one check for the two");
        if how == "one closes" {
            drop(c);
        } else {
            assert_eq!(c.ok("cancelCheck", cancel("x")).await, json!({}));
            assert_eq!(refusal(&c.answer(first).await.line), cancelled, "{how}");
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(gate.cancelled(), 0, "{how}: the other still waits");
        assert!(b.has(second).is_none(), "{how}");
        if how == "both cancel" {
            b.ok("cancelCheck", cancel("x")).await;
            assert_eq!(refusal(&b.answer(second).await.line), cancelled, "{how}");
            until("git is stopped", || gate.cancelled() == 1).await;
            fake.unscript();
            fake.take();
            continue;
        }
        gate.open();
        let got = b.answer(second).await.line;
        assert_eq!(
            got["result"]["refs"].as_array().map(Vec::len),
            Some(2),
            "{how}: {got}"
        );
        assert_eq!(fake.take().len(), alone, "{how}: one set of calls");
    }

    let gate = hold_all(&fake);
    let first = a
        .send("memory.checkCodeRefs", check(&live, None, "whole"))
        .await;
    until("the first", || gate.held() == 1).await;
    let one = b
        .send("memory.checkCodeRefs", check(&live, Some(A4), "one"))
        .await;
    let edit = edited(&tree_at(&w, &live), &format!("PA/nodes/{A2}"), &|n| {
        n.pinned = true;
    });
    b.ok("edit", on(&live, edit)).await;
    let later = b
        .send("memory.checkCodeRefs", check(&w.live(), None, "later"))
        .await;
    gate.open();
    for (who, id, commit) in [(&a, first, &live), (&b, one, &live), (&b, later, &w.live())] {
        let got = who.answer(id).await.line;
        assert_eq!(got["result"]["commit"], json!(commit), "{got}");
    }
    let v1 = fake
        .take()
        .iter()
        .filter(|call| call.form == Form::V3)
        .count();
    assert_eq!(v1, 3, "none of the three shares");
    for _ in 0..2 {
        a.ok("checkCodeRefs", check(&w.live(), None, "again")).await;
        assert_eq!(fake.take().len(), alone, "no answer is kept");
    }
    w.stop().await;
}

/// Sends both requests in one write.
async fn at_once(a: &mut C, id: i64, method: &str, params: &Value) {
    let ask = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    let cancel = json!({
        "jsonrpc": "2.0", "id": id + 1, "method": "memory.cancelCheck",
        "params": { "checkId": params["checkId"] },
    });
    a.line(&format!("{ask}\n{cancel}")).await;
}

/// T-M4-148: a cancel right behind its check always ends it.
#[tokio::test(flavor = "multi_thread")]
async fn t148_a_cancel_at_once() {
    let (w, _fake, _main) = with_fake("at-once", &with_refs(vec![there()]), &Opts::default()).await;
    let mut a = w.client().await;
    let live = w.live();
    let t = tree_at(&w, &live);
    let moved = w.outside(&t, &t.with(|t| t.edit(&a4(), |n| n.pinned = true)));
    a.ok("getStatus", json!({})).await;
    let shown = json!({ "live": { "kind": "at", "commit": moved.to_string() }, "last": live, "checkId": "same" });
    let refs = check(&live, None, "same");
    for round in 0..200 {
        for (k, (method, params)) in [
            ("memory.checkCodeRefs", &refs),
            ("memory.checkOutside", &shown),
        ]
        .into_iter()
        .enumerate()
        {
            let id = 10_000 + round * 10 + i64::try_from(k).expect("small") * 2;
            at_once(&mut a, id, method, params).await;
            let got = a.answer(id).await.line;
            assert_eq!(
                refusal(&got),
                json!({ "reason": "cancelled" }),
                "{method}, round {round}"
            );
            assert_eq!(a.answer(id + 1).await.line["result"], json!({}));
            // At most eight may run, the threads of cancelled ones included.
            until("its thread ends", || {
                let ended = w.steps.count(&format!("called {method}"));
                ended == usize::try_from(round).expect("small") + 1
            })
            .await;
        }
        if round % 4 == 3 {
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }
    a.ok("checkCodeRefs", refs).await;
    assert_eq!(a.ok("checkOutside", shown).await["problems"], json!([]));
    w.stop().await;
}

/// T-M4-148: a cancel that comes just as a check ends leaves one answer, and the name is free.
#[tokio::test(flavor = "multi_thread")]
async fn t148_a_cancel_as_it_ends() {
    let (w, _fake, _main) =
        with_fake("as-it-ends", &with_refs(vec![there()]), &Opts::default()).await;
    let mut a = w.client().await;
    let live = w.live();
    let mut ends = BTreeMap::new();
    for round in 0..150_u64 {
        let id = a
            .send("memory.checkCodeRefs", check(&live, None, "x"))
            .await;
        let wait = Duration::from_micros(round * 40 % 6_000);
        tokio::time::sleep(wait).await;
        let cancel = a
            .send("memory.cancelCheck", json!({ "checkId": "x" }))
            .await;
        let next = a
            .send("memory.checkCodeRefs", check(&live, None, "x"))
            .await;
        a.answer(cancel).await;
        let got = a.answer(id).await.line;
        let how = if got.get("result").is_some() {
            assert_eq!(got["result"]["refs"].as_array().map(Vec::len), Some(1));
            "answered"
        } else {
            assert_eq!(refusal(&got), json!({ "reason": "cancelled" }));
            "cancelled"
        };
        *ends.entry(how).or_insert(0) += 1;
        let next = a.answer(next).await.line;
        assert!(next.get("result").is_some(), "round {round}, {how}: {next}");
    }
    let got = a.got();
    let ids: Vec<_> = got
        .iter()
        .filter_map(|got| got.line["id"].as_i64())
        .collect();
    let once: std::collections::BTreeSet<_> = ids.iter().collect();
    assert_eq!(ids.len(), once.len(), "an answer came twice");
    assert_eq!(ends.values().sum::<i32>(), 150, "{ends:?}");

    // Memory has its answer, but it isn't queued yet.
    let step = "ended memory.checkCodeRefs ok";
    w.steps.hold(step);
    let id = a
        .send("memory.checkCodeRefs", check(&live, None, "late"))
        .await;
    w.steps.held(step, 1).await;
    let cancelled = a.ok("cancelCheck", json!({ "checkId": "late" })).await;
    assert_eq!(cancelled, json!({}));
    w.steps.release_all();
    assert!(a.answer(id).await.line.get("result").is_some());
    a.ok("checkCodeRefs", check(&live, None, "late")).await;
    w.stop().await;
}

/// T-M4-26, 148: which names a check may have, whose they are, and when they are free.
#[tokio::test(flavor = "multi_thread")]
async fn t26_t148_names() {
    const GRAPH: &str = "called memory.graph";
    let (w, fake, _main) = with_fake("names", &with_refs(vec![there()]), &Opts::default()).await;
    let (mut a, mut b) = (w.client().await, w.client().await);
    let live = w.live();
    let cancel = |name: &str| json!({ "checkId": name });
    let long = "Az09-".repeat(13);
    for name in ["x", &long[..64], "-", "Z9"] {
        a.ok("checkCodeRefs", check(&live, None, name)).await;
        assert_eq!(
            a.ok("cancelCheck", cancel(name)).await,
            json!({}),
            "after its answer"
        );
    }
    for name in [&long, "", "a_b", "é", "a b", "a.b"] {
        let got = a
            .call("memory.checkCodeRefs", check(&live, None, name))
            .await;
        assert_bad(name, &got);
        let shown = json!({ "live": { "kind": "at", "commit": live }, "checkId": name });
        assert_bad(name, &a.call("memory.checkOutside", shown).await);
        assert_bad(name, &a.call("memory.cancelCheck", cancel(name)).await);
    }
    for params in [json!({}), json!([]), json!({ "checkId": 7 })] {
        assert_bad(
            "no name",
            &a.call("memory.cancelCheck", params.clone()).await,
        );
        assert_bad("no name", &a.call("memory.checkCodeRefs", params).await);
    }

    let gate = hold_all(&fake);
    let first = a
        .send("memory.checkCodeRefs", check(&live, None, "mine"))
        .await;
    until("the check", || gate.held() == 1).await;
    for name in ["mine", "other"] {
        assert_eq!(b.ok("cancelCheck", cancel(name)).await, json!({}));
    }
    let shown = json!({ "live": { "kind": "at", "commit": live }, "checkId": "mine" });
    let busy = json!({ "reason": "busy" });
    assert_eq!(
        a.no("checkCodeRefs", check(&live, Some(A4), "mine")).await,
        busy
    );
    assert_eq!(
        a.no("checkOutside", shown).await,
        busy,
        "one set of names for both"
    );
    let other = b
        .send("memory.checkCodeRefs", check(&live, None, "mine"))
        .await;
    assert!(a.has(first).is_none());
    gate.open();
    assert!(a.answer(first).await.line.get("result").is_some());
    assert!(
        b.answer(other).await.line.get("result").is_some(),
        "another window's own"
    );
    a.ok("checkCodeRefs", check(&live, None, "mine")).await;

    let gate = hold_all(&fake);
    let eighth = a
        .send("memory.checkCodeRefs", check(&live, None, "eighth"))
        .await;
    until("the check", || gate.held() == 1).await;
    w.steps.hold(GRAPH);
    let mut held = Vec::new();
    for _ in 0..7 {
        held.push(a.send("memory.graph", project(PA)).await);
    }
    w.steps.held(GRAPH, 7).await;
    assert_eq!(
        a.no("checkCodeRefs", check(&live, None, "ninth")).await,
        busy
    );
    let begun = Instant::now();
    assert_eq!(a.ok("cancelCheck", cancel("eighth")).await, json!({}));
    assert_eq!(refusal(&a.answer(eighth).await.line)["reason"], "cancelled");
    assert!(begun.elapsed() < Duration::from_secs(3));
    until("the check has stopped", || gate.cancelled() == 1).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    fake.unscript();
    a.ok("checkCodeRefs", check(&live, None, "ninth")).await;
    w.steps.release_all();
    for id in held {
        assert!(a.answer(id).await.line.get("result").is_some());
    }
    w.stop().await;
}

/// T-M4-28, 149: a check that runs out of time answers with what it has, each window's by its own time.
#[tokio::test(flavor = "multi_thread")]
async fn t149_out_of_time() {
    let refs = vec![
        there(),
        with_symbol(there(), "one"),
        on_branch(there(), "main"),
        with_symbol(there(), "two"),
    ];
    let (w, fake, _main) = with_fake("slow-git", &with_refs(refs), &Opts::default()).await;
    let (mut a, mut b) = (w.client().await, w.client().await);
    let live = w.live();
    // This git ends for nobody's limit.
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    fake.script(move |call, cancel| {
        let mut call = call.clone();
        call.limit = Duration::from_secs(50);
        held.hold(&call, cancel)
    });
    let begun = Instant::now();
    let first = a
        .send("memory.checkCodeRefs", check(&live, None, "x"))
        .await;
    until("git hangs", || gate.held() == 1).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let joined = Instant::now();
    let second = b
        .send("memory.checkCodeRefs", check(&live, None, "x"))
        .await;
    let near = |what: &str, took: Duration, limit: u64| {
        assert!(
            took >= Duration::from_millis(limit * 1_000 - 50),
            "{what}: {took:?}"
        );
        assert!(took < Duration::from_secs(limit + 4), "{what}: {took:?}");
    };
    let got = a.answer(first).await;
    near("the first", got.at - begun, 20);
    let late = b.answer(second).await;
    near("the second", late.at - joined, 20);
    for got in [got, late] {
        let refs = got.line["result"]["refs"]
            .as_array()
            .expect("an answer")
            .clone();
        assert_eq!(refs.len(), 4);
        for one in refs {
            assert_eq!(
                (&one["atCommit"], &one["cause"]),
                (&json!("unchecked"), &json!("timedOut")),
                "{one}"
            );
        }
    }
    gate.open();
    until("the checks end", || {
        fake.count(Form::V1) > 0 || gate.cancelled() > 0
    })
    .await;

    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    fake.script(move |call, cancel| {
        (call.form == Form::V2)
            .then(|| held.hold(call, cancel))
            .flatten()
    });
    // Each search may take ten seconds, and so may both together.
    let begun = Instant::now();
    let id = a
        .send("memory.checkCodeRefs", check(&live, Some(A4), "x"))
        .await;
    let got = a.answer(id).await;
    near("one memory's", got.at - begun, 10);
    let refs = &got.line["result"]["refs"];
    let none = json!({});
    let slow = json!({ "cause": "timedOut" });
    let want = json!([
        state(A4, 0, ["present", "none", "none"], None, &none),
        state(A4, 1, ["present", "none", "unchecked"], None, &slow),
        state(A4, 2, ["present", "present", "none"], Some(0), &none),
        state(A4, 3, ["present", "none", "unchecked"], None, &slow),
    ]);
    assert_eq!(*refs, want, "what was found stays");
    w.stop().await;
}

/// The branch and commit of a project's folder.
async fn head(a: &mut C, project: &str) -> Value {
    let got = a.call("memory.head", json!({ "projectId": project })).await;
    if got.get("result").is_some() {
        return got["result"].clone();
    }
    refusal(&got)
}

fn no_head(cause: &str) -> Value {
    json!({ "reason": "noHead", "cause": cause })
}

/// Two repos with nothing in common, and the folders a project may name.
struct Folders {
    main: Main,
    other: Main,
    empty: Co,
}

impl Folders {
    fn new(label: &str) -> Self {
        Self {
            main: Main::new(&format!("{label}-main")),
            other: Main::new(&format!("{label}-other")),
            empty: Co::empty(&format!("{label}-empty")),
        }
    }

    fn snaps(&self) -> Vec<BTreeMap<String, (String, Vec<u8>)>> {
        [&self.main.co, &self.other.co, &self.empty]
            .map(|co| snap(&co.dir))
            .into()
    }
}

fn shown(dir: &Path) -> String {
    dir.display().to_string()
}

/// T-M4-139 to 141, 152: which folder a save looks in, what it says when that can't be told, and that looking writes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t139_t140_t141_which_folder() {
    // Which record PA has, and why its references can't be looked up.
    type Row<'a> = (&'a str, &'a [&'a str], String, Option<&'a str>, Value);

    let f = Folders::new("folders");
    let (main, other) = (&f.main, &f.other);
    let c1 = main.c1.clone();
    let w = W::mv("folders").await;
    let real = real(&w, true);
    let mut a = w.client().await;
    let gone = main.co.dir.with_file_name("nowhere");
    let broken = Co::empty("folders-broken");
    broken.git(&["config", "core.repositoryformatversion", "99"]);
    let unsure = Co::empty("folders-unsure");
    put(&unsure.dir.join(".git").join("config"), "[core\n");
    let good = shown(&main.co.dir);
    let spelled = good.to_uppercase().replace('\\', "/");
    let roots = [c1.as_str()];
    let here = json!({ "branch": "main", "commit": c1 });
    let rows: Vec<Row<'_>> = vec![
        ("its own folder", &roots, good.clone(), None, here.clone()),
        ("another spelling", &roots, spelled, None, here.clone()),
        (
            "no root commits",
            &[],
            good,
            Some("noCheckout"),
            json!(null),
        ),
        (
            "a folder that is gone",
            &roots,
            shown(&gone),
            Some("noCheckout"),
            no_head("noCheckout"),
        ),
        (
            "another repo there",
            &roots,
            shown(&other.co.dir),
            Some("mismatched"),
            no_head("mismatched"),
        ),
        (
            "another project's repo",
            &roots,
            shown(&other.co.dir),
            Some("mismatched"),
            no_head("mismatched"),
        ),
        (
            "a repo git refuses",
            &roots,
            shown(&broken.dir),
            Some("gitFailed"),
            no_head("gitFailed"),
        ),
        (
            "a repo whose config can't be followed",
            &roots,
            shown(&unsure.dir),
            Some("notLocal"),
            no_head("notLocal"),
        ),
        (
            "an empty repo",
            &[],
            shown(&f.empty.dir),
            Some("noCheckout"),
            json!({ "reason": "noCommits" }),
        ),
    ];
    let records = w.lab().home.join("projects");
    for (what, roots, folder, cause, want_head) in rows {
        record_at(w.lab(), PA, roots, &folder);
        if what == "another project's repo" {
            record_at(w.lab(), PB, &[&other.c1], &folder);
            let answer = json!({ "projectId": PB, "roots": [other.c1] });
            let folder = svapna_store::canonical_path(&folder);
            let answers = json!({ "v": 1, "folders": { folder: answer } });
            put(&records.join("folders.json"), answers.to_string());
        }
        let theirs = || (f.snaps(), snap(&broken.dir), snap(&unsure.dir));
        let before = (snap(&records), theirs());
        real.take();
        let live = w.live();
        let mut node = tree_at(&w, &live).node(&a4());
        node.title = format!("For {what}");
        node.code_refs = vec![with_symbol(at(&c1, "src/a.ts"), "runSnapshots")];
        let params = on(&live, create_params("PA", "root", &node));
        let got = a.call("memory.create", params.clone()).await;
        if let Some(cause) = cause {
            let got = refusal(&got);
            let problem = &got["problems"][0];
            assert_eq!(
                (
                    &problem["code"],
                    &problem["result"],
                    &problem["cause"],
                    &problem["index"]
                ),
                (
                    &json!("codeRefNotFound"),
                    &json!("unchecked"),
                    &json!(cause),
                    &json!(0)
                ),
                "{what}: {got}"
            );
            // The guard stops a call to a repo that can't be followed before any git starts.
            let asked = usize::from(cause == "notLocal");
            assert_eq!(real.take().len(), asked, "{what}: the resolver's git");
            let mut without = params;
            without["draft"]["codeRefs"] = json!([]);
            a.ok("create", without).await;
        } else {
            assert!(got.get("result").is_some(), "{what}: {got}");
            let taken = real.take();
            assert_eq!(forms(&taken)[0], Form::V1, "{what}");
            let looked = a.ok("checkCodeRefs", check(&w.live(), None, "x")).await;
            let mine = looked["refs"].as_array().expect("refs").iter();
            let mine: Vec<_> = mine
                .filter(|one| one["id"] == got["result"]["id"])
                .collect();
            assert_eq!(mine.len(), 1, "{looked}");
            assert_eq!(mine[0]["symbol"], "present", "{looked}");
        }
        if !want_head.is_null() {
            assert_eq!(head(&mut a, PA).await, want_head, "{what}");
        }
        if cause.is_some() {
            let looked = a.ok("checkCodeRefs", check(&w.live(), None, "x")).await;
            let all = looked["refs"].as_array().expect("refs");
            assert_ne!(all.len(), 0);
            for one in all {
                assert_eq!(one["cause"], json!(cause), "{what}: {one}");
            }
        }
        let after = (snap(&records), theirs());
        assert!(before == after, "{what}: something was written");
    }

    std::fs::remove_file(records.join(format!("{PA}.json"))).expect("remove");
    let before = snap(&records);
    let live = w.live();
    let mut node = tree_at(&w, &live).node(&a4());
    node.title = "For no record".to_owned();
    node.code_refs = vec![at(&c1, "src/a.ts")];
    let got = a
        .no("create", on(&live, create_params("PA", "root", &node)))
        .await;
    assert_eq!(got["problems"][0]["cause"], "noCheckout", "{got}");
    assert_eq!(head(&mut a, PA).await, no_head("noCheckout"));
    let mut of_user = node.clone();
    of_user.kind = Kind::UserPreference;
    of_user.code_refs.clear();
    real.take();
    a.ok("create", on(&live, create_params("user", "root", &of_user)))
        .await;
    assert_eq!(real.take().len(), 0);
    assert!(snap(&records) == before, "a record was made");
    for got in a.got() {
        let sent = got.line;
        assert!(
            sent.get("id").is_some()
                || sent["method"] == "memory.status"
                || sent["method"] == "usage.totals",
            "{sent}"
        );
    }
    w.stop().await;
}

/// T-M4-139: a second clone of the same repo in the project's place is still its folder.
#[tokio::test(flavor = "multi_thread")]
async fn t139_a_second_clone() {
    let main = Main::new("clones-one");
    let second = Co::empty("clones-two");
    let from = shown(&main.co.dir);
    second.git(&["fetch", "-q", &from, "refs/heads/main:refs/heads/first"]);
    let c2 = second.commit(
        "refs/heads/main",
        &[&main.c1],
        &[put_text("new.ts", "fresh\n")],
    );
    let w = W::mv("clones").await;
    record_at(w.lab(), PA, &[&main.c1], &shown(&second.dir));
    let mut a = w.client().await;
    let live = w.live();
    let params = edited(&mv(), &a4(), &|n| n.code_refs = vec![at(&c2, "new.ts")]);
    a.ok("edit", on(&live, params)).await;
    assert_eq!(
        head(&mut a, PA).await,
        json!({ "branch": "main", "commit": c2 })
    );
    w.stop().await;
}

/// T-M4-151: the branch and commit a new reference is given.
#[tokio::test(flavor = "multi_thread")]
async fn t151_head() {
    let main = Main::new("head-co");
    let c1 = main.c1.clone();
    let w = W::mv("head").await;
    let mut a = w.client().await;
    record_at(w.lab(), PA, &[&c1], &shown(&main.co.dir));
    let there = json!({ "branch": "main", "commit": c1 });
    assert_eq!(head(&mut a, PA).await, there);
    let odd = "ma\u{ad}in";
    main.co.set(&format!("refs/heads/{odd}"), &c1);
    main.co.raw_ref("HEAD", &format!("ref: refs/heads/{odd}"));
    assert_eq!(
        head(&mut a, PA).await,
        json!({ "commit": c1 }),
        "a name no reference can hold"
    );
    main.co.raw_ref("HEAD", &c1);
    assert_eq!(head(&mut a, PA).await, json!({ "commit": c1 }), "detached");
    main.co.raw_ref("HEAD", "ref: refs/heads/main");
    assert_eq!(head(&mut a, PC).await, no_head("noCheckout"));
    let live = w.live();
    w.outside(&mv(), &mv().with(|t| t.edit(&a4(), |n| n.pinned = true)));
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    assert_eq!(head(&mut a, PA).await, there, "while held");
    assert_eq!(head(&mut a, PC).await, no_head("noCheckout"), "while held");
    assert_eq!(w.head().to_string(), live);
    real(&w, false);
    assert_eq!(head(&mut a, PA).await, no_head("gitMissing"));
    w.stop().await;
}

/// T-M4-152: why a reference was refused and where it stands, the third of four, beside older ones that nobody looks at.
#[tokio::test(flavor = "multi_thread")]
async fn t152_refused_references() {
    let main = Main::new("refused-co");
    let c1 = main.c1.clone();
    let (w, real) = with_co("refused", &mv(), &main).await;
    let mut a = w.client().await;
    let good = |k: usize| at(&c1, ["Readme.md", "-x.ts", "*"][k]);
    let cases = [
        ("pathMissing", at(&c1, "src/none.ts")),
        ("symbolMissing", with_symbol(at(&c1, "src/a.ts"), "none")),
        ("commitMissing", at(&c(7), "src/a.ts")),
        (
            "symbolOnFolder",
            with_symbol(at(&c1, "src"), "runSnapshots"),
        ),
    ];
    let a2 = format!("PA/nodes/{A2}");
    for (result, bad) in cases {
        let t = tree_at(&w, &w.live());
        let untouched = t.node(&a2).code_refs.len();
        assert_eq!(untouched, 2, "they are at a commit this checkout lacks");
        let bad = bad.clone();
        let params = edited(&t, &a2, &|n| {
            n.code_refs.extend([good(0), good(1), bad.clone(), good(2)]);
        });
        real.take();
        let got = a.no("edit", on(&w.live(), params.clone())).await;
        let want = json!([{
            "code": "codeRefNotFound", "path": path(&a2), "scope": project(PA)["scope"],
            "id": A2, "title": "Snapshot flag", "index": untouched + 2, "result": result,
        }]);
        assert_eq!(got["problems"], want, "{result}");
        assert_eq!(got["more"], 0);
        let mut without = params;
        without["draft"]["codeRefs"]
            .as_array_mut()
            .expect("refs")
            .remove(untouched + 2);
        a.ok("edit", on(&w.live(), without)).await;
        let back = edited(&tree_at(&w, &w.live()), &a2, &|n| n.code_refs.truncate(2));
        a.ok("edit", on(&w.live(), back)).await;
        for call in real.take() {
            assert!(
                !call.holds(&t.node(&a2).code_refs[0].path),
                "an old one was looked up"
            );
        }
    }
    w.stop().await;
}

/// T-M4-152: with no secret to look for, a problem names the memory without its title.
#[tokio::test(flavor = "multi_thread")]
async fn t152_no_title_with_no_secrets() {
    if !alone("o_refs::t152_no_title_with_no_secrets", &[]) {
        return;
    }
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let (w, _fake, _main) = with_fake("no-secrets", &mv(), &opts).await;
    let mut a = w.client().await;
    let params = edited(&mv(), &a4(), &|n| {
        n.code_refs = vec![CodeRef {
            path: "src/none.rs".to_owned(),
            ..there()
        }];
    });
    let key = canary_key();
    for (label, key) in [("none", None), ("a key", Some(key.as_str()))] {
        set_key(&w, &keys, key);
        let got = a.no("edit", on(&w.live(), params.clone())).await;
        let mut want = json!([{
            "code": "codeRefNotFound", "path": path(&a4()), "scope": project(PA)["scope"],
            "id": A4, "index": 0, "result": "pathMissing",
        }]);
        if key.is_some() {
            want[0]["title"] = json!("CI refuses snapshots");
        }
        assert_eq!(got["reason"], "checkFailed", "{label}: {got}");
        assert_eq!(got["problems"], want, "{label}");
    }
    w.stop().await;
}

/// T-M4-143: no lock of memory's is held while a checkout or the key store is read.
#[tokio::test(flavor = "multi_thread")]
async fn t143_nothing_slow_under_the_lock() {
    let opts = Opts::default();
    let opts = Opts {
        keys: Keys {
            steps: opts.steps.clone(),
            ..Keys::default()
        },
        ..opts
    };
    let (w, fake, _main) = with_fake("locks", &mv(), &opts).await;
    let steps = w.steps.clone();
    fake.script(move |_, _| {
        steps.pass("checkout");
        None
    });
    let mut a = w.client().await;
    let mut node = mv().node(&a4());
    node.title = "Fresh".to_owned();
    node.code_refs = vec![there()];
    let quiet = |w: &W, from: usize, what: &str, writes: bool| {
        let log = w.steps.log().split_off(from);
        let slow = |step: &String| step == "checkout" || step == "key";
        let last = log
            .iter()
            .rposition(slow)
            .unwrap_or_else(|| panic!("{what}: {log:?}"));
        let first = log.iter().position(|step| step.starts_with("repo "));
        assert_eq!(first.is_some(), writes, "{what}: {log:?}");
        assert!(first.is_none_or(|first| last < first), "{what}: {log:?}");
        assert!(log.iter().any(|step| step == "checkout"), "{what}: {log:?}");
    };
    let from = w.steps.log().len();
    a.ok("create", on(&w.live(), create_params("PA", "root", &node)))
        .await;
    quiet(&w, from, "create", true);
    let from = w.steps.log().len();
    let edit = edited(&tree_at(&w, &w.live()), &a4(), &|n| {
        n.code_refs.push(there());
    });
    a.ok("edit", on(&w.live(), edit)).await;
    quiet(&w, from, "edit", true);
    let last = w.live();
    let from = w.steps.log().len();
    a.ok("checkCodeRefs", check(&last, None, "x")).await;
    a.ok("checkCodeRefs", check(&last, Some(A4), "x")).await;
    head(&mut a, PA).await;
    quiet(&w, from, "the checks", false);

    let t = tree_at(&w, &last);
    let new = t.with(|t| t.edit(&format!("PA/nodes/{A1}"), |n| n.code_refs.push(there())));
    let live = w.outside(&t, &new);
    let shown = json!({ "live": { "kind": "at", "commit": live.to_string() }, "last": last });
    a.ok("getStatus", json!({})).await;
    let mut asked = shown.clone();
    asked["checkId"] = json!("x");
    let from = w.steps.log().len();
    assert_eq!(a.ok("checkOutside", asked).await["problems"], json!([]));
    quiet(&w, from, "checkOutside", false);
    let from = w.steps.log().len();
    a.ok("acknowledge", shown).await;
    quiet(&w, from, "acknowledge", true);
    w.stop().await;
}

/// The standard memory with a new reference in PA and in PB, whose folders are these.
fn two_projects(w: &W, one: &Main, two: &Main) {
    record_at(w.lab(), PA, &[&one.c1], &shown(&one.co.dir));
    record_at(w.lab(), PB, &[&two.c1], &shown(&two.co.dir));
}

/// T-M4-142: each project is looked up once for a request, and again for the next.
#[tokio::test(flavor = "multi_thread")]
async fn t142_once_a_project() {
    let (w, fake, one) = with_fake("once", &mv(), &Opts::default()).await;
    let two = Main::new("once-two");
    two_projects(&w, &one, &two);
    let three = || {
        vec![
            there(),
            with_symbol(there(), "one"),
            with_symbol(there(), "two"),
        ]
    };
    let new = mv().with(|t| {
        t.edit(&a4(), |n| n.code_refs = three());
        t.edit(&format!("PB/nodes/{B1}"), |n| n.code_refs = three());
    });
    let last = w.live();
    let live = w.outside(&mv(), &new);
    let mut a = w.client().await;
    a.ok("getStatus", json!({})).await;
    let shown = json!({ "live": { "kind": "at", "commit": live.to_string() }, "last": last, "checkId": "x" });
    for (what, searches) in [("the check", 4), ("the check again", 0)] {
        assert_eq!(
            a.ok("checkOutside", shown.clone()).await["problems"],
            json!([])
        );
        assert_eq!(fake.count(Form::V1), 2, "{what}: once for each project");
        assert_eq!(
            fake.count(Form::V2),
            searches,
            "{what}: M2 keeps what it found"
        );
        fake.take();
    }
    a.ok("acknowledge", shown).await;
    assert_eq!(fake.count(Form::V1), 2, "the accept");
    w.stop().await;
}

/// T-M4-28, 142, 153: one limit of 30 seconds for every project of an accept, which then says what it couldn't look up.
#[tokio::test(flavor = "multi_thread")]
async fn t153_one_limit() {
    let (w, fake, one) = with_fake("limit", &mv(), &Opts::default()).await;
    let two = Main::new("limit-two");
    two_projects(&w, &one, &two);
    let words = ["one", "two", "three", "four", "five"];
    let slow = |n: &mut svapna_memory::NodeFile| {
        n.code_refs = words.map(|word| with_symbol(there(), word)).to_vec();
    };
    let new = mv().with(|t| {
        t.edit(&a4(), slow);
        t.edit(&format!("PB/nodes/{B1}"), |n| n.code_refs = vec![there()]);
    });
    let last = w.live();
    let live = w.outside(&mv(), &new);
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    fake.script(move |call, cancel| {
        (call.form == Form::V2)
            .then(|| held.hold(call, cancel))
            .flatten()
    });
    let (mut a, mut b) = (w.client().await, w.client().await);
    a.ok("getStatus", json!({})).await;
    let mut shown = json!({ "live": { "kind": "at", "commit": live.to_string() }, "last": last });
    let begun = Instant::now();
    let accept = a.send("memory.acknowledge", shown.clone()).await;
    shown["checkId"] = json!("x");
    let asked = b.send("memory.checkOutside", shown).await;
    let got = a.answer(accept).await;
    let took = got.at - begun;
    assert!(took >= Duration::from_millis(29_950), "{took:?}");
    assert!(took < Duration::from_secs(35), "{took:?}");
    let got = refusal(&got.line);
    let problems = got["problems"].as_array().expect("problems");
    let seen: Vec<_> = problems
        .iter()
        .map(|p| json!([p["id"], p["index"], p["result"], p["cause"]]))
        .collect();
    let mut want: Vec<_> = (0..5)
        .map(|k| json!([A4, k, "unchecked", "timedOut"]))
        .collect();
    want.push(json!([B1, 0, "unchecked", "gitFailed"]));
    assert_eq!(seen, want, "its folder was never worked out");
    let checked = b.answer(asked).await;
    let took = checked.at - begun;
    assert!(took >= Duration::from_millis(29_950), "{took:?}");
    assert!(took < Duration::from_secs(40), "{took:?}");
    let same = json!({ "problems": got["problems"], "more": got["more"] });
    assert_eq!(
        checked.line["result"], same,
        "what an accept is refused for"
    );
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    w.stop().await;
}

/// T-M4-150: nothing looks at a checkout until someone asks, and an answer changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t150_only_when_asked() {
    let clock = Moved::default();
    let opts = Opts {
        clock: Some(clock.clone()),
        ..Opts::default()
    };
    let (w, fake, _main) = with_fake("asked", &with_refs(vec![at(&c(9), "src/a.rs")]), &opts).await;
    let mut a = w.client().await;
    a.ok("graph", project(PA)).await;
    let before = a.ok("node", with_id(project(PA), A4)).await;
    a.ok("getStatus", json!({})).await;
    let edit = edited(&tree_at(&w, &w.live()), &a4(), &|n| n.title.push('!'));
    a.ok("edit", on(&w.live(), edit)).await;
    for _ in 0..6 {
        look_after(&clock, &w.steps, Duration::from_mins(10)).await;
    }
    assert_eq!(w.steps.count("looked Tidied"), 1);
    assert_eq!(fake.take().len(), 0);
    let node = a.ok("node", with_id(project(PA), A4)).await;
    assert_eq!(node["node"]["codeRefs"], before["node"]["codeRefs"]);
    let files = || {
        let mut files = snap(&w.lab().home);
        files.retain(|name, _| name.starts_with("memory") || name.starts_with("projects"));
        files
    };
    let (told, disk) = (a.statuses().len(), files());
    let got = a.ok("checkCodeRefs", check(&w.live(), None, "x")).await;
    assert_eq!(got["refs"][0]["commitGone"], true, "{got}");
    assert_eq!(fake.count(Form::V1), 1);
    assert!(disk == files(), "the check wrote something");
    assert_eq!(a.ok("node", with_id(project(PA), A4)).await, node);
    assert_eq!(a.statuses().len(), told);
    w.stop().await;
}

/// T-M4-23: a check that waits for git holds up nothing else on its connection.
#[tokio::test(flavor = "multi_thread")]
async fn t23_a_slow_check() {
    let (w, fake, _main) =
        with_fake("slow-check", &with_refs(vec![there()]), &Opts::default()).await;
    let mut a = w.client().await;
    let live = w.live();
    let t = tree_at(&w, &live);
    let mut more = there();
    more.path = "src".to_owned();
    fake.change(|world| world.put(&c(1), "src", crate::fake::Thing::Folder));
    let moved = w.outside(&t, &t.with(|t| t.edit(&a4(), |n| n.code_refs.push(more))));
    a.ok("getStatus", json!({})).await;
    let gate = hold_all(&fake);
    let shown = json!({ "live": { "kind": "at", "commit": moved.to_string() }, "last": live, "checkId": "two" });
    let checks = [
        a.send("memory.checkCodeRefs", check(&live, None, "one"))
            .await,
        a.send("memory.checkOutside", shown).await,
    ];
    until("both wait for git", || gate.held() == 2).await;
    for method in ["chat.list", "daemon.info"] {
        let got = a.call(method, json!({})).await;
        assert_ne!(got["error"]["code"], -32603, "{method}: {got}");
    }
    a.ok("graph", project(PA)).await;
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    assert!(checks.iter().all(|id| a.has(*id).is_none()));
    gate.open();
    for id in checks {
        let got = a.answer(id).await.line;
        assert!(got.get("result").is_some(), "{got}");
    }
    w.stop().await;
}

/// T-M4-11: a daemon that stops ends its checks and refuses new work, and isn't held up by either.
#[tokio::test(flavor = "multi_thread")]
async fn t11_checks_end_with_the_daemon() {
    let (mut w, fake, _main) =
        with_fake("stop-checks", &with_refs(vec![there()]), &Opts::default()).await;
    let mut a = w.client().await;
    let live = w.live();
    let gate = hold_all(&fake);
    a.send("memory.checkCodeRefs", check(&live, None, "one"))
        .await;
    let params = edited(&tree_at(&w, &live), &format!("PA/nodes/{A1}"), &|n| {
        n.code_refs.push(CodeRef {
            path: "src".to_owned(),
            ..there()
        });
    });
    a.send("memory.edit", on(&live, params)).await;
    until("both wait for git", || gate.held() == 2).await;
    let begun = Instant::now();
    w.stopping().await;
    assert!(
        begun.elapsed() < Duration::from_secs(8),
        "{:?}",
        begun.elapsed()
    );
    until("git is stopped", || gate.cancelled() == 2).await;
    gate.open();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(w.live(), live, "the save that was looking wrote nothing");
}
