//! What a dream's write may not change, and what it says of its own (T-D3-11, 63, 66).

use svapna_memory::{
    Action, Author, CodeRef, DeleteReason, Format, Kind, NodeFile, RedactionValues, RefResult,
    RefResults, Rel, Source, new_refs,
};

use crate::build::*;
use crate::lab::diff;
use crate::mem::*;
use crate::nodes::stamp;

const PC2: &str = "PA/nodes/pc000002";
const PC4: &str = "PA/bench/pc000004";
const USERS: &str = "PA/nodes/pc000001";

type Change = fn(&mut NodeFile);

/// The fields a memory of either format has.
const FIELDS: [(&str, Change); 12] = [
    ("title", |node| node.title.push('x')),
    ("summary", |node| node.summary.push('x')),
    ("openWhen", |node| node.open_when.push('x')),
    ("body", |node| node.body.push_str("More.\n")),
    ("kind", |node| node.kind = Kind::UserPreference),
    ("a reference added", |node| {
        node.code_refs.push(code_ref("src/new.ts"));
    }),
    ("pinned", |node| node.pinned = !node.pinned),
    ("protected", |node| node.protected = !node.protected),
    ("created", |node| {
        node.created = stamp("2026-12-01T10:00:00Z");
    }),
    ("title and body", |node| {
        node.title.push('x');
        node.body.push_str("More.\n");
    }),
    ("three fields", |node| {
        node.title.push('x');
        node.summary.push('x');
        node.pinned = true;
    }),
    ("title and links", |node| {
        node.title.push('x');
        node.links.extend(conflicts(["vp000002"]));
    }),
];

/// The fields only a memory by dream with two references has.
const OF_DREAM: [(&str, Change); 11] = [
    ("a reference removed", |node| {
        node.code_refs.pop();
    }),
    ("references reordered", |node| node.code_refs.reverse()),
    ("a path", |node| node.code_refs[1].path.push('x')),
    ("a symbol", |node| {
        node.code_refs[1].symbol = Some("run".to_owned());
    }),
    ("a branch", |node| {
        node.code_refs[1].branch = Some("main".to_owned());
    }),
    ("a commit", |node| {
        node.code_refs[1].commit = COMMIT.replace('0', "1");
    }),
    ("stated", |node| node.stated = true),
    ("author", |node| node.author = Author::User),
    ("model", |node| node.author = by("model-b", "1")),
    ("dreamLogic", |node| node.author = by("model-a", "2")),
    ("v from 2 to 1", |node| node.format = Format::One),
];

fn by(model: &str, dream_logic: &str) -> Author {
    Author::Dream {
        model: Some(model.to_owned()),
        dream_logic: dream_logic.to_owned(),
    }
}

/// Fails unless a dream may not make this change to MEM-D, and anyone else may.
#[track_caller]
fn assert_stopped(what: &str, next: &Files, want: &[&str]) {
    assert_eq!(night(next), want, "{what}");
    assert_only_a_dream(what, mem_d(), next);
}

#[test]
fn t11_a_text_that_is_there() {
    let all = || FIELDS.into_iter().chain(OF_DREAM);
    let rows = all().map(|row| (PC2, row));
    let rows = rows.chain(all().map(|row| (PC4, row)));
    let rows = rows.chain(FIELDS.into_iter().map(|row| (USERS, row)));
    for (at, (what, change)) in rows {
        let next = mem_d().with(|t| t.edit(at, change));
        assert!(next != *mem_d(), "{at}: {what}");
        let want = format!("{at} dreamChangedText");
        assert_stopped(&format!("{at}: {what}"), &next, &[&want]);
    }
    let at = "PA/nodes/pxc00001";
    let next = mem_d().with(|t| t.edit(at, |node| node.holds = Some(Kind::Behavior)));
    assert_stopped("holds", &next, &["PA/nodes/pxc00001 dreamChangedText"]);
}

