//! The places that the user gave before dreams were started fresh (T-D7-64), or before the whole folder of dream state was deleted (T-D7-65).

use std::collections::BTreeSet;

use svapna_dream::{BenchState, Decision, DreamError, NightEnd, Recovery, Status};
use svapna_memory::{Action, CommitId, DeleteReason, WriteInputs};
use svapna_store::RunId;

use crate::build::{Files, opens};
use crate::built::at;
use crate::house::Home;
use crate::real::Real;
use crate::user::{Hand, diff, restore, take_out};
use crate::world::*;

const CONV2: &str = "cnv00002";
const CONV3: &str = "cnv00003";
const ROOT: &str = "PA/root";

fn to_root(files: &mut Files, node: &str) {
    files.unlink(node);
    files.join(ROOT, opens([node]));
}

fn under(files: &mut Files, node: &str, parent: &str) {
    files.unlink(node);
    files.join(&at(parent), opens([node]));
}

/// A home with commits of the user, of dreams and of others, one a minute from noon of DAY(4) on.
struct Past {
    real: Real,
    minute: i64,
    runs: u32,
}

impl Past {
    fn new(world: World) -> Self {
        let scores = [CONV, CONV2, CONV3].map(|node| (node, 50_000));
        let mut real = Real::of("places", Home::after(world, 0, &scores));
        real.sleep(1..=3);
        Self {
            real,
            minute: on(4, COMMIT),
            runs: 0,
        }
    }

    fn plain() -> Self {
        Self::new(world())
    }

    fn tick(&mut self) {
        self.minute += 1;
        self.real.set(self.minute);
    }

    fn user(&mut self, action: Action, change: impl FnOnce(&mut Files)) -> CommitId {
        self.tick();
        let hand = Hand::of(self.real.w(), std::sync::Arc::default());
        hand.does(action, change)
    }

    fn edits(&self, change: impl FnOnce(&mut Files)) -> (CommitId, Vec<svapna_memory::Change>) {
        let hand = Hand::of(self.real.w(), std::sync::Arc::default());
        let old = hand.files();
        (hand.at(), diff(&old, &old.with(change)))
    }

    fn dream(&mut self, change: impl FnOnce(&mut Files)) -> RunId {
        self.tick();
        self.runs += 1;
        let run = format!("019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e{:02}", self.runs);
        let run = RunId::parse(&run).expect("a run id");
        let (base, edits) = self.edits(change);
        let mem = &self.real.w().mem;
        let made = mem.write_run(&edits, base, &WriteInputs::default(), &run);
        made.unwrap_or_else(|e| panic!("the dream's commit: {e}"));
        run
    }

    fn undo(&mut self, run: &RunId, change: impl FnOnce(&mut Files)) {
        self.tick();
        let (base, edits) = self.edits(change);
        let mem = &self.real.w().mem;
        let made = mem.write_undo(&edits, base, &WriteInputs::default(), run);
        made.unwrap_or_else(|e| panic!("the undo: {e}"));
    }

    fn outside(&mut self, change: impl FnOnce(&mut Files)) {
        self.minute += 1;
        self.real.outside(self.minute, "by another program", change);
        self.tick();
        self.real.accept();
    }

    /// Dream state breaks, and the user starts it fresh on DAY(n) at noon.
    fn fresh(&mut self, n: i64) -> CommitId {
        self.real.close();
        self.real.folder.write("ledger.jsonl", "{\"v\":1}\n");
        self.real.open();
        self.real.set(on(n, COMMIT));
        let Status::Unavailable { reason } = self.real.w().status() else {
            panic!("a damaged ledger");
        };
        self.real.w().start_fresh(&reason).expect("a fresh start");
        let world = self.real.twin.world.clone();
        let mem = crate::built::memories(&self.real.files());
        self.real.twin = Home::anew(world, mem, on(n, COMMIT));
        let state = self.real.state();
        let base = state.fresh.as_ref().expect("the fresh start").base;
        assert_eq!(base, self.real.folder.lab.live());
        assert_eq!(self.placed(), BTreeSet::new(), "before the first night");
        base
    }

