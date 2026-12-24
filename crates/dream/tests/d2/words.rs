//! The user's words, and what is never a correction (T-D2-21 to 23, 69).

use svapna_dream::Label::{
    self, Abandoned, Corrected, Discarded, Failed, NoSignal, PassedAfterRetry, PassedFirst,
};
use svapna_dream::{
    Change, CorrectedBy, End, Event, Evidence, Heard, Labelled, Review, Words, finalize,
};

use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::rec::*;

type Setup = fn(&mut Tl);

const SAID: &str = "2026-12-15T07:00:00Z";

/// The chat and `seq` of each correction in the user's words.
fn corrections(changes: &[Change]) -> Vec<(String, u64)> {
    let words = |change: &Change| match change {
        Change::Event {
            event: Event::Correction { chat, message, .. },
            ..
        } => Some((chat.as_str().to_owned(), message.expect("a message"))),
        _ => None,
    };
    changes.iter().filter_map(words).collect()
}

/// Row a's message and words.
fn row_a(tl: &mut Tl) {
    tl.said(30, SAID);
    tl.hear(CH1, 30);
}

#[test]
fn t21_four_conditions_each_failing_alone() {
    let rows: [(&str, Setup, Label, bool); 15] = [
        ("a", row_a, Corrected, true),
        (
            "c",
            |tl| {
                tl.ch2(PB, &[(5, SAID)]);
                tl.hear(CH2, 5);
            },
            PassedFirst,
            false,
        ),
        (
            "d",
            |tl| {
                tl.said(15, "2026-12-14T08:50:00Z");
                tl.hear(CH1, 15);
            },
            PassedFirst,
            false,
        ),
        (
            "d, in another chat",
            |tl| {
                tl.ch2(PA, &[(5, "2026-12-14T08:50:00Z")]);
                tl.hear(CH2, 5);
            },
            PassedFirst,
            false,
        ),
        (
            "e",
            |tl| {
                tl.said(30, BEFORE_WC);
                tl.hear(CH1, 30);
            },
            Corrected,
            true,
        ),
        (
            "f",
            |tl| {
                tl.said(30, WC);
                tl.hear(CH1, 30);
            },
            PassedFirst,
            false,
        ),
        (
            "g",
            |tl| {
                row_a(tl);
                records_for(tl.tk1(), Abandoned);
            },
            Abandoned,
            false,
        ),
        (
            "h",
            |tl| {
                row_a(tl);
                records_for(tl.tk1(), Discarded);
            },
            Discarded,
            false,
        ),
        (
            "ended by deleting its chat",
            |tl| {
                tl.tk1().end = End::ChatDeleted;
                tl.delete_ch1();
                tl.ch2(PA, &[(5, SAID)]);
                tl.hear(CH2, 5);
            },
            Abandoned,
            false,
        ),
        (
            "i, failed",
            |tl| {
                row_a(tl);
                records_for(tl.tk1(), Failed);
            },
            Corrected,
            true,
        ),
        (
            "i, no signal",
            |tl| {
                row_a(tl);
                records_for(tl.tk1(), NoSignal);
            },
            Corrected,
            true,
        ),
        (
            "n",
            |tl| {
                row_a(tl);
                tl.tk1().end = End::Other;
            },
            Corrected,
            true,
        ),
        (
            "k",
            |tl| {
                tl.said(30, SAID);
                tl.hear_of(TK2, CH1, 30);
            },
            PassedFirst,
            false,
        ),
        (
            "a message nobody has",
            |tl| tl.hear(CH1, 31),
            PassedFirst,
            false,
        ),
        (
            "a chat nobody has",
            |tl| tl.hear(CH2, 30),
            PassedFirst,
            false,
        ),
    ];
    for (row, setup, want, corrected) in rows {
        let mut tl = Tl::new();
        setup(&mut tl);
        let events = tl.night();
        assert_eq!(label_of(&events, TK1), Some(want), "row {row}");
        assert_eq!(
            corrections(&events).len(),
            usize::from(corrected),
            "row {row}"
        );
    }
}

#[test]
fn t21_b_and_l_the_message_of_another_chat() {
    let mut tl = Tl::new();
    tl.ch2(PA, &[(5, SAID)]);
    tl.hear(CH2, 5);
    assert_eq!(corrections(&tl.night()), [(CH2.to_owned(), 5)]);
    assert_eq!(tl.label(), Some(Corrected));
    tl.said(30, SAID);
    tl.hear(CH1, 30);
    assert_eq!(
        corrections(&tl.night()),
        [(CH2.to_owned(), 5)],
        "one is enough"
    );
    assert_eq!(tl.label(), Some(Corrected));
}

