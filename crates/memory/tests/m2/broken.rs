//! Files that didn't parse, and a file that can't be read (T-M2-07, 12).

use svapna_memory::{CheckHook, MemoryChecker, RedactionValues};

use crate::build::*;
use crate::judge::*;
use crate::oracle::pad;
use crate::valid::*;

const NONE: [&str; 0] = [];
/// A file no path takes.
const BROKEN: &str = "+++\nv = 1\nbroken\n";

/// PA with an orphan, an output of 6,001 bytes and a root of 3,601.
fn three_wrong() -> Files {
    let mut t = base();
    t.add("PA/nodes/t5v6w7y8", n("Nothing links here"));
    pad(&mut t, Some("PA"), "PA/nodes/aaaaaaa2", 6_001);
    for k in 0..8 {
        let title = format!("{}{}", nth('a', k), "t".repeat(72));
        let hint = if k == 7 { 100 } else { 160 };
        let node = fields(&title, &"s".repeat(200), &"w".repeat(hint));
        t.add(&format!("PA/nodes/{}", nth('a', k)), node);
        t.join("PA/root", opens([nth('a', k).as_str()]));
    }
    t
}

#[test]
fn t07_a_scope_with_a_broken_node() {
    let whole = three_wrong();
    let got = found(&whole);
    let want = ["openOutputTooLarge", "orphan", "rootTooLarge"];
    assert_eq!(codes(&got), want, "{got:?}");
    let t = whole.with(|t| {
        t.join("PA/nodes/aaaaaaa2", opens([N1]));
        t.raw("PA/nodes/k3m9q2xa", BROKEN);
        t.add("PA/nodes/f8g9h0j1", n("a\ttab"));
    });
    let want = ["PA/nodes/f8g9h0j1 badCharacter title U+0009@1"];
    assert_eq!(found(&t), want);
    assert_eq!(against(&base(), &t), want);
}

#[test]
fn t07_a_broken_root() {
    let base = base();
    let t = three_wrong().with(|t| {
        t.raw("PA/root", BROKEN);
        t.add("PA/nodes/f8g9h0j1", n("a\ttab"));
    });
    let want = ["PA/nodes/f8g9h0j1 badCharacter title U+0009@1"];
    assert_eq!(found(&t), want);
    assert_eq!(against(&base, &t), want);
}

#[test]
fn t07_a_broken_node_of_the_user() {
    let base = base().with(|t| t.join("PA/root", opens([V2])));
    let t = base.with(|t| {
        t.raw("user/nodes/vvvvvvv2", BROKEN);
        t.add("PA/nodes/t5v6w7y8", n("Nothing links here"));
    });
    let want = ["PA/nodes/t5v6w7y8 orphan"];
    assert_eq!(found(&t), want);
    assert_eq!(against(&base, &t), want);
}

#[test]
fn t07_a_broken_tombstone() {
    let base = base();
    let t = base.with(|t| t.raw("PA/tombstones/ggggggg1", BROKEN));
    assert_eq!(found(&t), NONE);
    let want = ["PA/tombstones/ggggggg1 tombstoneChanged"];
    assert_eq!(against(&base, &t), want);
}

#[test]
fn t07_a_broken_file_whose_id_is_also_benched() {
    let base = base();
    let t = base.with(|t| t.raw("PA/nodes/hhhhhhh1", BROKEN));
    let want = ["PA/bench/hhhhhhh1 duplicateId PA/bench/hhhhhhh1 PA/nodes/hhhhhhh1"];
    assert_eq!(found(&t), want);
    assert_eq!(against(&base, &t), want);
}

#[test]
fn t07_every_file_broken_in_turn() {
    let vt = vt();
    for path in vt.0.keys() {
        let at = short(path.as_str());
        let t = vt.with(|t| t.raw(&at, BROKEN));
        assert_eq!(found(&t), NONE, "{at}");
    }
}

#[test]
fn t12_a_failed_read_ends_the_check() {
    let base = base();
    let next = base.with(|t| {
        t.edit("PA/nodes/aaaaaaa1", |node| {
            node.immune = true;
            node.summary.clear();
        });
    });
    assert_eq!(against(&base, &next).len(), 2);
    let none = RedactionValues::default();
    let before = base.view();
    let got = MemoryChecker::new().check(
        &next.view().failing("PA/nodes/aaaaaaa2"),
        Some(&before),
        &none,
        None,
        None,
    );
    assert_eq!(briefs(&got), ["PA/nodes/aaaaaaa2 unreadable"]);
    let got = MemoryChecker::new().check(&next.view().failing("PA/root"), None, &none, None, None);
    assert_eq!(briefs(&got), ["PA/root unreadable"]);
}
