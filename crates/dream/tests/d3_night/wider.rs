//! What the agent is shown for the new kinds and the longer heading counts when a night is written (T-D3-57).

use svapna_memory::{Kind, NodeFile, Source};

use crate::build::{conflicts, opens};
use crate::lab::*;
use crate::oracle::{open, pad};
use crate::rig::Place;

const USERS: &str = "user/nodes/vp000002";

/// MEM-D where PA's bench holds `pc000008`, which conflicts with a user memory that is `size` bytes once it is live.
fn against(size: usize) -> Night {
    let mem = Mem::d().with(|mem| mem.benched("PA/pc000008", convention("Eight")));
    let live = mem.files.with(|t| {
        crate::mem::move_file(t, "PA/bench/pc000008", "PA/nodes/pc000008");
        t.join("PA/nodes/pc000008", conflicts(["vp000002"]));
        t.join("PA/root", opens(["pc000008"]));
        pad(t, Some("PA"), USERS, size);
    });
    assert_eq!(open(&live, Some("PA"), &live.node(USERS)).len(), size);
    let padded = live.0[&crate::build::full(USERS)].clone();
    let mem = mem.with(|mem| mem.files.raw(USERS, padded));
    mem.night([
        promote_against("PA/pc000008", &["vp000002"]),
        promote("PA/pc000004"),
    ])
}

#[test]
fn t57_a_promotion_and_the_longer_heading() {
    let place = Place::begun("heading-fits", against(6_000));
    let out = place.applies("6,000 bytes");
    assert_eq!(out.applied(), ["Promote pc000004", "Promote pc000008"]);

    let place = Place::begun("heading-too-long", against(6_001));
    let out = place.applies("6,001 bytes");
    assert_eq!(out.applied(), ["Promote pc000004"], "the rest of the night");
    assert_eq!(out.waits(), ["Promote pc000008 openOutputTooLarge"]);
    assert_eq!(
        place.program.built().len(),
        1,
        "it is seen before the checker"
    );
}

/// A habit on the bench whose output is `size` bytes once it is live.
fn habit(size: usize) -> Night {
    let mut mem = Mem::d();
    let node = of_kind("A habit", Kind::Behavior);
    let live = mem.files.with(|t| {
        t.add("user/nodes/vb000008", node.clone());
        pad(t, None, "user/nodes/vb000008", size);
    });
    let body = live.node("user/nodes/vb000008").body;
    mem.benched("user/vb000008", NodeFile { body, ..node });
    mem.night([promote("user/vb000008"), promote("PA/pc000004")])
}

#[test]
fn t57_a_promotion_and_the_fixed_line() {
    let out = Place::begun("habit-fits", habit(6_000)).applies("6,000 bytes");
    assert_eq!(out.applied(), ["Promote pc000004", "Promote vb000008"]);
    // The bench is measured too, so a longer one can't be there: the room goes with the conflict it is promoted with.
    let mut night = habit(5_990);
    night.list[0] = night
        .mem
        .decide(promote_against("user/vb000008", &["vb000001"]));
    let out = Place::begun("habit-too-long", night).applies("over 6,000 bytes");
    assert_eq!(out.applied(), ["Promote pc000004"]);
    assert_eq!(out.waits(), ["Promote vb000008 openOutputTooLarge"]);
}

/// Evidence makes one of two old memories `v = 2`, and this one's output `size` bytes and the longer heading.
fn widened(at: &str, size: usize) {
    let ours = "PA/nodes/pc000009";
    let mem = Mem::d().with(|mem| {
        mem.files.edit("PA/nodes/pc000002", |node| {
            node.links
                .retain(|link| link.to != crate::nodes::id("vp000001"));
        });
        let node = NodeFile {
            links: conflicts(["vp000001"]),
            ..by_user("Nine")
        };
        mem.live("PA/pc000009", node, FIFTY);
        mem.files.join("PA/root", opens(["pc000009"]));
        pad(&mut mem.files, Some("PA"), at, size);
    });
    let item = said(9, "2026-12-20", Source::UserTyped);
    let ops = [learn("PA/pc000009", [item]), promote("PA/pc000004")];
    let place = Place::begun("wider", mem.night(ops));
    let out = place.applies("the longer heading");
    if size + 64 <= 6_000 {
        let both = ["AddEvidence pc000009", "Promote pc000004"];
        assert_eq!(out.applied(), both, "{size}");
        return;
    }
    assert_eq!(out.applied(), ["Promote pc000004"], "the rest of the night");
    assert_eq!(out.waits(), ["AddEvidence pc000009 openOutputTooLarge"]);
    assert_eq!(out.mem.text(ours), mem.text(ours), "it keeps its bytes");
}

#[test]
fn t57_evidence_that_widens_its_own_heading() {
    widened("PA/nodes/pc000009", 5_936);
    widened("PA/nodes/pc000009", 5_937);
}

#[test]
fn t57_evidence_that_widens_the_heading_of_the_other_one() {
    widened("user/nodes/vp000001", 5_936);
    widened("user/nodes/vp000001", 5_937);
}
