//! The note of a night and what is on the list for the user (NO1 to NO7).

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_dream::note::{Cost, NotDoneWhy};
use svapna_dream::{Change, Event, ItemStore, Left, NightEnd, Noted, Pair, RunEnd};
use svapna_memory::{Action, DeleteReason, NodeFile, RedactionValues};
use svapna_protocol::{DreamNeedWhat, DreamNote, DreamNoteSeenParams, DreamNotesParams};
use svapna_provider::ProviderId;
use svapna_store::RunId;

use crate::build::{Files, opens as links, project_id};
use crate::cast::*;
use crate::home::{CH1, CH2, CH3};
use crate::lab::by_user;
use crate::nodes::{PA, id};
use crate::rig::{Pc, Tonight, base_seed, night_time, on_the_bench, time};
use crate::user::{edit, restore, take_out};

type Decide = fn(&mut Tonight);
/// Two nights, each with what its note says.
type Twice<'a> = (&'a str, Decide, &'a [&'a str], Decide, &'a [&'a str]);

/// A note with these parts and nothing else.
#[track_caller]
fn is_note(row: &str, pc: &Pc, run: &RunId, parts: Value) {
    let mut want = json!({ "v": 1, "run": run.to_string() });
    let own = want.as_object_mut().expect("an object");
    let Value::Object(parts) = parts else {
        panic!("{row}: parts");
    };
    let needs = parts.get("needsYou").and_then(Value::as_array);
    let open = needs.into_iter().flatten();
    let open: Vec<_> = open.filter(|need| need["what"] != "merge").collect();
    if !open.is_empty() {
        own.insert("openNeeds".to_owned(), json!(open));
    }
    own.extend(parts);
    own.insert("cost".to_owned(), json!([cost()]));
    assert_eq!(pc.note(run), Some(want), "{row}");
}

fn cost() -> Cost {
    Cost {
        model: "gemini-3.5-pro".to_owned(),
        input: 41_000,
        output: 2_000,
        standard: 2,
    }
}

/// A night whose note says what the seed put on the bench.
#[track_caller]
fn told(pc: &Pc, n: i64) {
    let run = pc.night(n, |t| {
        t.evidence("PA/tests001", &[typed(CH2, 8, "MARK-T2 snapshots")]);
    });
    assert_eq!(says(pc, &run)[0], "checking pnpm0001");
}

/// The night, which costs something.
#[track_caller]
fn paid(pc: &Pc, n: i64, decide: impl FnOnce(&mut Tonight)) -> RunId {
    if pc.notes().notes.is_empty() {
        told(pc, 1);
    }
    pc.night(n, |t| {
        t.cost.push(cost());
        decide(t);
    })
}

#[test]
fn t01_each_part_alone() {
    let learned = json!([{ "id": NEW, "scope": PA, "kind": "projectConvention" }]);
    let checking = |node: &str, kind: &str, left: usize| json!({ "id": node, "scope": PA, "kind": kind, "left": left });
    let rows: [(&str, Decide, Value); 6] = [
        (
            "a",
            |t| t.promote("PA/pnpm0001"),
            json!({ "learned": learned }),
        ),
        (
            "c",
            Tonight::bench_wait,
            json!({ "checking": [checking(WAIT, "userPreference", 3)] }),
        ),
        (
            "d",
            Tonight::bench_hold,
            json!({
                "checking": [checking(HOLD, "behavior", 5)],
                "needsYou": [{ "what": "accept", "ids": [HOLD] }],
            }),
        ),
        (
            "l, faded and hidden",
            |t| {
                t.delete("PA/fade0001", DeleteReason::Faded);
                t.hide("PA/ptrz0001");
            },
            json!({ "gone": [{ "id": FADE, "why": "faded" }, { "id": PTR, "why": "hidden" }] }),
        ),
        (
            "l, expired",
            |t| {
                t.events.extend([
                    Change::Event {
                        key: format!("pendingLeft:{ITEM}"),
                        event: Event::PendingLeft {
                            item: id(ITEM),
                            project: project_id("PA"),
                            why: Left::Expired,
                        },
                    },
                    Change::Remove {
                        store: ItemStore::Pending,
                        scope: scope("PA/w0000002").0,
                        id: id(ITEM),
                    },
                ]);
            },
            json!({ "gone": [{ "id": ITEM, "why": "expired" }] }),
        ),
        (
            "m",
            |t| {
                t.not_done.extend([
                    NotDoneWhy::SkepticFallback,
                    NotDoneWhy::QuotaExhausted,
                    NotDoneWhy::Budget,
                    NotDoneWhy::MemoryHeld,
                    NotDoneWhy::PartSkipped,
                ]);
            },
            json!({ "notDone": [
                { "why": "budget" }, { "why": "partSkipped" }, { "why": "memoryHeld" },
                { "why": "quotaExhausted" }, { "why": "skepticFallback" },
            ] }),
        ),
    ];
    for (row, decide, want) in rows {
        let pc = Pc::new("t01");
        let run = paid(&pc, 3, decide);
        is_note(row, &pc, &run, want);
    }
}