#[test]
fn t11_conflicts_of_a_live_memory() {
    let stopped = |what: &str, at: &str, change: Change| {
        let next = mem_d().with(|t| t.edit(at, change));
        let want = format!("{at} dreamChangedText");
        assert_stopped(what, &next, &[&want]);
    };
    stopped("gained", PC2, |node| {
        node.links.extend(conflicts(["pc000001"]));
    });
    stopped("gained by the user's", USERS, |node| {
        node.links.extend(conflicts(["pc000002"]));
    });
    stopped("lost, its target in the user scope", PC2, |node| {
        node.links.retain(|link| link.rel == Rel::Open);
    });
    stopped("one for another", PC2, |node| {
        node.links.retain(|link| link.rel == Rel::Open);
        node.links.extend(conflicts(["vp000002"]));
    });

    let base = mem_d().with(|t| t.join(PC2, conflicts(["pc000007", "pc000003"])));
    let lost = base.with(|t| {
        t.edit(PC2, |node| {
            let gone = |to: &str, rel| to == "pc000007" && rel == Rel::Conflicts;
            node.links.retain(|link| !gone(link.to.as_str(), link.rel));
        });
    });
    let dream = Some(Action::Dream);
    assert_eq!(on(&base, &lost, dream), [format!("{PC2} dreamChangedText")]);
    for (what, next) in [
        (
            "its target deleted",
            base.with(|t| delete(t, "PA/nodes/pc000003", &[DeleteReason::Faded])),
        ),
        (
            "its target benched",
            base.with(|t| bench(t, "PA/nodes/pc000003")),
        ),
    ] {
        assert_eq!(next.node(PC2).targets_of(Rel::Conflicts), 2, "{what}");
        assert_eq!(on(&base, &next, dream), NONE, "{what}");
    }
}

trait Targets {
    fn targets_of(&self, rel: Rel) -> usize;
}

impl Targets for NodeFile {
    fn targets_of(&self, rel: Rel) -> usize {
        self.links.iter().filter(|link| link.rel == rel).count()
    }
}

#[test]
fn t11_what_a_dream_may_change() {
    let grown: Change = |node| {
        node.evidence.push(from(Source::UserTyped));
        node.format = Format::Two;
    };
    let may: [(&str, &str, Change); 6] = [
        ("an open link gained", PC2, |node| {
            node.links.extend(opens(["pc000001"]));
        }),
        ("open links reordered", PC2, |node| node.links.reverse()),
        ("evidence", PC2, |node| {
            node.evidence.push(from(Source::ToolOutput));
        }),
        ("updated", PC2, |node| {
            node.updated = stamp("2026-12-22T22:00:00Z");
        }),
        ("a user's file with its first evidence", USERS, grown),
        ("the bench", PC4, |node| {
            node.links.extend(conflicts(["pc000001"]));
            node.evidence.push(from(Source::ToolOutput));
            node.updated = stamp("2026-12-22T22:00:00Z");
        }),
    ];
    for (what, at, change) in may {
        let next = mem_d().with(|t| t.edit(at, change));
        assert!(next != *mem_d(), "{what}");
        assert_eq!(night(&next), NONE, "{what}");
    }
    let next = mem_d().with(|t| {
        delete(t, "PA/nodes/pc000003", &[DeleteReason::Faded]);
        delete(t, "PA/bench/ph000003", &[DeleteReason::Stale]);
        bench(t, "PA/nodes/ph000001");
        promote(t, "pc000004");
        t.join("PA/nodes/pc000004", conflicts(["pc000001"]));
        let links = opens(["pc000007"]);
        t.add("PA/nodes/nx000001", index("nx1", Kind::Behavior, links));
        t.join("PA/root", opens(["nx000001"]));
    });
    assert_eq!(night(&next), NONE);
}

#[test]
fn t11_a_text_changed_on_the_way() {
    let ph1 = mem_d().with(|t| {
        bench(t, "PA/nodes/ph000001");
        t.edit("PA/bench/ph000001", |node| node.body.push_str("New.\n"));
    });
    assert_stopped("ph1", &ph1, &["PA/bench/ph000001 dreamChangedText"]);
    let pc4 = mem_d().with(|t| {
        promote(t, "pc000004");
        t.edit("PA/nodes/pc000004", |node| node.title.push('x'));
    });
    assert_stopped("pc4", &pc4, &["PA/nodes/pc000004 dreamChangedText"]);
    let lowered = mem_d().with(|t| {
        promote(t, "pc000004");
        t.edit("PA/nodes/pc000004", |node| node.format = Format::One);
    });
    assert_stopped("v", &lowered, &["PA/nodes/pc000004 dreamChangedText"]);
    let pe1 = mem_d().with(|t| {
        bench(t, "PA/nodes/pe000001");
        t.edit("PA/bench/pe000001", |node| node.body.push_str("New.\n"));
    });
    let want = [
        "PA/bench/pe000001 dreamChangedText",
        "PA/nodes/pe000001 dreamTouchedKept",
    ];
    assert_stopped("pe1", &pe1, &want);

    let base = mem_d().with(|t| t.edit(PC4, |node| node.protected = true));
    let next = base.with(|t| promote(t, "pc000004"));
    assert_eq!(on(&base, &next, Some(Action::Dream)), NONE);
}

