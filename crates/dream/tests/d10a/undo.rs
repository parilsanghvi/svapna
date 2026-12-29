//! Undo last night (UD1 to UD5).

use std::slice;

use svapna_dream::note::NotDoneWhy;
use svapna_dream::view::Refused;
use svapna_dream::{BenchState, NightEnd, Trigger};
use svapna_memory::{
    Action, CommitId, DeleteReason, Kind, NodeFile, PathKind, Record, RedactionValues, Source,
    TreeView as _,
};
use svapna_protocol::{DreamAcceptParams, DreamRefusal, DreamUndone};
use svapna_store::RunId;

use crate::build::{Files, code_ref, full, opens as links};
use crate::cast::*;
use crate::h::far;
use crate::home::{CH1, CH2, CH3};
use crate::lab::by_user;
use crate::nodes::id;
use crate::rig::{Pc, Tonight, base_seed, night_time, on_the_bench};
use crate::user::{edit, restore, take_out};

/// A memory that rests on CH1 alone.
const LONE: &str = "bare0001";

/// Each list of a preview by its ids in order, what stays with its word.
#[track_caller]
fn lists(pc: &Pc) -> [Vec<String>; 3] {
    let shown = pc.preview().expect("a preview");
    let ids = |all: Vec<DreamUndone>| all.into_iter().map(|one| one.id).collect();
    let stays = shown.stays.into_iter().map(|one| {
        let why = serde_json::to_value(one.why).expect("json");
        format!("{} {}", one.id, why.as_str().expect("a word"))
    });
    let mut lists: [Vec<String>; 3] = [ids(shown.goes), ids(shown.back), stays.collect()];
    for list in &mut lists {
        list.sort();
    }
    lists
}

/// Why a tombstone is there.
#[track_caller]
fn reasons(pc: &Pc, node: &str) -> Vec<DeleteReason> {
    let files = pc.files();
    match files.view().record(&full(&stone(node))).expect("a file") {
        Some(Record::Tombstone(stone)) => stone.reason,
        other => panic!("{node}: {other:?}"),
    }
}

fn opens(files: &Files, at: &str) -> Vec<String> {
    let links = files.node(at).links.into_iter();
    links.map(|link| link.to.to_string()).collect()
}

#[test]
fn t30_a_night_with_every_row() {
    let pc = Pc::new("t30");
    let before = pc.files();
    let run = pc.night(3, Tonight::full);
    pc.set("2026-12-26T02:30:00Z");
    let texts = pc.home.files();
    let first = pc.preview().expect("a preview");
    assert_eq!(pc.preview().expect("a preview"), first);
    assert_eq!(pc.home.files(), texts, "a preview changes nothing");
    assert_eq!(first.run, run.as_str());
    let [goes, back, stays] = lists(&pc);
    assert_eq!(goes, [WAIT, NEW, HOLD]);
    assert_eq!(back, [FADE]);
    let want = ["kdgt0001 moved", "ptrz0001 hidden", "rtpf0001 moved"];
    assert_eq!(stays, want);

    let made = pc.undo().expect("the undo");
    let after = pc.files();
    for node in [NEW, WAIT, HOLD] {
        assert_eq!(reasons(&pc, node), [DeleteReason::Undone], "{node}");
        assert!(pc.record(&format!("PA/{node}")).is_none(), "{node}");
    }
    assert_eq!(after.0[&full(&live(FADE))], before.0[&full(&live(FADE))]);
    assert!(!pc.has(&stone(FADE)));
    let under = opens(&after, &live(IDX));
    assert_eq!(under.last().map(String::as_str), Some(FADE));
    assert!(under.contains(&KID.to_owned()), "{under:?}");
    assert_eq!(opens(&after, &live(FADE)), [KID]);
    assert!(pc.has(&bench(PTR)));
    assert_eq!(opens(&after, &live(PIDX)), [ROOTP]);
    assert_eq!(after.node(&live(TESTS)).evidence.len(), 2);

    let keys = pc.keys();
    let of_undo = |key: &&String| key.contains(":undo:") || key.starts_with("undone:");
    let mut own: Vec<_> = keys.iter().filter(of_undo).cloned().collect();
    own.sort();
    let want = [
        format!("bench:fade0001:undo:{run}"),
        format!("scoreSet:fade0001:undo:{run}"),
        format!("undone:{run}"),
    ];
    assert_eq!(own, want);
    let left = keys.iter().filter(|key| *key == "pendingLeft:w0000002");
    assert_eq!(left.count(), 1);
    assert!(pc.waits(ITEM).is_none());
    let state = pc.state();
    let fade = &state.ledger.nodes[&id(FADE)];
    assert_eq!(fade.score, Some(50_000));
    assert!(fade.bench.is_none(), "{fade:?}");

    let head = "svapna memory: undo\n\nSvapna-Actor: user\nSvapna-Action: undo\n";
    let mut want = format!("{head}Svapna-Undo-Run: {run}\n");
    want += &["Svapna-Project: ", crate::nodes::PA, "\n"].concat();
    for node in [WAIT, IDX, FADE, NEW, HOLD] {
        want += &["Svapna-Node: ", node, "\n"].concat();
    }
    assert_eq!(pc.home.lab.message(made).trim_end(), want.trim_end());
    let found = pc.w().reader.commit_of(&run, made, far());
    assert!(found.expect("a read").is_some(), "the dream's own commit");
}

