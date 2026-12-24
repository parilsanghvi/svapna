//! What becomes of a change made outside svapna (OC5, OC6, OP10 to OP14): T-M4-10, 64, 78 to 82, 120 to 124.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_memory::{CodeRef, CommitId, Hash, Kind};

use crate::build::{Files, opens};
use crate::client::{C, assert_bad, refusal};
use crate::fake::Fake;
use crate::fixtures::*;
use crate::g_outside::capped_commit;
use crate::h::{Lab, junction, move_to, put, remove_folder, snap};
use crate::l_actions::{create_params, tree_at};
use crate::n_saves::{on, set_key, there, with_fake, world};
use crate::nodes::{PA, PB, ROOT_USER, with_line};
use crate::w::{Keys, Opts, W, until};

fn a4() -> String {
    format!("PA/nodes/{A4}")
}

/// The change now on `live`, as the app was shown it.
fn seen(w: &W) -> Value {
    let status = serde_json::to_value(w.repo().status().last.map(|last| last.to_string()));
    let mut shown = json!({ "live": { "kind": "at", "commit": w.live() }, "checkId": "x" });
    let last = status.expect("json");
    if !last.is_null() {
        shown["last"] = last;
    }
    shown
}

async fn state(a: &mut C) -> Value {
    a.ok("getStatus", json!({})).await["state"].clone()
}

/// Everything memory has on disk.
fn disk(w: &W) -> std::collections::BTreeMap<String, (String, Vec<u8>)> {
    let mut files = snap(&w.lab().home);
    files.retain(|name, _| name.starts_with("memory"));
    files
}

/// An outside change that is sound.
fn good() -> Files {
    mv().with(|t| {
        t.edit(&a4(), |n| "changed outside\n".clone_into(&mut n.body));
        t.add(
            "PB/nodes/x1x2x3x4",
            m("Outside", Kind::ProjectPointer, Vec::new()),
        );
        t.join("PB/root", opens(["x1x2x3x4"]));
    })
}

/// One with five faults.
fn bad(word: &str) -> Files {
    good().with(|t| {
        t.edit("PB/root", |n| {
            n.links.retain(|link| link.to.as_str() != "x1x2x3x4");
        });
        t.edit(&format!("PA/nodes/{A1}"), |n| {
            n.body = format!("{}\n", "b".repeat(3_000));
        });
        t.edit(&a4(), |n| n.summary = format!("a {word}"));
        t.raw(&format!("user/nodes/{U3}"), "not a memory\n");
        t.edit(&format!("PA/nodes/{A3}"), |n| {
            n.code_refs = vec![CodeRef {
                path: "src/none.rs".to_owned(),
                ..there()
            }];
        });
    })
}

/// T-M4-79, 120: a check says what an accept would be refused for, and moves nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t79_t120_check_then_accept() {
    let word = secret();
    let with_ref = good().with(|t| t.edit(&a4(), |n| n.code_refs = vec![there()]));
    for (label, new) in [("good", good()), ("bad", bad(&word)), ("refs", with_ref)] {
        let keys = Keys::default();
        let opts = Opts {
            keys: keys.clone(),
            ..Opts::default()
        };
        let (w, fake, _main) = with_fake(&format!("accept-{label}"), &mv(), &opts).await;
        set_key(&w, &keys, Some(&word));
        let live = w.outside(&mv(), &new);
        let (mut a, b) = (w.client().await, w.client().await);
        assert_eq!(state(&mut a).await, "held");
        b.state("held").await;
        let told = (a.statuses().len(), b.statuses().len());
        let (before, shown) = (disk(&w), seen(&w));
        let found = a.ok("checkOutside", shown.clone()).await;
        assert!(disk(&w) == before, "{label}: the check moved something");
        assert_eq!((a.statuses().len(), b.statuses().len()), told, "{label}");
        let asked = fake.take();
        assert_eq!(
            asked.is_empty(),
            label == "good",
            "{label}: only new references are looked up"
        );
        let old = &mv().node(&format!("PA/nodes/{A2}")).code_refs[0].path;
        assert!(asked.iter().all(|call| !call.holds(old)), "{label}");
        if label == "bad" {
            let codes: std::collections::BTreeSet<_> = found["problems"]
                .as_array()
                .expect("problems")
                .iter()
                .map(|p| p["code"].as_str().expect("a code").to_owned())
                .collect();
            for code in [
                "orphan",
                "tooLong",
                "secret",
                "notCanonical",
                "codeRefNotFound",
            ] {
                assert!(codes.contains(code), "{code}: {found}");
            }
            assert!(!found.to_string().contains(&word));
            let mut want = found.clone();
            want["reason"] = json!("checkFailed");
            assert_eq!(a.no("acknowledge", shown.clone()).await, want);
            assert_eq!(disk(&w), before);
            assert_eq!(b.statuses().len(), told.1, "nobody is told");
            assert_eq!(a.ok("revert", shown).await["state"], "ok");
            assert_eq!(b.state("ok").await["commit"], json!(w.live()));
        } else {
            assert_eq!(found, json!({ "problems": [], "more": 0 }), "{label}");
            let status = a.ok("acknowledge", shown).await;
            assert_eq!(
                (&status["state"], &status["commit"]),
                (&json!("ok"), &json!(w.live()))
            );
            assert!(tree_at(&w, &w.live()) == new, "{label}");
            let chain = w.lab().hg(&["rev-list", "--first-parent", &w.live()]);
            assert!(
                chain.contains(&live.to_string()) || w.live() == live.to_string(),
                "{chain}"
            );
            assert_eq!(b.state("ok").await, status, "{label}");
        }
        w.stop().await;
    }
}

