//! What a whole night leaves for the pages and for an undo: a yes on the due night, a pair that is rejected or undone, and what became of four debates (T-D10a-18, 51 and 57 of d10a-note-and-undo-tests.md).

use std::collections::BTreeSet;

use serde_json::json;
use svapna_dream::DreamError;
use svapna_dream::view::{Judged, Refused as No};
use svapna_memory::{RedactionValues, RefResults, WriteInputs};
use svapna_protocol::{
    DreamLearning, DreamLearningNow as Now, DreamOutcome as Outcome, DreamRunParams,
    DreamUndoLists, DreamUndoParams, DreamUndoWhy,
};

use crate::cast::{but, memory};
use crate::eve::*;
use crate::note_and_undo::{DUE, asks, look, rejects};
use crate::pairs::live_in;
use crate::say::*;

const COPIES: [(&str, &str); 2] = [("PA", "k3m9q2xa"), ("PB", "p8d2r7wc")];

/// T-D10a-18 c: the yes comes while the due night runs, before its commit.
#[tokio::test(start_paused = true)]
async fn t18_c_a_yes_while_the_night_runs() {
    let (mut eve, id) = asks("d10n18c").await;
    eve.quiet(1, DUE - 1).await;
    let tonight = eve.ask(&at(DUE, "22:05"), DUE, &[]).await;
    eve.accept_at(&id, &at(DUE, "22:06"));
    eve.end(tonight);
    if eve.place("PA", "SHIP") == "bench" {
        eve.quiet(DUE + 1, DUE + 1).await;
    }
    assert_eq!(eve.place("PA", "SHIP"), "root", "by this run or the next");
    let files = eve.files();
    eve.quiet(DUE + 2, DUE + 4).await;
    assert!(eve.files() == files, "once is enough");
    assert_eq!(eve.keys("accepted:"), [format!("accepted:{id}")]);
    assert_eq!(eve.keys("scoreSet:"), [format!("scoreSet:{id}:first")]);
}

/// T-D10a-18 f: no dream runs for more than two months after the yes.
#[tokio::test(start_paused = true)]
async fn t18_f_a_yes_and_no_dream_for_long() {
    let (mut eve, id) = asks("d10n18f").await;
    eve.accept_at(&id, &at(1, "12:00"));
    eve.quiet(67, 67).await;
    assert_eq!(eve.place("PA", "SHIP"), "root");
    assert_eq!(eve.keys("accepted:"), [format!("accepted:{id}")]);
}

/// The copies in the two projects, byte for byte.
fn copies(eve: &Eve) -> Vec<Vec<u8>> {
    let files = eve.files();
    let own = COPIES.map(|(scope, id)| crate::build::full(&format!("{scope}/nodes/{id}")));
    own.iter().map(|path| files.0[path].clone()).collect()
}

/// T-D10a-51 b: the pair's memory is still on the bench when the user rejects it.
#[tokio::test(start_paused = true)]
async fn t51_b_a_pair_rejected_on_the_bench() {
    let mut eve = Eve::with("d10n51b", live_in(&["PA", "PB"]));
    assert_eq!(eve.night(0, &[]).await.asked(), "XO");
    assert_eq!(eve.place("user", "SHORT"), "bench");
    let (own, before) = (eve.path("user", "SHORT"), copies(&eve));
    eve.rig.at(&at(1, "10:00"));
    let made_from = |id: &str| match rejects(eve.world(), id) {
        Ok(Judged::Memory { made_from, .. }) => {
            let ids = made_from.into_iter().map(|one| one.id);
            ids.collect::<BTreeSet<String>>()
        }
        other => panic!("{id}: {other:?}"),
    };
    let both: BTreeSet<String> = COPIES.map(|(_, id)| id.to_owned()).into();
    assert_eq!(made_from(eve.id("user", "SHORT").as_str()), both);
    assert!(made_from(COPIES[0].1).is_empty(), "made from no pair");
    eve.user(svapna_memory::Action::Delete, |files| {
        let why = svapna_memory::DeleteReason::UserRejected;
        take_out(files, &own, why, &stamp(1, "10:00"));
    });
    eve.quiet(1, 5).await;
    assert_eq!(eve.place("user", "SHORT"), "gone userRejected");
    for (scope, _) in COPIES {
        assert_eq!(eve.place(scope, "SHORT"), "root", "{scope}");
    }
    assert_eq!(copies(&eve), before);
}

pub fn undo(eve: &Eve) -> DreamUndoLists {
    let world = eve.world();
    let store = eve.rig.pc.reopened();
    let (shown, undoing) = look(world, |view| {
        let undoing = view.undoing(&store, &BTreeSet::new())?;
        let shown = view.show_undo(&undoing);
        let params = DreamUndoParams {
            run: shown.run.clone(),
            base: shown.base.clone(),
        };
        view.may_undo(&params)?;
        view.is_as_shown(&undoing, &params)?;
        Ok::<_, No>((shown, undoing))
    })
    .expect("an undo");
    let items: Vec<_> = undoing.items.iter().map(|(_, item)| item.clone()).collect();
    let inputs = WriteInputs {
        values: RedactionValues::default(),
        refs: Some(RefResults::default()),
    };
    let done = world.with_commit(&items, || {
        let made = world
            .mem
            .write_undo(&undoing.changes, undoing.base, &inputs, &undoing.run);
        made.map_err(DreamError::from)
    });
    done.expect("the undo's commit");
    shown
}

