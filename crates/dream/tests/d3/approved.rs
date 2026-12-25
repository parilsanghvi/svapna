//! Only what a debate approved goes live, and what the checker would refuse for sure (T-D3-31, 45, 68, 79, 84).

use svapna_dream::{BenchState, Op};
use svapna_memory::{CodeRef, Kind, NodeFile, RedactionValues, RefResult};

use crate::build::*;
use crate::lab::*;
use crate::mem::NONE;

/// What changes in a file.
type Edit = fn(&mut NodeFile);

const FOUR: &str = "PA/pc000004";
const BENCH: &str = "PA/bench/pc000004";
const LIVE: &str = "PA/nodes/pc000004";

type Change = fn(&mut NodeFile);

/// MEM-D whose benched memory was changed from outside, before tonight's decisions.
fn changed(change: Change) -> Mem {
    Mem::d().with(|mem| {
        mem.files.edit(BENCH, |node| {
            node.code_refs[0] = named_ref("src/four.ts", "four", "main");
        });
        let hash = svapna_dream::approved_hash(&mem.files.node(BENCH));
        mem.known("pc000004").approved = Some(hash);
        mem.files.edit(BENCH, change);
    })
}

#[test]
fn t31_another_text_is_never_promoted() {
    let rows: [(&str, Change); 17] = [
        ("title", |node| node.title.push('x')),
        ("summary", |node| node.summary.push('x')),
        ("hint", |node| node.open_when.push('x')),
        ("body", |node| node.body.insert(0, 'x')),
        ("no body", |node| node.body.clear()),
        ("kind", |node| node.kind = Kind::Behavior),
        ("stated", |node| node.stated = true),
        ("path", |node| node.code_refs[0].path.push('x')),
        ("symbol", |node| node.code_refs[0].symbol = None),
        ("branch", |node| {
            node.code_refs[0].branch = Some("other".to_owned());
        }),
        ("branch for symbol", |node| {
            let code: &mut CodeRef = &mut node.code_refs[0];
            std::mem::swap(&mut code.symbol, &mut code.branch);
        }),
        ("commit", |node| {
            node.code_refs[0].commit = "ab".repeat(20);
        }),
        ("one more", |node| node.code_refs.push(code_ref("src/x.ts"))),
        ("one less", |node| drop(node.code_refs.pop())),
        ("their order", |node| node.code_refs.reverse()),
        ("a letter's case", |node| {
            node.title = node.title.to_uppercase();
        }),
        ("a space at the end", |node| {
            let body = node.body.trim_end().to_owned();
            node.body = format!("{body} \n");
        }),
    ];
    for (row, change) in rows {
        let mem = changed(change);
        assert_eq!(crate::judge::found(&mem.files), NONE, "{row}");
        let out = mem.night([promote(FOUR)]).run();
        assert_eq!(out.applied(), ["Delete pc000004"], "{row}");
        assert_eq!(out.told(), ["notApproved pc000004"], "{row}");
        let files = ["PA/bench/pc000004", "PA/tombstones/pc000004"];
        assert_eq!(out.changed(), files, "{row}");
        let stone = out.mem.text("PA/tombstones/pc000004");
        assert!(stone.ends_with("reason = [\"dropped\"]\n"), "{row}");
        assert!(!out.has_key("scoreSet"), "{row}");
        assert_eq!(out.mem.kept(), [], "{row}");
        assert_eq!(
            out.mem.state.ledger.nodes[&crate::nodes::id("pc000004")].bench,
            None
        );
    }
}

#[test]
fn t31_composed_and_not() {
    let mem = Mem::default().with(|mem| {
        mem.files.root("user", []);
        mem.files.root("PA", []);
        mem.benched(NEW, convention("Caf\u{E9}"));
        mem.files.edit(&inside(NEW, "bench"), |node| {
            "Cafe\u{301}".clone_into(&mut node.title);
        });
    });
    let out = mem.night([promote(NEW)]).run();
    assert_eq!(out.applied(), ["Delete zz000001"]);
}

#[test]
fn t31_the_same_text_is() {
    let rows: [(&str, Change); 5] = [
        ("nothing", |_| {}),
        ("evidence", |node| node.evidence.push(typed(4))),
        ("updated", |node| {
            node.updated = crate::nodes::stamp("2026-12-22T01:00:00Z");
        }),
        ("a conflicts link", |node| {
            node.links = conflicts(["pc000007"]);
        }),
        ("a planted link", |node| {
            node.links = [opens(["pc000007"]), conflicts(["pc000007"])].concat();
        }),
    ];
    for (row, change) in rows {
        let mem = changed(change);
        let out = mem.night([promote_against(FOUR, &["pc000001"])]).run();
        assert_eq!(out.applied(), ["Promote pc000004"], "{row}");
        let was = mem.files.node(BENCH);
        let mut links = conflicts(["pc000001"]);
        if row.ends_with("link") {
            links = conflicts(["pc000007", "pc000001"]);
        }
        let want = NodeFile {
            links,
            updated: crate::nodes::stamp(NIGHT),
            ..was
        };
        assert_eq!(out.mem.files.node(LIVE), want, "{row}");
        assert!(!out.mem.has(FOUR, "bench"), "{row}");
        assert_eq!(out.keys().len(), 2, "{row}");
    }
}