/// Why it isn't done.
#[track_caller]
fn refused<T: std::fmt::Debug>(got: Result<T, Refused>) -> DreamRefusal {
    match got {
        Err(Refused::Because(why)) => why,
        other => panic!("{other:?}"),
    }
}

fn promoted(pc: &Pc) -> RunId {
    pc.night(3, |t| t.promote("PA/pnpm0001"))
}

/// Asks for the undo of this night with a preview's commit, or else with memory's.
fn try_undo(pc: &Pc, run: &RunId) -> Result<CommitId, Refused> {
    let base = pc.w().at().to_string();
    let base = pc.preview().map_or(base, |shown| shown.base);
    pc.undo_as(run.as_str(), &base, &[])
}

type Then = fn(&mut Pc);

#[test]
fn t29_a_to_d_a_night_after_which_nothing_was_learned() {
    let rows: [(&str, Then); 6] = [
        ("a", |_| {}),
        ("b", |pc| {
            let said = typed(CH1, 2, "MARK-T2 snapshots again");
            pc.night(4, |t| t.evidence("PA/tests001", &[said]));
        }),
        ("c", |pc| {
            let (_, end, _) = pc.try_night(night_time(4), |t| t.events.clear());
            assert_eq!(end.expect("a night"), NightEnd::Empty);
            pc.night(5, |t| t.not_done.extend([NotDoneWhy::Budget]));
        }),
        ("d, hidden", |pc| {
            pc.night(4, |t| t.hide("PA/ptrz0001"));
        }),
        ("d, moved", |pc| {
            pc.night(4, |t| t.demote("PA/rtpf0001"));
        }),
        ("j", |pc| pc.set("2026-12-24T06:30:00Z")),
    ];
    for (row, then) in rows {
        let mut pc = Pc::new("t29a");
        let run = promoted(&pc);
        pc.set("2026-12-26T02:30:00Z");
        then(&mut pc);
        assert_eq!(pc.preview().expect(row).run, run.as_str(), "{row}");
        try_undo(&pc, &run).unwrap_or_else(|e| panic!("{row}: {e:?}"));
        assert_eq!(reasons(&pc, NEW), [DeleteReason::Undone], "{row}");
        assert_eq!(refused(pc.preview()), DreamRefusal::AlreadyUndone, "{row}");
    }
}

type Decide = fn(&mut Tonight);

#[test]
fn t29_e_f_only_the_newest() {
    let rows: [(&str, Decide); 3] = [
        ("benched", Tonight::bench_wait),
        ("promoted", |t| t.promote("PA/pnpm0001")),
        ("deleted", |t| {
            t.delete("PA/fade0001", DeleteReason::Faded);
        }),
    ];
    for (row, decide) in rows {
        let pc = Pc::new("t29e");
        let first = pc.night(3, |t| {
            if row == "promoted" {
                t.bench_wait();
            } else {
                t.promote("PA/pnpm0001");
            }
        });
        let later = pc.night(4, decide);
        let (files, texts) = (pc.files(), pc.home.files());
        assert_eq!(pc.preview().expect(row).run, later.as_str(), "{row}");
        let got = refused(try_undo(&pc, &first));
        assert_eq!(got, DreamRefusal::NotNewest, "{row}");
        assert!(pc.files() == files, "{row}");
        assert_eq!(pc.home.files(), texts, "{row}");
        try_undo(&pc, &later).unwrap_or_else(|e| panic!("{row}: {e:?}"));
        let got = refused(try_undo(&pc, &first));
        assert_eq!(got, DreamRefusal::NotNewest, "{row}: never a second night");
    }
}

#[test]
fn t29_g_h_seven_days() {
    let pc = Pc::new("t29g");
    let run = promoted(&pc);
    let base = pc.preview().expect("a preview").base;
    let (files, texts) = (pc.files(), pc.home.files());
    pc.set("2027-01-01T18:30:00Z");
    assert_eq!(refused(pc.preview()), DreamRefusal::TooOld);
    let got = pc.undo_as(run.as_str(), &base, &[]);
    assert_eq!(refused(got), DreamRefusal::TooOld);
    assert!(pc.files() == files && pc.home.files() == texts);
    pc.set("2027-01-01T18:29:00Z");
    try_undo(&pc, &run).expect("day 7");
}

#[test]
fn t29_i_the_day_is_the_commits() {
    let mut pc = Pc::new("t29i");
    pc.seam().refuse("append ledger.jsonl");
    let (run, end, _) = pc.try_night(night_time(3), |t| t.promote("PA/pnpm0001"));
    assert!(end.is_err(), "{end:?}");
    assert!(pc.has(&live(NEW)), "the commit is made");
    pc.set("2026-12-28T06:30:00Z");
    pc.restart();
    assert!(pc.home.run_files(&run).contains_key("applied"));
    pc.set("2027-01-01T18:30:00Z");
    assert_eq!(refused(pc.preview()), DreamRefusal::TooOld);
    pc.set("2027-01-01T18:29:00Z");
    try_undo(&pc, &run).expect("day 7");
}