    /// Someone deletes all of `dreams\\` on DAY(n) at noon.
    fn deleted(&mut self, n: i64) {
        self.real.close();
        crate::h::remove_folder(&self.real.folder.d());
        self.real.open();
        self.real.set(on(n, COMMIT));
        assert_eq!(self.real.w().status(), Status::Ready);
        let world = self.real.twin.world.clone();
        let mem = crate::built::memories(&self.real.files());
        self.real.twin = Home::anew(world, mem, on(n, COMMIT));
        assert!(self.real.state().fresh.is_none());
        assert_eq!(self.placed(), BTreeSet::new(), "before the first night");
    }

    fn live(&self) -> CommitId {
        self.real.folder.lab.live()
    }

    /// The memories that the ledger says the user placed.
    fn placed(&self) -> BTreeSet<String> {
        let nodes = self.real.state().nodes.into_iter();
        let own = nodes.filter(|(_, node)| node.placed.is_some());
        own.map(|(id, _)| id.to_string()).collect()
    }

    fn in_root(&self, node: &str) -> bool {
        let root = self.real.files().node(ROOT);
        root.links.iter().any(|link| link.to.as_str() == node)
    }
}

fn world() -> World {
    World::new(&[IDX, CONV, CONV2, CONV3])
}

fn marks(real: &Real) -> Vec<String> {
    let mut keys = real.keys();
    keys.retain(|key| key.starts_with("placesRead"));
    keys
}

/// What is known of the past afterwards: the marks, the first scores, and these places.
#[track_caller]
fn knows_only_places(row: &str, past: &Past, base: CommitId, wanted: &[&str]) {
    let wanted: BTreeSet<String> = wanted.iter().map(|&node| node.to_owned()).collect();
    assert_eq!(past.placed(), wanted, "{row}");
    let keys = past.real.keys().into_iter();
    let places = keys.filter(|key| key.starts_with("placedByUser:"));
    assert_eq!(places.count(), wanted.len(), "{row}: the last move alone");
    assert_eq!(marks(&past.real), [format!("placesRead:{base}")], "{row}");
    for start in ["cleared:", "score:", "strike:", "codeChanged:", "bench:"] {
        let keys = past.real.keys();
        assert!(!keys.iter().any(|key| key.starts_with(start)), "{row}");
    }
    let sets = past.real.keys().into_iter();
    let sets = sets.filter(|key| key.starts_with("scoreSet:"));
    let odd: Vec<String> = sets.filter(|key| !key.ends_with(":first")).collect();
    assert_eq!(odd, [""; 0], "{row}: no restore");
}

type Make = fn(&mut Past);

fn moves(past: &mut Past) {
    past.user(Action::Relink, |t| to_root(t, CONV));
}

/// The index goes, and what stood below it hangs in the root.
fn loses_its_parent(past: &mut Past) {
    past.user(Action::Delete, |t| {
        take_out(t, &at(IDX), DeleteReason::UserDeleted);
        t.join(ROOT, opens([CONV, CONV2, CONV3]));
    });
}

fn each_row(rows: &[(&str, Make, &[&str])]) {
    for (row, make, wanted) in rows {
        let mut past = Past::plain();
        make(&mut past);
        let base = past.fresh(5);
        past.real.alone(5);
        knows_only_places(row, &past, base, wanted);
        for n in 6..=7 {
            past.real.alone(n);
            knows_only_places(row, &past, base, wanted);
        }
        assert_eq!(past.real.state().begun, None, "{row}: a fresh start");
    }
}

#[test]
fn t64_whose_place_it_is() {
    let rows: [(&str, Make, &[&str]); 7] = [
        ("a", moves, &[CONV]),
        (
            "b",
            |past| {
                moves(past);
                past.dream(|t| to_root(t, CONV2));
            },
            &[CONV],
        ),
        (
            "c",
            |past| {
                moves(past);
                past.dream(|t| under(t, CONV, IDX));
            },
            &[],
        ),
        (
            "d",
            |past| {
                past.dream(|t| to_root(t, CONV));
                past.user(Action::Relink, |t| under(t, CONV, IDX));
            },
            &[CONV],
        ),
        (
            "e",
            |past| {
                past.user(Action::Create, |t| {
                    t.add(&at("mde00001"), crate::lab::by_user("Made by hand"));
                    t.join(ROOT, opens(["mde00001"]));
                });
            },
            &[],
        ),
        ("f", loses_its_parent, &[]),
        (
            "g",
            |past| {
                moves(past);
                past.user(Action::Relink, |t| under(t, CONV, IDX));
                loses_its_parent(past);
            },
            &[CONV],
        ),
    ];
    each_row(&rows);
}