fn results(rows: &[(&CodeRef, RefResult)]) -> RefResults {
    let mut results = RefResults::default();
    for (code_ref, result) in rows {
        results.insert(project_id("PA"), (*code_ref).clone(), *result);
    }
    results
}

fn both_promoted() -> Files {
    mem_d().with(|t| {
        promote(t, "pc000004");
        promote(t, "ph000003");
    })
}

#[test]
fn t63_references_that_leave_the_bench() {
    let [four, five, found] = ["src/four.ts", "src/five.ts", "src/found.ts"].map(code_ref);
    let (here, gone) = (RefResult::Present, RefResult::CommitMissing);
    let both = both_promoted();
    let dreams = |next: &Files, refs: Option<&RefResults>| {
        looked_up(mem_d(), next, Some(Action::Dream), refs)
    };
    let with_five =
        |five_is: &RefResult| results(&[(&four, here), (&five, *five_is), (&found, here)]);
    assert_eq!(dreams(&both, Some(&with_five(&here))), NONE, "a");
    let one = with_five(&gone);
    let want = ["PA/nodes/pc000004 codeRefNotFound #1 CommitMissing"];
    assert_eq!(dreams(&both, Some(&one)), want, "b");
    for action in [None, Some(Action::Restore)] {
        assert_eq!(looked_up(mem_d(), &both, action, Some(&one)), NONE, "h");
    }
    let never = [
        "PA/nodes/pc000004 codeRefNotFound #0 neverChecked",
        "PA/nodes/pc000004 codeRefNotFound #1 neverChecked",
        "PA/nodes/ph000003 codeRefNotFound #0 neverChecked",
    ];
    assert_eq!(dreams(&both, None), never, "c");
    assert_eq!(dreams(&both, Some(&results(&[]))), never, "c");

    let at = "PA/bench/ph000003";
    let base = mem_d().with(|t| {
        t.edit(at, |node| node.code_refs = vec![code_ref("app/.env")]);
    });
    let next = base.with(|t| promote(t, "ph000003"));
    let secret = ["PA/nodes/ph000003 secretRefPath path #0"];
    assert_eq!(on(&base, &next, Some(Action::Dream)), secret, "d");
    assert_eq!(on(&base, &next, None), NONE, "d, with no action");

    let next = mem_d().with(|t| {
        promote(t, "pc000004");
        t.edit("PA/nodes/pc000004", |node| {
            node.code_refs.push(code_ref("src/six.ts"));
        });
    });
    let want = [
        "PA/nodes/pc000004 codeRefNotFound #0 neverChecked",
        "PA/nodes/pc000004 codeRefNotFound #1 neverChecked",
        "PA/nodes/pc000004 codeRefNotFound #2 neverChecked",
        "PA/nodes/pc000004 dreamChangedText",
    ];
    assert_eq!(dreams(&next, None), want, "i");
}

/// The paths a write that makes this of MEM-D looks up first.
fn to_look_up(next: &Files, action: Option<Action>) -> Vec<String> {
    let changes = diff(mem_d(), next);
    let values = RedactionValues::default();
    let refs = new_refs(&changes, &mem_d().view(), &values, action);
    refs.into_iter()
        .map(|(project, code_ref)| {
            assert_eq!(project, project_id("PA"));
            code_ref.path
        })
        .collect()
}

#[test]
fn t63_references_nobody_looks_up() {
    let away: Edit = |t| bench(t, "PA/nodes/ph000001");
    let grown: Edit = |t| {
        t.edit("PA/nodes/ph000001", |node| {
            node.evidence.push(from(Source::ToolOutput));
        });
    };
    let new: Edit = |t| {
        let node = NodeFile {
            code_refs: vec![code_ref("src/gone.ts")],
            ..dreamt("new", Kind::ProjectPointer, Source::Repo)
        };
        t.add("PA/bench/ph000004", node);
    };
    let dream = Some(Action::Dream);
    for (what, edit) in [("e", away), ("f", grown), ("g", new)] {
        let next = mem_d().with(edit);
        assert_eq!(night(&next), NONE, "{what}");
        assert_eq!(looked_up(mem_d(), &next, dream, None), NONE, "{what}");
        assert_eq!(to_look_up(&next, dream), NONE, "{what}");
    }
    let mut looked = to_look_up(&both_promoted(), dream);
    looked.sort();
    assert_eq!(looked, ["src/five.ts", "src/found.ts", "src/four.ts"]);
    for action in [None, Some(Action::Edit)] {
        assert_eq!(to_look_up(&both_promoted(), action), NONE);
    }
}

