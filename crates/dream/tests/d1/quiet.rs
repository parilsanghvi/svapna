//! No words in the ledger or in diagnostics, and one line for each thing that happens (T-D1-09).

use serde_json::json;
use svapna_dream::{
    By, Change, EndReason, Fault, ItemStore, Night, Reason, Recovery, Trace, Trigger,
};
use svapna_memory::Scope;

use crate::h::*;
use crate::lab::*;

/// A small random source with a fixed seed.
pub struct Draw(u64);

impl Draw {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    pub fn of<T: Copy>(&mut self, all: &[T]) -> T {
        let count = u64::try_from(all.len()).expect("small");
        all[usize::try_from(self.below(count)).expect("small")]
    }
}

pub fn random_change(draw: &mut Draw, n: u64) -> Change {
    let node = draw.of(&[K3, P8, NEW]);
    let store = draw.of(&[ItemStore::Candidates, ItemStore::Pending]);
    let scope = [pa(), pb(), Scope::User][usize::try_from(draw.below(3)).expect("small")].clone();
    let id = draw.of(&[C1, C2, C3, C4]);
    match draw.below(6) {
        0 => watermark(draw.of(&[CH1, CH2, CH3]), draw.below(500)),
        1 => score_set(&n.to_string(), node, 50_000),
        2 => strike(node, draw.of(&[TK1, TK2])),
        3 => source(node, draw.of(&[CH1, CH2, CH3]), TK1, draw.below(100)),
        4 => remove_item(store, scope, id),
        _ => {
            let words = format!("{MARK} {n} \u{e9}\u{92e} \"quoted\" \\ \n");
            let nested = json!({ "deep": [words.clone(), { "more": words.clone() }] });
            let item = json!({ "chats": [CH2], "id": id, "text": words, "rest": nested });
            Change::Put {
                store,
                scope,
                id: node_id(id),
                item: object(item),
            }
        }
    }
}

fn assert_no_words(what: &str, home: &Home, lines: &[String]) {
    home.assert_quiet(what);
    for line in lines {
        assert!(!line.contains(MARK), "{what}: {line}");
        assert!(!line.contains("NODE-TEXT"), "{what}: {line}");
    }
}

#[test]
fn t09_random_changes_leave_no_word() {
    let home = Home::bare("quiet");
    let w = home.open_no_git();
    let mut draw = Draw::new(0x5eed_0009);
    let mut changed = 0;
    let ((), lines) = log_lines(|| {
        for n in 0..300 {
            let before = home.files();
            let count = 1 + draw.below(6);
            let list: Vec<_> = (0..count).map(|_| random_change(&mut draw, n)).collect();
            w.change(By::User, |_| list).expect("a random list");
            changed += usize::from(home.files() != before);
        }
    });
    drop(w);
    assert!(changed > 240, "{changed}");
    assert_eq!(
        lines.len(),
        changed,
        "one line for each change that changes something"
    );
    let items = home
        .files()
        .into_iter()
        .filter(|(name, _)| name.contains('/'));
    assert!(
        items.map(|(_, text)| text).any(|text| text.contains(MARK)),
        "the words are stored"
    );
    assert_no_words("random changes", &home, &lines);
}

/// The lines dream state wrote while `f` ran; memory writes its own.
fn dream_lines<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    let (out, mut lines) = log_lines(f);
    lines.retain(|line| line.contains("dream"));
    (out, lines)
}

#[test]
fn t09_one_line_for_each_thing_that_happens() {
    let home = Home::seeded("quiet-lines");
    let _ = std::fs::remove_file(home.file("ledger.snapshot.json"));
    let w = home.open();
    let mut all = Vec::new();
    let mut assert_lines = |what: &str, lines: Vec<String>, want: usize| {
        assert_eq!(lines.len(), want, "{what}: {lines:?}");
        assert_no_words(what, &home, &lines);
        all.extend(lines);
    };
    let (_, lines) = dream_lines(|| w.read().expect("read"));
    assert_lines("a snapshot rebuild", lines, 1);
    w.change(By::User, |_| vec![watermark(CH3, 1)])
        .expect("a change writes the snapshot");
    let (run, lines) = dream_lines(|| w.begin(Trigger::Now).expect("begin"));
    assert!(
        lines.iter().all(|line| line.contains(run.id().as_str())),
        "{lines:?}"
    );
    assert_lines("begin", lines, 1);
    let ((), lines) = dream_lines(|| run.drop_run(EndReason::Cancelled).expect("drop"));
    assert_lines("a drop", lines, 1);
    drop(run);
    let (_, lines) = dream_lines(|| w.recover().expect("recover"));
    assert_lines("a recovery", lines, 1);
    let ((), lines) = dream_lines(|| w.trim(time(T0)).expect("trim"));
    assert_lines("a trim", lines, 1);
    assert_eq!(all.len(), 5);
}

