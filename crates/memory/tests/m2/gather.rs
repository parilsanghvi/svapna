//! Code refs from the checkout to a write: gathered first, then checked by the real hook (T-M2-05, 63 to 67, 110, 111).

use std::sync::Arc;

use svapna_memory::{
    Checkout, CheckoutGit, CodeRef, CommitId, LiveRef, MemoryError, RedactionValues, RefResult,
    RefResults, Resolver, StateName, Unchecked, WriteInputs, new_refs,
};

use crate::build::*;
use crate::co::*;
use crate::fake::*;
use crate::h::{far, log_lines, within};
use crate::judge::*;
use crate::lab::*;
use crate::secrets::RV1;
use crate::valid::*;

const A1_AT: &str = "PA/nodes/aaaaaaa1";
const A2_AT: &str = "PA/nodes/aaaaaaa2";
const LOST: &str = "0123456789abcdef0123456789abcdef01234567";

fn holding(refs: Vec<CodeRef>) -> Files {
    base().with(|t| t.edit(A2_AT, |node| node.code_refs = refs))
}

/// What M4 gathers before a write or an acknowledge.
fn gather(
    resolver: &Resolver,
    checkout: &Checkout,
    old: &Files,
    new: &Files,
    known: &RedactionValues,
) -> RefResults {
    let deadline = within(30_000);
    let mut results = RefResults::default();
    let named = new_refs(&diff(old, new), &old.view(), known, None);
    for name in ["PA", "PB"] {
        let project = project_id(name);
        let own = named.iter().filter(|(of, _)| *of == project);
        let refs: Vec<_> = own.map(|(_, code_ref)| code_ref.clone()).collect();
        let cancel = Flag::default();
        results.extend(resolver.check_at_commit(&project, checkout, &refs, deadline, &cancel));
    }
    results
}

/// Memory and the checkout its refs are looked for in.
struct Pair<'a> {
    home: &'a Home,
    resolver: &'a Resolver,
    checkout: &'a Checkout,
}

impl Pair<'_> {
    fn write(&self, old: &Files, new: &Files) -> Result<CommitId, MemoryError> {
        let known = RedactionValues::default();
        let refs = gather(self.resolver, self.checkout, old, new, &known);
        self.home.write_with(old, new, Some(refs))
    }

    #[track_caller]
    fn passes(&self, old: &Files, new: &Files) {
        let commit = self.write(old, new).expect("a write");
        self.home.assert_ok("a write", commit);
    }

    #[track_caller]
    fn refuses(&self, old: &Files, new: &Files, want: &[&str]) {
        assert_eq!(briefs(&refused(self.write(old, new))), want);
    }
}

fn titled(tree: &Files) -> Files {
    tree.with(|t| t.edit(A2_AT, |node| node.title.push('x')))
}

fn with_refs(tree: &Files, refs: Vec<CodeRef>) -> Files {
    tree.with(|t| t.edit(A2_AT, |node| node.code_refs = refs))
}

/// CO-REB: the first commit was rebased away and pruned; the second, now first, has no `src/old.ts`.
fn rebased(label: &str) -> (Co, String, String) {
    let co = Co::empty(label);
    let files = [
        put_text("src/a.ts", "run\n"),
        put_text("src/old.ts", "run\n"),
    ];
    let gone = co.commit("refs/heads/main", &[], &files);
    let now = co.commit("refs/heads/main", &[], &files[..1]);
    co.git(&["reflog", "expire", "--expire=now", "--all"]);
    co.git(&["gc", "-q", "--prune=now"]);
    assert!(!co.has(&gone), "the first commit is pruned");
    (co, gone, now)
}

