//! Eight weeks of tasks with a real night on each day, and then every chat is deleted (T-D8-25).

use std::collections::BTreeMap;

use svapna_dream::reading::Read;
use svapna_dream::scores::Labelling;
use svapna_dream::{CorrectedBy, Decisions, Evidence, Op};
use svapna_memory::{Action, Timestamp};
use svapna_store::ChatId;

use crate::calls::{THERE, TWENTY};
use crate::lab::*;
use crate::led::{PNPM, at, night, read, task_id, utc};
use crate::night::{lines_of, made_by_svapna, retimed};
use crate::nodes::PA;
use crate::pc::{calls, work};
use crate::rec::{Pc, after_record, all_read};
use crate::rig::{Place, decisions_on};
use crate::user::edit;

const DREAMS: [usize; 7] = [10, 11, 12, 14, 20, 30, 40];

/// The memory that the dream of this day promotes.
fn promoted_on(day: usize) -> String {
    if day == 30 {
        PNPM.to_owned()
    } else {
        format!("pb{day:06}")
    }
}

/// One night at 22:40: real labels, real scores, and these operations.
fn a_night(place: &mut Place, pc: &Pc, corrected: &[String], day: usize) {
    let now = utc(night(day));
    place.home.fc.set(&now);
    let is_dream = |day: usize| DREAMS.contains(&day);
    place.next(|mem| {
        let mut ops: Vec<Op> = Vec::new();
        if is_dream(day) {
            ops.push(promote(&format!("PA/{}", promoted_on(day))));
        }
        if is_dream(day + 1) {
            let id = promoted_on(day + 1);
            ops.push(bench(
                &format!("PA/{id}"),
                convention(&format!("Rule {id}")),
            ));
        }
        mem.night(ops)
    });
    pc.clock.set(&now);
    let state = place.w().read().expect("the state").ledger.clone();
    let store = pc.reopened();
    let chats = svapna_dream::Facts::read(&store, &state, &*pc.clock).expect("the facts");
    let tasks = (0..280).map(task_id);
    let evidence = Evidence {
        looked: tasks
            .map(|task| (task, time(&now)))
            .collect::<BTreeMap<_, _>>(),
        undone: corrected
            .iter()
            .map(|task| (task.clone(), CorrectedBy::Undone))
            .collect(),
    };
    let today = local_day(day);
    let labelling = Labelling {
        state: &state,
        chats: &chats,
        evidence: &evidence,
        heard: &all_read(&chats),
        read: &Read::default(),
        events: &[],
        today: &today,
        model: "gemini-helium",
    };
    let (events, facts) = place
        .w()
        .label_night(&store, labelling)
        .expect("the labels");
    let decisions = Decisions {
        at: Timestamp::parse(&now).expect("a time"),
        day: today,
        events,
        facts: Some(facts),
        ..decisions_on(&place.night, place.base)
    };
    let end = place.run().commit_night(decisions, &place.program);
    end.unwrap_or_else(|e| panic!("day {day}: {e}"));
}

fn local_day(day: usize) -> svapna_memory::Date {
    let (month, before) = match day {
        ..=31 => ("2026-12", 0),
        32..=62 => ("2027-01", 31),
        63..=90 => ("2027-02", 62),
        _ => ("2027-03", 90),
    };
    crate::lab::day(&format!("{month}-{:02}", day - before))
}

/// The five tasks of a day in a chat of their own, on the memory as it is; those the user takes back are kept.
fn five_tasks(place: &Place, pc: &Pc, day: usize, corrected: &mut Vec<String>) -> ChatId {
    let twenty: Vec<char> = TWENTY.chars().filter(|c| *c != ' ').collect();
    let chat = pc.chat(PA);
    for hour in 0..5 {
        let id = task_id((day - 1) * 5 + hour);
        let after = (day * 5 + hour).checked_sub(155).filter(|n| *n < 20);
        let letter = after.map_or(if hour == 4 { 'R' } else { 'P' }, |n| twenty[n]);
        let (from, to) = (9 + hour, format!("{}:30", 9 + hour));
        let (from, to) = (utc(at(day, &format!("{from}:00"))), utc(at(day, &to)));
        let runs = if letter == 'R' { "F P" } else { "P" };
        let mut own = work(&id, "agent", runs)
            .at(&from, &to)
            .on("ok", place.home.lab.live());
        if after.is_some_and(|n| THERE.contains(&(n + 1))) {
            own.start["memory"]["shown"] = serde_json::json!({ "project": [PNPM] });
        }
        own.write(pc, &chat);
        if after.is_some() {
            calls(pc, &from, 12, "wake", &id);
        }
        pc.record(&chat, after_record("B", &[&id], &to));
        if letter == 'C' {
            corrected.push(id);
        }
    }
    chat
}

const SUMS: &str = "\
in all
  passed the first time: 3 full, 4 cut short (another dream 3, the user 1), 0 not full
  not corrected: 3 full, 4 cut short (another dream 3, the user 1), 0 not full
  a drop of 25 points: after a dream 1 of 3, after a day without a promotion 0 of 5
";

#[test]
fn t25_eight_weeks_of_real_nights() {
    let mut place = made_by_svapna("eight-weeks", Mem::d().night([]));
    let pc = Pc::new("eight-weeks-chats");
    let (mut chats, mut corrected) = (Vec::new(), Vec::new());
    for day in 1..=56 {
        if day == 44 {
            place
                .hand()
                .does(Action::Edit, |t| edit(t, "PA/nodes/pc000007"));
            retimed(&mut place, at(day, "08:30"));
        }
        chats.push(five_tasks(&place, &pc, day, &mut corrected));
        a_night(&mut place, &pc, &corrected, day);
    }
    let mut day = 56;
    while lines_of(&place.home, "taskMemory").len() < 280 {
        day += 1;
        assert!(day < 90, "{} labels", lines_of(&place.home, "label").len());
        a_night(&mut place, &pc, &corrected, day);
    }
    let first = read(&place.home).report();
    let ledger = place.home.text("ledger.jsonl");
    let model = crate::model::numbers(&ledger);
    let start = i64::try_from(at(1, "00:00") / 86_400).expect("a day");
    let days = model.quiet_days.iter().map(|day| day.day - start);
    assert_eq!(days.collect::<Vec<_>>(), [6, 26, 36, 46, 50]);
    assert_eq!(first, model.text(), "MODEL on the same ledger");
    assert!(first.ends_with(SUMS), "{first}");
    let there = "its memories: in 9 of 9 tasks that went wrong, in 2 of 11 others";
    assert_eq!(first.matches(there).count(), 1, "{first}");

    for chat in &chats {
        pc.delete(chat, &utc(at(day + 1, "10:00")));
    }
    assert_eq!(read(&place.home).report(), first, "every chat is deleted");
    for chat in &chats {
        pc.purge(chat);
    }
    a_night(&mut place, &pc, &corrected, day + 32);
    assert_eq!(
        read(&place.home).report(),
        first,
        "their records are gone too"
    );
}
