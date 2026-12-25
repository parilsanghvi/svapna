//! Words nobody read never become a reward (T-D2-16), a chat nobody can place (T-D2-73), and a folder with nothing but task records (T-D2-74).

use serde_json::json;
use svapna_dream::Label::{
    self, Abandoned, Corrected, Discarded, Failed, NoSignal, PassedAfterRetry, PassedFirst,
    ReviewedClean,
};
use svapna_dream::{ChatFacts, CorrectedBy, Evidence, Reading};

use crate::h::{log_lines, put};
use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::rec::*;

const REWARDS: [Label; 3] = [PassedFirst, PassedAfterRetry, ReviewedClean];
const OTHERS: [Label; 4] = [Corrected, Failed, Abandoned, Discarded];

/// TL whose records give this label, a correction being git's of an earlier night.
fn giving(wanted: Label) -> Tl {
    let mut tl = Tl::seen();
    records_for(tl.tk1(), wanted);
    if wanted == Corrected {
        let seen = tl.state.tasks.get_mut(TK1).expect("TK1");
        seen.corrections.insert(CorrectedBy::Undone);
    }
    tl
}

#[test]
fn t16_the_records_alone() {
    for wanted in REWARDS.into_iter().chain(OTHERS) {
        assert_eq!(giving(wanted).label(), Some(wanted));
    }
}

#[test]
fn t16_a_deleted_chat() {
    for unread in [false, true] {
        for wanted in REWARDS.into_iter().chain(OTHERS) {
            let mut tl = giving(wanted);
            tl.delete_ch1();
            if unread {
                tl.heard.watermarks.remove(&chat(CH1));
            }
            let (label, .., commands) = label_event(&tl.night(), TK1).expect("a label");
            let want = if REWARDS.contains(&wanted) {
                NoSignal
            } else {
                wanted
            };
            assert_eq!(
                (label, commands),
                (want, None),
                "{wanted:?}, unread: {unread}"
            );
        }
    }
}

#[test]
fn t16_f_another_chat_deleted() {
    let mut tl = Tl::new();
    tl.ch2(PA, &[(5, "2026-12-16T06:00:00Z")]);
    tl.read_to(CH2, 4);
    assert_eq!(tl.label(), None);
    tl.facts.chats[2].deleted = true;
    assert_eq!(tl.label(), Some(PassedFirst));
}

#[test]
fn t16_a_skipped_part() {
    type Skip = fn(&mut Tl);
    let rows: [(&str, Skip, bool); 7] = [
        (
            "g, a message of 15 Dec",
            |tl| {
                tl.said(30, "2026-12-15T07:00:00Z");
                tl.skip(CH1, 25, 35);
            },
            true,
        ),
        (
            "g, its first and last message",
            |tl| {
                tl.said(30, "2026-12-15T07:00:00Z");
                tl.skip(CH1, 30, 30);
            },
            true,
        ),
        (
            "the message beside the part",
            |tl| {
                tl.said(30, "2026-12-15T07:00:00Z");
                tl.skip(CH1, 21, 29);
                tl.skip(CH1, 31, 40);
                tl.skip(CH3, 30, 30);
            },
            false,
        ),
        (
            "i",
            |tl| {
                tl.said(30, WC);
                tl.skip(CH1, 25, 35);
            },
            false,
        ),
        (
            "j",
            |tl| {
                tl.said(14, "2026-12-14T08:30:00Z");
                tl.skip(CH1, 11, 15);
            },
            true,
        ),
        (
            "before the task",
            |tl| {
                tl.said(5, "2026-12-14T07:00:00Z");
                tl.skip(CH1, 1, 9);
            },
            false,
        ),
        (
            "in another chat of the project, inside the window",
            |tl| {
                tl.ch2(PA, &[(5, "2026-12-16T06:00:00Z")]);
                tl.skip(CH2, 1, 9);
            },
            true,
        ),
    ];
    for (row, skip, taken) in rows {
        for wanted in REWARDS.into_iter().chain(OTHERS) {
            let mut tl = giving(wanted);
            skip(&mut tl);
            let want = if taken && REWARDS.contains(&wanted) {
                NoSignal
            } else {
                wanted
            };
            assert_eq!(tl.label(), Some(want), "row {row}: {wanted:?}");
        }
    }
}

#[test]
fn t16_k_a_part_that_failed_but_is_not_skipped() {
    let mut tl = Tl::new();
    tl.said(30, "2026-12-15T07:00:00Z");
    tl.read_to(CH1, 24);
    assert_eq!(tl.label(), None);
}

/// How the reading of a chat fails.
type Spoil = fn(&mut ChatFacts);