/// T-M4-120: a change refused for one reason stays held as it was and can still be undone.
#[tokio::test(flavor = "multi_thread")]
async fn t120_refused_accepts() {
    type Break = Box<dyn Fn(&mut Files)>;
    let two = |t: &mut Files| {
        let title = t.node(&format!("PA/nodes/{A1}")).title;
        t.edit(&a4(), |n| n.title = title);
    };
    let rows: [(&str, Break); 6] = [
        (
            "orphan",
            Box::new(|t| {
                t.edit(&format!("PA/nodes/{A1}"), |n| {
                    n.links.retain(|link| link.to.as_str() != A4);
                });
            }),
        ),
        (
            "tooLong",
            Box::new(|t| t.edit(&a4(), |n| n.title = "t".repeat(81))),
        ),
        ("empty", Box::new(|t| t.edit(&a4(), |n| n.summary.clear()))),
        ("duplicateTitle", Box::new(two)),
        (
            "linkTargetMissing",
            Box::new(|t| t.join(&a4(), opens(["x1x2x3x4"]))),
        ),
        (
            "codeRefNotFound",
            Box::new(|t| t.edit(&format!("PB/nodes/{B1}"), |n| n.code_refs = vec![there()])),
        ),
    ];
    let w = W::mv("refusals").await;
    let (mut a, b) = (w.client().await, w.client().await);
    b.status_no(1).await;
    for (code, change) in rows {
        let last = w.live();
        let tree = tree_at(&w, &last);
        w.outside(&tree, &tree.with(|t| change(t)));
        let held = a.ok("getStatus", json!({})).await;
        let told = b.state("held").await;
        assert_eq!(told, held);
        let count = b.statuses().len();
        let got = a.no("acknowledge", seen(&w)).await;
        assert_eq!(got["reason"], "checkFailed", "{code}: {got}");
        let problems = got["problems"].as_array().expect("problems");
        assert!(problems.iter().any(|p| p["code"] == code), "{code}: {got}");
        if code == "codeRefNotFound" {
            assert_eq!(problems[0]["cause"], "noCheckout", "{got}");
        }
        assert_eq!(a.ok("getStatus", json!({})).await, held, "{code}");
        assert_eq!(b.statuses().len(), count, "{code}");
        let back = a.ok("revert", seen(&w)).await;
        assert_eq!(
            (&back["state"], &back["commit"]),
            (&json!("ok"), &json!(last)),
            "{code}"
        );
        b.state("ok").await;
    }
    w.stop().await;
}