#[test]
fn t29_k_l_no_such_night() {
    let pc = Pc::new("t29k");
    assert_eq!(refused(pc.preview()), DreamRefusal::NothingToUndo);
    let run = pc.w().begin(Trigger::Schedule).expect("begin");
    let id = run.id().clone();
    let base = pc.w().at().to_string();
    for known in [id.as_str(), "01a2ae2e-4e40-7000-8000-000000000000"] {
        let got = pc.undo_as(known, &base, &[]);
        assert!(matches!(got, Err(Refused::UnknownRun)), "{known}: {got:?}");
    }
}

#[test]
fn t32_what_the_user_touched_stays() {
    let rows: [(&str, Then); 8] = [
        ("a", |pc| {
            pc.acts(Action::Edit, |t| edit(t, &live(NEW)));
        }),
        ("b, pinned", |pc| {
            pc.acts(Action::Pin, |t| t.edit(&live(NEW), |n| n.pinned = true));
        }),
        ("b, and unpinned", |pc| {
            pc.acts(Action::Pin, |t| t.edit(&live(NEW), |n| n.pinned = true));
            pc.acts(Action::Pin, |t| t.edit(&live(NEW), |n| n.pinned = false));
        }),
        ("c", |pc| {
            pc.acts(Action::Relink, |t| {
                t.unlink(NEW);
                t.join(&live(TESTS), links([NEW]));
            });
        }),
        ("d", |pc| {
            pc.acts(Action::Create, |t| {
                t.add(&live("mkne0001"), by_user("My own"));
                t.join(&live(NEW), links(["mkne0001"]));
            });
        }),
        ("g", |pc| {
            pc.outside(|t| t.edit(&live(NEW), |n| n.body.push_str("From outside.\n")));
        }),
        ("g, only its evidence", |pc| {
            pc.outside(|t| {
                let more = typed(CH2, 8, "MARK-O1 outside").evidence();
                t.edit(&live(NEW), |n| n.evidence.push(more));
            });
        }),
        ("after a restart", |pc| {
            pc.acts(Action::Edit, |t| edit(t, &live(NEW)));
            pc.restart();
        }),
    ];
    for (row, act) in rows {
        let mut pc = Pc::new("t32");
        pc.night(3, Tonight::full);
        pc.set("2026-12-26T02:30:00Z");
        act(&mut pc);
        let bytes = |pc: &Pc| pc.files().0[&full(&live(NEW))].clone();
        let (before, score) = (bytes(&pc), pc.state().ledger.nodes[&id(NEW)].score);
        let [goes, back, stays] = lists(&pc);
        assert_eq!(goes, [WAIT, HOLD], "{row}");
        assert_eq!(back, [FADE], "{row}");
        let is_there = stays.contains(&"pnpm0001 touched".to_owned());
        assert!(is_there, "{row}: {stays:?}");
        pc.undo().unwrap_or_else(|e| panic!("{row}: {e:?}"));
        assert!(bytes(&pc) == before, "{row}");
        assert_eq!(pc.state().ledger.nodes[&id(NEW)].score, score, "{row}");
        assert!(!pc.has(&stone(NEW)), "{row}");
        assert_eq!(pc.has(&live("mkne0001")), row == "d", "{row}");
        for node in [WAIT, HOLD] {
            assert_eq!(reasons(&pc, node), [DeleteReason::Undone], "{row}");
        }
        assert!(pc.has(&live(FADE)), "{row}");
    }
}

#[test]
fn t32_e_what_the_user_took_away_stays_away() {
    for reason in [DeleteReason::UserRejected, DeleteReason::UserDeleted] {
        let pc = Pc::new("t32e");
        pc.night(3, Tonight::full);
        pc.takes_out("PA/pnpm0001", reason).expect("the delete");
        let stays = &lists(&pc)[2];
        assert!(stays.contains(&"pnpm0001 gone".to_owned()), "{stays:?}");
        pc.undo().expect("the undo");
        assert_eq!(reasons(&pc, NEW), [reason]);
    }
}

#[test]
fn t32_f_what_the_user_brought_back_stays_as_it_is() {
    let pc = Pc::new("t32f");
    let old = pc.files().node(&live(FADE));
    pc.night(3, Tonight::full);
    pc.acts(Action::Restore, |t| restore(t, "PA", FADE, old));
    pc.acts(Action::Edit, |t| edit(t, &live(FADE)));
    let before = pc.files().0[&full(&live(FADE))].clone();
    let [_, back, stays] = lists(&pc);
    assert_eq!(back, [""; 0]);
    assert!(stays.contains(&"fade0001 touched".to_owned()), "{stays:?}");
    pc.undo().expect("the undo");
    assert!(pc.files().0[&full(&live(FADE))] == before);
}