#[test]
fn t01_c_the_order_of_the_parts() {
    let pc = Pc::new("t01c");
    let run = paid(&pc, 3, |t| {
        t.full();
        t.not_done.insert(NotDoneWhy::Budget);
    });
    let text = pc.home.text(&format!("runs/{run}/note.json"));
    let want = format!(
        concat!(
            r#"{{"v":1,"run":"{run}","#,
            r#""learned":[{{"id":"pnpm0001","scope":"{pa}","kind":"projectConvention"}}],"#,
            r#""checking":[{{"id":"cmmt0001","scope":"{pa}","kind":"userPreference","left":3}},"#,
            r#"{{"id":"psh00001","scope":"{pa}","kind":"behavior","left":5}}],"#,
            r#""needsYou":[{{"what":"accept","ids":["psh00001"]}}],"#,
            r#""gone":[{{"id":"fade0001","why":"faded"}},{{"id":"ptrz0001","why":"hidden"}}],"#,
            r#""notDone":[{{"why":"budget"}}],"#,
            r#""openNeeds":[{{"what":"accept","ids":["psh00001"]}}],"#,
            r#""cost":[{{"model":"gemini-3.5-pro","input":41000,"output":2000,"standard":2}}]}}"#,
        ),
        run = run,
        pa = PA,
    );
    let read = |text: &str| serde_json::from_str::<Value>(text).expect("json");
    assert_eq!(read(&text), read(&want));
    let shown = serde_json::to_string(&pc.notes().notes[0]).expect("json");
    let parts = ["learned", "checking", "needsYou", "gone", "notDone", "cost"];
    let places = parts.map(|part| shown.find(&format!("\"{part}\":")).expect(part));
    assert!(places.is_sorted(), "{shown}");
}

/// A memory of this kind on the bench, with BASE beside it.
fn with_bench(at: &str, file: NodeFile, said: &[Said], kind: &str) -> (Files, Vec<Change>) {
    let (scope, node) = at.split_once('/').expect("a scope");
    let place = format!("{scope}/bench/{node}");
    let files = base().with(|t| t.add(&place, file));
    let mut seed = base_seed();
    seed.extend(on_the_bench(node, &files.node(&place), said));
    let claim = Claim::new(node, kind, "a claim", said);
    seed.push(claim.benched(false).put(scope));
    (files, seed)
}

#[test]
fn t01_b_i_j_what_a_promotion_says() {
    let said = [typed(CH1, 1, "say it plainly"), typed(CH3, 1, "plainly")];
    let file = preference("Plain answers", &said);
    let (files, mut seed) = with_bench("user/swrk0001", file, &said, "preference");
    let pc = Pc::of("t01b", &files, seed.clone());
    let run = paid(&pc, 3, |t| t.promote("user/swrk0001"));
    let learned = json!([{ "id": "swrk0001", "scope": "user", "kind": "userPreference" }]);
    is_note("b", &pc, &run, json!({ "learned": learned }));

    let paired = Event::Paired {
        one: id(ROOTP),
        other: id("rtpf0002"),
        texts: "a".repeat(64),
        came: Pair::Made(id("swrk0001")),
    };
    seed.push(Change::Event {
        key: paired.own_key().expect("a key"),
        event: paired,
    });
    let both = files.with(|t| {
        t.add(
            "PB/nodes/rtpf0002",
            preference("Plain words", &[said[1].clone()]),
        );
        t.join("PB/root", links(["rtpf0002"]));
    });
    let pc = Pc::of("t01j", &both, seed);
    let run = paid(&pc, 3, |t| t.promote("user/swrk0001"));
    let merge = json!([{ "what": "merge", "ids": ["swrk0001", ROOTP, "rtpf0002"] }]);
    let want = json!({ "learned": learned, "needsYou": merge });
    is_note("j", &pc, &run, want);
    let needs = pc.notes().needs_you;
    assert!(
        needs.iter().all(|need| need.what != DreamNeedWhat::Merge),
        "07"
    );

    let new = NodeFile {
        links: vec![svapna_memory::Link {
            rel: svapna_memory::Rel::Conflicts,
            to: id(TESTS),
        }],
        ..new_file()
    };
    let files = base().with(|t| t.add(&bench(NEW), new));
    let mut seed = base_seed();
    seed.retain(
        |change| !matches!(change, Change::Event { key, .. } if key == "approved:pnpm0001"),
    );
    seed.extend(
        on_the_bench(NEW, &files.node(&bench(NEW)), &[])
            .into_iter()
            .take(1),
    );
    let pc = Pc::of("t01i", &files, seed);
    let run = paid(&pc, 3, |t| t.promote("PA/pnpm0001"));
    let note = pc.note(&run).expect("a note");
    assert_eq!(note["learned"][0]["id"], NEW, "i");
    let conflict = json!([{ "what": "conflict", "ids": [NEW, TESTS] }]);
    assert_eq!(note["needsYou"], conflict, "i");
}

