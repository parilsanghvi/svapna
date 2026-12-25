//! MEM-D, the memory most cases start from, and what a night and a user do to it.

use std::sync::OnceLock;

use svapna_memory::{
    Action, Author, DeleteReason, Evidence, Format, Kind, Link, NodeFile, RefResults, Source,
    Tombstone,
};

use crate::build::*;
use crate::gold::{G1, G3, G4, G5, T1};
use crate::judge::{briefs, check_as, gathered};

pub const NONE: [&str; 0] = [];

pub const SOURCES: [Source; 6] = [
    Source::UserTyped,
    Source::UserPasted,
    Source::Repo,
    Source::ToolOutput,
    Source::UserReply,
    Source::HarnessFact,
];

/// One item of evidence from here, with a question where one belongs.
pub fn from(source: Source) -> Evidence {
    Evidence {
        source,
        question: (source == Source::UserReply).then(|| "NODE-TEXT asked?".to_owned()),
        ..evidence("PA", "NODE-TEXT seen")
    }
}

/// A memory by dream of format 2, resting on one item from here.
pub fn dreamt(title: &str, kind: Kind, source: Source) -> NodeFile {
    NodeFile {
        format: Format::Two,
        kind,
        author: dream(),
        evidence: vec![from(source)],
        ..n(title)
    }
}

pub fn index(title: &str, holds: Kind, links: Vec<Link>) -> NodeFile {
    NodeFile {
        kind: Kind::Index,
        holds: Some(holds),
        links,
        evidence: Vec::new(),
        author: Author::Dream {
            model: None,
            dream_logic: "1".to_owned(),
        },
        ..dreamt(title, Kind::Index, Source::UserTyped)
    }
}

/// PL2's table: a kind, the title of its index and of the one that follows it, their summary and when to open them.
pub const PL2: [(Kind, [&str; 4]); 5] = [
    (
        Kind::UserPreference,
        [
            "Preferences",
            "More preferences",
            "How the user wants things done.",
            "choosing how to do something the user may have a view on",
        ],
    ),
    (
        Kind::Behavior,
        [
            "How the user works",
            "More how the user works",
            "Habits seen over time, each with its situation.",
            "planning a longer task",
        ],
    ),
    (
        Kind::ProjectConvention,
        [
            "Project conventions",
            "More project conventions",
            "Rules and habits of this project.",
            "adding or changing code here",
        ],
    ),
    (
        Kind::ProjectPointer,
        [
            "Where things are",
            "More where things are",
            "Places in this project and when to look there.",
            "looking for something in this project",
        ],
    ),
    (
        Kind::AiFailure,
        [
            "Lessons learned",
            "More lessons learned",
            "Things that went wrong here before.",
            "starting work like something done before",
        ],
    ),
];

/// The index a dream makes for a kind, or the one that follows it when `more`.
pub fn heading(holds: Kind, more: bool, links: Vec<Link>) -> NodeFile {
    let row = PL2.iter().find(|(kind, _)| *kind == holds);
    let [first, second, summary, open_when] = row.expect("a kind with an index").1;
    NodeFile {
        summary: summary.to_owned(),
        open_when: open_when.to_owned(),
        ..index(if more { second } else { first }, holds, links)
    }
}

fn convention(title: &str) -> NodeFile {
    dreamt(title, Kind::ProjectConvention, Source::UserTyped)
}

pub fn mem_d() -> &'static Files {
    static TREE: OnceLock<Files> = OnceLock::new();
    TREE.get_or_init(|| {
        let mut t = Files::default();
        t.root("user", ["vp000001", "vp000002", "vxb00001"]);
        let kind = Kind::UserPreference;
        t.add("user/nodes/vp000001", NodeFile { kind, ..n("vp1") });
        t.add(
            "user/nodes/vp000002",
            dreamt("vp2", kind, Source::UserTyped),
        );
        let holds = index("vxb1", Kind::Behavior, opens(["vb000001"]));
        t.add("user/nodes/vxb00001", holds);
        t.raw("user/nodes/vb000001", G1);
        let habit = dreamt("vb2", Kind::Behavior, Source::UserTyped);
        t.add("user/bench/vb000002", habit);
        in_pa(&mut t);
        t.root("PB", ["bc000001"]);
        t.add("PB/nodes/bc000001", n("bc1"));
        t
    })
}