#[test]
fn t32_h_i_j_what_isnt_the_users_change() {
    let ch1 = typed(CH1, 3, "MARK-W2 short messages");
    let rows: [(&str, Then); 3] = [
        ("h", |pc| {
            let base = pc.w().at().to_string();
            let id = HOLD.to_owned();
            let params = DreamAcceptParams { id, base };
            assert!(pc.view(|view| view.accept(&params)).expect("the yes"));
        }),
        ("i", |pc| {
            let said = typed(CH2, 8, "MARK-N3 pnpm once more");
            pc.night(4, |t| t.evidence("PA/pnpm0001", &[said]));
        }),
        ("j", |pc| {
            pc.delete_chat(CH1, &[], &[]).expect("the delete");
            pc.clean();
            assert!(!pc.w().purge_waits());
            let evidence = pc.files().node(&bench(WAIT)).evidence;
            assert_eq!(evidence.len(), 1, "it lost one");
        }),
    ];
    for (row, act) in rows {
        let mut pc = Pc::new("t32h");
        pc.night(3, |t| t.full_with(&[wait_said(), ch1.clone()]));
        act(&mut pc);
        let [goes, ..] = lists(&pc);
        assert_eq!(goes, [WAIT, NEW, HOLD], "{row}");
        pc.undo().unwrap_or_else(|e| panic!("{row}: {e:?}"));
        for node in [WAIT, NEW, HOLD] {
            assert_eq!(reasons(&pc, node), [DeleteReason::Undone], "{row}");
        }
    }
}

#[test]
fn t32_k_all_of_it_touched() {
    let pc = Pc::new("t32k");
    promoted(&pc);
    pc.acts(Action::Pin, |t| t.edit(&live(NEW), |n| n.pinned = true));
    let [goes, back, stays] = lists(&pc);
    assert!(goes.is_empty() && back.is_empty());
    assert_eq!(stays, ["pnpm0001 touched"]);
    let before = pc.files();
    assert_eq!(refused(pc.undo()), DreamRefusal::NothingToUndo);
    assert!(pc.files() == before);
}

/// BASE with another FADE, faded by NIGHT(3) beside NEW's promotion.
fn faded(label: &str, change: impl FnOnce(&mut NodeFile)) -> Pc {
    let files = base().with(|t| t.edit(&live(FADE), change));
    let pc = Pc::of(label, &files, base_seed());
    pc.night(3, |t| {
        t.promote("PA/pnpm0001");
        t.delete("PA/fade0001", DeleteReason::Faded);
    });
    pc.set("2026-12-26T02:30:00Z");
    pc
}

#[test]
fn t33_a_a_link_to_what_is_gone() {
    let pc = faded("t33a", |_| {});
    pc.takes_out("PA/kdgt0001", DeleteReason::UserDeleted)
        .expect("the delete");
    assert_eq!(lists(&pc)[1], [FADE]);
    pc.undo().expect("the undo");
    let fade = pc.files().node(&live(FADE));
    assert!(fade.links.is_empty(), "{:?}", fade.links);
}

/// The user puts memories under this one until it opens so many.
fn fill(pc: &Pc, at: &str, most: usize) {
    pc.acts(Action::Create, |t| {
        let mut n = 0;
        while t.node(at).links.len() < most {
            let node = format!("fkkr{n:04}");
            t.add(&live(&node), by_user(&format!("Filler {n}")));
            t.join(at, links([node.as_str()]));
            n += 1;
        }
    });
}

/// IDX takes it back as its last link; with 20 not even a next index fits there, so only the root is left (D3 PL5).
#[test]
fn t33_b2_its_index_is_full() {
    for (most, parent) in [(19, live(IDX)), (20, "PA/root".to_owned())] {
        let pc = Pc::new("t33b");
        pc.night(3, |t| t.delete("PA/fade0001", DeleteReason::Faded));
        fill(&pc, &live(IDX), most);
        assert_eq!(lists(&pc)[1], [FADE], "{most}");
        pc.undo().expect("the undo");
        let files = pc.files();
        assert!(opens(&files, &parent).contains(&FADE.to_owned()), "{most}");
        assert_eq!(files.node(&live(IDX)).links.len(), 20, "{most}");
    }
}

#[test]
fn t33_b_its_parent_has_no_room_or_is_gone() {
    let gone: Then = |pc| {
        pc.acts(Action::Delete, |t| {
            take_out(t, &live(IDX), DeleteReason::UserDeleted);
            t.join("PA/root", links([TESTS, PTR, KID]));
        });
    };
    let full: Then = |pc| fill(pc, &live(TESTS), 20);
    for (row, act) in [("gone", gone), ("full", full)] {
        let files = base().with(|t| {
            if row == "full" {
                t.unlink(FADE);
                t.join(&live(TESTS), links([FADE]));
            }
        });
        let mut pc = Pc::of("t33b", &files, base_seed());
        pc.night(3, |t| t.delete("PA/fade0001", DeleteReason::Faded));
        act(&mut pc);
        assert_eq!(lists(&pc)[1], [FADE], "{row}");
        pc.undo().unwrap_or_else(|e| panic!("{row}: {e:?}"));
        let files = pc.files();
        let nodes = files.0.keys().filter(|path| path.kind() == PathKind::Node);
        let mut parents = nodes.filter(|path| {
            let Ok(node) = NodeFile::parse(path, &files.0[*path]) else {
                return false;
            };
            node.links.iter().any(|link| link.to == id(FADE))
        });
        let parent = parents.next().expect("a parent");
        assert_eq!(parent.id() == &id(IDX), row == "full", "{row}");
        let index = NodeFile::parse(parent, &files.0[parent]).expect("a file");
        assert_eq!(index.holds, Some(Kind::ProjectConvention), "{row}");
        assert!(parents.next().is_none(), "{row}");
        let first = opens(&files, "PA/root");
        assert!(
            first.contains(&index.id.to_string()),
            "{row}: it is reached"
        );
    }
}

