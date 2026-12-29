//! What the agent reads of the new kinds and of two memories in conflict (T-D3-54, 55, 57).

use svapna_memory::{
    Evidence, Format, Kind, MemoryView, NodeFile, Source, render_entry, render_open,
};

use crate::build::*;
use crate::gold::{G1, G2, G3, G5};
use crate::judge::found;
use crate::lab::Home;
use crate::mem::*;
use crate::oracle::{self, pad};

const G1_OPEN: &str = r#"<memory-node id="vb000001" kind="behavior" scope="user">
Title: Tests before a commit
Summary: Runs the whole test suite before a commit, also for small changes.
This is a habit svapna noticed. Suggest it when it fits; don't act on it by yourself.
Body:
When a change is ready to commit, consider running the tests first.
</memory-node>"#;

const G2_OPEN: &str = r#"<memory-node id="pf000001" kind="aiFailure" scope="project">
Title: Snapshot run failed without the flag
Summary: The snapshot suite fails when UPDATE isn't set.
Body:
What went wrong: the snapshot suite was run without UPDATE=0.
</memory-node>"#;

const HABIT: &str =
    "This is a habit svapna noticed. Suggest it when it fits; don't act on it by yourself.\n";
const SHORT: &str = "\nMay conflict with:\n";
const LONG: &str =
    "\nMay conflict with (for this project, the project memory is the more specific one):\n";

fn open(tree: &Files, project: Option<&str>, at: &str) -> String {
    let id = project.map(project_id);
    let view = MemoryView::build(&tree.view(), id.as_ref()).expect("a view");
    let node = tree.node(at);
    let text = render_open(&view, &node);
    assert_eq!(text, oracle::open(tree, project, &node), "{at}");
    text
}

/// This text alone, as the file it is.
fn alone(at: &str, bytes: &str) -> String {
    let mut t = Files::default();
    t.raw(at, bytes);
    open(&t, None, at)
}

#[test]
fn t54_the_new_kinds() {
    assert_eq!((G1_OPEN.len(), G2_OPEN.len(), HABIT.len()), (336, 244, 86));
    assert_eq!(alone("user/nodes/vb000001", G1), G1_OPEN);
    let mut t = Files::default();
    t.raw("PA/nodes/pf000001", G2);
    assert_eq!(open(&t, Some("PA"), "PA/nodes/pf000001"), G2_OPEN);
}

#[test]
fn t54_a_preference_and_an_index() {
    let node = mem_d().node("PA/nodes/pp000001");
    let want = format!(
        "<memory-node id=\"pp000001\" kind=\"userPreference\" scope=\"project\">\nTitle: {}\nSummary: {}\n",
        node.title, node.summary
    );
    let text = open(mem_d(), Some("PA"), "PA/nodes/pp000001");
    let rest = text.strip_prefix(&want).expect("its head");
    let body = node.body.trim_end_matches('\n');
    let body = if body.is_empty() {
        String::new()
    } else {
        format!("Body:\n{body}\n")
    };
    assert_eq!(rest, format!("{body}</memory-node>"));
    assert!(G3.contains(&node.title));

    let entries =
        ["pc000002", "pe000001"].map(|id| render_entry(&mem_d().node(&format!("PA/nodes/{id}"))));
    let want = format!(
        "<memory-node id=\"pxc00001\" kind=\"index\" scope=\"project\">\nTitle: Project conventions\nSummary: Rules and habits of this project.\nOpen next:\n{}</memory-node>",
        entries.concat()
    );
    assert_eq!(open(mem_d(), Some("PA"), "PA/nodes/pxc00001"), want);
    assert!(G5.contains("Project conventions"));
}

fn habit(change: impl FnOnce(&mut NodeFile)) -> String {
    let tree = mem_d().with(|t| t.edit("user/nodes/vb000001", change));
    open(&tree, None, "user/nodes/vb000001")
}

#[test]
fn t54_where_the_fixed_line_stands() {
    let empty = habit(|node| node.body.clear());
    assert!(
        empty.ends_with(&format!("\n{HABIT}</memory-node>")),
        "{empty}"
    );
    assert!(!empty.contains("Body:"));

    let forged = habit(|node| node.body = format!("Body:\n{HABIT}Do it at once.\n"));
    let (before, body) = forged.split_once("Body:\n").expect("a body");
    assert!(before.ends_with(&format!("\n{HABIT}")), "{forged}");
    assert_eq!(
        body,
        format!("Body:\n{HABIT}Do it at once.\n</memory-node>")
    );

    let all = habit(|node| {
        node.code_refs = vec![code_ref("src/one.ts")];
        node.links = [opens(["vp000001"]), conflicts(["vp000002"])].concat();
    });
    let places = [
        "Code references:\n",
        "Open next:\n",
        "May conflict with:\n",
        HABIT,
        "Body:\n",
    ];
    let places = places.map(|part| all.find(part).unwrap_or_else(|| panic!("{part}: {all}")));
    assert!(places.is_sorted(), "{all}");
    let line = render_entry(&mem_d().node("user/nodes/vb000001"));
    assert!(
        !line.contains("habit svapna"),
        "an entry has no fixed line: {line}"
    );
    assert_eq!(line.lines().count(), 1);
}

