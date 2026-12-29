//! What a night's `dreamed` line says, held against the trees before and after its commit (T-D8-06, 07, 08).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use svapna_dream::{BenchState, Given, NightEnd, build};
use svapna_memory::{Action, Change as Edit, DeleteReason, Kind, PathKind};

use crate::build::*;
use crate::gen_memory::{some_memory, some_night};
use crate::lab::*;
use crate::mem::heading;
use crate::night::{by_trees, commit, dreamed, from_outside, lines_of, short, with_facts};
use crate::night_d::{after_d, night_d};
use crate::nodes::Rng;
use crate::rig::{Place, at, files_at, line};
use crate::user::edit;

/// A scope of the user and one project, both empty.
fn empty() -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    mem.files.root("PA", []);
    mem
}

/// MEM-D without what D7 would do of its own on it: nothing hidden to give back, and no low score in the root.
fn calm() -> Mem {
    let mut mem = Mem::d();
    mem.files.gone("PA/bench/ph000003");
    mem.state.ledger.nodes.remove(&crate::nodes::id("ph000003"));
    mem.score("pp000001", 50_000);
    mem
}

fn hidden(mem: &Mem) -> BTreeSet<String> {
    let all = mem.state.ledger.nodes.iter();
    let is_hidden = |node: &svapna_dream::NodeState| {
        node.bench
            .as_ref()
            .is_some_and(|bench| bench.state == BenchState::Stale)
    };
    all.filter(|(_, node)| is_hidden(node))
        .map(|(id, _)| id.to_string())
        .collect()
}

/// The lists of this night's line; none without one. They are the trees' own whenever there is a commit.
#[track_caller]
fn lists_of(row: &str, night: Night) -> Option<Value> {
    let place = Place::begun("lists", night);
    let before = place.night.mem.files.clone();
    commit(&place).unwrap_or_else(|e| panic!("{row}: {e}"));
    let found = dreamed(&place);
    let lab = &place.home.lab;
    let after = files_at(lab, lab.live());
    assert_eq!(
        found.is_some(),
        lab.live() != place.base,
        "{row}: a commit has its line"
    );
    if let Some(found) = &found {
        let back = hidden(&place.night.mem);
        assert_eq!(*found, by_trees(&before, &after, &back), "{row}: the trees");
        once_each(row, found);
    }
    found
}

fn once_each(row: &str, scopes: &Value) {
    for (scope, lists) in scopes.as_object().expect("scopes") {
        let lists = lists.as_object().expect("lists");
        assert!(!lists.is_empty(), "{row}: {scope} without a list");
        let ids = lists.values().flat_map(|ids| ids.as_array().expect("ids"));
        let ids: Vec<&str> = ids.map(|id| id.as_str().expect("an id")).collect();
        let known: BTreeSet<&&str> = ids.iter().collect();
        assert_eq!(known.len(), ids.len(), "{row}: {ids:?}");
    }
}

const E: &str = "ee000001";

/// PA's root is full, and `ee000001` is worth the least in it.
fn full_root() -> Mem {
    let mut mem = empty();
    mem.files.root("PA", ["jx000001", "jx000002"]);
    for (id, kind) in [
        ("jx000001", Kind::ProjectConvention),
        ("jx000002", Kind::UserPreference),
    ] {
        mem.files
            .add(&format!("PA/nodes/{id}"), heading(kind, false, vec![]));
    }
    for k in 0..18 {
        let id = if k == 6 { E.to_owned() } else { nth('d', k) };
        mem.live(&format!("PA/{id}"), convention(&id), 90_000);
        mem.files.join("PA/root", opens([id.as_str()]));
    }
    mem.live("PA/d0000099", preference("in its index"), 90_000);
    mem.files.join("PA/nodes/jx000002", opens(["d0000099"]));
    mem.score(E, 49_000);
    mem
}

