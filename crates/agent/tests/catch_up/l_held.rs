//! What held work leads to without a press: T-CU-71.

use std::sync::Arc;

use serde_json::json;
use svapna_agent::ProjectConfigBook;
use svapna_agent::gate::ReviewServices;
use svapna_agent::shell::Shell;
use svapna_agent::workspace::BringTrigger;
use svapna_agent::workspace::review::{self, Clicked, NewCard, ReviewBook};
use svapna_protocol::{ChatMode, ReviewAnswer, ReviewLevel};

use crate::c::*;

fn services(w: &W) -> ReviewServices {
    ReviewServices {
        env: w.lab.env.clone(),
        project_configs: Arc::new(ProjectConfigBook::new(w.lab.home.clone())),
        engine: svapna_policy::Engine::new(),
        shell: Arc::new(Shell::detect()),
        profile: w.lab.base().join("profile"),
    }
}

/// What held work leads to; asking stores and writes nothing.
fn asks(w: &W) -> Clicked {
    let before = (w.state(), w.work_snap());
    let next = review::held_again(&services(w), &w.lab.store, &w.chat, ChatMode::Ask);
    assert_eq!((w.state(), w.work_snap()), before, "asking changes nothing");
    next.expect("held work")
}

fn goes(w: &W, ids: &[&str], consented: &[&str], what: &str) {
    let want = Clicked::Answered {
        task_ids: s(ids),
        consented_risky_paths: s(consented),
    };
    assert_eq!(asks(w), want, "{what}");
}

fn edits(w: &W, id: &str, closed_as: &str, path: &str) {
    w.next(id, closed_as, |c| {
        put(c, path, format!("by {id}\n"));
    });
}

fn store_card(w: &W, card: &NewCard) {
    let mut record = svapna_agent::records::record_body(&card.event, card.stored_only());
    record.remove("seq");
    let stored = w.lab.store.append_message(&w.chat, &record);
    stored.expect("the card");
}

/// The card a press gives, stored.
fn card(w: &W) -> NewCard {
    match review::clicked(&services(w), &w.lab.store, &w.chat, ChatMode::Ask).expect("a press") {
        Clicked::Card(card) => {
            store_card(w, &card);
            *card
        }
        other => panic!("expected a card, got {other:?}"),
    }
}

fn answer(w: &W, answer: ReviewAnswer) {
    let book = ReviewBook::read(&w.lab.store, &w.chat).expect("the book");
    let card = book.pending().expect("a pending card");
    let record = review::answered(&w.lab.store, card, answer);
    let stored = w.lab.store.append_task(&w.chat, &record);
    stored.expect("the answer");
}

/// T-CU-71 a, g: done work goes in, all of it, with no consent to a risky path.
#[test]
fn t71_a_g_done_work() {
    let w = world("cu71a");
    assert_eq!(asks(&w), Clicked::Nothing, "nothing waits");
    edits(&w, T1, "done", "src/a.txt");
    goes(&w, &[T1], &[], "one");
    edits(&w, T2, "done", "src/b.txt");
    goes(&w, &[T1, T2], &[], "two");
    is_brought(&w.press(&[]));
    assert_eq!(asks(&w), Clicked::Nothing, "all in");
}

/// T-CU-71 b: a task closed with Close task keeps everything waiting.
#[test]
fn t71_b_closed_with_close_task() {
    for (row, all) in [
        ("alone", &[(T1, "closed")][..]),
        ("before", &[(T1, "closed"), (T2, "done")]),
        ("after", &[(T1, "done"), (T2, "closed")]),
    ] {
        let w = world(&format!("cu71b{row}"));
        for (id, closed_as) in all {
            edits(&w, id, closed_as, &format!("{id}.txt"));
        }
        assert_eq!(asks(&w), Clicked::Nothing, "{row}");
    }
}

const RISKY: &str = ".husky/pre-commit";

/// T-CU-71 c, d: only a Bring back on its card counts as the press.
#[test]
fn t71_c_d_the_cards_answer() {
    for (row, said) in [
        ("brought", Some(ReviewAnswer::BringBack)),
        ("kept", Some(ReviewAnswer::Keep)),
        ("open", None),
    ] {
        let w = world(&format!("cu71c{row}"));
        edits(&w, T1, "closed", RISKY);
        card(&w);
        if let Some(said) = said {
            answer(&w, said);
        }
        if said != Some(ReviewAnswer::BringBack) {
            assert_eq!(asks(&w), Clicked::Nothing, "{row}");
            continue;
        }
        goes(&w, &[T1], &[RISKY], row);
        edits(&w, T2, "closed", "src/a.txt");
        assert_eq!(asks(&w), Clicked::Nothing, "a later one has no answer");
    }
}

/// T-CU-71 e: a risky path of a done task gives a card, and the one that waits is not stored twice.
#[test]
fn t71_e_a_risky_path() {
    let w = world("cu71e");
    edits(&w, T1, "done", RISKY);
    let Clicked::Card(new) = asks(&w) else {
        panic!("a card")
    };
    assert_eq!(new.task_ids, [T1]);
    let level = json!(new.event)["level"].clone();
    assert_ne!(level, json!(ReviewLevel::Auto));
    store_card(&w, &new);
    let pending = Clicked::Pending {
        task_ids: s(&[T1]),
        card_id: new.card_id.clone(),
    };
    assert_eq!(asks(&w), pending);
    answer(&w, ReviewAnswer::BringBack);
    goes(&w, &[T1], &[RISKY], "answered");
}

/// T-CU-71 f: what goes in without a press never carries a consent, also for a path that turns risky right after.
#[test]
fn t71_f_risky_right_after() {
    let w = world("cu71f");
    edits(&w, T1, "done", "tools/run.sh");
    let Clicked::Answered {
        task_ids,
        consented_risky_paths,
    } = asks(&w)
    else {
        panic!("it goes")
    };
    w.user(&["config", "core.hooksPath", "tools"]);
    let h = held(w.bring(BringTrigger::Answered {
        task_ids: &task_ids,
        consented_risky_paths: &consented_risky_paths,
    }));
    assert_eq!(
        (h.reason, h.paths),
        (R::RiskyPath, s(&["tools/run.sh"]))
    );
    assert!(!w.co("tools").exists());
}
