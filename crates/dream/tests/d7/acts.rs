//! What the user did, read from the trees around one commit, and what it makes of a memory (T-D7-28, 30, 32), with no git.

use svapna_dream::BenchState::{Deletion, Stale};
use svapna_dream::scores::{Did, pinned_in, user_acts};
use svapna_memory::{
    Action, Actor, DeleteReason, Kind, LineCommit, NodeFile, NodeId, Rel, Source, Tombstone,
    Trailers,
};
use svapna_store::parse_rfc3339;

use crate::build::{Files, code_ref, conflicts, deleted, link, opens};
use crate::house::Home;
use crate::mem::{dreamt, index};
use crate::world::*;

const KID: &str = "kdd00001";
const NEW: &str = "nww00001";

fn at(node: &str) -> String {
    format!("PA/nodes/{node}")
}

/// PA with an index that opens CONV and PREF, CONV that opens KID, and PTR in the root.
fn memory() -> Files {
    let mut files = Files::default();
    files.root("user", []);
    files.root("PA", [IDX, PTR]);
    let convention = |title: &str| dreamt(title, Kind::ProjectConvention, Source::UserTyped);
    let entries = opens([CONV, PREF]);
    files.add(
        &at(IDX),
        index("Conventions", Kind::ProjectConvention, entries),
    );
    let links = opens([KID]);
    files.add(
        &at(CONV),
        NodeFile {
            links,
            ..convention("Tabs")
        },
    );
    files.add(&at(PREF), convention("Short lines"));
    files.add(&at(KID), convention("Tabs in tests"));
    let code_refs = vec![code_ref("src/lib.rs")];
    let pointer = dreamt("The entry point", Kind::ProjectPointer, Source::Repo);
    files.add(
        &at(PTR),
        NodeFile {
            code_refs,
            ..pointer
        },
    );
    files
}

fn a_commit(action: Action, restored: &[&str]) -> LineCommit {
    LineCommit {
        id: commit(1),
        before: Some(commit(2)),
        time: Some(time(on(5, COMMIT))),
        trailers: Trailers {
            actor: Actor::User,
            action,
            dream_run: None,
            undo_run: None,
            chat_deleted: None,
            scopes: Vec::new(),
            // The trailers name other memories than those that moved.
            nodes: vec![id(IDX)],
            restored: restored.iter().map(|node| id(node)).collect(),
            acknowledged: (action == Action::Acknowledge).then(|| commit(3)),
            outside_from: (action == Action::Acknowledge).then(|| commit(2)),
        },
    }
}

type Found = Vec<(NodeId, Did)>;

/// What is read of a change, each with the commit's day and time.
#[track_caller]
fn read(action: Action, before: &Files, after: &Files) -> Found {
    let restored: &[&str] = if action == Action::Restore {
        &[CONV]
    } else {
        &[]
    };
    let made = a_commit(action, restored);
    let acts = user_acts(&made, &day(5), &before.view(), &after.view()).expect("two trees");
    let mut found = Vec::new();
    for act in acts {
        assert_eq!((&act.commit, &act.day), (&made.id, &day(5)));
        assert_eq!(parse_rfc3339(&act.at), Some(time(on(5, COMMIT))));
        found.push((act.node, act.did));
    }
    found.sort();
    found
}

/// The acts of a change made to `memory()`.
#[track_caller]
fn does(action: Action, change: impl FnOnce(&mut Files)) -> Found {
    let before = memory();
    read(action, &before, &before.with(change))
}

fn of(all: &[(&str, Did)]) -> Found {
    let mut all: Found = all.iter().map(|(node, did)| (id(node), *did)).collect();
    all.sort();
    all
}

fn to_root(files: &mut Files, node: &str) {
    files.unlink(node);
    files.join("PA/root", opens([node]));
}