#[test]
fn t64_after_more_than_moves() {
    let rows: [(&str, Make, &[&str]); 8] = [
        (
            "h",
            |past| {
                let run = past.dream(|t| to_root(t, CONV2));
                moves(past);
                past.undo(&run, |t| under(t, CONV2, IDX));
            },
            &[CONV],
        ),
        (
            "i",
            |past| {
                let run = past.dream(|t| to_root(t, CONV));
                past.undo(&run, |t| under(t, CONV, IDX));
            },
            &[],
        ),
        ("j", |past| past.outside(|t| to_root(t, CONV)), &[CONV]),
        (
            "k",
            |past| {
                moves(past);
                past.user(Action::Delete, |t| {
                    take_out(t, &at(CONV), DeleteReason::UserDeleted);
                });
            },
            &[],
        ),
        (
            "l",
            |past| {
                moves(past);
                past.user(Action::Edit, |t| {
                    t.edit(&at(CONV), |node| {
                        node.body.push_str("The user's own line.\n");
                        node.protected = true;
                    });
                });
                past.user(Action::Pin, |t| {
                    t.edit(&at(CONV), |node| node.pinned = true);
                });
            },
            &[CONV],
        ),
        (
            "m",
            |past| {
                moves(past);
                let hidden = at(CONV).replace("/nodes/", "/bench/");
                past.dream(|t| {
                    let node = t.node(&at(CONV));
                    t.gone(&at(CONV));
                    t.unlink(CONV);
                    t.add(&hidden, node);
                });
                past.dream(|t| {
                    let node = t.node(&hidden);
                    t.gone(&hidden);
                    t.add(&at(CONV), node);
                    t.join(ROOT, opens([CONV]));
                });
            },
            &[],
        ),
        ("nothing", |_| {}, &[]),
        (
            "two of them, the last of many",
            |past| {
                for _ in 0..3 {
                    moves(past);
                    past.user(Action::Relink, |t| under(t, CONV, IDX));
                    past.dream(|t| to_root(t, CONV3));
                    past.user(Action::Relink, |t| under(t, CONV3, IDX));
                }
                past.dream(|t| to_root(t, CONV2));
            },
            &[CONV, CONV3],
        ),
    ];
    each_row(&rows);
}

/// The user deletes CONV and restores it, with `between` in the middle.
fn goes_and_comes_back(past: &mut Past, between: Make) {
    let node = past.real.files().node(&at(CONV));
    past.user(Action::Delete, |t| {
        take_out(t, &at(CONV), DeleteReason::UserDeleted);
    });
    between(past);
    past.user(Action::Restore, |t| restore(t, "PA", CONV, node));
}

/// The user brings CONV's old text back, and `also` in the same commit.
fn brings_the_text_back(past: &mut Past, also: fn(&mut Files)) {
    let old = past.real.files().node(&at(CONV));
    past.user(Action::Edit, |t| {
        t.edit(&at(CONV), |node| node.body.push_str("One more line.\n"));
    });
    past.user(Action::Restore, |t| {
        t.edit(&at(CONV), |node| node.body.clone_from(&old.body));
        also(t);
    });
}

#[test]
fn t64_deleted_and_restored() {
    let rows: [(&str, Make, &[&str]); 7] = [
        (
            "n",
            |past| {
                moves(past);
                goes_and_comes_back(past, |_| {});
            },
            &[CONV],
        ),
        ("o", |past| goes_and_comes_back(past, |_| {}), &[]),
        (
            "p",
            |past| {
                moves(past);
                past.dream(|t| under(t, CONV, IDX));
                goes_and_comes_back(past, |_| {});
            },
            &[],
        ),
        (
            "q",
            |past| brings_the_text_back(past, |t| t.join(ROOT, opens([CONV]))),
            &[CONV],
        ),
        (
            "r",
            |past| {
                moves(past);
                goes_and_comes_back(past, |past| {
                    past.dream(|t| to_root(t, CONV2));
                });
            },
            &[CONV],
        ),
        (
            "s",
            |past| {
                moves(past);
                brings_the_text_back(past, |_| {});
            },
            &[CONV],
        ),
        (
            "n, twice",
            |past| {
                moves(past);
                goes_and_comes_back(past, |_| {});
                goes_and_comes_back(past, |_| {});
            },
            &[CONV],
        ),
    ];
    each_row(&rows);
}