/// T-M4-80: a check and an accept stop at the first thing wrong, in one order, before anything later is begun.
#[tokio::test(flavor = "multi_thread")]
async fn t80_the_order() {
    type Row = (&'static str, CommitId, Value);

    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let word = secret();
    let (w, fake, _main) = with_fake("check-order", &mv(), &opts).await;
    let mut a = w.client().await;
    let last = w.head();
    let marked = CodeRef {
        symbol: Some(format!("f{word}")),
        ..there()
    };
    let refs = mv().with(|t| t.edit(&a4(), |n| n.code_refs = vec![there()]));
    let secret_ref = mv().with(|t| t.edit(&a4(), |n| n.code_refs = vec![there(), marked.clone()]));
    let newer = refs.with(|t| t.raw("user/root", with_line(ROOT_USER, "v", "v = 2\n")));
    let mut stray = between(&mv(), &refs);
    stray.push(put_raw("README.md", b"text\n"));
    let unreadable = |what: &str, path: Option<&str>| {
        let mut want = json!({ "reason": "outsideUnreadable", "what": what });
        if let Some(path) = path {
            want["path"] = json!(path);
        }
        want
    };
    let rows: Vec<Row> = vec![
        (
            "newer",
            outside(w.lab(), last, &mv(), &newer),
            json!({ "reason": "outsideNewer", "path": "user/root.md" }),
        ),
        (
            "stray",
            outside_with(w.lab(), last, stray),
            unreadable("invalidPath", Some("README.md")),
        ),
        (
            "capped",
            capped_commit(w.lab(), "entries-100001"),
            json!(null),
        ),
        (
            "no list",
            outside(w.lab(), last, &mv(), &refs),
            json!({ "reason": "secretsUnavailable" }),
        ),
    ];
    keys.break_it(true);
    for (label, commit, want) in rows {
        w.lab().set_live(commit);
        assert_eq!(state(&mut a).await, "held", "{label}");
        let before = keys.count();
        for method in ["checkOutside", "acknowledge"] {
            let reads = keys.count();
            let mut stale = seen(&w);
            stale["live"]["commit"] = json!(last.to_string());
            assert_eq!(
                a.no(method, stale).await["reason"],
                "staleChange",
                "{label} {method}"
            );
            assert_eq!(
                keys.count(),
                reads,
                "{label} {method}: a key was read for a stale card"
            );
            let got = a.no(method, seen(&w)).await;
            if want.is_null() {
                assert_eq!(
                    (&got["reason"], &got["what"]),
                    (&json!("outsideUnreadable"), &json!("tooLarge")),
                    "{method}: {got}"
                );
            } else {
                assert_eq!(got, want, "{label} {method}");
            }
        }
        let more = if label == "no list" { 2 } else { 0 };
        assert_eq!(keys.count(), before + more, "{label}");
        assert_eq!(fake.take().len(), 0, "{label}");
        assert_eq!(state(&mut a).await, "held", "{label}");
    }
    keys.break_it(false);
    set_key(&w, &keys, Some(&word));
    w.lab().set_live(outside(w.lab(), last, &mv(), &secret_ref));
    assert_eq!(state(&mut a).await, "held");
    let found = a.ok("checkOutside", seen(&w)).await;
    let problems = found["problems"].as_array().expect("problems");
    assert_eq!(problems.len(), 1, "{found}");
    let problem = &problems[0];
    assert_eq!(
        (&problem["code"], &problem["name"], &problem["index"]),
        (&json!("secret"), &json!("svapna key"), &json!(1))
    );
    let got = a.no("acknowledge", seen(&w)).await;
    assert_eq!(
        (&got["reason"], &got["problems"]),
        (&json!("checkFailed"), &found["problems"])
    );
    let asked = fake.take();
    assert!(!asked.is_empty() && asked.iter().all(|call| !call.holds(&word)));
    assert_eq!(state(&mut a).await, "held");
    w.stop().await;
}

/// T-M4-81: a check that takes long holds up nobody, ends when memory gives the object up, and can be cancelled.
#[tokio::test(flavor = "multi_thread")]
async fn t81_a_long_check() {
    let lab = trusted("long-check", &mv());
    let spy = lab.spy();
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    let w = W::on(lab, &opts).await;
    let live = w.outside(&mv(), &good());
    let (mut a, mut b) = (w.client().await, w.client().await);
    b.ok("graph", project(PA)).await;
    assert_eq!(state(&mut a).await, "held");
    let held = spy.hold(w.lab().id_at(live, &path("PB/nodes/x1x2x3x4")));
    let steps = w.steps.log().len();
    let begun = Instant::now();
    let slow = a.send("memory.checkOutside", seen(&w)).await;
    held.wait();
    b.ok("graph", project(PA)).await;
    let chats = b.call("chat.list", json!({})).await;
    assert!(chats.get("result").is_some(), "{chats}");
    assert!(begun.elapsed() < Duration::from_secs(8));
    let got = a.answer(slow).await;
    let want =
        json!({ "reason": "outsideUnreadable", "what": "path", "path": path("PB/nodes/x1x2x3x4") });
    assert_eq!(refusal(&got.line), want);
    let took = got.at - begun;
    assert!(
        took >= Duration::from_secs(19) && took < Duration::from_secs(40),
        "{took:?}"
    );
    let slow = a.send("memory.checkOutside", seen(&w)).await;
    w.steps.seen("called memory.checkOutside", 2).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        a.ok("cancelCheck", json!({ "checkId": "x" })).await,
        json!({})
    );
    assert_eq!(
        refusal(&a.answer(slow).await.line),
        json!({ "reason": "cancelled" })
    );
    let log = w.steps.log().split_off(steps);
    assert!(!log.iter().any(|step| step.starts_with("repo ")), "{log:?}");
    held.release();
    assert_eq!(a.ok("checkOutside", seen(&w)).await["problems"], json!([]));
    w.stop().await;
}