#[test]
fn t28_places() {
    let moved = of(&[(CONV, Did::Placed)]);
    assert_eq!(does(Action::Relink, |t| to_root(t, CONV)), moved, "a");
    let second = |t: &mut Files| t.join(&at(PREF), opens([CONV]));
    assert_eq!(does(Action::Relink, second), moved, "b");
    let both = memory().with(second);
    let one = both.with(|t| {
        t.edit(&at(PREF), |node| node.links.clear());
    });
    assert_eq!(read(Action::Relink, &both, &one), moved, "c");
    let order = |t: &mut Files| t.edit("PA/root", |root| root.links.reverse());
    assert_eq!(does(Action::Relink, order), [], "d");
    let other = |t: &mut Files| t.join(&at(PREF), conflicts([CONV]));
    assert_eq!(does(Action::Relink, other), [], "a link that opens nothing");
}

#[test]
fn t28_texts() {
    let edits: [fn(&mut NodeFile); 4] = [
        |node| node.title.push('!'),
        |node| node.summary.push('!'),
        |node| node.open_when.push('!'),
        |node| node.body.push_str("More.\n"),
    ];
    for edit in edits {
        let found = does(Action::Edit, |t| {
            t.edit(&at(CONV), |node| {
                edit(node);
                node.protected = true;
            });
        });
        assert_eq!(found, of(&[(CONV, Did::Reworded)]), "e");
    }
    let recode = |t: &mut Files| {
        t.edit(&at(PTR), |node| {
            node.code_refs = vec![code_ref("src/main.rs")];
            node.protected = true;
        });
    };
    assert_eq!(does(Action::Edit, recode), of(&[(PTR, Did::Recoded)]), "f");
    let only = |t: &mut Files| t.edit(&at(CONV), |node| node.protected = true);
    assert_eq!(does(Action::Edit, only), [], "nothing it says is new");
    let both = |t: &mut Files| {
        to_root(t, CONV);
        t.edit(&at(CONV), |node| node.title.push('!'));
    };
    let want = of(&[(CONV, Did::Reworded), (CONV, Did::Placed)]);
    assert_eq!(does(Action::Edit, both), want, "i");
}

#[test]
fn t28_pins() {
    let pin = |t: &mut Files| t.edit(&at(CONV), |node| node.pinned = true);
    let before = memory();
    let pinned = before.with(pin);
    assert_eq!(does(Action::Pin, pin), of(&[(CONV, Did::Pinned)]), "g");
    let unpinned = read(Action::Pin, &pinned, &before);
    assert_eq!(unpinned, of(&[(CONV, Did::Unpinned)]));
    let ids = |files: &Files| pinned_in(&files.view()).expect("a tree");
    assert_eq!(ids(&pinned), [id(CONV)].into());
    assert_eq!(ids(&before), [].into());
}

fn bury(t: &mut Files, node: &str, reason: DeleteReason) {
    let file = t.node(&at(node));
    t.gone(&at(node));
    t.unlink(node);
    let stone = Tombstone::because(&file, deleted(), vec![reason]);
    t.tomb(&format!("PA/tombstones/{node}"), stone);
}

#[test]
fn t28_t30_files_that_come_and_go() {
    let older = |t: &mut Files| {
        t.edit(&at(CONV), |node| {
            node.title = "Spaces".to_owned();
            node.protected = true;
        });
    };
    let back = |buried| of(&[(CONV, Did::Restored { buried })]);
    assert_eq!(does(Action::Restore, older), back(false), "h");
    let gone = memory().with(|t| {
        bury(t, CONV, DeleteReason::Faded);
        t.join(&at(IDX), opens([KID]));
    });
    assert_eq!(
        read(Action::Delete, &memory(), &gone),
        [],
        "j, and a parent that goes"
    );
    let whole = memory();
    let restored = whole.with(|t| t.edit(&at(CONV), |node| node.links.clear()));
    let restored = restored.with(|t| t.join(&at(IDX), opens([KID])));
    let found = read(Action::Restore, &gone, &restored);
    assert_eq!(found, back(true), "from a tombstone");
    let hidden = whole.with(|t| {
        let file = t.node(&at(CONV));
        t.gone(&at(CONV));
        t.unlink(CONV);
        t.edit("PA/root", |root| root.links.extend(opens([KID])));
        t.add(
            &format!("PA/bench/{CONV}"),
            NodeFile {
                links: Vec::new(),
                ..file
            },
        );
    });
    let shown = hidden.with(|t| {
        let file = t.node(&format!("PA/bench/{CONV}"));
        t.gone(&format!("PA/bench/{CONV}"));
        t.add(&at(CONV), file);
        t.join("PA/root", opens([CONV]));
    });
    assert_eq!(
        read(Action::Restore, &hidden, &shown),
        back(false),
        "hidden"
    );
    let new = does(Action::Create, |t| {
        let node = dreamt("Mine", Kind::ProjectConvention, Source::UserTyped);
        let links = opens([CONV]);
        t.add(&at(NEW), NodeFile { links, ..node });
        t.join("PA/root", opens([NEW]));
    });
    assert_eq!(new, of(&[(CONV, Did::Placed), (NEW, Did::Made)]), "k");
}

