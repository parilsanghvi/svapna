//! The five events in the ledger and what the state keeps of them (T-D2-55, 56, 58, 64).

use std::collections::BTreeSet;

use svapna_dream::Label::{NoSignal, PassedAfterRetry};
use svapna_dream::{
    By, Change, CorrectedBy, DreamError, Event, ItemStore, Label, LedgerState, Trigger, Words,
    finalize,
};

use crate::h::log_lines;
use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::rec::*;

fn tk3() -> String {
    tk(3)
}

fn seen(task: &str, project: &str) -> Change {
    let event_of = Event::Seen {
        project: prj(project),
        task: task.to_owned(),
        started: STARTED.to_owned(),
        ended: day("2026-12-14"),
    };
    event(format!("seen:{task}"), event_of)
}

fn correction(task: &str, by: CorrectedBy, message: Option<u64>) -> Change {
    let event_of = Event::Correction {
        project: prj(PA),
        chat: chat(CH1),
        task: task.to_owned(),
        by,
        message,
    };
    event(format!("correction:{task}:{}", by.as_str()), event_of)
}

fn label_change(task: &str, label: Label) -> Change {
    let event_of = Event::Label {
        project: prj(PA),
        chat: chat(CH1),
        task: task.to_owned(),
        label,
        ended: day("2026-12-14"),
        failed_runs: 0,
        weakened: false,
        failed_commands: Some(0),
    };
    event(format!("label:{task}"), event_of)
}

/// TL with TK1 undone, TK2 after a retry and corrected in CH2, and TK3's records gone.
fn five_events() -> Tl {
    let mut tl = Tl::new();
    tl.evidence.undone = vec![(TK1.to_owned(), CorrectedBy::Undone)];
    let mut other = task(TK2, "2026-12-14T09:20:00Z");
    records_for(&mut other, PassedAfterRetry);
    (other.first_seq, other.last_seq, other.said_done) = (1, Some(8), vec![7]);
    other.failed_commands = Some(1);
    let said = [(1, STARTED), (12, "2026-12-15T07:00:00Z")];
    let ch2 = chat_of(CH2, PA, vec![other], &said);
    tl.facts.chats.insert(1, ch2);
    tl.heard.words.push(Words {
        task: TK2.to_owned(),
        chat: chat(CH2),
        message: 12,
    });
    tl
}

/// T-D2-55's lines, written by `by` at `at`.
fn five_lines(at: &str, by: &str) -> String {
    let seen = |task: &str, ended: &str| {
        let event = format!(
            "{{\"kind\":\"seen\",\"project\":\"{PA}\",\"task\":\"{task}\",\"started\":\"{STARTED}\",\"ended\":\"{ended}\"}}"
        );
        line(&format!("seen:{task}"), at, by, &event)
    };
    let day = |day: &str| {
        let event = format!("{{\"kind\":\"day\",\"project\":\"{PA}\",\"day\":\"{day}\"}}");
        line(&format!("day:{PA}:{day}"), at, by, &event)
    };
    let correction = |chat: &str, task: &str, of: &str, message: &str| {
        let event = format!(
            "{{\"kind\":\"correction\",\"project\":\"{PA}\",\"chat\":\"{chat}\",\"task\":\"{task}\",\"by\":\"{of}\",\"message\":{message}}}"
        );
        line(&format!("correction:{task}:{of}"), at, by, &event)
    };
    let label = |chat: &str, task: &str, failed: u32| {
        let event = format!(
            "{{\"kind\":\"label\",\"project\":\"{PA}\",\"chat\":\"{chat}\",\"task\":\"{task}\",\"label\":\"corrected\",\"ended\":\"2026-12-14\",\"failedRuns\":{failed},\"weakened\":false,\"failedCommands\":{failed}}}"
        );
        line(&format!("label:{task}"), at, by, &event)
    };
    let gone = tk3();
    let gone_event = format!("{{\"kind\":\"gone\",\"task\":\"{gone}\"}}");
    [
        seen(TK1, "2026-12-14"),
        seen(TK2, "2026-12-14"),
        seen(&tk(15), "2026-12-15"),
        seen(&tk(16), "2026-12-16"),
        seen(&tk(17), "2026-12-17"),
        day("2026-12-14"),
        day("2026-12-15"),
        day("2026-12-16"),
        day("2026-12-17"),
        line(&format!("gone:{gone}"), at, by, &gone_event),
        correction(CH1, TK1, "undone", "null"),
        correction(CH2, TK2, "words", "12"),
        label(CH1, TK1, 0),
        label(CH2, TK2, 1),
    ]
    .concat()
}