/// T-M4-82: with nothing accepted yet no reference is new, so none is looked up.
#[tokio::test(flavor = "multi_thread")]
async fn t82_nothing_accepted_yet() {
    let tree = mv().with(|t| t.edit(&a4(), |n| n.code_refs = vec![there()]));
    let lab = unrecorded("first-accept", &tree);
    let w = W::on(lab, &Opts::default()).await;
    let fake = Fake::new(world());
    w.daemon().memory_checkouts(fake.clone());
    let mut a = w.client().await;
    assert_eq!(state(&mut a).await, "held");
    assert_eq!(
        a.ok("checkOutside", seen(&w)).await,
        json!({ "problems": [], "more": 0 })
    );
    let got = a.no("revert", seen(&w)).await;
    assert_eq!(got["reason"], "noLast", "{got}");
    let status = a.ok("acknowledge", seen(&w)).await;
    assert_eq!(
        (&status["state"], &status["commit"]),
        (&json!("ok"), &json!(w.live()))
    );
    assert_eq!(fake.take().len(), 0);
    a.ok("graph", project(PA)).await;
    w.stop().await;
}

/// Puts one of the broken changes on `live`.
fn break_live(lab: &Lab, label: &str) {
    let last = lab.mem.commit;
    match label {
        "good" => drop(outside(lab, last, &mv(), &good())),
        "bad" => drop(outside(lab, last, &mv(), &bad(&secret()))),
        "newer" => {
            let new = mv().with(|t| t.raw("user/root", with_line(ROOT_USER, "v", "v = 2\n")));
            outside(lab, last, &mv(), &new);
        }
        "hostile" => {
            let blob = lab.object("blob", b"x\n");
            let inner = lab.raw_tree(&[("100755", b"..", blob), ("120000", b"link", blob)]);
            let tree = lab.raw_tree(&[("40000", b".git", inner), ("160000", b"module", blob)]);
            lab.set_live(lab.raw_commit(tree, &[last], b"hostile\n"));
        }
        "no-tree" => {
            let gone = Hash::parse(&"ab".repeat(32)).expect("an id");
            lab.set_live(lab.raw_commit(gone, &[last], b"no tree\n"));
        }
        "absent" => std::fs::remove_file(lab.live_file()).expect("remove"),
        _ => put(&lab.live_file(), "ref: refs/heads/other\n"),
    }
}

/// T-M4-121: an undo works however broken the change is, and needs no key, folder or check.
#[tokio::test(flavor = "multi_thread")]
async fn t121_undo_anything() {
    for label in [
        "good", "bad", "newer", "hostile", "no-tree", "absent", "foreign",
    ] {
        let keys = Keys::default();
        let opts = Opts {
            keys: keys.clone(),
            ..Opts::default()
        };
        let (w, fake, main) = with_fake(&format!("undo-{label}"), &mv(), &opts).await;
        remove_folder(&main.co.dir.join(".git"));
        keys.break_it(true);
        let last = w.live();
        break_live(w.lab(), label);
        let mut a = w.client().await;
        assert_eq!(state(&mut a).await, "held", "{label}");
        let at_commit = !matches!(label, "absent" | "foreign");
        let mut shown = json!({ "live": { "kind": label }, "last": last });
        if at_commit {
            shown = seen(&w);
        } else {
            for method in ["acknowledge", "checkOutside"] {
                let mut params = shown.clone();
                params["checkId"] = json!("x");
                let got = a.no(method, params).await;
                assert_eq!(
                    got,
                    json!({ "reason": "outsideUnreadable", "what": "live" }),
                    "{label} {method}"
                );
            }
        }
        let outside = shown["live"]["commit"].clone();
        let status = a.ok("revert", shown).await;
        assert_eq!(
            (&status["state"], &status["commit"]),
            (&json!("ok"), &json!(last)),
            "{label}"
        );
        assert_eq!(w.live(), last, "{label}");
        assert_eq!((keys.count(), fake.take().len()), (0, 0), "{label}");
        if at_commit {
            let refs = w
                .lab()
                .hg(&["for-each-ref", "--format=%(refname) %(objectname)"]);
            let kept = refs.lines().any(|line| {
                line.starts_with("refs/svapna/rejected/")
                    && line.ends_with(outside.as_str().expect("a commit"))
            });
            assert!(kept, "{label}: {refs}");
        }
        a.ok("graph", project(PA)).await;
        w.stop().await;
    }

    let w = W::on(unrecorded("undo-held0", &mv()), &Opts::default()).await;
    let mut a = w.client().await;
    let status = a.ok("getStatus", json!({})).await;
    let got = a.no("revert", seen(&w)).await;
    assert_eq!(got, json!({ "reason": "noLast", "status": status }));
    w.stop().await;
}