#[test]
fn t31_the_users_text_is() {
    let mine: Change = |node| {
        "My own title".clone_into(&mut node.title);
        "My own body.\n".clone_into(&mut node.body);
        node.protected = true;
    };
    let mem = changed(mine);
    let out = mem.night([promote(FOUR)]).run();
    assert_eq!(out.applied(), ["Promote pc000004"], "e");
    let node = out.mem.files.node(LIVE);
    let got = (node.title.as_str(), node.body.as_str(), node.protected);
    assert_eq!(got, ("My own title", "My own body.\n", true), "e");

    let taken = mem.with(|mem| {
        mem.files.edit("PA/nodes/pc000007", |node| {
            "my own TITLE".clone_into(&mut node.title);
        });
    });
    let out = taken.night([promote(FOUR)]).run();
    assert_eq!(out.waits(), ["Promote pc000004 duplicateTitle"], "f");
    assert_eq!(out.changed(), NONE, "f");
}

fn ledger(approved: bool, bench: Option<BenchState>) -> Mem {
    Mem::d().with(|mem| {
        let known = mem.known("pc000004");
        known.bench = None;
        if !approved {
            known.approved = None;
        }
        if let Some(state) = bench {
            mem.bench_state("pc000004", state);
        }
    })
}

#[test]
fn t45_no_state_in_the_ledger() {
    let out = ledger(true, None).night([promote(FOUR)]).run();
    assert_eq!(out.changed(), NONE, "a");
    let key = format!("bench:pc000004:probation:{TONIGHT}");
    assert_eq!(out.keys(), [key.as_str()], "a");
    let bench = out.mem.state.ledger.nodes[&crate::nodes::id("pc000004")]
        .bench
        .clone();
    let bench = bench.expect("a state");
    let got = (bench.state, bench.since, bench.from, bench.until);
    assert_eq!(
        got,
        (BenchState::Probation, day(TONIGHT), day(TONIGHT), None)
    );
    let next = out.mem.night([]).run();
    assert_eq!(next.keys(), NONE, "a: no second one");
}

#[test]
fn t45_from_outside() {
    let rows: [(&str, Edit); 2] = [("b", |_| {}), ("d", |node| node.protected = true)];
    for (row, change) in rows {
        let mut mem = ledger(false, None);
        mem.files.edit(BENCH, change);
        let text = mem.text(BENCH);
        for _ in 0..30 {
            let out = mem.night([promote(FOUR)]).run();
            assert_eq!((out.changed(), out.keys()), (vec![], vec![]), "{row}");
            assert_eq!(out.told(), ["outside pc000004"], "{row}");
            assert_eq!(out.mem.text(BENCH), text, "{row}");
            mem = out.mem;
        }
    }
    let mem = ledger(false, Some(BenchState::Stale));
    let out = mem.night([]).run();
    assert_eq!(out.told(), NONE, "e");
    let out = mem.night([unbench(FOUR)]).run();
    assert_eq!(out.applied(), ["Unbench pc000004"], "e");
}

/// One of the three operations that bring a title, with this title in PA.
fn with_title(what: &str, title: &str) -> (Mem, Op) {
    let mut mem = Mem::d();
    let node = convention(title);
    match what {
        "Bench" => (mem, bench(NEW, node)),
        "Promote" => {
            mem.benched(NEW, node);
            (mem, promote(NEW))
        }
        _ => {
            mem.benched(NEW, node);
            mem.bench_state("zz000001", BenchState::Stale);
            (mem, unbench(NEW))
        }
    }
}

#[test]
fn t68_a_taken_title_waits() {
    for what in ["Bench", "Promote", "Unbench"] {
        for title in ["pc7", "PC7", "  Pc7 "] {
            let (mem, op) = with_title(what, title);
            let out = mem.night([op, hide("PA/ph000001")]).run();
            assert_eq!(out.waits(), [format!("{what} zz000001 duplicateTitle")]);
            assert_eq!(out.told(), ["waits zz000001 duplicateTitle"]);
            assert_eq!(out.applied(), ["BenchStale ph000001"], "the rest");
            for decision in out.mem.kept() {
                assert_eq!(decision.refusals, 0, "no refusal is counted");
            }
        }
    }
    let (mem, op) = with_title("Promote", "pc7");
    let out = mem.night([op]).run();
    let next = out.mem.with(|mem| {
        mem.files.edit("PA/nodes/pc000007", |node| {
            "Another".clone_into(&mut node.title);
        });
    });
    let next = next.night_of(next.kept()).run();
    assert_eq!(next.applied(), ["Promote zz000001"], "with no new decision");
}