#[test]
fn t09_a_commit_and_its_apply_have_a_line_each() {
    let home = Home::begun("quiet-commit");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    answers(&run);
    let ((), lines) = dream_lines(|| {
        run.commit(w.at(), |_| Ok(night(false))).expect("commit");
    });
    assert!(
        lines.iter().all(|line| line.contains(run.id().as_str())),
        "{lines:?}"
    );
    assert_no_words("a commit", &home, &lines);
    assert_eq!(lines.len(), 2, "{lines:?}");
}

#[test]
fn t09_a_refusal_has_one_line_with_its_reason() {
    let home = Home::begun("quiet-refused");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let base = w.at();
    let assert_refusal = |what: &str, lines: Vec<String>, reason: &str| {
        let said = lines.iter().filter(|line| line.contains(reason)).count();
        assert_eq!(said, 1, "{what}: {lines:?}");
        assert_no_words(what, &home, &lines);
    };
    let build = |changes: Vec<Change>| Night {
        changes,
        note: Some(note()),
        ..Night::default()
    };

    let (_, lines) = dream_lines(|| w.begin(Trigger::Now).map(|_| ()).expect_err("busy"));
    assert_refusal("busy", lines, "another caller works on the dream run");
    let bad = vec![candidate(pa(), C5), score("x", P8, 5)];
    let (_, lines) = dream_lines(|| run.commit(base, |_| Ok(build(bad))).expect_err("invalid"));
    assert_refusal(
        "invalidChange",
        lines,
        "change 2: its node has no score yet",
    );
    let words = object(json!({ "text": format!("{MARK}{}", "x".repeat(300_000)) }));
    let big = || run.append(Trace::Observations, "big", &[], words.clone());
    let (_, lines) = dream_lines(|| big().expect_err("too large"));
    assert_refusal("tooLarge", lines, "would be too large");
    let stale = commit_id(crate::nodes::H1);
    let (_, lines) = dream_lines(|| run.commit(stale, |_| Ok(night(false))).expect_err("stale"));
    assert_refusal("memory", lines, "a dream-state call was refused");
    let seen = Reason::Damaged {
        path: home.file("ledger.jsonl"),
        line: None,
    };

    w.seam
        .fault("append ledger.jsonl", || Fault::Refuse(full()));
    let (_, lines) = dream_lines(|| run.commit(base, |_| Ok(night(false))).expect_err("a fault"));
    assert_refusal(
        "unapplied",
        lines,
        &format!("dream run {} isn't settled yet", run.id()),
    );
    w.seam.calm();
    let (found, lines) = dream_lines(|| w.recover().expect("recover"));
    assert!(matches!(found, Recovery::Applied { .. }), "{found:?}");
    assert_no_words("a recovery", &home, &lines);
    let (_, lines) = dream_lines(|| run.stored(Trace::Debates, "d1").expect_err("ended"));
    assert_refusal("ended", lines, "the dream run has ended");
    drop(run);
    let (_, lines) = dream_lines(|| w.start_fresh(&seen).expect_err("not allowed"));
    assert_refusal("notAllowed", lines, "not in this state");

    w.seam.refuse("write candidates/user.json");
    let put = || w.change(By::User, |_| vec![candidate(Scope::User, C1)]);
    let (_, lines) = dream_lines(|| put().expect_err("io"));
    assert_refusal("io", lines, "a dream-state call was refused");
    w.seam.calm();
    home.write("pending/user.json", format!("{MARK} not json"));
    let (_, lines) = dream_lines(|| w.recover().expect_err("damaged"));
    assert_refusal("unavailable", lines, "dream state is unavailable");
}
