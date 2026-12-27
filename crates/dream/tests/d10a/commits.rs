//! What an undo's commit says, and what only an undo or a restore may write (UD4).

use std::sync::Arc;

use svapna_dream::{Night, Trigger};
use svapna_memory::{
    Action, Actor, CommitId, DeleteReason, MemoryError, NodeFile, Trailers, WriteInputs,
};

use crate::build::Files;
use crate::cast::*;
use crate::rig::{Pc, Tonight, base_seed, night_time};
use crate::user::{Hand, diff, restore};

const RUN: &str = "01a2ae2e-4e40-7000-8000-000000000000";

#[test]
fn t31_only_an_undos_own_message_is_one() {
    let head = "svapna memory: undo\n\nSvapna-Actor: user\nSvapna-Action: undo\n";
    let good = format!("{head}Svapna-Undo-Run: {RUN}\nSvapna-Node: fade0001\n");
    let read = Trailers::parse(good.as_bytes()).expect("an undo's message");
    assert_eq!(
        read.undo_run.as_ref().map(ToString::to_string).as_deref(),
        Some(RUN)
    );
    assert_eq!((read.actor, read.action), (Actor::User, Action::Undo));
    assert_eq!(read.message(), good);
    let line = format!("Svapna-Undo-Run: {RUN}\n");
    let rows = [
        ("another action", good.replace(": undo", ": edit")),
        ("no trailer", good.replace(&line, "")),
        ("two of them", good.replace(&line, &line.repeat(2))),
        (
            "a wrong run",
            good.replace(RUN, "20261225T171000Z-0a1b2c3d"),
        ),
        ("by a dream", good.replace("Actor: user", "Actor: dream")),
        ("by svapna", good.replace("Actor: user", "Actor: svapna")),
        ("a dream's trailer", good.replace("Undo-Run", "Dream-Run")),
        (
            "not in its place",
            format!("{head}Svapna-Node: fade0001\n{line}"),
        ),
    ];
    for (row, message) in rows {
        assert_ne!(message, good, "{row}");
        assert_eq!(Trailers::parse(message.as_bytes()), None, "{row}");
    }
}

/// Writes these files as this action of the user's.
fn write(pc: &Pc, new: &Files, action: Action) -> Result<CommitId, MemoryError> {
    let hand = Hand::of(pc.w(), Arc::default());
    let edits = diff(&pc.files(), new);
    if action != Action::Undo {
        return hand.try_on(hand.at(), &edits, action);
    }
    let run = svapna_store::RunId::parse(RUN).expect("a run");
    let inputs = WriteInputs::default();
    pc.w().mem.write_undo(&edits, hand.at(), &inputs, &run)
}

#[test]
fn t52_only_an_undo_brings_a_file_back_to_the_bench() {
    let pc = Pc::new("t52");
    pc.night(3, Tonight::bench_wait);
    let old = pc.files().node(&bench(WAIT));
    pc.reject("PA/cmmt0001");
    let files = pc.files();
    let to_bench = files.with(|t| {
        t.gone(&stone(WAIT));
        t.add(&bench(WAIT), old.clone());
    });
    let to_live = files.with(|t| {
        t.gone(&stone(WAIT));
        t.add(&live(WAIT), old.clone());
        t.join("PA/root", crate::build::opens([WAIT]));
    });
    let refused = |row: &str, got: Result<CommitId, String>| {
        let detail = got.expect_err(row);
        assert!(detail.contains("tombstoneChanged"), "{row}: {detail}");
        assert!(pc.files() == files, "{row}");
    };
    for action in [Action::Restore, Action::Edit, Action::Create] {
        let got = write(&pc, &to_bench, action).map_err(|e| format!("{e:?}"));
        refused(&format!("b, {action:?}"), got);
    }
    for (row, new) in [("c, bench", &to_bench), ("c, live", &to_live)] {
        let run = pc.w().begin(Trigger::Schedule).expect("begin");
        let edits = diff(&files, new);
        let night = Night {
            memory: Some(crate::home::edits(edits)),
            ..Night::default()
        };
        let got = run.commit(pc.w().at(), |_| Ok(night));
        refused(row, got.map(|_| pc.w().at()).map_err(|e| format!("{e:?}")));
    }
    let inputs = WriteInputs::default();
    let hand = Hand::of(pc.w(), Arc::default());
    let edits = diff(&files, &to_bench);
    let mem = &pc.w().mem;
    let got = mem.write(&edits, hand.at(), &inputs, Actor::User, Action::Undo);
    assert!(
        matches!(got, Err(MemoryError::InvalidChange { .. })),
        "{got:?}"
    );

    write(&pc, &to_bench, Action::Undo).expect("a");
    assert!(pc.has(&bench(WAIT)));

    let pc = Pc::new("t52d");
    pc.night(3, Tonight::full);
    let new = pc.files().node(&live(NEW));
    let wait = pc.files().node(&bench(WAIT));
    pc.reject("PA/cmmt0001");
    pc.reject("PA/pnpm0001");
    let back = |t: &mut Files, node: &str, file: &NodeFile| {
        t.gone(&stone(node));
        t.add(&live(node), file.clone());
        t.join("PA/root", crate::build::opens([node]));
    };
    let with = pc.files().with(|t| back(t, WAIT, &wait));
    write(&pc, &with, Action::Restore).expect("d");
    let with = pc.files().with(|t| back(t, NEW, &new));
    write(&pc, &with, Action::Undo).expect("e");
    assert_eq!(pc.files().node(&live(NEW)).protected, new.protected, "e");
}

/// What an undo brings back is the dream's own text still, and can fade; what the user restores can't (UD4).
#[test]
fn t31_what_comes_back_is_no_text_of_the_users() {
    for is_undo in [true, false] {
        let files = base();
        let pc = Pc::of("t31p", &files, base_seed());
        let old = files.node(&live(FADE));
        pc.night(3, |t| t.delete("PA/fade0001", DeleteReason::Faded));
        assert!(!pc.has(&live(FADE)));
        if is_undo {
            pc.undo().expect("the undo");
        } else {
            pc.acts(Action::Restore, |t| restore(t, "PA", FADE, old.clone()));
        }
        let now = pc.files().node(&live(FADE));
        assert_eq!(now.protected, !is_undo);
        assert!(!is_undo || now.updated == old.updated);
        let (_, end, _) = pc.try_night(night_time(5), |t| {
            t.delete("PA/fade0001", DeleteReason::Faded);
        });
        end.expect("a night");
        assert_eq!(pc.has(&live(FADE)), !is_undo);
    }
}