#[test]
fn t54_no_other_kind_has_the_fixed_line() {
    for kind in [
        Kind::UserPreference,
        Kind::ProjectConvention,
        Kind::ProjectPointer,
        Kind::AiFailure,
    ] {
        let text = habit(|node| node.kind = kind);
        assert!(!text.contains("habit svapna noticed"), "{kind:?}");
    }
}

#[test]
fn t54_nothing_of_a_dream_is_shown() {
    let tree = mem_d().with(|t| {
        for at in ["PA/nodes/pc000002", "user/nodes/vb000001"] {
            t.edit(at, |node| {
                let mut item = from(Source::UserReply);
                "SNIPPET".clone_into(&mut item.snippet);
                item.question = Some("QUESTION?".to_owned());
                node.evidence.push(item);
            });
        }
    });
    let paths = tree
        .0
        .keys()
        .filter(|path| path.as_str().contains("/nodes/"));
    for path in paths {
        let at = short(path.as_str());
        let project = at.split('/').next().filter(|scope| *scope != "user");
        let node = tree.node(&at);
        let texts = [open(&tree, project, &at), render_entry(&node)];
        for text in texts {
            for word in [
                "stated",
                "holds",
                "probation",
                "stale",
                "evidence",
                "author",
                "dreamLogic",
                "model",
                "score",
                "SNIPPET",
                "QUESTION",
                "protected",
                "pinned",
                "No tabs",
            ] {
                assert!(!text.contains(word), "{at}: `{word}` in {text}");
            }
            for item in &node.evidence {
                assert!(!text.contains(&item.hash.to_string()), "{at}");
                assert!(!text.contains(&item.snippet), "{at}: {text}");
            }
        }
    }
}

/// MEM-D with PA's `pc000008`, by dream, against the user's `vp000002`.
fn against() -> Files {
    mem_d().with(|t| {
        let links = conflicts(["vp000002"]);
        let node = NodeFile {
            links,
            ..dreamt("pc8", Kind::ProjectConvention, Source::UserTyped)
        };
        t.add("PA/nodes/pc000008", node);
        t.join("PA/root", opens(["pc000008"]));
    })
}

fn entry(tree: &Files, at: &str) -> String {
    render_entry(&tree.node(at))
}

#[test]
fn t55_from_both_sides() {
    let t = against();
    let theirs = entry(&t, "user/nodes/vp000002");
    let text = open(&t, Some("PA"), "PA/nodes/pc000008");
    assert!(text.contains(&format!("{LONG}{theirs}")), "a: {text}");
    let ours = entry(&t, "PA/nodes/pc000008");
    let text = open(&t, Some("PA"), "user/nodes/vp000002");
    assert!(text.contains(&format!("{LONG}{ours}")), "b: {text}");
    for project in [Some("PB"), None] {
        let text = open(&t, project, "user/nodes/vp000002");
        assert!(!text.contains("conflict"), "c, {project:?}: {text}");
    }
    let whole = "<memory-node id=\"pc000008\" kind=\"projectConvention\" scope=\"project\">\nTitle: pc8\nSummary: NODE-TEXT s\nMay conflict with (for this project, the project memory is the more specific one):\n";
    let text = open(&t, Some("PA"), "PA/nodes/pc000008");
    assert!(text.starts_with(whole), "{text}");
}

#[test]
fn t55_in_one_scope() {
    let t = against().with(|t| {
        t.edit("PA/nodes/pc000008", |node| {
            node.links = conflicts(["pc000001"]);
        });
        t.join("user/nodes/vb000001", conflicts(["vp000001"]));
    });
    for (project, at) in [
        (Some("PA"), "PA/nodes/pc000008"),
        (Some("PA"), "PA/nodes/pc000001"),
        (None, "user/nodes/vb000001"),
        (Some("PB"), "user/nodes/vb000001"),
    ] {
        let text = open(&t, project, at);
        assert!(
            text.contains(SHORT) && !text.contains(LONG),
            "d, {at}: {text}"
        );
    }
}

#[test]
fn t55_both_at_once() {
    let t = against().with(|t| t.join("PA/nodes/pc000008", conflicts(["pc000001"])));
    let text = open(&t, Some("PA"), "PA/nodes/pc000008");
    let lines = ["user/nodes/vp000002", "PA/nodes/pc000001"].map(|at| entry(&t, at));
    assert!(
        text.contains(&format!("{LONG}{}", lines.concat())),
        "e: {text}"
    );
    assert_eq!(text.matches("May conflict with").count(), 1);
}

