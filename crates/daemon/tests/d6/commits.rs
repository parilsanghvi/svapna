//! What a real dream's commit leaves in memory, night after night (D5 BE, D3 WR; T-D5-42, 45, 56).

use std::path::Path;

use serde_json::{Value, json};
use svapna_dream::{Change, Event, ItemStore};
use svapna_memory::{Author, Date, NodeFile};
use svapna_store::ProjectId;

use crate::h::put;
use crate::lab::{CH1, Home, MARK, TK1, TK2, node_id, object, pa};
use crate::matches::source;
use crate::nodes::{PA, path};
use crate::rec::Nights;
use crate::tf::A;
use crate::w::*;

/// A candidate with two typed sources, which a debate accepts.
fn candidate(kind: &str, place: Option<&str>) -> Value {
    let marks = format!("{MARK} tokens=2000 key=d2 end.");
    let proofs = [
        source(TK1, 5, "2026-12-20", "first"),
        source(TK2, 9, "2026-12-21", "second"),
    ];
    let claim = place.is_none().then_some(&marks);
    json!({
        "id": "c0000001", "chats": [CH1], "state": "open", "project": PA, "kind": kind,
        "claim": claim, "path": place, "appliesWhen": marks, "made": "2026-12-21T16:35:00.000Z",
        "fresh": "2026-12-21", "unseen": false, "failed": null,
        "compared": "2026-12-21T16:35:00.000Z", "proofs": proofs, "contradicts": [],
        "against": [], "debated": null, "text": null, "rejectedBefore": null, "rejected": null,
        "item": null,
    })
}

/// A home with this candidate, whose project is in `folder` and was worked on each day until the 26th.
fn off(label: &str, one: Value, folder: impl FnOnce(&Off) -> String) -> Off {
    let home = Home::new(label);
    let w = home.open();
    let nights = Nights { w, home };
    let days = (20..=26).map(|day| {
        let day = format!("2026-12-{day}");
        Change::Event {
            key: format!("day:{PA}:{day}"),
            event: Event::Day {
                project: ProjectId::parse(PA).expect("an id"),
                day: Date::parse(&day).expect("a day"),
            },
        }
    });
    let item = Change::Put {
        store: ItemStore::Candidates,
        scope: pa(),
        id: node_id("c0000001"),
        item: object(one),
    };
    nights.apply(&days.chain([item]).collect::<Vec<_>>());
    let Nights { w, home } = nights;
    drop(w);
    let off = Off::on(home, "22 21:55");
    let folder = folder(&off);
    let first = Path::new(&folder).join(".git/refs/heads/main");
    let first = std::fs::read_to_string(first).unwrap_or_default();
    let roots: Vec<&str> = first.split_whitespace().collect();
    let project = json!({
        "v": 1, "projectId": PA, "rootCommits": roots, "lastKnownPath": folder,
        "createdAt": "2026-12-01T09:00:00.000Z",
    });
    let file = off
        .home
        .lab
        .home
        .join("projects")
        .join(format!("{PA}.json"));
    put(&file, project.to_string());
    off
}

fn real() -> How {
    How {
        real_steps: true,
        ..How::default()
    }
}

/// Memory's files that a dream wrote, each with its folder, `bench` or `nodes`.
fn written(dd: &Dd) -> Vec<(String, NodeFile)> {
    let own = format!("projects/{PA}/");
    let all = dd
        .lab()
        .hg(&["ls-tree", "-r", "--name-only", "refs/heads/live"]);
    let nodes = all.lines().filter_map(|line| {
        let (folder, _) = line.strip_prefix(&own)?.split_once('/')?;
        if !["bench", "nodes"].contains(&folder) {
            return None;
        }
        let bytes = dd
            .lab()
            .hg_bytes(&["show", &format!("refs/heads/live:{line}")]);
        let node = NodeFile::parse(&path(line), &bytes).expect("a memory");
        // Memory has some from before.
        let is_new = node.created.as_str() > "2026-12-22";
        (is_new && matches!(node.author, Author::Dream { .. })).then(|| (folder.to_owned(), node))
    });
    nodes.collect()
}

fn commits(dd: &Dd) -> usize {
    let all = dd.lab().hg(&["log", "--format=%B", "refs/heads/live"]);
    all.matches("Svapna-Dream-Run: ").count()
}

