//! Which chats are read, parts that fail for nights, chat files that can't be read, and the projects left unread (T-D4-01, 08, 73, 76, 77).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use svapna_dream::reading::Memories;
use svapna_dream::{EndReason, Event, SkippedPart, Stop};
use svapna_store::ChatId;

use crate::lab::{TK2, day, event};
use crate::nodes::{PA, PB};
use crate::rec::{STARTED, prj};
use crate::rig::*;
use crate::stored::Place;
use crate::talk::*;

const DAY: u64 = 24 * 60 * 60;

fn late(first: usize, days: u64) -> Place {
    Place {
        first,
        late: days * DAY,
        ..Place::default()
    }
}

/// T-D4-01 without row e: a child chat can't be written yet.
#[tokio::test(start_paused = true)]
async fn t01_which_chats_are_read_and_in_what_order() {
    let rig = Rig::new("d4t01");
    let alpha = rig.chat_at("alpha", &lesson("alpha"), late(0, 6));
    let old = lesson("delta b");
    let old_chat = rig.chat_at("b", &old, late(10, 0));
    rig.is_read(&old_chat, 3);
    let gamma = rig.chat_at("gamma", &lesson("delta c"), late(20, 0));
    rig.is_read(&gamma, 3);
    let more = lesson("delta c")
        .typed(&format!("gamma: {RULE}."))
        .agent("I used pnpm.")
        .close();
    more.go_on(&rig.pc, &gamma, 3, late(20, 5));
    let first_chat = rig.chat_at("d", &lesson("delta d"), late(30, 6));
    rig.pc.onboard(&first_chat);
    let open = Script::new().typed("delta f: go on").agent("I began.");
    rig.chat_at("f", &open, late(40, 7));
    let broken = rig.chat_at("g", &lesson("delta g"), late(50, 0));
    let read_before = rig.chat_at("h", &lesson("delta h"), late(60, 0));
    rig.is_read(&read_before, 3);
    rig.break_file(&broken, "messages.jsonl");
    rig.break_file(&read_before, "tasks.jsonl");
    rig.at(0);
    rig.sc.answer([A::nothing(), A::nothing()]);
    let tonight = rig.read().await;
    let sent = rig.sc.take();
    let asked: Vec<String> = sent.iter().map(Sent::brief).collect();
    assert_eq!(asked, ["F gamma", "F alpha"]);
    for one in &sent {
        assert!(!one.text.contains("delta"), "{}", one.text);
    }
    assert_eq!(tonight.stop, None);
    assert_eq!(tonight.read.watermarks, [(alpha, 3), (gamma, 6)].into());
    let failed = SkippedPart { from: 1, to: None };
    assert_eq!(tonight.read.failed, [(broken, failed)].into());
    let events = rig.own(&rig.commit(tonight));
    let want = ["failed g 1 null 2026-12-22", "mark alpha 3", "mark gamma 6"];
    assert_eq!(events, want);
}

fn bad_twice() -> [A; 2] {
    [A::bad(), A::bad()]
}

fn good() -> A {
    A::Ok(learned("m2", "The user wants pnpm in this part."))
}

/// Three parts of four records, a task in each, whose windows are over; the first part is read.
fn three_parts(label: &str) -> (Rig, ChatId) {
    let rig = Rig::new(label);
    let chat = rig.chat("alpha", 0, &long("alpha", 3));
    rig.past_the_window();
    rig.is_read(&chat, 4);
    (rig, chat)
}