/// A night in which this one waits.
fn waits(pc: &Pc, n: i64, decide: impl FnOnce(&mut Tonight)) -> RunId {
    if pc.notes().notes.is_empty() {
        told(pc, n - 1);
    }
    let (run, end, built) = pc.try_night(night_time(n), |t| {
        t.cost.push(cost());
        decide(t);
    });
    assert_eq!(end.expect("a night"), NightEnd::Applied);
    assert_eq!(built.last().expect("a build").waiting.len(), 1);
    run
}

/// PA's root and both its indexes have no room.
fn crowded(t: &mut Files) {
    let mut n = 0;
    for at in ["PA/root".to_owned(), live(IDX), live(PIDX)] {
        while t.node(&at).links.len() < 20 {
            let node = format!("fkkr{n:04}");
            t.add(&live(&node), by_user(&format!("Filler {n}")));
            t.join(&at, links([node.as_str()]));
            n += 1;
        }
    }
}

#[test]
fn t01_e_e2_what_waits_for_the_user() {
    let files = base().with(|t| {
        t.add(&live("mkne0001"), by_user("Use pnpm"));
        t.join("PA/root", links(["mkne0001"]));
    });
    let pc = Pc::of("t01e2", &files, base_seed());
    let run = waits(&pc, 3, |t| t.promote("PA/pnpm0001"));
    let need = json!([{ "what": "titleTaken", "ids": [NEW, "mkne0001"] }]);
    is_note("e2", &pc, &run, json!({ "needsYou": need }));
    let is_taken = || {
        let needs = pc.notes().needs_you.into_iter();
        needs
            .filter(|need| need.what == DreamNeedWhat::TitleTaken)
            .count()
    };
    assert_eq!(is_taken(), 1);
    pc.acts(Action::Edit, |t| edit(t, &live("mkne0001")));
    assert_eq!(is_taken(), 0, "07: one of the two was renamed");
}

#[test]
fn t01_e3_f_what_no_dream_wrote() {
    let files = base().with(|t| {
        let kept = convention("The user edited it", &[typed(CH1, 2, "x")]);
        t.add(
            &bench("kepd0001"),
            NodeFile {
                protected: true,
                ..kept
            },
        );
    });
    let mut seed = base_seed();
    seed.push(typed(CH1, 2, "x").line("kepd0001"));
    let pc = Pc::of("t01e3", &files, seed);
    pc.outside(|t| {
        t.add(
            &bench("wtsd0001"),
            convention("From outside", &[typed(CH1, 5, "y")]),
        );
    });
    let run = pc.night(3, |_| {});
    let note = pc.note(&run).expect("a note");
    let want = json!([
        { "what": "unchecked", "ids": ["kepd0001"] },
        { "what": "unchecked", "ids": ["wtsd0001"] },
    ]);
    assert_eq!(note["needsYou"], want, "e3");

    let pc = Pc::new("t01f");
    pc.outside(|t| t.edit(&bench(NEW), |new| new.body.push_str("From outside.\n")));
    let (run, end, _) = pc.try_night(night_time(3), |t| {
        t.cost.push(cost());
        t.promote("PA/pnpm0001");
    });
    assert_eq!(end.expect("a night"), NightEnd::Applied);
    let gone = json!([{ "id": NEW, "why": "reworded" }]);
    is_note("f", &pc, &run, json!({ "gone": gone }));
    assert_eq!(
        pc.notes().needs_you,
        [],
        "07: a dropped file isn't on the list"
    );
}

fn not_working(node: &str, task: &str) -> Change {
    let event = Event::NotWorking {
        node: id(node),
        task: task.to_owned(),
    };
    Change::Event {
        key: event.own_key().expect("a key"),
        event,
    }
}

fn missed(node: &str, task: &str) -> Change {
    let event = Event::Missed {
        node: id(node),
        task: task.to_owned(),
    };
    Change::Event {
        key: event.own_key().expect("a key"),
        event,
    }
}