/// The user's act on the commit `base` itself is from before, and one after it is read as ever.
#[test]
fn t64_the_edge_of_the_fresh_start() {
    let mut past = Past::plain();
    moves(&mut past);
    let base = past.fresh(5);
    past.minute = on(5, 13 * 60);
    past.user(Action::Relink, |t| to_root(t, CONV2));
    past.real.alone(5);
    let both = BTreeSet::from([CONV.to_owned(), CONV2.to_owned()]);
    assert_eq!(past.placed(), both);
    assert_eq!(marks(&past.real), [format!("placesRead:{base}")]);

    past.minute = on(6, COMMIT);
    past.user(Action::Relink, |t| to_root(t, CONV3));
    let next = past.fresh(7);
    past.real.alone(7);
    assert_ne!(next, base);
    assert_eq!(past.placed().len(), 3, "{:?}", past.placed());
    assert_eq!(marks(&past.real), [format!("placesRead:{next}")]);
}

#[test]
fn t64_no_line_without_a_fresh_start() {
    let mut past = Past::plain();
    moves(&mut past);
    past.real.alone(4);
    past.real.alone(5);
    assert_eq!(marks(&past.real), [""; 0]);
}

/// Two memories have nothing left of their score; the user placed one of them.
#[test]
fn t64_it_stays_where_it_was_put() {
    let against = |world: World, node: &str, task: usize| {
        let world = world.against(on(6, WORDS), node, task);
        world.against(on(7, WORDS), node, task + 1)
    };
    let world = against(against(world(), CONV, 11), CONV2, 13);
    let mut past = Past::new(world);
    moves(&mut past);
    past.fresh(5);
    for n in 5..=41 {
        past.real.alone(n);
    }
    assert_eq!(past.real.score(CONV), Some(0));
    assert!(past.in_root(CONV));
    let files = past.real.files();
    assert!(!files.0.contains_key(&crate::build::full(&at(CONV2))));
    assert!(files.0.contains_key(&crate::build::full(&at(CONV))));
}

fn demotes(past: &Past, node: &str) -> Decision {
    let mem = crate::lab::Mem::of(past.real.files());
    mem.decide(crate::lab::demote(&format!("PA/{node}")))
}

/// The first night already knows them, before it moves anything.
#[test]
fn t64_the_first_night_moves_none_of_them() {
    let mut past = Past::plain();
    past.dream(|t| to_root(t, CONV2));
    moves(&mut past);
    past.fresh(5);
    let (mut decisions, around) = past.real.ready(5);
    decisions.list = vec![demotes(&past, CONV), demotes(&past, CONV2)];
    past.real.begin();
    let end = past.real.commit(decisions, &around).expect("NIGHT(5)");
    assert_eq!(end, NightEnd::Applied);
    past.real.run = None;
    assert!(past.in_root(CONV), "the user's");
    assert!(!past.in_root(CONV2), "a dream's");
    assert_eq!(past.placed(), BTreeSet::from([CONV.to_owned()]));
}

