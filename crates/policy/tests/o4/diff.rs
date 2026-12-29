//! The diff split (D1 to D3): T-O4-41, and the orders of T-O4-44.

use svapna_policy::{Cause, Change};

use crate::fuzz_gen::Rng;
use crate::generate::{input, shuffle};
use crate::harness::{S, property, show};

/// T-O4-41 (D1 to D3, O4-A2): two sections in input order, with config edits in neither.
#[test]
fn t41_two_sections() {
    S::def().edits(false, true, false).is(
        &[
            "M:src/a.rs",
            "A:tests/n.rs",
            "M:README.md",
            "D:jest.config.js",
            "A:pkg/z_test.go",
            "M:docs/x.md",
        ],
        "W F+",
        &["D:jest.config.js cc", "agentWrite"],
        &[
            "A:tests/n.rs tf",
            "D:jest.config.js cc",
            "A:pkg/z_test.go tf",
        ],
        &["M:src/a.rs", "M:README.md", "M:docs/x.md"],
    );
}

fn repeated(rng: &mut Rng, list: &mut Vec<String>) {
    if !list.is_empty() {
        let again = rng.pick(list).clone();
        list.push(again);
    }
    shuffle(rng, list);
}

/// T-O4-44 (X8, N4, O4-A13): shuffled and repeated list entries and run files give an equal result.
#[test]
fn t44_lists_and_run_files_have_no_order() {
    property(2_000, |rng| {
        let (s, changes) = input(rng, true);
        let mut other = s.clone();
        repeated(rng, &mut other.tf);
        repeated(rng, &mut other.cc);
        repeated(rng, &mut other.runs);
        assert_eq!(
            show(&s.run(&changes)),
            show(&other.run(&changes)),
            "{s:?} {other:?} {changes:?}"
        );
    });
}

/// T-O4-44 (D2, G7): shuffling the changes moves the sections and path causes with them and changes nothing else.
#[test]
fn t44_shuffled_changes() {
    property(2_000, |rng| {
        let (s, changes) = input(rng, true);
        let before = s.run(&changes);
        let mut order: Vec<usize> = (0..changes.len()).collect();
        shuffle(rng, &mut order);
        let moved: Vec<Change> = order.iter().map(|i| changes[*i].clone()).collect();
        let after = s.run(&moved);
        assert_eq!(
            (after.flag, after.raises_floor),
            (before.flag, before.raises_floor)
        );
        let edits = |causes: &[Cause]| -> Vec<Cause> {
            causes
                .iter()
                .filter(|c| matches!(c, Cause::Edit(_)))
                .cloned()
                .collect()
        };
        assert_eq!(edits(&after.causes), edits(&before.causes));
        let alone = |c: &Change| s.run(std::slice::from_ref(c));
        let first: Vec<_> = moved
            .iter()
            .flat_map(|c| alone(c).tests_and_check_config)
            .collect();
        let rest: Vec<_> = moved.iter().flat_map(|c| alone(c).rest).collect();
        assert_eq!(after.tests_and_check_config, first, "{s:?} {moved:?}");
        assert_eq!(after.rest, rest, "{s:?} {moved:?}");
        assert_eq!(before.tests_and_check_config.len(), first.len());
    });
}
