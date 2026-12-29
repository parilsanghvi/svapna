//! A memory that was there and didn't help (T-D5-10), and what the grouping asks of the chats' own records.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use serde_json::{Value, json};
use svapna_dream::grouping::{Corrections, Seen};
use svapna_dream::reading::Relation::Supports;
use svapna_dream::{
    Change, CorrectedBy, Event, Evidence, Facts, Label, Labelled, LedgerState, SeenTask,
};
use svapna_store::ChatId;

use crate::lab::{K3, P8, event, node_id};
use crate::nodes::PA;
use crate::rec::{ENDED, NOW, Pc, STARTED, end_record, prj, tk};
use crate::rig::*;
use crate::say::*;

#[tokio::test(start_paused = true)]
async fn t10_there_and_corrected() {
    let mut rig = Rig::new("d5t10");
    let once = || vec![seen(&PNPM, "TK5 d2 typed")];
    let twice = || vec![seen(&PNPM, "TK5 d2 typed"), seen(&PNPM, "TK5 d2 typed m6")];
    let known = || vec![about(seen(&PNPM, "TK5 d2 typed"), K3, Supports)];
    for (row, read, memory, was_there, was_corrected, helped, calls) in [
        ("a, b", once(), live(K3, &PNPM), true, true, false, 1),
        ("c", once(), live(K3, &PNPM), true, false, true, 1),
        ("d", once(), live(K3, &PNPM), false, true, true, 1),
        ("e", twice(), live(K3, &PNPM), true, true, false, 1),
        ("g", once(), benched(K3, &PNPM), true, true, true, 1),
        ("h", known(), live(K3, &PNPM), true, true, false, 0),
        (
            "of the user",
            once(),
            of_user(live(K3, &PNPM)),
            true,
            true,
            false,
            1,
        ),
    ] {
        rig.clear();
        let is_users = memory.scope == svapna_memory::Scope::User;
        rig.library.learned = vec![memory];
        if was_there {
            rig.had.insert((tk(5), K3.to_owned()));
        }
        if was_corrected {
            rig.corrected.insert(tk(5));
        }
        rig.sc.answer((0..calls).map(|_| A::Same));
        let out = rig.night(2, &read).await;
        assert_eq!((out.calls(), rig.all().len()), (calls, 0), "{row}");
        let (evidence, events) = if helped {
            (vec!["k3m9q2xa [TK5 d2 typed]".to_owned()], vec![])
        } else {
            (vec![], vec![format!("notWorking:{K3}:{}", tk(5))])
        };
        assert!(!is_users || !helped, "{row}");
        assert_eq!((out.evidence(), out.events()), (evidence, events), "{row}");
    }
}

#[tokio::test(start_paused = true)]
async fn t10_f_two_tasks() {
    let mut rig = Rig::new("d5t10f");
    rig.library.learned = vec![live(K3, &PNPM)];
    let mut events = Vec::new();
    for (n, task) in [(2, 5), (3, 6)] {
        rig.had.insert((tk(task), K3.to_owned()));
        rig.corrected.insert(tk(task));
        rig.sc.answer([A::Same]);
        let out = rig
            .night(n, &[seen(&PNPM, &format!("TK{task} d{n} typed"))])
            .await;
        assert_eq!(out.evidence(), [""; 0]);
        events.extend(out.events());
    }
    let wanted = [5, 6].map(|task| format!("notWorking:{K3}:{}", tk(task)));
    assert_eq!(events, wanted);
}

/// The other task of the same group is still evidence.
#[tokio::test(start_paused = true)]
async fn t10_only_that_task() {
    let mut rig = Rig::new("d5t10g");
    rig.library.learned = vec![live(K3, &PNPM)];
    rig.had.insert((tk(5), K3.to_owned()));
    rig.had.insert((tk(6), P8.to_owned()));
    rig.corrected.extend([tk(5), tk(6)]);
    rig.sc.answer([A::Same]);
    let read = [seen(&PNPM, "TK5 d2 typed"), seen(&PNPM, "TK6 d2 typed")];
    let out = rig.night(2, &read).await;
    assert_eq!(out.evidence(), ["k3m9q2xa [TK6 d2 typed]"]);
    assert_eq!(out.events(), [format!("notWorking:{K3}:{}", tk(5))]);
}

/// The source that a candidate brings along is looked at as any other (N14).
#[tokio::test(start_paused = true)]
async fn t10_i_in_a_candidate() {
    let mut rig = Rig::new("d5t10i");
    rig.library.learned = vec![live(K3, &PNPM)];
    rig.put([put(&cand("c0000001", &PNPM, "TK5 d1 typed; TK7 d1 typed"))]);
    rig.had.insert((tk(5), K3.to_owned()));
    rig.corrected.insert(tk(5));
    rig.sc.answer([A::Same]);
    let out = rig.night(2, &[seen(&PNPM, "TK6 d2 typed")]).await;
    let evidence = out.evidence().join(" ");
    for source in ["TK6 d2 typed", "TK7 d1 typed"] {
        assert_eq!(evidence.matches(source).count(), 1, "{evidence}");
    }
    assert!(!evidence.contains("TK5"), "{evidence}");
    assert!(out.events().contains(&format!("notWorking:{K3}:{}", tk(5))));
    assert_eq!(rig.all(), [""; 0]);
}

