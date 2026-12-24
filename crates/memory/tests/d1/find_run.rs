//! `find_run` on lines of every shape (T-D1-64).

use std::collections::BTreeSet;
use std::thread;

use svapna_memory::{
    Action, CommitId, Hash, LiveRef, MemoryError, NotNow, RepoState, UnavailableReason, Unclear,
    Unreadable,
};
use svapna_store::git::GuardCheck;
use svapna_store::layout::MEMORY_CONFIG;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::runs::*;
use crate::tools::*;

type Found = Result<Option<CommitId>, Unclear>;

fn message(action: &str) -> String {
    format!(
        "svapna memory: {action}\n\nSvapna-Actor: user\nSvapna-Action: {action}\nSvapna-Project: user\n"
    )
}

fn dream(run: &str) -> String {
    format!(
        "svapna memory: dream\n\nSvapna-Actor: dream\nSvapna-Action: dream\nSvapna-Dream-Run: {run}\nSvapna-Project: user\n"
    )
}

/// `F`, `B0`, `C` (by [`R`]), `U1` and `U2`, each the only parent of the next.
struct Line {
    lab: Lab,
    tree: Hash,
    f: CommitId,
    b0: CommitId,
    c: CommitId,
    u1: CommitId,
    u2: CommitId,
}

impl Line {
    fn new(label: &str) -> Self {
        Self::with(label, &message("edit"))
    }

    /// The same with another message on `U1`.
    fn with(label: &str, u1: &str) -> Self {
        let lab = Lab::new(label);
        let tree = lab.id_at(lab.mem.commit, "");
        let next =
            |message: &str, parents: &[CommitId]| lab.raw_commit(tree, parents, message.as_bytes());
        let f = next(INIT, &[]);
        let b0 = next(&message("create"), &[f]);
        let c = next(&dream(R), &[b0]);
        let u1 = next(u1, &[c]);
        let u2 = next(&message("edit"), &[u1]);
        Self {
            lab,
            tree,
            f,
            b0,
            c,
            u1,
            u2,
        }
    }

    fn next(&self, message: &str, parents: &[CommitId]) -> CommitId {
        self.lab.raw_commit(self.tree, parents, message.as_bytes())
    }

    /// An acknowledge of `tip` whose range began at `from`.
    fn ack(&self, tip: CommitId, from: Option<CommitId>) -> CommitId {
        self.next(&accepted(&["user"], tip, from), &[tip])
    }

    fn trusting(&self, live: CommitId) -> Memory {
        self.lab.memory(live)
    }

    fn find(&self, live: CommitId, run: &str, base: CommitId) -> Found {
        find(&self.trusting(live), run, base)
    }

    fn assert(&self, row: &str, live: CommitId, base: CommitId, want: Option<CommitId>) {
        let found = self.find(live, R, base);
        assert_eq!(found.expect(row), want, "{row}");
    }
}

fn find(mem: &Memory, run: &str, base: CommitId) -> Found {
    mem.reader.find_run(&run_id(run), base, far())
}

#[test]
fn t64_on_a_straight_line() {
    let l = Line::new("straight");
    let found = Some(l.c);
    l.assert("a, U2", l.u2, l.b0, found);
    l.assert("a, C", l.c, l.b0, found);
    l.assert("b", l.b0, l.b0, None);
    l.assert("d", l.u2, l.u1, None);
    l.assert("d, base is C", l.u2, l.c, None);
    l.assert("e", l.u2, l.f, None);
    l.assert("f", l.u2, commit_id(H2), None);
    assert_eq!(l.find(l.u2, R2, l.b0).expect("c"), None);

    let by_a_dream = message("edit").replace("Actor: user", "Actor: dream");
    let edit = l.next(&by_a_dream, &[l.b0]);
    l.assert("a dream's edit has no run", edit, l.b0, None);
    let again = l.next(&dream(R), &[l.u1]);
    l.assert("another base's commit is passed", again, l.b0, found);
    l.assert("and is the one of its own base", again, l.u1, Some(again));
}