#[tokio::test(start_paused = true)]
async fn t08_a_three_nights_then_skipped() {
    let (rig, chat) = three_parts("d4t08a");
    let part = SkippedPart {
        from: 5,
        to: Some(8),
    };
    for (night, day) in [(0, "2026-12-22"), (1, "2026-12-23"), (2, "2026-12-24")] {
        rig.at(night);
        rig.sc.answer(bad_twice());
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), ["F alpha", "F alpha"], "{day}");
        assert_eq!(tonight.read.failed, [(chat.clone(), part)].into(), "{day}");
        let skipped = (night == 2).then(|| (chat.clone(), part));
        assert_eq!(tonight.read.skipped, skipped.into_iter().collect(), "{day}");
        let before = rig.pc.nights.home.text("ledger.jsonl").lines().count();
        let changes = rig.commit(tonight);
        let mut want = vec![format!("failed alpha 5 8 {day}")];
        if night == 2 {
            want.extend(["mark alpha 8".to_owned(), "skipped alpha 5 8".to_owned()]);
        }
        assert_eq!(rig.own(&changes), want);
        let labels = rig.labels(&changes, &["TK2", "t3"]);
        assert_eq!(labels, [""; 0], "{day}: the third part is still unread");
        // One commit writes all of a night's lines with one time.
        let ledger = rig.pc.nights.home.text("ledger.jsonl");
        let own: Vec<serde_json::Value> = ledger
            .lines()
            .skip(before)
            .map(|line| serde_json::from_str(line).expect("a line"))
            .collect();
        assert_eq!(own.len(), changes.len());
        assert!(own.iter().all(|line| line["at"] == own[0]["at"]));
    }
    let state = rig.state();
    assert_eq!(state.skipped, [(chat.clone(), vec![part])].into());
    assert_eq!(state.failed, BTreeMap::new());
    rig.sc.wild(|sent| {
        assert!(!sent.text.contains("says part 1"), "{}", sent.text);
        lesson_of(sent)
    });
    let changes = rig.night(3).await;
    assert_eq!(rig.sc.asked(), ["F alpha"]);
    assert_eq!(rig.own(&changes), ["mark alpha 12"]);
    let labels = rig.labels(&changes, &["TK2", "t3"]);
    assert_eq!(labels, ["label TK2 noSignal", "label t3 passedFirst"]);
}

#[tokio::test(start_paused = true)]
async fn t08_b_only_failures_count() {
    let (rig, _) = three_parts("d4t08b");
    let mut events = Vec::new();
    for (night, answers) in [
        (0, bad_twice().to_vec()),
        (1, vec![A::NoBudget]),
        (2, bad_twice().to_vec()),
        (3, bad_twice().to_vec()),
    ] {
        rig.sc.answer(answers);
        events.push(rig.own(&rig.night(night).await));
        rig.sc.take();
    }
    let want: [&[&str]; 4] = [
        &["failed alpha 5 8 2026-12-22"],
        &[],
        &["failed alpha 5 8 2026-12-24"],
        &[
            "failed alpha 5 8 2026-12-25",
            "mark alpha 8",
            "skipped alpha 5 8",
        ],
    ];
    assert_eq!(events, want);
}

#[tokio::test(start_paused = true)]
async fn t08_c_read_on_the_third_night() {
    let (rig, chat) = three_parts("d4t08c");
    for night in [0, 1] {
        rig.sc.answer(bad_twice());
        rig.night(night).await;
    }
    let nights = rig.state().failed[&chat].nights.clone();
    assert_eq!(nights.0, crate::rec::days(&["2026-12-22", "2026-12-23"]));
    rig.sc.answer([good(), A::nothing()]);
    let changes = rig.night(2).await;
    assert_eq!(rig.own(&changes), ["mark alpha 12"]);
    assert_eq!(rig.candidates().len(), 1, "learned from");
    let state = rig.state();
    assert_eq!((state.failed, state.skipped), Default::default());
}

#[tokio::test(start_paused = true)]
async fn t08_d_two_more_runs_in_the_same_night() {
    let (rig, _) = three_parts("d4t08d");
    rig.sc.answer(bad_twice());
    let first = rig.own(&rig.night(0).await);
    assert_eq!(first, ["failed alpha 5 8 2026-12-22"]);
    rig.sc.take();
    // 23:05 and 00:35 in `Asia/Kolkata`.
    for now in ["2026-12-22T17:35:00.000Z", "2026-12-22T19:05:00.000Z"] {
        rig.pc.clock.set(now);
        rig.pc.nights.home.fc.set(now);
        let tonight = rig.read().await;
        assert_eq!((rig.sc.asked().len(), tonight.stop), (0, None), "{now}");
        assert_eq!(rig.own(&rig.commit(tonight)), [""; 0], "{now}");
    }
}

#[tokio::test(start_paused = true)]
async fn t08_e_a_third_night_that_is_cut_before_its_commit() {
    let (mut rig, _) = three_parts("d4t08e");
    for night in [0, 1] {
        rig.sc.answer(bad_twice());
        rig.night(night).await;
    }
    rig.at(2);
    rig.sc.answer(bad_twice());
    drop(rig.read().await);
    rig.sc.take();
    rig.restart();
    let tonight = rig.read().await;
    assert!(tonight.run.resumed());
    assert_eq!(rig.sc.asked(), [""; 0]);
    let want = [
        "failed alpha 5 8 2026-12-24",
        "mark alpha 8",
        "skipped alpha 5 8",
    ];
    assert_eq!(rig.own(&rig.commit(tonight)), want);
}

