//! What holds a label back, for how long, and that a final one stays (T-D2-14, 15, 17, 57, 70, 72).

use std::time::Duration;

use svapna_dream::Label::{
    Abandoned, Corrected, Discarded, Failed, NoSignal, PassedAfterRetry, PassedFirst, ReviewedClean,
};
use svapna_dream::{
    CorrectedBy, Evidence, Facts, Label, Provisional, Reading, Review, finalize, provisional,
};

use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::rec::*;

type Break = fn(&mut Tl);

const BROUGHT: &str = "2026-12-14T09:00:05Z";
const WAITING: Option<Provisional> = Some(Provisional {
    label: PassedFirst,
    is_final: false,
});

fn bring_back(tl: &mut Tl) {
    tl.tk1().brought = vec![time(BROUGHT)];
}

#[test]
fn t14_every_condition_holds_a_label_back() {
    let rows: [(&str, Break, Option<Label>); 14] = [
        ("nothing", |_| {}, Some(PassedFirst)),
        (
            "a",
            |tl| {
                let fillers = tl.facts.chats[1].tasks.as_mut().expect("tasks");
                fillers.pop();
            },
            None,
        ),
        (
            "b",
            |tl| {
                tl.said(30, "2026-12-17T10:00:00Z");
                tl.read_to(CH1, 29);
            },
            None,
        ),
        (
            "c",
            |tl| {
                tl.said(30, "2026-12-17T10:00:00Z");
                tl.read_to(CH1, 30);
            },
            Some(PassedFirst),
        ),
        (
            "d",
            |tl| {
                tl.said(30, WC);
                tl.read_to(CH1, 29);
            },
            Some(PassedFirst),
        ),
        (
            "a second before d",
            |tl| {
                tl.said(30, BEFORE_WC);
                tl.read_to(CH1, 29);
            },
            None,
        ),
        (
            "e",
            |tl| {
                tl.ch2(PA, &[(5, "2026-12-16T06:00:00Z")]);
                tl.read_to(CH2, 4);
            },
            None,
        ),
        (
            "f",
            |tl| {
                tl.ch2(PA, &[(5, WC), (6, "2026-12-17T21:00:00Z")]);
                tl.read_to(CH2, 4);
            },
            Some(PassedFirst),
        ),
        (
            "g",
            |tl| {
                tl.ch2(PB, &[(5, "2026-12-16T06:00:00Z")]);
                tl.read_to(CH2, 4);
            },
            Some(PassedFirst),
        ),
        (
            "i",
            |tl| {
                bring_back(tl);
                tl.facts.read_at = time("2026-12-17T18:40:00Z");
                tl.evidence = looked(TK1, "2026-12-17T18:20:00Z");
            },
            None,
        ),
        (
            "j, no commit",
            |tl| {
                bring_back(tl);
                tl.tk1().commit = false;
                tl.evidence = looked(TK1, "2026-12-17T18:20:00Z");
            },
            Some(PassedFirst),
        ),
        (
            "j, never brought back",
            |tl| tl.evidence = looked(TK1, "2026-12-17T18:20:00Z"),
            Some(PassedFirst),
        ),
        (
            "k",
            |tl| {
                tl.said(30, "2026-12-17T10:00:00Z");
                tl.state.watermarks.insert(chat(CH1), 29);
                tl.read_to(CH1, 30);
            },
            Some(PassedFirst),
        ),
        (
            "k, read by an earlier run",
            |tl| {
                tl.said(30, "2026-12-17T10:00:00Z");
                tl.state.watermarks.insert(chat(CH1), 30);
                tl.heard.watermarks.remove(&chat(CH1));
            },
            Some(PassedFirst),
        ),
    ];
    for (row, change, want) in rows {
        let mut tl = Tl::new();
        change(&mut tl);
        assert_eq!(tl.label(), want, "row {row}");
        if want.is_none() {
            assert_eq!(tl.provisional(), WAITING, "row {row}");
        }
    }
}

