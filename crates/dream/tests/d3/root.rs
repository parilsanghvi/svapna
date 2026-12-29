//! What stands in the root, and what makes room there (T-D3-21, 22, 77).

use svapna_memory::{Kind, NodeFile};

use crate::build::*;
use crate::lab::*;
use crate::mem::{NONE, heading};
use crate::oracle;

const PREF: &str = "PA/zz000001";

fn stated(node: NodeFile) -> NodeFile {
    NodeFile {
        stated: true,
        ..node
    }
}

/// A scope with this many entries of the user's in its root, and `node` on the bench.
fn entries(scope: &str, count: usize, node: NodeFile) -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    mem.files.root(scope, []);
    for k in 0..count {
        let id = nth('r', k);
        mem.files.add(&format!("{scope}/nodes/{id}"), n(&id));
        mem.files
            .join(&format!("{scope}/root"), opens([id.as_str()]));
    }
    mem.benched(&format!("{scope}/zz000001"), node);
    mem
}

fn at_the_end(row: &str, scope: &str, count: usize, node: NodeFile) {
    let mem = entries(scope, count, node);
    let out = mem.night([promote(&format!("{scope}/zz000001"))]).run();
    let root = out.mem.opens(&format!("{scope}/root"));
    assert_eq!(root.len(), count + 1, "{row}");
    assert_eq!(root[count], "zz000001", "{row}");
    assert_eq!(out.changed().len(), 3, "{row}: no index is made");
}

#[test]
fn t21_what_goes_straight_into_the_root() {
    let habit = of_kind("A habit", Kind::Behavior);
    at_the_end("a", "user", 3, preference("one"));
    at_the_end("b", "PA", 5, preference("one"));
    at_the_end("c", "PA", 5, stated(convention("one")));
    at_the_end("d", "user", 3, stated(habit));
    at_the_end("f", "PA", 19, preference("one"));
    for kind in [
        Kind::ProjectConvention,
        Kind::AiFailure,
        Kind::ProjectPointer,
    ] {
        let out = entries("PA", 5, of_kind("one", kind));
        let out = out.night([promote(PREF)]).run();
        assert_eq!(out.mem.opens("PA/root")[5..], ["nx000001"], "e {kind:?}");
        assert_eq!(out.mem.opens("PA/nx000001"), ["zz000001"], "e {kind:?}");
    }
}

#[test]
fn t21_the_roots_bytes() {
    for (row, scope, most, count) in [("h", "user", 1_800, 8), ("j", "PA", 3_600, 14)] {
        let at = format!("{scope}/zz000001");
        for over in [0, 1] {
            let mut mem = entries(scope, count, preference("one"));
            let line = oracle::entry(&mem.files.node(&inside(&at, "bench"))).len();
            let project = (scope == "PA").then_some("PA");
            for k in 0..count {
                let ids = mem.opens(&format!("{scope}/root"));
                let bytes = oracle::entries(&mem.files, project, &ids).len();
                let left = most - line + over - bytes;
                let entry = format!("{scope}/nodes/{}", nth('r', k));
                longer(&mut mem.files, &entry, left.min(LONGER));
            }
            let out = mem.night([promote(&at)]).run();
            let root = out.mem.opens(&format!("{scope}/root"));
            let bytes = oracle::entries(&out.mem.files, project, &root).len();
            if over == 0 {
                assert_eq!((root.len(), bytes), (count + 1, most), "{row}");
            } else {
                assert_eq!(root.len(), count, "{row}: one byte more");
                assert_eq!(out.waits(), ["Promote zz000001 rootFull"], "{row}");
            }
        }
    }
}

/// PA's full root: 19 convention entries by dream with 90 points and the entry `e`, all indexes there.
struct Full {
    mem: Mem,
}

impl Full {
    fn new(points: Option<u32>, change: impl FnOnce(&mut Mem)) -> Self {
        let mut mem = Mem::default();
        mem.files.root("user", []);
        mem.files.root("PA", ["jx000001", "jx000002"]);
        for (id, kind) in [
            ("jx000001", Kind::ProjectConvention),
            ("jx000002", Kind::UserPreference),
        ] {
            mem.files
                .add(&format!("PA/nodes/{id}"), heading(kind, false, vec![]));
        }
        for k in 0..18 {
            let id = if k == 6 {
                "ee000001".to_owned()
            } else {
                nth('d', k)
            };
            mem.live(&format!("PA/{id}"), convention(&id), 90_000);
            mem.files.join("PA/root", opens([id.as_str()]));
        }
        mem.known("ee000001").score = points;
        mem.benched(PREF, preference("one"));
        change(&mut mem);
        Self { mem }
    }