#[tokio::test(start_paused = true)]
async fn t08_f_a_failing_part_keeps_its_end() {
    let rig = Rig::new("d4t08f");
    let add = |script: Script| {
        let said = format!("alpha: {RULE}, once more.");
        script.typed(&said).agent("I used pnpm.").close()
    };
    let mut script = add(long("alpha", 1));
    let chat = rig.chat("alpha", 0, &script);
    rig.is_read(&chat, 4);
    let mut events = Vec::new();
    for night in 0..3 {
        rig.sc.answer(bad_twice());
        events.extend(rig.own(&rig.night(night).await));
        let known = script.last();
        script = add(script);
        script.go_on(&rig.pc, &chat, known, Place::default());
    }
    let sent = rig.sc.take();
    assert!(
        sent.iter().all(|one| one.text == sent[0].text),
        "the same part"
    );
    let want = [
        "failed alpha 5 7 2026-12-22",
        "failed alpha 5 7 2026-12-23",
        "failed alpha 5 7 2026-12-24",
        "mark alpha 7",
        "skipped alpha 5 7",
    ];
    assert_eq!(events, want);
    rig.sc.answer([A::nothing()]);
    assert_eq!(rig.own(&rig.night(3).await), ["mark alpha 16"]);
}

/// T-D4-73's setting: `alpha` has TK1, which is read, and TK2; `beta` has t11, and something new on each night.
struct Broken {
    rig: Rig,
    chat: ChatId,
    other: ChatId,
    script: Script,
}

fn two_tasks() -> Script {
    let said = format!("alpha: {RULE}, again.");
    lesson("alpha").typed(&said).agent("I used pnpm.").close()
}

impl Broken {
    fn new(label: &str) -> Self {
        let rig = Rig::new(label);
        let chat = rig.chat("alpha", 0, &two_tasks());
        rig.is_read(&chat, 3);
        let script = lesson("beta");
        let other = rig.chat("beta", 10, &script);
        rig.past_the_window();
        Self {
            rig,
            chat,
            other,
            script,
        }
    }

    /// A night on which `beta` is read, and `alpha` as `answers` say; the requests and D4's events.
    async fn night(
        &mut self,
        night: usize,
        alpha: Option<A>,
    ) -> (Vec<Sent>, Vec<String>, Vec<String>) {
        if night > 0 {
            let known = self.script.last();
            let said = format!("beta: {RULE}, on night {night}.");
            let more = self.script.clone().typed(&said).agent("Done.").close();
            let days = 7 + u64::try_from(night).expect("small");
            more.go_on(&self.rig.pc, &self.other, known, late(10, days));
            self.script = more;
        }
        self.rig.sc.answer(alpha.into_iter().chain([A::nothing()]));
        let changes = self.rig.night(night).await;
        let mut events = self.rig.own(&changes);
        let mark = format!("mark beta {}", self.script.last());
        let read = events.iter().position(|event| *event == mark);
        events.remove(read.unwrap_or_else(|| panic!("{mark}: {events:?}")));
        let labels = self.rig.labels(&changes, &["TK2", "t11"]);
        (self.rig.sc.take(), events, labels)
    }
}

/// `is_known`: D2 saw TK2 before the file was damaged.
async fn t73_three_nights(label: &str, file: &str, is_known: bool) -> Broken {
    let mut b = Broken::new(label);
    if is_known {
        let seen = Event::Seen {
            project: prj(PA),
            task: TK2.to_owned(),
            started: STARTED.to_owned(),
            ended: day("2026-12-14"),
        };
        b.rig.pc.nights.apply(&[event(format!("seen:{TK2}"), seen)]);
    }
    b.rig.break_file(&b.chat, file);
    for (night, day) in [(0, "2026-12-22"), (1, "2026-12-23"), (2, "2026-12-24")] {
        let (sent, events, labels) = b.night(night, None).await;
        assert_eq!(sent.len(), 1, "{day}");
        assert!(!sent[0].text.contains("alpha"), "{day}");
        let mut want = vec![format!("failed alpha 4 null {day}")];
        if night == 2 {
            want.push("skipped alpha 4 null".to_owned());
        }
        assert_eq!(events, want);
        let has_label = |text: &str| labels.iter().any(|label| label == text);
        assert_eq!(
            has_label("label t11 passedFirst"),
            night == 2,
            "{day}: {labels:?}"
        );
        let of_tk2 = labels.iter().filter(|label| label.contains("TK2"));
        let is_due = night == 2 && is_known;
        let want = if is_due {
            &["label TK2 noSignal"][..]
        } else {
            &[]
        };
        assert_eq!(of_tk2.collect::<Vec<_>>(), want, "{day}");
    }
    assert!(b.rig.state().is_given_up(&b.chat));
    b
}