#[test]
fn t64_after_a_rebase() {
    let (co, gone, now) = rebased("m2-rebased");
    let old = holding(vec![at(&gone, "src/a.ts")]);
    let home = Home::holding("m2-rebase", &old);
    let desk = co.desk();
    let checkout = co.checkout();
    let pair = Pair {
        home: &home,
        resolver: &desk.resolver,
        checkout: &checkout,
    };
    co.read_only(|| {
        let edited = titled(&old);
        pair.passes(&old, &edited);
        assert_eq!(desk.git.take().len(), 0, "no new ref, no process");
        let stored = at(&gone, "src/a.ts");
        let more = with_refs(&edited, vec![stored.clone(), at(&gone, "src/old.ts")]);
        let want = "PA/nodes/aaaaaaa2 codeRefNotFound #1 CommitMissing";
        pair.refuses(&edited, &more, &[want]);
        let good = with_refs(&edited, vec![stored, at(&now, "src/a.ts")]);
        pair.passes(&edited, &good);

        let kept = good.node(A2_AT);
        let buried = good.with(|t| {
            t.bury(A2_AT);
            t.unlink(A2);
        });
        pair.passes(&good, &buried);
        let restored = |refs: Vec<CodeRef>| {
            buried.with(|t| {
                let mut node = kept.clone();
                node.code_refs = refs;
                t.gone("PA/tombstones/aaaaaaa2");
                t.add(A2_AT, node);
                t.join(A1_AT, opens([A2]));
            })
        };
        let want = "PA/nodes/aaaaaaa2 codeRefNotFound #0 CommitMissing";
        pair.refuses(&buried, &restored(kept.code_refs.clone()), &[want]);
        pair.passes(&buried, &restored(vec![at(&now, "src/a.ts")]));
    });
}

#[test]
fn t05_a_stale_ref_blocks_no_write() {
    let (co, gone, _) = rebased("m2-stale-co");
    let refs = vec![on_branch(at(&gone, "src/old.ts"), "main")];
    let old = holding(refs.clone());
    let desk = co.desk();
    let states = desk.resolver.check_project(
        &project_id("PA"),
        &co.checkout(),
        memory_commit(1),
        &refs,
        &Flag::default(),
    );
    assert!(states[0].is_stale(), "{states:?}");
    assert_eq!(states[0].at_commit, svapna_memory::AtCommit::CommitMissing);
    let mut home = Home::holding("m2-stale", &old);
    let commit = home.write_with(&old, &titled(&old), None);
    home.assert_ok("an edit", commit.expect("a write"));
    home.restart();
    assert_eq!(home.repo().status().state, StateName::Ok);
}

/// Refuses a new ref for this reason, then takes the write without it, and an edit beside a stored ref.
#[track_caller]
fn blocked_by(home: &Home, resolver: &Resolver, checkout: &Checkout, cause: Unchecked) {
    let old = holding(vec![at(LOST, "src/stored.ts")]);
    let commit = home.write_with(&base(), &old, Some(present(&old)));
    commit.expect("the stored ref");
    let pair = Pair {
        home,
        resolver,
        checkout,
    };
    let stored = old.node(A2_AT).code_refs;
    let more = with_refs(&titled(&old), [stored, vec![at(LOST, "src/a.ts")]].concat());
    let want = format!("{A2_AT} codeRefNotFound #1 Unchecked({cause:?})");
    pair.refuses(&old, &more, &[&want]);
    pair.passes(&old, &titled(&old));
    pair.passes(&titled(&old), &old);
    pair.passes(&old, &base());
}

/// Every ref of a tree, as if it had been found.
fn present(tree: &Files) -> RefResults {
    let mut refs = RefResults::default();
    for code_ref in tree.node(A2_AT).code_refs {
        refs.insert(project_id("PA"), code_ref, RefResult::Present);
    }
    refs
}