    /// `e` left the root for the new one, or for `other`.
    fn swapped(&self, row: &str, entry: &str) {
        let out = self.mem.night([promote(PREF)]).run();
        let want = self.mem.opens("PA/root").into_iter();
        let want: Vec<String> = want
            .map(|id| {
                if id == entry {
                    "zz000001".to_owned()
                } else {
                    id
                }
            })
            .collect();
        assert_eq!(out.mem.opens("PA/root"), want, "{row}");
        let index = out.mem.opens("PA/jx000001");
        assert_eq!(index.last().map(String::as_str), Some(entry), "{row}");
        let at = format!("PA/nodes/{entry}");
        assert_eq!(out.mem.text(&at), self.mem.text(&at), "{row}");
        let touched = out.built.touched.values().next().expect("an operation");
        let is_it = |id: &svapna_memory::NodeId| id.as_str() == entry;
        assert!(touched.iter().any(|(_, _, id)| is_it(id)), "{row}: answers");
    }

    /// The root stays as it is.
    fn stays(&self, row: &str) {
        let out = self.mem.night([promote(PREF)]).run();
        let root = "PA/root";
        assert_eq!(out.mem.text(root), self.mem.text(root), "{row}");
        assert_eq!(out.applied(), ["Promote zz000001"], "{row}");
        assert_eq!(out.mem.opens("PA/jx000002"), ["zz000001"], "{row}");
    }
}

const E: &str = "PA/nodes/ee000001";

#[test]
fn t22_the_scores() {
    Full::new(Some(49_999), |_| {}).swapped("a", "ee000001");
    Full::new(Some(50_000), |_| {}).stays("b");
    Full::new(Some(50_001), |_| {}).stays("b");
    Full::new(None, |_| {}).stays("e");
    let low = |points, other| {
        Full::new(Some(points), |mem| {
            mem.score("d0000009", other);
        })
    };
    low(30_000, 20_000).swapped("f", "d0000009");
    low(20_000, 20_000).swapped("f, both", "d0000009");
    let worth_more = Full::new(Some(60_000), |_| {});
    let list = vec![worth(worth_more.mem.decide(promote(PREF)), 60_001)];
    let out = worth_more.mem.night_of(list).run();
    assert_eq!(out.mem.opens("PA/jx000001"), ["ee000001"], "its own score");
}

#[test]
fn t22_what_never_leaves() {
    let ten = |change: fn(&mut Mem)| Full::new(Some(10_000), change);
    ten(|mem| mem.files.edit(E, |node| node.pinned = true)).stays("c, pinned");
    ten(|mem| mem.files.edit(E, |node| node.protected = true)).stays("c, protected");
    ten(|mem| mem.files.add(E, by_user("mine"))).stays("c, by the user");
    ten(|mem| mem.placed("ee000001")).stays("c, placed");
    ten(|mem| {
        let index = heading(Kind::AiFailure, false, vec![]);
        mem.files.add(E, index);
        mem.known("ee000001").score = None;
    })
    .stays("d");
    ten(|mem| {
        let index = heading(Kind::AiFailure, false, vec![]);
        mem.files.add(E, index);
    })
    .stays("d, with a score");
}