#[test]
fn t33_c_d_e_what_cant_come_back() {
    let secret = "SECRET-0123456789-abc";
    let pc = faded("t33c", |_| {});
    pc.acts(Action::Create, |t| {
        t.add(&live("mkne0001"), by_user("Short branch names"));
        t.join("PA/root", links(["mkne0001"]));
    });
    stays_deleted("c", &pc, "titleTaken", true, &[]);

    let pc = faded("t33d", |fade| fade.body = format!("Use {secret}.\n"));
    let values = vec![("KEY".to_owned(), secret.to_owned())];
    *pc.values.lock().expect("the values") = Some(RedactionValues::new(values));
    stays_deleted("d", &pc, "secret", false, &[]);

    let pc = faded("t33e", |fade| fade.code_refs = vec![code_ref("src/a.rs")]);
    stays_deleted("e", &pc, "codeRefGone", true, &[FADE]);

    let pc = faded("t33 none", |_| {});
    *pc.values.lock().expect("the values") = None;
    let got = pc.preview();
    assert!(matches!(got, Err(Refused::NoSecrets)), "{got:?}");
}

/// FADE stays where it is for this reason, and NEW goes all the same.
#[track_caller]
fn stays_deleted(row: &str, pc: &Pc, why: &str, titled: bool, code: &[&str]) {
    let shown = pc.preview_without(code).expect("a preview");
    assert!(shown.back.is_empty(), "{row}: {:?}", shown.back);
    let one = shown.stays.iter().find(|one| one.id == FADE).expect(row);
    let word = serde_json::to_value(one.why).expect("json");
    assert_eq!(word, why, "{row}");
    assert_eq!(one.title.is_some(), titled, "{row}: {:?}", one.title);
    let done = pc.undo_as(&shown.run, &shown.base, code);
    done.unwrap_or_else(|e| panic!("{row}: {e:?}"));
    assert_eq!(reasons(pc, FADE), [DeleteReason::Faded], "{row}");
    assert_eq!(reasons(pc, NEW), [DeleteReason::Undone], "{row}");
}

#[test]
fn t33_f_g_what_was_on_the_bench_comes_back_there() {
    let files = base().with(|t| {
        let old = t.node(&live(PTR));
        t.gone(&live(PTR));
        t.unlink(PTR);
        t.add(&bench(PTR), old);
        t.add(
            &bench("drpd0001"),
            convention("To be dropped", &[wait_said()]),
        );
    });
    let file = files.node(&bench("drpd0001"));
    let mut seed = base_seed();
    seed.push(bench_line(PTR, BenchState::Stale, "2026-11-20"));
    seed.extend(on_the_bench("drpd0001", &file, &[wait_said()]));
    let claim = Claim::new("drpd0001", "convention", "MARK-D drop", &[wait_said()]);
    seed.push(claim.benched(false).put("PA"));
    let mut pc = Pc::of("t33f", &files, seed);
    pc.night(3, |t| {
        t.delete("PA/ptrz0001", DeleteReason::Stale);
        t.delete("PA/drpd0001", DeleteReason::Dropped);
    });
    assert!(pc.record("PA/drpd0001").is_none(), "it went with its file");
    pc.set("2026-12-26T02:30:00Z");
    assert_eq!(lists(&pc)[1], ["drpd0001", PTR]);
    pc.undo().expect("the undo");
    let after = pc.files();
    let state = pc.state();
    for (node, want) in [
        (PTR, BenchState::Stale),
        ("drpd0001", BenchState::Probation),
    ] {
        assert!(after.0[&full(&bench(node))] == files.0[&full(&bench(node))]);
        assert!(!pc.has(&live(node)) && !pc.has(&stone(node)), "{node}");
        let own = state.ledger.nodes[&id(node)].bench.clone();
        let own = own.unwrap_or_else(|| panic!("{node}: no bench"));
        assert_eq!(own.state, want, "{node}");
        assert_eq!(own.since.as_str(), "2026-12-26", "{node}: anew");
    }
    let record = pc.record("PA/drpd0001").expect("a record again");
    assert_eq!(record["state"], "benched");
    assert_eq!(record["bench"]["held"], true, "it asks for the yes");
    assert_eq!(record["proofs"], serde_json::json!([]));
    assert_eq!(record["text"]["texts"]["title"], file.title);
    assert_eq!(record["text"]["texts"]["summary"], file.summary);
    assert!(pc.record("PA/ptrz0001").is_none(), "a stale one has none");
    let texts = pc.home.files();
    pc.restart();
    assert_eq!(pc.home.files(), texts, "a start changes nothing more");
    assert_eq!(pc.record("PA/drpd0001"), Some(record));
}

#[test]
fn t33_h_i_the_words_of_a_deleted_chat() {
    let two = [fade_said(), typed(CH1, 4, "MARK-F2 short names")];
    let pc = faded("t33h", |fade| {
        fade.evidence = two.iter().map(Said::evidence).collect();
    });
    pc.delete_chat(CH1, &[], &[]).expect("the delete");
    pc.clean();
    assert!(!pc.w().purge_waits());
    assert_eq!(lists(&pc)[1], [FADE]);
    pc.undo().expect("the undo");
    let fade = pc.files().node(&live(FADE));
    assert_eq!(fade.evidence, [fade_said().evidence()]);
    assert!(!pc.is_live("MARK-F2"));

    let pc = faded("t33i", |fade| fade.evidence = vec![two[1].evidence()]);
    pc.delete_chat(CH1, &[], &[]).expect("the delete");
    pc.clean();
    stays_deleted("i", &pc, "evidenceGone", true, &[]);
    assert!(!pc.is_live("MARK-F2"));
}