#[tokio::test(start_paused = true)]
async fn t73_a_and_e_a_messages_file_that_stays_unreadable() {
    let mut b = t73_three_nights("d4t73a", "messages.jsonl", true).await;
    // e: repaired, and something new was said.
    let file = b.rig.pc.file(&b.chat, "messages.jsonl");
    let broken = std::fs::read_to_string(&file).expect("the file");
    let rest = broken.split_once('\n').expect("lines").1;
    let whole = Broken::new("d4t73w");
    let first = std::fs::read_to_string(whole.rig.pc.file(&whole.chat, "messages.jsonl"));
    let first = first.expect("the file");
    let first = first.split_once('\n').expect("lines").0;
    std::fs::write(&file, format!("{first}\n{rest}")).expect("write");
    let more = two_tasks().typed("alpha: and more").agent("Done.").close();
    more.go_on(&b.rig.pc, &b.chat, 6, late(0, 8));
    let (sent, events, _) = b.night(3, None).await;
    assert_eq!((sent.len(), events), (1, Vec::new()));
    assert!(!sent[0].text.contains("alpha"), "{}", sent[0].text);
}

#[tokio::test(start_paused = true)]
async fn t73_b_a_tasks_file_that_stays_unreadable() {
    t73_three_nights("d4t73b", "tasks.jsonl", false).await;
}

/// A task that D2 never saw, since the file was damaged before, gets no label at all, and so no reward.
#[tokio::test(start_paused = true)]
async fn t73_a_a_task_that_nobody_saw() {
    t73_three_nights("d4t73a2", "messages.jsonl", false).await;
}

#[tokio::test(start_paused = true)]
async fn t73_c_a_file_that_is_repaired_the_next_day() {
    for file in ["messages.jsonl", "tasks.jsonl"] {
        let mut b = Broken::new("d4t73c");
        let before = b.rig.break_file(&b.chat, file);
        let (_, events, _) = b.night(0, None).await;
        assert_eq!(events, ["failed alpha 4 null 2026-12-22"], "{file}");
        std::fs::write(b.rig.pc.file(&b.chat, file), before).expect("write");
        let (sent, events, _) = b.night(1, Some(A::nothing())).await;
        assert_eq!((sent.len(), events), (2, vec!["mark alpha 6".to_owned()]));
        assert_eq!(b.rig.state().failed, BTreeMap::new(), "{file}");
    }
}

#[tokio::test(start_paused = true)]
async fn t73_d_nothing_unread_is_no_failure() {
    let mut b = Broken::new("d4t73d");
    b.rig.is_read(&b.chat, 6);
    b.rig.break_file(&b.chat, "tasks.jsonl");
    for night in 0..4 {
        let (sent, events, _) = b.night(night, None).await;
        assert_eq!((sent.len(), events), (1, Vec::new()), "{night}");
    }
    // Without its messages nobody can tell that nothing is new.
    let mut b = Broken::new("d4t73d2");
    b.rig.is_read(&b.chat, 6);
    b.rig.break_file(&b.chat, "messages.jsonl");
    let (_, events, _) = b.night(0, None).await;
    assert_eq!(events, ["failed alpha 7 null 2026-12-22"]);
}

#[tokio::test(start_paused = true)]
async fn t73_f_deleted_after_the_first_night() {
    let mut b = Broken::new("d4t73f");
    b.rig.break_file(&b.chat, "messages.jsonl");
    let (_, events, _) = b.night(0, None).await;
    assert_eq!(events, ["failed alpha 4 null 2026-12-22"]);
    b.rig.pc.delete(&b.chat, "2026-12-22T20:00:00Z");
    for night in 1..4 {
        let (sent, events, _) = b.night(night, None).await;
        assert_eq!((sent.len(), events), (1, Vec::new()), "{night}");
    }
}