#[test]
fn t06_promoted() {
    let night = calm().night([promote("PA/pc000004")]);
    assert_eq!(
        lists_of("a", night),
        Some(json!({ "PA": { "promoted": ["pc000004"] } }))
    );

    let mut mem = empty();
    mem.files.root("PB", []);
    mem.benched(
        "PB/bp000001",
        of_kind("Where the tests are", Kind::ProjectPointer),
    );
    let found = lists_of("b", mem.night([promote("PB/bp000001")])).expect("a line");
    let index = found["PB"]["indexed"][0].clone();
    assert_eq!(
        found,
        json!({ "PB": { "promoted": ["bp000001"], "indexed": [index] } })
    );

    let mem = with_new(conventions(19, None));
    let found = lists_of("c", mem.night([promote(NEW)])).expect("a line");
    let index = found["PA"]["indexed"][0].clone();
    assert_eq!(
        found,
        json!({ "PA": { "promoted": ["zz000001"], "indexed": [index] } })
    );

    let mut mem = full_root();
    mem.benched("PA/zz000001", preference("one"));
    let found = lists_of("d", mem.night([promote("PA/zz000001")]));
    assert_eq!(
        found,
        Some(json!({ "PA": { "promoted": ["zz000001"], "moved": [E] } }))
    );
}

#[test]
fn t06_benched_hidden_and_back() {
    let night = calm().night([bench("PA/pc000005", convention("A new convention"))]);
    assert_eq!(
        lists_of("e", night),
        Some(json!({ "PA": { "benched": ["pc000005"] } }))
    );

    let mem = calm().with(|mem| {
        mem.live("PA/pz000001", convention("a child"), 50_000);
        mem.files.join("PA/nodes/ph000001", opens(["pz000001"]));
    });
    let found = lists_of("f", mem.night([hide("PA/ph000001")])).expect("a line");
    assert_eq!(found["PA"]["hidden"], json!(["ph000001"]));
    assert_eq!(
        found["PA"]["moved"],
        json!(["pz000001"]),
        "its child moves up"
    );

    let mut mem = Mem::d();
    mem.score("pp000001", 50_000);
    let night = mem.night([unbench("PA/ph000003")]);
    assert_eq!(
        lists_of("g", night),
        Some(json!({ "PA": { "returned": ["ph000003"] } }))
    );
}

#[test]
fn t06_moved_and_deleted() {
    let mut mem = calm();
    let index = heading(Kind::UserPreference, false, vec![]);
    mem.files.add("PA/nodes/jx000009", index);
    mem.files.join("PA/root", opens(["jx000009"]));
    let found = lists_of("h", mem.night([demote("PA/pp000001")]));
    assert_eq!(found, Some(json!({ "PA": { "moved": ["pp000001"] } })));

    let found = lists_of("i", calm().night([fade("PA/pc000003")]));
    let wanted = json!({ "PA": { "moved": ["pc000006"], "deleted": ["pc000003"] } });
    assert_eq!(found, Some(wanted), "its child moves up");

    for reason in [DeleteReason::Dropped, DeleteReason::Stale] {
        let found = lists_of("j", calm().night([delete("PA/pc000004", reason)]));
        assert_eq!(
            found,
            Some(json!({ "PA": { "deleted": ["pc000004"] } })),
            "{reason:?}"
        );
    }

    let mut mem = calm();
    mem.files
        .add("PA/nodes/jx000001", heading(Kind::AiFailure, false, vec![]));
    mem.files.join("PA/root", opens(["jx000001"]));
    let found = lists_of("k", mem.night([fade("PA/jx000001")]));
    assert_eq!(found, Some(json!({ "PA": { "deleted": ["jx000001"] } })));

    let mut mem = calm();
    mem.files.add(
        "PA/nodes/jx000009",
        heading(Kind::UserPreference, false, vec![]),
    );
    mem.files.join("PA/root", opens(["jx000009"]));
    mem.benched("user/vz000001", preference("Short answers"));
    let found = lists_of(
        "l",
        mem.night([promote("user/vz000001"), demote("PA/pp000001")]),
    );
    let wanted = json!({ "user": { "promoted": ["vz000001"] }, "PA": { "moved": ["pp000001"] } });
    assert_eq!(found, Some(wanted));
}

