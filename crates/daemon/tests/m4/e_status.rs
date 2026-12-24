//! Memory's status and who is told of it (ST): T-M4-41 to 43, 45 to 47, 161, 162.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_memory::{Action, Kind, NodeFile};
use svapna_winsys::fsinfo::entry_info;

use crate::build::{Files, nth, opens};
use crate::client::C;
use crate::fixtures::*;
use crate::h::{Lab, junction, move_to, put, remove_folder, wait_until};
use crate::nodes::{PA, ROOT_USER, Rng, with_line};
use crate::w::{Moved, Opts, W, until};

/// The status as `getStatus` and the connection's own notification both give it.
async fn status_of(w: &W) -> Value {
    let mut a = w.client().await;
    let told = a.status_no(1).await;
    let asked = a.ok("getStatus", json!({})).await;
    if told != asked {
        assert_ne!(told["state"], "unavailable");
        assert_eq!(a.status_no(2).await, asked);
    }
    asked
}

fn unavailable(lab: &Lab, reason: &Value) -> Value {
    let kind = reason["kind"].as_str().expect("a kind");
    let git = kind.starts_with("git");
    let mut want = json!({
        "state": "unavailable", "reason": reason,
        "canRevert": false, "canAcknowledge": false, "canStartFresh": !git,
    });
    if !git {
        want["dataFolder"] = json!(lab.home.display().to_string());
    }
    want
}

/// T-M4-41, 42: held in each of its forms.
#[tokio::test(flavor = "multi_thread")]
async fn t41_t42_ok_and_held() {
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    let w = W::mv("held").await;
    let last = w.live();
    let ok = json!({
        "state": "ok", "commit": last,
        "canRevert": false, "canAcknowledge": false, "canStartFresh": false,
    });
    assert_eq!(status_of(&w).await, ok);
    let at = w.outside(&mv(), &new).to_string();
    let held = |live: Value, can: bool| {
        json!({
            "state": "held", "commit": last, "live": live,
            "canRevert": true, "canAcknowledge": can, "canStartFresh": false,
        })
    };
    let live = json!({ "kind": "at", "commit": at });
    assert_eq!(status_of(&w).await, held(live, true));
    std::fs::remove_file(w.lab().live_file()).expect("no live");
    assert_eq!(
        status_of(&w).await,
        held(json!({ "kind": "absent" }), false)
    );
    put(&w.lab().live_file(), "ref: refs/heads/NODE-TEXT\n");
    assert_eq!(
        status_of(&w).await,
        held(json!({ "kind": "foreign" }), false)
    );
    w.stop().await;

    let w = W::on(unrecorded("held0", &mv()), &Opts::default()).await;
    let live = json!({ "kind": "at", "commit": w.live() });
    let want = json!({
        "state": "held", "live": live, "canRevert": false, "canAcknowledge": true,
        "canStartFresh": true, "dataFolder": w.lab().home.display().to_string(),
    });
    assert_eq!(status_of(&w).await, want);
    w.stop().await;
}

