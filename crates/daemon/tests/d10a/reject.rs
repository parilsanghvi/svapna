//! Accept, reject and a rejection taken back, over the pipe (T-D10a-20 to 24, 26 and 73).

use serde_json::{Value, json};
use svapna_dream::{BenchState, Change};

use crate::build::{conflicts, opens};
use crate::cast::*;
use crate::home::{CH1, CH2};
use crate::n::*;
use crate::nodes::PA;
use crate::x::*;

const C1: &str = "chyd0001";
const C2: &str = "chyd0002";

/// BASE with NEW live under IDX: it opens C1, as TESTS does too, and C2, which nothing else leads to; OWN speaks against it.
pub fn new_live() -> Setup {
    let mut setup = Setup::base();
    let t = &mut setup.files;
    let mut file = t.node(&bench(NEW));
    file.links = opens([C1, C2]);
    t.gone(&bench(NEW));
    t.add(&live(NEW), file);
    for (node, title, message) in [(C1, "Lock file", 7), (C2, "Install flags", 8)] {
        let said = typed(CH1, message, "go on");
        t.add(&live(node), convention(title, std::slice::from_ref(&said)));
        setup.changes.push(score(node, 50_000));
        setup.changes.push(said.line(node));
    }
    t.join(&live(IDX), opens([NEW]));
    t.join(&live(TESTS), opens([C1]));
    t.join(&live(OWN), conflicts([NEW]));
    let is_benched = |change: &Change| match change {
        Change::Event { key, .. } => key.starts_with(&format!("bench:{NEW}")),
        Change::Put { id, .. } => id.as_str() == NEW,
        Change::Remove { .. } => false,
    };
    setup.changes.retain(|change| !is_benched(change));
    setup.changes.push(score(NEW, 50_000));
    setup
}

fn about(node: &str, base: &str) -> Value {
    json!({ "id": node, "base": base })
}

fn keep(under: &str) -> Value {
    json!({ "kind": "keep", "under": under })
}

fn both(count: u32) -> Value {
    json!({ "kind": "delete", "count": count })
}