#[test]
fn t34_an_undo_is_made_once() {
    let mut pc = Pc::new("t34");
    let run = promoted(&pc);
    let old = pc.files().node(&live(NEW));
    pc.set("2026-12-26T02:30:00Z");
    let stale = pc.preview().expect("a preview");
    pc.acts(Action::Edit, |t| edit(t, &live(TESTS)));
    let got = pc.undo_as(&stale.run, &stale.base, &[]);
    let now = pc.w().at();
    let is_stale = matches!(got, Err(Refused::StaleBase(at)) if at == now);
    assert!(is_stale, "e: {got:?}");
    let shown = pc.preview().expect("a preview");
    pc.restart();
    let got = pc.undo_as(&shown.run, &shown.base, &[]);
    assert!(matches!(got, Err(Refused::StaleBase(_))), "g: {got:?}");
    pc.undo().expect("the undo");
    let done = pc.w().at();
    let again = |pc: &Pc, row: &str| {
        let got = pc.undo_as(run.as_str(), &shown.base, &[]);
        assert_eq!(refused(got), DreamRefusal::AlreadyUndone, "{row}");
        assert_eq!(refused(pc.preview()), DreamRefusal::AlreadyUndone, "{row}");
    };
    again(&pc, "a");
    pc.restart();
    again(&pc, "c");
    assert_eq!(pc.w().at(), done);

    pc.close();
    let text = pc.home.text("ledger.jsonl");
    let line = format!("\"undone:{run}\"");
    let kept = text.lines().filter(|text| !text.contains(&line));
    let kept: String = kept.flat_map(|line| [line, "\n"]).collect();
    assert_ne!(kept, text);
    pc.home.write("ledger.jsonl", kept);
    let _ = std::fs::remove_file(pc.home.file("ledger.snapshot.json"));
    pc.open();
    again(&pc, "d");
    pc.restart();
    assert_eq!(
        pc.keys()
            .iter()
            .filter(|key| key.starts_with("undone:"))
            .count(),
        1
    );

    pc.acts(Action::Restore, |t| restore(t, "PA", NEW, old));
    again(&pc, "f");
    assert!(pc.has(&live(NEW)));
}

/// BASE with a memory from CH1 alone, which a later dream puts above NEW or which NEW opens, once NEW is live.
fn over_new(label: &str, is_above: bool) -> Pc {
    let one = typed(CH1, 5, "MARK-L1 only here");
    let files = base().with(|t| {
        t.add(
            &live(LONE),
            convention("From one chat", slice::from_ref(&one)),
        );
        t.join(&live(IDX), links([LONE]));
    });
    let mut seed = base_seed();
    seed.push(score(LONE, 40_000));
    seed.push(one.line(LONE));
    let pc = Pc::of(label, &files, seed);
    promoted(&pc);
    pc.dream_moves(|t| {
        if is_above {
            t.unlink(NEW);
            t.join(&live(LONE), links([NEW]));
        } else {
            t.unlink(LONE);
            t.join(&live(NEW), links([LONE]));
        }
    });
    pc
}

#[test]
fn t75_a_cleaning_is_no_act_of_the_users_on_a_memory() {
    let rows: [(&str, bool, bool, Then); 4] = [
        ("a", true, true, |_| {}),
        ("b", false, true, |_| {}),
        ("c", true, false, |pc| {
            pc.acts(Action::Relink, |t| {
                t.unlink(NEW);
                t.join(&live(TESTS), links([NEW]));
            });
        }),
        ("d", true, false, |pc| {
            pc.acts(Action::Pin, |t| t.edit(&live(NEW), |n| n.pinned = true));
        }),
    ];
    for (row, is_above, goes, then) in rows {
        let mut pc = over_new("t75", is_above);
        pc.delete_chat(CH1, &[LONE], &[]).expect("the delete");
        pc.clean();
        assert!(!pc.w().purge_waits(), "{row}");
        assert_eq!(reasons(&pc, LONE), [DeleteReason::UserDeleted], "{row}");
        assert!(pc.has(&live(NEW)), "{row}");
        then(&mut pc);
        check_new(row, &pc, goes);
    }
    let pc = over_new("t75e", true);
    pc.acts(Action::Delete, |t| {
        take_out(t, &live(LONE), DeleteReason::UserDeleted);
        t.join(&live(IDX), links([NEW]));
    });
    check_new("e", &pc, false);
}

#[track_caller]
fn check_new(row: &str, pc: &Pc, goes: bool) {
    let shown = lists(pc);
    if goes {
        assert_eq!(shown[0], [NEW], "{row}");
        pc.undo().unwrap_or_else(|e| panic!("{row}: {e:?}"));
        assert_eq!(reasons(pc, NEW), [DeleteReason::Undone], "{row}");
    } else {
        assert!(shown[0].is_empty(), "{row}: {:?}", shown[0]);
        assert!(shown[2].contains(&"pnpm0001 touched".to_owned()), "{row}");
        assert_eq!(refused(pc.undo()), DreamRefusal::NothingToUndo, "{row}");
    }
}