/// T-D10a-51 c: the night that made it live is undone.
#[tokio::test(start_paused = true)]
async fn t51_c_the_night_of_a_pair_undone() {
    let mut eve = Eve::with("d10n51c", live_in(&["PA", "PB"]));
    eve.tell_scores();
    assert_eq!(eve.night(0, &[]).await.asked(), "XO");
    eve.quiet(1, DUE - 1).await;
    let own = eve.id("user", "SHORT").to_string();
    eve.rig.at(&at(DUE, "22:00"));
    eve.restart_on_time();
    eve.quiet(DUE, DUE).await;
    assert_eq!(eve.place("user", "SHORT"), "root");
    for (scope, _) in COPIES {
        assert_eq!(eve.place(scope, "SHORT"), "below", "{scope}");
    }
    let before = copies(&eve);
    eve.rig.at(&at(DUE + 1, "08:00"));
    let shown = undo(&eve);
    let goes: Vec<_> = shown.goes.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(goes, [own.as_str()], "{shown:?}");
    assert!(shown.back.is_empty(), "{shown:?}");
    let moved = shown.stays.iter();
    let moved = moved.filter(|one| one.why == DreamUndoWhy::Moved);
    let moved: BTreeSet<&str> = moved.map(|one| one.id.as_str()).collect();
    assert_eq!(moved, COPIES.map(|(_, id)| id).into(), "{shown:?}");
    assert_eq!(eve.place("user", "SHORT"), "gone undone");
    for (scope, _) in COPIES {
        assert_eq!(eve.place(scope, "SHORT"), "below", "{scope}");
    }
    assert_eq!(copies(&eve), before);
}

/// T-D10a-57: four claims debated in one night, and one that was debated on an earlier night.
#[tokio::test(start_paused = true)]
async fn t57_what_became_of_four_debates() {
    let mut eve = Eve::new("d10n57");
    eve.tell_scores();
    eve.two(0, &PNPM).await;
    eve.quiet(1, DUE - 1).await;
    eve.mind.says("SHORT", "not_yet");
    let broad = json!({ "reason_code": "too_broad" });
    eve.mind.judges("TABS", "reject", broad);
    let bare = json!({ "body": "Write log lines in English without asking." });
    eve.mind.texts.insert("LOGS", but(&memory(&LOGS), bare));
    let seen = [
        heard(&SHORT, "TK3 d4 typed; TK4 d4 typed @15:00"),
        heard(&TABS, "TK5 d4 typed; TK6 d4 typed @15:00"),
        heard(&LOGS, "TK7 d4 typed; TK8 d4 typed @15:00"),
        heard(&FOLDER, "TK9 d4 typed +rule"),
    ];
    let tonight = eve.ask(&at(DUE, "22:05"), DUE, &seen).await;
    let run = tonight.run.id().to_string();
    let done = eve.end(tonight);
    assert_eq!(done.of("V").len(), 4, "{}", done.asked());
    let new = eve.id("PA", "PNPM");
    assert_eq!(eve.place("PA", "PNPM"), "root");

    let params = DreamRunParams { run };
    let shown = look(eve.world(), |view| view.run(&params)).expect("the night");
    let of = |id: &str| -> &DreamLearning {
        let one = shown.learnings.iter().find(|one| one.id == id);
        one.unwrap_or_else(|| panic!("no {id}: {shown:?}"))
    };
    let rows = [
        ("SHORT", Outcome::NotYet, "not_shown_lasting", Now::Open),
        ("TABS", Outcome::Refused, "too_broad", Now::Refused),
        ("LOGS", Outcome::Refused, "failedCheck", Now::Refused),
        ("FOLDER", Outcome::NotYet, "none", Now::Open),
    ];
    for (name, outcome, reason, now) in rows {
        let one = of(eve.candidate("PA", name).id.as_str());
        let got = (one.outcome, one.reason.as_deref(), one.now);
        assert_eq!(got, (outcome, Some(reason), now), "{name}");
        assert_eq!(one.scope, crate::nodes::PA, "{name}");
        assert!(one.title.is_some() && !one.sources.is_empty(), "{one:?}");
    }
    assert_eq!(
        (of(new.as_str()).outcome, of(new.as_str()).now),
        (Outcome::Live, Now::Live)
    );
    assert_eq!(shown.learnings.len(), 5, "{shown:?}");
    for one in &shown.learnings {
        assert_eq!(
            (one.supporting.as_deref(), one.against.as_deref()),
            (
                Some("The user said so in plain words."),
                Some("It may hold for that day only.")
            ),
            "{one:?}"
        );
    }
}