#[test]
fn t32_an_accepted_outside_change() {
    let edit = |change: fn(&mut NodeFile), node: &'static str| {
        move |t: &mut Files| t.edit(&at(node), change)
    };
    let accepted = |change: &dyn Fn(&mut Files)| does(Action::Acknowledge, change);
    let moved = accepted(&|t| to_root(t, CONV));
    assert_eq!(moved, of(&[(CONV, Did::Placed)]), "a");
    let reworded = accepted(&edit(|node| node.body.push_str("More.\n"), CONV));
    assert_eq!(
        reworded,
        of(&[(CONV, Did::Reworded), (CONV, Did::Placed)]),
        "b"
    );
    let pinned = accepted(&edit(|node| node.pinned = true, PREF));
    assert_eq!(pinned, of(&[(PREF, Did::Pinned)]), "c");
    let recoded = accepted(&edit(|node| node.code_refs = vec![code_ref("a.rs")], PTR));
    assert_eq!(recoded, of(&[(PTR, Did::Recoded), (PTR, Did::Placed)]), "g");
    let gone = memory().with(|t| bury(t, PREF, DeleteReason::Faded));
    let found = read(Action::Acknowledge, &gone, &memory());
    assert_eq!(found, of(&[(PREF, Did::Restored { buried: true })]), "d");
    let made = accepted(&|t| {
        t.add(&at(NEW), crate::build::n("By hand"));
        t.join("PA/root", vec![link(NEW, Rel::Open)]);
    });
    assert_eq!(made, of(&[(NEW, Did::Made)]), "e");
}

/// CONV at 12.0 on the deletion bench since DAY(2), with a strike and a mark of each kind.
fn on_the_bench(world: World) -> Home {
    let home = Home::after(world, 4, &[(CONV, 12_000)]);
    let home = home.known_bench(CONV, Deletion, 2).known_strike(CONV, 7, 1);
    home.known_mark(CONV, 8, false).known_mark(CONV, 9, true)
}