#[test]
fn t22_no_room_for_the_swap() {
    let plain = Full::new(Some(10_000), |mem| {
        mem.files.gone("PA/bench/zz000001");
        mem.benched(PREF, convention("one"));
    });
    let out = plain.mem.night([promote(PREF)]).run();
    assert_eq!(out.mem.text("PA/root"), plain.mem.text("PA/root"), "g");
    assert_eq!(out.mem.opens("PA/jx000001"), ["zz000001"], "g");

    for (over, swaps) in [(0, true), (1, false)] {
        let long = Full::new(Some(10_000), |mem| {
            longer(&mut mem.files, "PA/bench/zz000001", 100);
            let bench = mem.files.node("PA/bench/zz000001");
            let hash = svapna_dream::approved_hash(&bench);
            mem.known("zz000001").approved = Some(hash);
            let old = oracle::entry(&mem.files.node(E)).len();
            let most = 3_600 + over + old - oracle::entry(&bench).len();
            for k in (0..18).filter(|k| *k != 6) {
                let ids = mem.opens("PA/root");
                let bytes = oracle::entries(&mem.files, Some("PA"), &ids).len();
                let entry = format!("PA/nodes/{}", nth('d', k));
                longer(&mut mem.files, &entry, (most - bytes).min(LONGER));
            }
        });
        if swaps {
            long.swapped("h, at the limit", "ee000001");
        } else {
            long.stays("h");
        }
    }

    Full::new(Some(10_000), |mem| {
        let ids = |letter| (0..20).map(move |k| nth(letter, k));
        for id in ids('k').take(19).chain(ids('m')) {
            mem.live(&format!("PA/{id}"), convention(&id), 90_000);
        }
        let below: Vec<String> = ids('m').collect();
        let next = heading(
            Kind::ProjectConvention,
            true,
            opens(below.iter().map(String::as_str)),
        );
        mem.files.add("PA/nodes/jx000003", next);
        let below: Vec<String> = ids('k').take(19).chain(["jx000003".to_owned()]).collect();
        mem.files
            .join("PA/nodes/jx000001", opens(below.iter().map(String::as_str)));
    })
    .stays("i");
}

#[test]
fn t22_a_root_the_user_filled() {
    Full::new(Some(10_000), |mem| {
        for k in (0..18).filter(|k| *k != 6) {
            mem.placed(&nth('d', k));
        }
    })
    .swapped("j", "ee000001");

    let two = Full::new(Some(10_000), |mem| {
        mem.score("d0000009", 20_000);
        mem.benched("PA/zz000002", preference("two"));
    });
    let out = two.mem.night([promote(PREF), promote("PA/zz000002")]).run();
    let root = out.mem.opens("PA/root");
    assert_eq!(
        (root[8].as_str(), root[11].as_str()),
        ("zz000001", "zz000002")
    );
    assert_eq!(out.mem.opens("PA/jx000001"), ["ee000001", "d0000009"]);
}

#[test]
fn t77_each_in_turn_root_then_swap_then_index() {
    // One free place, and one entry that may go.
    let full = Full::new(Some(10_000), |mem| {
        mem.root("PA", |root| {
            root.links.retain(|link| link.to.as_str() != "d0000017");
        });
        mem.files.join("PA/nodes/jx000001", opens(["d0000017"]));
        for id in ["zz000002", "zz000003", "zz000004"] {
            mem.benched(&format!("PA/{id}"), preference(id));
        }
    });
    let mem = &full.mem;
    let list = [
        ("PA/zz000001", 50_000),
        ("PA/zz000002", 80_000),
        ("PA/zz000003", 50_000),
        ("PA/zz000004", 70_000),
    ];
    let list = list.map(|(at, score)| worth(mem.decide(promote(at)), score));
    let out = mem.night_of(list.into()).run();
    let root = out.mem.opens("PA/root");
    assert_eq!(root[19], "zz000002", "the highest takes the free place");
    assert_eq!(root[8], "zz000004", "the next one swaps");
    assert_eq!(out.mem.opens("PA/jx000001"), ["d0000017", "ee000001"]);
    let rest = out.mem.opens("PA/jx000002");
    assert_eq!(rest, ["zz000001", "zz000003"], "the rest, by id");
    assert_eq!(out.waits(), NONE);
}

#[test]
fn t21_two_preferences_and_one_place() {
    let mut mem = entries("PA", 18, preference("one"));
    let index = heading(Kind::UserPreference, false, vec![]);
    mem.files.add("PA/nodes/jx000002", index);
    mem.files.join("PA/root", opens(["jx000002"]));
    mem.benched("PA/zz000002", preference("two"));
    let out = mem.night([promote("PA/zz000002"), promote(PREF)]).run();
    assert_eq!(out.mem.opens("PA/root")[19], "zz000001", "k");
    assert_eq!(out.mem.opens("PA/jx000002"), ["zz000002"], "k");
}
