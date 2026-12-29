//! Memory in format 2 through the daemon (V2.5 D3 FM1 to FM3): T-D3-03 a, b, c, g, h and i, and T-D3-67.

use serde_json::{Value, json};
use svapna_memory::{Action, Author, Format, Kind, NodeFile, Source};

use crate::build::{Files, dream, evidence, full};
use crate::client::{C, assert_bad};
use crate::fixtures::*;
use crate::l_actions::*;
use crate::n_saves::on;
use crate::w::W;

const G1: &str = include_str!("../../../memory/tests/d3/gold/g1.txt");
const G2: &str = include_str!("../../../memory/tests/d3/gold/g2.txt");
const G3: &str = include_str!("../../../memory/tests/d3/gold/g3.txt");
const G4: &str = include_str!("../../../memory/tests/d3/gold/g4.txt");
const G5: &str = include_str!("../../../memory/tests/d3/gold/g5.txt");

const HABIT: &str = "user/nodes/vb000001";
const MISTAKE: &str = "PA/nodes/pf000001";
const RULE: &str = "PA/nodes/pp000001";
const POINTER: &str = "PA/nodes/ph000001";
const HEADING: &str = "PA/nodes/pxc00001";
const WEAK: &str = "PA/nodes/pw000001";

/// MV with the golden memories, and one of V2.4 by a dream that rests on a tool's output.
fn tree() -> Files {
    mv().with(|t| {
        t.root("user", [U1, U2, "vb000001"]);
        let ours = ["pf000001", "pp000001", "ph000001", "pxc00001", "pw000001"];
        t.root("PA", [A1, A2, U1].into_iter().chain(ours));
        for (at, text) in [
            (HABIT, G1),
            (MISTAKE, G2),
            (RULE, G3),
            (POINTER, G4),
            (HEADING, G5),
        ] {
            t.raw(at, text);
        }
        let how = Kind::ProjectConvention;
        t.add("PA/nodes/pc000002", m("Second rule", how, Vec::new()));
        t.add("PA/nodes/pe000001", m("Kept rule", how, Vec::new()));
        let mut weak = m("Weak rule", how, Vec::new());
        weak.author = dream();
        weak.evidence = vec![evidence("PA", "NODE-TEXT e")];
        weak.evidence[0].source = Source::ToolOutput;
        t.add(WEAK, weak);
    })
}

fn split(at: &str) -> (&str, &str) {
    at.split_once("/nodes/").expect("a memory")
}

fn text_at(files: &Files, at: &str) -> String {
    String::from_utf8(files.0[&full(at)].clone()).expect("text")
}

fn version_of(files: &Files, at: &str) -> String {
    let text = text_at(files, at);
    text.lines().nth(1).expect("a header").to_owned()
}

/// Asks for one write, and checks that it changed this one file as told and no other.
async fn one_file(
    w: &W,
    a: &mut C,
    method: &str,
    params: Value,
    at: &str,
    change: impl FnOnce(&mut NodeFile),
) {
    let before = tree_at(w, &w.live());
    a.ok(method, on(&w.live(), params)).await;
    let after = tree_at(w, &w.live());
    let mut want = before.node(at);
    change(&mut want);
    want.updated = after.node(at).updated;
    assert_eq!(after.node(at), want, "{method} {at}");
    let rest = |files: &Files| files.with(|t| t.gone(at));
    assert!(rest(&before) == rest(&after), "{method} {at}: another file");
}

/// T-D3-03 a, b, c, g, h and T-D3-67 c: the lowest version that fits, and an edit keeps what a dream wrote.
#[tokio::test(flavor = "multi_thread")]
async fn t03_t67_versions_by_a_user() {
    let w = W::holding("format-2", &tree()).await;
    let mut a = w.client().await;

    let liked = m("Fresh preference", Kind::UserPreference, Vec::new());
    let params = on(&w.live(), create_params("user", "root", &liked));
    let made = a.ok("create", params).await;
    let made = format!("user/nodes/{}", made["id"].as_str().expect("an id"));
    let now = tree_at(&w, &w.live());
    assert_eq!(version_of(&now, &made), "v = 1");
    assert_eq!(now.node(&made).author, Author::User);

    for (at, version) in [
        (HABIT, "v = 2"),
        (MISTAKE, "v = 2"),
        (RULE, "v = 2"),
        (POINTER, "v = 2"),
        (HEADING, "v = 2"),
        (WEAK, "v = 1"),
    ] {
        let title = format!("Edited {}", split(at).1);
        let params = edited(&now, at, &|n| n.title.clone_from(&title));
        one_file(&w, &mut a, "edit", params, at, |n| {
            n.title.clone_from(&title);
            n.protected = true;
        })
        .await;
        let after = tree_at(&w, &w.live());
        assert_eq!(version_of(&after, at), version, "{at}");
        let kept = |files: &Files| {
            let n = files.node(at);
            (n.stated, n.holds, n.evidence, n.author)
        };
        assert_eq!(kept(&after), kept(&now), "{at}");
    }

    let (scope, id) = split(HABIT);
    let params = on(&w.live(), delete_params(scope, id, Value::Null));
    a.ok("delete", params).await;
    let text = text_at(&tree_at(&w, &w.live()), &format!("{scope}/tombstones/{id}"));
    assert_eq!(text.lines().next(), Some("v = 1"), "{text}");
    assert!(text.contains("reason = [\"userDeleted\"]\n"), "{text}");
    assert!(!text.contains("told"), "{text}");
    w.stop().await;
}