fn on_the_bench(change: Change) -> Files {
    mem_d().with(|t| {
        let mut node = dreamt("new", Kind::ProjectConvention, Source::UserTyped);
        change(&mut node);
        t.add("PA/bench/nc000001", node);
    })
}

fn in_nodes(node: NodeFile) -> Files {
    mem_d().with(|t| {
        t.add("PA/nodes/nx000001", node);
        t.join("PA/root", opens(["nx000001"]));
    })
}

#[test]
fn t66_a_new_memory_is_the_dreams_own() {
    let rows: [(&str, Change); 5] = [
        ("b", |node| node.author = Author::User),
        ("c", |node| {
            node.format = Format::One;
            node.evidence = vec![from(Source::ToolOutput)];
        }),
        ("d, pinned", |node| node.pinned = true),
        ("d, protected", |node| node.protected = true),
        ("e", |node| {
            node.author = Author::User;
            node.format = Format::One;
            node.evidence.clear();
            node.pinned = true;
            node.protected = true;
        }),
    ];
    assert_eq!(night(&on_the_bench(|_| ())), NONE, "a");
    for (what, change) in rows {
        let next = on_the_bench(change);
        assert_stopped(what, &next, &["PA/bench/nc000001 dreamWroteOther"]);
    }
}

#[test]
fn t66_only_an_index_is_new_in_nodes() {
    let holding = || {
        let links = opens(["pc000007"]);
        index("nx1", Kind::ProjectConvention, links)
    };
    assert_eq!(night(&in_nodes(holding())), NONE, "a");
    let want = ["PA/nodes/nx000001 dreamWroteOther"];
    let pinned = NodeFile {
        pinned: true,
        ..holding()
    };
    let protected = NodeFile {
        protected: true,
        ..holding()
    };
    for (what, node) in [
        ("d, pinned", pinned),
        ("d, protected", protected),
        (
            "j, a convention",
            dreamt("new", Kind::ProjectConvention, Source::UserTyped),
        ),
        (
            "j, a preference",
            dreamt("new", Kind::UserPreference, Source::UserTyped),
        ),
        (
            "j, an index without holds",
            dreamt("new", Kind::Index, Source::UserTyped),
        ),
    ] {
        assert_stopped(what, &in_nodes(node), &want);
    }
}

#[test]
fn t66_a_first_root_and_a_move() {
    let next = mem_d().with(|t| {
        t.root("PC", ["cx000001"]);
        t.add("PC/nodes/cx000001", index("cx1", Kind::Behavior, vec![]));
        let mut node = dreamt("cc1", Kind::ProjectConvention, Source::UserTyped);
        node.evidence = vec![evidence("PC", "NODE-TEXT seen")];
        t.add("PC/bench/cc000001", node);
    });
    assert_eq!(night(&next), NONE, "f");
    let next = mem_d().with(|t| {
        bench(t, "PA/nodes/pc000003");
        promote(t, "pc000004");
    });
    assert_eq!(night(&next), NONE, "i");
}

#[test]
fn t66_why_a_dream_deletes() {
    use DeleteReason::{Dropped, Faded, Stale, Undone, UserDeleted, UserRejected};
    let own: [&[DeleteReason]; 4] = [&[Faded], &[Stale], &[Dropped], &[Faded, Stale, Dropped]];
    let other: [&[DeleteReason]; 5] = [
        &[UserDeleted],
        &[UserRejected],
        &[Undone],
        &[Faded, UserDeleted],
        &[Undone, Stale],
    ];
    for (at, id) in [("PA/nodes/pc000003", "pc000003"), (PC4, "pc000004")] {
        for reasons in own {
            let next = mem_d().with(|t| delete(t, at, reasons));
            assert_eq!(night(&next), NONE, "{at}: {reasons:?}");
        }
        for reasons in other {
            let next = mem_d().with(|t| delete(t, at, reasons));
            let want = format!("PA/tombstones/{id} dreamWroteOther");
            assert_stopped(&format!("{at}: {reasons:?}"), &next, &[&want]);
        }
    }
}