#[test]
fn t06_no_list_and_no_line() {
    let night = calm().night([learn("PA/pc000002", [typed(9)])]);
    assert_eq!(lists_of("m", night), Some(json!({})), "only evidence");

    let night = with_new(conventions(19, Some(20))).night([promote(NEW)]);
    assert_eq!(lists_of("n", night), None, "it waits for room");

    let mut night = calm().night([]);
    night.events = vec![score("pc000002", -125)];
    assert_eq!(lists_of("o", night), None, "only a score");
}

/// NIGHT-D by hand, in the exact form of the line.
const NIGHT_D: &str = r#"{"<PA>":{"promoted":["pc000004"],"benched":["pc000005"],"hidden":["ph000001"],"returned":["ph000003"],"moved":["pc000006","pp000001"],"indexed":["nx000001"],"deleted":["pc000003"]},"user":{"promoted":["vb000002"]}}"#;

fn all_of_night_d() -> Value {
    serde_json::from_str(&NIGHT_D.replace("<PA>", "PA")).expect("json")
}

/// T-D8-06 and 08: every list at once, in the order of the lists and of the ids.
#[test]
fn t06_every_list_in_one_night() {
    let place = Place::begun("night-d", night_d());
    assert_eq!(commit(&place).expect("the night"), NightEnd::Applied);
    assert!(files_at(&place.home.lab, place.home.lab.live()) == after_d());
    assert_eq!(dreamed(&place), Some(all_of_night_d()));
    let text = place.home.text("ledger.jsonl");
    let own = format!(
        "\"by\":\"{}\",\"event\":{{\"kind\":\"dreamed\",\"model\":\"6a5ec930\",\"logic\":1,\"scopes\":",
        place.id()
    );
    let line = text
        .lines()
        .find(|line| line.contains(&own))
        .expect("the line");
    let scopes = NIGHT_D.replace("<PA>", crate::nodes::PA);
    assert!(line.ends_with(&format!("{own}{scopes}}}}}")), "{line}");
    assert!(
        !line.contains(&place.home.lab.live().to_string()),
        "no commit id"
    );

    let tree = files_at(&place.home.lab, place.home.lab.live());
    let index = tree.0[&full("PA/nodes/nx000001")].clone();
    let index = String::from_utf8(index).expect("utf-8");
    assert!(
        index.contains("dreamLogic = \"1\""),
        "`logic` is the number in the files: {index}"
    );
}

/// Nights on one random memory, which takes longer to make than they do.
const NIGHTS: usize = 10;

/// T-D8-06 on random nights: the lists are what a plain comparison of the trees gives.
fn random_nights(seed: u64, memories: usize) -> BTreeSet<String> {
    let mut rng = Rng::new(seed);
    let mut met = BTreeSet::new();
    let mut mem = Mem::default();
    for case in 0..memories * NIGHTS {
        if case % NIGHTS == 0 {
            mem = some_memory(&mut rng);
        }
        let night = some_night(&mut rng, &mem);
        let given = Given {
            values: &night.values,
            refs: night.refs.as_ref(),
            refused: &night.refused,
            without_memory: night.without_memory,
            earlier: night.earlier.clone(),
            before_fresh: &night.before_fresh,
            knows: &|_| false,
            around: None,
        };
        let view = night.mem.files.view();
        let decisions = with_facts(night.decisions());
        let built = build(&night.mem.state, &view, &decisions, &given).expect("a night");
        let mut after = night.mem.files.clone();
        for edit in &built.files {
            match edit {
                Edit::Put { path, bytes } => drop(after.0.insert(path.clone(), bytes.clone())),
                Edit::Remove { path } => drop(after.0.remove(path)),
            }
        }
        let what = format!("seed {seed}, case {case}");
        let Some(lists) = &built.lists else {
            assert!(built.files.is_empty(), "{what}: a commit without its lists");
            continue;
        };
        assert!(!built.files.is_empty(), "{what}: lists without a commit");
        let lists: BTreeMap<String, _> = lists
            .iter()
            .map(|(scope, lists)| (scope_name(scope), lists))
            .collect();
        let found = short(&json!(lists));
        let back = hidden(&night.mem);
        assert_eq!(found, by_trees(&night.mem.files, &after, &back), "{what}");
        once_each(&what, &found);
        assert_no_text(&what, &found.to_string(), &night.mem.files);
        for lists in found.as_object().expect("scopes").values() {
            for name in lists.as_object().expect("lists").keys() {
                met.insert(name.clone());
            }
        }
    }
    met
}