#[test]
fn t21_j_a_final_label() {
    let mut tl = Tl::new();
    row_a(&mut tl);
    let label = Labelled {
        project: prj(PA),
        label: PassedFirst,
        ended: day("2026-12-14"),
        failed_runs: 0,
        weakened: false,
    };
    tl.state.labels.insert(TK1.to_owned(), label);
    assert_eq!(about(&tl.night(), TK1), [] as [&str; 0]);
}

#[test]
fn t21_a_correction_of_an_earlier_night_stays() {
    let nights = Nights::new("t21");
    let clock = Zone::new(FIRST_NIGHT);
    let mut tl = Tl::new();
    row_a(&mut tl);
    tl.facts.read_at = time("2026-12-15T22:00:00Z");
    let first = nights.night(&tl.facts, &tl.heard, &tl.evidence, &clock);
    let want = ["seen PA TK1 2026-12-14", "correction TK1 words"];
    assert_eq!(about(&first, TK1), want);
    tl.heard.words.clear();
    tl.facts.read_at = time(NOW);
    let second = nights.night(&tl.facts, &tl.heard, &tl.evidence, &clock);
    assert_eq!(about(&second, TK1), ["label TK1 Corrected"]);
}

#[test]
fn t22_words_inside_an_open_task() {
    type Steps = &'static [(&'static str, u64)];
    let rows: [(&str, &str, &str, Steps, u64, Label, u32); 10] = [
        (
            "a",
            "agent",
            "P",
            &[("say", 14), ("done", 20), ("gate", 21)],
            14,
            PassedFirst,
            0,
        ),
        (
            "b",
            "agent",
            "F P",
            &[
                ("done", 20),
                ("gate", 21),
                ("say", 26),
                ("done", 30),
                ("gate", 31),
            ],
            26,
            Corrected,
            1,
        ),
        (
            "c",
            "agent",
            "F P",
            &[
                ("say", 14),
                ("done", 20),
                ("gate", 21),
                ("say", 26),
                ("done", 30),
                ("gate", 31),
            ],
            14,
            PassedAfterRetry,
            1,
        ),
        (
            "d",
            "agent",
            "",
            &[("done", 20), ("say", 26), ("done", 30)],
            26,
            Corrected,
            0,
        ),
        (
            "e",
            "agent",
            "S P",
            &[
                ("done", 20),
                ("gate", 21),
                ("say", 26),
                ("done", 30),
                ("gate", 31),
            ],
            26,
            Corrected,
            0,
        ),
        (
            "f",
            "agent",
            "P",
            &[("done", 20), ("gate", 21), ("say", 22)],
            22,
            Corrected,
            0,
        ),
        (
            "a gate start alone, after Mark done",
            "user",
            "P",
            &[("gate", 20), ("say", 22)],
            22,
            Corrected,
            0,
        ),
        (
            "another task's gate start",
            "user",
            "P",
            &[("other gate", 13), ("say", 14)],
            14,
            NoSignal,
            0,
        ),
        ("g", "user", "P", &[("say", 14)], 14, NoSignal, 0),
        (
            "h",
            "agent",
            "P",
            &[("done", 20), ("gate", 21)],
            10,
            PassedFirst,
            0,
        ),
    ];
    let inside = "2026-12-14T08:30:00Z";
    for (row, how, runs, steps, message, want, failed_runs) in rows {
        let pc = Pc::new("t22");
        let ch1 = pc.chat(PA);
        pc.fillers(PA, 0);
        let before = "2026-12-14T07:00:00Z";
        pc.task(&ch1, TK2, before, before, "agent", "P");
        pc.until(&ch1, before, 10);
        let first = pc.say(&ch1, STARTED);
        assert_eq!(first, 10, "row {row}");
        pc.open(&ch1, TK1, STARTED, first);
        for (step, seq) in steps {
            pc.until(&ch1, inside, *seq);
            let got = match *step {
                "say" => pc.say(&ch1, inside),
                "done" => pc.finish_task(&ch1, inside),
                "gate" => pc.gate_started(&ch1, inside, TK1),
                _ => pc.gate_started(&ch1, inside, TK2),
            };
            assert_eq!(got, *seq, "row {row}");
        }
        pc.until(&ch1, ENDED, 40);
        pc.record(&ch1, end_record(TK1, ENDED, how, runs, 39));
        let facts = pc.facts(NOW);
        let heard = heard_words(&facts, &[(ch1.as_str(), message)]);
        let events = night_of(&facts, &heard, &Evidence::default());
        let (label, failed, ..) = label_event(&events, TK1).expect("a label");
        assert_eq!((label, failed), (want, failed_runs), "row {row}");
        let given = usize::from(want == Corrected);
        assert_eq!(corrections(&events).len(), given, "row {row}");
    }
}

