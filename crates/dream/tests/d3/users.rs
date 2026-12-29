//! What the user edited stays theirs, night after night (T-D3-49).

use crate::lab::*;
use crate::raw::{Look, raw_name};

const EDITED: [&str; 3] = [
    "PA/nodes/pc000002",
    "PA/bench/pc000004",
    "PA/nodes/pxc00001",
];

#[test]
fn t49_forty_nights_after_an_edit() {
    let mut mem = Mem::d();
    for at in EDITED {
        mem.files.edit(at, |node| {
            node.title.push_str(" mine");
            node.protected = true;
        });
    }
    let texts = |mem: &Mem| {
        let look = Look::at(&mem.files);
        let of = |id: &str| {
            let name = raw_name(&format!("PA/{id}"));
            let raw = look.live.get(&name).or_else(|| look.bench.get(&name));
            let (fields, body) = raw.expect("it is there").text();
            (fields, body.to_owned())
        };
        ["pc000002", "pc000004", "pxc00001"].map(of)
    };
    let before = texts(&mem);
    for number in 0..40 {
        let mut ops = vec![learn("PA/pc000002", [typed(100 + number)])];
        for at in ["PA/pc000002", "PA/pxc00001"] {
            ops.extend([fade(at), hide(at), demote(at)]);
        }
        if number == 0 {
            ops.push(promote("PA/pc000004"));
        } else {
            ops.extend([fade("PA/pc000004"), hide("PA/pc000004")]);
        }
        let out = mem.night(ops).run();
        let mut want = vec!["AddEvidence pc000002"];
        want.extend((number == 0).then_some("Promote pc000004"));
        assert_eq!(out.applied(), want, "night {number}");
        for id in ["pc000002", "pxc00001"] {
            let kept = format!("kept {id}");
            assert!(out.told().contains(&kept), "night {number}: {id}");
        }
        mem = out.mem;
        assert_eq!(texts(&mem), before, "night {number}");
    }
    assert!(mem.has("PA/pc000004", "nodes"), "the user's text goes live");
    assert!(mem.opens("PA/pxc00001").contains(&"pc000002".to_owned()));
}

#[test]
fn t49_a_benched_one_is_never_deleted() {
    let mut mem = Mem::d();
    mem.files.edit("PA/bench/pc000004", |node| {
        node.body.push_str("Mine.\n");
        node.protected = true;
    });
    let dropped = delete("PA/pc000004", svapna_memory::DeleteReason::Dropped);
    let out = mem.night([dropped]).run();
    assert_eq!(out.changed(), Vec::<String>::new());
    assert_eq!(out.told(), ["kept pc000004"]);
}