/// T-M4-122: a card that shows an earlier hold on the same commit moves nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t122_put_back() {
    let w = W::mv("put-back").await;
    let (mut a, mut b) = (w.client().await, w.client().await);
    let x = w.outside(&mv(), &good());
    let old_card = seen(&w);
    assert_eq!(state(&mut a).await, "held");
    b.ok("acknowledge", old_card.clone()).await;
    let second = w.live();
    assert_ne!(second, x.to_string(), "the accept is a commit of its own");
    w.lab().set_live(x);
    let status = a.ok("getStatus", json!({})).await;
    assert_eq!(
        (&status["commit"], &status["live"]["commit"]),
        (&json!(second), &json!(x.to_string()))
    );
    for method in ["revert", "acknowledge", "checkOutside"] {
        let got = a.no(method, old_card.clone()).await;
        assert_eq!(
            got,
            json!({ "reason": "staleChange", "status": status }),
            "{method}"
        );
    }
    assert_eq!(
        (w.live(), w.head().to_string()),
        (x.to_string(), second.clone())
    );
    assert_eq!(a.ok("revert", seen(&w)).await["commit"], json!(second));
    w.lab().set_live(x);
    assert_eq!(state(&mut a).await, "held");
    assert_eq!(a.ok("acknowledge", seen(&w)).await["state"], "ok");
    w.stop().await;
}

/// T-M4-122: two windows press at once: one of them moves memory, once.
#[tokio::test(flavor = "multi_thread")]
async fn t122_two_windows_at_once() {
    let w = W::mv("both-press").await;
    let mut two = [w.client().await, w.client().await];
    let mut wins = [0, 0];
    for round in 0..52 {
        let (one, other) = [
            ("acknowledge", "revert"),
            ("acknowledge", "acknowledge"),
            ("revert", "revert"),
            ("revert", "acknowledge"),
        ][round % 4];
        let last = w.live();
        let tree = tree_at(&w, &last);
        let new = tree.with(|t| t.edit(&a4(), |n| n.body = format!("round {round}\n")));
        let x = w.outside(&tree, &new).to_string();
        assert_eq!(state(&mut two[0]).await, "held");
        let shown = seen(&w);
        let first = two[0].send(&format!("memory.{one}"), shown.clone()).await;
        let second = two[1].send(&format!("memory.{other}"), shown).await;
        let answers = [
            two[0].answer(first).await.line,
            two[1].answer(second).await.line,
        ];
        let won = usize::from(answers[0].get("result").is_none());
        wins[won] += 1;
        let done = &answers[won]["result"];
        assert_eq!(
            (&done["state"], &done["commit"]),
            (&json!("ok"), &json!(w.live())),
            "{answers:?}"
        );
        let refused = refusal(&answers[1 - won]);
        assert!(
            refused["reason"] == "notHeld" || refused["reason"] == "staleChange",
            "{refused}"
        );
        if [one, other][won] == "revert" {
            assert_eq!(w.live(), last);
        } else {
            let between = w
                .lab()
                .hg(&["rev-list", "--count", &format!("{x}..{}", w.live())]);
            assert_eq!(between.trim(), "1", "round {round}: one accept");
        }
    }
    assert_eq!(wins[0] + wins[1], 52);
    w.stop().await;
}