#[test]
fn t23_what_is_never_a_correction() {
    let kept: Setup = |tl| {
        let at = time("2026-12-14T09:10:00Z");
        tl.tk1().reviews = vec![Review { at, kept: true }];
    };
    let rows: [(&str, Setup, Label); 5] = [
        ("no message at all", |_| {}, PassedFirst),
        (
            "a bare no, and nothing handed over",
            |tl| tl.said(30, SAID),
            PassedFirst,
        ),
        ("K and silence", kept, NoSignal),
        (
            "TK2 changes the same project",
            |tl| {
                let later = task(TK2, "2026-12-15T06:00:00Z");
                tl.facts.chats[1].tasks.as_mut().expect("tasks").push(later);
            },
            PassedFirst,
        ),
        (
            "TK2 is discarded",
            |tl| {
                let mut later = task(TK2, "2026-12-15T06:00:00Z");
                later.end = End::Discarded;
                tl.facts.chats[1].tasks.as_mut().expect("tasks").push(later);
            },
            PassedFirst,
        ),
    ];
    for (row, setup, want) in rows {
        let mut tl = Tl::new();
        setup(&mut tl);
        let events = tl.night();
        assert_eq!(only_kind(&events, "correction"), [] as [&str; 0], "{row}");
        assert_eq!(label_of(&events, TK1), Some(want), "{row}");
    }
    let mut tl = Tl::new();
    kept(&mut tl);
    row_a(&mut tl);
    assert_eq!(tl.label(), Some(Corrected), "K, then words");
}

#[test]
fn git_and_words_are_two_corrections_of_one_task() {
    let mut tl = Tl::new();
    row_a(&mut tl);
    tl.evidence.undone = vec![(TK1.to_owned(), CorrectedBy::OldLines)];
    let want = ["correction TK1 oldLines", "correction TK1 words"];
    assert_eq!(only_kind(&tl.night(), "correction"), want);
    assert_eq!(tl.label(), Some(Corrected));
}

#[test]
fn t69_a_task_svapna_closed_itself() {
    let (pc, _, _) = Pc::tl("t69", "agent", "P");
    let answers = pc.chat(PB);
    let id = |n: usize| tk(200 + n);
    for n in 14..=17 {
        let at = format!("2026-12-{n}T09:00:00Z");
        pc.task(&answers, &id(n), &at, &at, "harness", "");
    }
    let beside = pc.chat(PA);
    pc.task(&beside, TK2, SAID, SAID, "harness", "");
    let said = pc.say(&answers, "2026-12-18T09:00:00Z");
    let first = pc.night(NOW);
    assert_eq!(label_of(&first, TK1), Some(PassedFirst), "TL as ever");
    assert_eq!(only_kind(&first, "seen").len(), 9);
    let of_pa = ["14", "15", "16", "17"].map(|day| format!("day PA 2026-12-{day}"));
    assert_eq!(only_kind(&first, "day"), of_pa);
    let closes = "2026-12-28T18:30:00Z";
    assert_eq!(
        only_kind(&pc.night("2026-12-28T18:29:59Z"), "label").len(),
        0
    );
    let facts = pc.facts(closes);
    let plain = pc.nights.state();
    let clock = Zone::new(closes);
    let run = |heard: Heard| finalize(&plain, &facts, &Evidence::default(), &heard, &*clock);
    let events = run(all_read(&facts));
    assert_eq!(
        label_event(&events, &id(14)),
        Some((NoSignal, 0, false, Some(0)))
    );
    assert_eq!(label_of(&events, &id(15)), None);
    let mut heard = all_read(&facts);
    heard.words.push(Words {
        task: id(14),
        chat: answers.clone(),
        message: said,
    });
    let events = run(heard);
    assert_eq!(label_of(&events, &id(14)), Some(Corrected));
}