fn scope_name(scope: &svapna_memory::Scope) -> String {
    match scope {
        svapna_memory::Scope::User => "user".to_owned(),
        svapna_memory::Scope::Project(id) => id.to_string(),
    }
}

/// T-D8-10: nothing of what the memories say is in the line.
#[track_caller]
fn assert_no_text(what: &str, line: &str, files: &Files) {
    assert!(!line.contains("DREAM-TEXT"), "{what}: {line}");
    for path in files.0.keys().filter(|path| !path.id().is_root()) {
        if matches!(path.kind(), PathKind::Node | PathKind::Bench) {
            let node = files.node(&crate::build::short(path.as_str()));
            for text in [&node.title, &node.summary, &node.body, &node.open_when] {
                let text = text.trim();
                let is_short = text.len() < 4 || text == node.id.as_str();
                assert!(is_short || !line.contains(text), "{what}: {text} in {line}");
            }
        }
    }
}

#[test]
fn t06_t10_random_nights() {
    let met = std::thread::scope(|s| {
        let all: Vec<_> = (0..4)
            .map(|n| s.spawn(move || random_nights(6_000 + n, 8)))
            .collect();
        let done = all
            .into_iter()
            .flat_map(|one| one.join().expect("a thread"));
        done.collect::<BTreeSet<_>>()
    });
    assert_eq!(met.len(), 7, "every list was met: {met:?}");
}

/// The same through a real commit.
#[test]
fn t06_random_nights_committed() {
    let mut lines = 0;
    for case in 0..8 {
        let mut rng = Rng::new(606_000 + case);
        let mem = some_memory(&mut rng);
        let mut night = some_night(&mut rng, &mem);
        night.refused.clear();
        lines += usize::from(lists_of(&format!("case {case}"), night).is_some());
    }
    assert!(lines > 4, "{lines}");
}

// Only what was really committed, and once

#[test]
fn t07_a_the_user_edits_one_meanwhile() {
    let place = Place::begun("meanwhile", night_d());
    let hand = place.hand();
    let once = std::sync::Once::new();
    place.w().seam.on("built", move || {
        once.call_once(|| {
            hand.does(Action::Edit, |t| edit(t, "PA/nodes/ph000001"));
        });
    });
    assert_eq!(commit(&place).expect("the night"), NightEnd::Applied);
    let mut wanted = all_of_night_d();
    let own = wanted["PA"].as_object_mut().expect("lists");
    own.remove("hidden").expect("it was hidden");
    assert_eq!(dreamed(&place), Some(wanted));
    let changed = lines_of(&place.home, "userChanged");
    assert_eq!(
        changed.len(),
        1,
        "the user's own act has its line: {changed:?}"
    );
}

#[test]
fn t07_b_the_checker_refuses_one() {
    let mut night = night_d();
    night.list.push(
        night
            .mem
            .decide(bench("PA/pc000008", convention("Another one"))),
    );
    let place = Place::begun("refused", night);
    place.refuse(vec![vec![("scripted", at("PA/bench/pc000005"))]]);
    assert_eq!(commit(&place).expect("the night"), NightEnd::Applied);
    let found = dreamed(&place).expect("a line");
    assert_eq!(found["PA"]["benched"], json!(["pc000008"]));
}