/// Also T-D2-57 b: the user's change in between is in the state the night is built on.
#[test]
fn t55_the_five_events_byte_for_byte() {
    let home = Home::new("t55");
    let w = home.open();
    w.change(By::Svapna, |_| vec![seen(&tk3(), PA), waiting(pa(), W1)])
        .expect("an earlier night");
    let earlier = home.text("ledger.jsonl");
    home.fc.set(NOW);
    let tl = five_events();
    let run = w.begin(Trigger::Schedule).expect("begin");
    assert_eq!(home.text("ledger.jsonl"), earlier, "before the commit");
    let drop_it = remove_item(ItemStore::Pending, pa(), W1);
    w.change(By::User, |_| vec![drop_it]).expect("the user's");
    let id = run.id().clone();
    let clock = Zone::new(NOW);
    run.commit(w.at(), |state| {
        assert!(!state.pending.contains_key(&pa()));
        let (evidence, heard) = (&tl.evidence, &tl.heard);
        let changes = finalize(&state.ledger, &tl.facts, evidence, heard, &*clock);
        Ok(only(changes))
    })
    .expect("commit");
    let want = five_lines("2026-12-17T22:00:00.000Z", id.as_str());
    assert_eq!(home.text("ledger.jsonl"), earlier + &want);
    let state = w.read().expect("read").ledger.clone();
    assert_eq!(state.labels.len(), 2);
    drop(w);
    assert_eq!(home.open_no_git().read().expect("read").ledger, state);
    home.assert_snapshot("t55");
}

fn assert_refused(what: &str, home: &Home, w: &World, bad: Change) {
    let before = home.snap();
    let list = vec![seen(TK1, PA), bad, seen(TK2, PA)];
    match w.change(By::Svapna, |_| list) {
        Err(DreamError::InvalidChange { detail }) => {
            assert!(detail.starts_with("change 2: "), "{what}: {detail}");
            for text in [MARK, TK1, TK2, PA] {
                assert!(!detail.contains(text), "{what}: {detail}");
            }
        }
        other => panic!("{what}: expected invalidChange, got {other:?}"),
    }
    assert_eq!(home.snap(), before, "{what}");
}

#[test]
fn t56_bad_events_are_refused() {
    let home = Home::bare("t56");
    let w = home.open_no_git();
    w.change(By::Svapna, |_| vec![seen(&tk3(), PA)])
        .expect("a good one");
    let under = |key: String, change: Change| match change {
        Change::Event { event: of, .. } => event(key, of),
        other => other,
    };
    let started = |started: &str| {
        let event_of = Event::Seen {
            project: prj(PA),
            task: tk(4),
            started: started.to_owned(),
            ended: day("2026-12-14"),
        };
        event(format!("seen:{}", tk(4)), event_of)
    };
    let a_day = Event::Day {
        project: prj(PA),
        day: day("2026-12-15"),
    };
    let gone = Event::Gone {
        task: TK1.to_owned(),
    };
    let undone = correction(TK1, CorrectedBy::Undone, None);
    let words = correction(TK1, CorrectedBy::Words, Some(12));
    let rows = [
        (
            "a label of another task",
            under(format!("label:{TK2}"), label_change(TK1, NoSignal)),
        ),
        (
            "another day",
            event(format!("day:{PA}:2026-12-14"), a_day.clone()),
        ),
        (
            "a day of another project",
            event(format!("day:{PB}:2026-12-15"), a_day),
        ),
        ("a start that is a date", started("2026-12-14")),
        ("a start that is text", started(MARK)),
        (
            "gone, of another task",
            event(format!("gone:{TK2}"), gone.clone()),
        ),
        ("another kind's key", event(format!("label:{TK1}"), gone)),
        (
            "undone over words",
            under(format!("correction:{TK1}:undone"), words),
        ),
        (
            "words over undone",
            under(format!("correction:{TK1}:words"), undone),
        ),
        (
            "undone with a message",
            correction(TK1, CorrectedBy::Undone, Some(12)),
        ),
        (
            "old lines with a message",
            correction(TK1, CorrectedBy::OldLines, Some(12)),
        ),
        (
            "words without a message",
            correction(TK1, CorrectedBy::Words, None),
        ),
        ("a task that is a sentence", seen(MARK, PA)),
        ("a task in capitals", seen(&TK1.to_uppercase(), PA)),
    ];
    for (what, bad) in rows {
        assert_refused(what, &home, &w, bad);
    }
}