/// The data of a refusal by memory.
fn memory_says(r: &Value) -> Value {
    assert_eq!(r["error"]["code"], -32011, "{r}");
    r["error"]["data"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn t21_a_live_memory() {
    for choice in ["keep", "delete"] {
        let mut s = new_live().on("t21", "26 08:00").await;
        let before = s.snap();
        let base = s.live();
        let r = s.dd.a.call("dream.reject", about(NEW, &base)).await;
        let data = memory_says(&r);
        assert_eq!(
            (&data["reason"], &data["count"]),
            (&json!("wouldOrphan"), &json!(1))
        );
        assert_eq!(s.snap(), before, "nothing written");
        let mut params = about(NEW, &base);
        if choice == "delete" {
            params["orphans"] = both(2);
            let r = s.dd.a.call("dream.reject", params.clone()).await;
            assert_eq!(memory_says(&r)["reason"], "wouldOrphan");
            assert_eq!(s.snap(), before);
        }
        params["orphans"] = if choice == "keep" { keep(IDX) } else { both(1) };
        let commits = s.commits();
        let done = ok(&mut s.dd.a, "dream.reject", params).await;
        assert_eq!(
            (s.commits(), &done["commit"]),
            (commits + 1, &json!(s.live()))
        );
        assert!(done.get("madeFrom").is_none(), "{done}");
        let gone: &[&str] = if choice == "keep" { &[NEW] } else { &[NEW, C2] };
        let mut said: Vec<&str> = done["ids"]
            .as_array()
            .expect("ids")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        said.sort_unstable_by_key(|id| gone.iter().position(|one| one == id));
        assert_eq!(said, gone);
        let message = s.message();
        for line in [
            "svapna memory: delete",
            "Svapna-Actor: user",
            "Svapna-Action: delete",
        ] {
            assert!(message.lines().any(|one| one == line), "{message}");
        }
        assert_eq!(s.reason(NEW), "reason = [\"userRejected\"]");
        let stone = s.text(&stone(NEW)).expect("a tombstone");
        let keys: Vec<&str> = stone
            .lines()
            .filter_map(|line| Some(line.split_once(" = ")?.0))
            .collect();
        assert_eq!(
            keys[..5],
            ["v", "id", "title", "summary", "kind"],
            "{stone}"
        );
        assert!(stone.starts_with("v = 2\n"), "{stone}");
        let files = s.files();
        assert!(files.0.iter().all(|(path, bytes)| {
            path.as_str().contains("tombstones") || !String::from_utf8_lossy(bytes).contains(NEW)
        }));
        let of_idx: Vec<String> = files
            .node(&live(IDX))
            .links
            .iter()
            .map(|link| link.to.to_string())
            .collect();
        assert_eq!(
            of_idx.iter().any(|to| to == C2),
            choice == "keep",
            "{of_idx:?}"
        );
        if choice == "delete" {
            assert_eq!(s.reason(C2), "reason = [\"userDeleted\"]");
        }
        assert!(s.text(&live(OWN)).is_some() && s.text(&live(C1)).is_some());
        s.dd.stop().await;
    }
}

/// BASE with HOLD and WAIT on the bench, PTR stale there, and the item WAIT comes from.
pub fn benched() -> Setup {
    let mut setup = Setup::base();
    let t = &mut setup.files;
    let pointer = t.node(&live(PTR));
    t.gone(&live(PTR));
    t.unlink(PTR);
    t.add(&bench(PTR), pointer);
    for (node, file, record, said) in [
        (WAIT, wait_file(), wait_record(), wait_said()),
        (HOLD, hold_file(), hold_record(), hold_said()),
    ] {
        t.add(&bench(node), file);
        let file = t.node(&bench(node));
        setup.changes.extend([
            approved(node, &file),
            bench_line(node, BenchState::Probation, "2026-12-25"),
            record.put("PA"),
            said.line(node),
        ]);
    }
    let item = wait_said();
    setup
        .changes
        .extend(waiting(ITEM, &item.words, &item, Some(WAIT)));
    setup
        .changes
        .push(bench_line(PTR, BenchState::Stale, "2026-12-25"));
    setup
}

#[tokio::test(flavor = "multi_thread")]
async fn t22_a_memory_on_the_bench() {
    let mut s = benched().on("t22", "26 08:00").await;
    let base = s.live();
    ok(&mut s.dd.a, "dream.accept", about(HOLD, &base)).await;
    for node in [WAIT, HOLD, PTR] {
        let base = s.live();
        let done = ok(&mut s.dd.a, "dream.reject", about(node, &base)).await;
        assert_eq!(done, json!({ "commit": s.live(), "ids": [node] }), "{node}");
        assert_eq!(s.reason(node), "reason = [\"userRejected\"]", "{node}");
        let stone = s.text(&stone(node)).expect("a tombstone");
        assert!(stone.contains("summary = ") && stone.contains("kind = "));
        assert!(s.text(&bench(node)).is_none());
        assert!(
            !s.items("candidates").contains_key(node),
            "{node}: its record"
        );
    }
    let left = s.events("pendingLeft");
    assert_eq!(
        (left.len(), &left[0]["event"]["why"]),
        (1, &json!("userRejected")),
        "{left:?}"
    );
    assert!(s.items("pending").is_empty());
    s.dd.stop().await;
}

/// The record a rejected candidate keeps (Q10).
fn kept(node: &str, kind: &str, claim: &str) -> Value {
    json!({ "id": node, "chats": [], "kind": kind, "claim": claim, "day": "2026-12-26", "state": "rejectedByUser" })
}

/// T-D10a-23, and T-D10a-26 c to e.
#[tokio::test(flavor = "multi_thread")]
async fn t23_a_candidate() {
    let mut setup = Setup::base();
    let said = [
        typed(CH1, 5, "MARK-Q1 one thing"),
        typed(CH2, 8, "MARK-Q2 another"),
    ];
    let claim = |node: &str| Claim::new(node, "preference", &format!("Claim of {node}."), &said);
    let against = typed(CH1, 6, "MARK-Q3 not so").proof();
    let rejected = json!({ "id": "zzzz0001", "at": "2026-12-20T10:00:00.000Z" });
    let all = [
        claim("cand0001")
            .accepted("none")
            .with("against", json!([against])),
        claim("cand0002")
            .accepted("too_broad")
            .with("state", json!("refused")),
        claim("cand0003").with("rejectedBefore", rejected),
        claim("cand0004").with("item", json!("w0000004")),
    ];
    setup
        .changes
        .extend(all.iter().map(|claim| claim.put("PA")));
    let item = typed(CH2, 3, "MARK-Q4 remembered");
    setup.changes.extend(waiting(
        "w0000004",
        "MARK-Q4 remembered",
        &item,
        Some("cand0004"),
    ));
    let mut s = setup.on("t23", "26 08:00").await;
    let before = s.live();
    for node in ["cand0001", "cand0002", "cand0003", "cand0004"] {
        let done = ok(&mut s.dd.a, "dream.reject", about(node, &before)).await;
        assert_eq!(done, json!({ "ids": [node] }), "{node}: no commit");
        let item = s.items("candidates")[node].clone();
        assert_eq!(item, kept(node, "preference", &format!("Claim of {node}.")));
        let again = ok(&mut s.dd.a, "dream.reject", about(node, &before)).await;
        assert_eq!(again, json!({ "ids": [node] }), "{node}: twice");
    }
    assert_eq!(s.live(), before);
    let folder = s.dd.home().join("dreams").join("candidates");
    for (path, bytes) in crate::support::all_files(&folder) {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        assert!(!text.contains("MARK-Q"), "{}: {text}", path.display());
    }
    let left = s.events("pendingLeft");
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["event"]["item"], "w0000004");
    assert_eq!(left[0]["event"]["why"], "userRejected");

    let drop = json!({ "id": "cand0001" });
    for _ in 0..2 {
        assert_eq!(
            ok(&mut s.dd.a, "dream.dropRejection", drop.clone()).await,
            json!({})
        );
        assert!(
            !s.items("candidates").contains_key("cand0001"),
            "T-D10a-26 c and d"
        );
    }
    let no = refused(&mut s.dd.a, "dream.dropRejection", json!({ "id": TESTS })).await;
    assert_eq!(no["reason"], "unknownLearning", "T-D10a-26 e");
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t24_what_cant_be_rejected() {
    let mut s = new_live().on("t24", "26 08:00").await;
    let before = s.snap();
    let base = s.live();
    for (node, word) in [
        (OWN, "notFromDream"),
        (IDX, "notFromDream"),
        ("zzzz9999", "unknownLearning"),
        ("root", "unknownLearning"),
    ] {
        let no = refused(&mut s.dd.a, "dream.reject", about(node, &base)).await;
        assert_eq!(no["reason"], word, "{node}");
    }
    wrong(&mut s.dd.a, "dream.reject", about("no id", &base)).await;
    wrong(&mut s.dd.a, "dream.reject", json!({ "id": TESTS })).await;
    assert_eq!(s.snap(), before, "a refusal writes nothing");
    s.edit(ROOTP, "body", json!("The user's words.\n")).await;
    let base = s.live();
    ok(&mut s.dd.a, "dream.reject", about(ROOTP, &base)).await;
    assert_eq!(s.reason(ROOTP), "reason = [\"userRejected\"]");
    let before = s.snap();
    let base = s.live();
    let again = ok(&mut s.dd.a, "dream.reject", about(ROOTP, &base)).await;
    assert_eq!(again, json!({ "ids": [ROOTP] }), "gone already");
    assert_eq!(s.snap(), before);
    s.dd.stop().await;
}

/// T-D10a-26 a and b.
#[tokio::test(flavor = "multi_thread")]
async fn t26_a_memory_brought_back() {
    let mut s = benched().on("t26", "26 08:00").await;
    for node in [TESTS, WAIT] {
        let base = s.live();
        ok(&mut s.dd.a, "dream.reject", about(node, &base)).await;
        s.restore(node, IDX).await;
        let text = s.text(&live(node)).expect("live again");
        assert!(text.contains("protected = true"), "{node}: {text}");
        assert!(s.text(&stone(node)).is_none() && s.text(&bench(node)).is_none());
    }
    assert!(s.items("pending").is_empty(), "the item doesn't come back");
    s.night(26).await;
    assert!(s.text(&live(WAIT)).is_some(), "it isn't benched again");
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t20_accept() {
    let mut s = benched().on("t20", "26 08:00").await;
    let base = s.live();
    let mut b = s.dd.c().await;
    let one = s.dd.a.ask("dream.accept", about(HOLD, &base)).await;
    let two = b.ask("dream.accept", about(HOLD, &base)).await;
    assert_eq!(result(s.dd.a.answer(one).await), json!({}));
    assert_eq!(result(b.answer(two).await), json!({}));
    drop(b);
    let lines = s.events("accepted");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(
        (&lines[0]["key"], &lines[0]["by"]),
        (&json!(format!("accepted:{HOLD}")), &json!("user"))
    );
    assert_eq!(s.items("candidates")[HOLD]["bench"]["held"], false);
    assert_eq!(s.live(), base, "no commit");
    let before = s.snap();
    for (node, word) in [
        (WAIT, "notWaiting"),
        (PTR, "notWaiting"),
        (TESTS, "notWaiting"),
        ("zzzz9999", "unknownLearning"),
    ] {
        let no = refused(&mut s.dd.a, "dream.accept", about(node, &base)).await;
        assert_eq!(no["reason"], word, "{node}");
    }
    wrong(&mut s.dd.a, "dream.accept", about("no id", &base)).await;
    assert_eq!(s.snap(), before);
    ok(&mut s.dd.a, "dream.reject", about(HOLD, &base)).await;
    let base = s.live();
    let no = refused(&mut s.dd.a, "dream.accept", about(HOLD, &base)).await;
    assert_eq!(no["reason"], "notWaiting", "a rejected one");
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t73_the_children_the_user_was_shown() {
    for row in ["a", "d", "e", "f"] {
        a_reject_after(row).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn t73_another_child_moved_there() {
    a_reject_after("b").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t73_another_child_was_made_there() {
    a_reject_after("c").await;
}

/// The rows of T-D10a-73; f is a commit about something else.
async fn a_reject_after(row: &str) {
    let mut s = new_live().on("t73", "26 08:00").await;
    let base = s.live();
    let r = s.dd.a.call("dream.reject", about(NEW, &base)).await;
    assert_eq!(memory_says(&r)["count"], 1, "{row}: {r}");
    let mut own = None;
    match row {
        "b" | "e" => {
            s.relocate(C2, NEW, TESTS).await;
            s.relocate(OWN, "root", NEW).await;
            own = Some(OWN.to_owned());
        }
        "c" => {
            s.remove(C2).await;
            own = Some(s.create(NEW, "Own one").await);
        }
        "d" => s.edit(C2, "body", json!("Other words.\n")).await,
        "f" => s.edit(ROOTP, "body", json!("Other words.\n")).await,
        _ => {}
    }
    let mut params = about(NEW, &base);
    params["orphans"] = if row == "e" { keep(IDX) } else { both(1) };
    let before = s.snap();
    let r = s.dd.a.call("dream.reject", params).await;
    if ["b", "c"].contains(&row) {
        assert_eq!(memory_says(&r)["reason"], "staleBase", "{row}: {r}");
        assert_eq!(s.snap(), before, "{row}: nothing written");
        let base = s.live();
        let r = s.dd.a.call("dream.reject", about(NEW, &base)).await;
        assert_eq!(memory_says(&r)["count"], 1, "{row}: as it is now");
    } else {
        assert!(r.get("result").is_some(), "{row}: {r}");
        assert_eq!(s.text(&live(C2)).is_some(), row == "e", "{row}");
        assert!(s.text(&live(NEW)).is_none(), "{row}");
    }
    if let Some(own) = own {
        assert!(s.text(&live(&own)).is_some(), "{row}: the user's own stays");
    }
    s.dd.stop().await;
}

/// T-D10a-67: a file on the bench from the Memory page.
#[tokio::test(flavor = "multi_thread")]
async fn t67_the_page_and_the_bench() {
    let mut s = benched().on("t67", "26 08:00").await;
    let before = s.snap();
    let scope = json!({ "kind": "project", "projectId": PA });
    for node in [WAIT, HOLD] {
        let text = crate::page::draft(&s.node(node));
        for (method, more) in [
            ("node", json!({})),
            ("edit", json!({ "draft": text })),
            ("delete", json!({})),
            (
                "restore",
                json!({ "from": s.live(), "draft": text, "parent": IDX }),
            ),
        ] {
            let r = s.memory(method, node, more).await;
            assert_eq!(
                r["error"]["data"]["reason"], "notAllowed",
                "{node} {method}: {r}"
            );
        }
    }
    assert_eq!(s.snap(), before);
    let listed = ok(&mut s.dd.a, "dream.items", json!({ "projectId": PA })).await;
    let all = ids(&listed["items"]);
    assert!(all.contains(&WAIT) && all.contains(&HOLD), "{listed}");
    let read = ok(
        &mut s.dd.a,
        "memory.node",
        json!({ "scope": scope, "id": PTR }),
    )
    .await;
    assert_eq!(read["node"]["body"], json!(s.node(PTR).body), "{read}");
    let marks = ok(&mut s.dd.a, "dream.marks", json!({ "projectId": PA })).await;
    assert_eq!(ids(&marks["stale"]), [PTR]);
    s.edit(PTR, "body", json!("The user's words.\n")).await;
    assert!(s.text(&bench(PTR)).is_none());
    assert!(
        s.text(&live(PTR))
            .expect("live")
            .contains("The user's words.")
    );
    assert!(s.message().contains("Svapna-Actor: user"));
    let marks = ok(&mut s.dd.a, "dream.marks", json!({ "projectId": PA })).await;
    assert_eq!(ids(&marks["stale"]), [""; 0]);
    s.dd.stop().await;

    let mut s = benched().on("t67d", "26 08:00").await;
    s.remove(PTR).await;
    assert_eq!(s.reason(PTR), "reason = [\"userDeleted\"]");
    assert!(s.text(&bench(PTR)).is_none());
    s.dd.stop().await;
}