/// T-M4-123: memory starts fresh only from the state the user was shown, and the old one is set aside.
#[tokio::test(flavor = "multi_thread")]
async fn t123_start_fresh() {
    type Break = fn(&Lab);
    let rows: [(&str, Break); 6] = [
        ("repoMissing", |lab| {
            remove_folder(&lab.repo());
        }),
        ("guardFailed", |lab| {
            put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n");
        }),
        ("newerFormat", |lab| {
            put(&lab.home.join("memory.state.json"), "{\"v\":2,\"x\":1}\n");
        }),
        ("corruptObject", |lab| {
            let good = lab.id_at(lab.mem.commit, &path(&format!("PA/nodes/{A4}")));
            lab.put_in_place_of(good, lab.object("blob", b"other"));
        }),
        ("startCheckFailed", |lab| {
            let new =
                mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.title = "t".repeat(81)));
            record(lab, Some(outside(lab, lab.mem.commit, &mv(), &new)));
        }),
        ("held", |lab| {
            std::fs::remove_file(lab.home.join("memory.state.json")).expect("remove");
        }),
    ];
    for (label, change) in rows {
        let lab = trusted(&format!("fresh-{label}"), &mv());
        let old = lab.mem.commit.to_string();
        change(&lab);
        let w = W::on(lab, &Opts::default()).await;
        let (mut a, b) = (w.client().await, w.client().await);
        let status = a.ok("getStatus", json!({})).await;
        assert_eq!(status["canStartFresh"], true, "{label}: {status}");
        let right = if label == "held" {
            json!({ "state": "held" })
        } else {
            assert_eq!(status["reason"]["kind"], label, "{status}");
            json!({ "state": "unavailable", "reasonKind": label })
        };
        let mut wrong = vec![
            json!({ "state": "ok" }),
            json!({ "state": "unavailable", "reasonKind": "ioFailed" }),
        ];
        if label != "held" {
            wrong.extend([
                json!({ "state": "unavailable" }),
                json!({ "state": "held" }),
            ]);
        }
        let before = disk(&w);
        for seen in wrong {
            let got = a.no("startFresh", json!({ "seen": seen })).await;
            assert_eq!(
                got,
                json!({ "reason": "notAllowed", "status": status }),
                "{label} {seen}"
            );
        }
        assert!(disk(&w) == before, "{label}: something was moved");
        let fresh = a.ok("startFresh", json!({ "seen": right })).await;
        assert_eq!(
            (&fresh["state"], &fresh["commit"]),
            (&json!("ok"), &json!(w.live())),
            "{label}"
        );
        assert_eq!(b.state("ok").await, fresh, "{label}");
        let aside = std::fs::read_dir(&w.lab().home).expect("home").flatten();
        let aside = aside.filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("memory.broken-")
        });
        assert_eq!(aside.count(), 1, "{label}");
        let graph = a.ok("graph", project(PB)).await;
        assert_eq!(graph["items"], json!([]), "{label}");
        let mut version = with_id(project(PA), A4);
        version["commit"] = json!(old);
        let got = a.no("version", version).await;
        assert!(
            got["reason"] == "unknownVersion" || got["reason"] == "unknownMemory",
            "{label}: {got}"
        );
        let node = m("Fresh", Kind::ProjectConvention, Vec::new());
        let params = create_params("PA", "root", &node);
        let got = a.no("create", on(&old, params.clone())).await;
        assert_eq!(
            got,
            json!({ "reason": "staleBase", "commit": w.live() }),
            "{label}"
        );
        a.ok("create", on(&w.live(), params)).await;
        w.stop().await;
    }

    let w = W::mv("fresh-recovered").await;
    let head = w.lab().repo().join("HEAD");
    let away = w.lab().repo().join("HEAD.away");
    move_to(&head, &away);
    let mut a = w.client().await;
    let status = a.ok("recheck", json!({})).await;
    assert_eq!(status["state"], "unavailable", "{status}");
    let seen =
        json!({ "seen": { "state": "unavailable", "reasonKind": status["reason"]["kind"] } });
    move_to(&away, &head);
    assert_eq!(a.ok("recheck", json!({})).await["state"], "ok");
    let got = a.no("startFresh", seen).await;
    assert_eq!(
        (&got["reason"], &got["status"]["state"]),
        (&json!("notAllowed"), &json!("ok"))
    );
    assert!(tree_at(&w, &w.live()) == mv());
    w.stop().await;
}

/// T-M4-123: what was found may change after the app's status; its kind alone must be right.
#[tokio::test(flavor = "multi_thread")]
async fn t123_what_was_found_is_not_asked() {
    for (label, second) in [("path", "shallow"), ("found", "objects/zz")] {
        let w = W::mv(&format!("fresh-{label}")).await;
        let (mut a, mut b) = (w.client().await, w.client().await);
        let first = w.lab().repo().join("commondir");
        put(&first, "x");
        let shown = a.ok("recheck", json!({})).await;
        let seen = json!({ "state": "unavailable", "reasonKind": shown["reason"]["kind"] });
        std::fs::remove_file(first).expect("the plant");
        let second = w.lab().repo().join(second);
        if label == "found" {
            junction(&second, &w.lab().victim());
        } else {
            put(&second, "x");
        }
        let now = b.ok("recheck", json!({})).await;
        assert_ne!(now["reason"]["path"], shown["reason"]["path"], "{label}");
        let same = now["reason"]["found"] == shown["reason"]["found"];
        assert_eq!(same, label == "path", "{label}");
        let fresh = a.ok("startFresh", json!({ "seen": seen })).await;
        assert_eq!(fresh["state"], "ok", "{label}");
        w.stop().await;
    }
}