#[test]
fn t64_past_acknowledged_ranges() {
    let l = Line::new("ranges");
    let found = Some(l.c);
    let forged = l.next(&dream(R2), &[l.c]);
    let odd = l.next("not svapna's message", &[forged]);
    let ack = l.ack(odd, Some(l.c));
    l.assert("g and q", ack, l.b0, found);
    l.assert(
        "g, with an edit on top",
        l.next(&message("edit"), &[ack]),
        l.b0,
        found,
    );
    assert_eq!(l.find(ack, R2, l.c).expect("forged"), None);
    let merge = l.next("a merge", &[l.c, l.b0]);
    l.assert("a merge in the range", l.ack(merge, Some(l.c)), l.b0, found);
    l.assert("h", l.ack(l.u1, Some(l.b0)), l.b0, None);
    l.assert("h, with base below", l.ack(l.u1, Some(l.b0)), l.f, None);
    l.assert("h and q", l.ack(odd, Some(l.b0)), l.b0, None);
    l.assert("i", l.ack(l.u1, None), l.b0, None);
    let second = l.next("outside again", &[ack]);
    l.assert("j", l.ack(second, Some(ack)), l.b0, found);
    let rewritten = l.next("a history of its own", &[]);
    l.assert("a rewrite", l.ack(rewritten, Some(l.c)), l.b0, found);

    let spy = l.lab.spy();
    let mem = l.lab.memory_on(RepoState::Ok { live: ack }, spy.located());
    assert_eq!(find(&mem, R, l.b0).expect("g"), found);
    let read: Vec<bool> = [ack, odd, forged, l.c, l.b0]
        .map(|commit| spy.read_content(commit.0))
        .into();
    assert_eq!(
        read,
        [true, false, false, true, false],
        "what the walk reads"
    );
}

#[test]
fn t64_held_and_unavailable() {
    let l = Line::new("held-line");
    let out = l.next("outside", &[l.u1]);
    let held = |live: LiveRef, last: Option<CommitId>| {
        let state = RepoState::Held { live, last };
        find(&l.lab.memory_on(state, real_git()), R, l.b0)
    };
    for last in [l.u1, l.c] {
        for live in [LiveRef::At(out), LiveRef::Absent, LiveRef::Foreign] {
            assert_eq!(held(live, Some(last)).expect("k"), Some(l.c));
        }
    }
    let under = held(LiveRef::At(out), Some(l.b0));
    assert_eq!(under.expect("the commit is only below live"), None);
    let none = held(LiveRef::At(l.u1), None);
    assert!(matches!(none, Err(Unclear::NoTrusted)), "{none:?}");
    let reason = UnavailableReason::GuardFailed {
        check: GuardCheck::Contents,
    };
    let state = RepoState::Unavailable {
        reason: reason.clone(),
    };
    match find(&l.lab.memory_on(state, real_git()), R, l.b0) {
        Err(Unclear::NotNow(error)) => {
            assert_unavailable_error::<()>("l", Err(error), &reason);
        }
        other => panic!("l: {other:?}"),
    }
}

#[test]
fn t64_messages_that_do_not_parse() {
    let bad = [
        "hello\n".to_owned(),
        message("dream"),
        dream(&R.to_uppercase()),
        dream(R).replace("Actor: dream", "Actor: user"),
    ];
    for text in &bad {
        let l = Line::with("unparsed", text);
        match l.find(l.u2, R, l.b0) {
            Err(Unclear::Unparsed(id)) => assert_eq!(id, l.u1, "m: {text}"),
            other => panic!("m: {text}: {other:?}"),
        }
    }
    let l = Line::new("unparsed-below");
    let f = l.next("hello\n", &[]);
    let b0 = l.next(&message("create"), &[f]);
    let c = l.next(&dream(R), &[b0]);
    l.assert("n", l.next(&message("edit"), &[c]), b0, Some(c));
    let base = l.next("hello\n", &[l.f]);
    let c = l.next(&dream(R), &[base]);
    l.assert("n, base itself", c, base, Some(c));
}

#[test]
fn t64_two_parents() {
    let l = Line::new("merged");
    for (what, parents) in [("C first", [l.c, l.f]), ("C second", [l.f, l.c])] {
        let merge = l.next(&message("edit"), &parents);
        match l.find(l.next(&message("edit"), &[merge]), R, l.b0) {
            Err(Unclear::Merge(id)) => assert_eq!(id, merge, "p: {what}"),
            other => panic!("p: {what}: {other:?}"),
        }
    }
    let twice = l.next(&dream(R), &[l.b0, l.f]);
    let got = l.find(twice, R, l.b0);
    assert!(
        matches!(got, Err(Unclear::Merge(id)) if id == twice),
        "{got:?}"
    );
}

