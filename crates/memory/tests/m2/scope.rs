//! The scope rules (T-M2-46).

use svapna_memory::{Author, ScopeKind};

use crate::build::*;
use crate::judge::*;
use crate::valid::*;

#[test]
fn t46_scope_rules() {
    let edited = |at: &str, change: &dyn Fn(&mut svapna_memory::NodeFile)| {
        base().with(|t| t.edit(at, change))
    };
    for (at, scope) in [
        ("PA/nodes/aaaaaaa2", ScopeKind::User),
        ("PA/bench/hhhhhhh1", ScopeKind::User),
        ("user/nodes/vvvvvvv2", ScopeKind::Project),
    ] {
        let t = edited(at, &|node| node.scope = scope);
        assert_eq!(found(&t), [format!("{at} wrongScope")]);
    }

    let second = |node: &mut svapna_memory::NodeFile| {
        node.evidence = vec![evidence("PA", "seen"), evidence("PB", "seen")];
    };
    for at in ["PA/nodes/aaaaaaa2", "PA/bench/hhhhhhh1"] {
        let want = [format!("{at} foreignEvidence #1")];
        assert_eq!(found(&edited(at, &second)), want);
    }
    assert_valid(&edited("user/nodes/vvvvvvv2", &second));

    let by_dream = |at: &str, count: usize| {
        edited(at, &|node| {
            node.author = dream();
            node.evidence = vec![evidence("PA", "seen"); count];
        })
    };
    let user = "user/nodes/vvvvvvv2";
    let want = [format!("{user} userScopeNeedsUser")];
    assert_eq!(found(&by_dream(user, 1)), want);
    let want = [
        format!("{user} userScopeNeedsUser"),
        format!("{user} evidenceMissing"),
    ];
    assert_eq!(found(&by_dream(user, 0)), want);
    let project = "PA/nodes/aaaaaaa2";
    assert_eq!(
        found(&by_dream(project, 0)),
        [format!("{project} evidenceMissing")]
    );
    assert_valid(&by_dream(project, 1));

    for (at, author) in [
        ("PA/nodes/aaaaaaa2", Author::User),
        ("PA/nodes/aaaaaaa1", dream()),
        ("PA/bench/hhhhhhh1", Author::User),
    ] {
        let t = edited(at, &|node| {
            node.immune = true;
            node.author = author.clone();
            node.evidence = vec![evidence("PA", "seen")];
        });
        assert_eq!(found(&t), [format!("{at} reservedField immune")]);
    }
}
