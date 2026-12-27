//! Rows of older cases that needed D10a: what the next night reads in an undo, a chat's cleaning and a restore (T-D7-29 d and e, T-D7-30 d, T-D8-09 e to g).

use serde_json::{Value, json};
use svapna_memory::{Action, CommitId, DeleteReason, Record, TreeView as _};

use crate::build::{Files, full, opens as links};
use crate::cast::*;
use crate::home::{CH1, CH2};
use crate::nodes::{PA, id};
use crate::rig::{Pc, Tonight};
use crate::user::restore;

fn opens(files: &Files, at: &str) -> Vec<String> {
    let links = files.node(at).links.into_iter();
    links.map(|link| link.to.to_string()).collect()
}

/// The keys and events that `act` adds to the ledger.
fn added(pc: &Pc, act: impl FnOnce(&Pc)) -> Vec<(String, Value)> {
    let read = |pc: &Pc| -> Vec<Value> {
        let text = pc.home.text("ledger.jsonl");
        let lines = text.lines().map(serde_json::from_str);
        lines.collect::<Result<_, _>>().expect("lines")
    };
    let before = read(pc);
    act(pc);
    let new = read(pc).into_iter().filter(|line| !before.contains(line));
    let of = |line: Value| {
        let key = line["key"].as_str().expect("a key").to_owned();
        (key, line["event"].clone())
    };
    new.map(of).collect()
}

/// NIGHT(4) has these lines about the user's commits, and none that says the user placed, wrote or restored a memory; NIGHT(5) says so of a real move.
#[track_caller]
fn reads(row: &str, pc: &Pc, wanted: &[CommitId]) {
    let new = added(pc, |pc| {
        pc.night(4, |_| {});
    });
    let own = new
        .iter()
        .filter(|(key, _)| key.starts_with("userChanged:"));
    let own: Vec<_> = own
        .map(|(key, event)| (key.clone(), event["scopes"].clone()))
        .collect();
    let want = wanted
        .iter()
        .map(|commit| (format!("userChanged:{commit}"), json!([PA])));
    assert_eq!(own, want.collect::<Vec<_>>(), "{row}");
    for (key, _) in &new {
        let is_users = ["placedByUser:", "cleared:", "codeChanged:"];
        let is_users = is_users.iter().any(|start| key.starts_with(start));
        assert!(!is_users && !key.contains(":restore:"), "{row}: {key}");
    }
    pc.set("2026-12-27T06:30:00Z");
    let moved = pc.acts(Action::Relink, |t| {
        t.unlink(TESTS);
        t.join("PA/root", links([TESTS]));
    });
    let next = added(pc, |pc| {
        pc.night(5, |_| {});
    });
    let placed = format!("placedByUser:{TESTS}:{moved}");
    assert!(
        next.iter().any(|(key, _)| *key == placed),
        "{row}: {next:?}"
    );
}

#[test]
fn t_d8_09_e_t_d7_29_d_the_night_after_an_undo() {
    let pc = Pc::new("older-undo");
    let run = pc.night(3, Tonight::full);
    assert!(!pc.has(&live(FADE)));
    pc.set("2026-12-26T06:30:00Z");
    let mut made = None;
    let new = added(&pc, |pc| made = Some(pc.undo().expect("the undo")));
    let set = format!("scoreSet:{FADE}:undo:{run}");
    assert!(new.iter().any(|(key, _)| *key == set), "{new:?}");
    assert_eq!(
        opens(&pc.files(), &live(FADE)),
        [KID],
        "it has its child again"
    );
    reads("e", &pc, &[made.expect("a commit")]);
    assert_eq!(pc.state().ledger.nodes[&id(FADE)].score, Some(50_000));
}

#[test]
fn t_d8_09_f_t_d7_29_e_the_night_after_a_cleaning_that_deletes_a_parent() {
    let pc = Pc::new("older-tick");
    pc.night(3, Tonight::bench_wait);
    pc.set("2026-12-26T06:30:00Z");
    pc.delete_chat(CH2, &[FADE], &[]).expect("the delete");
    pc.clean();
    assert!(!pc.has(&live(FADE)) && pc.has(&live(KID)));
    let files = pc.files();
    let parents = [live(IDX), "PA/root".to_owned()];
    let has_one = parents
        .iter()
        .any(|at| opens(&files, at).contains(&KID.to_owned()));
    assert!(has_one, "the child has another place");
    reads("f", &pc, &[pc.w().at()]);
}

#[test]
fn t_d8_09_g_the_night_after_a_cleaning_that_only_takes_evidence() {
    let pc = Pc::new("older-less");
    pc.night(3, Tonight::bench_wait);
    pc.set("2026-12-26T06:30:00Z");
    let (head, before) = (pc.w().at(), pc.files());
    pc.delete_chat(CH1, &[], &[]).expect("the delete");
    pc.clean();
    assert_ne!(pc.w().at(), head, "NEW has less to rest on");
    let after = pc.files();
    assert_eq!(after.node(&bench(NEW)).evidence.len(), 1);
    assert_eq!(before.0.len(), after.0.len());
    reads("g", &pc, &[]);
}

/// Neither was ever live, so nothing is known of a score.
#[test]
fn t_d7_30_d_restored_after_an_undo_or_a_drop() {
    const NODE: &str = "tabs0001";
    let said = [typed(CH1, 3, "MARK-R1 tabs in here")];
    for (row, reason) in [
        ("undone", DeleteReason::Undone),
        ("dropped", DeleteReason::Dropped),
    ] {
        let pc = Pc::new(&format!("older-{row}"));
        pc.night(2, |t| {
            let claim = Claim::new(NODE, "convention", "tabs in here", &said);
            let file = convention("Tabs in here", &said);
            t.bench(&format!("PA/{NODE}"), file, &said, &claim.benched(false));
        });
        let old = pc.files().node(&bench(NODE));
        pc.set("2026-12-25T06:30:00Z");
        if reason == DeleteReason::Undone {
            pc.undo().expect("the undo");
        } else {
            pc.night(3, |t| {
                t.delete(&format!("PA/{NODE}"), DeleteReason::Dropped);
            });
        }
        let buried = pc
            .files()
            .view()
            .record(&full(&stone(NODE)))
            .expect("a file");
        let Some(Record::Tombstone(buried)) = buried else {
            panic!("{row}: {buried:?}");
        };
        assert_eq!(buried.reason, [reason], "{row}");
        pc.set("2026-12-27T06:30:00Z");
        pc.acts(Action::Restore, |t| {
            restore(t, "PA", NODE, old);
            t.unlink(NODE);
            t.join(&live(IDX), links([NODE]));
        });
        let score = |pc: &Pc| pc.state().ledger.nodes[&id(NODE)].score;
        for (n, want) in [(5, Some(50_000)), (6, None), (7, Some(49_500))] {
            pc.night(n, |_| {});
            assert!(
                want.is_none() || score(&pc) == want,
                "{row}, NIGHT({n}): {:?}",
                score(&pc)
            );
        }
        assert!(pc.files().node(&live(NODE)).protected, "{row}");
    }
}