/// D2 W4 and W5: a chat whose file was unreadable for three nights holds up no label, and its own tasks get no reward.
#[test]
fn t16_a_chat_that_is_given_up() {
    let unreadable = |tl: &mut Tl| tl.facts.chats[0].messages = Reading::Unreadable;
    for wanted in REWARDS.into_iter().chain(OTHERS) {
        let mut tl = giving(wanted);
        unreadable(&mut tl);
        assert_eq!(tl.label(), None, "{wanted:?}, not given up yet");
        tl.heard.given_up.insert(chat(CH1));
        let want = if REWARDS.contains(&wanted) {
            NoSignal
        } else {
            wanted
        };
        assert_eq!(tl.label(), Some(want), "{wanted:?}");
    }
    // Another chat of the project, by its messages and by its tasks.
    let rows: [(&str, Spoil); 2] = [
        ("messages", |chat| chat.messages = Reading::Unreadable),
        ("tasks", |chat| chat.tasks = None),
    ];
    for (row, spoil) in rows {
        let mut tl = Tl::new();
        tl.ch2(PA, &[(5, "2026-12-16T06:00:00Z")]);
        spoil(&mut tl.facts.chats[2]);
        assert_eq!(tl.label(), None, "{row}");
        tl.heard.given_up.insert(chat(CH3));
        assert_eq!(tl.label(), None, "{row}: another one was given up");
        tl.heard.given_up = [chat(CH2)].into();
        assert_eq!(tl.label(), Some(PassedFirst), "{row}");
    }
}

#[test]
fn t16_l_a_delete_that_was_cut_off() {
    let (pc, ch1, ch3) = Pc::tl("t16l", "agent", "P");
    let ch2 = pc.chat(PA);
    pc.shell(&ch1, TK1, Some(1), "a line");
    for id in [&ch1, &ch2] {
        pc.say(id, "2026-12-15T07:00:00Z");
        let record = json!({ "v": 1, "deletedAt": "2026-12-16T08:00:00.000Z", "projectId": PA });
        put(&pc.file(id, "deleted.json"), record.to_string());
        assert!(pc.file(id, "meta.json").exists());
    }
    let facts = pc.facts(NOW);
    let events = night_of(&facts, &read_past([&ch3]), &Evidence::default());
    assert_eq!(label_event(&events, TK1), Some((NoSignal, 0, false, None)));
}

#[test]
fn t73_a_chat_nobody_can_place() {
    type Spoil = fn(&std::path::Path);
    let rows: [(&str, Spoil); 4] = [
        ("damaged", |meta| put(meta, "{broken")),
        ("no project", |meta| edit(meta, "projectId", None)),
        ("not an id", |meta| {
            edit(meta, "projectId", Some(json!("not-an-id")));
        }),
        ("missing beside its messages", |meta| {
            std::fs::remove_file(meta).expect("meta.json");
        }),
    ];
    for (row, spoil) in rows {
        let (pc, _, _) = Pc::tl("t73", "agent", "P");
        let in_pb = pc.chat(PB);
        pc.task(&in_pb, TK2, STARTED, ENDED, "agent", "P");
        pc.fillers(PB, 100);
        let lost = pc.chat(PA);
        pc.task(&lost, &tk(1), STARTED, ENDED, "agent", "P");
        pc.say(&lost, "2026-12-15T07:00:00Z");
        spoil(&pc.file(&lost, "meta.json"));
        let (facts, lines) = log_lines(|| pc.facts(NOW));
        let told: Vec<&String> = lines.iter().filter(|l| l.contains(lost.as_str())).collect();
        assert_eq!(told.len(), 1, "{row}: {lines:?}");
        let placed = facts.chats.iter().filter(|chat| chat.project.is_some());
        let heard = read_past(placed.map(|chat| &chat.chat));
        let none = Evidence::default();
        for at in [NOW, BEFORE_WAITED] {
            let mut facts = facts.clone();
            facts.read_at = time(at);
            let events = night_of(&facts, &heard, &none);
            assert_eq!(
                only_kind(&events, "label"),
                [] as [&str; 0],
                "{row} at {at}"
            );
            assert_eq!(about(&events, &tk(1)), [] as [&str; 0], "{row} at {at}");
        }
        let events = pc.night_with(&pc.facts(WAITED), &heard, &none);
        for id in [TK1, TK2] {
            assert_eq!(label_of(&events, id), Some(PassedFirst), "{row}: {id}");
        }
        assert_eq!(about(&events, &tk(1)), [] as [&str; 0], "{row}");
    }
}

#[test]
fn t74_a_folder_with_nothing_but_task_records() {
    let (pc, _, _) = Pc::tl("t74", "agent", "P");
    let (bare, purged) = (pc.chat(PA), pc.chat(PB));
    pc.task(&bare, TK2, STARTED, ENDED, "agent", "P");
    pc.shell(&bare, TK2, Some(1), "a line");
    pc.task(&purged, &tk(9), STARTED, ENDED, "agent", "P");
    let first = pc.night(FIRST_NIGHT);
    assert_eq!(about(&first, TK2), ["seen PA TK2 2026-12-14"]);
    pc.task(&bare, &tk(1), STARTED, ENDED, "agent", "P");
    for name in ["meta.json", "messages.jsonl", "log.jsonl"] {
        std::fs::remove_file(pc.file(&bare, name)).expect(name);
    }
    pc.purge(&purged);
    let (events, lines) = log_lines(|| pc.night(NOW));
    assert_eq!(label_of(&events, TK1), Some(PassedFirst));
    let want = Some((NoSignal, 0, false, None));
    assert_eq!(label_event(&events, TK2), want);
    assert_eq!(about(&events, &tk(1)), [] as [&str; 0]);
    assert_eq!(only_kind(&events, "gone"), ["gone t9"]);
    let told = lines.iter().filter(|l| l.contains(bare.as_str())).count();
    assert_eq!(told, 1, "{lines:?}");
}
