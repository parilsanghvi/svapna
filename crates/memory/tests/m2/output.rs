//! The sizes of open outputs and roots, counted with the test's own renderer (T-M2-34 to 37).

use svapna_memory::{CheckHook, MemoryChecker, MemoryView, NodeFile, RedactionValues, render_open};

use crate::build::*;
use crate::judge::*;
use crate::nodes::Rng;
use crate::oracle::{self, pad};
use crate::render::random_node;
use crate::valid::*;

#[test]
fn t34_an_open_output_of_6000_bytes() {
    let with_body = |body: String| {
        let mut t = Files::default();
        t.root("PA", [N1]);
        t.add(
            "PA/nodes/k3m9q2xa",
            NodeFile {
                body,
                ..fields("T", "S", "W")
            },
        );
        t
    };
    let brackets = |count: usize, rest: &str| with_body(format!("{}{rest}\n", "<".repeat(count)));
    assert_valid(&brackets(981, "aaaa"));
    let over = |actual: usize| {
        [format!(
            "PA/nodes/k3m9q2xa openOutputTooLarge in PA {actual}>6000"
        )]
    };
    let one_more = brackets(981, "aaaaa");
    assert_eq!(found(&one_more), over(6_001));
    let titled = check(&one_more, None, &[("NAME", "no such value")]);
    assert_eq!(titled[0].title.as_deref(), Some("T"));
    assert_eq!(found(&brackets(2_999, "")), over(18_104));
}

#[test]
fn t34_the_measure_is_the_text() {
    let mut rng = Rng::new(0x3401);
    let (mut fits, mut over) = (0, 0);
    for case in 0..1_000 {
        let mut t = base();
        let mut node = random_node(&mut rng);
        if rng.flag() {
            node.body = format!("{}\n", "<".repeat(850 + rng.below(200)));
        }
        node.links = [opens([V1, A1]), conflicts([V2])].concat();
        t.add("PA/nodes/aaaaaaa2", node);
        let node = t.node("PA/nodes/aaaaaaa2");
        let view = MemoryView::build(&t.view(), Some(&project_id("PA"))).expect("a view");
        let text = render_open(&view, &node);
        assert_eq!(text, oracle::open(&t, Some("PA"), &node), "case {case}");
        let got =
            MemoryChecker::new().check(&t.view(), None, &RedactionValues::default(), None, None);
        let got: Vec<_> = briefs(&got)
            .into_iter()
            .filter(|line| line.contains("openOutputTooLarge"))
            .collect();
        if text.len() > 6_000 {
            over += 1;
            let size = text.len();
            let want = format!("PA/nodes/aaaaaaa2 openOutputTooLarge in PA {size}>6000");
            assert_eq!(got, [want], "case {case}");
        } else {
            fits += 1;
            assert_eq!(got, [""; 0], "case {case}");
        }
    }
    assert!(fits > 100 && over > 100, "{fits} {over}");
}

#[test]
fn t35_the_problem_names_the_parent() {
    let base = {
        let mut t = Files::default();
        t.root("PA", [N1, N3, N4, N5]);
        t.add("PA/nodes/k3m9q2xa", n("The parent"));
        t.join("PA/nodes/k3m9q2xa", [opens([N2]), conflicts([N3])].concat());
        for (at, title) in [(N2, "Two"), (N3, "Three"), (N4, "Four"), (N5, "Five")] {
            t.add(&format!("PA/nodes/{at}"), n(title));
        }
        t.join("PA/nodes/b4c5d6e7", conflicts([N1]));
        pad(&mut t, Some("PA"), "PA/nodes/k3m9q2xa", 6_000);
        t
    };
    assert_valid(&base);
    let five = oracle::entry(&base.node("PA/nodes/f8g9h0j1")).len();
    let rows: [(Edit, usize); 4] = [
        (
            |t| t.edit("PA/nodes/p8d2r7wc", |node| node.title.push('x')),
            1,
        ),
        (
            |t| t.edit("PA/nodes/t5v6w7y8", |node| node.open_when.push('x')),
            1,
        ),
        (
            |t| t.edit("PA/nodes/b4c5d6e7", |node| node.summary.push('x')),
            1,
        ),
        (|t| t.join("PA/nodes/f8g9h0j1", conflicts([N1])), five),
    ];
    for (change, more) in rows {
        let next = base.with(change);
        let got = check(&next, Some(&base), &[("NAME", "no such value")]);
        let size = 6_000 + more;
        let want = format!("PA/nodes/k3m9q2xa openOutputTooLarge in PA {size}>6000");
        assert_eq!(briefs(&got), [want]);
        assert_eq!(got[0].title.as_deref(), Some("The parent"));
    }
}

/// `user/nodes/vvvvvvv2` named by a long entry in each of PA and PB.
fn two_views() -> Files {
    base().with(|t| {
        for (at, title) in [
            ("PA/nodes/aaaaaaa2", "PA two"),
            ("PB/nodes/bbbbbbb1", "PB one"),
        ] {
            t.add(at, fields(title, &"s".repeat(100), "w"));
            t.join(at, conflicts([V2]));
        }
    })
}