#[test]
fn t14_h_an_onboarding_chat_holds_nothing_back() {
    let (pc, ch1, ch3) = Pc::tl("t14h", "agent", "P");
    let other = pc.chat(PA);
    pc.say(&other, "2026-12-16T06:00:00Z");
    let facts = pc.facts(NOW);
    let heard = read_past([&ch1, &ch3]);
    let none = Evidence::default();
    assert_eq!(label_of(&night_of(&facts, &heard, &none), TK1), None);
    pc.onboard(&other);
    let facts = pc.facts(NOW);
    let events = night_of(&facts, &heard, &none);
    assert_eq!(label_of(&events, TK1), Some(PassedFirst));
}

#[test]
fn t14_i_the_next_nights_look_counts() {
    let mut tl = Tl::new();
    bring_back(&mut tl);
    tl.evidence = looked(TK1, "2026-12-17T18:35:00Z");
    assert_eq!(tl.label_at("2026-12-17T18:40:00Z"), Some(PassedFirst));
}

#[test]
fn t15_fourteen_more_days_and_no_longer() {
    let stuck_ch2: Break = |tl| {
        tl.ch2(PA, &[(5, "2026-12-16T06:00:00Z")]);
        tl.read_to(CH2, 4);
    };
    let unreadable: Break = |tl| tl.facts.chats[0].messages = Reading::Unreadable;
    let rows: [(&str, Label, Break, Option<Label>); 7] = [
        ("a", PassedFirst, stuck_ch2, Some(PassedFirst)),
        ("c", PassedFirst, unreadable, Some(NoSignal)),
        (
            "c, after a retry",
            PassedAfterRetry,
            unreadable,
            Some(NoSignal),
        ),
        ("c, reviewed", ReviewedClean, unreadable, Some(NoSignal)),
        ("d, failed", Failed, unreadable, Some(Failed)),
        (
            "d, corrected",
            Corrected,
            |tl| {
                tl.facts.chats[0].messages = Reading::Unreadable;
                tl.evidence.undone = vec![(TK1.to_owned(), CorrectedBy::Undone)];
            },
            Some(Corrected),
        ),
        (
            "e",
            PassedFirst,
            |tl| {
                tl.said(30, "2026-12-16T06:00:00Z");
                tl.read_to(CH1, 29);
            },
            None,
        ),
    ];
    for (row, records, change, want) in rows {
        let mut tl = Tl::seen();
        records_for(tl.tk1(), records);
        change(&mut tl);
        assert_eq!(tl.label_at(BEFORE_WAITED), None, "row {row}, first run");
        assert_eq!(tl.label_at(WAITED), want, "row {row}, second run");
    }
}

#[test]
fn t15_b_a_damaged_file_of_another_chat() {
    for name in ["messages.jsonl", "tasks.jsonl", "log.jsonl"] {
        let (pc, _, _) = Pc::tl("t15b", "agent", "P");
        let ch2 = pc.chat(PA);
        pc.task(&ch2, TK2, STARTED, ENDED, "agent", "P");
        pc.shell(&ch2, TK2, Some(0), "a line");
        pc.night(FIRST_NIGHT);
        pc.damage(&ch2, name);
        for at in [NOW, BEFORE_WAITED] {
            assert_eq!(label_of(&pc.night(at), TK1), None, "{name} at {at}");
        }
        let last = pc.night(WAITED);
        assert_eq!(label_of(&last, TK1), Some(PassedFirst), "{name}");
        let own = if name == "tasks.jsonl" {
            None
        } else {
            Some(NoSignal)
        };
        assert_eq!(label_of(&last, TK2), own, "{name}: its own task");
    }
}

