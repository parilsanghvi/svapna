//! What the first night after a fresh start makes of the bench it finds (T-D3-65); the real history is in `d3_night`.

use crate::build::*;
use crate::lab::*;
use crate::mem::NONE;
use crate::raw::{Look, raw_name};

/// MEM-D with these convention memories on PA's bench, of which the ledger knows nothing.
fn unknown(ids: &[&str]) -> Mem {
    Mem::d().with(|mem| {
        for id in ids {
            mem.files.add(&format!("PA/bench/{id}"), convention(id));
        }
    })
}

/// A night with nothing decided, after a fresh start that found these on the bench.
fn after(mem: &Mem, found: &[(&str, bool)]) -> Night {
    let mut night = mem.night([]);
    let own = |(id, was_live): &(&str, bool)| (name(&format!("PA/{id}")), *was_live);
    night.before_fresh = found.iter().map(own).collect();
    night
}

fn protect(mem: &mut Mem, id: &str) {
    mem.files.edit(&format!("PA/bench/{id}"), |node| {
        node.title.push_str(" mine");
        node.protected = true;
    });
}

#[test]
fn t65_what_was_never_live_goes() {
    let mem = unknown(&["fa000001"]);
    let night = after(&mem, &[("fa000001", false)]);
    let out = night.run();
    assert_eq!(out.applied(), ["Delete fa000001"]);
    assert_eq!(
        out.changed(),
        ["PA/bench/fa000001", "PA/tombstones/fa000001"]
    );
    assert_eq!((out.keys(), out.told()), (vec![], vec![]));
    let stone = out.mem.text("PA/tombstones/fa000001");
    assert!(stone.contains("reason = [\"dropped\"]"), "{stone}");
}

#[test]
fn t65_what_was_live_once_is_live_again() {
    for edited in [false, true] {
        let mut mem = unknown(&["fc000001"]);
        if edited {
            protect(&mut mem, "fc000001");
        }
        let out = after(&mem, &[("fc000001", true)]).run();
        assert_eq!(out.applied(), ["Unbench fc000001"], "edited: {edited}");
        assert!(
            out.mem
                .opens("PA/pxc00001")
                .contains(&"fc000001".to_owned())
        );
        assert_eq!((out.keys(), out.told()), (vec![], vec![]));
        let raw = &Look::at(&out.mem.files).live[&raw_name("PA/fc000001")];
        assert_eq!(raw.has("protected", "true"), edited);
    }
}

#[test]
fn t65_what_the_user_edited_or_wrote_stays() {
    let mut mem = unknown(&["fd000001"]);
    protect(&mut mem, "fd000001");
    mem.files.add("PA/bench/fd000002", by_user("by the user"));
    let found = [("fd000001", false), ("fd000002", false)];
    let mut night = after(&mem, &found);
    night.list = vec![mem.decide(promote("PA/fd000001"))];
    let out = night.run();
    assert_eq!((out.changed(), out.keys()), (vec![], vec![]));
    assert_eq!(out.told(), ["outside fd000001", "outside fd000002"]);
}

#[test]
fn t65_what_came_after_the_fresh_start() {
    let mut mem = unknown(&["fe000001", "ff000001"]);
    let hash = svapna_dream::approved_hash(&mem.files.node("PA/bench/ff000001"));
    mem.known("ff000001").approved = Some(hash);
    let out = after(&mem, &[]).run();
    assert_eq!(out.changed(), NONE);
    assert_eq!(out.told(), ["outside fe000001"]);
    assert_eq!(out.keys(), [format!("bench:ff000001:probation:{TONIGHT}")]);
}

#[test]
fn t65_what_the_ledger_knows_again_is_left_alone() {
    let mut mem = unknown(&["fa000001"]);
    let node = mem.files.node("PA/bench/fa000001");
    mem.benched("PA/fa000001", node);
    let out = after(&mem, &[("fa000001", false)]).run();
    assert_eq!(out.changed(), NONE, "a user may have brought it back since");
}

#[test]
fn t65_a_title_taken_since_and_a_refusal() {
    let mut mem = unknown(&["fc000001"]);
    mem.live("PA/zz000009", convention("fc000001"), 50_000);
    mem.files.join("PA/root", opens(["zz000009"]));
    let out = after(&mem, &[("fc000001", true)]).run();
    assert_eq!(out.changed(), NONE);
    assert_eq!(out.waits(), ["Unbench fc000001 duplicateTitle"]);

    let mem = unknown(&["fa000001"]);
    let mut night = after(&mem, &[("fa000001", false)]);
    let key = fade("PA/fa000001").key();
    night.refused.insert(key, "secret".to_owned());
    let out = night.run();
    assert_eq!(out.changed(), NONE);
    assert_eq!(out.waits(), ["Delete fa000001 secret"]);
}