#[test]
fn t01_g_h_k_what_became_true_tonight() {
    let mut seed = base_seed();
    seed.extend([
        not_working(TESTS, &task_of(CH3, 1)),
        missed(KID, &task_of(CH3, 1)),
    ]);
    let pc = Pc::of("t01g", &base(), seed);
    let run = paid(&pc, 3, |t| {
        t.events.extend([
            not_working(TESTS, &task_of(CH3, 2)),
            missed(KID, &task_of(CH3, 2)),
        ]);
    });
    let want = json!([
        { "what": "notWorking", "ids": [TESTS] }, { "what": "missed", "ids": [KID] },
    ]);
    is_note("g", &pc, &run, json!({ "needsYou": want }));
    assert_eq!(pc.notes().needs_you.len(), 2);
    pc.acts(Action::Edit, |t| edit(t, &live(TESTS)));
    let left: Vec<_> = pc
        .notes()
        .needs_you
        .into_iter()
        .map(|need| need.what)
        .collect();
    assert_eq!(left, [DreamNeedWhat::Missed], "07: the user edited it");

    let files = base().with(|t| t.edit(&live(TESTS), |node| node.pinned = true));
    let pc = Pc::of("t01h", &files, base_seed());
    let run = paid(&pc, 3, |t| {
        t.events.push(Change::Event {
            key: "scoreSet:tests001:again".to_owned(),
            event: Event::ScoreSet {
                node: id(TESTS),
                value: 19_000,
                day: t.day.clone(),
            },
        });
    });
    let want = json!([{ "what": "belowLine", "ids": [TESTS] }]);
    is_note("h", &pc, &run, json!({ "needsYou": want }));

    let secret = "TESTONLY-0123456789-abc";
    let files = base().with(|t| {
        t.edit(&live(TESTS), |node| node.body = format!("Use {secret}.\n"));
        t.edit(&live(OWN), |node| node.body = format!("Use {secret}.\n"));
    });
    let pc = Pc::of("t01k", &files, base_seed());
    told(&pc, 1);
    let values = vec![("KEY".to_owned(), secret.to_owned())];
    *pc.values.lock().expect("the values") = Some(RedactionValues::new(values));
    let run = paid(&pc, 3, |_| {});
    let note = pc.note(&run);
    let want = json!([{ "what": "secret", "ids": [TESTS] }]);
    let needs = pc.notes().needs_you;
    let secrets = needs
        .iter()
        .filter(|need| need.what == DreamNeedWhat::Secret);
    let ids: Vec<_> = secrets.map(|need| need.ids.clone()).collect();
    assert_eq!(ids, [[TESTS]], "k: OWN is the user's");
    if let Some(note) = note {
        assert_eq!(note["needsYou"], want, "k");
    }
    assert!(pc.found(secret).is_empty(), "k: the id only");
}

#[test]
fn t01_l2_a_rejection_comes_up_again() {
    let mut seed = base_seed();
    let before = json!({ "id": "kepd0001", "at": "2026-12-19T06:30:00.000Z" });
    let said = [typed(CH1, 1, "MARK-A again")];
    let claim = Claim::new("cand0001", "convention", "MARK-A a claim", &said);
    let claim = claim.with("rejectedBefore", before);
    seed.push(claim.put("PA"));
    let pc = Pc::of("t01l2", &base(), seed);
    let run = paid(&pc, 3, |t| {
        let said = [
            typed(CH1, 1, "MARK-A again"),
            typed(CH2, 3, "MARK-A once more"),
        ];
        let before = json!({ "id": "kepd0001", "at": "2026-12-19T06:30:00.000Z" });
        let claim = Claim::new("cand0001", "convention", "MARK-A a claim", &said);
        let claim = claim.with("rejectedBefore", before);
        let claim = claim.with("fresh", t.day.as_str().into());
        t.events.push(claim.put("PA"));
    });
    let gone = json!([{ "id": "kepd0001", "why": "rejectedBefore" }]);
    is_note("l2", &pc, &run, json!({ "gone": gone }));
    let run = paid(&pc, 4, |_| {});
    assert_eq!(pc.note(&run), None, "02 j: once");
}

/// What the runs' ends and notes are.
fn end_of(pc: &Pc, run: &RunId) -> RunEnd {
    let runs = pc.w().runs().expect("the runs");
    let own = runs.iter().find(|one| one.run == *run);
    own.expect("the run").end
}