#[test]
fn t56_the_same_in_the_file_is_damage() {
    let of_pa = format!("\"project\":\"{PA}\"");
    let of_tk1 = format!("{of_pa},\"chat\":\"{CH1}\",\"task\":\"{TK1}\"");
    let seen = |more: &str| format!("{{\"kind\":\"seen\",{of_pa},\"task\":\"{TK1}\"{more}}}");
    let label = |rest: &str| format!("{{\"kind\":\"label\",{of_tk1},{rest}}}");
    let correction = |rest: &str| format!("{{\"kind\":\"correction\",{of_tk1},{rest}}}");
    let day = |day: &str| format!("{{\"kind\":\"day\",{of_pa},\"day\":\"{day}\"}}");
    let gone = |more: &str| format!("{{\"kind\":\"gone\",\"task\":\"{TK1}\"{more}}}");
    let ended = "\"ended\":\"2026-12-14\"";
    let numbers = "\"failedRuns\":0,\"weakened\":false,\"failedCommands\":0";
    let good_label = format!("\"label\":\"passedFirst\",{ended},{numbers}");
    let changed = |from: &str, to: &str| {
        assert!(good_label.contains(from), "{from}");
        label(&good_label.replace(from, to))
    };
    let (key_seen, key_label) = (format!("seen:{TK1}"), format!("label:{TK1}"));
    let key_day = format!("day:{PA}:2026-12-14");
    let key_gone = format!("gone:{TK1}");
    let (undone, words) = (
        format!("correction:{TK1}:undone"),
        format!("correction:{TK1}:words"),
    );
    let started = format!(",\"started\":\"{STARTED}\",{ended}");
    let good = [
        (&key_seen, seen(&started)),
        (&key_label, label(&good_label)),
        (&key_label, changed("Commands\":0", "Commands\":null")),
        (&key_day, day("2026-12-14")),
        (&key_gone, gone("")),
        (&undone, correction("\"by\":\"undone\",\"message\":null")),
        (&words, correction("\"by\":\"words\",\"message\":12")),
    ];
    let bad = [
        (&key_label, changed("passedFirst", "good")),
        (&key_label, changed("2026-12-14", "2026-02-30")),
        (&key_label, changed("Runs\":0", "Runs\":-1")),
        (&key_label, changed("Runs\":0", "Runs\":1.5")),
        (&key_label, changed("\"weakened\":false,", "")),
        (&key_label, changed(",\"failedCommands\":0", "")),
        (&key_label, label(&format!("{good_label},\"path\":\"src\""))),
        (
            &key_label,
            label(&good_label).replace(PA, &PA.to_uppercase()),
        ),
        (&key_seen, seen(&format!(",{ended}"))),
        (
            &key_seen,
            seen(&format!(",\"started\":\"2026-12-14\",{ended}")),
        ),
        (&key_day, day("2026-12-14T09:00:00Z")),
        (&key_day, day("2026-12-15")),
        (&key_gone, gone(&format!(",{of_pa}"))),
        (&undone, correction("\"by\":\"user\",\"message\":null")),
        (&undone, correction("\"by\":\"undone\",\"message\":12")),
        (&undone, correction("\"by\":\"undone\"")),
        (&undone, correction("\"by\":\"words\",\"message\":12")),
        (&words, correction("\"by\":\"words\",\"message\":null")),
        (&words, correction("\"by\":\"words\",\"message\":\"no\"")),
        (&key_gone.replace(TK1, TK2), gone("")),
    ];
    let stored = |key: &str, event: &str| {
        let home = Home::bare("t56file");
        let around = |id: &str| {
            let event = seen(&started).replace(TK1, id);
            line(&format!("seen:{id}"), T0, "svapna", &event)
        };
        let text = around(TK2) + &line(key, T0, "svapna", event) + &around(&tk3());
        home.write("ledger.jsonl", text);
        home
    };
    for (key, event) in good {
        let read = stored(key, &event).open_no_git().read().map(|_| ());
        assert!(read.is_ok(), "{event}: {read:?}");
    }
    for (key, event) in bad {
        let home = stored(key, &event);
        let want = home.damaged_line("ledger.jsonl", 2);
        assert_unavailable(&event, home.open_no_git().read(), &want);
    }
}