/// Fails unless the walk says this commit is damaged for good, and memory stays as it is.
fn assert_broken(row: &str, l: &Line) {
    let mem = l.trusting(l.u2);
    match find(&mem, R, l.b0) {
        Err(Unclear::Broken(id)) => assert_eq!(id, l.u1, "{row}"),
        other => panic!("{row}: {other:?}"),
    }
    assert_eq!(mem.state.get(), RepoState::Ok { live: l.u2 }, "{row}");
}

/// Text git can't compress, so that it has sent some of an object before it meets damage.
fn noise() -> String {
    let mut rng = Rng::new(64);
    let byte = |rng: &mut Rng| b' ' + u8::try_from(rng.below(95)).expect("small");
    let bytes = (0..60_000).map(|_| byte(&mut rng)).collect();
    String::from_utf8(bytes).expect("text")
}

/// Changes four bytes in the middle of a commit's file.
fn break_middle(lab: &Lab, commit: CommitId) {
    lab.damage(commit.0, |bytes| {
        let at = bytes.len() / 2;
        bytes[at..at + 4].iter_mut().for_each(|b| *b = !*b);
    });
}

#[test]
fn t64_a_commit_that_is_damaged() {
    let l = Line::new("missing");
    std::fs::remove_file(l.lab.loose(l.u1.0)).expect("delete");
    assert_broken("o, missing", &l);
    let l = Line::new("rehash");
    l.lab.put_in_place_of(l.u1.0, l.b0.0);
    assert_broken("o, another commit's bytes", &l);
    let l = Line::with("over-cap", &(message("edit") + &"x".repeat(65_536)));
    assert_broken("o, over the cap", &l);
    let l = Line::new("trusted-broken");
    std::fs::remove_file(l.lab.loose(l.u2.0)).expect("delete");
    let mem = l.trusting(l.u2);
    match find(&mem, R, l.b0) {
        Err(Unclear::NotNow(error)) => {
            let corrupt = UnavailableReason::CorruptObject;
            assert_unavailable_error::<()>("o, trusted", Err(error), &corrupt);
            mem.assert_unavailable("o, trusted", &corrupt);
        }
        other => panic!("o, trusted: {other:?}"),
    }
}

#[test]
fn t64_a_reader_that_dies_twice() {
    let l = Line::with("dies", &noise());
    break_middle(&l.lab, l.u1);
    let mem = l.trusting(l.u2);
    match find(&mem, R, l.b0) {
        Err(Unclear::NotNow(MemoryError::Unreadable {
            what: Unreadable::Commit(id),
        })) => assert_eq!(id, l.u1),
        other => panic!("o, the reader dies: {other:?}"),
    }
    assert_eq!(mem.reader.starts(), 3, "one restart, then no more");
    assert_eq!(mem.state.get(), RepoState::Ok { live: l.u2 });

    let l = Line::new("dies-once");
    let mem = l.trusting(l.u2);
    assert_eq!(find(&mem, R, l.b0).expect("whole"), Some(l.c));
    end_process(mem.reader.process_ids()[0]);
    assert_eq!(find(&mem, R, l.b0).expect("a new reader"), Some(l.c));
}

#[test]
fn t64_a_commit_whose_file_is_locked() {
    let l = Line::new("locked");
    let mem = l.trusting(l.u2);
    let locked = shut(&l.lab.loose(l.u1.0));
    let got = find(&mem, R, l.b0);
    drop(locked);
    assert!(matches!(got, Err(Unclear::NotNow(_))), "o, locked: {got:?}");
    assert_eq!(find(&mem, R, l.b0).expect("free again"), Some(l.c));
}