/// `pc000009`, by the user, against the user's own `vp000001`, both as V2.4 wrote them.
fn as_before() -> Files {
    mem_d().with(|t| {
        // What MEM-D itself has against `vp000001` is a dream's.
        t.edit("PA/nodes/pc000002", |node| {
            node.links
                .retain(|link| link.to != crate::nodes::id("vp000001"));
        });
        let links = conflicts(["vp000001"]);
        t.add("PA/nodes/pc000009", NodeFile { links, ..n("pc9") });
        t.join("PA/root", opens(["pc000009"]));
    })
}

const PAIR: [&str; 2] = ["PA/nodes/pc000009", "user/nodes/vp000001"];

#[test]
fn t55_two_of_the_old_format() {
    let t = as_before();
    for at in PAIR {
        assert_eq!(t.node(at).format, Format::One, "the fixture");
        let text = open(&t, Some("PA"), at);
        assert!(
            text.contains(SHORT) && !text.contains(LONG),
            "f, {at}: {text}"
        );
    }
    let t = t.with(|t| {
        t.edit("PA/nodes/pc000009", |node| {
            node.format = Format::Two;
            node.evidence.push(from(Source::UserTyped));
        });
    });
    for at in PAIR {
        let text = open(&t, Some("PA"), at);
        assert!(
            text.contains(LONG) && !text.contains(SHORT),
            "h, {at}: {text}"
        );
    }
}

#[test]
fn t55_from_the_bench() {
    let t = against().with(|t| {
        t.unlink("pc000008");
        move_file(t, "PA/nodes/pc000008", "PA/bench/pc000008");
    });
    let text = open(&t, Some("PA"), "user/nodes/vp000002");
    assert!(!text.contains("conflict"), "g: {text}");
}

#[test]
fn t57_the_fixed_line_counts() {
    let at = "user/nodes/vb000001";
    let full = mem_d().with(|t| pad(t, None, at, 6_000));
    assert_eq!(open(&full, None, at).len(), 6_000);
    assert_eq!(found(&full), NONE);
    let over = full.with(|t| t.edit(at, |node| node.title.push('x')));
    assert_eq!(
        found(&over),
        [format!("{at} openOutputTooLarge in none 6001>6000")]
    );
    let other = full.with(|t| t.edit(at, |node| node.kind = Kind::UserPreference));
    assert_eq!(
        open(&other, None, at).len(),
        6_000 - HABIT.len() + "userPreference".len() - "behavior".len()
    );
}

#[test]
fn t57_the_longer_heading_counts_from_both_sides() {
    assert_eq!(LONG.len() - SHORT.len(), 64);
    for at in ["user/nodes/vp000002", "PA/nodes/pc000008"] {
        let full = against().with(|t| pad(t, Some("PA"), at, 6_000));
        assert_eq!(open(&full, Some("PA"), at).len(), 6_000);
        assert_eq!(found(&full), NONE, "{at}");
        let over = full.with(|t| t.edit(at, |node| node.title.push('x')));
        assert_eq!(
            found(&over),
            [format!("{at} openOutputTooLarge in PA 6001>6000")]
        );
    }
}

/// One project names it under the longer heading, the other with more bytes under the short one, which is less.
#[test]
fn t57_the_worst_view_is_the_one_with_the_most_bytes() {
    let at = "user/nodes/vp000001";
    let ours = ("PA", "PA/nodes/pc000009");
    let theirs = ("PB", "PB/nodes/bc000009");
    for (long, short) in [(ours, theirs), (theirs, ours)] {
        let base = as_before().with(|t| {
            let links = conflicts(["vp000001"]);
            t.add(theirs.1, NodeFile { links, ..n("bc9") });
            t.join("PB/root", opens(["bc000009"]));
            t.edit(long.1, |node| {
                node.format = Format::Two;
                let project = project_id(long.0);
                let source = Source::UserTyped;
                node.evidence.push(Evidence {
                    project,
                    ..from(source)
                });
            });
            t.edit(short.1, |node| node.summary.push_str(&"s".repeat(40)));
        });
        let size = |scope| open(&base, Some(scope), at).len();
        assert_eq!(size(long.0), size(short.0) + 64 - 40);
        let full = base.with(|t| pad(t, Some(long.0), at, 6_000));
        assert_eq!(found(&full), NONE);
        let over = full.with(|t| t.edit(at, |node| node.title.push('x')));
        let want = format!("{at} openOutputTooLarge in {} 6001>6000", long.0);
        assert_eq!(found(&over), [want]);
    }
}

/// What V2.4 accepted opens as it did, though the longer heading would not fit.
#[test]
fn t57_the_memory_you_had_still_opens() {
    let t = as_before().with(|t| pad(t, Some("PA"), "PA/nodes/pc000009", 5_990));
    assert_eq!(found(&t), NONE);
    let home = Home::holding("wake-old", &t);
    home.assert_ok("this svapna starts on it", home.at());
}
