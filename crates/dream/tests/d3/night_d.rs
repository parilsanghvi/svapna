//! NIGHT-D, the decisions most cases use, and MEM-D after it, worked out by hand (T-D3-24).

use svapna_memory::{Kind, NodeFile, Rel};

use crate::build::*;
use crate::lab::*;
use crate::mem::{heading, move_file};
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

/// MEM-D once NIGHT-D is in it.
pub fn after_d() -> Files {
    Mem::d().files.with(|t| {
        let links = |t: &mut Files, at: &str, ids: &[&str]| {
            t.edit(at, |node| node.links = opens(ids.iter().copied()));
        };
        links(t, "user/nodes/vxb00001", &["vb000001", "vb000002"]);
        move_file(t, "user/bench/vb000002", "user/nodes/vb000002");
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
        move_file(t, "PA/nodes/ph000001", "PA/bench/ph000001");
        move_file(t, "PA/bench/ph000003", "PA/nodes/ph000003");
        links(t, "PA/nodes/pxh00001", &["ph000003"]);
        move_file(t, "PA/bench/pc000004", "PA/nodes/pc000004");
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
    })
}
