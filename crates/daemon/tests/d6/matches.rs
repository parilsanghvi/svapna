//! What memory holds that a night's observations may match, as a real dream shows it to the model (D5 GR4, T-D5-01).

use serde_json::{Value, json};
use svapna_dream::reading::{Kind, Observation, UNGROUPED};
use svapna_dream::{Change, ItemStore};
use svapna_memory::DeleteReason::{Faded, Undone, UserDeleted, UserRejected};
use svapna_memory::{
    Action, Actor, Change as Edit, DeleteReason, NodeFile, Tombstone, WriteInputs,
};

use crate::lab::{CH1, Home, MARK, node_id, object, pa};
use crate::nodes::{N_MIN, PA, path, stamp, with_line};
use crate::own::{links, set};
use crate::rec::{Nights, prj};
use crate::w::*;

/// What a dream's first grouping says: what memory held, then the one new observation.
const TOLD: &str = "\
e1 | benched | behavior | NODE-TEXT bbbbbbb1: NODE-TEXT-11 | NODE-TEXT-12
e2 | live | convention | NODE-TEXT-1 \"Full\" back\\slash tab: NODE-TEXT-2 résumé 漢字 😀 | NODE-TEXT-3 when testing
e3 | live | preference | NODE-TEXT bbbbbbb2: NODE-TEXT-11 | NODE-TEXT-12
e4 | rejected | behavior | NODE-TEXT ccccccc2: NODE-TEXT-11 | -
e5 | rejected | preference | NODE-TEXT ccccccc1: NODE-TEXT-11 | -
e6 | user, live | preference | NODE-TEXT 00000000: NODE-TEXT-11 | NODE-TEXT-12
e7 | user, live | preference | NODE-TEXT 11111111: NODE-TEXT-11 | NODE-TEXT-12
e8 | user, live | preference | NODE-TEXT-10: NODE-TEXT-11 | NODE-TEXT-12
e9 | user, benched | preference | NODE-TEXT bbbbbbb3: NODE-TEXT-11 | NODE-TEXT-12
e10 | user, rejected | preference | NODE-TEXT ccccccc3: NODE-TEXT-11 | -
n1 | new | preference | DREAM-TEXT tokens=500 key=g1 end. | When it matters.
";

/// A memory in the plainest form.
fn node(id: &str, scope: &str, kind: &str) -> String {
    let version = if kind == "behavior" { 2 } else { 1 };
    let lines = [
        ("v", format!("v = {version}\n")),
        ("id", format!("id = \"{id}\"\n")),
        ("title", format!("title = \"NODE-TEXT {id}\"\n")),
        ("kind", format!("kind = \"{kind}\"\n")),
        ("scope", format!("scope = \"{scope}\"\n")),
    ];
    let text = lines
        .into_iter()
        .fold(N_MIN.to_owned(), |text, (key, line)| {
            with_line(&text, key, &line)
        });
    format!("{text}NODE-TEXT of {id}\n")
}

/// The change that puts such a memory on the bench, and the two that delete it.
fn gone(id: &str, folder: &str, kind: &str, at: &str, why: DeleteReason) -> (Edit, [Edit; 2]) {
    let scope = if folder == "user" { "user" } else { "project" };
    let own = path(&format!("{folder}/bench/{id}.md"));
    let text = node(id, scope, kind);
    let node = NodeFile::parse(&own, text.as_bytes()).expect("a memory");
    let stone = Tombstone::because(&node, stamp(at), vec![why]);
    let place = format!("{folder}/tombstones/{id}.toml");
    let bytes = stone.to_bytes(&path(&place)).expect("a tombstone");
    let first = set(own.as_str(), text);
    (first, [Edit::Remove { path: own }, set(&place, bytes)])
}

fn observed() -> Observation {
    Observation {
        id: "an observation".to_owned(),
        project: prj(PA),
        kind: Kind::Preference,
        claim: Some(format!("{MARK} tokens=500 key=g1 end.")),
        path: None,
        applies_when: "When it matters.".to_owned(),
        standing_rule: false,
        everywhere: false,
        corrects_agent: false,
        memory: None,
        no_typed_support: true,
        citations: Vec::new(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn d5_t01_what_memory_holds() {
    let home = Home::new("d5t01d");
    let w = home.open();
    let folder = format!("projects/{PA}");
    let root = links(
        crate::nodes::ROOT_PROJECT,
        &["k3m9q2xa", "zzzzzzzz", "bbbbbbb2"],
    );
    let (first, second, third) = (
        "2026-12-19T10:00:00Z",
        "2026-12-20T10:00:00Z",
        "2026-12-21T10:00:00Z",
    );
    let gone_of = |id: &str, kind: &str, at: &str, why| gone(id, &folder, kind, at, why);
    let gone = [
        gone_of("ccccccc1", "userPreference", third, UserRejected),
        gone_of("ccccccc2", "behavior", second, Undone),
        gone_of("ccccccc4", "userPreference", first, Faded),
        gone_of("ccccccc5", "userPreference", first, UserDeleted),
        gone("ccccccc3", "user", "userPreference", first, UserRejected),
    ];
    let mut edits = vec![
        set(
            &format!("{folder}/bench/bbbbbbb1.md"),
            node("bbbbbbb1", "project", "behavior"),
        ),
        set(
            &format!("{folder}/nodes/bbbbbbb2.md"),
            node("bbbbbbb2", "project", "userPreference"),
        ),
        set(&format!("{folder}/root.md"), root),
        set(
            "user/bench/bbbbbbb3.md",
            node("bbbbbbb3", "user", "userPreference"),
        ),
    ];
    edits.extend(gone.iter().map(|(first, _)| first.clone()));
    let last: Vec<Edit> = gone.into_iter().flat_map(|(_, last)| last).collect();
    let inputs = WriteInputs::default();
    for edits in [edits, last] {
        let made = w
            .mem
            .write(&edits, w.at(), &inputs, Actor::User, Action::Edit);
        made.expect("the memories");
    }
    let item = json!({
        "id": "c0000001", "chats": [CH1], "state": UNGROUPED, "observation": observed(),
    });
    let nights = Nights { w, home };
    nights.apply(&[Change::Put {
        store: ItemStore::Candidates,
        scope: pa(),
        id: node_id("c0000001"),
        item: object(item),
    }]);
    let Nights { w, home } = nights;
    drop(w);

    let how = How {
        real_steps: true,
        ..How::default()
    };
    let dd = Off::on(home, "22 21:55").start(&how).await;
    dd.to("22 22:30").await;
    assert_eq!(
        dd.tf.keys(),
        ["g1", "g1"],
        "a bad answer is asked again once"
    );
    for body in dd.tf.bodies() {
        assert!(!body.contains("NODE-TEXT of"), "a memory's body: {body}");
        let body: Value = serde_json::from_str(&body).expect("JSON");
        let contents = body.get("contents");
        let contents = contents.or_else(|| body["generateContentRequest"].get("contents"));
        let text = &contents.expect("the contents")[0]["parts"][0]["text"];
        assert_eq!(text.as_str(), Some(TOLD));
    }
    dd.tf.check(CAP);
    dd.stop().await;
}