#[test]
fn t28_what_each_act_makes_of_a_memory() {
    let c = commit(1);
    let today = day_text(5);
    let placed = format!("placedByUser:{CONV}:{c}");
    let cleared = format!("cleared:{CONV}:{c}");
    let recoded = format!("codeChanged:{CONV}:{c}");
    let restored = format!("scoreSet:{CONV}:restore:{c}");
    let off = format!("bench:{CONV}:none:{today}");
    let rows = [
        (What::Place(true), vec![placed], true),
        (What::Reword, vec![cleared.clone()], true),
        (What::Recode, vec![recoded], true),
        (What::Pin, vec![off.clone()], false),
        (What::Restore, vec![cleared, restored, off], false),
    ];
    for (what, want, is_benched) in rows {
        let world = World::new(&[CONV]).act(on(5, COMMIT), CONV, what);
        let mut home = on_the_bench(world);
        home.begins = 4;
        let first = home.night(5);
        let own = |keys: &[String]| -> Vec<String> {
            let own = keys.iter().filter(|key| !key.starts_with("day:"));
            own.filter(|key| key.contains(CONV)).cloned().collect()
        };
        assert_eq!(own(&first.keys), want, "{what:?}");
        let bench = home.bench(CONV).map(|bench| bench.0);
        assert_eq!(bench, is_benched.then_some(Deletion), "{what:?}");
        // No dream commit came between, so the next night reads it again.
        assert_eq!(own(&home.night(6).keys), Vec::<String>::new(), "{what:?}");
        let known = &home.state.nodes[&id(CONV)];
        let is_cleared = matches!(what, What::Reword | What::Restore);
        let left = (
            known.strikes.len(),
            known.not_working.len(),
            known.missed.len(),
        );
        assert_eq!(
            left,
            if is_cleared { (0, 0, 0) } else { (1, 1, 1) },
            "{what:?}"
        );
        if is_benched {
            let home = home.sleep(7..=80);
            assert!(home.ops().is_empty(), "{what:?}: {:?}", home.ops());
        }
    }
}

#[test]
fn t30_restores() {
    let world = || World::new(&[CONV]).act(on(5, COMMIT), CONV, What::Restore);
    let set = format!("scoreSet:{CONV}:restore:{}", commit(1));
    // e, f, g, h: one that is there.
    let rows = [
        ("e", 80_000, None, 80_000, 79_000),
        ("f", 30_000, None, 50_000, 49_500),
        ("g", 5_000, Some(Deletion), 50_000, 49_500),
        ("h", 40_000, Some(Stale), 50_000, 49_500),
    ];
    for (row, score, bench, first, last) in rows {
        let mut home = Home::after(world(), 4, &[(CONV, score)]).known_strike(CONV, 1, 1);
        if let Some(bench) = bench {
            home = home.known_bench(CONV, bench, 2);
        }
        let home = home.known_strike(CONV, 2, 2).sleep([5]);
        assert_eq!(
            (home.score(CONV), home.bench(CONV)),
            (Some(first), None),
            "{row}"
        );
        assert_eq!(home.has(&set), row != "e", "{row}");
        assert!(home.has(&format!("cleared:{CONV}:{}", commit(1))), "{row}");
        assert_eq!(home.sleep([6, 7]).score(CONV), Some(last), "{row}");
    }
    // a to d: one that was deleted, whatever its score was.
    for score in [0, 15_000, 80_000] {
        let mut world = world().act(on(1, COMMIT), CONV, What::Delete);
        world.acts.sort_by_key(|act| act.at);
        let restore = commit(1);
        let mut home = Home::after(world, 0, &[(CONV, score)]);
        home = home
            .known_strike(CONV, 1, -3)
            .known_strike(CONV, 2, -2)
            .sleep(1..=5);
        assert!(
            home.has(&format!("scoreSet:{CONV}:restore:{restore}")),
            "{:?}",
            home.about(CONV)
        );
        assert_eq!(home.score(CONV), Some(50_000));
        assert_eq!(home.state.nodes[&id(CONV)].strikes.len(), 0);
        let home = home.sleep([6, 7]);
        assert_eq!(home.score(CONV), Some(49_500));
        assert!(
            home.sleep(8..=200).ops().is_empty(),
            "the user's own is never deleted"
        );
    }
}

#[test]
fn t30_a_pinned_one_that_was_deleted_comes_back_without_its_pin() {
    let mut world = World::new(&[CONV]);
    world.start.get_mut(&id(CONV)).expect("it").pinned = true;
    let world =
        world
            .act(on(2, COMMIT), CONV, What::Delete)
            .act(on(3, COMMIT), CONV, What::Restore);
    let home = || Home::after(world.clone(), 0, &[(CONV, 80_000)]);
    for home in [home().sleep(1..=6), home().sleep([6])] {
        assert_eq!(
            home.score(CONV),
            Some(49_000),
            "DAY(4) and DAY(5) cost it something"
        );
    }
}