#[test]
fn t02_a_night_with_nothing_to_say() {
    let rows: [(&str, Decide, Option<Value>, RunEnd); 5] = [
        ("a", |t| t.events.clear(), None, RunEnd::Empty),
        (
            "b",
            |t| {
                t.cost.push(cost());
                t.events.push(crate::home::watermark(CH1, 9));
            },
            None,
            RunEnd::Applied,
        ),
        (
            "c",
            |t| t.evidence("PA/tests001", &[typed(CH2, 9, "MARK-T3 snapshots")]),
            None,
            RunEnd::Applied,
        ),
        (
            "d",
            |t| {
                t.not_done.insert(NotDoneWhy::Budget);
            },
            None,
            RunEnd::Applied,
        ),
        (
            "e",
            |t| {
                t.not_done
                    .extend([NotDoneWhy::Budget, NotDoneWhy::QuotaExhausted]);
            },
            Some(json!([{ "why": "budget" }, { "why": "quotaExhausted" }])),
            RunEnd::Applied,
        ),
    ];
    for (row, decide, want, end) in rows {
        let pc = Pc::new("t02");
        let first = pc.night(1, |t| {
            t.not_done.insert(NotDoneWhy::Budget);
        });
        assert_eq!(
            pc.note(&first).expect(row)["notDone"],
            json!([{ "why": "budget" }])
        );
        let run = pc.night(2, decide);
        assert_eq!(end_of(&pc, &run), end, "{row}");
        let note = pc.note(&run).map(|note| note["notDone"].clone());
        assert_eq!(note, want, "{row}");
        let shown: Vec<_> = pc.notes().notes.into_iter().map(|note| note.run).collect();
        let is_shown = shown.contains(&run.to_string());
        assert_eq!(is_shown, want.is_some(), "{row}");
    }
}

/// T-USE-69: what a daily limit left undone, as it is stored and told, and no second time.
#[test]
fn use69_a_daily_limit_in_the_note() {
    let (gemini, claude) = (ProviderId::Gemini, ProviderId::Claude);
    for (provider, other) in [(gemini, claude), (claude, gemini)] {
        let size = Some((34_000, 20_000));
        let too_small = |size| NotDoneWhy::LimitTooSmall { provider, size };
        let rows = [
            (NotDoneWhy::DailyShare { provider }, "dailyShare", None),
            (NotDoneWhy::DailyLimit { provider }, "dailyLimit", None),
            (
                NotDoneWhy::LimitUnreadable { provider },
                "limitUnreadable",
                None,
            ),
            (too_small(None), "limitTooSmall", None),
            (too_small(size), "limitTooSmall", size),
        ];
        let pc = Pc::new("use69");
        let night = |n, kind| {
            pc.night(n, |t| {
                t.not_done.insert(kind);
            })
        };
        for (n, (kind, word, size)) in (0..).step_by(3).zip(rows) {
            let run = night(n, kind);
            let stored = pc.note(&run).expect(word);
            assert!(stored.to_string().contains(provider.as_str()), "{stored}");
            let told = serde_json::to_value(&pc.notes().notes[0].not_done).expect("JSON");
            let mut want = json!([{ "why": word, "provider": provider.as_str() }]);
            if let Some((needed, share)) = size {
                want[0]["size"] = json!({ "needed": needed, "share": share });
            }
            assert_eq!(told, want);

            let again = match kind {
                NotDoneWhy::LimitTooSmall { .. } => too_small(Some((41_000, 20_000))),
                kind => kind,
            };
            assert_eq!(
                pc.note(&night(n + 1, again)),
                None,
                "{word}: nothing is new"
            );
            let theirs = NotDoneWhy::DailyShare { provider: other };
            assert!(pc.note(&night(n + 2, theirs)).is_some(), "{word}");
        }
    }
}

/// The parts of a note, by their words.
fn says(pc: &Pc, run: &RunId) -> Vec<String> {
    let Some(note) = pc.note(run) else {
        return Vec::new();
    };
    let part = |name: &str| note[name].as_array().cloned().unwrap_or_default();
    let id = |one: &Value| one["id"].as_str().expect("an id").to_owned();
    let mut all: Vec<String> = Vec::new();
    all.extend(
        part("learned")
            .iter()
            .map(|one| format!("learned {}", id(one))),
    );
    all.extend(
        part("checking")
            .iter()
            .map(|one| format!("checking {}", id(one))),
    );
    all.extend(part("needsYou").iter().map(|one| {
        format!(
            "{} {}",
            one["what"].as_str().expect("a word"),
            one["ids"][0].as_str().expect("an id")
        )
    }));
    all.extend(part("gone").iter().map(|one| format!("gone {}", id(one))));
    all.extend(
        part("notDone")
            .iter()
            .map(|one| one["why"].as_str().expect("a word").to_owned()),
    );
    all
}