#[test]
fn t58_what_the_state_keeps() {
    let nights = Nights::new("t58");
    let same = |what: &str| -> LedgerState {
        nights.home.assert_snapshot(what);
        let state = nights.state();
        let again = nights.home.open_no_git().read().expect("read");
        assert_eq!(again.ledger, state, "{what}: after a restart");
        state
    };
    nights.apply(&[seen(TK1, PA), seen(TK2, PB)]);
    let state = same("seen");
    assert_eq!(state.tasks[TK1].ended, day("2026-12-14"));
    assert_eq!(state.tasks[TK1].started, STARTED);
    assert_eq!(state.tasks[TK2].project, prj(PB));
    nights.apply(&[correction(TK1, CorrectedBy::OldLines, None)]);
    nights.apply(&[correction(TK1, CorrectedBy::Undone, None)]);
    let both = BTreeSet::from([CorrectedBy::Undone, CorrectedBy::OldLines]);
    assert_eq!(same("corrections").tasks[TK1].corrections, both);
    for (project, date) in [(PA, "2026-12-14"), (PA, "2026-12-15"), (PB, "2026-12-15")] {
        let of = Event::Day {
            project: prj(project),
            day: day(date),
        };
        nights.apply(&[event(format!("day:{project}:{date}"), of)]);
    }
    let state = same("days");
    assert_eq!(state.days[&prj(PA)].0, days(&["2026-12-14", "2026-12-15"]));
    assert_eq!(state.days[&prj(PB)].0, days(&["2026-12-15"]));
    nights.apply(&[label_change(TK1, Label::Corrected)]);
    let labelled = same("label");
    assert_eq!(labelled.labels[TK1].label, Label::Corrected);
    assert!(!labelled.tasks.contains_key(TK1));
    nights.apply(&[correction(TK1, CorrectedBy::Words, Some(12))]);
    assert_eq!(same("a correction after the label"), labelled);
    let gone = Event::Gone {
        task: TK2.to_owned(),
    };
    nights.apply(&[event(format!("gone:{TK2}"), gone)]);
    let state = same("gone");
    assert!(state.tasks.is_empty() && !state.labels.contains_key(TK2));
}

#[test]
fn t58_five_thousand_labelled_tasks() {
    let nights = Nights::new("t58many");
    let mut all = Vec::new();
    for n in 1..=5_000 {
        let id = tk(n);
        all.push(seen(&id, PA));
        all.push(correction(&id, CorrectedBy::Undone, None));
        all.push(label_change(&id, Label::Corrected));
    }
    nights.apply(&all);
    let state = nights.state();
    assert_eq!((state.labels.len(), state.tasks.len()), (5_000, 0));
}

#[test]
fn t64_one_line_of_diagnostics() {
    let mut tl = five_events();
    let labels = tl.night();
    assert_eq!(only_kind(&labels, "label").len(), 2);
    let (_, lines) = log_lines(|| tl.night());
    let [line] = &lines[..] else {
        panic!("one line for a run: {lines:?}");
    };
    for part in ["waiting=3", "Corrected: 2", "Undone: 1", "Words: 1"] {
        assert!(line.contains(part), "{part}: {line}");
    }
    for id in [TK1, TK2, CH1, CH2, PA] {
        assert!(!line.contains(id), "{line}");
    }
    tl = Tl::new();
    let (_, lines) = log_lines(|| tl.night());
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("PassedFirst: 1"), "{lines:?}");
}