/// T-M4-41, 42, 161: unavailable, with what each reason carries.
#[tokio::test(flavor = "multi_thread")]
async fn t41_t42_unavailable() {
    type Break = fn(&Lab);
    let rows: [(&str, Break, Value); 6] = [
        (
            "commondir",
            |lab| put(&lab.repo().join("commondir"), "..\n"),
            json!({ "kind": "guardFailed", "check": "3", "found": "extra" }),
        ),
        (
            "head",
            |lab| put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n"),
            json!({ "kind": "guardFailed", "check": "4" }),
        ),
        (
            "repo-gone",
            |lab| remove_folder(&lab.repo()),
            json!({ "kind": "repoMissing" }),
        ),
        (
            "newer-state",
            |lab| {
                put(&lab.home.join("memory.state.json"), "{\"v\":2,\"x\":1}\n");
            },
            json!({ "kind": "newerFormat", "path": "memory.state.json" }),
        ),
        (
            "corrupt",
            |lab| {
                let live = lab.mem.commit;
                let at = path(&format!("PA/nodes/{A4}"));
                let (good, other) = (lab.id_at(live, &at), lab.object("blob", b"other"));
                lab.put_in_place_of(good, other);
            },
            json!({ "kind": "corruptObject" }),
        ),
        (
            "newer-file",
            |lab| {
                let root = with_line(ROOT_USER, "v", "v = 2\n");
                let changes = vec![put_raw("user/root.md", root.as_bytes())];
                record(lab, Some(outside_with(lab, lab.mem.commit, changes)));
            },
            json!({ "kind": "newerFormat", "path": "user/root.md" }),
        ),
    ];
    for (label, change, mut reason) in rows {
        let lab = trusted(label, &mv());
        change(&lab);
        if reason.get("found").is_some() {
            reason["path"] = json!(at(&lab, "commondir"));
        }
        let w = W::on(lab, &Opts::default()).await;
        let status = status_of(&w).await;
        assert_eq!(status, unavailable(w.lab(), &reason), "{label}");
        w.stop().await;
    }
}

/// An entry of `memory.git` as a status gives it.
pub fn at(lab: &Lab, inside: &str) -> String {
    let path = lab.repo().join(inside.replace('/', "\\"));
    path.to_str().expect("text").to_owned()
}

fn second_link(lab: &Lab, file: &Path) {
    std::fs::create_dir_all(lab.victim()).expect("a folder");
    std::fs::hard_link(file, lab.victim().join("second")).expect("a hard link");
}

fn icacls(dir: &Path, args: &[&str]) {
    let ran = Command::new("icacls").arg(dir).args(args).output();
    let ran = ran.expect("icacls");
    assert!(ran.status.success(), "{ran:?}");
}

/// A file two folders down in `objects`, so that its whole path has `bytes` of text and ends in `end`.
fn deep(lab: &Lab, bytes: usize, end: &str) -> PathBuf {
    let mut dir = lab.repo().join("objects");
    let len = |path: &Path| path.to_str().expect("text").len();
    while bytes - len(&dir) > 200 + end.len() {
        dir.push("d".repeat(99));
    }
    let left = bytes - len(&dir) - 1 - end.len();
    let file = dir.join(format!("{}{end}", "f".repeat(left)));
    assert_eq!(len(&file), bytes);
    file
}