#[test]
fn t36_a_user_node_is_measured_in_each_view() {
    let user = "user/nodes/vvvvvvv2";
    let both = two_views().with(|t| pad(t, Some("PA"), user, 5_900));
    let node = both.node(user);
    assert_eq!(oracle::open(&both, Some("PB"), &node).len(), 5_900);
    let alone = oracle::open(&both, None, &node).len();
    assert!(5_900 + (5_900 - alone) > 6_000);
    assert_valid(&both);

    let one_over = two_views().with(|t| {
        pad(t, Some("PA"), user, 6_000);
        t.edit("PB/nodes/bbbbbbb1", |node| node.title.push('x'));
    });
    let want = "user/nodes/vvvvvvv2 openOutputTooLarge in PB 6001>6000";
    assert_eq!(found(&one_over), [want]);

    let mut only_user = base().with(|t| pad(t, None, user, 6_001));
    let want = "user/nodes/vvvvvvv2 openOutputTooLarge in none 6001>6000";
    assert_eq!(found(&only_user), [want]);
    only_user
        .0
        .retain(|path, _| *path.scope() == scope_of("user"));
    assert_eq!(found(&only_user), [want]);
    pad(&mut only_user, None, user, 6_000);
    assert_valid(&only_user);

    let project = base().with(|t| pad(t, Some("PA"), "PA/nodes/aaaaaaa2", 6_001));
    let want = "PA/nodes/aaaaaaa2 openOutputTooLarge in PA 6001>6000";
    assert_eq!(found(&project), [want]);
}

/// A scope whose root has `full` entries of 470 bytes and one of `last`.
fn root_of(scope: &str, full: usize, last: usize) -> Files {
    let mut t = Files::default();
    let ids: Vec<String> = (0..=full).map(|k| nth('n', k)).collect();
    t.root(scope, ids.iter().map(String::as_str));
    for (k, id) in ids.iter().enumerate() {
        let size = if k == full { last } else { 470 };
        let left = size - 30 - 80;
        let summary = 200.min(left - 10);
        let title = format!("{id}{}", "t".repeat(72));
        let hint = left - summary;
        let node = fields(&title, &"s".repeat(summary), &"w".repeat(hint));
        t.add(&format!("{scope}/nodes/{id}"), node);
        let line = oracle::entry(&t.node(&format!("{scope}/nodes/{id}")));
        assert_eq!(line.len(), size);
    }
    t
}

#[test]
fn t37_the_size_of_a_root() {
    assert_valid(&root_of("user", 3, 390));
    let over = found(&root_of("user", 3, 391));
    assert_eq!(over, ["user/root rootTooLarge 1801>1800"]);
    assert_valid(&root_of("PA", 7, 310));
    let over = found(&root_of("PA", 7, 311));
    assert_eq!(over, ["PA/root rootTooLarge 3601>3600"]);
}

#[test]
fn t37_a_users_edit_names_the_projects_root() {
    let base = root_of("PA", 7, 220).with(|t| {
        t.root("user", [V1]);
        t.add(
            "user/nodes/vvvvvvv1",
            fields("User", &"s".repeat(45), &"w".repeat(11)),
        );
        t.join("PA/root", opens([V1]));
    });
    assert_valid(&base);
    let next = base.with(|t| t.edit("user/nodes/vvvvvvv1", |node| node.title.push('x')));
    assert_eq!(against(&base, &next), ["PA/root rootTooLarge 3601>3600"]);
}

#[test]
fn t37_bytes_and_not_characters() {
    let japanese = |more: &str| {
        let mut t = Files::default();
        let ids: Vec<String> = (0..4).map(|k| nth('n', k)).collect();
        t.root("user", ids.iter().map(String::as_str));
        for (id, c) in ids
            .iter()
            .zip(["\u{6F22}", "\u{5B57}", "\u{8A9E}", "\u{672C}"])
        {
            // 30 bytes and 140 characters of three bytes each.
            let node = fields(&c.repeat(40), &c.repeat(60), &c.repeat(40));
            t.add(&format!("user/nodes/{id}"), node);
        }
        t.edit("user/nodes/n0000003", |node| node.summary.push_str(more));
        t
    };
    assert_valid(&japanese(""));
    assert_eq!(found(&japanese("x")), ["user/root rootTooLarge 1801>1800"]);

    let escaped = |rest: usize| {
        root_of("user", 3, 390).with(|t| {
            t.edit("user/nodes/n0000003", |node| {
                node.summary = format!("<{}", "s".repeat(rest));
            });
        })
    };
    let summary = root_of("user", 3, 390)
        .node("user/nodes/n0000003")
        .summary
        .len();
    assert_valid(&escaped(summary - 6));
    assert_eq!(
        found(&escaped(summary - 5)),
        ["user/root rootTooLarge 1801>1800"]
    );
}