fn in_pa(t: &mut Files) {
    let open = ["pc000001", "pxc00001", "pp000001", "pxh00001", "pk000001"];
    t.root("PA", open);
    t.add("PA/nodes/pc000001", n("pc1"));
    t.raw("PA/nodes/pxc00001", G5);
    let mut links = opens(["pc000003", "pc000007"]);
    links.extend(conflicts(["vp000001"]));
    let code_refs = vec![code_ref("src/one.ts"), code_ref("src/two.ts")];
    t.add(
        "PA/nodes/pc000002",
        NodeFile {
            links,
            code_refs,
            ..convention("pc2")
        },
    );
    let links = opens(["pc000006"]);
    t.add(
        "PA/nodes/pc000003",
        NodeFile {
            links,
            ..convention("pc3")
        },
    );
    t.add("PA/nodes/pc000006", convention("pc6"));
    t.add("PA/nodes/pc000007", convention("pc7"));
    let protected = true;
    t.add(
        "PA/nodes/pe000001",
        NodeFile {
            protected,
            ..convention("pe1")
        },
    );
    t.raw("PA/nodes/pp000001", G3);
    let holds = index("pxh1", Kind::ProjectPointer, opens(["ph000001"]));
    t.add("PA/nodes/pxh00001", holds);
    t.raw("PA/nodes/ph000001", G4);
    let pinned = true;
    t.add(
        "PA/nodes/pk000001",
        NodeFile {
            pinned,
            ..convention("pk1")
        },
    );
    let code_refs = vec![code_ref("src/four.ts"), code_ref("src/five.ts")];
    t.add(
        "PA/bench/pc000004",
        NodeFile {
            code_refs,
            ..convention("pc4")
        },
    );
    let code_refs = vec![code_ref("src/found.ts")];
    t.add(
        "PA/bench/ph000003",
        NodeFile {
            code_refs,
            ..dreamt("ph3", Kind::ProjectPointer, Source::Repo)
        },
    );
    t.raw("PA/tombstones/pg000001", T1);
}

/// Moves a file as it is; its links and those to it stay.
pub fn move_file(t: &mut Files, from: &str, to: &str) {
    let bytes = t.0.remove(&full(from)).expect("a file to move");
    t.0.insert(full(to), bytes);
}

pub fn in_bench(at: &str) -> String {
    at.replace("/nodes/", "/bench/")
}

/// Takes a file out for these reasons, with every link to it; `pc000006` goes under `pc000002` when its parent leaves.
pub fn delete(t: &mut Files, at: &str, reason: &[DeleteReason]) {
    let node = t.node(at);
    t.gone(at);
    let tomb = at.replace("/nodes/", "/tombstones/");
    let tomb = tomb.replace("/bench/", "/tombstones/");
    t.tomb(&tomb, Tombstone::because(&node, deleted(), reason.to_vec()));
    leave(t, at);
}

/// Moves a memory to `bench/`, with every link to it gone.
pub fn bench(t: &mut Files, at: &str) {
    move_file(t, at, &in_bench(at));
    leave(t, at);
}

fn leave(t: &mut Files, at: &str) {
    let id = at.rsplit('/').next().expect("an id");
    t.unlink(id);
    if id == "pc000003" {
        t.join("PA/nodes/pc000002", opens(["pc000006"]));
    }
}

/// Moves a bench file of PA under the project's index.
pub fn promote(t: &mut Files, id: &str) {
    move_file(t, &format!("PA/bench/{id}"), &format!("PA/nodes/{id}"));
    t.join("PA/nodes/pxc00001", opens([id]));
}

/// What the checker says of a write that turns `base` into `next`.
pub fn on(base: &Files, next: &Files, action: Option<Action>) -> Vec<String> {
    looked_up(base, next, action, Some(&gathered(next)))
}

pub fn looked_up(
    base: &Files,
    next: &Files,
    action: Option<Action>,
    refs: Option<&RefResults>,
) -> Vec<String> {
    briefs(&check_as(next, Some(base), &[], refs, action))
}

/// The same for a night on MEM-D.
pub fn night(next: &Files) -> Vec<String> {
    on(mem_d(), next, Some(Action::Dream))
}

/// Fails unless the change is fine when the user makes it, and when nobody says who did.
#[track_caller]
pub fn assert_only_a_dream(what: &str, base: &Files, next: &Files) {
    for action in [
        None,
        Some(Action::Edit),
        Some(Action::Delete),
        Some(Action::Relink),
    ] {
        assert_eq!(on(base, next, action), NONE, "{what}: {action:?}");
    }
}