#[test]
fn t17_a_final_label_never_changes() {
    let nights = Nights::new("t17");
    let clock = Zone::new(NOW);
    let mut tl = Tl::new();
    let first = nights.night(&tl.facts, &tl.heard, &tl.evidence, &clock);
    assert_eq!(label_of(&first, TK1), Some(PassedFirst));
    let own = |text: String| -> Vec<String> {
        let lines = text.lines().filter(|line| line.contains(TK1));
        lines.map(str::to_owned).collect()
    };
    let stored = own(nights.home.text("ledger.jsonl"));
    assert_eq!(stored.len(), 2, "its `seen` and its `label`: {stored:?}");
    let steps: [(&str, Break); 6] = [
        ("words from inside the window", |tl| {
            tl.said(30, "2026-12-15T07:00:00Z");
            tl.hear(CH1, 30);
        }),
        ("git found its work undone", |tl| {
            tl.evidence.undone = vec![(TK1.to_owned(), CorrectedBy::Undone)];
        }),
        ("Keep on a new card", |tl| {
            let at = time("2026-12-17T10:00:00Z");
            tl.tk1().reviews = vec![Review { at, kept: true }];
        }),
        ("the same night once more", |_| {}),
        ("the chat is deleted", Tl::delete_ch1),
        ("its records are gone", |tl| {
            tl.facts.chats.remove(0);
        }),
    ];
    for (what, change) in steps {
        change(&mut tl);
        for (at, zone) in [
            (NOW, kolkata as fn(_) -> _),
            ("2026-12-18T22:00:00Z", los_angeles),
        ] {
            tl.facts.read_at = time(at);
            clock.travel(zone);
            let events = nights.night(&tl.facts, &tl.heard, &tl.evidence, &clock);
            assert_eq!(about(&events, TK1), [] as [&str; 0], "{what}");
            assert_eq!(own(nights.home.text("ledger.jsonl")), stored, "{what}");
            let now = provisional(&nights.state(), &tl.facts, &*clock, TK1);
            let want = Provisional {
                label: PassedFirst,
                is_final: true,
            };
            assert_eq!(now, Some(want), "{what}");
        }
    }
}

/// TL as records, read at NOW, then something happens before the commit.
fn between(name: &str, act: impl FnOnce(&Pc, &svapna_store::ChatId)) -> (Pc, Vec<String>) {
    let (pc, ch1, _) = Pc::tl(name, "agent", "P");
    pc.night(FIRST_NIGHT);
    let mut facts = pc.facts(NOW);
    act(&pc, &ch1);
    facts.look_again(&pc.store);
    let heard = all_read(&facts);
    let events = pc.night_with(&facts, &heard, &Evidence::default());
    let events = about(&events, TK1);
    (pc, events)
}

#[test]
fn t57_what_happens_between_the_reading_and_the_commit() {
    let later = "2026-12-17T22:05:00Z";
    let (_pc, events) = between("t57", |_, _| {});
    assert_eq!(events, ["label TK1 PassedFirst"], "nothing");
    let (_pc, events) = between("t57a", |pc, ch1| pc.delete(ch1, later));
    assert_eq!(events, ["label TK1 NoSignal"], "row a");
    let (_pc, events) = between("t57e", |pc, ch1| {
        pc.say(ch1, later);
    });
    assert_eq!(events, ["label TK1 PassedFirst"], "row e");
    let (pc, events) = between("t57h", |pc, ch1| {
        pc.delete(ch1, later);
        pc.purge(ch1);
    });
    assert_eq!(events, ["label TK1 NoSignal"], "row h");
    assert_eq!(brief(&pc.night("2026-12-18T17:00:00Z")), [] as [&str; 0]);
}

#[test]
fn t57_d_an_earlier_run_wrote_the_label() {
    let (pc, _, _) = Pc::tl("t57d", "agent", "P");
    let facts = pc.facts(NOW);
    let first = pc.night_with(&facts, &all_read(&facts), &Evidence::default());
    assert_eq!(label_of(&first, TK1), Some(PassedFirst));
    let again = pc.night_with(&facts, &all_read(&facts), &Evidence::default());
    assert_eq!(brief(&again), [] as [&str; 0]);
}

#[test]
fn t57_g_a_task_that_ends_after_the_reading() {
    let (pc, _, _) = Pc::tl("t57g", "agent", "P");
    let ch2 = pc.chat(PA);
    let facts = pc.facts(NOW);
    let late = "2026-12-17T22:01:00Z";
    pc.task(&ch2, TK2, late, late, "agent", "P");
    let first = pc.night_with(&facts, &all_read(&facts), &Evidence::default());
    assert_eq!(about(&first, TK2), [] as [&str; 0]);
    let next = pc.night("2026-12-18T17:00:00Z");
    assert_eq!(about(&next, TK2), ["seen PA TK2 2026-12-18"]);
}

