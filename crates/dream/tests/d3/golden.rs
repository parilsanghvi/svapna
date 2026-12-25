//! The golden night: MEM-D and NIGHT-D, with the tree worked out by hand (T-D3-24).

use svapna_dream::Change;
use svapna_memory::{Kind, NodeFile, Rel};

use crate::build::*;
use crate::lab::*;
use crate::mem::{NONE, heading};
use crate::nodes::stamp;

pub fn night_d() -> Night {
    let mem = Mem::d();
    let new = convention("A new convention");
    mem.night([
        fade("PA/pc000003"),
        hide("PA/ph000001"),
        demote("PA/pp000001"),
        learn("PA/pc000002", [typed(9)]),
        promote_against("PA/pc000004", &["pc000001"]),
        promote("user/vb000002"),
        unbench("PA/ph000003"),
        bench("PA/pc000005", new),
    ])
}

#[test]
fn t24_the_golden_night() {
    let night = night_d();
    let out = night.run();
    assert_eq!((out.waits(), out.faults()), (vec![], vec![]));
    assert_eq!(out.told(), NONE);

    let want = night.mem.files.with(|t| {
        let links = |t: &mut Files, at: &str, ids: &[&str]| {
            t.edit(at, |node| node.links = opens(ids.iter().copied()));
        };
        links(t, "user/nodes/vxb00001", &["vb000001", "vb000002"]);
        crate::mem::move_file(t, "user/bench/vb000002", "user/nodes/vb000002");
        let root = ["pc000001", "pxc00001", "pxh00001", "pk000001", "nx000001"];
        links(t, "PA/root", &root);
        let index = NodeFile {
            created: stamp(NIGHT),
            ..heading(Kind::UserPreference, false, opens(["pp000001"]))
        };
        t.add("PA/nodes/nx000001", index);
        let index = ["pc000002", "pe000001", "pc000004"];
        links(t, "PA/nodes/pxc00001", &index);
        t.edit("PA/nodes/pc000002", |node| {
            node.links = opens(["pc000006", "pc000007"]);
            node.links.push(link("vp000001", Rel::Conflicts));
            node.evidence.push(typed(9));
        });
        t.gone("PA/nodes/pc000003");
        t.raw("PA/tombstones/pc000003", crate::gold::T3);
        crate::mem::move_file(t, "PA/nodes/ph000001", "PA/bench/ph000001");
        crate::mem::move_file(t, "PA/bench/ph000003", "PA/nodes/ph000003");
        links(t, "PA/nodes/pxh00001", &["ph000003"]);
        crate::mem::move_file(t, "PA/bench/pc000004", "PA/nodes/pc000004");
        t.join("PA/nodes/pc000004", conflicts(["pc000001"]));
        t.add("PA/bench/pc000005", convention("A new convention"));
        for at in [
            "user/nodes/vxb00001",
            "user/nodes/vb000002",
            "PA/root",
            "PA/nodes/nx000001",
            "PA/nodes/pxc00001",
            "PA/nodes/pc000002",
            "PA/bench/ph000001",
            "PA/nodes/ph000003",
            "PA/nodes/pxh00001",
            "PA/nodes/pc000004",
            "PA/bench/pc000005",
        ] {
            t.edit(at, |node| node.updated = stamp(NIGHT));
        }
    });
    let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).expect("utf-8");
    for (path, bytes) in &want.0 {
        let got = out.mem.files.0.get(path).map(|bytes| text(bytes));
        assert_eq!(got, Some(text(bytes)), "{path}");
    }
    let paths = |files: &Files| files.0.keys().cloned().collect::<Vec<_>>();
    assert_eq!(paths(&out.mem.files), paths(&want));
    assert_eq!(out.built.files.len(), 17);
}

#[test]
fn t24_its_ledger_lines() {
    let night = night_d();
    let out = night.run();
    let mut want: Vec<Change> = night.list.iter().flat_map(|d| d.own.clone()).collect();
    assert_eq!(out.built.changes.len(), want.len());
    for change in &out.built.changes {
        let at = want.iter().position(|other| other == change);
        want.remove(at.expect("one of the operations' own"));
    }
    assert_eq!(want, []);
    let mut keys = out.keys();
    keys.retain(|key| !key.starts_with("source") && !key.starts_with("approved"));
    keys.sort_unstable();
    let bench = |id: &str, state: &str| format!("bench:{id}:{state}:{TONIGHT}");
    let want = [
        bench("pc000004", "None"),
        bench("pc000005", "Probation"),
        bench("ph000001", "Stale"),
        bench("ph000003", "None"),
        bench("vb000002", "None"),
        "scoreSet:pc000004:promoted".to_owned(),
        "scoreSet:vb000002:promoted".to_owned(),
    ];
    assert_eq!(keys, want);
    let set = out.mem.state.ledger.nodes[&crate::nodes::id("pc000004")].score;
    assert_eq!(set, Some(FIFTY));
}