/// T-M4-124: checking again finds what has been put right, and says the same as before when nothing was.
#[tokio::test(flavor = "multi_thread")]
async fn t124_check_again() {
    let w = W::mv("again").await;
    let live = w.live();
    let (mut a, b) = (w.client().await, w.client().await);
    b.status_no(1).await;
    let plant = w.lab().repo().join("commondir");
    put(&plant, "..\n");
    let broken = a.ok("recheck", json!({})).await;
    assert_eq!(
        broken["reason"],
        json!({
            "kind": "guardFailed", "check": "3", "found": "extra",
            "path": crate::e_status::at(w.lab(), "commondir"),
        })
    );
    assert_eq!(b.status_no(2).await, broken);
    assert_eq!(
        a.ok("recheck", json!({})).await,
        broken,
        "it is still there"
    );
    std::fs::remove_file(&plant).expect("remove");
    let ok = a.ok("recheck", json!({})).await;
    assert_eq!((&ok["state"], &ok["commit"]), (&json!("ok"), &json!(live)));
    assert_eq!(b.state("ok").await, ok);
    assert_eq!(a.ok("recheck", json!({})).await, ok);
    let first = w.outside(&mv(), &good());
    let held = a.ok("recheck", json!({})).await;
    assert_eq!(
        held["live"]["commit"],
        json!(first.to_string()),
        "live is read again"
    );
    assert_eq!(b.state("held").await, held);
    let next = w.outside(&mv(), &mv().with(|t| t.edit(&a4(), |n| n.pinned = true)));
    let moved = a.ok("recheck", json!({})).await;
    assert_eq!(moved["live"]["commit"], json!(next.to_string()));
    assert_eq!(w.head().to_string(), live, "no commit is made");
    w.stop().await;

    let lab = trusted("again-tree", &mv());
    let new = mv().with(|t| t.edit(&a4(), |n| n.title = "t".repeat(81)));
    record(&lab, Some(outside(&lab, lab.mem.commit, &mv(), &new)));
    let w = W::on(lab, &Opts::default()).await;
    let mut a = w.client().await;
    let status = a.ok("getStatus", json!({})).await;
    assert_eq!(status["reason"]["kind"], "startCheckFailed");
    assert_eq!(a.ok("recheck", json!({})).await, status);
    w.stop().await;
}

/// T-M4-10: git is looked for again only when memory had none it could use, and code references are then read with the one found.
#[tokio::test(flavor = "multi_thread")]
async fn t10_looking_for_git_again() {
    let main = crate::co::Main::new("git-again-co");
    let head = json!({ "projectId": PA });
    let there = json!({ "branch": "main", "commit": main.c1 });
    for label in ["gitMissing", "gitTooOld"] {
        let lab = trusted(label, &mv());
        record_at(&lab, PA, &[&main.c1], &main.co.dir.display().to_string());
        let spy = lab.spy();
        spy.rule("version", json!("git version 2.45.1.windows.1"));
        let opts = Opts {
            git: (label == "gitTooOld").then(|| spy.located()),
            ..Opts::default()
        };
        let w = W::on(lab, &opts).await;
        let mut a = w.client().await;
        assert_eq!(a.ok("getStatus", json!({})).await["reason"]["kind"], label);
        let got = a.no("head", head.clone()).await;
        assert_eq!(got, json!({ "reason": "noHead", "cause": label }));
        assert_eq!(a.ok("recheck", json!({})).await["state"], "ok", "{label}");
        spy.forget();
        assert_eq!(a.ok("head", head.clone()).await, there, "{label}");
        let node = m("Fresh", Kind::ProjectConvention, Vec::new());
        a.ok("create", on(&w.live(), create_params("PA", "root", &node)))
            .await;
        assert_eq!(
            spy.started().len(),
            0,
            "{label}: the old one is used no more"
        );
        w.stop().await;
    }

    let lab = trusted("git-kept", &mv());
    record_at(&lab, PA, &[&main.c1], &main.co.dir.display().to_string());
    let spy = lab.spy();
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    let w = W::on(lab, &opts).await;
    let mut a = w.client().await;
    let plant = w.lab().repo().join("commondir");
    let kept = |what: &str| {
        assert!(
            !spy.started().is_empty(),
            "{what}: memory's git was changed"
        );
        spy.forget();
    };
    kept("the start");
    a.ok("recheck", json!({})).await;
    a.ok("head", head.clone()).await;
    kept("while ok");
    put(&plant, "..\n");
    a.ok("recheck", json!({})).await;
    std::fs::remove_file(&plant).expect("remove");
    a.ok("recheck", json!({})).await;
    spy.forget();
    assert_eq!(a.ok("head", head).await, there);
    kept("after guardFailed");
    w.outside(&mv(), &good());
    a.ok("recheck", json!({})).await;
    spy.forget();
    a.ok("revert", seen(&w)).await;
    kept("after a hold");
    w.stop().await;
}