/// GR9: in the root slot or opened; a memory that the agent only named wasn't in front of the task.
#[test]
fn t10_what_was_in_front_of_a_task() {
    let pc = Pc::new("d5t10had");
    let task = |n: usize, shown: &[&str], opened: &[&str], declared: &[&str]| -> ChatId {
        let entry = |ids: &[&str]| -> Vec<Value> {
            let own = ids.iter();
            own.map(|id| json!({ "id": id, "at": ENDED })).collect()
        };
        let mut memory = json!({ "state": "ready", "commit": "c", "shown": { "user": [], "project": shown }, "cut": false, "offered": true });
        let chat = pc.chat(PA);
        let first = pc.say(&chat, STARTED);
        pc.record(&chat, json!({ "taskId": tk(n), "startedAt": STARTED, "requestSeq": first, "systemPromptVersion": 4, "model": "a-model", "memory": memory }));
        let finished = json!({ "type": "taskFinished", "taskId": tk(n) });
        let last = pc.append(&chat, ENDED, finished);
        let mut end = end_record(&tk(n), ENDED, "agent", "P", last);
        memory["opened"] = json!(entry(opened));
        memory["declared"] = json!(entry(declared));
        end["memory"] = memory;
        pc.record(&chat, end);
        chat
    };
    let shown = task(1, &[K3], &[], &[]);
    let opened = task(2, &[P8], &[K3], &[K3]);
    let named = task(3, &[P8], &[], &[K3]);
    let gone = task(4, &[K3], &[], &[]);
    pc.delete(&gone, ENDED);
    pc.clock.set(NOW);
    let (store, state) = (pc.reopened(), LedgerState::default());
    let facts = Facts::read(&store, &state, &*pc.clock).expect("the facts");
    let evidence = Evidence::default();
    let seen = Seen {
        store: &store,
        clock: &*pc.clock,
        state: &state,
        facts: &facts,
        evidence: &evidence,
        known: Mutex::default(),
    };
    let had = |chat: &ChatId, n: usize| seen.had(chat, &tk(n), &node_id(K3));
    assert!(had(&shown, 1), "in the root slot");
    assert!(had(&opened, 2), "opened");
    assert!(!had(&shown, 2), "another chat's task");
    assert!(!had(&gone, 4), "its chat is deleted");
    assert!(!had(&cht(1), 1), "a chat nobody knows");
    assert!(!seen.had(&shown, &tk(1), &node_id(P8)), "another memory");
    assert!(!had(&named, 3), "only named by the agent");
}

/// Recorded by tonight, with a final label or without one; the messages are tonight's words alone (SO8).
#[test]
fn t10_what_counts_as_corrected() {
    let open = |by: &[CorrectedBy]| SeenTask {
        project: prj(PA),
        started: STARTED.to_owned(),
        ended: date(0),
        corrections: by.iter().copied().collect(),
    };
    let ended = |label| Labelled {
        project: prj(PA),
        label,
        ended: date(0),
        failed_runs: 0,
        weakened: false,
    };
    let state = LedgerState {
        tasks: BTreeMap::from([
            (tk(1), open(&[CorrectedBy::Words])),
            (tk(2), open(&[])),
            (tk(3), open(&[CorrectedBy::OldLines])),
        ]),
        labels: BTreeMap::from([
            (tk(4), ended(Label::Corrected)),
            (tk(5), ended(Label::PassedFirst)),
        ]),
        ..LedgerState::default()
    };
    let correction = |task: usize, by: CorrectedBy, message: Option<u64>| {
        let said = Event::Correction {
            project: prj(PA),
            chat: cht(task),
            task: tk(task),
            by,
            message,
        };
        event(format!("correction:{task}"), said)
    };
    let label = |task: usize, label: Label| {
        let said = Event::Label {
            project: prj(PA),
            chat: cht(task),
            task: tk(task),
            label,
            ended: date(0),
            failed_runs: 0,
            weakened: false,
            failed_commands: Some(0),
        };
        event(format!("label:{}", tk(task)), said)
    };
    let tonight: Vec<Change> = vec![
        correction(6, CorrectedBy::Words, Some(7)),
        correction(7, CorrectedBy::Undone, None),
        label(8, Label::Corrected),
        label(9, Label::PassedAfterRetry),
    ];
    let all = Corrections::of(&state, &tonight);
    let tasks: BTreeSet<String> = [1, 3, 4, 6, 7, 8].map(tk).into();
    assert_eq!(all.tasks, tasks);
    assert_eq!(all.messages, BTreeSet::from([(cht(6), 7)]));
}
