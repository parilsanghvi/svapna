//! A dream's writes, made by hand, into a real memory (T-D3-03, 10, 12, 15).

use std::collections::BTreeMap;

use svapna_memory::DeleteReason::{Faded, UserDeleted};
use svapna_memory::{
    Action, CommitId, Format, Hash, Kind, LiveRef, MemoryView, Moved, NodeFile, Problem,
    RunWriteError, Source, StateName, WriteInputs, render_open,
};
use svapna_store::RunId;

use crate::build::*;
use crate::h::far;
use crate::judge::{briefs, gathered, values};
use crate::lab::{Home, diff, inputs, refused};
use crate::mem::*;
use crate::nodes::stamp;
use crate::oracle;

const RUN: &str = "019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e01";

fn dreams(home: &Home, old: &Files, new: &Files) -> Result<CommitId, RunWriteError> {
    let inputs = WriteInputs {
        values: values(&[]),
        refs: Some(gathered(new)),
    };
    let run = RunId::parse(RUN).expect("a run id");
    let changes = diff(old, new);
    home.repo().write_run(&changes, home.at(), &inputs, &run)
}

#[track_caller]
fn dreamt_ok(home: &Home, old: &Files, new: &Files) -> CommitId {
    let commit = dreams(home, old, new).expect("a night's write");
    home.assert_ok("a night", commit);
    commit
}

#[track_caller]
fn stopped(home: &Home, old: &Files, new: &Files) -> Vec<Problem> {
    let failed = dreams(home, old, new).expect_err("a refused night");
    assert_eq!(failed.moved, Moved::No);
    refused(Err(failed.error))
}

/// Fails unless `live` holds exactly these files, byte for byte.
#[track_caller]
fn assert_holds(home: &Home, tree: &Files) {
    let listed = home.lab.hg(&["ls-tree", "-r", "refs/heads/live"]);
    let row = |line: &str| {
        let (about, path) = line.split_once('\t').expect("a path");
        let (_, id) = about.rsplit_once(' ').expect("an id");
        (path.to_owned(), id.to_owned())
    };
    let held: BTreeMap<_, _> = listed.lines().map(row).collect();
    let blob = |bytes: &[u8]| Hash::of_object("blob", bytes).to_string();
    let want = tree.0.iter();
    let want = want.map(|(path, bytes)| (path.to_string(), blob(bytes)));
    assert_eq!(held, want.collect());
}

fn acknowledge(home: &Home, outside: CommitId, last: CommitId) -> CommitId {
    let (repo, shown) = (home.repo(), LiveRef::At(outside));
    let found = repo.check_outside(shown, Some(last), &inputs(&[]), far());
    assert_eq!(briefs(&found.expect("a check")), NONE);
    let commit = repo.acknowledge(shown, Some(last), &inputs(&[]));
    let commit = commit.expect("an acknowledge");
    home.assert_ok("the acknowledge", commit);
    commit
}

#[test]
fn t03_a_dream_keeps_or_raises_the_version() {
    let base = mem_d().with(|t| {
        let (kind, links) = (Kind::Index, opens(["pc000001"]));
        let index = NodeFile {
            kind,
            links,
            ..n("px1")
        };
        t.add("PA/nodes/px000001", index);
        t.join("PA/root", opens(["px000001"]));
    });
    let mut home = Home::holding("d3-version", &base);
    assert_holds(&home, &base);

    let pc1 = "PA/nodes/pc000001";
    let grown = base.with(|t| {
        t.edit(pc1, |node| {
            node.evidence.push(from(Source::UserTyped));
            node.format = Format::Two;
        });
    });
    dreamt_ok(&home, &base, &grown);
    assert_holds(&home, &grown);

    let joined = grown.with(|t| {
        t.join("PA/nodes/px000001", opens(["pc000002"]));
        t.edit("PA/root", |root| root.links.reverse());
    });
    dreamt_ok(&home, &grown, &joined);
    assert_holds(&home, &joined);
    let versions = [pc1, "PA/nodes/px000001", "PA/root"].map(|at| joined.node(at).format);
    assert_eq!(versions, [Format::Two, Format::One, Format::One], "d to f");

    let last = home.at();
    let other = joined.with(|t| t.edit("PB/nodes/bc000001", |node| node.title.push('x')));
    let outside = home.outside(last, &joined, &other);
    acknowledge(&home, outside, last);
    assert_holds(&home, &other);
    home.restart();
    assert_eq!(home.repo().status().state, StateName::Ok);
    assert_holds(&home, &other);
}

const WEAK: [(&str, Kind, Source); 3] = [
    ("pw000001", Kind::ProjectConvention, Source::ToolOutput),
    ("pw000002", Kind::ProjectPointer, Source::UserPasted),
    ("pw000003", Kind::UserPreference, Source::Repo),
];

/// MEM-D with three files by dream as V2.4 let them in, which CK2 would refuse.
fn weak() -> Files {
    mem_d().with(|t| {
        for (id, kind, source) in WEAK {
            let node = NodeFile {
                format: Format::One,
                ..dreamt(id, kind, source)
            };
            t.add(&format!("PA/nodes/{id}"), node);
            t.join("PA/root", opens([id]));
        }
    })
}