#[test]
fn t68_the_title_of_one_that_leaves_tonight() {
    for what in ["Bench", "Promote", "Unbench"] {
        let (mem, op) = with_title(what, "Commit message prefix");
        let out = mem.night([op, fade("PA/pc000003")]).run();
        assert_eq!(out.waits(), [format!("{what} zz000001 duplicateTitle")]);
        assert_eq!(out.applied(), ["Delete pc000003"]);
    }
}

#[test]
fn t68_a_title_that_is_free() {
    for what in ["Bench", "Promote", "Unbench"] {
        // Of a user memory, of a benched one, of a tombstone, and of a root.
        for title in ["vp1", "ph3", "Lint before a push", "Project memory"] {
            let (mem, op) = with_title(what, title);
            let out = mem.night([op]).run();
            assert_eq!(out.applied(), [format!("{what} zz000001")], "{title}");
        }
    }
    let mut mem = Mem::d();
    mem.benched(NEW, convention("Twins"));
    mem.benched("PA/zz000002", convention("twins"));
    let out = mem
        .night([promote(NEW), promote("PA/zz000002")])
        .just_build();
    assert_eq!(out.applied().len(), 2, "the checker sees two of tonight");
    assert_eq!(out.waits(), NONE);
}

#[test]
fn t79_a_reference_that_is_not_there() {
    for result in [
        None,
        Some(RefResult::CommitMissing),
        Some(RefResult::PathMissing),
    ] {
        for (op, id) in [
            (promote(FOUR), "pc000004"),
            (unbench("PA/ph000003"), "ph000003"),
        ] {
            let mem = Mem::d();
            let mut night = mem.night([op, hide("PA/ph000001")]);
            let mut refs = svapna_memory::RefResults::default();
            let codes = mem.files.node(&format!("PA/bench/{id}")).code_refs;
            let last = codes.len() - 1;
            for (k, code) in codes.into_iter().enumerate() {
                let result = if k == last {
                    result
                } else {
                    Some(RefResult::Present)
                };
                if let Some(result) = result {
                    refs.insert(project_id("PA"), code, result);
                }
            }
            night.refs = Some(refs);
            let out = night.just_build();
            assert_eq!(out.applied(), ["BenchStale ph000001"], "{id}");
            assert!(out.waits()[0].ends_with(&format!("{id} codeRefNotFound")));
            assert_eq!(out.told(), [format!("waits {id} codeRefNotFound")]);
            assert!(out.mem.kept().iter().all(|d| d.refusals == 0));
        }
    }
    let mut first = Mem::d().night([promote(FOUR), unbench("PA/ph000003")]);
    first.refs = None;
    let out = first.run();
    assert_eq!(out.applied().len(), 2, "the build that finds them out");
}

#[test]
fn t79_only_new_references_count() {
    let mem = Mem::d();
    let mut night = mem.night([learn("PA/pc000002", [typed(1)]), hide("PA/ph000001")]);
    night.refs = Some(svapna_memory::RefResults::default());
    let out = night.run();
    assert_eq!(out.applied().len(), 2);
}

#[test]
fn t84_a_title_that_holds_a_secret() {
    let secret = "Lint before a push";
    let values = || RedactionValues::new(vec![("KEY".to_owned(), secret.to_owned())]);
    let dropped = delete(FOUR, svapna_memory::DeleteReason::Dropped);
    for (what, op) in [("Promote", promote(FOUR)), ("Delete", dropped)] {
        let mem = Mem::d();
        let mut night = mem.night([op, hide("PA/ph000001")]);
        night.values = values();
        let out = night.run();
        assert_eq!(out.applied(), ["BenchStale ph000001"], "{what}");
        assert_eq!(out.told(), ["waits pc000004 secretTitle"], "{what}");
        assert_eq!(out.keys().len(), 1, "{what}");
        let said = format!(
            "{:?}{:?}{:?}",
            out.built.told, out.built.waiting, out.built.faults
        );
        assert!(!said.contains(secret), "{what}");
        assert!(mem.text(BENCH) == out.mem.text(BENCH), "{what}");
    }
    let live = Mem::d();
    let mut night = live.night([fade("PA/pc000003")]);
    let secret = "Commit message prefix".to_owned();
    night.values = RedactionValues::new(vec![("KEY".to_owned(), secret)]);
    let out = night.run();
    assert_eq!(out.changed(), NONE, "its tombstone would hold the title");
    assert_eq!(out.told(), ["waits pc000003 secretTitle"]);
}

#[test]
fn t84_a_dropped_file_whose_new_title_holds_a_secret() {
    let secret = "A planted title";
    let mut night = Mem::d().night([promote(FOUR), hide("PA/ph000001")]);
    night
        .mem
        .files
        .edit(BENCH, |node| secret.clone_into(&mut node.title));
    let op = promote(FOUR);
    night.list[0] = night.mem.decide(op);
    night.values = RedactionValues::new(vec![("KEY".to_owned(), secret.to_owned())]);
    let out = night.run();
    assert_eq!(out.applied(), ["BenchStale ph000001"]);
    assert_eq!(out.waits(), ["Delete pc000004 secretTitle"]);
    let told = ["notApproved pc000004", "waits pc000004 secretTitle"];
    assert_eq!(out.told(), told);
}