#[test]
fn t65_a_checkout_that_cannot_be_read() {
    let home = Home::holding("m2-no-checkout", &base());
    let desk = Desk::new(&home.lab);
    let plain = home.lab.dir.join("plain");
    std::fs::create_dir(&plain).expect("a folder");
    let rows = [
        (Checkout::None, Unchecked::NoCheckout, 0),
        (Checkout::Mismatched, Unchecked::Mismatched, 0),
        (Checkout::At(plain), Unchecked::NotGit, 0),
        (
            Checkout::At(home.lab.dir.join("gone")),
            Unchecked::NotGit,
            0,
        ),
        // The runner is asked once and starts nothing; T-M2-72 counts the processes.
        (on_no_drive(&home.lab), Unchecked::NotLocal, 1),
    ];
    for (checkout, cause, asked) in rows {
        blocked_by(&home, &desk.resolver, &checkout, cause);
        assert_eq!(desk.git.take().len(), asked, "{cause:?}");
    }
    let (_lab, checkout) = folder("m2-hung");
    let fake = Fake::new(World::default());
    fake.script(|_, _| Some(Err(svapna_store::git::modes::GitError::TimedOut)));
    let resolver = Resolver::new(fake.clone());
    blocked_by(&home, &resolver, &checkout, Unchecked::TimedOut);
    assert_eq!(fake.take().len(), 1);
}

#[test]
fn t66_an_outside_change_with_code_refs() {
    let co = Co::empty("m2-ack-co");
    let c1 = co.commit("refs/heads/main", &[], &[put_text("src/a.ts", "run\n")]);
    let desk = co.desk();
    let old = base();
    let home = Home::holding("m2-ack", &old);
    let last = home.at();
    let known = RedactionValues::default();
    let adding = |commit: &str| {
        old.with(|t| {
            let mut node = n("From outside");
            node.code_refs = vec![with_symbol(at(commit, "src/a.ts"), "run")];
            t.add("PA/nodes/k3m9q2xa", node);
            t.join(A2_AT, opens([N1]));
        })
    };
    let accept = |new: &Files, shown: CommitId, last| {
        let refs = gather(&desk.resolver, &co.checkout(), &old, new, &known);
        let inputs = WriteInputs {
            values: RedactionValues::default(),
            refs: Some(refs),
        };
        home.repo().acknowledge(LiveRef::At(shown), last, &inputs)
    };

    let bad = adding(LOST);
    let outside = home.outside(last, &old, &bad);
    let got = refused(accept(&bad, outside, Some(last)));
    let want = ["PA/nodes/k3m9q2xa codeRefNotFound #0 CommitMissing"];
    assert_eq!(briefs(&got), want);
    assert_eq!(home.repo().status().state, StateName::Held);
    let reverted = home.repo().revert(LiveRef::At(outside), Some(last));
    reverted.expect("the revert");
    home.assert_ok("the revert", last);

    let good = adding(&c1);
    let outside = home.outside(last, &old, &good);
    let commit = accept(&good, outside, Some(last)).expect("an acknowledge");
    home.assert_ok("the acknowledge", commit);
}

#[test]
fn t66_with_nothing_trusted_every_ref_is_taken() {
    let co = Co::empty("m2-first-co");
    let desk = co.desk();
    let old = holding(vec![at(LOST, "src/a.ts")]);
    for gathers in [true, false] {
        let mut home = Home::holding("m2-first", &old);
        let live = home.at();
        home.close();
        std::fs::remove_file(home.state_file()).expect("the state file goes");
        home.restart();
        let status = home.repo().status();
        assert_eq!((status.state, status.last), (StateName::Held, None));
        let known = RedactionValues::default();
        let refs = gather(
            &desk.resolver,
            &co.checkout(),
            &Files::default(),
            &old,
            &known,
        );
        let code_ref = at(LOST, "src/a.ts");
        let result = refs.get(&project_id("PA"), &code_ref);
        assert_eq!(result, Some(RefResult::CommitMissing));
        let inputs = WriteInputs {
            values: known,
            refs: gathers.then_some(refs),
        };
        let taken = home.repo().acknowledge(LiveRef::At(live), None, &inputs);
        home.assert_ok("the acknowledge", taken.expect("an acknowledge"));
    }
}