#[test]
fn t70_the_moment_the_facts_were_read() {
    let run = |read_at: &str, now: &str| {
        let mut tl = Tl::new();
        tl.facts.read_at = time(read_at);
        let clock = Zone::new(now);
        brief(&finalize(
            &tl.state,
            &tl.facts,
            &tl.evidence,
            &tl.heard,
            &*clock,
        ))
    };
    let both = ["day PA 2026-12-17", "label TK1 PassedFirst"].map(str::to_owned);
    for (read_at, now, want) in [
        (BEFORE_WC, NOW, false),
        (BEFORE_WC, "2027-02-01T00:00:00Z", false),
        (NOW, "2026-12-16T06:00:00Z", true),
    ] {
        let events = run(read_at, now);
        for event in &both {
            assert_eq!(events.contains(event), want, "{read_at}, {now}: {event}");
        }
    }
}

#[test]
fn t70_nothing_is_read_twice() {
    let (pc, ch1, _) = Pc::tl("t70", "agent", "P");
    let mut facts = pc.facts(BEFORE_WC);
    let as_read = facts.clone();
    assert_eq!(facts.read_at, time(BEFORE_WC));
    pc.damage(&ch1, "tasks.jsonl");
    pc.damage(&ch1, "messages.jsonl");
    pc.clock.set(NOW);
    facts.look_again(&pc.reopened());
    assert_eq!(facts, as_read, "it looks only for the chats");
    pc.delete(&ch1, NOW);
    facts.look_again(&pc.store);
    assert_eq!(facts.read_at, as_read.read_at);
    let gone = |facts: &Facts| facts.chats.iter().filter(|chat| chat.deleted).count();
    assert_eq!((gone(&as_read), gone(&facts)), (0, 1));
    facts.read_at += Duration::from_secs(1);
    let events = first_night(&facts);
    assert_eq!(label_event(&events, TK1), Some((NoSignal, 0, false, None)));
}

#[test]
fn t72_a_look_that_was_not_made_or_came_too_early() {
    let rows: [(&str, Break, Option<Label>); 9] = [
        ("a", bring_back, None),
        (
            "b",
            |tl| {
                bring_back(tl);
                tl.evidence = looked(TK1, BEFORE_WC);
            },
            None,
        ),
        (
            "c",
            |tl| {
                bring_back(tl);
                tl.evidence = looked(TK1, WC);
            },
            Some(PassedFirst),
        ),
        (
            "d",
            |tl| {
                bring_back(tl);
                tl.evidence = looked(TK2, NOW);
            },
            None,
        ),
        (
            "e, no commit",
            |tl| {
                bring_back(tl);
                tl.tk1().commit = false;
            },
            Some(PassedFirst),
        ),
        ("e, never brought back", |_| {}, Some(PassedFirst)),
        (
            "e, held",
            |tl| {
                let at = time("2026-12-14T09:10:00Z");
                tl.tk1().reviews = vec![Review { at, kept: false }];
            },
            Some(PassedFirst),
        ),
        (
            "f",
            |tl| {
                bring_back(tl);
                records_for(tl.tk1(), Abandoned);
            },
            None,
        ),
        (
            "g",
            |tl| {
                records_for(tl.tk1(), Discarded);
                tl.tk1().commit = false;
            },
            Some(Discarded),
        ),
    ];
    for (row, change, want) in rows {
        let mut tl = Tl::new();
        let other = task(TK2, ENDED);
        tl.facts.chats[1].tasks.as_mut().expect("tasks").push(other);
        change(&mut tl);
        let events = tl.night();
        assert_eq!(label_of(&events, TK1), want, "row {row}");
        assert_eq!(label_of(&events, TK2), Some(PassedFirst), "row {row}: TK2");
        assert_eq!(only_kind(&events, "seen").len(), 5, "row {row}");
        assert_eq!(only_kind(&events, "day").len(), 4, "row {row}");
    }
    let mut tl = Tl::new();
    bring_back(&mut tl);
    for at in ["2026-12-31T22:00:00Z", "2027-06-01T22:00:00Z"] {
        assert_eq!(tl.label_at(at), None, "row a at {at}");
    }
}