/// The night is cut, and done again.
#[test]
fn t64_a_night_that_is_cut() {
    for line in [
        "write runs/R/result.json",
        "append ledger.jsonl",
        "write runs/R/applied",
    ] {
        for has_change in [false, true] {
            let row = format!("{line}, memory changes: {has_change}");
            let mut past = Past::plain();
            past.dream(|t| to_root(t, CONV2));
            moves(&mut past);
            let base = past.fresh(5);
            let list = |past: &Past| {
                let list = has_change.then(|| demotes(past, CONV2));
                list.into_iter().collect::<Vec<_>>()
            };
            let (mut decisions, around) = past.real.ready(5);
            decisions.list = list(&past);
            past.real.begin();
            past.real.w().seam.refuse(line);
            let end = past.real.commit(decisions, &around);
            let is_cut = matches!(
                end,
                Err(DreamError::Unapplied { .. } | DreamError::Io { .. })
            );
            assert!(is_cut, "{row}: {end:?}");
            past.real.close();
            past.real.open();
            let found = past.real.w().recover().expect("recover");
            if !matches!(found, Recovery::Applied { .. }) {
                let (mut decisions, around) = past.real.ready(5);
                decisions.list = list(&past);
                past.real.begin();
                let end = past.real.commit(decisions, &around);
                end.unwrap_or_else(|e| panic!("{row}: {e}"));
                past.real.run = None;
            }
            past.real.alone(6);
            let keys = past.real.keys();
            let of = |start: &str| keys.iter().filter(|key| key.starts_with(start)).count();
            assert_eq!(of("placedByUser:"), 1, "{row}");
            assert_eq!(of("placesRead:"), 1, "{row}");
            assert_eq!(marks(&past.real), [format!("placesRead:{base}")], "{row}");
            assert_eq!(past.placed(), BTreeSet::from([CONV.to_owned()]), "{row}");
            assert_eq!(past.in_root(CONV2), !has_change, "{row}");
            let bench = past.real.state().nodes.into_values();
            let bench = bench.filter_map(|node| node.bench);
            assert!(bench.into_iter().all(|one| one.state != BenchState::Stale));
        }
    }
}

/// A dream moves another memory, and gives its commit.
fn dreams(past: &mut Past) -> CommitId {
    past.dream(|t| to_root(t, CONV2));
    past.live()
}

/// T-D7-65: which places the first night of a new ledger finds, and that no later night looks again.
#[test]
fn t65_after_the_folder_was_deleted() {
    type Own = fn(&mut Past) -> CommitId;
    let rows: [(&str, Own, &[&str]); 4] = [
        (
            "a",
            |past| {
                moves(past);
                dreams(past)
            },
            &[CONV],
        ),
        (
            "b",
            |past| {
                let base = dreams(past);
                moves(past);
                base
            },
            &[CONV],
        ),
        (
            "e",
            |past| {
                dreams(past);
                moves(past);
                past.dream(|t| to_root(t, CONV3));
                past.live()
            },
            &[CONV],
        ),
        ("f", dreams, &[]),
    ];
    for (row, make, wanted) in rows {
        let mut past = Past::plain();
        let base = make(&mut past);
        past.deleted(5);
        past.real.alone(5);
        knows_only_places(row, &past, base, wanted);
        for n in 6..=7 {
            past.real.alone(n);
            knows_only_places(row, &past, base, wanted);
        }
    }
}

/// T-D7-65 c: a dream moved it after the user did, a night later or in the night of the same day.
#[test]
fn t65_c_a_dream_moved_it_later() {
    let mut past = Past::plain();
    moves(&mut past);
    past.minute = on(5, NIGHT);
    past.dream(|t| under(t, CONV, IDX));
    let base = past.live();
    past.deleted(6);
    past.real.alone(6);
    knows_only_places("a night later", &past, base, &[]);
}

#[test]
fn t65_c_a_dream_moved_it_in_the_same_night() {
    let mut past = Past::plain();
    moves(&mut past);
    past.minute = on(4, NIGHT);
    past.dream(|t| under(t, CONV, IDX));
    let base = past.live();
    past.deleted(5);
    for n in 5..=7 {
        past.real.alone(n);
        assert_eq!(past.live(), base, "NIGHT({n}) changed memory");
        knows_only_places("the same day", &past, base, &[]);
        assert_eq!(past.real.state().begun, Some(base));
        past.real.close();
        past.real.open();
    }
}

/// T-D7-65 d: a place from before the newest dream and one from after it.
#[test]
fn t65_d_placed_before_and_after() {
    let mut past = Past::plain();
    moves(&mut past);
    past.minute = on(5, NIGHT);
    let base = dreams(&mut past);
    past.minute = on(6, 60);
    past.user(Action::Relink, |t| under(t, CONV, IDX));
    past.deleted(6);
    for n in 6..=8 {
        past.real.alone(n);
        assert_eq!(past.placed(), BTreeSet::from([CONV.to_owned()]));
        let mut keys = past.real.keys();
        keys.retain(|key| key.starts_with("placedByUser:"));
        let once: BTreeSet<&String> = keys.iter().collect();
        assert_eq!((keys.len(), once.len()), (2, 2), "{keys:?}");
        assert_eq!(marks(&past.real), [format!("placesRead:{base}")]);
    }
}