#[tokio::test(flavor = "multi_thread")]
async fn d5_t42_on_the_bench_and_live() {
    let one = candidate("preference", None);
    let dd = off("d5t42d", one, |_| "C:\\work\\demo-shop".to_owned());
    let dd = dd.start(&real()).await;
    dd.to("22 22:30").await;
    assert_eq!(dd.tf.keys(), ["d2"; 3]);
    assert_eq!(dd.runs()[0]["ended"]["why"], "applied");
    let own = written(&dd);
    assert_eq!(own.len(), 1);
    let (folder, node) = &own[0];
    let says = (&**folder, &*node.title, &*node.body);
    assert_eq!(says, ("bench", "A rule", "A rule.\n"));
    assert_eq!((node.evidence.len(), commits(&dd)), (2, 1));

    dd.to("23 12:00").await;
    let how = How {
        config: None,
        ..real()
    };
    let dd = dd.killed().await.start(&how).await;
    dd.to("25 22:30").await;
    assert_eq!(written(&dd), own, "three days aren't over");
    dd.to("26 22:30").await;
    let now = written(&dd);
    assert_eq!(now.len(), 1);
    assert_eq!((&*now[0].0, &now[0].1.id), ("nodes", &node.id));
    let root = format!("refs/heads/live:projects/{PA}/root.md");
    let root = dd.lab().hg(&["show", &root]);
    assert!(root.contains(node.id.as_str()), "{root}");
    assert_eq!((commits(&dd), dd.tf.keys().len()), (2, 3));
    dd.tf.check(CAP);
    dd.stop().await;
}

/// What was paid for is kept, and memory hears of a night only when it is whole.
#[tokio::test(flavor = "multi_thread")]
async fn d5_t42_killed_in_a_debate() {
    let one = candidate("preference", None);
    let dd = off("d5t42k", one, |_| "C:\\work\\demo-shop".to_owned());
    let dd = dd.start(&real()).await;
    dd.tf.script("d2", [A::Good(5), A::Good(60)]);
    dd.to("22 22:05:30").await;
    assert_eq!(dd.tf.keys(), ["d2"; 2], "the sceptic is asked");
    assert_eq!((written(&dd), commits(&dd)), (Vec::new(), 0));
    let how = How {
        config: None,
        ..real()
    };
    let dd = dd.killed().await.start(&how).await;
    dd.to("22 23:30").await;
    assert_eq!(dd.tf.keys(), ["d2"; 4], "only the sceptic is asked again");
    assert_eq!((written(&dd).len(), commits(&dd)), (1, 1));
    dd.tf.check(CAP);
    dd.stop().await;
}

fn commit(folder: &Path, first: &[&str]) {
    for args in [first, &["add", "-A"], &["commit", "-q", "-m", "c"]] {
        crate::fixture::git(folder, args);
    }
}

/// A pointer names a place of the project's own repository, and waits while nobody can look there (D3 WR3).
#[tokio::test(flavor = "multi_thread")]
async fn d5_t45_the_code_of_a_pointer() {
    for is_away in [false, true] {
        let one = candidate("pointer", Some("docs/setup.md"));
        let mut folder = std::path::PathBuf::new();
        let off = off("d5t45d", one, |off| {
            folder = crate::h24::long(&off.folder("pg"));
            put(&folder.join("docs").join("setup.md"), "one\n");
            commit(&folder, &["init", "-q", "-b", "main"]);
            folder.display().to_string()
        });
        let dd = off.start(&real()).await;
        dd.to("22 22:30").await;
        assert_eq!(dd.tf.keys(), ["d2"; 3]);
        let own = written(&dd);
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].0, "bench");
        let code = &own[0].1.code_refs;
        assert_eq!((code.len(), &*code[0].path), (1, "docs/setup.md"));
        let away = folder.with_extension("away");
        if is_away {
            std::fs::rename(&folder, &away).expect("the folder");
        }
        dd.to("26 22:30").await;
        let place = || {
            let now = written(&dd).into_iter();
            let mut now = now.filter(|(_, node)| node.id == own[0].1.id);
            now.next().expect("the pointer").0
        };
        if is_away {
            assert_eq!(place(), "bench");
            std::fs::rename(&away, &folder).expect("the folder");
            dd.to("27 22:30").await;
        }
        assert_eq!((&*place(), dd.tf.keys().len()), ("nodes", 3));
        dd.stop().await;
    }
}