#[test]
fn t64_the_deadline_and_the_lock() {
    let l = Line::new("deadline");
    let spy = l.lab.spy();
    let mem = l.lab.memory_on(RepoState::Ok { live: l.u2 }, spy.located());
    let asked = |ms: u64| mem.reader.find_run(&run_id(R), l.b0, within(ms));
    let late = |what: &str, got: Found| match got {
        Err(Unclear::NotNow(MemoryError::NotNow { reason })) => {
            assert_eq!(reason, NotNow::Deadline, "{what}");
        }
        other => panic!("{what}: {other:?}"),
    };
    let alone = mem.lock.exclusive(far()).expect("free");
    late("behind a write", asked(200));
    assert_eq!(spy.started().len(), 0);
    drop(alone);
    late("no time", asked(0));

    let shared = mem.lock.shared(far()).expect("free");
    assert_eq!(asked(60_000).expect("beside a read"), Some(l.c));
    drop(shared);

    let hold = spy.hold(l.u1.0);
    late("a slow answer", asked(1_500));
    hold.release();
    let hold = spy.hold(l.u1.0);
    thread::scope(|s| {
        let walk = s.spawn(|| find(&mem, R, l.b0));
        hold.wait();
        assert!(
            mem.lock.exclusive(within(200)).is_none(),
            "one hold for all"
        );
        hold.release();
        let found = walk.join().expect("join");
        assert_eq!(found.expect("an answer"), Some(l.c));
    });
    assert!(mem.lock.exclusive(within(5_000)).is_some(), "and let go");
    assert_eq!(mem.state.get(), RepoState::Ok { live: l.u2 });
}

#[test]
fn t64_it_only_reads() {
    let l = Line::new("only-reads");
    let spy = l.lab.spy();
    let before = Before::of(&l.lab);
    let mem = l.lab.memory_on(RepoState::Ok { live: l.u2 }, spy.located());
    assert_eq!(find(&mem, R, l.b0).expect("found"), Some(l.c));
    assert_eq!(find(&mem, R, l.f).expect("not found"), None);
    let subs: BTreeSet<String> = spy.called().into_iter().map(|call| call.sub).collect();
    assert_eq!(subs, ["cat-file".to_owned()].into());
    before.assert_same(&l.lab, "after both");
    drop(mem);

    put(&l.lab.repo().join("config"), format!("{MEMORY_CONFIG}\n"));
    let mem = l.trusting(l.u2);
    let found = find(&mem, R, l.b0);
    assert_eq!(
        found.expect("after svapna wrote its config again"),
        Some(l.c)
    );
}

#[test]
fn t64_each_reason_has_its_own_words() {
    let id = commit_id(H1);
    let all = [
        Unclear::NoTrusted,
        Unclear::Unparsed(id),
        Unclear::Merge(id),
        Unclear::Broken(id),
        Unclear::NotNow(MemoryError::NotNow {
            reason: NotNow::Deadline,
        }),
    ];
    let words: BTreeSet<String> = all.iter().map(ToString::to_string).collect();
    assert_eq!(words.len(), all.len(), "{words:?}");
}

#[test]
fn t64_after_real_writes_and_outside_changes() {
    let lab = Lab::trusted("story");
    let mem = lab.open();
    let base = mem.at();
    let found = |run: &str, base: CommitId| {
        let found = mem.reader.find_run(&run_id(run), base, far());
        found.expect("an answer")
    };
    let made = mem.ran(&one("NODE-TEXT-H0"));
    assert_eq!(found(R, base), Some(made));
    mem.wrote(&one("NODE-TEXT-H1"), Action::Edit);
    assert_eq!(found(R, base), Some(made), "below a user's write");

    let last = mem.at();
    let change = || vec![put_file(OUTSIDE, node("44444444", "NODE-TEXT-H2"))];
    let forged = lab.import(&[NewCommit::new(From::At(last), dream(R2), change())])[0];
    lab.set_live(forged);
    mem.sees("a forged run", forged, last);
    assert_eq!(found(R, base), Some(made), "while held");
    assert_eq!(found(R2, last), None, "while held");
    mem.accept().expect("an acknowledge");
    assert_eq!(found(R, base), Some(made), "past an acknowledge");
    assert_eq!(found(R2, last), None, "inside an outside range");

    let last = mem.at();
    let other = good_on(&lab, last, "NODE-TEXT-H3");
    lab.set_live(other);
    mem.sees("another change", other, last);
    mem.put_back().expect("a revert");
    assert_eq!(found(R, base), Some(made), "after a revert");

    break_it(&lab, &mem);
    let got = mem.reader.find_run(&run_id(R), base, far());
    assert!(matches!(
        got,
        Err(Unclear::NotNow(MemoryError::Unavailable { .. }))
    ));
    mem.repo.start_fresh().expect("a fresh start");
    assert_eq!(found(R, base), None, "after a fresh start");
}