/// T-M4-169: what a guard found reaches every connection, with those fields and no other.
#[tokio::test(flavor = "multi_thread")]
async fn t169_what_a_guard_found() {
    type Break = fn(&Lab) -> Option<(&'static str, String)>;
    let rows: [(&str, &str, Break); 7] = [
        ("extra", "3", |lab| {
            put(&lab.repo().join("commondir"), "..\n");
            Some(("extra", at(lab, "commondir")))
        }),
        ("link", "3", |lab| {
            junction(&lab.repo().join("objects/zz"), &lab.victim());
            Some(("link", at(lab, "objects/zz")))
        }),
        ("shared", "3", |lab| {
            let object = lab.loose(lab.object("blob", b"other"));
            second_link(lab, &object);
            let inside = object.strip_prefix(lab.repo()).expect("inside");
            Some(("shared", at(lab, inside.to_str().expect("text"))))
        }),
        ("check-1", "1", |lab| {
            let tmp = lab.home.join("memory-tmp");
            wait_until("the folder is free", || {
                !tmp.exists() || std::fs::remove_dir_all(&tmp).is_ok()
            });
            junction(&tmp, &lab.victim());
            None
        }),
        ("check-4", "4", |lab| {
            put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n");
            None
        }),
        ("check-5", "5", |lab| {
            std::fs::remove_file(lab.repo().join("config")).expect("config");
            None
        }),
        ("not-listed", "3", |lab| {
            let dir = lab.repo().join("objects\\zz");
            std::fs::create_dir(&dir).expect("mkdir");
            icacls(&dir, &["/deny", "*S-1-1-0:(RD)"]);
            None
        }),
    ];
    for (label, check, plant) in rows {
        let w = W::mv(&format!("found-{label}")).await;
        let (mut a, b) = (w.client().await, w.client().await);
        b.status_no(1).await;
        let mut want = json!({ "kind": "guardFailed", "check": check });
        if let Some((found, path)) = plant(w.lab()) {
            assert!(entry_info(Path::new(&path)).is_ok(), "{label}: {path}");
            want["found"] = json!(found);
            want["path"] = json!(path);
        }
        let status = a.ok("recheck", json!({})).await;
        assert_eq!(status, unavailable(w.lab(), &want), "{label}");
        assert_eq!(a.status_no(2).await, status, "{label}");
        assert_eq!(b.status_no(2).await, status, "{label}");
        let late = w.client().await;
        assert_eq!(late.status_no(1).await, status, "{label}");
        let lab = w.stop().await;
        if label == "not-listed" {
            icacls(&lab.repo().join("objects\\zz"), &["/remove:d", "*S-1-1-0"]);
        }
    }
}

/// T-M4-170: a path is sent up to 1,024 bytes, and one that isn't text with what stands for it; both say so.
#[tokio::test(flavor = "multi_thread")]
async fn t170_long_and_odd_paths() {
    let w = W::mv("paths").await;
    let mut a = w.client().await;
    let lab = w.lab();
    let short = lab.repo().join("objects");
    let odd = |name: &[u16]| short.join(OsString::from_wide(name));
    let three = short
        .join("\u{3042}".repeat(200))
        .join("\u{3042}".repeat(200));
    let not_text = "l".repeat(200);
    let not_text = (0..5).fold(short.clone(), |dir, _| dir.join(&not_text));
    let surrogate = OsString::from_wide(&[0x61, 0xd800, 0x62]);
    let rows: Vec<(&str, PathBuf, Option<usize>)> = vec![
        ("1,024 bytes", deep(lab, 1_024, ""), None),
        ("1,025 bytes", deep(lab, 1_025, ""), Some(1_024)),
        ("two bytes over", deep(lab, 1_025, "\u{e9}"), Some(1_023)),
        (
            "three bytes over",
            deep(lab, 1_026, "\u{3042}"),
            Some(1_023),
        ),
        (
            "four bytes over",
            deep(lab, 1_027, "\u{1f600}"),
            Some(1_023),
        ),
        ("three bytes at the end", deep(lab, 1_024, "\u{3042}"), None),
        ("three-byte letters", three, Some(0)),
        ("a real U+FFFD", short.join("a\u{fffd}b"), None),
        ("marks", short.join("a\u{202e}b\u{200b}ce\u{301}"), None),
        ("a surrogate", odd(&[0x61, 0xd800, 0x62]), Some(0)),
        ("long, with a surrogate", not_text.join(surrogate), Some(0)),
    ];
    for (label, file, cut) in rows {
        put(&file, "x");
        second_link(lab, &file);
        let status = a.ok("recheck", json!({})).await;
        let reason = &status["reason"];
        assert_eq!(reason["found"], "shared", "{label}: {status}");
        let sent = reason["path"].as_str().expect("a path");
        let whole = file.to_string_lossy();
        assert_eq!(
            reason.get("pathCut"),
            cut.map(|_| &json!(true)),
            "{label}: {sent}"
        );
        match cut {
            None => assert_eq!(sent, whole, "{label}"),
            Some(0) => {
                assert!(whole.starts_with(sent), "{label}: {sent}");
                let left = whole.len() - sent.len();
                assert!(
                    left == 0 || (1_021..=1_024).contains(&sent.len()),
                    "{label}"
                );
            }
            Some(bytes) => assert_eq!(sent, &whole[..bytes], "{label}"),
        }
        std::fs::remove_file(lab.victim().join("second")).expect("the second link");
        std::fs::remove_file(&file).expect("the file");
        assert_eq!(a.ok("recheck", json!({})).await["state"], "ok", "{label}");
    }
    w.stop().await;
}

/// T-M4-43: another word or another path alone is a change that every connection is told of.
#[tokio::test(flavor = "multi_thread")]
async fn t43_what_was_found_changes() {
    let w = W::mv("found-changes").await;
    let (mut a, b) = (w.client().await, w.client().await);
    b.status_no(1).await;
    let (first, second) = (at(w.lab(), "commondir"), at(w.lab(), "shallow"));
    put(Path::new(&first), "x");
    let mut seen = 2;
    let mut told = async |found: &str, path: &str| {
        let status = a.ok("recheck", json!({})).await;
        assert_eq!(status["reason"]["found"], found, "{status}");
        assert_eq!(status["reason"]["path"], path, "{status}");
        assert_eq!(b.status_no(seen).await, status);
        assert_eq!(a.ok("recheck", json!({})).await, status, "the same again");
        seen += 1;
    };
    told("extra", &first).await;
    move_to(Path::new(&first), Path::new(&second));
    told("extra", &second).await;
    std::fs::remove_file(&second).expect("the plant");
    junction(Path::new(&second), &w.lab().victim());
    told("link", &second).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(b.statuses().len(), 4, "one for each change");
    w.stop().await;
}

/// The start check's problems on this tree, whole.
async fn start_problems(label: &str, tree: &Files) -> Value {
    let w = W::on(trusted(label, tree), &Opts::default()).await;
    let status = status_of(&w).await;
    let reason = status["reason"].clone();
    assert_eq!(status, unavailable(w.lab(), &reason), "{label}");
    assert_eq!(reason["kind"], "startCheckFailed", "{label}: {status}");
    w.stop().await;
    let problems = reason["problems"].as_array().expect("problems");
    assert!(
        problems.iter().all(|p| p.get("title").is_none()),
        "{label}: a title was sent"
    );
    reason
}

fn only(label: &str, reason: &Value) -> Value {
    let problems = reason["problems"].as_array().expect("problems");
    assert_eq!(problems.len(), 1, "{label}: {problems:?}");
    assert_eq!(reason["more"], 0, "{label}");
    problems[0].clone()
}

/// T-M4-161: the start check's problems keep every detail under its own name.
#[tokio::test(flavor = "multi_thread")]
async fn t161_problems_on_the_wire() {
    let a4 = format!("PA/nodes/{A4}");
    let at = |of: &str| json!({ "path": path(of) });
    let edit = |change: &dyn Fn(&mut NodeFile)| mv().with(|t| t.edit(&a4, |n| change(n)));
    let long = "x".repeat(81);
    let rows: Vec<(&str, Files, &str, Value)> = vec![
        (
            "tooLong",
            edit(&|n| n.title.clone_from(&long)),
            &a4,
            json!({ "code": "tooLong", "field": "title", "limit": 80, "actual": 81 }),
        ),
        (
            "badCharacter",
            edit(&|n| n.summary = "ab\u{202e}c".to_owned()),
            &a4,
            json!({ "code": "badCharacter", "field": "summary", "codePoint": 0x202e, "offset": 2 }),
        ),
        (
            "tooMany",
            edit(&|n| {
                n.code_refs = (0..11)
                    .map(|k| crate::build::code_ref(&format!("f{k}")))
                    .collect();
            }),
            &a4,
            json!({ "code": "tooMany", "what": "codeRefs", "limit": 10, "actual": 11 }),
        ),
        (
            "linkTargetMissing",
            edit(&|n| n.links = opens(["zzzzzzz0"])),
            &a4,
            json!({ "code": "linkTargetMissing", "index": 0, "ids": ["zzzzzzz0"] }),
        ),
        (
            "badRefPath",
            edit(&|n| {
                n.code_refs = vec![
                    crate::build::code_ref("ok.rs"),
                    crate::build::code_ref("../x"),
                ];
            }),
            &a4,
            json!({ "code": "badRefPath", "field": "path", "index": 1 }),
        ),
        (
            "orphan",
            mv().with(|t| t.root("PA", [A2, A3, U1])).with(|t| {
                t.edit(&format!("PA/nodes/{A3}"), |n| n.links.clear());
                t.gone(&format!("PA/nodes/{A1}"));
            }),
            &a4,
            json!({ "code": "orphan" }),
        ),
    ];
    for (label, tree, of, want) in rows {
        let problem = only(label, &start_problems(label, &tree).await);
        let mut want = want;
        want["path"] = at(of)["path"].clone();
        want["scope"] = project(PA)["scope"].clone();
        want["id"] = json!(A4);
        assert_eq!(problem, want, "{label}");
    }
    let root = mv().with(|t| t.join("PA/root", opens(["zzzzzzz0"])));
    let problem = only("root", &start_problems("root", &root).await);
    assert_eq!(problem["id"], "root");
    assert_eq!(problem["code"], "linkTargetMissing");
    assert_eq!(problem["index"], 3);
    let same = mv().with(|t| {
        t.edit(&a4, |n| "Snapshot flag".clone_into(&mut n.title));
    });
    let problem = only("titles", &start_problems("titles", &same).await);
    assert_eq!(problem["code"], "duplicateTitle");
    assert_eq!(problem["ids"], json!([A2, A4]));
    assert!(problem.get("count").is_none());
    let good = String::from_utf8(mv().0[&crate::build::full(&a4)].clone()).expect("text");
    let spaced = good.replacen("v = 1", "v  = 1", 1);
    let cut = mv().with(|t| t.raw(&a4, spaced));
    let problem = only(
        "not-canonical",
        &start_problems("not-canonical", &cut).await,
    );
    assert_eq!(problem["code"], "notCanonical");
    assert_eq!(problem["offset"], 6, "{problem}");
}

/// T-M4-162: at most 200 problems, the parse errors first, and the rest counted once.
#[tokio::test(flavor = "multi_thread")]
async fn t162_caps() {
    let many = |count: usize, broken: usize| {
        let ids: Vec<String> = (0..count + broken).map(|k| nth('e', k)).collect();
        mv().with(|t| {
            for (k, chunk) in ids.chunks(20).enumerate() {
                let top = nth('t', k);
                let node = NodeFile {
                    links: opens(chunk.iter().map(String::as_str)),
                    ..m(&format!("Top {k}"), Kind::Index, Vec::new())
                };
                t.add(&format!("PB/nodes/{top}"), node);
            }
            let tops: Vec<String> = (0..ids.len().div_ceil(20)).map(|k| nth('t', k)).collect();
            t.join("PB/root", opens(tops.iter().map(String::as_str)));
            for (k, id) in ids.iter().enumerate() {
                let at = format!("PB/nodes/{id}");
                if k < count {
                    let node = m(&format!("Long {k}"), Kind::ProjectConvention, Vec::new());
                    let open_when = "w".repeat(161);
                    t.add(&at, NodeFile { open_when, ..node });
                } else {
                    t.raw(&at, "not a memory\n");
                }
            }
        })
    };
    for (label, long, broken) in [
        ("p-100", 100, 0),
        ("p-107", 107, 0),
        ("p-parse", 107, 3),
        ("p-parse-201", 0, 201),
    ] {
        let reason = start_problems(label, &many(long, broken)).await;
        let problems = reason["problems"].as_array().expect("problems");
        let sent = long.min(100) + broken;
        assert_eq!(problems.len(), sent.min(200), "{label}");
        let more = long.saturating_sub(100) + sent.saturating_sub(200);
        assert_eq!(reason["more"], json!(more), "{label}");
        let parse = problems
            .iter()
            .take_while(|p| p["code"] == "notCanonical")
            .count();
        assert_eq!(parse, broken.min(200), "{label}: the parse errors first");
        assert!(
            problems.iter().all(|p| p["code"] != "moreProblems"),
            "{label}"
        );
    }
    for (label, count) in [("titles-20", 20), ("titles-21", 21)] {
        let ids: Vec<String> = (0..count).map(|k| nth('s', k)).collect();
        let tree = mv().with(|t| {
            t.add(
                &format!("PB/nodes/{}", nth('t', 0)),
                m(
                    "Top a",
                    Kind::Index,
                    opens(ids.iter().take(20).map(String::as_str)),
                ),
            );
            t.add(
                &format!("PB/nodes/{}", nth('t', 1)),
                m(
                    "Top b",
                    Kind::Index,
                    opens(ids.iter().skip(1).map(String::as_str)),
                ),
            );
            t.join("PB/root", opens(["t0000000", "t0000001"]));
            for id in &ids {
                t.add(
                    &format!("PB/nodes/{id}"),
                    m("The same", Kind::ProjectConvention, Vec::new()),
                );
            }
        });
        let problem = only(label, &start_problems(label, &tree).await);
        assert_eq!(problem["code"], "duplicateTitle", "{label}");
        assert_eq!(problem["ids"].as_array().map(Vec::len), Some(20), "{label}");
        let whole = (count == 21).then(|| json!(21));
        assert_eq!(problem.get("count"), whole.as_ref(), "{label}");
    }
}

/// T-M4-43, 47: each change of state reaches every connection once, whoever noticed it.
#[tokio::test(flavor = "multi_thread")]
async fn t43_t47_every_change_reaches_everyone() {
    let clock = Moved::default();
    let opts = Opts {
        clock: Some(clock.clone()),
        ..Opts::default()
    };
    let mut tree = mv();
    let w = W::on(trusted("changes", &tree), &opts).await;
    let (mut a, b) = (w.client().await, w.client().await);
    a.status_no(1).await;
    b.status_no(1).await;
    let mut n = 1;
    let mut both = async |a: &C, b: &C, state: &str| {
        n += 1;
        let (from_a, from_b) = (a.status_no(n).await, b.status_no(n).await);
        assert_eq!(from_a, from_b);
        assert_eq!(from_a["state"], state, "{from_a}");
        from_a
    };
    let good = w.head();
    let one = tree.with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    let two = tree.with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    let first = w.outside(&tree, &one);
    clock.on(&w.steps, Duration::from_hours(1)).await;
    until("the look", || !crate::w::looks(&w.steps).is_empty()).await;
    assert_eq!(
        (a.statuses().len(), b.statuses().len()),
        (1, 1),
        "nobody looked"
    );
    let asked = a.ok("getStatus", json!({})).await;
    assert_eq!(
        asked["live"],
        json!({ "kind": "at", "commit": first.to_string() })
    );
    assert_eq!(both(&a, &b, "held").await, asked);
    let second = w.outside(&tree, &two);
    a.ok("getStatus", json!({})).await;
    let moved = both(&a, &b, "held").await;
    assert_eq!(moved["live"]["commit"], json!(second.to_string()));
    a.ok("getStatus", json!({})).await;
    w.lab().set_live(good);
    a.ok("getStatus", json!({})).await;
    both(&a, &b, "ok").await;

    let inputs = svapna_memory::WriteInputs::default();
    let live = |commit| svapna_memory::LiveRef::At(commit);
    w.lab().set_live(first);
    a.ok("graph", project(PA)).await;
    a.ok("getStatus", json!({})).await;
    both(&a, &b, "held").await;
    w.repo()
        .acknowledge(live(first), Some(good), &inputs)
        .expect("accept");
    let ok = both(&a, &b, "ok").await;
    let accepted = w.head();
    assert_eq!(ok["commit"], json!(accepted.to_string()));
    tree = one;
    let bad = w.outside(&tree, &mv());
    a.ok("getStatus", json!({})).await;
    both(&a, &b, "held").await;
    w.repo().revert(live(bad), Some(accepted)).expect("undo");
    both(&a, &b, "ok").await;

    let new = tree.with(|t| {
        t.edit(&format!("PA/nodes/{A1}"), |n| {
            "NODE-TEXT other\n".clone_into(&mut n.body);
        });
    });
    let commit = w.write(&tree, &new, Action::Edit);
    let after = both(&a, &b, "ok").await;
    assert_eq!(
        after["commit"],
        json!(commit.to_string()),
        "after a commit of svapna's own"
    );
    let blob = w.lab().id_at(commit, &path(&format!("PA/nodes/{A1}")));
    w.lab().damage(blob, |bytes| bytes.truncate(4));
    let refused = a.no("node", with_id(project(PA), A1)).await;
    assert_eq!(refused["reason"], "unavailable", "{refused}");
    let gone = both(&a, &b, "unavailable").await;
    assert_eq!(gone["reason"], json!({ "kind": "corruptObject" }));
    assert_eq!(
        a.ok("getStatus", json!({})).await,
        gone,
        "answered, not refused"
    );
    w.repo().start_fresh().expect("start fresh");
    both(&a, &b, "ok").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(a.statuses(), b.statuses());
    assert_eq!(a.statuses().len(), n, "one for each change");
    w.stop().await;
}

/// T-M4-45: a new connection is told the status whatever it is, and one without a handshake isn't.
#[tokio::test(flavor = "multi_thread")]
async fn t45_a_new_connection() {
    let opts = Opts::default();
    opts.steps.hold("repo FirstRecorded");
    let w = W::starting(fresh("told"), &opts);
    let silent = C::raw(&w.lab().home).await;
    let mut refused = C::raw(&w.lab().home).await;
    let hello = json!({ "protocolVersion": 1, "clientVersion": { "semver": "0.0.0", "buildId": "x" }, "token": "no" });
    let answer = refused.call("daemon.hello", hello).await;
    assert!(answer.get("error").is_some(), "{answer}");
    let a = w.client().await;
    assert_eq!(a.status_no(1).await["state"], "starting");
    let first = a.got();
    assert!(
        first[0].line.get("result").is_some(),
        "after the hello's answer"
    );
    w.steps.release_all();
    a.state("ok").await;
    let b = w.client().await;
    assert_eq!(b.status_no(1).await["state"], "ok");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(b.statuses().len(), 1);
    assert!(silent.got().is_empty(), "{:?}", silent.got());
    assert!(refused.statuses().is_empty(), "{:?}", refused.got());
    w.stop().await;
}

/// T-M4-46: one publisher, which reads the status as it sends it, so the last one sent is the current one.
#[tokio::test(flavor = "multi_thread")]
async fn t46_never_a_stale_status() {
    let mut tree = mv();
    let w = W::holding("publisher", &tree).await;
    let a = w.client().await;
    a.status_no(1).await;
    w.steps.hold("publishing");
    for k in 0..3 {
        let new = tree.with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.body = format!("{k}\n")));
        w.write(&tree, &new, Action::Edit);
        tree = new;
    }
    w.steps.held("publishing", 1).await;
    let b = w.client().await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(w.steps.waiting("publishing"), 1, "one at a time");
    assert_eq!((a.statuses().len(), b.statuses().len()), (1, 0));
    w.steps.release_all();
    let newest = json!(w.live());
    assert_eq!(a.status_no(2).await["commit"], newest);
    assert_eq!(b.status_no(1).await["commit"], newest);

    let mut random = Rng::new(46);
    let mut commits = vec![w.live()];
    let mut late = Vec::new();
    for k in 0..200 {
        let new = tree.with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.body = format!("r{k}\n")));
        commits.push(w.write(&tree, &new, Action::Edit).to_string());
        tree = new;
        if random.below(20) == 0 {
            late.push(w.client().await);
        }
        tokio::time::sleep(Duration::from_millis(random.below(4) as u64)).await;
    }
    late.push(a);
    late.push(b);
    let last = commits.last().expect("a commit").clone();
    for c in &late {
        until("the last status", || {
            c.statuses()
                .last()
                .is_some_and(|s| s["commit"] == json!(last))
        })
        .await;
        let order: Vec<usize> = c
            .statuses()
            .iter()
            .filter_map(|status| {
                commits
                    .iter()
                    .position(|commit| status["commit"] == json!(commit))
            })
            .collect();
        assert!(
            order.is_sorted(),
            "an older status after a newer one: {order:?}"
        );
    }
    w.stop().await;
}