/// Runs that are thrown away leave no night behind.
#[tokio::test(start_paused = true)]
async fn t08_a_dropped_run_counts_for_nothing() {
    let (rig, _) = three_parts("d4t08g");
    for night in 0..4 {
        rig.at(night);
        rig.sc.answer(bad_twice());
        let tonight = rig.read().await;
        assert_eq!(tonight.stop, None::<Stop>);
        rig.sc.take();
        tonight.run.drop_run(EndReason::Cancelled).expect("drop");
        assert_eq!(rig.state().failed, BTreeMap::new());
    }
}

/// T-D4-73 g: nights of a part, then one on which the file can't be read; the part begins anew after it.
#[tokio::test(start_paused = true)]
async fn t73_g_nights_of_a_part_are_not_nights_of_the_file() {
    let (rig, chat) = three_parts("d4t73g");
    let mut events = Vec::new();
    for night in 0..6 {
        let whole = (night == 2).then(|| rig.break_file(&chat, "messages.jsonl"));
        if whole.is_none() {
            rig.sc.answer(bad_twice());
        }
        events.push(rig.own(&rig.night(night).await));
        let asked = if whole.is_some() { 0 } else { 2 };
        assert_eq!(rig.sc.take().len(), asked, "{night}");
        assert!(!rig.state().is_given_up(&chat), "{night}");
        if let Some(whole) = whole {
            std::fs::write(rig.pc.file(&chat, "messages.jsonl"), whole).expect("write");
        }
    }
    let want: [&[&str]; 6] = [
        &["failed alpha 5 8 2026-12-22"],
        &["failed alpha 5 8 2026-12-23"],
        &["failed alpha 5 null 2026-12-24"],
        &["failed alpha 5 8 2026-12-25"],
        &["failed alpha 5 8 2026-12-26"],
        &[
            "failed alpha 5 8 2026-12-27",
            "mark alpha 8",
            "skipped alpha 5 8",
        ],
    ];
    assert_eq!(events, want);
}

/// T-D4-73 h: nights on which the file can't be read, then one on which its first part fails.
#[tokio::test(start_paused = true)]
async fn t73_h_nights_of_the_file_are_not_nights_of_a_part() {
    let (rig, chat) = three_parts("d4t73h");
    let whole = rig.break_file(&chat, "messages.jsonl");
    let mut events = Vec::new();
    for night in 0..3 {
        if night == 2 {
            std::fs::write(rig.pc.file(&chat, "messages.jsonl"), &whole).expect("write");
            rig.sc.answer(bad_twice());
        }
        events.extend(rig.own(&rig.night(night).await));
    }
    let want = [
        "failed alpha 5 null 2026-12-22",
        "failed alpha 5 null 2026-12-23",
        "failed alpha 5 8 2026-12-24",
    ];
    assert_eq!(events, want, "no part is given up on");
    assert_eq!(rig.state().skipped, BTreeMap::new());
}

/// T-D4-76's setting: `alpha` is of PA and holds two parts, `beta` is of PB and holds one.
fn two_projects() -> (Rig, ChatId) {
    let mut rig = Rig::new("d4t76");
    let known = BTreeMap::new();
    let project = prj(PB);
    rig.memories
        .insert(project.clone(), Memories { project, known });
    let chat = rig.chat("alpha", 0, &long("alpha", 2));
    let place = Place {
        project: PB,
        ..late(10, 1)
    };
    rig.chat_at("beta", &lesson("beta"), place);
    rig.past_the_window();
    rig.at(0);
    (rig, chat)
}

fn projects(names: &[&str]) -> BTreeSet<svapna_store::ProjectId> {
    names.iter().map(|name| prj(name)).collect()
}