#[test]
fn t63_a_secret_in_an_outside_change() {
    let old = base();
    let home = Home::holding("m2-ack-secret", &old);
    let last = home.at();
    let co = Co::empty("m2-ack-secret-co");
    let desk = co.desk();
    let new = with_refs(&old, vec![with_symbol(at(LOST, "src/a.ts"), RV1)]);
    let outside = home.outside(last, &old, &new);
    let known = values(&[("GITHUB_TOKEN", RV1)]);
    let refs = gather(&desk.resolver, &co.checkout(), &old, &new, &known);
    assert_eq!(refs, RefResults::default());
    assert_eq!(desk.git.take().len(), 0);
    let inputs = WriteInputs {
        values: known,
        refs: Some(refs),
    };
    let shown = LiveRef::At(outside);
    let got = refused(home.repo().acknowledge(shown, Some(last), &inputs));
    let want = [format!("{A2_AT} secret symbol #0 GITHUB_TOKEN")];
    assert_eq!(briefs(&got), want);
}

/// A resolver whose search for a symbol waits for the test.
fn held_search() -> (Arc<Gate>, Resolver) {
    let mut world = World::default();
    world.commit(COMMIT, &[("src/a.ts", file("run"))]);
    let fake = Fake::new(world);
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    fake.script(move |call, cancel| match call.form {
        Form::V2 => held.hold(call, cancel),
        _ => None,
    });
    let git: Arc<dyn CheckoutGit> = fake;
    (gate, Resolver::new(git))
}

#[test]
fn t67_a_write_whose_base_has_moved() {
    let old = base();
    let home = Home::holding("m2-moved", &old);
    let (_lab, checkout) = folder("m2-moved-co");
    let (gate, resolver) = held_search();
    let first = with_refs(&old, vec![with_symbol(at(COMMIT, "src/a.ts"), "run")]);
    let known = RedactionValues::default();
    let base_at = home.at();
    let refs = std::thread::scope(|s| {
        let gathering = s.spawn(|| gather(&resolver, &checkout, &old, &first, &known));
        gate.wait_for(1);
        let tree = home.repo().reader().read_tree(base_at, far());
        tree.expect("a read while the search is open");
        let other = old.with(|t| t.edit(A1_AT, |node| node.title.push('x')));
        let commit = home.write_with(&old, &other, None);
        home.assert_ok("a write while the search is open", commit.expect("a write"));
        assert!(!gathering.is_finished());
        gate.open();
        gathering.join().expect("the results")
    });
    let code_ref = with_symbol(at(COMMIT, "src/a.ts"), "run");
    let result = refs.get(&project_id("PA"), &code_ref);
    assert_eq!(result, Some(RefResult::Present));
    let (now, objects) = (home.at(), home.objects());
    let inputs = WriteInputs {
        values: known,
        refs: Some(refs),
    };
    let (user, edit) = (svapna_memory::Actor::User, svapna_memory::Action::Edit);
    let changes = diff(&old, &first);
    let got = home.repo().write(&changes, base_at, &inputs, user, edit);
    assert!(matches!(got, Err(MemoryError::StaleBase { .. })), "{got:?}");
    assert_eq!(home.objects(), objects, "nothing is stored");
    home.assert_ok("the other write", now);
}

#[test]
fn t67_an_acknowledge_whose_change_has_moved() {
    let old = base();
    let home = Home::holding("m2-moved-ack", &old);
    let last = home.at();
    let (_lab, checkout) = folder("m2-moved-ack-co");
    let (gate, resolver) = held_search();
    let first = with_refs(&old, vec![with_symbol(at(COMMIT, "src/a.ts"), "run")]);
    let shown = home.outside(last, &old, &first);
    let known = RedactionValues::default();
    let (refs, second) = std::thread::scope(|s| {
        let gathering = s.spawn(|| gather(&resolver, &checkout, &old, &first, &known));
        gate.wait_for(1);
        let second = home.outside(last, &old, &titled(&old));
        assert!(!gathering.is_finished());
        gate.open();
        (gathering.join().expect("the results"), second)
    });
    let objects = home.objects();
    let inputs = WriteInputs {
        values: known,
        refs: Some(refs),
    };
    let shown = LiveRef::At(shown);
    let got = home.repo().acknowledge(shown, Some(last), &inputs);
    assert!(
        matches!(got, Err(MemoryError::StaleAcknowledge { .. })),
        "{got:?}"
    );
    assert_eq!(home.objects(), objects, "nothing is stored");
    assert_eq!(home.live(), second.to_string());
}