#[test]
fn t69_what_was_said_once_isnt_news_again() {
    const NONE: [&str; 0] = [];
    let nothing: Decide = |t| t.evidence("PA/tests001", &[typed(CH2, 9, "MARK-T3 snapshots")]);
    let last_week: Decide = |t| {
        t.noted.insert(id(HOLD), Noted::LastWeek);
    };
    let budget: Decide = |t| {
        t.not_done.insert(NotDoneWhy::Budget);
    };
    let rows: [Twice; 5] = [
        (
            "a",
            Tonight::bench_hold,
            &["checking psh00001", "accept psh00001"],
            nothing,
            &NONE,
        ),
        (
            "b",
            Tonight::bench_wait,
            &["checking cmmt0001"],
            nothing,
            &NONE,
        ),
        (
            "c",
            |t| {
                t.events.extend([
                    not_working(TESTS, &task_of(CH3, 1)),
                    not_working(TESTS, &task_of(CH3, 2)),
                ]);
            },
            &["notWorking tests001"],
            nothing,
            &NONE,
        ),
        (
            "e",
            Tonight::bench_hold,
            &["checking psh00001", "accept psh00001"],
            last_week,
            &["accept psh00001"],
        ),
        ("f", budget, &["budget"], budget, &["budget"]),
    ];
    for (row, first, said, third, want) in rows {
        let pc = Pc::new("t69");
        told(&pc, 0);
        let run = pc.night(1, first);
        assert_eq!(says(&pc, &run), said, "{row}");
        let needs = pc.notes().needs_you;
        let run = pc.night(2, |t| {
            t.promote("PA/pnpm0001");
            if row == "c" {
                t.not_done.insert(NotDoneWhy::Budget);
            }
        });
        let mut second = vec!["learned pnpm0001"];
        second.extend((row == "c").then_some("budget"));
        assert_eq!(says(&pc, &run), second, "{row}");
        let run = pc.night(3, third);
        assert_eq!(says(&pc, &run), want, "{row}");
        let run = pc.night(4, nothing);
        assert_eq!(says(&pc, &run), NONE, "{row}: the night after");
        let ids = |needs: Vec<svapna_protocol::DreamNeed>| -> BTreeSet<Vec<String>> {
            needs.into_iter().map(|need| need.ids).collect()
        };
        assert_eq!(ids(pc.notes().needs_you), ids(needs), "{row}: the list");
    }
}

/// Row d: what became true a second time is said a second time.
#[test]
fn t69_d_the_root_is_full_again() {
    let full = "rootFull cmmt0001";
    let pc = Pc::of("t69d", &base().with(crowded), base_seed());
    pc.night(0, Tonight::bench_wait);
    let run = waits(&pc, 1, |t| t.promote("PA/cmmt0001"));
    assert_eq!(says(&pc, &run), [full]);
    let old = pc.files();
    pc.acts(Action::Delete, |t| {
        for n in [0, 17, 18] {
            take_out(t, &live(&format!("fkkr{n:04}")), DeleteReason::UserDeleted);
        }
    });
    let listed = |pc: &Pc| {
        let needs = pc.notes().needs_you.into_iter();
        needs
            .filter(|need| need.what == DreamNeedWhat::RootFull)
            .count()
    };
    assert_eq!(listed(&pc), 0, "there is room");
    let (run, end, _) = pc.try_night(night_time(2), |t| t.promote("PA/pnpm0001"));
    assert_eq!(end.expect("a night"), NightEnd::Applied);
    assert_eq!(says(&pc, &run), ["learned pnpm0001"]);
    pc.acts(Action::Create, |t| {
        for at in ["PA/root".to_owned(), live(IDX), live(PIDX)] {
            while t.node(&at).links.len() < 20 {
                let node = format!("fgkr{:04}", t.0.len());
                t.add(&live(&node), by_user(&format!("Filler again {node}")));
                t.join(&at, links([node.as_str()]));
            }
        }
    });
    assert_eq!(listed(&pc), 1, "the root is full again");
    let (run, end, _) = pc.try_night(night_time(3), |t| t.promote("PA/cmmt0001"));
    assert_eq!(end.expect("a night"), NightEnd::Applied);
    assert_eq!(says(&pc, &run), [full]);
    assert!(old.0.contains_key(&crate::build::full(&bench(WAIT))) && pc.has(&bench(WAIT)));
}

/// The newest note as the app gets it.
#[track_caller]
fn shown(pc: &Pc) -> DreamNote {
    pc.notes().notes.into_iter().next().expect("a note")
}