#[test]
fn t07_c_no_memory_change_in_the_end() {
    let mut night = night_d();
    night.events = vec![score("pc000002", -125)];
    let place = Place::begun("no-operation", night);
    place.refuse(vec![vec![("scripted", at("PB/nodes/bc000001"))]]);
    assert_eq!(commit(&place).expect("the night"), NightEnd::Applied);
    assert_eq!(place.home.lab.live(), place.base, "memory stays");
    assert_eq!(dreamed(&place), None);
}

#[test]
fn t07_d_a_run_that_does_nothing() {
    let place = Place::begun("empty", empty().night([]));
    assert_eq!(commit(&place).expect("the night"), NightEnd::Empty);
    assert_eq!(dreamed(&place), None);

    let place = Place::begun("cancelled", night_d());
    place
        .run()
        .drop_run(svapna_dream::EndReason::Cancelled)
        .expect("the end");
    commit(&place).expect_err("it has ended");
    assert_eq!(dreamed(&place), None);
    assert_eq!(place.home.lab.live(), place.base);
}

/// T-D8-07 e: memory is on hold tonight; the same run commits the next night, and its line has that time.
#[test]
fn t07_e_committed_the_next_night() {
    let place = Place::begun("on-hold", night_d());
    from_outside(&place, "outside", |files| {
        files.edit("PA/nodes/pc000007", |node| {
            "From outside.\n".clone_into(&mut node.body);
        });
    });
    commit(&place).expect_err("memory is on hold");
    assert_eq!(dreamed(&place), None);
    place.w().put_back();
    let next = "2026-12-23T22:00:00.000Z";
    place.home.fc.set(next);
    assert_eq!(commit(&place).expect("the next night"), NightEnd::Applied);
    assert_eq!(dreamed(&place), Some(all_of_night_d()));
    let own = lines_of(&place.home, "dreamed");
    assert_eq!(own[0]["at"], json!(next));
}

/// T-D8-07 f: a disk that is full at each step of the commit, then a restart.
#[test]
fn t07_f_cut_at_each_step() {
    let steps = [
        ("write runs/R/result.json", false),
        ("append ledger.jsonl", true),
        ("write candidates/PA.json", true),
        ("write runs/R/applied", true),
    ];
    for (step, is_dreamt) in steps {
        let mut place = Place::begun("cut", night_d());
        place.w().seam.refuse(step);
        commit(&place).expect_err(step);
        place.restart();
        for _ in 0..2 {
            place
                .w()
                .recover()
                .unwrap_or_else(|e| panic!("{step}: {e}"));
        }
        let wanted = Some(all_of_night_d());
        if !is_dreamt {
            assert_eq!(dreamed(&place), None, "{step}");
            place.begin();
            assert!(place.run().resumed(), "{step}");
            assert_eq!(commit(&place).expect(step), NightEnd::Applied);
        }
        assert_eq!(dreamed(&place), wanted, "{step}");
        assert_eq!(place.own_commits(&line(&place.home.lab)).len(), 1, "{step}");
    }
}

/// T-D8-07 g: the commit is there, its result was lost, and the same run builds again.
#[test]
fn t07_g_built_again_after_its_own_commit() {
    let mut place = Place::begun("lost-result", night_d());
    place.w().seam.refuse("append ledger.jsonl");
    commit(&place).expect_err("a full disk");
    place.close();
    let run = place.home.d().join("runs").join(place.id().as_str());
    std::fs::remove_file(run.join("result.json")).expect("the result");
    place.open();
    place.w().recover().expect("recover");
    assert_eq!(dreamed(&place), None);
    // The user goes on in the meantime, which isn't the run's.
    place
        .hand()
        .does(Action::Edit, |t| edit(t, "PA/nodes/pc000004"));
    place.begin();
    let live = place.home.lab.live();
    assert_eq!(commit(&place).expect("again"), NightEnd::Applied);
    assert_eq!(place.home.lab.live(), live, "memory isn't written again");
    assert_eq!(dreamed(&place), Some(all_of_night_d()));
}