/// T-M4-64, 78: a check, an accept and an undo are for the change the user was shown, and for nothing else.
#[tokio::test(flavor = "multi_thread")]
async fn t64_t78_the_change_shown() {
    const METHODS: [&str; 3] = ["checkOutside", "acknowledge", "revert"];
    let keys = Keys::default();
    let opts = Opts {
        keys: keys.clone(),
        ..Opts::default()
    };
    let (w, fake, _main) = with_fake("shown-writes", &mv(), &opts).await;
    let (mut a, b) = (w.client().await, w.client().await);
    let first = w.live();
    let edit = json!({ "scope": project(PA)["scope"], "id": A2, "pinned": true });
    a.ok("pin", on(&first, edit)).await;
    let last = w.head();
    let tree = tree_at(&w, &w.live());
    let new = tree.with(|t| t.edit(&a4(), |n| n.pinned = true));
    let not_held = |got: &Value, state: &str| {
        assert_eq!(
            (&got["reason"], &got["status"]["state"]),
            (&json!("notHeld"), &json!(state)),
            "{got}"
        );
    };
    for method in METHODS {
        not_held(&a.no(method, seen(&w)).await, "ok");
    }
    let x = w.outside(&tree, &new);
    let right = seen(&w);
    for method in METHODS {
        w.lab().set_live(x);
        assert_eq!(state(&mut a).await, "held");
        b.state("held").await;
        w.lab().set_live(last);
        not_held(&a.no(method, right.clone()).await, "ok");
        b.state("ok").await;
    }
    w.lab().set_live(x);
    let status = a.ok("getStatus", json!({})).await;
    let with = |key: &str, value: Value| {
        let mut params = right.clone();
        params[key] = value;
        params
    };
    let mut no_last = right.clone();
    no_last.as_object_mut().expect("params").remove("last");
    let (before, reads) = (disk(&w), keys.count());
    for (what, params) in [
        (
            "another live",
            with("live", json!({ "kind": "at", "commit": first })),
        ),
        ("another last", with("last", json!(first))),
        ("no last", no_last),
        ("absent", with("live", json!({ "kind": "absent" }))),
        ("foreign", with("live", json!({ "kind": "foreign" }))),
    ] {
        for method in METHODS {
            let got = a.no(method, params.clone()).await;
            assert_eq!(
                got,
                json!({ "reason": "staleChange", "status": status }),
                "{method}: {what}"
            );
        }
    }
    let mut no_live = right.clone();
    no_live.as_object_mut().expect("params").remove("live");
    for method in METHODS {
        assert_bad(
            method,
            &a.call(&format!("memory.{method}"), no_live.clone()).await,
        );
    }
    assert_eq!(disk(&w), before);
    assert_eq!((keys.count(), fake.take().len()), (reads, 0));
    let y = w.outside(
        &tree,
        &tree.with(|t| t.edit(&format!("PA/nodes/{A3}"), |n| n.pinned = true)),
    );
    let got = a.no("checkOutside", right).await;
    assert_eq!(
        (&got["reason"], &got["status"]["live"]["commit"]),
        (&json!("staleChange"), &json!(y.to_string()))
    );
    assert_eq!(
        b.state("held").await["live"]["commit"],
        json!(y.to_string())
    );
    a.ok("checkOutside", seen(&w)).await;
    w.stop().await;

    let w = W::on(unrecorded("shown-held0", &mv()), &Opts::default()).await;
    let mut a = w.client().await;
    let status = a.ok("getStatus", json!({})).await;
    let mut given = seen(&w);
    given["last"] = json!(w.live());
    for method in METHODS {
        let got = a.no(method, given.clone()).await;
        assert_eq!(
            got,
            json!({ "reason": "staleChange", "status": status }),
            "{method}"
        );
    }
    w.stop().await;

    let gone = trusted("shown-gone", &mv());
    remove_folder(&gone.repo());
    let w = W::on(gone, &Opts::default()).await;
    let mut a = w.client().await;
    let shown = json!({ "live": { "kind": "at", "commit": first }, "last": first, "checkId": "x" });
    not_held(&a.no("checkOutside", shown).await, "unavailable");
    w.stop().await;

    let lab = trusted("shown-starting", &mv());
    let bad = outside(&lab, lab.mem.commit, &mv(), &good());
    let shown = json!({ "live": { "kind": "at", "commit": bad.to_string() }, "last": lab.mem.commit.to_string(), "checkId": "x" });
    let spy = lab.spy();
    let slow = spy.hold(lab.id_at(lab.mem.commit, &path(&a4())));
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    let w = W::starting(lab, &opts);
    let mut a = w.client().await;
    slow.wait();
    let id = a.send("memory.checkOutside", shown).await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(a.has(id).is_none(), "it waits for the start");
    slow.release();
    let got = a.answer(id).await.line;
    assert_eq!(got["result"]["problems"], json!([]), "{got}");
    until("held", || w.repo().status().last.is_some()).await;
    w.stop().await;
}