#[test]
fn t05_titles_come_from_memory() {
    let start = || {
        let pc = Pc::new("t05");
        let run = pc.night(3, Tonight::full);
        let text = pc.home.text(&format!("runs/{run}/note.json"));
        for title in ["Use pnpm", "Short", "Push after", "Where the seeds"] {
            assert!(!text.contains(title), "{title}");
        }
        pc
    };
    let new = |pc: &Pc| {
        let line = shown(pc).learned.into_iter().next().expect("NEW");
        (line.title, line.gone)
    };
    let title = |text: &str| (Some(text.to_owned()), None);
    let pc = start();
    assert_eq!(new(&pc), title("Use pnpm"), "a");
    let old = pc.files().node(&live(NEW));
    pc.acts(Action::Edit, |t| {
        t.edit(&live(NEW), |node| node.title = "pnpm only".to_owned());
    });
    assert_eq!(new(&pc), title("pnpm only"), "b");
    for reason in [DeleteReason::UserDeleted, DeleteReason::UserRejected] {
        pc.acts(Action::Delete, |t| take_out(t, &live(NEW), reason));
        assert_eq!(new(&pc), (None, Some(true)), "d: {reason:?}");
        pc.acts(Action::Restore, |t| restore(t, "PA", NEW, old.clone()));
        assert_eq!(new(&pc), title("Use pnpm"), "e");
    }
    let values = vec![("KEY".to_owned(), "Use pnpm".to_owned())];
    *pc.values.lock().expect("the values") = Some(RedactionValues::new(values));
    assert_eq!(new(&pc).0, None, "h");
}

#[test]
fn t59_the_next_day_only() {
    let rows = [
        ("a", "2026-12-25T17:10:00Z", "2026-12-25T23:30:00Z"),
        ("b", "2026-12-25T20:30:00Z", "2026-12-25T23:30:00Z"),
        ("c", "2026-12-25T23:29:00Z", "2026-12-25T23:30:00Z"),
        ("d", "2026-12-25T23:30:00Z", "2026-12-26T23:30:00Z"),
        ("e", "2026-12-26T05:30:00Z", "2026-12-26T23:30:00Z"),
        ("f", "2026-12-26T17:30:00Z", "2026-12-26T23:30:00Z"),
    ];
    for (row, at, from) in rows {
        let mut pc = Pc::new("t59");
        let (run, end, _) = pc.try_night(time(at), Tonight::bench_hold);
        assert_eq!(end.expect("a night"), NightEnd::Applied, "{row}");
        for _ in 0..2 {
            let note = shown(&pc);
            assert_eq!(
                (note.run.as_str(), time(&note.from)),
                (run.as_str(), time(from)),
                "{row}"
            );
            assert!(!note.seen, "{row}");
            let accept = pc.notes().needs_you;
            assert_eq!(accept.len(), 1, "{row}");
            assert_eq!(accept[0].later, Some(true), "{row}");
            pc.restart();
        }
        pc.set(from);
        assert_eq!(pc.notes().needs_you[0].later, None, "{row}");
    }

    let mut pc = Pc::new("t59i");
    pc.seam().refuse("append ledger.jsonl");
    let (run, end, _) = pc.try_night(time("2026-12-25T20:30:00Z"), Tonight::bench_hold);
    assert!(end.is_err());
    pc.set("2026-12-26T02:30:00Z");
    pc.restart();
    let note = shown(&pc);
    assert_eq!(note.run, run.as_str());
    assert_eq!(time(&note.from), time("2026-12-25T23:30:00Z"), "i");
    assert_eq!(pc.notes().needs_you[0].later, None, "i: at once");
}

#[test]
fn t06_five_unseen_nights() {
    let pc = Pc::new("t06");
    let mut runs = Vec::new();
    for n in 0..5 {
        runs.push(pc.night(n, |t| {
            let kind = if n % 2 == 0 {
                NotDoneWhy::Budget
            } else {
                NotDoneWhy::QuotaExhausted
            };
            t.not_done.insert(kind);
        }));
    }
    pc.set("2026-12-27T02:30:00Z");
    runs.reverse();
    let want: Vec<String> = runs.iter().map(ToString::to_string).collect();
    let seen = |pc: &Pc| -> Vec<bool> { pc.notes().notes.iter().map(|note| note.seen).collect() };
    let shown: Vec<String> = pc.notes().notes.into_iter().map(|note| note.run).collect();
    assert_eq!(shown, want);
    assert_eq!(seen(&pc), [false; 5]);
    let mark = |run: &str| {
        let params = DreamNoteSeenParams {
            run: run.to_owned(),
        };
        pc.view(|view| view.note_seen(&params))
    };
    let lines = pc.keys().len();
    mark(&want[0]).expect("the mark");
    assert_eq!(seen(&pc), [true; 5]);
    assert_eq!(pc.keys().len(), lines + 1);
    assert_eq!(
        *pc.keys().last().expect("a line"),
        format!("noteSeen:{}", want[0])
    );
    mark(&want[0]).expect("again");
    mark(&want[3]).expect("an older one");
    assert_eq!(seen(&pc), [true; 5]);
    let got = mark("01a2ae2e-4e40-7000-8000-000000000000");
    assert!(
        matches!(got, Err(svapna_dream::view::Refused::UnknownRun)),
        "{got:?}"
    );
    pc.night(5, |t| {
        t.not_done.insert(NotDoneWhy::AuthFailed);
    });
    assert_eq!(seen(&pc), [false, true, true, true, true, true]);
}