type Row = (&'static str, Vec<Said>, bool, Option<Vec<Said>>);

#[test]
fn t70_a_deleted_chats_words_are_found_by_their_hashes() {
    let in_one = typed(CH1, 4, "MARK-F2 short names");
    let in_two = fade_said();
    let third = typed(CH1, 4, "MARK-F2 short names").span(2);
    let fact = in_one.clone().from(Source::HarnessFact);
    let other = in_two.clone().from(Source::HarnessFact);
    let same = typed(CH2, 4, "MARK-F2 short names");
    let rows: [Row; 5] = [
        ("a", vec![in_one.clone()], true, None),
        (
            "b",
            vec![in_one, in_two.clone()],
            true,
            Some(vec![in_two.clone()]),
        ),
        ("c", vec![fact, other.clone()], true, Some(vec![other])),
        ("d", vec![third, in_two.clone()], false, Some(vec![in_two])),
        ("f", vec![same.clone()], true, Some(vec![same])),
    ];
    for (row, said, is_fresh, want) in rows {
        let files = base().with(|t| {
            t.edit(&live(FADE), |fade| {
                fade.evidence = said.iter().map(Said::evidence).collect();
                if row == "c" {
                    fade.kind = Kind::AiFailure;
                }
            });
        });
        let mut seed = base_seed();
        if !is_fresh {
            seed.extend(said.iter().map(|one| one.line(FADE)));
        }
        let pc = Pc::of("t70", &files, seed);
        if row == "c" {
            pc.task(&said[0]);
        }
        if is_fresh {
            pc.fresh();
        }
        pc.night(3, |t| t.delete("PA/fade0001", DeleteReason::Faded));
        pc.delete_chat(CH1, &[], &[]).expect("the delete");
        pc.clean();
        assert!(!pc.w().purge_waits(), "{row}");
        let kept = pc.store.deleted_chats().expect("the deleted chats");
        assert!(kept[0].purge.is_none(), "{row}");
        let shape = kept[0].shape.as_ref().expect("its shape");
        assert_eq!((shape.messages, shape.spans), (9, 3), "{row}");
        came_back(row, &pc, want.as_deref());
        if row == "d" {
            let pc = Pc::of("t70e", &files, {
                let mut seed = base_seed();
                seed.extend(said.iter().map(|one| one.line(FADE)));
                seed
            });
            pc.delete_chat(CH1, &[], &[]).expect("the delete");
            pc.clean();
            pc.night(35, |t| t.delete("PA/fade0001", DeleteReason::Faded));
            assert_eq!(pc.store.purge_expired_deleted_chats(), 1);
            came_back("e", &pc, want.as_deref());
        }
    }
}

/// FADE comes back with this evidence, or not at all; the preview says the same.
#[track_caller]
fn came_back(row: &str, pc: &Pc, want: Option<&[Said]>) {
    let [_, back, stays] = lists(pc);
    let is_back = back.contains(&FADE.to_owned());
    assert_eq!(is_back, want.is_some(), "{row}: {back:?} {stays:?}");
    if let Some(want) = want {
        pc.undo().unwrap_or_else(|e| panic!("{row}: {e:?}"));
        let evidence: Vec<_> = want.iter().map(Said::evidence).collect();
        assert_eq!(pc.files().node(&live(FADE)).evidence, evidence, "{row}");
    } else {
        assert!(stays.contains(&"fade0001 evidenceGone".to_owned()), "{row}");
        let _ = pc.undo();
        assert!(!pc.has(&live(FADE)), "{row}");
    }
    let is_there = want.is_some_and(|want| want.iter().any(|one| one.words.contains("F2")));
    assert_eq!(pc.is_live("MARK-F2"), is_there, "{row}");
}

#[test]
fn t70_g_a_chat_that_cant_be_read_isnt_a_deleted_one() {
    let said = [typed(CH1, 4, "MARK-F2 short names"), fade_said()];
    let files = base().with(|t| {
        let evidence = said.iter().map(Said::evidence).collect();
        t.edit(&live(FADE), |fade| fade.evidence = evidence);
    });
    let mut seed = base_seed();
    seed.extend(said.iter().map(|one| one.line(FADE)));
    let pc = Pc::of("t70g", &files, seed);
    pc.night(3, |t| t.delete("PA/fade0001", DeleteReason::Faded));
    let before = pc.files();
    let meta = pc.home.lab.home.join("chats").join(CH1).join("meta.json");
    std::fs::write(&meta, "no json").expect("the damage");
    let got = pc.preview();
    assert!(matches!(got, Err(Refused::Failed(_))), "{got:?}");
    assert!(pc.files() == before);
}

#[test]
fn t45_reject_then_the_chat_then_the_undo() {
    let old = typed(CH1, 4, "MARK-F2 short names");
    let wait = typed(CH1, 6, "MARK-W3 short messages");
    for with_other in [false, true] {
        let files = base().with(|t| {
            let mut evidence = vec![old.evidence()];
            evidence.extend(with_other.then(|| fade_said().evidence()));
            t.edit(&live(FADE), |fade| fade.evidence = evidence);
        });
        let mut seed = base_seed();
        let claim = Claim::new(
            "cand0001",
            "convention",
            "MARK-R1 a claim",
            slice::from_ref(&old),
        );
        seed.push(claim.put("PA"));
        let mut pc = Pc::of("t45", &files, seed);
        pc.night(3, |t| {
            t.promote("PA/pnpm0001");
            t.bench_wait_of(slice::from_ref(&wait));
            t.delete("PA/fade0001", DeleteReason::Faded);
        });
        pc.set("2026-12-26T02:30:00Z");
        pc.reject_candidate("cand0001").expect("the reject");
        pc.delete_chat(CH1, &[], &[]).expect("the delete");
        pc.clean();
        pc.restart();
        let [goes, back, stays] = lists(&pc);
        assert_eq!(goes, [NEW]);
        assert_eq!(back.contains(&FADE.to_owned()), with_other);
        assert!(stays.contains(&"cmmt0001 gone".to_owned()), "{stays:?}");
        pc.undo().expect("the undo");
        assert_eq!(reasons(&pc, WAIT), [DeleteReason::Dropped]);
        assert_eq!(reasons(&pc, NEW), [DeleteReason::Undone]);
        assert_eq!(pc.has(&live(FADE)), with_other);
        for word in ["MARK-F2", "MARK-W3", "MARK-N1"] {
            assert!(!pc.is_live(word), "{word}");
            assert!(pc.found(word).is_empty(), "{word}: {:?}", pc.found(word));
        }
        assert_eq!(pc.found("MARK-R1"), ["candidates/PA.json"]);
    }
}

#[test]
fn t37_the_headings_a_night_made() {
    let rows: [(&str, Then, bool); 4] = [
        ("a", |_| {}, true),
        (
            "b",
            |pc| {
                let index = pc.pointers();
                pc.acts(Action::Create, |t| {
                    t.add("PB/nodes/mkne0001", by_user("My own"));
                    t.join(&format!("PB/nodes/{index}"), links(["mkne0001"]));
                });
            },
            false,
        ),
        (
            "c",
            |pc| {
                let index = pc.pointers();
                pc.acts(Action::Edit, |t| edit(t, &format!("PB/nodes/{index}")));
            },
            false,
        ),
        ("restart", |pc| pc.restart(), true),
    ];
    let code = typed(CH3, 3, "MARK-S2 seeds").from(Source::Repo);
    for (row, then, goes) in rows {
        let file = NodeFile {
            code_refs: vec![code_ref("src/b.rs")],
            ..memory("Where B is", Kind::ProjectPointer, slice::from_ref(&code))
        };
        let files = base().with(|t| {
            t.gone("PB/root");
            t.add("PB/bench/ptrb0001", file);
        });
        let file = files.node("PB/bench/ptrb0001");
        let mut seed = base_seed();
        seed.extend(on_the_bench("ptrb0001", &file, slice::from_ref(&code)));
        let claim = Claim::new("ptrb0001", "pointer", "MARK-B", slice::from_ref(&code));
        let claim = claim.with("project", crate::nodes::PB.into());
        seed.push(claim.benched(false).put("PB"));
        let mut pc = Pc::of("t37", &files, seed);
        pc.night(3, |t| t.promote("PB/ptrb0001"));
        let index = pc.pointers();
        then(&mut pc);
        let [shown, _, stays] = lists(&pc);
        assert_eq!(shown.contains(&index), goes, "{row}: {shown:?}");
        assert!(shown.contains(&"ptrb0001".to_owned()), "{row}");
        let is_touched = stays.contains(&format!("{index} touched"));
        assert_eq!(is_touched, !goes, "{row}: {stays:?}");
        pc.undo().unwrap_or_else(|e| panic!("{row}: {e:?}"));
        assert!(pc.has("PB/root"), "{row}: no root goes");
        let at = format!("PB/nodes/{index}");
        assert_eq!(pc.has(&at), !goes, "{row}");
        assert_eq!(pc.has("PB/nodes/mkne0001"), row == "b", "{row}");
        let root = pc.files().node("PB/root").links;
        assert_eq!(root.is_empty(), goes, "{row}: {root:?}");
        if goes {
            let files = pc.files();
            let stone = files
                .view()
                .record(&full(&format!("PB/tombstones/{index}")));
            let Some(Record::Tombstone(stone)) = stone.expect("a file") else {
                panic!("{row}: no tombstone");
            };
            assert_eq!(stone.reason, [DeleteReason::Faded], "{row}");
        }
    }
}

#[test]
fn t82_the_clock_was_set_back() {
    let pc = Pc::new("t82");
    let first = promoted(&pc);
    let (second, end, _) = pc.try_night(night_time(1), Tonight::bench_wait);
    assert_eq!(end.expect("a night"), NightEnd::Applied);
    assert!(second < first, "its id is older");
    assert_eq!(pc.preview().expect("a preview").run, second.as_str());
    assert_eq!(refused(try_undo(&pc, &first)), DreamRefusal::NotNewest);
    try_undo(&pc, &second).expect("the undo");
    assert_eq!(refused(try_undo(&pc, &first)), DreamRefusal::NotNewest);
    assert!(pc.has(&live(NEW)));
}