/// T-D7-65 g: memory that no dream has written to is read as on any first night.
#[test]
fn t65_g_a_memory_without_a_dream() {
    let mut past = Past::plain();
    moves(&mut past);
    past.deleted(5);
    past.real.alone(5);
    past.real.alone(6);
    assert_eq!(marks(&past.real), [""; 0]);
}

/// T-D7-65: what the user placed before or after the newest dream stays, and another memory with the same score goes.
#[test]
fn t65_it_stays_where_it_was_put() {
    for is_before in [true, false] {
        let against = |world: World, node: &str, task: usize| {
            let world = world.against(on(6, WORDS), node, task);
            world.against(on(7, WORDS), node, task + 1)
        };
        let world = against(against(world(), CONV, 11), CONV2, 13);
        let mut past = Past::new(world);
        if is_before {
            moves(&mut past);
        }
        past.dream(|t| to_root(t, CONV3));
        if !is_before {
            moves(&mut past);
        }
        past.deleted(5);
        for n in 5..=41 {
            past.real.alone(n);
        }
        assert_eq!(past.real.score(CONV), Some(0), "{is_before}");
        assert!(past.in_root(CONV), "{is_before}");
        let files = past.real.files();
        let has = |node: &str| files.0.contains_key(&crate::build::full(&at(node)));
        assert!(has(CONV) && !has(CONV2), "{is_before}");
        assert_eq!(marks(&past.real).len(), 1, "{is_before}");
    }
}

/// T-D7-65: a second deletion, and a fresh start after one.
#[test]
fn t65_deleted_again_and_started_fresh() {
    let mut past = Past::plain();
    moves(&mut past);
    let base = dreams(&mut past);
    past.deleted(5);
    past.real.alone(5);
    past.real.alone(6);
    past.deleted(8);
    past.real.alone(8);
    knows_only_places("again", &past, base, &[CONV]);
    let fresh = past.fresh(9);
    past.real.alone(9);
    knows_only_places("fresh", &past, fresh, &[CONV]);
}

/// T-D7-65: the first night moves none of them, also when it is cut and done again.
#[test]
fn t65_the_first_night_and_a_cut() {
    for line in [
        None,
        Some("write runs/R/result.json"),
        Some("append ledger.jsonl"),
        Some("write runs/R/applied"),
    ] {
        let mut past = Past::plain();
        moves(&mut past);
        let base = dreams(&mut past);
        past.deleted(5);
        let ready = |past: &mut Past| {
            let (mut decisions, around) = past.real.ready(5);
            decisions.list = vec![demotes(past, CONV), demotes(past, CONV2)];
            past.real.begin();
            (decisions, around)
        };
        let (decisions, around) = ready(&mut past);
        if let Some(line) = line {
            past.real.w().seam.refuse(line);
            let end = past.real.commit(decisions, &around);
            let is_cut = matches!(
                end,
                Err(DreamError::Unapplied { .. } | DreamError::Io { .. })
            );
            assert!(is_cut, "{line}: {end:?}");
            past.real.close();
            past.real.open();
            let found = past.real.w().recover().expect("recover");
            if !matches!(found, Recovery::Applied { .. }) {
                let (decisions, around) = ready(&mut past);
                let end = past.real.commit(decisions, &around);
                end.unwrap_or_else(|e| panic!("{line}: {e}"));
                past.real.run = None;
            }
        } else {
            past.real.commit(decisions, &around).expect("NIGHT(5)");
            past.real.run = None;
        }
        assert!(past.in_root(CONV), "{line:?}: the user's");
        assert!(!past.in_root(CONV2), "{line:?}: a dream's");
        past.real.alone(6);
        let keys = past.real.keys();
        let of = |start: &str| keys.iter().filter(|key| key.starts_with(start)).count();
        assert_eq!((of("placedByUser:"), of("placesRead:")), (1, 1), "{line:?}");
        assert_eq!(
            marks(&past.real),
            [format!("placesRead:{base}")],
            "{line:?}"
        );
        assert_eq!(past.placed(), BTreeSet::from([CONV.to_owned()]), "{line:?}");
    }
}