/// T-D3-03 i: a restore takes `v`, `stated` and `holds` from the version, never from the live file.
#[tokio::test(flavor = "multi_thread")]
async fn t03_t67_restores() {
    let old = tree();
    let w = W::holding("format-2-back", &old).await;
    let mut a = w.client().await;
    let first = w.live();
    let new = old.with(|t| {
        for at in [HABIT, RULE, HEADING] {
            t.edit(at, |n| {
                n.format = Format::One;
                n.stated = false;
                n.holds = None;
                n.evidence.clear();
                n.author = Author::User;
                n.kind = if at == HEADING {
                    Kind::Index
                } else {
                    Kind::UserPreference
                };
            });
        }
    });
    w.write(&old, &new, Action::Edit);
    let second = w.live();
    assert_ne!(first, second);
    for at in [HABIT, RULE, HEADING] {
        let (scope, id) = split(at);
        for (from, version, line) in [(&first, &old, "v = 2"), (&second, &new, "v = 1")] {
            let node = version.node(at);
            let mut params = of(scope, id);
            params["from"] = json!(from);
            let mut other = node.clone();
            other.kind = Kind::ProjectPointer;
            params["draft"] = draft_json(&other);
            let before = w.live();
            let got = a.call("memory.restore", on(&before, params.clone())).await;
            assert_bad(&format!("{at} as another kind"), &got);
            assert_eq!(w.live(), before);
            params["draft"] = draft_json(&node);
            one_file(&w, &mut a, "restore", params, at, |live| {
                *live = NodeFile {
                    protected: true,
                    ..node
                };
            })
            .await;
            assert_eq!(version_of(&tree_at(&w, &w.live()), at), line, "{at}");
        }
    }
    w.stop().await;
}

/// T-D3-67 a, b: only a dream makes the new kinds, and a memory of one is read as it is stored.
#[tokio::test(flavor = "multi_thread")]
async fn t67_the_new_words() {
    let w = W::holding("format-2-words", &tree()).await;
    let mut a = w.client().await;
    let before = w.live();
    for (scope, kind) in [("user", Kind::Behavior), ("PA", Kind::AiFailure)] {
        let params = create_params(scope, "root", &m("Mine", kind, Vec::new()));
        let got = a.call("memory.create", on(&before, params)).await;
        assert_bad(kind_word(kind), &got);
    }
    let whole = tree();
    let mine = format!("user/nodes/{U1}");
    for (at, kind) in [
        (HABIT, Kind::UserPreference),
        (MISTAKE, Kind::ProjectConvention),
        (&mine, Kind::Behavior),
        ("PA/nodes/pc000002", Kind::AiFailure),
    ] {
        let params = edited(&whole, at, &|n| n.kind = kind);
        let got = a.call("memory.edit", on(&before, params)).await;
        assert_bad(at, &got);
    }
    assert_eq!(w.live(), before, "nothing was written");

    let no_question: &[Option<&str>] = &[None, None];
    let asked = "Should I squash \"fixup\" commits before every merge?";
    for (at, kind, sources, questions, model) in [
        (
            HABIT,
            "behavior",
            &["userTyped", "userTyped"][..],
            no_question,
            Some("gemini-decision-2"),
        ),
        (
            MISTAKE,
            "aiFailure",
            &["harnessFact"],
            &[None],
            Some("gemini-decision-2"),
        ),
        (
            RULE,
            "userPreference",
            &["userTyped", "userReply"],
            &[None, Some(asked)],
            Some("gemini-decision-2"),
        ),
        (HEADING, "index", &[], &[], None),
    ] {
        let (scope, id) = split(at);
        let node = a.ok("node", of(scope, id)).await["node"].clone();
        assert_eq!(node["kind"], kind, "{at}");
        assert_eq!(node["author"], "dream", "{at}");
        assert_eq!(node.get("model"), model.map(|m| json!(m)).as_ref(), "{at}");
        let evidence = node["evidence"].as_array().expect("a list");
        let got: Vec<_> = evidence.iter().map(|e| e["source"].clone()).collect();
        assert_eq!(got, sources, "{at}");
        let got: Vec<_> = evidence
            .iter()
            .map(|e| e.get("question").and_then(Value::as_str))
            .collect();
        assert_eq!(got, questions, "{at}");
    }
    w.stop().await;
}