#[tokio::test(start_paused = true)]
async fn t76_the_projects_with_something_left_to_read() {
    let ok = A::nothing;
    let no = || A::Refused;
    let rows: [(&str, Vec<A>, &[&str]); 8] = [
        ("a", vec![ok(), ok(), ok()], &[]),
        ("b, the first part", vec![A::bad(), A::bad(), ok()], &[PA]),
        (
            "b, the second part",
            vec![ok(), A::bad(), A::bad(), ok()],
            &[PA],
        ),
        ("c", vec![no(), no(), ok(), ok()], &[PA]),
        ("d, at once", vec![A::NoBudget], &[PA, PB]),
        ("d, between two parts", vec![ok(), A::NoBudget], &[PA, PB]),
        ("d, before the last chat", vec![ok(), ok(), A::Down], &[PB]),
        ("d, a wrong key", vec![ok(), ok(), A::BadKey], &[PB]),
    ];
    for (row, answers, want) in rows {
        let (rig, _) = two_projects();
        rig.sc.answer(answers);
        let tonight = rig.read().await;
        rig.sc.take();
        assert_eq!(tonight.read.unread, projects(want), "{row}");
        assert_eq!(tonight.stop.is_some(), row.starts_with('d'), "{row}");
    }
}

/// T-D4-76 e: a file that can't be read, on each night until the chat is given up on.
#[tokio::test(start_paused = true)]
async fn t76_e_a_chat_file_that_cannot_be_read() {
    let (rig, chat) = two_projects();
    rig.break_file(&chat, "messages.jsonl");
    rig.sc.wild(|_| A::nothing());
    for (night, want) in [(0, &[PA][..]), (1, &[PA]), (2, &[PA]), (3, &[])] {
        rig.at(night);
        let tonight = rig.read().await;
        assert_eq!(tonight.read.unread, projects(want), "{night}");
        rig.commit(tonight);
    }
}

/// T-D4-76 f: a chat deleted before its call, or while it is out, leaves nothing to read.
#[tokio::test(start_paused = true)]
async fn t76_f_a_chat_that_is_gone() {
    for is_out in [false, true] {
        let (rig, chat) = two_projects();
        let delete = rig.delete_live(&chat);
        let mut calls = 0;
        rig.sc.wild(move |_| {
            calls += 1;
            if calls == if is_out { 2 } else { 1 } {
                delete();
            }
            A::nothing()
        });
        let tonight = rig.read().await;
        assert_eq!(tonight.read.unread, projects(&[]), "{is_out}");
        assert_eq!(tonight.stop, None, "{is_out}");
    }
}

/// T-D4-76 g: a part given up on leaves nothing to read only when it was the last one.
#[tokio::test(start_paused = true)]
async fn t76_g_a_part_that_is_given_up() {
    for (is_last, on_the_third) in [(false, &[PA][..]), (true, &[])] {
        let (rig, chat) = two_projects();
        if is_last {
            rig.is_read(&chat, 4);
        }
        for (night, want) in [(0, &[PA][..]), (1, &[PA]), (2, on_the_third)] {
            rig.at(night);
            rig.sc.wild(|sent| {
                if sent.brief().ends_with("alpha") {
                    A::bad()
                } else {
                    A::nothing()
                }
            });
            let tonight = rig.read().await;
            assert_eq!(tonight.read.unread, projects(want), "{is_last}, {night}");
            rig.commit(tonight);
        }
    }
}

/// T-D4-76 h: what isn't due yet, or can't be read without the project's memories.
#[tokio::test(start_paused = true)]
async fn t76_h_an_open_task_and_a_project_without_memories() {
    let mut rig = Rig::new("d4t76h");
    let open = Script::new().typed("alpha: go on").agent("I began.");
    rig.chat("alpha", 0, &open);
    rig.at(0);
    let tonight = rig.read().await;
    assert_eq!(
        (rig.sc.asked().len(), &tonight.read.unread),
        (0, &projects(&[]))
    );
    tonight.run.drop_run(EndReason::Cancelled).expect("drop");
    drop(tonight);
    rig.chat("beta", 10, &lesson("beta"));
    rig.memories.clear();
    let tonight = rig.read().await;
    assert_eq!(
        (rig.sc.asked().len(), &tonight.read.unread),
        (0, &projects(&[PA]))
    );
}

// T-D4-77: an answer that another svapna stored in another form

type Changed = fn(&mut serde_json::Map<String, Value>);

const OTHER_FORMS: [(&str, Changed); 4] = [
    ("a field is missing", |line| {
        line.remove("suspects").expect("a field");
    }),
    ("another type", |line| {
        line.insert("answers".to_owned(), json!("none"));
    }),
    ("no end", |line| {
        line.remove("to").expect("the end");
    }),
    ("an odd observation", |line| {
        line.insert("observations".to_owned(), json!([{ "later": 1 }]));
    }),
];