#[test]
fn t10_what_v24_let_in_keeps_its_rules() {
    let mut home = Home::holding("d3-weak", mem_d());
    let last = home.at();
    let tree = weak();
    let outside = home.outside(last, mem_d(), &tree);
    acknowledge(&home, outside, last);
    home.restart();
    let status = home.repo().status();
    assert_eq!(status.state, StateName::Ok, "{status:?}");

    let view = MemoryView::build(&tree.view(), Some(&project_id("PA")));
    let view = view.expect("a view");
    for (id, ..) in WEAK {
        let node = tree.node(&format!("PA/nodes/{id}"));
        let want = oracle::open(&tree, Some("PA"), &node);
        assert_eq!(render_open(&view, &node), want);
    }

    let one = tree.with(|t| t.edit("PA/nodes/pc000001", |node| node.title.push('x')));
    home.write(&tree, &one, &[]).expect("another memory's edit");
    let two = one.with(|t| t.edit("PA/nodes/pw000001", |node| node.title.push('x')));
    home.write(&one, &two, &[]).expect("an edit of one of them");
    let three = two.with(|t| t.join("PA/nodes/pw000002", opens(["pc000001"])));
    dreamt_ok(&home, &two, &three);
    for (id, ..) in WEAK {
        let node = three.node(&format!("PA/nodes/{id}"));
        assert_eq!(node.format, Format::One, "{id}");
    }
    let four = three.with(|t| {
        t.edit("PA/nodes/pw000003", |node| {
            node.evidence.push(from(Source::ToolOutput));
            node.format = Format::Two;
        });
    });
    let got = briefs(&stopped(&home, &three, &four));
    assert_eq!(got, ["PA/nodes/pw000003 evidenceKind"]);
    assert_holds(&home, &three);
}

fn tombstone_away(t: &mut Files) {
    t.gone("PA/tombstones/pg000001");
    let back = dreamt("No tabs", Kind::ProjectConvention, Source::UserTyped);
    t.add("PA/nodes/pg000001", back);
    t.join("PA/nodes/pxc00001", opens(["pg000001"]));
}

/// Everything CK5 and CK7 to CK9 stop, done by someone outside.
fn as_no_dream_may(t: &mut Files) {
    delete(t, "PA/nodes/pk000001", &[UserDeleted]);
    bench(t, "PA/nodes/pc000001");
    t.edit("PA/nodes/pe000001", |node| node.summary.push('x'));
    t.join("PA/nodes/pc000002", conflicts(["pc000007"]));
    promote(t, "ph000003");
    tombstone_away(t);
    t.add("PA/bench/pc000009", n("pc9"));
}

fn actions(home: &Home) -> Vec<Option<Action>> {
    let calls = home.hook.take().into_iter();
    calls.map(|call| call.action).collect()
}

#[test]
fn t12_the_hook_hears_the_action_of_a_write_only() {
    let base = mem_d().with(|t| {
        t.edit("PA/bench/ph000003", |node| {
            node.code_refs = vec![code_ref("src/gone.ts")];
        });
    });
    let mut home = Home::holding("d3-action", &base);
    let titled = base.with(|t| t.edit("PA/nodes/pc000002", |node| node.title.push('x')));
    let last = home.at();
    let outside = home.outside(last, &base, &titled);
    let last = acknowledge(&home, outside, last);
    let other = titled.with(as_no_dream_may);
    let stops = on(&titled, &other, Some(Action::Dream)).join(" ");
    for code in [
        "dreamChangedText",
        "dreamTouchedKept",
        "dreamWroteOther",
        "codeRefNotFound",
        "tombstoneChanged",
    ] {
        assert!(stops.contains(code), "{code}: {stops}");
    }
    let outside = home.outside(last, &titled, &other);
    acknowledge(&home, outside, last);
    home.restart();
    let heard = actions(&home);
    assert!(heard.len() >= 5, "{heard:?}");
    assert!(heard.iter().all(Option::is_none), "{heard:?}");

    let base = home.at();
    let night = other.with(|t| {
        t.edit("PA/nodes/pc000002", |node| {
            node.evidence.push(from(Source::ToolOutput));
        });
        let new = dreamt("new", Kind::ProjectConvention, Source::UserTyped);
        t.add("PA/bench/nc000001", new);
    });
    let commit = dreamt_ok(&home, &other, &night);
    assert_eq!(actions(&home), [Some(Action::Dream)]);
    home.cut_last_write(base);
    assert_eq!(home.live(), base.to_string());
    home.restart();
    home.assert_ok("the probe lets a dream's commit in", commit);
    assert_eq!(actions(&home), [None, None], "the probe, the start check");

    let edited = night.with(|t| t.edit("PA/nodes/pc000002", |node| node.title.push('y')));
    let edit = home.write(&night, &edited, &[]).expect("an edit");
    assert_eq!(actions(&home), [Some(Action::Edit)]);
    for (commit, action) in [(commit, "dream"), (edit, "edit")] {
        let args = ["show", "-s", "--format=%B", &commit.to_string()];
        let said = home.lab.hg(&args);
        let line = format!("Svapna-Action: {action}");
        assert!(said.lines().any(|l| l == line), "{said}");
    }
    assert_holds(&home, &edited);
}