#[test]
fn t111_a_code_ref_through_the_whole_hook() {
    let main = Main::new("m2-life-co");
    let desk = main.co.desk();
    let checkout = main.co.checkout();
    let old = base();
    let mut home = Home::holding("m2-life-refs", &old);
    let new = with_refs(
        &old,
        vec![
            on_branch(
                with_symbol(at(&main.c1, "src/a.ts"), "runSnapshots"),
                "main",
            ),
            at(&main.c1, "src"),
        ],
    );
    let want = [0, 1].map(|n| format!("{A2_AT} codeRefNotFound #{n} neverChecked"));
    assert_eq!(briefs(&refused(home.write_with(&old, &new, None))), want);
    let pair = Pair {
        home: &home,
        resolver: &desk.resolver,
        checkout: &checkout,
    };
    main.co.read_only(|| pair.passes(&old, &new));
    let calls = home.hook.take();
    let seen: Vec<_> = calls.iter().map(|call| call.has_refs).collect();
    assert_eq!(seen, [false, true]);
    let stored = home.at();
    home.restart();
    home.assert_ok("the start check", stored);
}

#[test]
fn t110_one_line_for_a_project_check() {
    let lab = crate::h::Lab::new("m2-check-line");
    let folder = lab.dir.join("ck");
    std::fs::create_dir_all(folder.join(".git")).expect("a folder");
    let checkout = Checkout::At(folder);
    let mut world = World::default();
    let seen = "src/REF-TEXT-1.ts";
    world.commit(COMMIT, &[(seen, file("REF-TEXT-2"))]);
    world.set(MAIN, COMMIT);
    let fake = Fake::new(world);
    fake.script(|call, _| {
        (call.form == Form::V4).then(|| exit(128, "fatal: src/REF-TEXT-1.ts REF-TEXT-2"))
    });
    let resolver = Resolver::new(fake.clone());
    let good = with_symbol(at(COMMIT, seen), "REF-TEXT-2");
    let mut refs = vec![good.clone(); 2];
    refs[1].symbol = None;
    refs.extend((0..3).map(|n| on_branch(at(&c(n), seen), "main")));
    refs.extend((0..2).map(|n| at(COMMIT, &format!("../REF-TEXT-{n}"))));
    let before = crate::h::snap(&lab.dir);
    let project = project_id("PA");
    let check = || {
        let cancel = Flag::default();
        resolver.check_project(&project, &checkout, memory_commit(1), &refs, &cancel)
    };
    let (states, lines) = log_lines(check);
    assert_eq!(states.len(), 7);
    let [line] = &lines[..] else {
        panic!("one line: {lines:?}");
    };
    for part in [
        "refs=7",
        "processes=4",
        "ms=",
        "\"gitFailed\": 3",
        "\"invalid\": 2",
    ] {
        assert!(line.contains(part), "{part}: {line}");
    }
    let said = format!("{states:?}");
    for text in ["REF-TEXT", COMMIT, "main"] {
        assert!(!line.contains(text), "{text}: {line}");
    }
    assert!(!said.contains("REF-TEXT"), "{said}");
    assert!(crate::h::snap(&lab.dir) == before, "nothing is written");

    let node = n("A node");
    let node = svapna_memory::NodeFile {
        code_refs: vec![good],
        ..node
    };
    let check = || {
        let cancel = Flag::default();
        resolver.check_node(&project, &checkout, memory_commit(1), &node, &cancel)
    };
    let (states, lines) = log_lines(check);
    assert_eq!(states.len(), 1);
    let told = |line: &String| line.contains("REF-TEXT") || line.contains(COMMIT);
    assert!(!lines.iter().any(told), "{lines:?}");
}