/// Changes the stored answers about this chat in every run that is there.
fn stored_otherwise(rig: &Rig, chat: &ChatId, change: Changed) {
    let mut count = 0;
    let runs = std::fs::read_dir(rig.pc.nights.home.d().join("runs")).expect("the runs");
    for run in runs {
        let file = run.expect("a run").path().join("observations.jsonl");
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let lines = text.lines().map(|line| {
            let mut line: Value = serde_json::from_str(line).expect("a line");
            let key = line["key"].as_str().expect("a key");
            if key.starts_with(&format!("a:{chat}:")) {
                count += 1;
                change(line.as_object_mut().expect("a line"));
            }
            format!("{line}\n")
        });
        let text: String = lines.collect();
        std::fs::write(&file, text).expect("the answers");
    }
    assert!(count > 0, "an answer to change");
}

/// Two long parts whose first was read before svapna went down, and another chat.
async fn half_read(rig: &mut Rig, chat: &ChatId, change: Changed) {
    let first = A::Ok(learned("m1", PNPM));
    rig.sc.answer([first, A::Down]);
    drop(rig.read().await);
    assert_eq!(rig.sc.asked(), ["F alpha", "F alpha"]);
    stored_otherwise(rig, chat, change);
    rig.restart();
}

#[tokio::test(start_paused = true)]
async fn t77_a_stored_answer_in_another_form() {
    for (row, change) in OTHER_FORMS {
        let mut rig = Rig::new("d4t77");
        let chat = rig.chat("alpha", 0, &long("alpha", 2));
        rig.chat_at("beta", &lesson("beta"), late(10, 0));
        rig.past_the_window();
        rig.at(0);
        half_read(&mut rig, &chat, change).await;
        rig.sc.wild(lesson_of);
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), ["F beta"], "{row}: no second part");
        let part = SkippedPart {
            from: 1,
            to: Some(4),
        };
        assert_eq!(tonight.read.failed, [(chat.clone(), part)].into(), "{row}");
        assert_eq!(tonight.read.watermarks.get(&chat), None, "{row}");
        assert_eq!(tonight.read.unread, [prj(PA)].into(), "{row}");
        assert_eq!(claims(&tonight.read), [PNPM], "{row}: beta's alone");
        let events = rig.own(&rig.commit(tonight));
        let want = ["failed alpha 1 4 2026-12-22", "mark beta 3"];
        assert_eq!(events, want, "{row}");

        rig.at(1);
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), ["F alpha", "F alpha"], "{row}: again");
        assert_eq!(claims(&tonight.read), [PNPM, PNPM], "{row}");
        let events = rig.own(&rig.commit(tonight));
        assert_eq!(events, ["mark alpha 8"], "{row}");
    }
}

/// A run that stops once more after it goes on by the failure it noted.
#[tokio::test(start_paused = true)]
async fn t77_the_failure_is_noted_once() {
    let mut rig = Rig::new("d4t77r");
    let chat = rig.chat("alpha", 0, &long("alpha", 2));
    rig.past_the_window();
    rig.at(0);
    half_read(&mut rig, &chat, OTHER_FORMS[0].1).await;
    drop(rig.read().await);
    rig.restart();
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), [""; 0]);
    let events = rig.own(&rig.commit(tonight));
    assert_eq!(events, ["failed alpha 1 4 2026-12-22"]);
}

#[tokio::test(start_paused = true)]
async fn t77_three_such_nights() {
    let mut rig = Rig::new("d4t77s");
    let chat = rig.chat("alpha", 0, &long("alpha", 2));
    rig.past_the_window();
    for (night, day) in [(0, "2026-12-22"), (1, "2026-12-23"), (2, "2026-12-24")] {
        rig.at(night);
        half_read(&mut rig, &chat, OTHER_FORMS[1].1).await;
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), [""; 0], "{day}");
        let mut want = vec![format!("failed alpha 1 4 {day}")];
        if night == 2 {
            want.extend(["mark alpha 4".to_owned(), "skipped alpha 1 4".to_owned()]);
        }
        assert_eq!(rig.own(&rig.commit(tonight)), want);
    }
    rig.at(3);
    rig.sc.wild(lesson_of);
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F alpha"], "the second part alone");
    assert_eq!(rig.own(&rig.commit(tonight)), ["mark alpha 8"]);
}