/// Nights 0 and 1, one whose clock is ten days ahead, then nights 2 to 4, each with a note; in the order they ran.
fn one_night_ahead(label: &str) -> (Pc, Vec<RunId>) {
    let pc = Pc::new(label);
    let nights = [0, 1, 12, 2, 3, 4].into_iter().enumerate();
    let runs = nights.map(|(at, n)| {
        pc.night(n, |t| {
            let kinds = [NotDoneWhy::Budget, NotDoneWhy::QuotaExhausted];
            t.not_done.insert(kinds[at % 2]);
        })
    });
    let runs = runs.collect();
    pc.set("2026-12-27T02:30:00Z");
    (pc, runs)
}

fn sees(pc: &Pc, run: &RunId) {
    let run = run.to_string();
    let mark = pc.view(|view| view.note_seen(&DreamNoteSeenParams { run }));
    assert!(mark.expect("the mark"), "a new mark");
}

/// The places in `runs` of the notes that are unseen, oldest first.
fn unseen(pc: &Pc, runs: &[RunId]) -> Vec<usize> {
    let notes = pc.notes().notes.into_iter().rev();
    let notes = notes.filter(|note| !note.seen);
    let place = |note: DreamNote| {
        let mut all = runs.iter();
        all.position(|run| run.to_string() == note.run)
    };
    notes.map(|note| place(note).expect("a run")).collect()
}

/// T-D10a-92: what is seen goes by the order in which the nights ran.
#[test]
fn t92_a_seen_note_of_a_night_ahead_of_its_time() {
    const AHEAD: usize = 2;
    let (mut pc, runs) = one_night_ahead("t92a");
    assert!(runs[AHEAD] > runs[5], "its id is the greatest");
    let all: Vec<usize> = (0..6).collect();
    assert_eq!(unseen(&pc, &runs), all, "d");
    sees(&pc, &runs[1]);
    assert_eq!(unseen(&pc, &runs), [2, 3, 4, 5], "c");
    sees(&pc, &runs[AHEAD]);
    assert_eq!(unseen(&pc, &runs), [3, 4, 5], "a");
    sees(&pc, &runs[4]);
    assert_eq!(unseen(&pc, &runs), [5], "b");
    pc.restart();
    pc.set("2026-12-27T02:30:00Z");
    assert_eq!(unseen(&pc, &runs), [5], "b, a restart");
    sees(&pc, &runs[5]);
    assert_eq!(unseen(&pc, &runs), [0; 0]);

    // Seen before the clock was right again.
    let pc = Pc::new("t92s");
    let ahead = pc.night(12, |t| {
        t.not_done.insert(NotDoneWhy::Budget);
    });
    sees(&pc, &ahead);
    let next = pc.night(2, |t| {
        t.not_done.insert(NotDoneWhy::QuotaExhausted);
    });
    let note = shown(&pc);
    assert_eq!((note.run, note.seen), (next.to_string(), false));
}

/// T-D10a-92: the pages of the notes, newest first by the ledger, each note once.
#[test]
fn t92_pages_of_notes() {
    let (mut pc, runs) = one_night_ahead("t92p");
    let want: Vec<String> = runs.iter().rev().map(ToString::to_string).collect();
    for is_restarted in [false, true] {
        if is_restarted {
            pc.restart();
        }
        for limit in 1..=4 {
            let (mut got, mut before) = (Vec::new(), None);
            loop {
                let params = DreamNotesParams { before, limit };
                let page = pc.view(|view| view.notes(&params)).expect("a page");
                got.extend(page.notes.into_iter().map(|note| note.run));
                assert_eq!(got.len() + page.left as usize, want.len(), "{limit}");
                if page.left == 0 {
                    break;
                }
                before = got.last().cloned();
            }
            assert_eq!(got, want, "{limit}");
        }
    }
}

/// T-D10a-92: a need is news against the note of the night before, not against the one with the greatest id.
#[test]
fn t92_what_was_said_last() {
    let quiet: Decide = |t| t.evidence("PA/tests001", &[typed(CH2, 9, "MARK-T3 snapshots")]);
    let pc = Pc::new("t92n");
    told(&pc, 0);
    pc.night(12, |t| {
        t.not_done.insert(NotDoneWhy::Budget);
    });
    let run = pc.night(2, Tonight::bench_hold);
    assert_eq!(says(&pc, &run), ["checking psh00001", "accept psh00001"]);
    let run = pc.night(3, |t| t.promote("PA/pnpm0001"));
    assert_eq!(says(&pc, &run), ["learned pnpm0001"], "said last night");
    let run = pc.night(4, quiet);
    assert_eq!(says(&pc, &run), [""; 0]);
}