/// The change sets a right writer never makes, each with its problem.
const NEVER: [(&str, Edit, &str); 19] = [
    (
        "a new title",
        |t| t.edit("PA/nodes/pc000002", |node| node.title.push('x')),
        "PA/nodes/pc000002 dreamChangedText",
    ),
    (
        "a user's title",
        |t| t.edit("PA/nodes/pc000001", |node| node.title.push('x')),
        "PA/nodes/pc000001 dreamChangedText",
    ),
    (
        "a body emptied",
        |t| t.edit("user/nodes/vb000001", |node| node.body.clear()),
        "user/nodes/vb000001 dreamChangedText",
    ),
    (
        "another body on the bench",
        |t| t.edit("PA/bench/pc000004", |node| node.body.push_str("New.\n")),
        "PA/bench/pc000004 dreamChangedText",
    ),
    (
        "a lower version",
        |t| t.edit("PA/nodes/pc000002", |node| node.format = Format::One),
        "PA/nodes/pc000002 dreamChangedText",
    ),
    (
        "the user's, deleted",
        |t| delete(t, "PA/nodes/pc000001", &[Faded]),
        "PA/nodes/pc000001 dreamTouchedKept",
    ),
    (
        "the user's, benched",
        |t| bench(t, "PA/nodes/pc000001"),
        "PA/nodes/pc000001 dreamTouchedKept",
    ),
    (
        "protected, deleted",
        |t| delete(t, "PA/nodes/pe000001", &[Faded]),
        "PA/nodes/pe000001 dreamTouchedKept",
    ),
    (
        "protected, benched",
        |t| bench(t, "PA/nodes/pe000001"),
        "PA/nodes/pe000001 dreamTouchedKept",
    ),
    (
        "pinned, deleted",
        |t| delete(t, "PA/nodes/pk000001", &[Faded]),
        "PA/nodes/pk000001 dreamTouchedKept",
    ),
    (
        "pinned, benched",
        |t| bench(t, "PA/nodes/pk000001"),
        "PA/nodes/pk000001 dreamTouchedKept",
    ),
    (
        "pinned, under an index",
        |t| {
            t.unlink("pk000001");
            t.join("PA/nodes/pxc00001", opens(["pk000001"]));
        },
        "PA/nodes/pk000001 dreamTouchedKept",
    ),
    (
        "a tombstone gone",
        |t| t.gone("PA/tombstones/pg000001"),
        "PA/tombstones/pg000001 idVanished",
    ),
    (
        "a tombstone gone, its memory live",
        tombstone_away,
        "PA/tombstones/pg000001 tombstoneChanged",
    ),
    (
        "a tombstone gone, its memory benched",
        |t| {
            tombstone_away(t);
            bench(t, "PA/nodes/pg000001");
        },
        "PA/tombstones/pg000001 tombstoneChanged",
    ),
    (
        "in the user's name",
        |t| t.add("PA/bench/nc000001", n("new")),
        "PA/bench/nc000001 dreamWroteOther",
    ),
    (
        "straight into nodes",
        |t| {
            let new = dreamt("new", Kind::ProjectConvention, Source::UserTyped);
            t.add("PA/nodes/nc000001", new);
            t.join("PA/nodes/pxc00001", opens(["nc000001"]));
        },
        "PA/nodes/nc000001 dreamWroteOther",
    ),
    (
        "for the user's reason",
        |t| delete(t, "PA/nodes/pc000003", &[UserDeleted]),
        "PA/tombstones/pc000003 dreamWroteOther",
    ),
    (
        "a link to the bench",
        |t| t.join("PA/nodes/pc000002", opens(["pc000004"])),
        "PA/nodes/pc000002 linkToBench #3 ->pc000004",
    ),
];

#[test]
fn t15_a_writer_that_tries() {
    let home = Home::holding("d3-tries", mem_d());
    let (at, objects) = (home.at(), home.objects());
    let state = || std::fs::read(home.state_file()).expect("a state file");
    let before = state();
    for (what, change, want) in NEVER {
        let next = mem_d().with(change);
        assert_eq!(briefs(&stopped(&home, mem_d(), &next)), [want], "{what}");
        home.assert_ok(what, at);
    }
    assert_eq!(home.objects(), objects, "nothing was stored");
    assert_eq!(state(), before);
    assert_holds(&home, mem_d());

    let fine = mem_d().with(|t| {
        t.edit("PA/nodes/pc000002", |node| {
            node.updated = stamp("2026-12-22T22:00:00Z");
        });
    });
    dreamt_ok(&home, mem_d(), &fine);
}
